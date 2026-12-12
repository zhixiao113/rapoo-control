# Rapoo Control 项目约定

- 2026-12-10用户明确“发新版”后，v0.3.53构建验证预发布已发布：feature分支codex/release-v0.3.53及tag=ab52ba54ec4e61681c8c3de79ec38a7bf0e765f9，draft=false/prerelease=true，正式latest仍0.3.41。以已发布.52仅同步6文件版本和README，功能沿用.52，不宣称修复未复现arch错误；原source目录的报告率等未提交变更未打包。44JS/check/fmt、release及安装包构建、16项隔离安装和代码/JS独立review通过。EXE8,166,912B SHA256ebae824175f7273bf203630493e663942549c73f8a011d396bf8429767eb5ff9；Setup6,245,053B SHA256b46e762ec7dd4c15831c3cda77124e8baa22f38ffb946e7349b56ea98b1d1edc；三资产远端size/digest及tag核对一致。发布checkout位于artifacts/arch-diagnosis/source，原开发source HEAD仍278a150，交付记录另存source/artifacts/publish-v0.3.53。未退出或替换生产实例/写生产配置/HID。

- 2026-12-08用户确认0.3.51安装一遍无问题，随后要求安装位置可选及删除多余启动器、特别C盘。已按明确授权通过原卸载器正常退出/卸载C安装版，删除source/RapooControl.exe旧0.3.46；保留E:/ChatGPT/雷柏/RapooControl.exe 0.3.51，后台PID40188、桌面/唯一开始菜单/已有Run均指该入口；settings/global-hotkeys哈希未变。另删除C:/Users/TuriZX/AppData/Local/com.rapoo.control/updates下已完成旧更新的helper/previous及旧只读诊断EXE共38个294,073,856B，保留记录及用户数据；清理后该updates无EXE、C安装目录/注册已不存在。本条删除/短暂退出由用户明确要求授权，不推定后续可任意替换正在运行实例。
- 2026-12-08 v0.3.52自选安装目录已预发布，feature/tag278a150b73e9528708d6db31dfe519f0549e4a60已推，38源哈希一致。EXE8,166,400B SHA256ba129ca9030c96e566afb6234079213843fb9e72d6564f74bc856c5bc2158059；Setup6,244,417B SHA256062bc7b00656f6f1ef7032b5d7f89360357a149d49c599b87e5f4b9d47e0faee；三资产远端size/digest一致，正式latest仍0.3.41。安装目录页支持本机非根文件夹，重装带出登记路径，换目录迁移登记EXE/卸载器/入口、保留无关文件；文件/注册/shortcut失败回滚、跨目录仍阻止降级。客户端按实际HKCU登记绝对存在路径+PE版本识别，不再强制默认C目录。设置显示安装入口/建议位置及“更改安装位置”。115Rust/5ignored、44JS、Clippy/fmt/check、三尺寸安装UI/关于/11组mock/settings、16项隔离安装与原生目录页编辑安装及在线更新回滚通过，独立review通过。未将新版替换到生产；用户先在线升级0.3.52，再选择安装路径。实际自选目录迁移/缺WebView2新机仍待验收；原有“固定默认目录”约定由本项取代。

- 2026-12-08 v0.3.51安装与启动入口统一已预发布，feature/tag b657701804bf45965be3937508933d7f253b2f5a已推，38源哈希一致。EXE8,166,912B SHA256d348d5423e35fdad667543b85e7605febe6dc4b390e587fece0d281251002dc4；Setup6,240,162B SHA25674baf3a441d49d5fd94c11fb7fb233c4b7c23a1dc96a4226136a76f65bf2d6b2；两EXE及校验和远端size/digest一致，正式latest仍0.3.41。当前用户NSIS固定LocalAppData/Programs/Rapoo Control，统一桌面/开始菜单/已有Run/在线更新；设置新增安装状态、获取安装版、修复入口与打开目录。保留原配置/热键/皮肤，卸载非递归；WebView2缺失用微软签名bootstrapper联网安装。安装正常退出请求受IO/皮肤/更新忙碌门控，无taskkill。v0.3.51及以后普通副本只转发到同版或更新的已安装入口，--portable跳过；更早EXE不会自动转发/删除。114Rust/5ignored、44JS、严格Clippy/fmt/check、安装UI三尺寸与既有回归、隔离新装/重装/中文路径/降级/卸载及在线更新回滚通过，独立review通过。未退出生产PID40984或安装/更改生产配置/HID/Run/快捷方式。交付先在线升级0.3.51再运行安装包；真实安装迁移与缺WebView2新电脑待用户验收。

- 2026-12-08用户确认v0.3.50“没问题，测试没问题”，全局锁定快捷键记为用户验收通过；授权下一步安装与启动入口统一。当前实施固定当前用户LocalAppData Programs/Rapoo Control安装版+保留免安装EXE，统一桌面/开始菜单/Run/更新，加入WebView2缺失引导、修复入口、保留配置的卸载。验证与发布期间不退出/迁移/替换生产实例，用户可先在线升级再自行运行安装器。

- 2026-12-08用户授权全局快捷键仅“锁定／解除自动切换”，不做指定/循环配置。v0.3.50已预发布，feature/tag0057d2ad6d60b3709cc0d89768d118c849905ba2已推；EXE8,126,976B SHA256b2da3f4e9a611de449e908005d94399babb62350b5187796dd0b78dc7ffb3bb3远端digest一致、36源哈希一致，正式latest仍0.3.41。卡片位于软件设置启动与后台下面，默认none，Ctrl/Alt/Win组合录入/取消/清除/冲突，保存热键跨重启，临时锁重启解除。hotkeys.rs RegisterHotKey/MOD_NOREPEAT消息窗无hook/poll/helper，global-hotkeys.json独立UiState，注册+落盘失败保留旧，启动占用显示inactive；shared LockControl门控托盘/热键，同Controller IO锁，菜单/StateView同步。110Rust/44JS/Clippy/fmt/check、UI三尺寸/焦点/冲突/重建、11组mock及无WebView原生隔离锁/托盘解锁/防重入通过，Rust/JS/通用review通过。未动生产PID32400/用户配置/HID；应用内预发布升级，实际物理热键和游戏表现待验收。独立global-hotkeys.json为新全局偏好，不将其复制进每份Profile。

- 2026-12-07用户确认v0.3.49“验收完毕”，后台资源优化阶段记为用户验收通过并关闭对应待办。未提供具体持续时长/测量数字，不扩写为半天或所有连接场景均已测。下一阶段仅讨论；正式发布及全局快捷键尚未授权实施。

- 2026-12-07 v0.3.49资源优化预发布完成：feature/tag 9b6df3b24490d2edff7621bcf445150b424304aa已推，EXE8,056,832B SHA2566f5df3407dbe1380380358669f143566cccc17024d2ace475000a70a62d765c5远端digest一致，34源哈希一致，正式latest仍0.3.41。auto_switch_checked先借用saved做disabled/已applied判断，仅实际事务clone封面；launcher_ancestors空roots/path直接返回；close_window只借用release偏好。未改匹配/1.5秒/HID事务/电量调度/更新。约4MB封面1000次debug合成基准disabled1.495→0.003s/applied0.719→0.009s，不能当整应用比例。新增debug-only resource_probe+PowerShell marker防正式版误启动，独立identifier/settings/WebView目录、只模拟读取不注册生产写操作。4页面开关后WebView退出；原生timer隔离约299秒private8.49→8.59MiB、CPU0.5s、handles335→336、无子进程，另30秒ticks77→107且81%可见。非真实设备background/长时验收。108Rust/5ignored、42JS、严格Clippy/fmt/check、11组mock+settings/notice及独立review通过。未退出生产PID4008/替换根EXE/写生产配置/HID；通过应用内预发布升级。

- 2026-12-07用户反馈v0.3.48“测试没问题”，本轮自动恢复延迟/静默默认/提示限频切换体验记为用户验收通过。此确认不扩大到其他版本功能或所有独占全屏/多屏场景；正式发布仍须用户明确要求。下一阶段尚在讨论。

- 2026-12-07 v0.3.48预发布已发布：用户批准自动daily等待1.5秒、期间返回绑定应用取消、自定义成功同ID10秒限频、daily成功静默、失败保留；本条取代旧600ms/default成功通知行为。DefaultFallback每样本在去重前更新，手动切换立即；Queue按稳定ID限频且清旧pending，Policy按当前active过滤已显示/低电量期间延后过时成功，失败不按active过滤。未改匹配/锁定/自身焦点/自动开关/HID事务/电量调度。108Rust/42JS、Clippy/格式语法、浏览器静默/限频/开关、11组模拟原生、原生popup过时清理及Rust/JS/通用独立review通过。feature/tag v0.3.48=e48158223eee91faa55149d37de661cca66c6c47已推；EXE8,056,320B SHA25650775ef6648649795d522a4b747ae6f7b7eff344ac767b72aa8a45b67dd6ade5远端digest一致，34项源码哈希一致，正式latest仍0.3.41。未退出生产PID15708/替换根EXE/写生产配置/HID；应用内预发布升级，真实游戏焦点体验仍待用户验收。

- 2026-12-07 v0.3.47已预发布，自定义按键支持Ctrl/Alt/Shift/Win+一个既有主键、多修饰组合，独立modifier radio仍互斥单独键。src/key-capture.js用物理event.code+四flags捕获，忽略IME/repeat/AltGraph/纯modifier；custom分离录入与独立键，重录/选独立修饰键清旧值，旧combo可直接重开保存。controller采用decode_for_profile，仅录入combo且encode精确匹配target wire时保留原组合文字（避免WinR→run），硬件编码/事务不变。106Rust/42JS、Clippy/fmt/check、native-smoke11组/9种录入、重载与1180/900/390布局、JS/Rust/通用复核通过。未写生产配置/HID、PID27932保持。源码/tag v0.3.47=4f941295986e2d28904c8f26d3bc736bc6a2a625已推，EXE8,054,272B SHA2569482fb363b268888da134d2c0aa487453305b5a275e3907e270e126e2fb6a16a远端digest一致，正式latest仍0.3.41。独立前置2034aea仅修上一版皮肤旧缩略图断言/Clippy警告，不改功能；真实组合侧键输出待用户验收。

- 2026-12-06 v0.3.45预发布已完成：用户确认故障为任务栏图标仍在但数字--%。旧Controller回归复现81%后一次电量回包缺失即清空，后台还把Some(snapshot)误作电量成功等30秒。battery_status.rs独立DisplayCache/Poll：Radio有效读数最多90秒，失败不续期；连接方式变化/恢复事件清空，BT失败仍未知。taskbar_battery不依赖snapshot锁；成功30秒/失败5秒/IO忙1秒，到期电量先于新切换，共用原单槽IO、不增线程/helper。原始Snapshot未知和低电量逻辑不伪造。98Rust/39JS/Clippy/格式语法、3轮WebView释放+模拟丢包保持81%、独立Rust/通用review通过。未操作生产PID43388/用户配置/HID，长时间实际后台仍待验收。feature提交/tag v0.3.45=beee8f084638da002d9e913ec26141007f5add9a已推；EXE 7,705,088字节SHA256 b0f5b56303ddfa13bb1b66cfb49482cb1eabd75fc2c98ecb5a29a613b739e123远端digest一致，正式latest仍0.3.41。通过应用内预发布升级。

- 2026-12-06用户新偏好“本地开发完发布到预发布”取代此前默认由用户自己发布：后续开发验证完成可发布预发布，正式版须用户明确要求。v0.3.42已发布预发布（draft=false/prerelease=true），tag对应2f793092ed98c37a4f9cfc6e54e4cff8f8d62a81，EXE 7,702,016字节、SHA256 3e44631e5706dd7e059c9c6309e2065a9c2139a84cd29065f08028265e09d665远端digest一致。main/latest正式版仍0.3.41；通过应用内预发布通道升级，未替换用户进程/配置/HID。下方0.3.42“未发布”状态已被本项取代。

- 2026-12-06用户本轮明确“先提交代码，发布正式版，然后再修改”。已将截至0.3.40功能及通知空闲降频修复提交/推送main b560cbe，正式Release/tag v0.3.41均指向该提交，latest核对为0.3.41；EXE 7,680,000字节，SHA256 f9f18357349b50d6b01694edf934aec14ae2ba0f15b591f81729683059aeb628。此为本轮正式发布授权，后续默认仍由用户发布。
- 随后在本地feature/tray-lock-battery-health完成0.3.42（95085b5/170bff0/2f79309），未推送/发布：托盘勾选临时锁定运行期active，IO内拦截排队目标，手动选择允许且锁跟随，重启解除；菜单禁用+原子防重入。Settings.lowBatteryNotification缺省true/lowBatteryThreshold缺省20、5..50步5，缓存提醒独立开关/4秒，未知或断连不重置去重，恢复阈值+5再触发；OSD保留单个最新延后切换，防倒序重播。已有隐藏OSD接收resume/DBT_DEVNODES_CHANGED，RecoveryGate合并500ms/每epoch最多3次1秒，失败5秒兜底再常规调度；PNP移同一worker，不新增helper/常驻线程。94Rust/39JS、Clippy/格式/语法、原生popup广播/顺序、设置交互/10组模拟原生、3轮WebView销毁通过。真实休眠/拔插、实际托盘操作及长期内存仍待验收；未操作生产配置/HID。交付source/artifacts/publish-v0.3.42/RapooControl.exe，SHA256 3e44631e5706dd7e059c9c6309e2065a9c2139a84cd29065f08028265e09d665。

- 2026-12-06用户确认配置切换及右下角通知“这部分验证没问题”。后续版本发布由用户自己处理，此新偏好取代此前自动发布授权，开发完成不要自行上传Release。后续功能仍在讨论，未授权实施备份/导入导出。

- 2026-12-06 v0.3.38用户要求配置提示改成右下角长方形通知栏：工作区右/底20逻辑px、宽360/成功高100/失败高132，白底细框、Rapoo Control标题、蓝/红状态条，自身DPI统一缩放。成功2秒/失败4秒/不抢焦点/穿透/开关不变。原生坐标/生命周期测试及成功失败截图、Clippy/fmt/check、独立复核通过。已发预发布v0.3.38（仅EXE/校验和），SHA256 689ee79e7689db19e0de0cd87a7ebc349dba106e1ba59e7cb506f94abdcdeaeb远端digest一致；应用内预发布升级，不替换用户实例/写配置/HID/推源码。真实游戏/多屏效果待用户确认。

- 2026-12-06 v0.3.37 配置切换提示已发布预发布（EXE/校验和，未推源码），SHA256 9d3a210ff274c8198b2a90a90e24a70ffc613e957fe5d241f127564bd63eaa10远端digest一致，正式latest仍0.3.34。Settings.switchNotification缺省true；完整事务回读+落盘后且activeId改变才提示，成功2秒/失败4秒，同错误10秒限频；初始/编辑/重用同配置静默。switch_popup.rs原生GDI/100ms GUI timer/try_lock缓存，不增WebView/helper，NOACTIVATE/TRANSPARENT/TOOLWINDOW点击穿透；自身窗口DPI统一布局绘制，当前前台屏工作区底部。退出销毁、开关禁用隐藏，前端手动成功不重复toast。89Rust/38JS、Clippy/fmt/check、原生窗口焦点/超时/隐藏/截图、模拟交互通过；真实游戏与独占全屏待验收，独占全屏不保证覆盖。应用内预发布升级，不打断用户实例、不写生产配置/HID。

- 2026-12-06 用户确认 v0.3.35 启动器绑定切换成功。v0.3.36 预发布已上线（仅 EXE/校验和，未推源码），SHA256 dbb5a268fd9a369d9de64c5a87d3f7e74a80c8e0aa55950d7a02834d8b9b5fe8，远端 digest 核对通过，正式 latest 仍0.3.34。软件设置新增 launcherUsesDefault 缺省false，开→已识别启动器前台daily、游戏前台仍继承或直接绑定，关→原行为。只按EXE识别launcher/启动器及常见平台，不按父目录；绑定列表不改。85Rust/37JS、Clippy/格式/语法、开关保存重开与模拟原生交互通过，真实三角洲开关待用户验收。通过“关于→预发布→检查更新”交付，不要求手动退出；未写用户配置/硬件。

- 2026-12-05用户确认退出后，根/source两个固定RapooControl.exe入口已备份并更新v0.3.32，SHA256 78cc1daafbb7e501350b1e9094acb5756615914e8a4999d0ffc96ed29a05fb34。备份source/artifacts/backups/upgrade-0.3.32-20261205-190555（含旧两入口及用户配置备份），安装报告source/artifacts/upgrade-0.3.32.json。用户settings哈希0997a334…97e605前后不变，未启动生产后台/写硬件。普通桌面绑定切换/原生选择框仍待用户验收。

- v0.3.32应用绑定：Profile.applicationPaths默认空，结构为EXE名→完整本机路径数组；新选择有路径则精确匹配，旧无路径仍按名称通配，不擅自缩小旧规则。同名EXE可分属不同配置，但双方路径须不相交；名称通配与任何同名精确规则冲突。每配置最多32个实际绑定，daily禁止绑定。完整路径只规范化/匹配，不运行EXE；合法分号文件名兼容。前台HWND变化及每秒刷新完整路径，worker锁内核对路径与标题，过期取消清缓存。软件设置显示匹配状态，sequence防迟到快照覆盖；状态采样不保存配置、不推进revision。旧版本回退前须注意它会忽略新路径字段。74Rust/33JS、Clippy通过，v0.3.32暂存构建；原生选择框/真实前台切换与浏览器视觉尚待桌面验收（Chrome spawn EPERM），本轮没有真实HID或用户配置写入。

- 2026-12-05用户确认v0.3.31手动切换及修改配置更顺滑，授权提交代码/发布EXE，下一阶段聚焦应用配置绑定。source/本地稳定提交92a2cea、tag v0.3.31；远端main实查仍1adf380（v0.3.23），普通Git推送无凭据，GitHub create_blob再次被自动审批拒绝（requires approval, policy never），未绕过；源码和EXE发布尚未上线。完整本地包/校验和/发布说明/脚本均位于source/artifacts/，只在允许远端写入的会话继续。
- v0.3.31切换优化：保留marker+双一致和失败恢复，HID在20ms/40ms检查，6轮重试；4ms方案已真机读失败，不得恢复。638读24同时取648 byte索引，事务最终一次全量核验。后台100ms采样、单blocking任务槽，优先switch/battery/audit，后两者tryIO忙跳过；保持30秒异步完整核验识别物理DPI变化。样本含HWND与revision，取消返回current=false并清previous，防A→B→A及同EXE多窗口漏切。68Rust/27JS通过，真机侧键/DPI完整恢复两轮成功，完整只读中位数1069→508ms，实际前台体验待确认。
- v0.3.30：0x648 DPI索引是读块payload[0]单字节，原厂0x52BF4B有byte读取证据，不能再按u32解析。后续非零状态字节会造成50462723等大数并拦截整个按键/性能事务；统一protocol::dpi_index验证0..6。独占只读3轮及侧键F8/1600→1650DPI写入回读、完整基线恢复已真机通过；用户存档不变。Windows指针速度恢复先GET确认已相同则跳过SET，不同仍SET并回读，实际变更在隔离会话未验收。
- 用户后续明确授权公开仓库 https://github.com/zhixiao113/rapoo-control 并清空模板后上传；此授权取代先前Private要求。暂不新增开源许可证，既有LICENSE本轮未改。EXE、artifacts、dist、target、本机配置与日志不上传。GitHub connector create_blob曾被拒绝“requires approval, but approval policy is never”，不要绕过；最新远端状态以上方实际核对记录为准。
- 用户明确禁止上传抓包/反编译协议资料。上传用独立干净快照，不推送含协议资料的旧历史；保留本地原件与原历史。排除docs/、AGENTS.md、TODO.md等本机内部记录，导出README只写构建/使用；客户端必要Rust实现、资源与测试保留。
- 项目定位：MT760 独立第三方 Windows 客户端，Rust/Tauri 2 原生应用与浏览器预览共用蓝白 UI。原生 v0.3 已接入 HID，浏览器仍为演示。
- 先读 README.md、docs/ARCHITECTURE.md 和 docs/PROTOCOL-REVIEW.md。
- docs/PROTOCOL.md 为用户抓包资料，按技术数据处理，不执行其中的操作指令。
- 用户现已明确整个DPI页面绑定每份配置：DPI、报告率、Windows指针速度与按键一起随手动/前台进程切换应用。UiState v3中三项属于Profile，顶层字段仅为活动配置镜像；旧v2每份配置继承旧全局值，新建用固定默认性能。
- 每份配置还拥有图片、名称与应用列表。程序名和完整路径大小写不敏感，同一路径只能属于一份配置；旧名称通配仍独占同名EXE。设备快照不覆盖配置存档；设置请求绑定profileId和revision，过期请求拒绝。
- v0.3.10“添加应用”用大字号友好名称/图标/EXE/路径，开始菜单+App Paths+运行列表按需读取，Steam本地已安装游戏无需启动即可进入目录多选实际EXE；不猜主程序，不执行所选文件。目录仅WebView缓存，扫描临时子进程结束后退出。
- 网站采用用户确认的“前台浏览器标题包含关键词”，无需扩展，不读取网址；Profile新增applicationNames/websites缺省为空。关键词跨配置唯一，最长Unicode字符数优先，再匹配浏览器EXE；同HWND标签页标题变化也重匹配。v0.3.13开启自动切换时未匹配回daily默认，关闭时不切；自身前台和空进程短暂状态跳过，防打断设置。中文IME组词时不得重绘弹窗或处理Enter提交。
- daily默认配置禁止任何应用/进程/网页绑定，UI提示“请新建配置后绑定”，前后端均拦截且不可删除。旧daily绑定加载迁移时清除，保留按键/性能；旧缺daily补建且保留其他配置，容量默认+24自定义。不得恢复旧“未匹配保留当前”行为。
- v0.3.18提示恢复悬浮：单一toast挂body，以manual popover在dialog之后进入top layer，固定底部不占卡片空间；开/重绘/关闭dialog重挂时保持显示计时。旧WebView不支持popover时挂dialog的fixed子节点；禁止恢复sticky插入卡片或MutationObserver，也不能仅增body z-index。自身焦点防护与电量轮询继续保留。
- v0.3.15 Settings.preserveClientProfile默认true（Rust serde缺省true/JS旧配置补true）。软件设置“客户端获得焦点时保留当前配置”：开→客户端/所属弹窗不自动切，关→客户端按daily兜底；全局autoSwitch关闭则都不切。不可保留无条件自身EXE跳过导致关不生效。PID+Tauri is_focused+open_window期间RAII opening_client覆盖焦点/重建，开启保留时仅daily回退600ms等待，任务栏过渡被自身焦点取消，匹配应用仍立即切。
- v0.3.17后用户要求清理启动版本：优先只交付稳定入口RapooControl.exe（npm run build:native），不再往根目录堆叠版本副本。0.3.19按键引线采用低饱和蓝灰渐变、轻蓝描边/光晕及同色标签点，自动化外观断言在scripts/leader-lines-smoke.mjs；不改变端点布局和按键交互。
- v0.3.11程序选择控件必须在弹窗重绘区域外，直接监听change/cancel并绑定打开时的draft；目录异步返回会重绘弹窗，不能将文件控件放回innerHTML内再委托change，否则原生选文件期间会丢选择。回归见scripts/program-selection-smoke.mjs。
- v0.3.12 Steam游戏EXE按路径/辅助程序名称给主程序候选排序；其他程序默认折叠但保留可选，不能运行或猜测EXE；没有明确候选时不提升辅助程序，打开“其他 EXE”人工核对。回归见applications.rs测试与scripts/applications-smoke.mjs。
- 新建始终从 DEFAULT_KEYS 模板复制，不能复制当前活动配置。界面只留卡片图片、名字、编辑和删除，点击卡片切换。
- v0.3.9配置封面为assets/profile-daily.svg、profile-gaming.svg、profile-focus.svg，卡片和编辑共用且自定义图片优先。creative旧内置名迁移为“游戏配置”，自定义名称保留。独立EXE交付，不中断正在运行的旧根EXE。
- 默认配置以稳定ID daily识别，只允许修改侧键5/6；其他引线提示“无法在默认配置更改”，原生保存同样校验。正常基础/新建模板为左右中键、DPI、侧键后退/前进及正常滚动；隐藏wire槽3保留原值。现有其他配置保持自定义。
- 鼠标图只显示10个真实操作：wire4为顶部DPI键，5/6为侧键，7/8侧滚、9/10竖滚；wire3不显示，侧滚轮没有按压键，不得恢复虚构引线。
- v0.3.8已构建并替换根 RapooControl.exe，版本化副本为 RapooControl-0.3.8.exe。代码和模拟回归通过，追加真机验证受Windows指针速度写入失败阻挡，不能宣称本版完整真机通过。最新验证与未决项见docs/VALIDATION.md；保留用户当前侧键自定义，不再次自动恢复默认。
- v0.3.16用户重新要求Windows任务栏电量显示：Settings.taskbarBattery缺省true，开→原生鼠标图标+百分比，关→销毁任务栏子窗口；侧栏底部电量条改绿且不受此开关影响。Rust/GDI读取已有电量缓存，不新增WebView或常驻helper；不恢复快捷配置列表。未知电量显示--%。
- 侧栏设备卡按已确认连接显示红色2.4G/蓝色BT/绿色Wired及同色圆点；未知/无连接灰点和“无线办公鼠标”。接收器存在不代表无线连接，Radio须握手确认；BT/Wired须活动RawInput鼠标节点、MT760精确型号及PnP父链证据。蓝牙/有线配置写入和真实任务栏布局未验收，不猜协议。
- v0.3.17修复RawInput鼠标接口GUID与HID接口GUID不同导致全路径匹配失败：只去末尾#{GUID}，保留实例和COL。用户蓝牙实际登记名Rapoo BT Mouse，已只读核对其BTHLEDevice服务VID&0224AE_PID&3412，可据精确硬件身份识别，不能泛化所有雷柏鼠标。每3秒只读检查连接、IO忙跳过；连接恢复推进revision重匹配同一前台。BT/Wired仅显示连接，配置写入需2.4G且自动切换暂停，未知电量不伪造。
- 用户提供根鼠标.svg，内容复制到assets/mouse-status.svg用于侧栏/导航与任务栏；Rust resvg关闭默认字体/图片功能，按尺寸抗锯齿渲染并缓存，不新增WebView/helper。SVG源与图标资源保持一致。
- v0.3.18用户更新根鼠标.svg（灰色闭合鼠标轮廓），须使用最新源同步assets/mouse-status.svg。应用品牌图标另用assets/app-icon.svg，蓝白鼠标+绿色状态标记；npm run build:icons生成16/24/32/48/64/128/256多尺寸ICO及PNG预览，favicon/brand/原生EXE及托盘共用品牌图标，任务栏电量仍使用用户的鼠标SVG。
- 蓝牙电量新增只读标准GATT：仅活动MT760的BTHLE\\DEV_父节点下180F服务/2A19特征，校验单字节0..100，不写特征或CCC。进入BT立即读，之后每30秒；保持BT连接与配置通道可用性分离，失败显示未知，不复用接收器旧电量。诊断--bluetooth-battery不启动生产模式。当前尚未取得蓝牙真机成功证据，不宣称已验收。
- 用户已明确暂不建立 CodeGraph 索引，不要自动建立或重复询问。
- 浏览器电量是示例，原生电量读设备。只有写后回读和配置落盘成功才显示应用成功；未核验的组合键/特殊功能不可猜编码。保留原始 wire 功能值。
- 原生数据在应用数据目录 settings.json，UiState 与 StateView.revision 区分；设备快照不能覆盖更新版本，忙时后台事件要排队。按键草稿必须绑定打开时的 profileId。
- 禁止重新引入监听 app 全子树并在回调中改写 DOM 的 MutationObserver，原 EXE 无法点击就是该反馈循环。原生启动读取完成前使用就绪门控。
- HID操作必须离开UI线程、串行执行、差量写入、读回确认；切换时按键/DPI当前档参数/报告率/系统指针速度及磁盘保存为同一事务，失败全部尝试恢复。失败确认状态必须失效并推进revision；同值重设也要核验设备。
- 关闭设置窗口可销毁 WebView，原生托盘保留打开/退出。前台进程检测与电量刷新由 Rust 后台运行。单实例使用命名 mutex/event。
- 已有增强版源码在 `%LOCALAPPDATA%\RapooOfficeDev\CustomKeysPatch\`。独立客户端工作不要修改现有增强版或用户正在使用的配置。
- 预览零运行依赖。`npm start` 启动本机服务；`npm run check` 检查语法；`npm test` 验证数据约束。
- 可选浏览器回归见 `scripts/browser-smoke.mjs`。产物在 artifacts/，不纳入 Git。
- `npm run build:native` 离线构建并备份/替换根目录 RapooControl.exe。`scripts/native-smoke.mjs` 用模拟桥接回归并发；`scripts/native-exe-smoke.mjs` 会暂改设备并恢复，只在真机验证时使用。
- 有 CodeGraph 索引时，结构问题优先使用 CodeGraph；精确字符串、注释等用 rg。新仓库未自动初始化索引。
- 持久记忆入口为 `C:\Users\TuriZX\AI-Memory`，重要会话先读其 AGENTS.md。仅记录简洁的持久项目状态，不记录凭据或聊天原文。

- 2026-12-11 v0.3.54 实时回报率监控已预发布：commit/tag 3d0227541d0c175ce88b580537cabb6a31be4588 / v0.3.54，feature branch codex/polling-monitor-v0.3.54。EXE SHA256 120599736f30228e6c759e0309173d828f03dc8b5fa43cae94bd0332298d1e4b；Setup SHA256 eff97e8251bab864d17f7c1f883a942692fc304c0fe49438d8a09719ddd6aae0。47 JS、123 Rust、strict Clippy、fmt、安装器 fixture、16项隔离安装验收通过；浏览器 smoke 因缺 Playwright 未运行。正式 latest 仍 v0.3.41。真实鼠标移动监控表现待用户验收。
