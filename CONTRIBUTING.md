# 贡献指南

欢迎提交 Issue 和 Pull Request。DroidNest（原 WinDroid）v1.1.1 是原生 Rust 应用（egui/eframe），没有 Electron、没有网页套壳，支持 Windows / Linux / macOS。

官网：https://droidnest.us.ci/

## 开发环境

- Rust stable（`rustup` 安装）
- Windows：`cargo build --release`，产物 `target\release\DroidNest.exe`
- Linux：`scripts/build-linux.sh`（需要 X11/Wayland + GL 开发库、OpenSSL 3）
- macOS：`scripts/build-macos.sh`（见 `docs-macos-build.md`；签名/公证需要开发者账号）
- 测试：`cargo test`

注意：`assets/` 下的二进制字体/logo 还没全部进 git，本地构建需要补齐（发布的二进制里是内嵌好的）。

## 代码约定

- 与安卓侧交互一律走 ADB 封装模块，不要在各处直接拼 adb 命令。
- 所有子进程必须隐藏窗口（`hidden_command`），不许弹黑框/控制台。
- 界面文案走 i18n，15 种语言（含 RTL）都要齐，不能一半英文一半中文；日志和应用名同样跟随界面语言。
- 改名迁移已落地：数据目录、AVD 名（`droidnest`）、共享文件夹（`DroidNestShared`）首次运行原地迁移老数据；新增内部标识一律用 droidnest，旧名只作迁移/兼容回退。
- UI：暖阳/深夜双主题、贝塞尔圆角、无发光无渐变；不要在界面里写 "Claude" 或 "Rust 版"。
