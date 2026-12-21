## 安装 agent 或主题：失败的原因，显示在它的卡片上。

could-not-download = 无法下载：{ $error }
download-interrupted = 下载中断：{ $error }
could-not-unpack = 无法解压：{ $error }
# 用下载时的名字。是什么格式由开头的字节判断，而它两种都不是——
# 可能是 `.tar.bz2`，也可能是服务器发来的错误页——所以只说它不是什么。
cannot-unpack = Obelus 无法解压 { $name }：它既不是 tar.gz 也不是 zip
download-does-not-match = 下载的文件与校验和不符
package-does-not-match = 主题包与校验和不符
wallpaper-does-not-match = 壁纸与校验和不符
wallpaper-did-not-arrive = 壁纸没有下载下来
# 冒号后面是原因。
wallpaper-did-not-arrive-because = 壁纸没有下载下来：{ $why }
not-a-directory-name = Obelus 无法创建名为 { $name } 的目录
another-is-installing = 另一个 Obelus 正在安装 { $name }
nothing-to-run = 已安装，但无法确定要运行什么
no-npm = PATH 中没有 npm
npm-gave-no-reason = npm 没有给出原因
# 运行 agent 所用的程序。
not-in-the-archive = 压缩包中没有 { $command }
# 运行 agent 所用的程序：下载的就是程序本身，而注册表要把它放到 agent 自己的目录之外。
not-inside-the-agent = Obelus 不会把 { $command } 放到 agent 自己的目录之外
# 主题文件，用它的名字。
not-in-the-package = 主题包中没有 { $file }
theme-unreadable = Obelus 无法读取下载的主题：{ $why }
not-from-the-registry = 不是从主题库安装的：{ $name }
