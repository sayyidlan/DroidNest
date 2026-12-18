# DroidNest v1.1.1

Android with Play Store and root — on Windows, Linux and macOS. Like WSA, but with Play Store and root.

Formerly WinDroid — renamed because it is no longer Windows-only. Website: https://droidnest.us.ci/

DroidNest is written in Rust. Native code, no Electron. Starts fast, uses little memory. The whole app is about 5 MB; the Android runtime is a separate download.

## Download

- `DroidNest.exe` — Windows app (~10 MB; README and LICENSE are separate assets on this release)
- `runtime.zip` — Windows Android runtime, about 1.49 GB (updated in this release: now bundles the Trime + rime-ice Chinese keyboard; the app and one-line installer fetch it automatically)
- `DroidNest-v1.1.1-linux-x86_64.tar.gz` — Linux x86_64 app (runtime downloads on first launch)
- `DroidNest_1.1.1_amd64.deb` — Linux Debian/Ubuntu package
- `DroidNest-1.1.1-x86_64.AppImage` — Linux AppImage, no install needed
- `DroidNest-1.1.1-macos-universal.zip` — macOS app (universal .app, Apple Silicon + Intel; arm64 and x86_64 packages also available)

## Install

1. Uninstall ApkStart first if you have it. They share the Android data and will conflict. Don't run DroidNest alongside the old version either.
2. Download `DroidNest.exe` into a folder of its own, e.g. `D:\DroidNest\` (or one-line install: `irm https://droidnest.us.ci/install.ps1 | iex`).
3. Put `runtime.zip` in the same folder as `DroidNest.exe`. DroidNest finds it on its own, unpacks it, and expands the system image. No runtime yet? The app can download it for you, with progress and integrity checks.
4. Run `DroidNest.exe` and follow the first-run guide. Pick your language first.
5. macOS: unzip, drag `DroidNest.app` to Applications. The app is ad-hoc signed (not notarized), so the first time, right-click the app and choose Open, then confirm. After that it opens normally.

## What's new in v1.1.1

- **Runtime location remembered** — once found, the runtime folder is saved and tried first on every launch, so moving `DroidNest.exe` no longer loses the runtime. You can also choose the folder yourself in Settings → Runtime & environment → Runtime location (folder picker or typed path, validated before saving, takes effect immediately).
- **Quieter log** — identical consecutive lines merge into one ×N entry, and window-enforcement actions log once per state change instead of spamming every sweep.
- **Emulator window starts on-screen** — it opens at the position you left it (clamped into the work area), instead of half off-screen until dragged back.
- **Chinese input built in** — Trime （同文） with the full rime-ice （雾凇拼音） dictionary (no slimming), installed and set as the default keyboard on first start, with 雾凇拼音 already enabled as the default schema — no setup wizard, no manual language adding; the stock Google Pinyin keyboard is removed so it no longer shows up as an option. Settings has a manual update entry that fetches the latest Trime / rime-ice from their official GitHub repos, verifies integrity and redeploys, keeping your user dictionary. First keyboard open compiles the dictionary and may take a minute. Trime and rime-ice are GPL-3.0 open source, bundled unmodified in the runtime package; source: https://github.com/osfans/trime and https://github.com/iDvel/rime-ice
- **One box style everywhere** — every card, dialog, popup, tile and settings row now shares the same radius, border and padding in both themes.
- **Smoother settings** — scrolling the settings panel no longer stutters.

Proxy note: the Lab proxy option works with a local Clash/mihomo (or other) proxy already running on your computer — DroidNest only points Android at that local port. It does not include a proxy, nodes, or a subscription, and it is not affiliated with Clash/mihomo. You provide and run your own proxy.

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

DroidNest v1.1.1 — Windows、Linux、macOS 上的安卓，像 WSA，但自带 Play 商店和 root。原名 WinDroid，因为不再只有 Windows 版所以改名。官网 https://droidnest.us.ci/

这一版用 Rust 编写。原生代码，没有 Electron，启动快，占用小。软件本体约 5MB，安卓资源包单独下载。

### 下载

- `DroidNest.exe` — Windows 软件本体（约 10 MB；说明和 LICENSE 是本发布页的单独资产）
- `runtime.zip` — Windows 安卓资源包，约 1.49GB（本版已更新：内置同文 + 雾凇拼音中文输入法；应用和一行安装会自动取）
- `DroidNest-v1.1.1-linux-x86_64.tar.gz` — Linux x86_64 版（首次启动自动下载资源包）
- `DroidNest_1.1.1_amd64.deb` — Linux Debian/Ubuntu 安装包
- `DroidNest-1.1.1-x86_64.AppImage` — Linux AppImage，免安装
- `DroidNest-1.1.1-macos-universal.zip` — macOS 版（通用 .app，Apple Silicon + Intel 都能跑；也有 arm64 / x86_64 单独包）

### 安装

1. 先卸载 ApkStart（如果装了）。两者共用安卓数据，会冲突。也别和旧版同时开。
2. 把 `DroidNest.exe` 下载到它专属的文件夹，例如 `D:\DroidNest\`（或一行安装：`irm https://droidnest.us.ci/install.ps1 | iex`）。
3. 把 `runtime.zip` 放到 `DroidNest.exe` 同一层。DroidNest 会自己找到、解压、展开系统镜像。没有资源包也可以在软件里下载，带进度和完整性校验。
4. 运行 `DroidNest.exe`，跟着引导走，第一步选语言。
5. macOS：解压后把 `DroidNest.app` 拖到「应用程序」。应用是 ad-hoc 签名、没公证，第一次打开要右键点应用选「打开」再确认，之后就能正常双击了。

### v1.1.1 更新

- **运行时位置会被记住** — 找到运行时后记住它的文件夹，之后每次启动优先用它，挪动 exe 不再找不到运行时。也可以在设置 → 运行时与环境 → 运行时位置里自己选文件夹（文件夹选择器或手动填路径，校验通过才保存，立即生效）。
- **日志不再刷屏** — 连续重复的日志合并成一条 ×N，窗口纠正动作每个状态只记一次。
- **模拟器窗口开机就在屏幕内** — 回到你上次放的位置（自动收进工作区），不再一半跑到屏幕外。
- **中文输入法内置** — 同文输入法加完整雾凇拼音词库（不瘦身），首次启动自动装好并设为默认键盘，雾凇拼音已启用为默认方案，不用过设置向导、不用手动添加语言，自带的谷歌拼音会被移除，不再出现在输入法选项里。设置里有手动更新入口，从官方 GitHub 拉最新同文/雾凇、校验完整性后重新部署，用户词库保留。第一次打开键盘要编译词库，可能等一分钟。同文与雾凇均为 GPL-3.0 开源，未经修改地包含在资源包里；源码：https://github.com/osfans/trime 与 https://github.com/iDvel/rime-ice
- **所有框统一风格** — 卡片、弹窗、应用磁贴和设置行同圆角、同边框、同内边距，两个主题一致。
- **设置滑动更流畅** — 设置面板上下滑动不再卡顿。

代理说明：实验室的代理选项是配合你电脑上已经在跑的本地 Clash/mihomo（或其他）代理用的，DroidNest 只是把安卓指向那个本地端口。它不内置代理、节点或订阅，也与 Clash/mihomo 没有关联；代理需要你自己提供并运行。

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
