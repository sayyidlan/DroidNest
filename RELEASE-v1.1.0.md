# DroidNest v1.1.0

Android with Play Store and root — on Windows, Linux and macOS. Like WSA, but with Play Store and root.

Formerly WinDroid — renamed because it is no longer Windows-only. Website: https://droidnest.us.ci/

DroidNest is written in Rust. Native code, no Electron. Starts fast, uses little memory. The whole app is about 5 MB; the Android runtime is a separate download.

## Download

- `DroidNest-win64.zip` — Windows app (DroidNest.exe + README + LICENSE)
- `runtime.zip` — Windows Android runtime, about 1.36 GB
- `DroidNest-v1.1.0-linux-x86_64.tar.gz` — Linux x86_64 app (runtime downloads on first launch)
- `DroidNest-1.1.0-macos-universal.zip` — macOS app (universal .app, Apple Silicon + Intel; arm64 and x86_64 packages also available)

## Install

1. Uninstall ApkStart first if you have it. They share the Android data and will conflict. Don't run DroidNest alongside the old version either.
2. Unzip `DroidNest-win64.zip` (or one-line install: `irm https://droidnest.us.ci/install.ps1 | iex`).
3. Put `runtime.zip` in the same folder as `DroidNest.exe`. DroidNest finds it on its own, unpacks it, and expands the system image. No runtime yet? The app can download it for you, with progress and integrity checks.
4. Run `DroidNest.exe` and follow the first-run guide. Pick your language first.
5. macOS: unzip, drag `DroidNest.app` to Applications. The app is ad-hoc signed (not notarized), so the first time, right-click the app and choose Open, then confirm. After that it opens normally.

## What's new in v1.1.0

- Auto-update check, one-click feedback with auto-written issue
- Clipboard sync, notification forwarding (both off by default), backup/restore
- Proxy with Clash detection, gamepad, location simulation, screen recording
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

- `DroidNest-win64.zip` — Windows 软件本体（DroidNest.exe + 说明 + LICENSE）
- `runtime.zip` — Windows 安卓资源包，约 1.36GB
- `DroidNest-v1.1.0-linux-x86_64.tar.gz` — Linux x86_64 版（首次启动自动下载资源包）
- `DroidNest-1.1.0-macos-universal.zip` — macOS 版（通用 .app，Apple Silicon + Intel 都能跑；也有 arm64 / x86_64 单独包）

### 安装

1. 先卸载 ApkStart（如果装了）。两者共用安卓数据，会冲突。也别和旧版同时开。
2. 解压 `DroidNest-win64.zip`（或一行安装：`irm https://droidnest.us.ci/install.ps1 | iex`）。
3. 把 `runtime.zip` 放到 `DroidNest.exe` 同一层。DroidNest 会自己找到、解压、展开系统镜像。没有资源包也可以在软件里下载，带进度和完整性校验。
4. 运行 `DroidNest.exe`，跟着引导走，第一步选语言。
5. macOS：解压后把 `DroidNest.app` 拖到「应用程序」。应用是 ad-hoc 签名、没公证，第一次打开要右键点应用选「打开」再确认，之后就能正常双击了。

### 功能

- **Rust 编写** — 没有 Electron，启动快，占用小
- **自带 Play 商店** — 登录就能装应用
- **Magisk root 一键** — 实验室里点一下自动修补，不用在 Magisk 里手动操作。自动失败时手册里有手动容错。Magisk 提示 reboot 时，回 DroidNest 界面手动停止再启动安卓。
- **Lawnchair** — 开源启动器，安卓就绪前就装好并设为默认桌面
- **GPU 加速** — 宿主显卡渲染（RTX 4060 实测），后端失败自动降级
- **摄像头** — 电脑摄像头前后都通，实验室可切虚拟场景/模拟相机
- **音频** — 麦克风输入、声音输出，实验室可开关
- **共享文件夹** — `DroidNestShared` 在电脑和安卓之间双向同步
- **实验室** — 谷歌环境开关、Magisk、共享文件夹、音频、摄像头、GPU 后端、Vulkan 开关、渲染质量，每个开关都是真的
- **15 种语言** — 界面、手册、日志全跟随，阿拉伯语/维吾尔语/哈萨克老字母从右往左排版
- **双主题** — 暖阳/深夜，按时间自动切换，设置里可手动选
- 应用列表真实名字真实图标，安卓停了也显示缓存，点应用自动开机打开
- 拖 APK 安装；分辨率、内存、核心数可调；最大字体选项
- 日志默认隐藏；不弹黑框

### 说清楚的限制

- 每个应用独立窗口还在路线图上，这一版没有。安卓在一个窗口里跑。
- 安卓应用只在 DroidNest 里打开，不同步快捷方式到桌面和开始菜单。
- 第一次开机慢一点（解压资源包+展开镜像），之后就快了。
