//! Installing an agent, in the background.
//!
//! Two shapes, and they can say different things while they run. A package
//! manager is asked to do the whole job and reports nothing until it is
//! finished, so the page can only say that it is running and for how long.
//! An archive is a download of a known length, so the page can say how far
//! through it is and how much longer it will take -- and it says so because
//! it is true, not because a progress bar is nice to look at.
//!
//! An agent is installed when the install says so, in writing. The last
//! thing `install::spawn` does is write `agents/<id>/installed.json` -- the
//! command, its arguments, and the version -- and every later question reads
//! that one file: is it installed, which version, how is it started. Nothing
//! infers an install from the files a package manager left, because that cannot
//! be done: `npm` writes a package's manifest before it links the executable,
//! so a run killed halfway leaves a directory shaped exactly like a finished
//! one. It did read them once, and the cost was a reader whose Obelus was shut
//! mid-install and who then had a card reading "active" over an agent nothing
//! could start, with no button on it but the one that turned it off.
//! Working out what to run happens *inside* the install, where the registry's
//! entry is in hand: an install that cannot say how to start what it installed
//! has failed. So an interrupted install is simply not an install, `activate`
//! refuses an agent with no record, and a card says "active" only for one that
//! is really there.
//!
//! `agent::home` is the one place an id from the registry becomes a path, so it
//! is the one place that checks the name, and it returns `None` for one it will
//! not make a directory of.

use std::{
    path::{Path, PathBuf},
    time::Instant,
};

pub use obelus_download::Progress;
use obelus_sink::Sink;

use super::{Agent, Distribution};
use crate::Event;

/// Installs an agent on its own thread.
///
/// Everything it has to say comes back as events: progress while it runs,
/// and once at the end with what happened. The thread owns the whole job --
/// download, checksum, unpack, or the package manager's own run -- because
/// a half-installed agent is not something the loop should have to reason
/// about.
///
/// And the last thing it does is write the record that says an agent is
/// installed: the files a package manager leaves behind are not an answer
/// to that -- `npm` writes a package's manifest before it links the
/// executable, so a run that was killed halfway leaves a directory shaped
/// exactly like a finished one. Working out what to run is part of
/// finishing, not something to be attempted later: an install that cannot
/// say how to start the thing it installed has failed, and says so where a
/// reader is looking.
pub fn spawn(agent: &Agent, root: &Path, sender: impl Sink<Event>) {
    let agent = agent.clone();
    let root = root.to_path_buf();
    obelus_runtime::handle().spawn(async move {
        let started = Instant::now();
        let outcome = install(&agent, &root, started, &sender).await;
        match &outcome {
            Ok(()) => tracing::info!(id = agent.id, "installed an agent"),
            Err(why) => tracing::warn!(id = agent.id, why, "an agent did not install"),
        }
        let _ = sender.send(Event::Installed {
            id: agent.id,
            failure: outcome.err(),
        });
    });
}

/// The whole job: fetch it, then write down what there is.
///
/// A task rather than a thread, and the two halves of it go where they
/// belong: the download only waits, so it is awaited here; `npm`, the
/// unpacking and the hashing are work, so each is a blocking job. There is
/// no `block_on` anywhere in it, which an earlier shape needed -- and that
/// shape could not be a job of its own, because `block_on` from inside a
/// worker panics.
async fn install(
    agent: &Agent,
    root: &Path,
    started: Instant,
    sender: &impl Sink<Event>,
) -> Result<(), String> {
    // Said first, so that a second Obelus asked for the same agent stops
    // here rather than running a second `npm` into the same directory.
    // Held to the end of this function and given up by being dropped,
    // however it ends.
    let _claim = super::claim(&agent.id, root)?;
    let Some(home) = super::home(&agent.id, root) else {
        return Err(obelus_i18n::install::not_a_directory_name(&agent.id));
    };
    match &agent.distribution {
        Distribution::Node { package, .. } => node(package, &home).await?,
        // `uvx` fetches the pinned version the first time it runs and
        // caches it for itself, so there is nothing to fetch here -- only
        // the record to write, which is the reader having asked for it.
        Distribution::Python { .. } => {}
        Distribution::Archive {
            archive,
            sha256,
            command,
            ..
        } => {
            download(
                archive,
                sha256.as_deref(),
                command,
                &home,
                started,
                &agent.id,
                sender,
            )
            .await?;
        }
    }

    let Some((command, arguments)) = super::command_for(agent, root) else {
        return Err(obelus_i18n::install::nothing_to_run().to_string());
    };
    super::remember(&agent.id, &command, &arguments, &agent.version, root)
}

/// Asks `npm` for a package, into this agent's own directory.
///
/// `--prefix` and nothing global: Obelus installing into a place the reader
/// shares with everything else on the machine is Obelus deciding for them.
/// And a prefix per agent, because the prefix is where npm keeps the
/// manifest -- one shared between agents would be rewritten by whichever
/// was installed last.
async fn node(package: &str, home: &Path) -> Result<(), String> {
    let (package, home) = (package.to_string(), home.to_path_buf());
    // A blocking job: `npm install` is a subprocess that reads the network
    // and writes a tree, and none of that is waiting Obelus can do
    // anything else during.
    obelus_runtime::handle()
        .spawn_blocking(move || node_now(&package, &home))
        .await
        .unwrap_or_else(|error| Err(error.to_string()))
}

/// The same, where it is allowed to block.
fn node_now(package: &str, home: &Path) -> Result<(), String> {
    std::fs::create_dir_all(home).map_err(|error| format!("{home:?}: {error}"))?;
    // Looked up rather than named, because on Windows `npm` is `npm.cmd` --
    // a file for the command processor, which `Command` will not find under
    // the bare name and could not start under the right one. Both halves of
    // that are `program`'s to know.
    let Some(npm) = obelus_program::found("npm") else {
        return Err(obelus_i18n::install::no_npm().to_string());
    };
    let (npm, first) = obelus_program::as_started_here(&npm, &[]);
    let outcome = obelus_program::without_a_window(&mut std::process::Command::new(npm))
        .args(first)
        .arg("install")
        .arg("--prefix")
        .arg(home)
        .arg("--no-fund")
        .arg("--no-audit")
        .arg(package)
        .output()
        .map_err(|error| match error.kind() {
            // The ordinary way this fails, and the one worth naming: node
            // is not installed.
            std::io::ErrorKind::NotFound => obelus_i18n::install::no_npm().to_string(),
            _ => error.to_string(),
        })?;
    if outcome.status.success() {
        return Ok(());
    }
    // The last line npm said, which is where it puts the reason.
    let complaint = String::from_utf8_lossy(&outcome.stderr);
    Err(complaint
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(obelus_i18n::install::npm_gave_no_reason())
        .trim()
        .to_string())
}

/// Fetches an archive, checks it, and unpacks it.
async fn download(
    archive: &str,
    sha256: Option<&str>,
    command: &str,
    into: &Path,
    started: Instant,
    id: &str,
    sender: &impl Sink<Event>,
) -> Result<(), String> {
    let bytes = obelus_download::bytes(archive, started, |progress| {
        let _ = sender.send(Event::Installing {
            id: id.to_string(),
            progress,
        });
    })
    .await?;

    // Hashing a download and unpacking it are work, not waiting, so they
    // go where work goes. Together, because they are one step: the check
    // is what says the bytes may be unpacked at all.
    let (archive, command, into) = (archive.to_string(), command.to_string(), into.to_path_buf());
    let expected = sha256.map(str::to_string);
    let said = id.to_string();
    obelus_runtime::handle()
        .spawn_blocking(move || {
            settle(
                &bytes,
                &archive,
                expected.as_deref(),
                &command,
                &into,
                &said,
            )
        })
        .await
        .unwrap_or_else(|error| Err(error.to_string()))
}

/// Checks a download and puts it where it goes.
///
/// Its own function because it is the blocking half of an install, and the
/// half that has to be told apart from the waiting half: everything here
/// hashes, deletes, writes or unpacks.
fn settle(
    bytes: &[u8],
    archive: &str,
    sha256: Option<&str>,
    command: &str,
    into: &Path,
    id: &str,
) -> Result<(), String> {
    if let Some(expected) = sha256 {
        if !obelus_download::hashes_to(bytes, expected) {
            return Err(obelus_i18n::install::download_does_not_match().to_string());
        }
    } else {
        // Half the registry's entries have no checksum. Not a reason to
        // refuse -- the URL came from the registry over TLS -- but worth
        // saying somewhere.
        tracing::debug!(id, "the registry gave no checksum for this one");
    }

    // Whatever was there before, gone: an archive unpacked over an older
    // one leaves both, and the older one's files are not this version.
    let _ = std::fs::remove_dir_all(into);
    std::fs::create_dir_all(into).map_err(|error| format!("{into:?}: {error}"))?;
    let program = into.join(command.trim_start_matches("./"));
    if obelus_download::is_program(bytes) {
        // The registry's `archive` is sometimes the program itself, and
        // then its `cmd` is the name to give it: there is nothing to
        // unpack, only a file to put where the command says. Which makes
        // the command a path Obelus writes to, so it stays inside the
        // agent's own directory.
        let inside = std::path::Path::new(command).components().all(|part| {
            matches!(
                part,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
        if !inside {
            return Err(obelus_i18n::install::not_inside_the_agent(command));
        }
        if let Some(parent) = program.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("{parent:?}: {error}"))?;
        }
        std::fs::write(&program, bytes).map_err(|error| format!("{program:?}: {error}"))?;
    } else {
        obelus_download::unpack(bytes, archive, into)?;
    }

    // Unpacked, and the thing to run has to be there and be runnable: an
    // archive that unpacked to something else is a failure now rather than
    // a mystery the first time the reader tries to talk to it.
    if !program.exists() {
        return Err(obelus_i18n::install::not_in_the_archive(command));
    }
    make_runnable(&program);
    Ok(())
}

/// Makes an unpacked or downloaded program executable.
///
/// A tar keeps its modes, and a zip usually does not and a bare program
/// written out never does, so this is about those two: a downloaded agent
/// that cannot be run is an install that looks finished and is not.
fn make_runnable(program: &PathBuf) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = std::fs::metadata(program) {
            let mut modes = metadata.permissions();
            modes.set_mode(modes.mode() | 0o755);
            let _ = std::fs::set_permissions(program, modes);
        }
    }
    #[cfg(not(unix))]
    let _ = program;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Agent, Distribution, Progress};

    /// An install's last act is the record that says it finished, and until
    /// it is written nothing is installed. A python one, because `uvx`
    /// fetches when it runs: there is nothing to download here, so what the
    /// test is left with is exactly the bookkeeping.
    #[tokio::test]
    async fn an_install_finishes_by_writing_down_what_it_installed() {
        let root = std::env::temp_dir().join(format!("obelus-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let agent = Agent {
            id: "py-agent".to_string(),
            name: "Python one".to_string(),
            version: "2.0.0".to_string(),
            description: String::new(),
            authors: Vec::new(),
            license: String::new(),
            website: None,
            icon: None,
            distribution: Distribution::Python {
                package: "py-agent==2.0.0".to_string(),
                arguments: vec!["serve".to_string()],
            },
        };

        assert_eq!(
            crate::installation(&agent.id, &root),
            None,
            "installed before anything ran"
        );

        let (sender, events) = std::sync::mpsc::channel();
        super::spawn(&agent, &root, sender);
        let event = events
            .recv_timeout(Duration::from_secs(5))
            .expect("the install to say something");
        assert!(
            matches!(&event, crate::Event::Installed { id, failure: None } if id == "py-agent"),
            "not a finished install: {event:?}"
        );

        let installed = crate::installation(&agent.id, &root).expect("the record");
        assert_eq!(installed.command, std::path::PathBuf::from("uvx"));
        assert_eq!(installed.arguments, ["py-agent==2.0.0", "serve"]);
        assert_eq!(installed.version, "2.0.0");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An install that another Obelus is already doing does not run twice.
    ///
    /// They share the agent's directory, and an install is a program
    /// writing a tree into it: two at once is two of them with one prefix,
    /// and the mixed tree they leave says nothing about which half is
    /// which. A python one again, because what is being tested is the
    /// claim rather than the fetching.
    #[tokio::test]
    async fn an_install_another_obelus_is_already_doing_does_not_run() {
        let root = std::env::temp_dir().join(format!("obelus-twice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let agent = Agent {
            id: "py-agent".to_string(),
            name: "Python one".to_string(),
            version: "2.0.0".to_string(),
            description: String::new(),
            authors: Vec::new(),
            license: String::new(),
            website: None,
            icon: None,
            distribution: Distribution::Python {
                package: "py-agent==2.0.0".to_string(),
                arguments: Vec::new(),
            },
        };

        // The other Obelus, holding the claim for as long as this is held.
        let theirs = crate::claim(&agent.id, &root).expect("their claim");

        let (sender, _events) = std::sync::mpsc::channel::<crate::Event>();
        let outcome = super::install(&agent, &root, std::time::Instant::now(), &sender).await;
        assert!(
            outcome.is_err_and(|why| why.contains("Another Obelus")),
            "it installed over an install that was already running"
        );
        assert_eq!(
            crate::installation(&agent.id, &root),
            None,
            "it wrote a record for an install it did not do"
        );

        // And once they are finished, it installs.
        drop(theirs);
        super::install(&agent, &root, std::time::Instant::now(), &sender)
            .await
            .expect("installing");
        assert!(
            crate::installation(&agent.id, &root).is_some(),
            "it would not install after the other one finished"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A name Obelus would not make a directory of is an install that fails
    /// rather than one that writes somewhere else.
    #[tokio::test]
    async fn an_install_under_an_impossible_name_fails() {
        let root = std::env::temp_dir().join(format!("obelus-escape-{}", std::process::id()));
        let agent = Agent {
            id: "../escape".to_string(),
            name: "Sneaky".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            authors: Vec::new(),
            license: String::new(),
            website: None,
            icon: None,
            distribution: Distribution::Python {
                package: "escape==1.0.0".to_string(),
                arguments: Vec::new(),
            },
        };
        let (sender, events) = std::sync::mpsc::channel();
        super::spawn(&agent, &root, sender);
        let event = events
            .recv_timeout(Duration::from_secs(5))
            .expect("the install to say something");
        assert!(
            matches!(
                &event,
                crate::Event::Installed {
                    failure: Some(_),
                    ..
                }
            ),
            "an install under that name did not fail: {event:?}"
        );
        assert!(!root.exists(), "it wrote something anyway");
    }

    /// A download that is the program itself is put where the command says,
    /// and one that is neither a program nor an archive is refused.
    ///
    /// Antigravity's Windows entry is `cli_windows_x64.exe` with `cmd`
    /// `./cli_windows_x64.exe`, and the update could not unpack it.
    ///
    /// Deliberate break: `settle` unpacking whatever arrived, as it did,
    /// which refuses the program by its name.
    #[test]
    fn a_program_that_is_not_an_archive_is_put_where_its_command_says() {
        let into = std::env::temp_dir().join(format!("obelus-bare-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&into);
        let program = b"MZ\x90\x00 the rest of an exe";
        super::settle(
            program,
            "https://example.invalid/windows-x64/cli_windows_x64.exe",
            None,
            "./cli_windows_x64.exe",
            &into,
            "antigravity-acp",
        )
        .expect("installed");
        assert_eq!(
            std::fs::read(into.join("cli_windows_x64.exe")).expect("the program"),
            program
        );
        // A file `write` makes is not executable, and on Linux and macOS a
        // program that cannot be run is an install that looks finished --
        // GitLab Duo and sigit ship like this there. Deliberate break:
        // `settle` no longer calling `make_runnable`.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modes = std::fs::metadata(into.join("cli_windows_x64.exe"))
                .expect("the program")
                .permissions()
                .mode();
            assert_ne!(modes & 0o111, 0, "not runnable: {modes:o}");
        }

        let page = super::settle(
            b"<!DOCTYPE html><title>Not found</title>",
            "https://example.invalid/windows-x64/cli_windows_x64.exe",
            None,
            "./cli_windows_x64.exe",
            &into,
            "antigravity-acp",
        );
        assert!(page.is_err(), "an error page was taken for the program");

        // A command that climbs out is not somewhere Obelus writes.
        let escape = super::settle(
            program,
            "https://example.invalid/agent.exe",
            None,
            "../escaped.exe",
            &into,
            "antigravity-acp",
        );
        // And it says so, rather than that an archive lacks a file when
        // there was no archive. Deliberate break: the old message back.
        assert_eq!(
            escape,
            Err(obelus_i18n::install::not_inside_the_agent("../escaped.exe")),
            "it wrote outside the agent's directory, or said something else"
        );
        assert!(!into.with_file_name("escaped.exe").exists());
        let _ = std::fs::remove_dir_all(&into);
    }

    /// How much longer, from the rate so far -- and nothing at all when
    /// there is no length to divide by, which is exactly when a package
    /// manager is doing the work.
    #[tokio::test]
    async fn what_is_left_comes_from_the_rate_so_far() {
        // Half of ten megabytes in five seconds: five more to go.
        let half = Progress {
            done: 5 * 1024 * 1024,
            total: Some(10 * 1024 * 1024),
            elapsed: Duration::from_secs(5),
        };
        assert_eq!(half.fraction(), Some(0.5));
        let left = half.remaining().expect("a rate to divide by");
        assert!(
            (left.as_secs_f64() - 5.0).abs() < 0.1,
            "not five seconds: {left:?}"
        );

        // No length: no fraction and no estimate. An invented one is worse
        // than none, because a reader plans around it.
        let blind = Progress {
            done: 1024,
            total: None,
            elapsed: Duration::from_secs(1),
        };
        assert_eq!(blind.fraction(), None);
        assert_eq!(blind.remaining(), None);

        // Nothing yet: there is no rate, so there is no estimate.
        let starting = Progress {
            done: 0,
            total: Some(1024),
            elapsed: Duration::from_millis(10),
        };
        assert_eq!(starting.remaining(), None);
        assert_eq!(starting.fraction(), Some(0.0));

        // Finished: nothing is left, rather than a number close to zero.
        let done = Progress {
            done: 1024,
            total: Some(1024),
            elapsed: Duration::from_secs(2),
        };
        assert_eq!(done.remaining(), None);
        assert_eq!(done.fraction(), Some(1.0));
    }
}
