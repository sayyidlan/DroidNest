//! 使用手册（中文）— 详细版，按当前版本真实功能写。

pub static MANUAL: &[(&str, &str)] = &[
    (
        "1. 30 秒看懂 DroidNest",
        "DroidNest 是 Windows、Linux 和 macOS 上的安卓子系统：一个完整的 Android 14 在模拟器里运行，自带 Play 商店，可以 root。\
         应用只在 DroidNest 里打开和管理，不会往桌面塞一堆快捷方式——这点和老式模拟器不一样。\n\n\
         你要做的事只有三件：① 第一次把运行时包准备好（下载或手动放，见第 2 节）；② 点「启动安卓」等状态变绿；\
         ③ 在应用页点图标打开应用，或把 APK 拖进来安装。关掉 DroidNest 窗口会自动停掉模拟器并清理进程，一个不留，不用手动杀。",
    ),
    (
        "2. 安装与首次启动",
        "DroidNest 本体只有一个可执行文件（几 MB）。真正干活的是运行时包（约 1.35 GB，里面是模拟器 + Android 14 系统镜像），二选一准备：\n\n\
         方式 A（推荐）：第一次打开走引导，选好语言后在「安卓运行时」那一步点「下载运行时」。下载支持断点续传，\
         中途关掉再打开会接着下；下完自动校验完整性、解压、展开系统镜像，全程不用你管。\n\n\
         方式 B：手动把 runtime.zip 或解压好的 runtime 文件夹放到 DroidNest 程序同一层，再点「重新检测」。\
         运行时文件夹找到后会被记住，之后挪动程序也不会丢；也可以在设置 → 运行时与环境 → 运行时位置里自己选。\
         已经装过旧版 DroidNest 的不用准备：旧运行时和安卓数据会被自动找到并共用，已装应用不用重装。\n\n\
         首次部署要几分钟（解压 + 展开 3 GB 系统镜像），这是正常的一次性成本。之后每次开机大约一分钟内。\n\n\
         Linux / macOS：Windows 的运行时包在那边跑不了（模拟器二进制不同），应用内下载会改下 Google 官方的模拟器、platform-tools 和对应架构的系统镜像（约 1.9 GB），组装成同样的 runtime 文件夹。Linux 需要 KVM：你要有 /dev/kvm 的读写权限（一般是 sudo usermod -aG kvm $USER 后重新登录）。苹果芯片 Mac 跑 arm64 镜像，Intel Mac 和 Linux 电脑跑 x86_64 镜像。设置和安卓数据在 ~/.config/droidnest（Linux）或 ~/Library/Application Support/DroidNest（macOS）。",
    ),
    (
        "3. 日常使用",
        "启动：点「启动安卓」，或直接点任意应用图标（会自动先开机再打开）。状态变成「运行时已就绪」后，应用页会列出全部应用——\
         包括系统应用（Chrome、Play 商店、设置等），每个都是真名字、真图标。第一个磁贴是默认桌面 Lawnchair（开源启动器），点它进安卓主屏幕。\n\n\
         安装应用：把 APK 文件拖到 DroidNest 窗口任意位置松开，或在「安装 APK」页点「选择 APK 文件」。安卓没启动会自动先开机。\
         装完应用页自动刷新。\n\n\
         停止：点「停止」，或直接关 DroidNest 窗口。模拟器、QEMU、adb 相关进程会被全部清理，不会后台偷跑。\n\n\
         搜索：应用页上方搜索框按名字或包名过滤。\n\n\
         打字：直接用电脑键盘在安卓窗口里打，或者点屏幕键盘（系统自带谷歌拼音/Gboard）。",
    ),
    (
        "4. 运行时包：下载、校验与修复",
        "下载为什么慢：运行时包约 1.35 GB，从 GitHub 下载。界面会显示百分比和速度。网络断了不用怕——已下载的部分保留，\
         再点下载会从断点接着下，不会从头来。\n\n\
         校验：下载完成后 DroidNest 会按官方公布的大小和 SHA-256 校验每一部分，校验不过的文件不会拿去解压，\
         会提示你重新下载。解压后还会检查系统镜像是否完整展开，确认无误才算就绪。不会出现「装了一半开机报错」的情况。\n\n\
         自定义地址：设置 → 运行时与环境 → 运行时下载地址。留空用官方 GitHub Release；也可以填自己镜像的 runtime.zip 直链。\n\n\
         修复：如果运行时损坏或部署中断，下次打开会检测出来并提示重新下载/重新检测，不会反复崩溃。手动修复就是删掉 exe 同层的 runtime 文件夹，再下载一次。",
    ),
    (
        "5. 设置说明",
        "设置分四组，左上角搜索框可以按关键词找：\n\n\
         运行时与环境：看运行时状态和位置、重新检测、下载运行时、改下载地址；「模拟器窗口最小化启动」开机后先把安卓窗口收起来，点应用时再打开。\n\n\
         性能与资源：GPU 渲染（host 最快，黑屏时换 swangle/software）、内存、核心数。改完重启安卓生效。内存建议 4 GB 起，电脑内存大可以给 8 GB。\n\n\
         显示：分辨率（密度自动联动，字不会变小）、最大字体、主题（暖阳/深夜/自动）、界面语言、重新运行引导。\n\n\
         实验室：Magisk 一键 root、共享文件夹等实验功能，后续版本加入。",
    ),
    (
        "6. 主题与语言",
        "主题只有两套：暖阳（浅色）和深夜（深色）。默认按电脑时间自动切换（07:00–19:00 暖阳，其余深夜），\
         也可以在设置 → 显示里关掉自动、手动选。\n\n\
         界面语言 16 种：English、中文、Deutsch、Español、Français、Português、Русский、Italiano、ئۇيغۇرچە、বাংলা、हिन्दी、\
         Bahasa Melayu、Қазақша、قازاقشا、العربية、Azərbaycan dili。在引导第一步选，或随时在设置 → 显示 → 语言里改，立即生效。\
         阿拉伯语、维吾尔语、哈萨克语（老字母）是右向左排版，整个界面会镜像：侧边栏去右边、文字右对齐。",
    ),
    (
        "7. 画面与性能",
        "流畅的关键是 GPU 渲染走 host（直接用你的显卡）。日志里「实际渲染」一行如果写着你的显卡型号（比如 RTX 4060），就是对的；\
         如果写 SwiftShader/lavapipe，说明在用 CPU 软件渲染，会卡——DroidNest 会自动换后端重试，也可以手动在设置里改 GPU 渲染。\n\n\
         分辨率越高越吃显卡。1080×1920 是默认档；电脑弱可以降到 720×1280，画面照样清楚还更流畅。\
         字体太小就开「最大字体」，开机自动把安卓字体调到最大。\n\n\
         开机慢先查硬件加速：BIOS 里 Intel VT-x / AMD SVM 要打开，Windows 功能里「Windows 虚拟机监控程序平台」要勾上（改完重启电脑）。\
         没有加速也能跑，只是慢几倍。",
    ),
    (
        "8. 常见问题：装不上应用",
        "安装失败时日志会写原因，对照处理：\n\n\
         INSTALL_FAILED_NO_MATCHING_ABIS：应用只有 ARM 库。镜像自带 ARM 转译层，64 位 ARM 应用一般能装；纯 32 位 ARM 应用装不了，找 64 位版。\n\n\
         INSTALL_FAILED_UPDATE_INCOMPATIBLE / 签名不一致：先在安卓里卸载旧版再装。\n\n\
         INSTALL_FAILED_VERSION_DOWNGRADE：已装更高版本，不能降级覆盖，先卸载。\n\n\
         INSTALL_FAILED_INSUFFICIENT_STORAGE：安卓空间不够，删点应用或清理电脑磁盘。\n\n\
         INSTALL_PARSE_FAILED_NO_CERTIFICATES / INVALID_APK：APK 损坏或没下完，重新获取。\n\n\
         应用装上了但一打开就闪退：多半是 32 位 ARM 应用（如旧版微信）在 64 位镜像上加载不了 32 位库，装 64 位版即可；\
         少数应用带反模拟检测，在任何模拟器里都跑不了，属于限制不是故障。",
    ),
    (
        "9. 常见问题：开机与连接",
        "一直「启动中」：第一次开机要展开镜像和初始化数据，几分钟正常。超过十分钟没好，打开日志看最后几行，把日志发给作者。\n\n\
         adb 显示 offline / 未授权：多半是旧快照里的授权状态。DroidNest 开机前已自动准备好授权，正常不会弹「允许 USB 调试」——\
         那个框在模拟器里根本不会出现，不用去找。反复 offline 就停掉运行时重新启动；还不行就清空安卓数据（删 %APPDATA%\\DroidNest\\avd）再开，应用需要重装。\n\n\
         提示模拟器已在运行 / 同一 AVD：旧进程没退干净。关掉 DroidNest，等几秒再开；或在任务管理器结束 emulator.exe、qemu-system-x86_64.exe、adb.exe。不要和旧版 DroidNest 同时开，两个共用同一份安卓数据会打架。\n\n\
         窗口跑到屏幕外或顶到最上层：DroidNest 会自动把模拟器窗口拉回屏幕内并取消置顶。想让它开机先藏起来，开设置里的「模拟器窗口最小化启动」。",
    ),
    (
        "10. 常见问题：画面、声音、摄像头",
        "黑屏/花屏：设置 → 性能与资源 → GPU 渲染，依次试 swangle、software，重启安卓。显卡驱动太旧也会这样，去厂商官网更新驱动。\n\n\
         没声音：先确认 Windows 输出设备没静音，再确认安卓里媒体音量不是 0。DroidNest 音频双向通（扬声器 + 麦克风），\
         应用里录音没声先看安卓的应用权限里麦克风有没有给。\n\n\
         摄像头：默认用电脑摄像头（webcam0），在实验室里改。找不到摄像头时自动用模拟摄像头。虚拟场景也在实验室里，但需要房间素材。\n\n\
         联系人进程报错（android.process.acore keeps stopping）：DroidNest 开机后会自动检测并修复，不用手动清数据。",
    ),
    (
        "11. 数据与目录",
        "安卓数据（已装应用、账号、文件）在 %APPDATA%\\DroidNest\\avd，设置在同目录 rust-settings.json，\
         模拟器原始日志在 %APPDATA%\\DroidNest\\emulator.log。运行时在 DroidNest.exe 同层的 runtime 文件夹。\n\n\
         备份：复制 avd 文件夹就是备份全部安卓数据。换电脑：把 DroidNest.exe、runtime 文件夹和 avd 文件夹一起拷过去即可。\n\n\
         卸载：删掉 DroidNest.exe 和 runtime 文件夹；想连安卓数据一起清，删 %APPDATA%\\DroidNest。没有注册表残留，没有后台服务。",
    ),
    (
        "12. 获取帮助",
        "反馈问题时附上日志最有用：主界面右下角「日志」打开后截图，或把 %APPDATA%\\DroidNest\\emulator.log 发出来。\
         说清三件事：你点了什么、看到了什么、期望什么。\n\n\
         渠道：官网 windroid.us.ci、GitHub 仓库 sayyidlan/WinDroid 的 Issues、Discord 社区（官网页脚有链接）。\
         DroidNest 开源免费、无广告，作者业余时间维护，回复可能慢一点。",
    ),
    (
        "13. Magisk root：全自动，和手动容错",
        "全自动（正常情况）：启动安卓，打开设置 → 实验室，打开 Magisk root，点一次「用 Magisk 修补」。DroidNest 会自己下载官方 Magisk 应用、装好、并修补 ramdisk —— Magisk 里不用做任何步骤。日志说修补好的 ramdisk 已保存后，重启安卓：root 就生效了，日志还会确认 Magisk 版本。之后实验室开关控制 root 开关；关掉就用原版 ramdisk 开机。\n\n自动修补失败时：DroidNest 会自己切到手动容错并打开 Magisk。它已经把两个文件放进安卓的下载文件夹：/sdcard/Download/boot.img 和 /sdcard/Download/ramdisk.img。在 Magisk 里点「安装」→「选择并修补一个文件」→ 选 boot.img →「开始」。不要选 ramdisk.img：模拟器的 ramdisk 是裸压缩包，不是 boot 镜像，Magisk 会报 Unable to unpack boot image。boot.img 是把同一个 ramdisk 包成 boot 镜像，Magisk 才能修补。Magisk 修补完，DroidNest 会自己从下载文件夹取走 magisk_patched-*.img，提取修补好的 ramdisk 并保存 —— 你只要重启安卓。\n\n还失败？看日志最后几行：没网就是 Magisk 下载失败（联网后重试）；安卓没运行就先启动安卓再点修补。这里不会砖：坏的修补在保存前就会被拒，关掉开关永远用原版开机。\n\n注意：Magisk 提示 reboot（重启）时，不要在安卓里重启。回到 DroidNest 界面，手动停止安卓，再重新启动 —— 这样重启 root 才生效。",
    ),
];
