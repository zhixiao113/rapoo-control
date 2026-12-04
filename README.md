# Rapoo Control

雷柏 MT760 第三方 Windows 客户端，Rust / Tauri 2 原生后台与蓝白设置界面。当前版本 0.3.19。

本仓库保存客户端源代码。可运行 EXE 通过 GitHub Releases 单独发布。不包含构建缓存、抓包资料、反编译分析文档、设备原始数据或原本地仓库历史。

## 功能

- 按键设置及多份配置，配置独立保存 DPI、报告率和 Windows 指针速度。
- 按前台应用、游戏或网页标题关键词切换配置。
- 原生托盘后台运行，关闭设置窗口可释放 WebView。
- 侧栏与任务栏电量显示、连接方式标识。

按键和性能控制当前需要 2.4G 模式。蓝牙电量读取已接入，实际兼容性仍待真机确认。

## 开发

需要 Node.js 22+、Rust 1.88+、MSVC Windows 构建工具和 WebView2。

```powershell
npm start
npm run check
npm test
node scripts/build-ui.mjs
cargo test --manifest-path src-tauri/Cargo.toml
```

浏览器预览仅演示界面，不修改鼠标设置。原生构建依赖需预先安装或缓存。

```powershell
npm run build:icons
npm run build:native
```

输出入口为 RapooControl.exe。升级前从托盘退出旧实例，关闭设置窗口不等于退出后台。

本仓库不跟踪 EXE、构建缓存、日志和本机用户配置。
