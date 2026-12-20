<div align="center">
  <img src="assets/logo.svg" alt="DroidNest logo" width="128" height="128">
  <h1>DroidNest</h1>
  <p><strong>带 Play 商店和 root 的安卓</strong><br>Windows / Linux / macOS — 像 WSA，但有 Play 商店和 root。</p>
  <p>
    <a href="https://github.com/sayyidlan/DroidNest/releases"><img src="https://img.shields.io/github/v/release/sayyidlan/DroidNest?label=Release&style=flat-square" alt="Release"></a>
    <a href="https://github.com/sayyidlan/DroidNest/releases"><img src="https://img.shields.io/github/downloads/sayyidlan/DroidNest/total?style=flat-square" alt="Downloads"></a>
    <img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20%C2%B7%20macOS-x64-0078D6?style=flat-square" alt="Windows · Linux · macOS">
    <img src="https://img.shields.io/badge/Android-11--17-3DDC84?style=flat-square" alt="Android 11 to 17">
    <img src="https://img.shields.io/badge/Rust-native-DEA584?style=flat-square" alt="Rust native">
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-yellow?style=flat-square" alt="License: MIT"></a>
  </p>
  <p>
    <a href="https://droidnest.us.ci/">官网</a> ·
    <a href="https://github.com/sayyidlan/DroidNest/releases">下载</a> ·
    <a href="https://discord.gg/Qmt93kEBf">Discord</a>
  </p>
  <p><a href="README.md">English</a> | <strong>简体中文</strong></p>
</div>

带 Play 商店和 root 的安卓，支持 Windows、Linux 和 macOS。
原名 WinDroid — 不再只是 Windows 版，所以改名 DroidNest。
官网 https://droidnest.us.ci/。
单个原生可执行文件，没有 Electron，没有 webview。界面用
egui/eframe，暖色编辑风格主题（暖阳浅色 / 深夜深色，
按时间自动切换）。

## 下载（v1.1.1）

在 [GitHub Releases](https://github.com/sayyidlan/DroidNest/releases)
下载（标签 `v1.1.1`）：

- Windows：[`DroidNest.exe`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest.exe)（约 11 MB）+ [`runtime.zip`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/runtime.zip)（约 1.74 GB 安卓运行时；应用/一行安装会自动取）
- Linux x86_64：[`DroidNest_1.1.1_amd64.deb`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest_1.1.1_amd64.deb)（Debian/Ubuntu）或 [`DroidNest-v1.1.1-linux-x86_64.tar.gz`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest-v1.1.1-linux-x86_64.tar.gz)（任意发行版）或 [`DroidNest-1.1.1-x86_64.AppImage`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest-1.1.1-x86_64.AppImage)（AppImage，免安装）
- macOS（Apple Silicon + Intel）：[`DroidNest-1.1.1-macos-universal.zip`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest-1.1.1-macos-universal.zip)（通用 `.app`；发布页也有 arm64/x86_64 单独包）

官网：https://droidnest.us.ci/ · 社区：https://discord.gg/Qmt93kEBf

## 安装

### Windows

**一行代码安装** — 粘贴到 PowerShell：

```powershell
irm https://droidnest.us.ci/install.ps1 | iex
```

手动安装：先卸载 ApkStart（会冲突），把 `runtime.zip` 放到
`DroidNest.exe` 同一层 — 或者不放，应用首次运行会自动下载 —
然后运行 `DroidNest.exe`。

### Linux

Debian/Ubuntu：

```sh
sudo apt install ./DroidNest_1.1.1_amd64.deb
```

任意发行版（AppImage，免安装）：

```sh
chmod +x DroidNest-1.1.1-x86_64.AppImage
./DroidNest-1.1.1-x86_64.AppImage
```

任意发行版（压缩包）：

```sh
tar -xzf DroidNest-v1.1.1-linux-x86_64.tar.gz
cd DroidNest-linux-x86_64 && ./install.sh   # 或直接运行 ./DroidNest
```

需要 KVM：`/dev/kvm` 读写权限
（`sudo usermod -aG kvm $USER`，然后重新登录），另外需要
OpenSSL 3 和桌面环境（X11/Wayland + GL；Debian/Ubuntu：
`libssl3 libgl1 libegl1 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6`）。
Windows 的 `runtime.zip` 不能在 Linux 上跑，所以首次启动时应用会
下载 Google 官方模拟器 + platform-tools + Android 14 Play 系统
镜像（约 1.9 GB，支持断点续传、大小校验），在可执行文件旁组装出
同样的 `runtime/` 文件夹。设置和安卓数据在 `~/.config/droidnest`。

### macOS

下载 `DroidNest-1.1.1-macos-universal.zip`，解压后把
`DroidNest.app` 拖到应用程序（Apple Silicon 和 Intel 都支持）。
应用是 ad-hoc 签名、未公证，首次启动需要右键「打开」确认
（Gatekeeper）。运行时下载和 Linux 一样。设置和安卓数据在
`~/Library/Application Support/DroidNest`。

## 功能

- **Rust 原生编写** — 单个原生可执行文件，没有 Electron，启动快。
- **Play 商店默认就有** — Android 14 Google Play 镜像，登录就能
  正常装应用。实验室开关可以切回纯 AOSP。
- **Magisk 一键 root** — 自动修补，可逆开关。
- **键盘** — 直接用电脑键盘在安卓窗口打字，或用系统自带屏幕键盘（谷歌拼音/Gboard）。
- **按键映射（Windows）** — 像 BlueStacks 那样把键盘按键映射成
  安卓屏幕上的点击，在设置 → 实验室里编辑；每个应用一份配置，
  还有一份「全部应用」兜底配置，当前配置会跟随安卓前台应用自动
  切换。映射可以是点按，也可以是固定 0.6 秒的长按。只有安卓窗口
  在前台时映射才生效，而且按键不会被吞掉，安卓本身照样收到按键。
  Linux 和 macOS 有编辑器、能保存配置，但按键捕获还没做。
- **安卓版本可选** — 安卓 14 是自带的；安卓 11、12、12L、13、15、16、16.1 和 17（最新版） 可以在
  设置 → 运行时与环境里下载（每个约 1.4–2.3 GB）并切换。切换前会先
  停止安卓，下载校验通过后才会动任何东西；每个版本的应用和数据
  各自独立保留、互不删除，切回来就是你离开时的样子。不过应用
  不会跨版本带过去，想在另一个版本里用就得在那边重新装。安卓
  其他版本的单独资源包还没上传到 GitHub Releases，所以现在是下载
  谷歌官方的 Play 系统镜像，再和自带的模拟器组装成该版本
  （适用 Android SDK 许可条款）。
- **实验室** — 谷歌环境开关、Magisk、共享文件夹、音频、驱动选项、
  剪贴板/通知同步、备份/恢复、代理、手柄、定位模拟、录屏、
  按键映射，都在设置里。

代理说明：实验室的代理选项是配合你电脑上已经在跑的本地 Clash/mihomo（或其他）代理用的，DroidNest 只是把安卓指向那个本地端口。它不内置代理、节点或订阅，也与 Clash/mihomo 没有关联；代理需要你自己提供并运行。

- 应用列表真实名字真实图标、拖放安装 APK、GPU 加速自动降级、
  摄像头和音频、双向共享文件夹、全屏（F11）、Lawnchair 桌面、
  浅色/深色主题按时间自动切换、16 种界面语言（含阿塞拜疆语）含 RTL 支持。

**说清楚的限制：** 每个应用独立窗口在 v1.1.1 还没做 — 应用在安卓桌面窗口
里打开，单应用窗口在路线图上。按键映射的捕获目前只有 Windows 有
（Linux/macOS 只有编辑器和保存的配置），「长按」映射是固定 0.6 秒，
不是按住不放。其他安卓版本 各自保留独立的应用和数据，切换不会删
任何东西，但应用不会在版本之间搬家。

它复用 Electron 版的运行时布局和安卓数据，所以如果你已经在用
DroidNest v0.6.18，装好的应用和数据都会保留。也可以独立使用：

- **记住 / 手选的运行时（优先）：** 找到运行时后会记住它的
  文件夹，之后每次启动优先用它，挪动 `DroidNest.exe` 也不会
  丢。也可以在设置 → 运行时与环境 → 运行时位置里自己选
  文件夹（文件夹选择器或手动填路径，校验通过才保存）。
- **同层运行时：** 把 `runtime.zip` 或解压好的 `runtime\`
  文件夹（或 `resources\runtime\`）放到 `DroidNest.exe` 同一层。
  zip 会自动解压，里面的压缩系统镜像
  （`system.img.xz`、`vendor.img.gz`、`userdata.img.gz`）会原地
  展开，进度在日志面板。不需要 Electron 完整版。
- 回退顺序：Electron `settings.json`（`runtime.dir`）、同级
  `DroidNest*` 文件夹的 `resources\runtime`、
  `%APPDATA%\DroidNest\runtime`。
- 安卓数据：`%APPDATA%\DroidNest\avd\droidnest.avd`（共享 AVD）。
- 自身设置：`%APPDATA%\DroidNest\rust-settings.json`（独立文件，
  两个版本不会打架）。

## 已实现功能（v1.1.1）

v1.1.1 更新：运行时位置会被记住（挪动 exe 不再找不到运行时），
也可以在设置 → 运行时与环境里手动选择文件夹；重复日志合并成
一条 ×N，窗口纠正动作每个状态只记一次；模拟器窗口开机就在
屏幕内、回到你上次放的位置，不再一半跑到屏幕外；所有卡片、
弹窗和设置行统一成同一种框体风格（同圆角、同边框、同内边距），
两个主题一致；设置滑动恢复流畅。阿塞拜疆语
（Azərbaycan dili）成为第 16 种界面语言，界面、手册、设置、
日志全翻译。新增按键映射（设置 → 实验室），把键盘按键映射成
屏幕点击，每个应用一份配置加一份全部应用兜底，点按或固定 0.6 秒
长按，只在安卓窗口前台时生效，按键捕获目前只有 Windows，
Linux/macOS 有编辑器和保存的配置；还可以切换安卓版本
（设置 → 运行时与环境）：安卓 14 自带，安卓 11、12、12L、13、15、16、16.1 和 17（最新版） 作为独立
运行时下载、每个约 1.4–2.3 GB，切换前先停止安卓，每个版本的应用和
数据各自独立保留、切回来原样恢复，但应用不会跨版本带过去。
其他安卓版本 的单独资源包还没上传到 GitHub Releases，所以这两个
版本现在由谷歌官方 Play 系统镜像加自带模拟器组装而成。

v1.1.0 更新（2026-12-13）：

- **自动更新检查** — 启动时查 GitHub 最新 Release，有新版出横幅，
  按系统选对应平台的包下载；设置里可关，也可立即检查。
- **一键反馈** — 导出脱敏日志 zip 并打开预填好的 GitHub issue，
  描述根据日志自动写好，检查一遍提交就行。
- **剪贴板同步** — 电脑与安卓双向同步文本（默认关，实验室里开）。
- **通知同步** — 安卓通知转发到电脑（默认关，实验室里开）。
- **备份/恢复** — 导出/导入安卓数据与设置，导入前校验、旧数据
  留备份。
- **代理联动** — 检测本机 Clash/mihomo 等本地代理，一键让安卓
  走它（说明见上方代理说明）。
- **手柄** — 检测本机手柄并启用模拟器手柄支持。
- **定位模拟** — 预设城市或自定义经纬度。
- **录屏** — 安卓录屏并拉回电脑。

同时做了一轮完整审计修复：数据安全（损坏镜像隔离不删、设置原子
保存、备份导入先校验后替换、共享文件夹冲突保留副本）、不再误杀
别人的模拟器、单实例锁、zip 路径逃逸与 http 降级防护、恶意 APK
图标提取限额、关窗死锁与同步重复运行修复、设置行界面统一。

v1.0.0 更新：

- **日志默认隐藏**；错误通过状态胶囊/卡片提示。
- **下拉框灰块根源修复**：`set_visuals` 以前只写当前解析出的
  （系统）主题槽位，egui 就回退到默认视觉（灰色 230）。现在
  浅色/深色两个槽位都写，主题偏好也固定了。
- **手册恢复详细版**（12 节，按当前功能适配），CDS 设计语言
  （柔和卡片、衬线标题）。
- **界面完整翻译**：所有用户可见文字都跟随所选语言（侧边栏、
  应用、设置、引导、对话框、暖阳/深夜主题名逐语言翻译）。
  语言选择也在设置 → 显示里。
- **手册多语言**：12 节每种语言都有。
- **15 种语言 + 正确 RTL**：新增维吾尔语、孟加拉语、印地语、
  马来语、哈萨克语（西里尔和老字母两种）、阿拉伯语。内嵌 Noto
  子集字体（阿拉伯/孟加拉/天城文/拉丁-西里尔，OFL）。阿拉伯
  文字在 `src/rtl.rs` 里预整形（表示形式 + lam-alef）并做双向
  重排，因为 egui 不会整形；布局完全镜像（侧边栏在右、文字
  右对齐、设置/引导/标题栏镜像）。单元测试 + 渲染样图验证过。
  已知限制：孟加拉/天城文连字整形（GSUB）egui 不应用 —
  能读，halant 可见。
- **运行时下载**：找不到运行时 → 「下载运行时」按钮（应用页、
  引导、设置里都有），带进度百分比、速度和大小。断点续传
  （.part + Range），静默原生下载，然后自动解压/展开到 exe
  旁边。URL 可在设置 → 运行时与环境里改；默认查 GitHub
  Release API 下载已发布的 `runtime.zip`（分片
  `runtime.zip.part-*` 资产也认）。
- **没有残缺包 bug**：每个分片都按 Release API 的精确大小 +
  SHA-256 校验（不猜最小值）；解压前查压缩包完整性；每个解出
  条目查大小；展开的镜像验证是真 ext4（魔数 0xEF53）才算就绪；
  部分/损坏状态启动时检测出来并提供修复，不会崩溃循环。
- **.zst 镜像展开**（纯 Rust ruzstd），和 .xz/.gz 一起支持，
  给瘦身运行时包用（system.img.zst / vendor.img.zst）。

更早的 v1.0.0 更新：

- **真实应用图标终于能提取了。** 0.7.4 在 APK 列表里 grep
  `ic_launcher`，但现代 APK 混淆资源名（在真 Lawnchair APK 上
  验证过：零个 ic_launcher 条目），所以每个磁贴都是字母占位。
  现在每个 APK 拉下来在宿主端解析二进制 Manifest +
  resources.arsc 定位图标（自适应图标合成），在真 Lawnchair
  APK 上用测试证明过。头几个图标成功/失败会带原因记日志。
- **应用名清理**：精选已知名字表优先于原始 dumpsys 标签
  （文件 / Google / Chrome / 通讯录 / YouTube Music…），
  长名字缩小字号而不是用 … 截断。
- **输入法明确过滤**（IME 包即使有启动器入口也排除 —
  拼音输入法不再出现）。
- **Lawnchair 自动设为默认**：如果 Lawnchair 装了但不是默认桌面
  （数据重置会回退到 Pixel），刷新时设为默认并记日志，
  固定磁贴就是 Lawnchair。
- **设置弹窗遮罩不再叠加**：遮罩层现在比卡片低一个 egui 层级
  （同层区域交互时会被抬高，遮罩就盖到卡片上，开几次整个界面
  变灰）；开着时点设置会关掉。
- **新增首次引导**：只在首次运行（已有设置文件 + 运行时的老用户
  跳过；每步都能跳过）。第 1 步选语言（默认英文；中文/Deutsch/
  Español/Français/Português/Русский/Italiano，立即应用到流程），
  然后欢迎 → 运行时设置（真实的同层部署进度，缺失时重新检测）
  → 选项（Play 商店默认开、Magisk、Lawnchair 安装、暖阳/深夜/
  自动主题 — 全部保存；Lawnchair 真的在首次开机时下载+安装+
  设为默认）→ 完成。同样的 CDS 设计语言：柔和圆角卡片、细线、
  衬线标题、双主题、无边框标题栏。
- **去掉「Rust 版」字样** — 现在就这一个版本；侧边栏底部只有
  版本号。
- **引导布局不再溢出**：步骤内容在卡片内有界滚动区，底部
  （步骤点 + 跳过/返回/下一步）固定在下方，8 种语言列表在任何
  窗口大小都不会溢出卡片或滑到按钮下面（所有步骤共用有界布局）。
- **任何地方都不弹黑框。** Lawnchair 下载以前用 PowerShell
  Invoke-WebRequest，会在引导时弹出带进度条的可见黑框。现在
  下载是原生 HTTPS（ureq + rustls 内置 Mozilla 根证书，系统证书库
  TLS 作回退），完全没有子进程，
  引导界面里显示百分比进度。剩下的每个子进程（adb、模拟器、
  taskkill、PowerShell CIM 进程列表）都走 `hidden_command`
  （CREATE_NO_WINDOW）；CIM 调用还加 `-WindowStyle Hidden`
  并静默进度。
- **先装 Lawnchair，再开机。** APK 在引导时静默预下载（显示
  进度；老用户选了但还没做首次开机设置的，启动时也下载）。
  首次开机时，Lawnchair 装好并设为默认桌面之前，安卓不呈现
  就绪状态 — 没有应用列表、没有待启动应用 — 用户永远不会先
  落到 Pixel 启动器。下载/安装失败记日志，开机继续（不会永远卡住）。
- **重跑引导**：设置 → 显示 → 「重新运行引导」回到首次引导，
  不删设置文件。
- **模拟器窗口不再被压到 DroidNest 后面。** 压到后面/宽限期
  反抬的逻辑整个删了。清扫现在只在 WS_EX_TOPMOST 被设置时
  清掉它（读回 ex-style 验证，记日志），窗口部分出屏时钳制到
  工作区内（最小移动，不动 z 序），并应用可选的「模拟器窗口
  最小化启动」。除此之外模拟器窗口和普通应用窗口一样；点应用 /
  Lawnchair 磁贴正常带到前台。

v0.7.4 更新：

- **设置控件是白卡片，不再是灰块。** 根源：egui 的
  `weak_bg_fill`（Button/ComboBox/DragValue 真正用的填充）
  从没覆盖过，下拉框和数值框就用 egui 默认灰。现在所有控件
  视觉继承 CDS 卡片语言：暖阳白色表面 / 深夜 CDS 深色表面，
  细线边框，圆角 14，不扩张，悬停加深填充 + 边框。下拉弹窗是
  白卡片（圆角 16，柔和阴影），搜索框内边距舒服。
- **窗口周围没有黑框。** 三个原因都修了：面板框架不再描整个
  窗口边缘（分隔线是单根细线），eframe 近黑的默认清屏色换成
  主题表面色，DWM 边框/标题色在双主题都设为主题表面色
  （`DwmSetWindowAttribute`）。
- **模拟器窗口：持续管控。** 匹配按标题或进程名、任意目录
  （每个候选都记标题/pid/完整 exe 路径）；WS_EX_TOPMOST 每
  300ms 清扫清掉并读回 ex-style 验证（结果记日志）；开机 +
  就绪后 15 秒 + 启动应用后 8 秒内，窗口在我们上面或占前台时
  每次清扫都降到 DroidNest 后面；位置每次清扫钳制到工作区内。
  宽限期外故意点模拟器永远不抢。每个管控动作在日志面板带
  时间戳。设置 → 运行时与环境新增逃生口：「模拟器窗口最小化
  启动」（默认关）— 模拟器最小化启动，点应用或桌面磁贴恢复。
- **应用列表显示全部，真实名字。** 可启动应用通过
  MAIN/LAUNCHER activity 查询，系统应用（Chrome、Play 商店、
  设置、Gmail…）和已装应用一起显示，没有启动器入口的输入法/
  服务（拼音 IME）不会变成磁贴。真实标签来自一次
  `dumpsys package packages` 转储（优先 zh-CN），缓存在
  `%APPDATA%\DroidNest\app-labels.json`；日志行是「共 N 个应用
  （含系统应用）」。磁贴是更大的卡片，真实应用图标从 APK 在
  设备端提取（toybox unzip，不用 aapt2，不拉巨大的 base.apk），
  缓存在 `%APPDATA%\DroidNest\icon-cache`；柔和色调衬线首字母
  占位只在提取中/最后回退时用。固定第一个磁贴是真实默认启动器
  的真实名字和图标（Lawnchair / Pixel Launcher），通过 HOME
  intent 检测 — 永远不是泛泛的「桌面」磁贴，也不在网格里重复。
  不创建 Windows 桌面/开始菜单快捷方式 — 安卓应用只从
  DroidNest 里面启动。
- **acore 崩溃循环自动修复。** 如果 logcat 显示开机后
  `android.process.acore` 反复崩溃，DroidNest 只清系统联系人
  提供者（还循环再清电话），记日志「检测到联系人进程崩溃，
  已自动修复」，每次开机一次。不碰用户应用数据；正常开机
  什么都不做。

## 已实现功能（v0.7.3）

v0.7.3 更新：

- **窗口图标修复。** 任务栏按钮和标题栏显示 eframe 默认的
  "e" 图标，因为 viewport 图标从没设置（exe 内嵌资源图标
  本来就是对的）。现在窗口用应用 logo（256×256 RGBA，来自
  `assets/logo.png`）做任务栏、标题栏和 Alt-Tab。注意：
  Windows 图标缓存很激进 — 旧图标赖着不走的话，解压到新
  文件夹（或改 exe 名）就会换新。
- **无边框窗口 + 自定义标题栏。** Windows 标题栏没了；40px
  标题栏和侧边栏表面融合，左边 logo + 衬线字标，右边低调的
  最小化/最大化/关闭（关闭悬停变 Windows 红），拖动移动，
  双击最大化，边缘/角落 6px 不可见缩放手柄。双主题都适配。
- **到处柔和圆角 + 设置弹窗。** 每张卡片、磁贴、输入框、横幅、
  对话框都用大圆角（约 20px，细线边框，柔和阴影，舒服的
  内边距）。设置是弹窗：背景变暗，24px 圆角卡片，左边导航列
  带搜索框和胶囊选择（运行时与环境/性能与资源/显示/实验室），
  右边内容行标签 + 弱化描述、控件右对齐、细线分隔，关闭 X /
  Esc / 点外面关闭。
- **界面按 CDS 设计令牌重建。** 暖阳是浅色表面阶梯
  （#f9f9f7 → #fcfcfb → #ffffff），深夜是深色阶梯
  （#0b0b0b → #151515 → #1a1a19 → #20201f），细线 alpha 边框
  （5/10/20%），陶土色 #d97757、品牌填充 #c6613f，圆角矩阵
  （按钮 8 / 面板 10 / 卡片 12 / 对话框 16 / 胶囊 999），
  分段控件带滑动拇指，6px 状态点，按钮按压缩放 0.975，
  悬停/激活动效 60–200ms。令牌值参考 MIT 许可的
  [open-claude-ui](https://github.com/Caho1/open-claude-ui)
  设计系统文档；只抄数值，不引入代码。还是只有双主题
  （暖阳/深夜），按时间自动切换，衬线标题。
- **模拟器窗口礼仪，第二轮。** 按所属进程匹配（运行时目录下的
  emulator.exe / qemu-system-*.exe，标题回退），清扫每 300ms
  一次，置顶用 SWP_NOACTIVATE 清掉，开机/启动后一次自动抢
  前台会降到 DroidNest 窗口后面，模拟器窗口首次出现时完整放进
  显示器工作区（主窗口右边放得下就放右边，否则居中）— 之后
  不再移动。日志面板报告清扫看到什么（发现模拟器窗口 /
  已取消置顶 / 位置），匹配失败看得见，不再静默。

v0.7.2 更新：

- **应用列表修复。** 根源：后台结果从不请求界面重绘（界面睡着时
  列表没人处理），`pm list packages -3` 在 PackageManager
  就绪前跑，返回 "Can't find service: package"，被解析成空
  列表且不重试。现在每个后台线程都请求重绘，查询重试约 16 秒，
  adb 错误在日志面板显示，「刷新应用」真的重跑 adb。运行时
  1 秒心跳保持界面活着。
- **模拟器窗口不再抢置顶/焦点。** Win32 清扫（原生 user32 FFI）
  运行时每秒清掉 "Android Emulator - droidnest" /
  "Extended Controls - droidnest" 窗口的 `WS_EX_TOPMOST`，
  开机完成后把 DroidNest 窗口带回前台。模拟器窗口本身保持
  可见 — 这一版它就是安卓屏幕。
- **同层运行时自动部署**（见上）：exe 旁边的 `runtime.zip`
  解压（两种布局都认：顶层 `runtime\` 文件夹或文件在根目录），
  压缩镜像原生展开（静态构建 liblzma 解 `.xz`，flate2 解 `.gz`）。
- **GPU 软件回退可见并处理。** `-gpu host` 可能静默回退到
  SwiftShader/lavapipe。开机后通过 `dumpsys SurfaceFlinger`
  读真实渲染器并显示在日志面板（实际渲染：…），连同模拟器的
  `emuglConfig_init` 行。如果硬件模式（host / angle_indirect）
  实际落在软件渲染上，回退链前进到下一个后端，而不是静默卡着。
  在不同 GPU 模式下保存的快照（包括 Electron 版之后第一次
  Rust 运行）会失效，不会把软件渲染状态带进 host 开机。
- **新界面：** 左侧边栏（应用 / 安装 APK / 设置 / 使用手册），
  应用磁贴网格「桌面」固定第一，搜索，发光状态胶囊，底部状态栏
  带可折叠日志面板，设置分组为运行时与环境 / 性能与资源 /
  显示 / 实验室。双主题：「暖阳」（暖奶油色，陶土强调 #D97757）
  和「深夜」（暖深色），默认按本地时间自动切换
  （07:00–19:00 暖阳，19:00–07:00 深夜），设置 → 显示里切换 +
  手动选择，持久化在 `rust-settings.json`。衬线展示标题：内嵌
  Cormorant Garamond（拉丁）+ Noto Serif SC 子集（中文界面
  文字）；正文是 Noto Sans SC 子集。

从 v0.7.0/v0.7.1 延续：

- 用和 Electron 版相同的模拟器参数启动/停止安卓运行时
  （`-avd droidnest`、`-no-boot-anim`、关崩溃报告、zh-CN
  区域、快速 DNS、快照规则），ADB 认证环境（`ADB_VENDOR_KEYS`
  + `ANDROID_SDK_HOME`，宿主密钥自动生成），通过
  `sys.boot_completed` 等开机，GPU 回退
  host → angle_indirect → swangle → software。
- AVD 准备：`config.ini`（Wi-Fi、摄像头、音频、关方向传感器），
  ext4 userdata 种子用模拟器自己的 qemu-img/resize2fs 扩容，
  镜像变更清数据，分辨率/GPU/内存变更快照失效。
- 应用列表带搜索，点击启动（`cmd package resolve-activity` +
  `am start`）；文件选择器或拖放安装 APK（`adb install -r -t`），
  带 adb 错误文字。
- 设置：分辨率（6 个预设，密度缩放）、GPU 模式、最大字体开关
  （每次开机后 `font_scale 1.30`）、内存/核心数。
- 退出杀干净：优雅 `adb emu kill`，taskkill 进程树，清扫只杀
  我们自己的模拟器/qemu 和精确的自带 adb.exe。开机/停止中关闭
  干净取消。
- 模拟器输出捕获到 `%APPDATA%\DroidNest\emulator.log`；
  开机失败在日志面板显示日志尾部。

注意：没有单应用窗口嵌入（见下）时，模拟器自己的窗口就是安卓
屏幕 — 启动应用在那里切换过去。

## 路线图（v1.1.1 尚未包含）

- 每个应用独立窗口（窗口嵌入/挂载，像旧 Electron 版）。在此之前
  应用在安卓桌面窗口里打开 — 这是 v1.1.1 的主要限制。

## 构建

Rust stable（rustup）。`xz2` 依赖从自带 C 源码构建 liblzma，
所以目标平台的 C 编译器要在 PATH 上。

Windows（在 Linux 上用 mingw-w64 / llvm-mingw 交叉编译）：

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# -> target/x86_64-pc-windows-gnu/release/DroidNest.exe
```

Linux：

```sh
scripts/build-linux.sh
# -> dist/DroidNest-v1.1.1-linux-x86_64.tar.gz
scripts/package-deb.sh
# -> dist/DroidNest_1.1.1_amd64.deb
scripts/package-appimage.sh
# -> dist/DroidNest-1.1.1-x86_64.AppImage
```

macOS（在 Mac 上；签名见 `docs-macos-build.md`）：

```sh
scripts/build-macos.sh
```

测试：`cargo test`（解析器、i18n 完整性、zip 布局、ext4 种子、
进程所有权规则、Google 仓库 XML）。

## 目录结构

- `src/main.rs` — egui 界面（侧边栏、磁贴、主题）+ 应用状态机
- `src/platform.rs` — 各系统路径、二进制名、时钟、文件管理器
- `src/runtime.rs` — 运行时发现/部署（含 Linux/macOS 上 Google 组件）、AVD/config.ini
- `src/emulator.rs` — 模拟器参数/环境、启动、等开机、GPU 回退
- `src/adb.rs` — adb 封装（包、启动、安装、渲染器、字体缩放）
- `src/winfix.rs` — Win32 置顶清扫（其他系统空操作）
- `src/procutil.rs` — 隐藏启动、杀进程树、退出清扫（taskkill / SIGKILL，CIM / /proc / ps）
- `src/userdata.rs` — 最小 ext4 种子
- `src/settings.rs` — 设置 + Electron settings.json 读取
- `assets/` — logo、图标、子集字体、Cormorant Garamond

改名迁移：数据目录、AVD（`droidnest`，模拟器窗口标题同步）和
共享文件夹（`DroidNestShared`）首次运行自动原地迁移 — 老用户
安卓数据、设置和文件都不丢。改名后第一次开机是冷启动
（快照失效）。

## 许可证

MIT。基于 WinDroid 项目（Electron 版，其本身 fork 自
ApkStart，MIT），署名保留在 LICENSE 里。与 Microsoft 或
Google 没有关联。

内置的第三方开源组件按各自许可证分发：Lawnchair
（Apache-2.0）在首次运行时从其官方发布下载。
