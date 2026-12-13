# DroidNest v1.1.0

Android with Play Store and root — on Windows, Linux and macOS. Like WSA, but with Play Store and root.

Formerly WinDroid — renamed because it is no longer Windows-only. Website: https://droidnest.us.ci/

DroidNest is written in Rust. Native code, no Electron. Starts fast, uses little memory. The whole app is about 5 MB; the Android runtime is a separate download.

## Download

- `DroidNest.exe` — Windows app (~10 MB; README and LICENSE are separate assets on this release)
- `runtime.zip` — Windows Android runtime, about 1.36 GB (unchanged since v1.0.0, so it stays on the v1.0.0 release; the app and one-line installer fetch it from there automatically)
- `DroidNest-v1.1.0-linux-x86_64.tar.gz` — Linux x86_64 app (runtime downloads on first launch)
- `DroidNest_1.1.0_amd64.deb` — Linux Debian/Ubuntu package
- `DroidNest-1.1.0-x86_64.AppImage` — Linux AppImage, no install needed
- `DroidNest-1.1.0-macos-universal.zip` — macOS app (universal .app, Apple Silicon + Intel; arm64 and x86_64 packages also available)

## Install

1. Uninstall ApkStart first if you have it. They share the Android data and will conflict. Don't run DroidNest alongside the old version either.
2. Download `DroidNest.exe` into a folder of its own, e.g. `D:\DroidNest\` (or one-line install: `irm https://droidnest.us.ci/install.ps1 | iex`).
3. Put `runtime.zip` in the same folder as `DroidNest.exe`. DroidNest finds it on its own, unpacks it, and expands the system image. No runtime yet? The app can download it for you, with progress and integrity checks.
4. Run `DroidNest.exe` and follow the first-run guide. Pick your language first.
5. macOS: unzip, drag `DroidNest.app` to Applications. The app is ad-hoc signed (not notarized), so the first time, right-click the app and choose Open, then confirm. After that it opens normally.

## What's new in v1.1.0

- Auto-update check, one-click feedback with auto-written issue
- Clipboard sync, notification forwarding (both off by default), backup/restore
- Proxy with Clash detection, gamepad, location simulation, screen recording

Proxy note: the Lab proxy option works with a local Clash/mihomo (or other) proxy already running on your computer — DroidNest only points Android at that local port. It does not include a proxy, nodes, or a subscription, and it is not affiliated with Clash/mihomo. You provide and run your own proxy.
- Audit fixes: data safety, emulator identity, zip-slip/https, single-instance

## What's in it

- **Rust native** — no Electron, fast startup, small footprint
- **Play Store by default** — sign in and install apps like on a phone
- **Magisk root, one click** — Lab → Magisk patches automatically, no manual steps in the Magisk app. A manual fallback is in the built-in manual if auto ever fails. When Magisk asks to reboot, stop and restart Android from the DroidNest window.
- **Lawnchair** — open-source launcher, installed and set as default before Android is presented ready
- **GPU acceleration** — host GPU rendering (verified on RTX 4060), with fallbacks if a backend fails
- **Camera** — your computer webcam, front and back; virtual scene and emulated options in Lab
- **Audio** — microphone in, sound out, toggles in Lab
- **Shared folder** — `DroidNestShared` syncs both ways between your computer and Android
- **Lab （实验室）** — Google environment toggle, Magisk, shared folder, audio, camera, GPU backend, Vulkan toggle, render quality. Every switch does something real.
- **15 languages** — full UI, manual and log follow your language, including right-to-left layout for Arabic, Uyghur and Kazakh (Arabic script)
- **Two themes** — warm light and dark, auto-switching by time of day, manual override in settings
- App list with real names and icons, cached so it shows even when Android is stopped; click an app and Android starts and opens it
- Drag an APK in to install; resolution, RAM and CPU settings; max-font option
- Log hidden by default; no console windows, ever

## Honest limits

- Per-app independent windows are on the roadmap, not in this release. Android runs in its own window for now.
- Android apps live inside DroidNest only. No shortcuts are synced to your desktop or Start menu.
- First boot takes a while (runtime unpack + system image expansion). After that it's quick.

## 中文

DroidNest v1.1.0 — Windows、Linux、macOS 上的安卓，像 WSA，但自带 Play 商店和 root。原名 WinDroid，因为不再只有 Windows 版所以改名。官网 https://droidnest.us.ci/

这一版用 Rust 重写。原生代码，没有 Electron，启动快，占用小。软件本体约 5MB，安卓资源包单独下载。

### 下载

- `DroidNest.exe` — Windows 软件本体（约 10 MB；说明和 LICENSE 是本发布页的单独资产）
- `runtime.zip` — Windows 安卓资源包，约 1.36GB（自 v1.0.0 未变，仍放在 v1.0.0 发布页；应用和一行安装会自动从那里取）
- `DroidNest-v1.1.0-linux-x86_64.tar.gz` — Linux x86_64 版（首次启动自动下载资源包）
- `DroidNest_1.1.0_amd64.deb` — Linux Debian/Ubuntu 安装包
- `DroidNest-1.1.0-x86_64.AppImage` — Linux AppImage，免安装
- `DroidNest-1.1.0-macos-universal.zip` — macOS 版（通用 .app，Apple Silicon + Intel 都能跑；也有 arm64 / x86_64 单独包）

### 安装

1. 先卸载 ApkStart（如果装了）。两者共用安卓数据，会冲突。也别和旧版同时开。
2. 把 `DroidNest.exe` 下载到它专属的文件夹，例如 `D:\DroidNest\`（或一行安装：`irm https://droidnest.us.ci/install.ps1 | iex`）。
3. 把 `runtime.zip` 放到 `DroidNest.exe` 同一层。DroidNest 会自己找到、解压、展开系统镜像。没有资源包也可以在软件里下载，带进度和完整性校验。
4. 运行 `DroidNest.exe`，跟着引导走，第一步选语言。
5. macOS：解压后把 `DroidNest.app` 拖到「应用程序」。应用是 ad-hoc 签名、没公证，第一次打开要右键点应用选「打开」再确认，之后就能正常双击了。

### v1.1.0 新功能

九个新功能：

- **自动更新检查** — 启动时查 GitHub 最新 Release，有新版出横幅，按你的系统选对应平台的包下载，不会自动安装；设置里可关，也可手动立即检查
- **一键反馈** — 设置里导出脱敏日志压缩包，GitHub issue 标题和描述根据日志自动写好，检查一遍提交就行，不会自动上传任何东西
- **剪贴板同步** — 电脑和安卓双向同步文本，实验室开关，默认关
- **通知同步** — 安卓新通知转发到电脑，应用内横幅加系统通知，实验室开关，默认关
- **备份/恢复** — 安卓数据和设置导出/导入 zip，导入前校验、旧数据留备份，安卓运行时不让操作保证数据一致
- **代理 Clash 联动** — 自动检测本机 Clash 等代理端口，一键应用到安卓，也可自定义 host/port 或关闭。代理说明：实验室的代理选项是配合你电脑上已经在跑的本地 Clash/mihomo（或其他）代理用的，DroidNest 只是把安卓指向那个本地端口。它不内置代理、节点或订阅，也与 Clash/mihomo 没有关联；代理需要你自己提供并运行。
- **手柄支持** — 实验室开关，下次启动安卓生效
- **定位模拟** — 预设城市加自定义经纬度，实验室里一键应用
- **屏幕录制** — 实验室开始/停止录屏，录完自动拉回电脑并打开文件夹

修了一轮审计查出的 bug：数据安全（userdata 和设置不再误删/损坏全重置、备份导入先校验后替换、共享文件夹冲突保留副本且不跟随符号链接）、不再误杀或接管别人的模拟器、单实例锁、zip 路径逃逸和 http 降级下载堵上、恶意 APK 图标提取防爆内存、关窗死锁和同步循环重复跑修好、设置界面行统一不再溢出。

### 功能

- **Rust 编写** — 没有 Electron，启动快，占用小
- **自带 Play 商店** — 登录就能装应用
- **Magisk root 一键** — 实验室里点一下自动修补，不用在 Magisk 里手动操作。自动失败时手册里有手动容错。Magisk 提示 reboot 时，回 DroidNest 界面手动停止再启动安卓。
- **Lawnchair** — 开源启动器，安卓就绪前就装好并设为默认桌面
- **GPU 加速** — 宿主显卡渲染（RTX 4060 实测），后端失败自动降级
- **摄像头** — 电脑摄像头前后都通，实验室可切虚拟场景/模拟相机
- **音频** — 麦克风输入、声音输出，实验室可开关
- **共享文件夹** — `DroidNestShared` 在电脑和安卓之间双向同步
- **实验室** — 谷歌环境开关、Magisk、共享文件夹、音频、摄像头、GPU 后端、Vulkan 开关、渲染质量、剪贴板同步、通知同步、备份/恢复、代理、手柄、定位模拟、录屏，每个开关都是真的
- **15 种语言** — 界面、手册、日志全跟随，阿拉伯语/维吾尔语/哈萨克老字母从右往左排版
- **双主题** — 暖阳/深夜，按时间自动切换，设置里可手动选
- 应用列表真实名字真实图标，安卓停了也显示缓存，点应用自动开机打开
- 拖 APK 安装；分辨率、内存、核心数可调；最大字体选项
- 日志默认隐藏；不弹黑框

### 说清楚的限制

- 每个应用独立窗口还在路线图上，这一版没有。安卓在一个窗口里跑。
- 安卓应用只在 DroidNest 里打开，不同步快捷方式到桌面和开始菜单。
- 第一次开机慢一点（解压资源包+展开镜像），之后就快了。
