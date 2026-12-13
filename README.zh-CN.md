<div align="center">
  <img src="assets/logo.svg" alt="DroidNest logo" width="128" height="128">
  <h1>DroidNest</h1>
  <p><strong>带 Play 商店和 root 的安卓</strong><br>Windows / Linux / macOS — 像 WSA，但有 Play 商店和 root。</p>
  <p>
    <a href="https://droidnest.us.ci/">官网</a> ·
    <a href="https://github.com/sayyidlan/WinDroid/releases">下载</a> ·
    <a href="https://discord.gg/Qmt93kEBf">Discord</a>
  </p>
</div>

原名 WinDroid — 不再只是 Windows 版，所以改名 DroidNest。
官网 https://droidnest.us.ci/（GitHub 仓库改名进行中，旧链接会跳转）。

Rust 原生编写，没有 Electron。启动快，占用小。单个可执行文件，
安卓运行时单独下载。

## 下载（v1.1.0）

[GitHub Releases](https://github.com/sayyidlan/WinDroid/releases)：

- Windows：[`DroidNest-win64.zip`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.0/DroidNest-win64.zip) + `runtime.zip`（约 1.36 GB 安卓运行时）
- Linux x86_64：[`DroidNest_1.1.0_amd64.deb`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.0/DroidNest_1.1.0_amd64.deb)（Debian/Ubuntu）或 [`DroidNest-v1.1.0-linux-x86_64.tar.gz`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.0/DroidNest-v1.1.0-linux-x86_64.tar.gz)（任意发行版）或 [`DroidNest-1.1.0-x86_64.AppImage`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.0/DroidNest-1.1.0-x86_64.AppImage)（AppImage，免安装）
- macOS（Apple Silicon + Intel）：[`DroidNest-1.1.0-macos-universal.zip`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.0/DroidNest-1.1.0-macos-universal.zip)（通用 .app）

## 安装

Windows 一行代码（粘贴到 PowerShell）：

```powershell
irm https://droidnest.us.ci/install.ps1 | iex
```

手动：先卸载 ApkStart（会冲突），把 `runtime.zip` 放到
`DroidNest.exe` 同一层 — 或者不放，应用首次运行会自动下载 —
然后运行 `DroidNest.exe`。

Linux：Debian/Ubuntu 用 `sudo apt install ./DroidNest_1.1.0_amd64.deb`；
其他发行版用 AppImage（`chmod +x DroidNest-1.1.0-x86_64.AppImage && ./DroidNest-1.1.0-x86_64.AppImage`，免安装）或解压 tar.gz 后 `./install.sh`（或直接 `./DroidNest`），需要
`/dev/kvm` 读写权限；首次运行自动下载 Google 官方模拟器 +
Android 14 Play 镜像。

macOS：解压后把 `DroidNest.app` 拖到应用程序。ad-hoc 签名未公证，
首次右键「打开」确认；运行时首次启动自动下载。

## 功能

- **Play 商店默认就有** — 登录就能装应用
- **Magisk 一键 root** — 实验室里点一下全自动；手动容错写在内置手册里
- **Lawnchair** — 开源启动器，安卓就绪前装好并设为默认
- **GPU 加速** — host GPU 渲染，失败自动降级
- **真摄像头** — 电脑摄像头前后都通；音频、共享文件夹都有
- **实验室** — 谷歌环境、Magisk、共享文件夹、音频、相机、驱动/Vulkan、渲染质量、剪贴板/通知同步、备份/恢复、代理、手柄、定位模拟、录屏，每个开关都真实生效

代理说明：实验室的代理选项是配合你电脑上已经在跑的本地 Clash/mihomo（或其他）代理用的，DroidNest 只是把安卓指向那个本地端口。它不内置代理、节点或订阅，也与 Clash/mihomo 没有关联；代理需要你自己提供并运行。
- **15 种语言** — 界面、手册、日志、应用名全跟随，含阿拉伯语/维吾尔语/哈萨克语（老字母）从右往左排版
- **双主题** — 暖阳/深夜，按时间自动切换，设置里可手动

改名迁移：数据目录、AVD（`droidnest`，模拟器窗口标题同步）
和共享文件夹（`DroidNestShared`）首次运行自动原地迁移，
老用户安卓数据、设置和文件都不丢；改名后第一次开机是冷启动。

## 许可证

MIT。基于 WinDroid Electron 版（其本身 fork 自 ApkStart，MIT），
署名保留在 LICENSE 里。
