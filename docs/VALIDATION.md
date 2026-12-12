# 原生客户端验证记录

## v0.3.52 自选安装位置与入口清理（2026-12-08）

- feature/tag278a150b73e9528708d6db31dfe519f0549e4a60已推并发布预发布：https://github.com/zhixiao113/rapoo-control/releases/tag/v0.3.52 。EXE8,166,400B SHA256ba129ca9030c96e566afb6234079213843fb9e72d6564f74bc856c5bc2158059；Setup6,244,417B SHA256062bc7b00656f6f1ef7032b5d7f89360357a149d49c599b87e5f4b9d47e0faee；两EXE/校验和远端size/digest、38源哈希核对一致，正式latest仍0.3.41。
- 115Rust通过/5ignored、44JS、严格Clippy/fmt/check；新增自选中文空格目录识别测试，实际PE正向分支执行但未运行PE。安装UI支持实际路径/更改位置入口、1180/900/390、关于、11组native mock、settings回归通过。Rust/UI/安装器独立review通过；安装器HIGH“注册/入口失败仍删旧程序”已修复并回归。
- artifacts/installer-smoke.json共16项隔离通过：新装重装、中文路径、hash/shortcut、拒绝未登记目标EXE、锁旧卸载器导致迁移失败恢复、锁目标shortcut触发注册已写入后回滚、成功迁移清旧程序/保留无关文件、无/D重装记住自选路径、同目录/跨目录阻止降级及卸载保留。Fixture独立注册表/标记/目录，跳过生产Run/桌面/退出请求；TEST_MODE完成页不提供运行客户端选项。
- artifacts/installer-directory-smoke.json验证原生向导真实目录页可编辑，选择E盘artifacts新目录后注册与载荷hash正确，完成无客户端启动，Fixture已卸载。GetFullPathNameW确保未创建目录也可正常规范化；使用内建InstallDirRegKey保留/D优先级。在线更新成功/启动失败回滚独立验证通过。
- 用户先实际验收0.3.51安装，随后明确要求删除多余启动器及C副本。通过原卸载器正常退出原C生产PID37536并清理其程序目录/安装注册，删除source旧0.3.46，保留E根0.3.51并启动后台PID40188；修复桌面/唯一开始菜单/已有Run到E根。settings.json/global-hotkeys.json前后SHA256一致；用户数据保留。按同一清理要求移除C AppData/updates中无运行进程使用的38个已完成旧更新/只读诊断EXE，释放294,073,856B，更新记录保留。证据source/artifacts/entry-cleanup-*.json。
- v0.3.52只发布未替换运行中的E根程序；实际自选目录迁移、缺少WebView2的新电脑仍待用户验收。

## v0.3.51 安装与启动入口统一（2026-12-08）

- feature/tag b657701804bf45965be3937508933d7f253b2f5a已推并发布预发布：https://github.com/zhixiao113/rapoo-control/releases/tag/v0.3.51 。38项源码哈希一致；EXE8,166,912B SHA256d348d5423e35fdad667543b85e7605febe6dc4b390e587fece0d281251002dc4，Setup6,240,162B SHA25674baf3a441d49d5fd94c11fb7fb233c4b7c23a1dc96a4226136a76f65bf2d6b2，校验和文件含两EXE。三个远端资产size/digest一致，draft=false/prerelease=true，正式latest仍0.3.41。构建及远端核对清单位于source/artifacts/publish-v0.3.51。
- 114Rust通过/5ignored、44JS、严格Clippy/fmt/check；安装页面命令与独立于UiState、1180/900/390布局、快捷键/设置/关于及11组native mock回归通过。Rust/UI/安装器独立review问题修复后通过。
- 生产安装器只生成未执行。installer-smoke.ps1使用独立ProductName/注册表/标记的Fixture安装器，不注册生产Run/桌面/开始菜单，不触发生产安装退出事件；最终d348…载荷复验新装、同版重装、中文空格路径、准确哈希、快捷方式目标、99版夹具拦截降级、卸载注册及保留无关文件。artifacts/installer-smoke.json生产修改=false。
- --prepare-installation在单实例与HID前分流；命名事件单测只使用独立名称。安装退出门控测试拒绝IO/皮肤/更新忙碌；启动入口版本比较测试防较新副本降级到旧安装版。在线更新资产选择测试确认存在Setup时仍取RapooControl.exe；update-install-smoke.ps1隔离成功及启动失败回滚通过。
- 未退出生产PID40984、未替换根EXE、未安装生产固定目录、未修改生产配置/HID/Run/快捷方式。真实安装迁移与缺少WebView2的新电脑仍待用户验收；先在线升级0.3.51，再从软件设置获取安装器。v0.3.50全局热键已由用户本轮明确验收通过。

## v0.3.50 锁定全局快捷键（2026-12-08）

- 已提交推送feature/tag0057d2ad6d60b3709cc0d89768d118c849905ba2并发布预发布；EXE8,126,976B SHA256b2da3f4e9a611de449e908005d94399babb62350b5187796dd0b78dc7ffb3bb3远端size/digest一致，36源哈希一致，latest正式0.3.41。artifacts/publish-v0.3.50；未退出/替换生产PID32400（Documents旧路径映射）或写用户配置/HID。

- 用户范围仅“软件设置→全局快捷键→锁定／解除自动切换”，不增加指定/循环配置快捷键。默认未绑定、快捷键跨重启保留，运行期锁重启解除，独立global-hotkeys.json不影响按键/DPI存档。
- 110Rust通过/5ignored、44JS、严格Clippy/fmt/check；nativefixture验证Windows真实注册/占用、set新组合冲突保持旧、持久化失败撤销新注册、startup占用未生效说明、非空重启恢复/清除、旧WM_HOTKEY失效。未注入系统键盘或写HID。
- scripts/global-hotkey-smoke.mjs通过录入保存/重开/取消/清除/冲突/无效组合清draft、状态广播及重建/保存后焦点、1180/900/390截图；11组native-smoke和settings-runtime/switch-notice回归通过。Rust/JS/通用三项独立review通过。
- debug --lock-hotkey-smoke隔离验证无WebView时WM_HOTKEY走共享入口、同轮双触发只锁一次、菜单同步、托盘入口解除、热键再次锁定、generation=3，profile设置未落盘。artifacts/lock-hotkey-smoke-4144/result.json ok=true。真实物理按键/游戏环境仍待用户升级后验收。

## v0.3.49 后台资源优化（2026-12-07）

- 合成debug基准，约4,139,586B封面/1000次，无HID或落盘：旧disabled1.4954362s/applied0.7193791s；借用后0.0025516/0.1763284s，加空继承快速返回后0.0029132/0.0088632s，复跑0.0016599/0.0077653s。仅该路径，不能当全应用CPU/硬件延迟比例。artifacts/resource-optimization-benchmark.json。
- debug隔离实例4轮profiles/keys/skins/settings，每次关闭后WebView子进程退出；最后约298.7秒原生timer观察private8,900,608→9,007,104B（8.49→8.59MiB）、CPU累计0.5s、handles335→336、末尾无子进程。另复核版106秒验证ticks77→107、电量81%仍alive/visible；未测真实设备background的长时占用。artifacts/resource-probe-soak.json、resource-probe-final.json、resource-optimization-results.json。
- 108Rust通过/5ignored（新增显式无硬件benchmark）、42JS、严格Clippy/fmt/check、11组模拟原生/settings/switch-notice回归及Rust/通用/JS独立review通过。probe脚本传v0.3.48正式EXE在启动前按marker拒绝。初轮旧PowerShell Get-Content字符串元数据造成稀疏采样，修正ReadAllText后重跑；不采用旧稀疏样本判断每秒趋势。
- 预发布v0.3.49 tag/feature提交9b6df3b24490d2edff7621bcf445150b424304aa，EXE8,056,832B、SHA2566f5df3407dbe1380380358669f143566cccc17024d2ace475000a70a62d765c5远端digest一致，34项源码哈希一致，正式latest仍0.3.41。未关生产PID4008/替换根EXE/写生产配置/HID；应用内预发布升级。实际设备电量/自动切换及更新后长期占用继续待验收。

## v0.3.48 自动切换防抖与静默默认（2026-12-07）

- 已提交/推送feature分支及tag v0.3.48=e48158223eee91faa55149d37de661cca66c6c47；Release prerelease=true/draft=false，正式latest仍v0.3.41。EXE8,056,320B、SHA25650775ef6648649795d522a4b747ae6f7b7eff344ac767b72aa8a45b67dd6ade5，34项源码哈希及远端两个资产size/digest核对一致；本轮Rust/JS/通用独立review通过。交付source/artifacts/publish-v0.3.48，通过应用内升级。

- 108 Rust通过/4 ignored、42 JavaScript通过，严格Clippy/格式/语法通过；Rust独立review无阻塞。1500ms临界、同游戏返回取消、默认稳定ID静默、自定义改名/跨配置10秒限频及失败保留均有回归。
- 原生popup隔离测试验证恢复daily隐藏正在显示的成功，以及低电量期间丢弃已延后成功；不写HID。浏览器smoke验证静默默认、分配置限频/到期/开关及说明文字；11组模拟原生和设置持久化回归通过。截图source/artifacts/switch-notice-settings.png。
- 本轮未写生产配置或真实鼠标，未退出/替换用户运行实例。真实游戏Alt+Tab/短暂点击其他窗口的体验待应用内预发布升级后验收；1.5秒为调度门槛，设备事务仍需实际完成时间。

## v0.3.38 右下角通知栏（2026-12-06）

- 配置提示改为360逻辑px宽、成功100/失败132高的白色长方形卡片，距当前屏工作区右/底各20px；标题/正文、蓝红状态条，所有尺寸/文字按自身窗口DPI缩放。
- 原生窗口测试通过：追加右/底坐标断言，保留不抢焦点/穿透/超时及开关隐藏/销毁断言；成功截图source/artifacts/switch-notice-native.png、失败截图switch-notice-failed-native.png已核对。Clippy all-targets、fmt/check、JS语法及独立原生复核通过。只改变布局和文字说明，没有重复运行硬件事务回归。
- v0.3.38预发布已上传EXE及SHA256SUMS，EXE7,672,320字节，SHA256 689ee79e7689db19e0de0cd87a7ebc349dba106e1ba59e7cb506f94abdcdeaeb远端digest一致、draft=false/prerelease=true。源码/EXE/前端哈希与构建清单核对一致。未替换运行实例、未写生产配置/HID、未推源码。真实游戏/多屏待验收，独占全屏覆盖限制仍保留。

## v0.3.37 配置切换提示（2026-12-06）

- 新增switchNotification缺省true，事务硬件回读+磁盘保存完成后仅实际activeId变化发成功提示；失败显示原因，同错误10秒限频。偏好编辑、同配置重用、启动初始化静默。
- 89 Rust通过/4 ignored、38 JS通过，Clippy all-targets/fmt/check通过；原生窗口测试验证显示不改焦点、TRANSPARENT/NOACTIVATE/TOOLWINDOW样式、命中穿透、超时隐藏、关闭开关隐藏及销毁，截图source/artifacts/switch-notice-native.png已核对。
- Chrome模拟原生设置默认/保存/重开、10组native交互通过（旧native-smoke脚本data-key限定button的artifacts副本）；浏览器演示关闭提示、同配置不提示、手动显示名称通过。独立Rust/JS复核提出混合DPI裁字、预览忽略开关两点，已修正并复审通过。
- 最终v0.3.37预发布EXE 7,671,808字节，SHA256 9d3a210ff274c8198b2a90a90e24a70ffc613e957fe5d241f127564bd63eaa10，GitHub远端digest一致、draft=false/prerelease=true；正式latest仍0.3.34。source/artifacts/native-build-0.3.37.json源码哈希和dist前端已核对。只上传EXE/校验和，无源码推送。
- 未启动生产实例/替换用户入口/写用户配置或HID；真实游戏前台切换、混合屏和独占全屏覆盖尚待用户验收，独占全屏不保证显示。

## v0.3.35 启动器继承与正在运行应用列表（2026-12-06）

- 用户三角洲配置只绑定delta_force_launcher.exe/startup_runner.exe完整路径；此前仅前台EXE匹配，游戏EXE变化即daily。新增运行时真实父子链继承，优先级网页/显式应用→最近绑定祖先→daily；不自动修改用户存档或猜游戏文件名/目录。PID+创建时间防复用，深度24、快照8192上限，每秒只查绑定根及子树路径/时间，父退出只保留先前实证链。
- 正在运行仅显示MainWindowHandle非0且标题非空的应用，以中文/原有窗口标题展示并搜索，已安装条目同路径合并running/windowTitle/icon；手动选择同路径不丢运行元数据。移除前端list_processes全量调用，保留旧IPC兼容。应用列表/Steam/手动选择仍可用。
- 83 Rust普通测试/4忽略、36JS、语法/fmt/Clippy全目标零警告通过。新增多层启动/父退出/PID复用、显式游戏优先/浏览器不继承/无关daily、规则解析期间切窗不触发HID测试；applications-smoke增加窗口中文搜索与隐藏后台条目，Chrome spawn EPERM未实际执行视觉回归。
- 独立审查发现并已修：祖先查询与前台路径绑定，解析后写前再次核对，返回current再次核对；手动条目覆盖目录元数据。实际三角洲没有运行、CIM权限拒绝，未取得真实游戏祖先链；服务代启、受保护路径、父程序在首次采样前退出等无法证实关系的情况不猜匹配，需用户将实际游戏主程序同样绑定。未写真实鼠标或用户配置。

## v0.3.33 关于与应用内更新（2026-12-05）

- 实现在 source/，关于入口位于电量上方，接入原生 update_status/check_updates/download_update/cancel_update/install_update 及固定项目外链。只在用户操作时访问固定 GitHub Releases API；正式版排除草稿与预发布，预发布通道包含正式版，语义版本比较阻止降级。2026-12-05 GitHub 只读 API 实查最新 v0.3.23，低于本地 v0.3.33，本轮不发布/推送远端。
- 自动下载仅接受该仓库精确 tag/RapooControl.exe URL、100KB–128MiB、GitHub SHA256 digest；TLS 校验保持开启、禁止 HTTPS→HTTP、检查最终主机，流式下载有大小/时间上限，取消/失败清 part。下载/检查不依赖 WebView，状态 sequence 防迟到。日志按纯文本转义。未知/缺摘要发布不会自动安装。
- 安装先串行锁定设备与皮肤操作，关闭编辑草稿后明确确认；当前 EXE 副本作短暂 helper（无 shell/提权/服务），私有 job ticket 校验父进程路径与原哈希、ready 握手后 app.exit。helper 等实际父退出，原程序备份到同目录、校验后通过同卷 rename 原子替换，启动新版本并核对 PID/版本/哈希确认，失败恢复旧程序。配置/皮肤数据目录不更改。成功备份移入私有缓存。旧 v0.3.32 首次升级仍需手动退出一次。
- 79 项 Rust 普通测试通过、4 项硬件/外部上游跳过，36 项 JS 通过，Clippy 全目标零警告；新增摘要/PE架构/截断/篡改/通道/版本与更新UI状态回归。scripts/update-install-smoke.ps1 对独立副本实际执行正常替换和新程序失败回滚，原哈希恢复一致（artifacts/update-install-results.json），不启动生产模式或写真实鼠标/用户配置。
- 限制：当前受限环境真实 WinHTTP 请求 GitHub 失败 0x80072F99（TLS），保留证书验证；浏览器 Chrome spawn EPERM，本轮新增交互只有模块测试，不能宣称本版在线端到端或桌面更新验收。此前 about 页面截图为 UI 预览证据，不是本版联网证据。原生更新安全复审请求已发，环境切换后无法继续取回独立 agent 结果，未宣称复审通过。
- 交付：`source/RapooControl.exe` 与 `source/artifacts/release/RapooControl.exe` 为 v0.3.33，7,582,720 字节，SHA256 `c5a6ae7b79b840f9fd70cf77901a8c5c3731cc7fa3bbfaa3f00afb3cb7cd09ff`。清单 `source/artifacts/native-build-0.3.33.json` 的本轮前后端源码字段全部核对；source旧稳定入口已备份，根旧v0.3.32 PID40076仍运行未替换、未终止。外部记忆库本轮访问拒绝，待写内容保存在根 `artifacts/memory-update-v0.3.33.md`。

## 关于页面预览（2026-12-05）

- 实现在独立 `source/`：`src/about.js`、`src/about.css`，现有 `app.js`/`index.html` 接入。侧栏“关于”独立置于底部电量卡上方；介绍/当前版本/更新通道与入口、FAQ、开发者 GitHub 联系、开源声明，无鸣谢区。当前源码版本 0.3.32，未为本次页面预览重编译或替换 EXE。
- 更新区明确标记“界面预览”，最新版本为“尚未检查”；点击检查只显示未接入说明，不联网、不下载、不替换。发布页与仓库为固定 HTTPS 外链；原生外链行为及真正更新流程未验收。MIT 说明依据现有 LICENSE，主要直接依赖版本依据 Cargo.lock、许可依据本机对应 crate Cargo.toml；不宣称完整依赖清单。
- `scripts/about-smoke.mjs` Chrome 浏览器检查通过：入口顺序、FAQ 状态跨重绘、通道选中、检查提示、日志开合、往返软件设置、390px 无横向溢出、无远程请求/页面错误；截图为 `source/artifacts/about-desktop.png`、`about-details.png`、`about-mobile.png`。语法/33 项 JS 测试、diff 格式及独立 JS 审查通过。
- 用户追加的 2.4G 后台电量 `--%`、打开 UI 恢复问题仍需对最新原生版本复核。早期只读生命周期试验出现“仍有隐藏初始 WebView”及异常设备快照，未视为真实电量成功证据；不能用仅绘制 `--%` 的窗口存活测试代替真实百分比验证。

## v0.3.32 应用路径绑定（2026-12-05）

- 独立source仓库新增applicationPaths；两个同名EXE可按不同安装目录分属不同配置，旧无路径绑定按原名字通配。前后端检查路径/EXE一致、作用域冲突/占用者、32个容量和daily限制，合法分号名称兼容。手动程序改Windows原生多选获取真实路径；Steam仍按实际候选选择，目录按路径保留同名条目。不启动所选程序，不猜游戏主进程。
- 软件设置新增应用匹配状态，区分active/held/pending/switching/error/disabled/unavailable/unknown；仅已确认Radio配置可显示active。状态独立sequence拒绝迟到事件/StateView，更新不改变配置revision或写盘。前台每100ms采样，路径每秒/换HWND刷新；IO锁内再次确认完整路径/标题，取消失效缓存。原有600ms daily回退与自身焦点保护不变。
- 最终74项Rust普通测试通过、4项真实硬件/网络默认忽略；33项JS、语法检查、cargo fmt及Clippy --all-targets -D warnings通过。新增同名路径分离、通配冲突、序列化保留按键/性能、错误路径、多选解析与32边界、状态确认/去重/序号/通道/unknown、实际主窗口/子窗口/所属弹窗的进程路径查询等回归。两轮独立Rust/JS复核通过，无未解决阻断项。
- 更新applications-smoke与program-selection-smoke：原生Promise选择、异步目录重绘、取消/迟到结果、保存路径、同名第二安装与陈旧状态。但Chrome启动被spawn EPERM拒绝，浏览器/视觉和实际原生选择框仍未验收，不等同于上述单测通过。普通桌面需确认选择框焦点/关闭、多窗口、Steam真正游戏EXE、网页同HWND标题变化与真实配置切换体验。
- 最终暂存EXE为source/artifacts/release/RapooControl.exe，版本0.3.32、7,458,304字节，SHA256 78cc1daafbb7e501350b1e9094acb5756615914e8a4999d0ffc96ed29a05fb34；构建manifest核对EXE与核心前后端/匹配模块源码一致。EXE --catalog只读扫描成功：265应用、5个Steam游戏、0 warnings、0无效路径。当前用户3份配置只读升级校验成功，按键/性能一致，文件SHA256 0997a3346caf71044732ddbd31f7ec3fa7ff82d4e2bf186a2f4cdc782197e605读取前后相同。证据source/artifacts/application-bindings-0.3.32-validation.json；扫描文件含本机路径，继续忽略不上传。
- 用户随后确认“已退出”，根/source固定RapooControl.exe已统一v0.3.32（7,458,304字节），两入口哈希均匹配上述暂存构建。替换前成功独占打开两EXE确认无文件占用；旧入口和当前settings.json备份到source/artifacts/backups/upgrade-0.3.32-20261205-190555。配置SHA256替换前后仍0997a3346caf71044732ddbd31f7ec3fa7ff82d4e2bf186a2f4cdc782197e605。报告source/artifacts/upgrade-0.3.32.json，未自动启动生产后台，普通桌面选择框/绑定切换仍待验收。
- 本轮未写HID或用户settings.json，未自动推送或发布GitHub，外部记忆库无写权限未改。

## v0.3.31发布整理（2026-12-05）

- 用户确认手动切换及修改配置更顺滑，明确授权提交代码和发布EXE；下一阶段为应用配置绑定。
- 独立source仓库本地提交92a2cea7d2561b343f26a755e10f68c5f6552bec，带注释tag v0.3.31。43个变更文件，合计80个跟踪源码/资源文件约2.97MB；不含内部docs/AGENTS/TODO、抓包、反编译资料、EXE、target/dist/artifacts或用户设置。README乱码修正，移除公开源码注释中的本机反编译地址，仅保留必要实现；既有LICENSE未修改。发布范围及本机脚本独立复核通过。
- 整理后再次验证68项Rust、27项JS与语法/格式通过；EXE重新从该源码构建。新增本地source ZIP和git bundle，bundle verify通过。发布脚本先确认同目标仓库main/tag（含annotated tag解析）对应HEAD，使用draft上传并核对附件大小后发布。
- GitHub只读实查远端main仍1adf380（v0.3.23）；普通push因当前会话无登录凭据失败，GitHub create_blob被自动审批拒绝“requires approval, but approval policy is never”。未绕过，不宣称远端提交或Release成功。完整待发布文件与说明留在source/artifacts/，用户当前运行EXE未替换/终止。外部记忆库无写权限未改，项目AGENTS/TODO及本记录已更新。
- 最终待发布EXE 7,419,904字节、SHA256 763ed8ae9454cb99f94cc94dfe5fc1d3b9fd32d56f37e54d7cace5f5c60f4327；源码ZIP 2,386,835字节，不含排除项，校验和及bundle/发布说明齐全。状态文件source/artifacts/publication-v0.3.31-status.json。本次仅注释和说明整理后重新构建，用户当前正在运行的原v0.3.31入口保留，无需为发布包重新测试硬件写入。

## v0.3.31 配置切换与后台调度优化（2026-12-05）

- 根据v0.3.30代码审查两项P2，已实现20ms/40ms有限响应轮询、合并DPI表/索引读取、最终整体验证；marker及双次稳定回包、独占串行与完整失败恢复均保留。
- 后台任务异步单槽，采样100ms；电量只读电量，完整配置核验低优先级单独执行，忙时跳过且不排过期目标。锁内复查前台，完成revision在同一锁内捕获。同应用多窗口取消任务误吞后续切换问题经独立审查发现后修正，HWND已纳入采样去重。
- 最终68项Rust普通测试通过，4项真实硬件/网络默认忽略；新增早就绪响应耗时预算、错包不立即重发、有界超时、合并字段解析、忙时电量刷新跳过及保留配置确认、断开失效、过期目标、后台采样继续/不排队、多窗口身份及A→B→A取消重试回归。Clippy所有目标零警告、格式、前端语法和27项JS通过。独立Rust和code-reviewer复核通过，两项取消任务漏切均已修正，无未解决阻断项。
- 用户退出PID39388后，4ms实验读取出现0x600/0x638无法稳定回包，新4ms2882ms失败、旧40ms1204ms成功，立即停止写入测试并调整至20ms。随后连续3次只读2146/538/528ms均成功；首轮包含重试，不隐藏该数据。证据source/artifacts/early-poll-validation.json和20ms-poll-validation.json。
- 20ms策略focused真机侧键F8/2400→2450DPI写入、最终全量核验及完整基线恢复连续两轮通过（每轮约2.98s，包含额外重复核验和恢复）。报告source/artifacts/native-key-dpi-roundtrip.json记录prepare/applyAndVerify/restore耗时；实际用户settings.json与备份SHA256均3ace79345ba9604d688615579442e74c54cd693fbbd3d4052bab89f2ea12153d。未改用户配置或Windows速度。
- 同条件各三次EXE只读命令（包含启动及完整读取）全部成功：v0.3.30为1858/1055/1069ms，v0.3.31为910/508/508ms；中位数1069→508ms，减少52.48%。报告source/artifacts/configuration-read-benchmark.json，标记DeviceSettingsWritten=false及UserSettingsUnchanged=true。这不是实际前台切换整链路耗时。focused第二轮prepare832ms、apply+最终verify503ms、完整restore+verify1303ms，含通信重试，未套用模拟预算宣称毫秒级切换。
- 最终根/source两个固定入口已备份并统一v0.3.31，7,419,904字节，SHA256 8c7d5eb1a955956e90795c6c92a88dab6ef98c586063a90328f4024606e9c9c7。构建清单核对EXE及前端/controller/HID/protocol/main/Tauri配置一致，补记auto_switch源哈希。最终根EXE独立--dump再次成功（11键、索引3、2400DPI、250Hz、99%），原用户配置哈希仍一致；报告source/artifacts/release-0.3.31-read-check.json。未自动启动生产后台，实际前台连续切换/物理DPI重匹配/后台长期CPU内存由用户桌面会话继续验收。外部记忆库无写权限未改，项目AGENTS/TODO/架构及验证记录已更新。

## v0.3.30 DPI索引解析根因与真机闭环（2026-12-05）

- 用户退出旧版后曾打开暂存v0.3.29（PID34616），日志同样报DPI档位50462723，证明并非仅旧版入口导致。根/source固定入口仍为0.3.28；自启指向旧C路径根入口，C是E的有效映射。桌面“雷柏自定义按键”快捷方式则指向已有官方增强版，本轮不改它。
- 原厂只读取0x648负载第一个字节，原u32解释错误将相邻02 03状态字节合入，阻断整个配置事务。0x52BEC7、0x52BF10、0x52BF4B/4F确证，详见PROTOCOL-REVIEW.md。改为独立字节字段解析且拒绝>=7，不写索引或相邻状态。
- 用户确认退出新版后，debug --configuration-read-check独占三次连续成功：11键、索引3、1600DPI、125Hz、Windows速度12、电量99。报告source/artifacts/configuration-read-check.json。
- focused真机测试使用生产prepare_transfer/apply_transfer/verify_hardware，临时将side5设F8及当前DPI1600→1650，目标完整回读成功，随后恢复完整11键/DPI块/报告率/索引/系统速度并回读通过。报告source/artifacts/native-key-dpi-roundtrip.json：passed=true/deviceRestored=true。用户settings.json与工作区备份哈希均为314e0720cd8fe1daab0350762b8fd081d717ca4f8b1acfa970d515845b965c9f。
- 首次真机恢复中，无变化Windows速度被无条件SET，隔离会话API返回false/error0，虽键位/DPI已恢复仍报告失败；现恢复先GET，相等即确认，不同或GET失败仍尝试SET+GET。修正后focused闭环通过。真正改变Windows速度在当前隔离会话未验收，不能宣称全性能真机通过。
- 核心代码及原厂字节宽度经独立Rust审查无阻断项；普通59项Rust与27项JS通过，4项真实硬件/外部网络默认忽略；focused真机项另显式运行通过。固定入口待最终构建校验后统一0.3.30，用户原配置及官方增强版不修改，外部记忆库无写权限未改。
- 最终离线构建并核对源码清单，根/source两个固定入口均已备份后更新为0.3.30，7,399,424字节，SHA256 6b546d991ff42e530cdc805462d1ecb7e7dff41ad9c99500eff5ca8e86f553e7。source旧0.3.23额外EXE已移入artifacts/backups，避免误开；未改官方增强版快捷方式。直接从根交付EXE执行只读--dump亦成功，索引3、1600DPI、125Hz、11键；报告source/artifacts/release-0.3.30-read-check.json。交付后用户settings.json哈希仍与备份相同，未启动生产后台。

## v0.3.29 按键/DPI失效调查（2026-12-05，待真机验证）

- 实际开发目录 E:/ChatGPT/雷柏/source；旧 C 路径仍映射同一文件，C/E 入口 v0.3.28 SHA256相同（905d6daba981bffcd98b395fdc5ec8760637cc9862371ec81c5c4bd080f92164）。设置仍为原 AppData settings.json，未发现目录迁移导致存档丢失。
- 日志出现无效DPI档位、档位在操作期间改变、0x638回读不一致及恢复失败。历史只读 trace 证实 status=1 也可能是上条命令回包；0x648 的 02 00 02 03 仍可能含未解释元数据，不断言仅错包导致。
- 已实现命令响应头匹配、设备信息marker+双次一致配置读取、精确配置集合独占、写前异常快照拒绝及同句柄恢复。恢复测试在设备打开失败时仍尝试恢复 Windows 指针速度。当前仅校验活动DPI槽，保留其他槽与未知字节。
- 58项Rust普通测试通过，3项真实硬件/外部网络测试忽略；27项JS测试在 --experimental-test-isolation=none 下通过，常规 npm test 受子进程 spawn EPERM 限制。语法检查及Clippy全目标零警告通过。审查发现的恢复路径及非活动槽限制均已修正并复核。
- 新增 debug --configuration-read-check：单实例门控、独立不存在的设置路径、三次只读配置，不启动生产后台或写设备设置；报告 artifacts/configuration-read-check.json。尚未执行：用户旧后台 PID3348仍在运行，需托盘退出以隔离验证，未强行终止。
- 当前未写真实按键/DPI/用户配置，不能宣称修复真机通过。0.3.29只暂存修复包，验证后再更新根固定入口；外部记忆库不在可写范围，未改。
- 修复包 source/artifacts/release/RapooControl.exe 已离线构建，7,399,936字节，SHA256 2d1d541ad3762c218951044402d5276ff9acacf11bee16bb851f559af218ca74。构建清单的EXE/controller/HID/protocol/main/前端/Tauri配置哈希均核对一致，根/source固定入口仍保留0.3.28，未替换用户运行中的文件。

## v0.3.28 任务栏电量紧凑布局与逐像素透明（2026-12-05）

- 用户反馈v0.3.27图标/文字粗糙且相距过远。移除color-key与低分辨率ClearType，改为预乘RGBA图标/文字合成与UpdateLayeredWindow ULW_ALPHA；字体400字重、4倍灰度遮罩缩采样，无背景、无描边。裁剪图标左右透明边距，内容自适应宽度，30px高时图标与文字4px间距。
- 仅缓存当前电量与高度的Frame，后台每秒只在值/尺寸改变时重绘；原生DIB/DC/字体归还，维持点击穿透、不激活、释放WebView继续刷新。无额外WebView/进程，不访问真实设备或用户配置。
- 54项Rust普通测试/3项忽略、27项JS、Clippy全目标零警告通过。新增22/30/40高度与未知/0/81/100%的透明边距、半透明覆盖、预乘颜色、间距断言；原生fixture对子窗口实际上传alpha surface并验证多尺寸。预览source/artifacts/taskbar-alpha-81.png已查看；桌面实际Explorer外观尚待用户确认。

- 最终v0.3.28已构建并备份替换根/source两个稳定入口，版本与SHA256一致；7,398,400字节，SHA256 905d6daba981bffcd98b395fdc5ec8760637cc9862371ec81c5c4bd080f92164。构建器解析的物理工作区为E:/ChatGPT/雷柏；原C路径仍可访问，未在本轮执行搬迁。\n\n## v0.3.27 任务栏电量无背景与细线鼠标（2026-12-05）

- 按用户要求移除任务栏电量浅色圆角背景与边框，保留图标和百分比。沿用原生 GDI 黑色 color-key 透明层，SVG 空白区域改为同一透明键，不再预合成浅色方块；不增加 WebView 或轮询。
- 独立 assets/mouse-taskbar.svg 保留原鼠标外轮廓比例，线宽从约102缩为64；导航侧栏继续使用用户原 mouse-status.svg。百分比位置、后台刷新与开关不变。
- 现有5项任务栏回归通过，包括SVG尺寸/空白像素/抗锯齿、原生窗口点击穿透/不激活、销毁和定时器。此轮只改外观，不读取或写入真实鼠标配置。构建与最终交付结果待追加。

## v0.3.26 后台电量轮询与独立缓存（2026-12-05）

- 用户确认任务栏 pill 存在但仅后台运行时百分比显示 `--%`，打开设置页即恢复；连接为 2.4G。定位发现原后台首次电量读取延后30秒且位于前台配置切换之后，配置命令失败时该轮永远不会读电量。另发现通用 HID 事务仅检查状态字节，可能接受上一次命令的成功回包；实际重复只读曾交替观察到0/100，证明旧读数不能作为本次电量证据。此前 v0.3.25 生命周期测试只检查独立 timer 保留窗口，未覆盖真机电量数据流。
- 改为后台循环启动即读取，且先于前台配置切换；Radio 初始化/握手后先执行独立电量命令，再读按键/DPI。电量请求严格校验响应状态、长度回显和0–100百分比，旧命令回包不匹配时重试。配置读取/切换失败只清除“配置已应用”及配置快照，不抹掉独立观测到的连接/电量；下一次设备读取失败或断开仍将电量清空，不保留过期百分比、不虚构值。
- Tauri 默认窗口设为 `create:false`，`--background` 真正不创建隐藏主 WebView。显式打开设置仍按需创建；关闭后可释放 WebView，原生电量 timer/缓存持续工作。
- 自动化测试：53项通过、3项忽略；前端27项、语法检查通过。Windows隔离会话没有 Explorer Shell_TrayWnd，因此不能在此进程验证 pill 实际绘制。设备报告在连续探测中出现旧回包，严格匹配修改已由单元测试覆盖；修改后不继续争用鼠标，不宣称获得稳定真机百分比或显示验收。本轮未写键位/DPI/配置或用户 settings.json。
- v0.3.26 源码与稳定入口正在构建；最终 SHA256 与根入口替换结果以本节后续追加记录为准。本轮不自动终止/替换运行中的旧客户端。

## v0.3.25 释放设置页面后任务栏电量消失（2026-12-05）

- 用户当前根 EXE 为 v0.3.22。只读检查确认 `releaseWindow=true`、`taskbarBattery=true`，进程存在但主窗口和任务栏电量 HWND 都不存在。旧显示刷新位于设备通信/前台切换循环尾部，可能被阻塞；隔离测试中手动刷新窗口跨 WebView 销毁可存活，不能把 WebView 销毁本身当作已证实的 Win32 销毁原因。
- 改为 GUI 线程原生 message-only 窗口和 WM_TIMER 独立驱动，每秒读取 Controller 缓存；saved/snapshot 双 try_lock 忙时立即返回、保持已有显示，避免 GUI 等待设备或落盘。保留电量开关、未知电量 --%、点击穿透及退出清理；没有新增线程/WebView/helper。
- debug-only `--taskbar-lifecycle-smoke` 不注册 Controller/HID/指针命令，测试主窗口在屏幕外显示且不激活。连续 3 轮真正销毁 WebView，任务栏 HWND 仍有效可见，自动 tick 继续递增；状态忙时保留；关闭开关销毁、重新开启在无 WebView 时重建。结果见 `source/artifacts/taskbar-lifecycle.json`。
- 原生 51 项普通测试通过，3 项真实硬件/外部下载测试跳过；Clippy 全目标零警告、格式/语法检查、27 项 JS 测试通过。新增覆盖缓存锁忙不阻塞及 message-only timer 创建/回调/清理。本轮不写真实鼠标配置或 Windows 指针方案，不终止用户旧客户端。
- v0.3.25 修复包为 `source/artifacts/release/RapooControl.exe`，已备份并更新源码目录稳定入口 `source/RapooControl.exe`。大小 7,393,792 字节，SHA256 `83212c5a3830a051f1a757acc5e75cc363221451a1dd33b56f1550c2fd0c958e`；构建清单已核对所有源码字段并补记 taskbar/main 哈希。根目录旧 EXE 正运行，待用户托盘退出后再替换，不堆叠版本化入口。

## v0.3.20 指针皮肤基础（2026-12-04）

- 实现在独立公开源码仓库source/，不回写或推送含本机历史的旧仓库。侧栏新增指针皮肤，初始6张卡片（Bibata Ice/Classic/Amber、BreezeX Light、Rosé Pine/Dawn），预览采用原作者README图片，名称/42px两行简介/作者/来源/许可证/下载按钮；3/2/1列响应式。进入页面前不获取远程资源，主题ZIP仅点击下载后获取。
- 原生独立WinHTTP通道，不进入鼠标IO锁，不常驻helper，不设置系统指针。固定catalog ID解析可信URL/文件名、HTTPS阻止降级、5分钟总读取检查/15秒网络超时、单任务串行、取消、大小上限与已知大小/ZIP签名核验、part文件失败清理后rename。只打开下载目录或原项目/许可证链接，不解压或执行安装脚本。无可信上游摘要，当前大小/签名核验不等同密码学完整性验证。
- 下载目录为app_local_data_dir/cursor-skins，页面保存下载状态事件，窗口重建通过本地ZIP状态恢复；切走页面不重绘，progress每300ms局部更新。修复目录简介编码、侧栏入口、坏文件恢复入口、IME搜索、旧下载Promise覆盖重试与已删除ZIP状态失效。
- 21项JS测试（--experimental-test-isolation=none）、41项Rust普通测试/1硬件跳过、cargo check/fmt/Clippy全目标零警告通过。6套预览链接只读HTTP200核验，未预下载第三方包。新增scripts/cursor-skins-smoke.mjs覆盖卡片布局、搜索、进度/取消/重试/窄屏/无设备写入；Chrome启动受sandbox spawn EPERM限制，未完成视觉回归，实际原生包下载/取消与代理网络仍待试用验证，不宣称已真机验收。
- 本轮不提交/推送GitHub、不发布Release、不启动生产模式或改写鼠标。最终source/artifacts/release/RapooControl.exe已备份并替换根固定入口RapooControl.exe，版本0.3.20、5732352B，SHA256 a0e3f7875f89597bae13f13ff584e3689b6bc952415db164eeaab5f7fa4b87b3；manifest前端/catalog/backend哈希及dist前端均与当前源码一致。

## v0.3.19 按键引线蓝灰高亮（2026-12-04）

- 用户要求按键设置页鼠标延长线采用低饱和蓝灰渐变，并加轻微蓝色描边/发光增强对比。采用SVG线性渐变、柔和蓝色blur及灰蓝端点；线宽1.65 CSS px，保持响应式坐标和所有现有端点/点击行为。
- scripts/leader-lines-smoke.mjs 增加computed stroke/filter/宽度/点色断言；npm语法检查及store18项通过。浏览器截图未运行，当前Chrome启动受spawn EPERM限制；本轮无实视觉验收。
- 本轮只改CSS/SVG markup与测试/文档，不涉及设备。运行中的0.3.18不能被程序覆盖，新版构建会暂存到artifacts/release/RapooControl.exe，待退出托盘后再替换固定入口。

## v0.3.18 蓝牙电量、新图标与悬浮提示（2026-12-04）

- 后续“看起来还是旧版”定位到PID42136从12:30运行的0.3.17实例，早于0.3.18构建，单实例再次启动只唤醒旧进程。检查期间旧实例已退出，磁盘EXE仍为0.3.18核对哈希。代理尝试正常启动新版，日志boot v0.3.18，但WebView2创建报0x800700AA“请求的资源在使用中”，未成功保持运行；未发现归属于旧PID或Rapoo用户目录的残留WebView进程，未杀其他WebView，需普通Windows会话重新打开验证。不能把磁盘交付等同运行实例已经升级。
- 用户反馈蓝牙无电量；此前仅识别连接，没有BLE电量通道。本版battery.rs读取标准180F服务的2A19电量，仅允许活动MT760对应BTHLE\\DEV_父节点下的服务，枚举/缓冲有上限，RAII释放句柄，百分比必须单字节0..100，不写特征/CCC或鼠标配置。进入BT立即读，之后30秒；controller优先走BT分支而非向接收器发配置读取，成功/失败均保留BT身份，失败清旧百分比且不改变配置档案。
- 参考[Microsoft BluetoothGATTGetCharacteristics](https://learn.microsoft.com/en-us/windows/win32/api/bluetoothleapis/nf-bluetoothleapis-bluetoothgattgetcharacteristics)的service句柄/Service=None用法与[BluetoothGATTGetCharacteristicValue](https://learn.microsoft.com/en-us/windows/win32/api/bluetoothleapis/nf-bluetoothleapis-bluetoothgattgetcharacteristicvalue)的强制设备读取。新增--bluetooth-battery只读诊断，当前运行结果“未检测到活动MT760蓝牙连接”，未取得实际百分比，不能宣称真机蓝牙电量验收成功。
- 悬浮提示恢复窗口底部气泡，manual popover独立挂body并在dialog后进入top layer；3.5秒隐藏，弹窗打开/重绘/关闭保持层级，不插入卡片/改变布局。旧WebView保留dialog fixed子节点fallback。browser-smoke补popover-open与弹窗边界不变断言，Chrome启动仍报spawn EPERM，未完成本轮视觉验收。
- 应用新图标是蓝白鼠标+绿色状态标记，独立SVG源、256px PNG预览及7尺寸ICO（16–256）。图标PNG已查看确认，favicon/brand/原生窗口与托盘统一；build.rs追踪ICO。用户新根鼠标.svg替换旧任务栏图案，assets/mouse-status.svg同步最新源，任务栏仍抗锯齿按尺寸缓存。
- JS18项、Rust39项通过（1项真实硬件写入测试跳过），语法/格式/Clippy所有目标零警告；新增BLE UUID/值长/范围、蓝牙电量成功→失败清除并保持BT/档案不变回归。独立原生BLE作用域/API/生命周期及UI top-layer/图标引用复审未发现明确缺陷。
- 删除剩余RapooControl-0.3.16.exe，根目录仅保留RapooControl.exe入口。未修改用户配置、官方增强版或真实鼠标按键/DPI。外部记忆库无写权限未改，持久规则更新AGENTS.md/README.md/ARCHITECTURE.md，待办记TODO.md。
- 最终EXE SHA256 `63e4577e304bd2429caae8545c9e1fdb30a348d0a18c73c6cde8471230648b5a`（5,668,864字节），先staged构建，旧运行文件移至项目内backups后放入固定入口，PID42136未终止；需用户退出旧托盘再启动新版。源码/内嵌前端/两份SVG与ICO哈希核对一致；从最终EXE提取图标并查看确认为新蓝白鼠标图标。最终只读蓝牙诊断仍无活动MT760节点，未取得实际电量成功读数。

## v0.3.17 蓝牙识别、SVG与启动器清理（2026-12-04）

- 原生只读诊断复现RawInput与SetupDi给同一活动鼠标不同接口GUID（378de44c与4d1e55b2），旧完整路径比较导致所有候选active=false。修复只去接口GUID并保留实例/COL后，现有5个活动鼠标集合匹配成功，不合并不同集合。注册表只读核对用户配对名称Rapoo BT Mouse及其HID/设备信息服务VID&0224AE_PID&3412，补精确蓝牙身份；不把“已配对”当已连接。
- 连接每3秒被动检查，不发送配置报文，IO忙跳过。蓝牙/有线显示连接但不宣称配置通道可用，自动切换暂停，手动写设置明确要求2.4G。蓝牙/有线退出使电量/已应用确认失效；完整读取恢复Radio时连接变化推进revision，同一前台应用重匹配，避免applied_id原本None时漏重试。
- 用户根目录鼠标.svg用于assets/mouse-status.svg，侧栏/导航共享；原生任务栏采用resvg关闭默认features按尺寸渲染缓存，背景合成后BGRA绘制。18/24/32px颜色及抗锯齿测试、原有隐藏窗口绘制/穿透/销毁测试通过。
- 18项JS、37项Rust测试通过，1项真实硬件写入测试跳过；Clippy所有目标零警告、格式检查通过。升Rust最低版本1.85以适配SVG依赖，依照Clippy将6处等价map_or(true)改is_none_or。未写真实鼠标或用户配置；未完成蓝牙活动真机/任务栏视觉验收，不把回归或配对记录当作实机在线证明。
- 根目录删除11个未运行的0.3.5–0.3.15 EXE及旧恢复CMD，保留运行中0.3.16，不强退。最新版本统一RapooControl.exe；删除清单artifacts/launcher-cleanup.json。外部记忆库无写权限未改，持久规则记AGENTS.md，待办见TODO.md。
- 最终RapooControl.exe（5,677,056字节）SHA256 `f95b52ee36271ee62c9df23e4104e07c127b7e44c6eafb6acf8fcb400295a919`，构建清单/当前源码及dist内嵌JS/CSS/SVG一致。最终EXE只读--connection-info运行成功，5个活动鼠标集合匹配，当前无活动蓝牙MT760节点，故尚不能宣称蓝牙实机在线验收完成。独立原生连接/SVG绘制复审通过，恢复Radio后的同前台重匹配问题已修复并复审。

## v0.3.16 任务栏电量与连接标识（2026-12-04）

- 软件设置新增“底部导航栏电量显示”，默认开，旧设置缺字段补 true；关闭销毁任务栏显示窗口，侧栏电量仍保留。任务栏显示原生鼠标图标和百分比，侧栏电量条绿色。设备卡连接标签/圆点分别为红色 2.4G、蓝色 BT、绿色 Wired；无法确认时灰点和“无线办公鼠标”，未知电量 --%。
- 只读参考桌面增强版对应的 CustomKeysPatch/osd_pill.cs，独立 Rust/GDI 实现，无新增 WebView、常驻辅助进程或 HID 轮询。每秒调整任务栏窗口，读取原缓存；设备读取仍为30秒。点击穿透、不激活、开关关闭销毁、Explorer父窗口失效后重新发现。现阶段主屏横向任务栏布局，竖向/隐藏/过窄时隐藏。
- 连接依据2.4G握手确认；无握手时检查活动 RawInput 鼠标、MT760精确型号和PnP父链，不能把接收器存在当在线/有线。成功事务同步 Radio；失败失效 connection/battery 并通过 StateView 同步侧栏，手动和后台切换失败均补状态同步，避免残留旧颜色/电量。
- JS18项状态测试、Rust32项测试通过（1项真实硬件写入测试跳过），语法、格式、Clippy所有目标零警告。覆盖开关默认/迁移/关闭持久化、不改配置、连接证据分类、未知电量、失败后的电量失效。隐藏Windows测试父窗口实际验证创建/绘制、点击穿透、不激活与销毁，不附加真实Explorer任务栏。
- scripts/device-battery-smoke.mjs 已补模拟界面回归，但启动 Chrome 报 spawn EPERM，本轮未取得视觉截图。未启动生产模式、未写真实鼠标、未修改官方增强版或用户配置；实际任务栏布局/开关显示和 BT/Wired 真机识别仍待试用，蓝牙/有线配置写入通道未接入。既有 Windows 指针速度问题仍待核验。
- 独立交付 RapooControl-0.3.16.exe，保留根EXE与运行实例。持久决策记录在 AGENTS.md/本节；外部记忆库当前无写权限，未修改。后续需在退出旧托盘后试用新版任务栏开关与实际连接颜色。
- 最终EXE SHA256：`48bbed0ca3df9c2230cc69f89e34b3121864e318f4ee34711145d01d413d0f55`。版本清单核对EXE与跟踪源文件，附runtime/taskbar/connection/styles哈希；dist前端与源码一致，根EXE哈希保持原值。只读 `--connection-info` 成功运行，结果 connection=null，未检测到具备完整型号/父链证据的活动BT/Wired节点；此命令不握手2.4G，不能据此判断无线离线。最后两条失败状态同步路径复审无明确缺陷。

## v0.3.15 客户端焦点保留开关（2026-12-04）

- 按用户要求软件设置新增“客户端获得焦点时保留当前配置”，默认开，旧JSON缺字段两端均补true。开时从应用/网站回客户端保留当前文档；关时客户端成为daily兜底，去除原无条件自身EXE保护。全局自动切换关闭仍不发生自动切换。
- 后台预判和IO锁内执行同用automatic_profile，开关保存后随revision刷新；自身焦点用PID/根所有者+Tauri窗口is_focused+open_window重建/显示期间opening_client RAII识别。关闭保护时自身前台不会被旧保护分支无条件跳过。
- 对此前“客户端获得焦点仍回默认”增加过渡防护：开启保留时仅默认回退等待600ms，进入自身/命中规则取消，普通匹配立即处理；打开/重建设置时提前设opening标记且错误路径自动清理，避免较慢的WebView启动期间任务栏被当未绑定应用。尚不能在本环境复现用户的实际桌面切换，不宣称已实机解决所有焦点路径。
- JS16项、Rust27项普通测试/1项硬件跳过及Clippy/格式通过。新增默认值/缺字段迁移/显式关闭持久化、开关两种客户端行为、全局autoSwitch关闭优先、任务栏过渡取消和真实未绑定程序恢复的确定性测试。复审修复“返回同一已绑定窗口时旧默认计时残留”，门控每轮更新，不依赖是否需要设备写入；新增对应回归。browser-smoke补开关点击/刷新持久化断言，Chrome仍受此前spawn EPERM限制未完成本轮视觉/生产EXE验证。
- 独立交付RapooControl-0.3.15.exe，保留根EXE/用户实例和配置，未写真实鼠标。外部记忆库无写权限未修改，持久决策及待办记在本节/AGENTS.md；待用户退出旧托盘试用新版开关两向行为，既有Windows指针速度真机问题保持待核验。
- 最终EXE SHA256：`6ad30c485d0d037de8920aab7e8a7323b0e49456418348d33f14dcbc3fa66dd9`。版本清单核对EXE、app/store/controller等跟踪源文件，附runtime/focusPolicy/platform/styles哈希；dist前端与源码一致。独立原生/代码复核通过，计时残留修复复审通过。

## v0.3.14 编辑弹窗提示与自身焦点（2026-12-04）

- 用户反馈默认禁绑提示出现在主页面被编辑dialog遮挡。根因是HTML模态dialog位于浏览器top-layer，普通body toast即使z-index较高仍在backdrop后。现在notify将同一toast挂到打开dialog内，渲染后重挂、关闭回body，弹窗内采用14px蓝白sticky顶部提示。
- 前台识别升级为HWND/GA_ROOTOWNER窗口PID，自身主窗口/子控件/所属弹窗前台时暂停自动切换，保留手动活动配置供修改；电量轮询继续，离开自身后清缓存重新匹配。自动切换取得IO锁后再次复查焦点，避免排队期间已回客户端仍改成默认配置。
- JS15项数据测试、Rust24项普通测试/1项硬件跳过、Clippy零警告和格式检查通过。新增隐藏root/child/owned-dialog真实Windows窗口归属测试，测试窗口不显示也不改变前台；browser-smoke新增提示必须属于dialog且边界位于弹窗内/关闭回body断言。Chrome仍被执行环境spawn EPERM禁止，本轮未运行视觉或实际生产EXE/HID写入验收。
- 独立交付RapooControl-0.3.14.exe，保留根EXE及用户实例/配置。外部记忆库因写权限限制未改，本节与AGENTS.md保留持久记录。后续在普通Windows会话验证编辑配置时提示可见、手动切换配置在客户端前台保持、离开后按规则切换。
- 最终EXE SHA256：`6b4424519a710d10a7af90cae64770b9520af775783faf115d214b22a58e326b`。版本清单已核对EXE及跟踪源码哈希，附加platform/runtime/styles哈希；dist的JS/CSS与源码一致。独立JS/原生/整合复核通过。

## v0.3.13 默认配置兜底与禁止绑定（2026-12-04）

- 用户确认进程匹配已成功，要求离开/关闭应用或网站后回默认。JS与Rust统一按网页关键词→EXE→daily顺序选择，未匹配回daily；关闭自动切换则不切，自身设置窗口前台/短暂查不到进程跳过，避免覆盖手动编辑。回退仍使用原按键和三项性能事务及回读。
- 默认添加应用/网站提示“请新建配置后绑定”，前后端均拦截，默认不可删除。读取旧档解除daily历史绑定，保留按键/性能，原文件等正常保存才落盘；缺daily补建且保留其他配置/活动选择，容量默认+24自定义。先迁移旧action_codec再补daily，避免把新侧键前进后退当旧滚动编码迁移。
- JS15项和Rust23项普通测试/1项硬件跳过及Clippy/格式通过。覆盖Explorer兜底、抖音标题→新标签回默认、默认禁绑、旧缺daily满24配置补建和action_codec=0回归。Chrome仍受环境spawn EPERM限制，未完成本轮视觉/实际设备自动切换验证。
- 独立交付RapooControl-0.3.13.exe，保留根EXE、运行实例和真实用户配置。外部记忆库当前写权限不允许，本节与AGENTS.md记录持久决策。待正常退出旧托盘试用新版，既有Windows指针速度真机问题仍需核验。
- 最终EXE SHA256：`a9d02f77e950273ee89c60036ee9cb33328b488a54d7a91a2192ae5bd50be86c`。`artifacts/native-build-0.3.13.json` 的EXE及全部源文件哈希、内嵌前端均核对一致；独立复审确认缺daily和旧动作编码迁移顺序已修复。

## v0.3.12 Steam 游戏程序列表（2026-12-04）

- Apex Legends 已安装目录只读检查确认：`r5apex_dx12.exe` 的文件描述是“Apex Legends”，同时存在 `EAAntiCheat.GameServiceLauncher.exe`、`EAAntiCheat.Installer.exe` 和 `crashmsg.exe`。之前把该目录的全部 EXE 平铺，使用户无法判断应选哪个。
- 现在 Rust 扫描仍保留所有程序，但推荐目录顶层且名称不像反作弊/安装器/崩溃/启动器等的 EXE；UI将它们放首组、说明通常选一个，其余收在折叠区。搜索辅助项会自动展开；无候选时不擅自选/推荐，改为提示核对并展开完整清单。实际Apex主EXE `r5apex_dx12.exe` 因位于根目录且不命中辅助标记，进入推荐组。
- Rust路径排序测试、辅助程序筛选/保留测试均通过（Rust 21通过、1项硬件写入跳过），Clippy零警告、格式检查通过，JS语法及13项store测试通过。Playwright新增视觉回归因执行环境启动Chrome收到 `spawn EPERM` 未能运行；本轮没有启动新EXE、执行游戏/鼠标写入或改用户配置。
- Playwright 浏览器截图回归未能运行：当前工具沙箱禁止 Chrome 子进程，报错 `spawn EPERM`。JS语法/13项数据测试和Rust模拟扫描结果均通过。
- 独立产物 `RapooControl-0.3.12.exe` SHA256：`3044a394b669eb7ea57b503e0e9dd04d2de1ff39dc284065efed06e0bfb3fe00`；清单哈希和内嵌dist前端已核对，根EXE保留。

## v0.3.11 手动选程序后应用不显示（2026-12-04）

- 先复现旧版失败：添加应用后马上打开手动 EXE 选择窗口，在返回文件之前释放挂起的 list_applications；目录返回重绘弹窗，原 file input 脱离 DOM，change 不能冒泡到弹窗。选择后没有关联应用标签，与用户反馈一致。失败证据 artifacts/program-selection-before.json，旧前端快照 artifacts/program-selection-before-app.js。
- 文件控件改为独立挂到 body，一次性直接监听 change/cancel，保持连接且捕获原草稿。返回后立即显示标签；保存/重开保留，多选去重、占用提示不变。旧草稿关闭或替换后，迟到结果忽略且清理控件。
- scripts/program-selection-smoke.mjs 同用例先红后绿，另覆盖完成/保存/重开、按键与性能不变、多选与配置冲突、移除后同文件重选、取消清理、晚返回不能改另一配置。语法与13项JS测试、应用管理、完整页面/390px、模拟原生并发回归及独立审查通过。截图 artifacts/program-selection-fixed.png，结果 artifacts/program-selection-results.json。
- 本轮只改前端程序选择生命周期和应用版本，不修改 Rust/HID 运行逻辑，不启动普通生产模式、不写真实设备或用户配置。实际鼠标性能联动仍沿用此前真机验证边界。
- 最终独立产物 `RapooControl-0.3.11.exe` SHA256：`06df00bf53fe088aa7b87bf30258c671d73b3d091f1be3397d3fc7508da20e98`。版本清单 `artifacts/native-build-0.3.11.json` 中EXE/源码哈希和dist前端均已核对一致，保留旧根客户端。

## v0.3.10 应用管理与网页标题规则（2026-12-04）

- 添加应用替代添加进程：15px主名称、图标、EXE与路径，可按名称搜索。读取开始菜单/App Paths及运行列表，Steam已安装游戏无需启动，从实际游戏目录选择一个或多个EXE；仍保留手动文件选择。原生独立EXE的 `--catalog` 只读扫描已验证，读到186个应用、150个图标、5个已安装Steam游戏（运行列表随时变化），无扫描警告。
- 网页采用用户确认的标题关键词模式，无需扩展。规则先于浏览器通用绑定，最长Unicode字符数优先，同长按配置顺序；后台检测同HWND标题变化。仅匹配支持的浏览器，不声称能读取域名或识别所有网页。旧配置缺字段兼容为空，现有按键和三项性能不变。
- `npm run check`、13项JS测试、20项Rust普通测试、Clippy全目标零警告及格式检查通过；真实HID写入测试仍跳过。普通Rust落盘测试在沙箱遇FlushFileBuffers错误650，真实Windows环境重跑通过。
- 浏览器完整页面、390px布局、模拟原生并发回归及新增应用管理流程通过。新增覆盖未启动应用友好名搜索、Steam多EXE、跨配置占用提示、网页关键词冲突/大小写、取消不改存档、旧Steam响应隔离、搜索焦点保持、中文IME Enter不误添加、普通Enter添加。截图与结果在artifacts/application-management*及既有blue-*。
- 独立代码复核发现并修复搜索焦点丢失、Steam切页残留loading、Unicode长度不一致和中文IME确认提前提交。应用目录按需读取且子进程结束退出，后台仅按规则需要读取浏览器标题；本轮没有量测新版本长期内存。
- 本轮没有启动普通生产模式、改写鼠标或替换根EXE。既有Windows指针速度真机写入失败仍以v0.3.8记录为准；新规则接入原有配置应用事务，实际网页/应用切换与设备联动仍需用户正常使用验证。
- 最终独立产物 `RapooControl-0.3.10.exe` SHA256：`95712bd421d4ea5bce0b70a30f2c3afedd63ab6f046d7e86407becd02afef38a`。`artifacts/native-build-0.3.10.json` 的EXE、前端、store、controller、actions及应用扫描源文件哈希均与交付一致；dist前端与当前源码一致。

## v0.3.9 配置封面（2026-12-03）

- 三份内置配置使用轻量本地 SVG 封面：默认鼠标、游戏手柄、专注计时器，统一蓝白配色。配置卡片与编辑弹窗共用封面；用户上传的图片优先保留，新建配置使用默认封面。
- creative 的旧内置名称“设计工作 / 设计+工作 / 设计＋工作”迁移为“游戏配置”，其他自定义名称保留；未改按键、性能或进程绑定。
- 语法、11项JS测试、18项Rust普通测试、Clippy/fmt与独立复核通过，未执行设备写入测试。浏览器截图验证因 Chrome spawn EPERM 未完成，不宣称已完成视觉自动验收。
- 用户仍在运行旧根EXE，新产物独立交付 RapooControl-0.3.9.exe，避免中断使用。外部记忆库未写入，此节保留本次持久状态。

## v0.3.8 每份配置的性能设置（2026-12-03）

- DPI、报告率、Windows 指针速度已存入各 Profile；UiState v3 迁移保留旧全局值，新建使用固定默认值。手动/进程匹配切换共用按键与性能事务，设备快照不覆盖存档，同值重设仍核验设备。
- JavaScript 11 项、Rust 18 项普通测试及语法、Clippy、格式检查通过；此前浏览器和模拟原生回归通过。当前环境重跑浏览器及 Node 隔离测试遇到 spawn EPERM；Node 同进程执行通过。
- 根目录 RapooControl.exe 为最新生产构建，SHA256：54e283cfef567be27a26046fcfd0629def196f643c883f95c705abebb5450840。构建之后只增加 cfg(test) 真机测试模块，不改变生产行为；构建清单保留当时源码哈希。
- 追加的独立后端真机测试未通过：Windows 拒绝设置指针速度，API 失败时错误码为 0。恢复同值的 API 也返回失败，因此报告 deviceRestored=false；实际恢复后快照的完整11键、DPI表/索引、3200 DPI、250 Hz、Windows速度12均与测试前一致。未修改用户 AppData 配置，当前侧键自定义保留。
- 本轮未完成最终 EXE 界面和操作系统前台监测的端到端复验，不把历史成功或后端匹配测试算作本版真机通过。后续待在允许修改系统指针速度的正常桌面会话核验，并改进错误码0的提示。停止追加设备写入测试。
- 证据：artifacts/native-build.json、native-profile-hardware-before.json、native-profile-hardware-results.json。持久记忆库位于工作区外，本轮未写入；此节保留交付状态和未决项。

## v0.3.7 默认保护和真实物理控件（2026-12-03）

- 默认配置以daily ID识别，只允许侧键5/6自定义，其他可见引线点击提示“无法在默认配置更改”。新建模板为普通鼠标基础；旧默认非侧键和旧新建模板规范化，侧键后续自定义、其他文档及隐藏槽3原值保留。
- 原生保存在HID操作前校验保护；原始wire等价别名允许，受保护键改变拒绝。默认侧键本次按用户要求恢复后退/前进。
- v0.3.7编译完成，根目录文件替换返回EBUSY。新版已输出RapooControl-0.3.7.exe，SHA256见artifacts/native-build-0.3.7.json。沙箱试运行默认恢复命令时，设备写入失败后已恢复原键位（日志`原配置恢复结果：Ok(Some(()))`），随后Windows沙箱拒绝保存settings.json；本次设备与配置均未改变。普通Windows用户会话可双击恢复默认鼠标配置.cmd，命令先获取单实例锁，然后事务应用、读回并落盘。
- 删除侧滚轮按压虚构引线；顶部DPI改用wire4，隐藏3不显示，总计10个真实操作。
- JS11项、Rust13项、Clippy/fmt、浏览器与模拟原生回归、四尺寸及图片单独resize引线检查、独立JS/Rust复审均通过。覆盖默认锁定/侧键编辑、自定义文档不受限、重命名不绕过保护及旧模板不带入Q/F8等。

## v0.3.6 滚轮索引与实际恢复（2026-12-03）

- 用户报告所有软件竖向滚动不流畅，退出客户端后仍异常。Windows行数/字符数均为3；设备DPI3200、250Hz、指针速度12。
- 原厂物理列表确认：wire7/8对应模型key142/143（侧滚），wire9/10对应key11/12（顶部滚轮）。旧UI把这两组位置和标签对调；活动配置及设备9/10已被改成func12/value1,2，即横滚。
- 使用独占启动的原生事务把活动配置9/10恢复为scrollUp/scrollDown（func11/value1,2），写后回读一致、配置落盘成功。其他9键、其他配置、设置、7档DPI表、当前档、报告率和指针速度均保持；用户确认“已恢复流畅”。
- 复测记录24个竖向事件（+120十次、-120十四次），没有横向事件或修饰键按住。采样器已卸载。所有3份现有配置及原生默认模板的滚轮方向均核对正常。
- 源码修正BUTTONS、默认动作和图片引线；10项状态测试、四尺寸及图片单独resize的引线检查、浏览器、模拟原生回归与独立JS/代码复审通过。没有自动迁移其他用户配置，以免覆盖有意自定义。
- 实际v0.3.6 EXE逐个打开7/8/9/10编辑弹窗，标题与当前动作均正确；全部取消后设备11键、DPI表/当前档、报告率、指针速度及全部配置保持一致。结果见artifacts/native-wheel-index-results.json，截图native-wheel-index-fixed.png。
- 证据：artifacts/wheel-index-map.txt、scroll-device-current.json、scroll-repair-before/after.json、scroll-repair-settings-before.json、scroll-input-current.json。v0.3.4曾验证的是像素与UI编号对应，未能排除UI编号本身与wire索引错位，本轮以原厂物理表与用户实际滚动补齐。

## v0.3.5 修饰键与自定义单键互斥（2026-12-03）

- 修复已录入 F8 后选 Shift，仍被保存为 Shift+F8 的问题。选修饰键清除单键草稿与录入状态；选录入按钮取消修饰键；只提交当前单选项。
- 独立 Ctrl/Shift/Alt/Win 使用 func2，value 分别为 1/2/4/8，HID 主键高字节清零；不沿用旧自定义键。Win 的旧 `win` 别名可正常重开。
- 旧单修饰或多修饰组合键在没有明确重选时不被改写；恢复旧模板同样有保护。显式选 Ctrl 后只保存 Ctrl。
- 9 项 JS 状态测试、12 项 Rust 测试、Clippy、浏览器回归和模拟原生回归通过。实际路径覆盖 F8→Shift→确认→重开、重新录 Q/F8，以及旧 Ctrl+F8 的保留/重选。
- 本次修复没有向用户设备写入测试值；正在运行的旧版本需重启后载入新版界面。

## v0.3.4 引线对齐（2026-12-03）

- 在银色原图（868×1259）上记录按钮像素位置，按 object-fit:contain 实际缩放和留白计算引线终点。右键、顶部小按钮、侧面薄按钮、滚轮落点已校准，左侧标签按物理高度重排；键位索引及原配置不变。
- ResizeObserver 同时观察容器与图片，图片尺寸单独变化也会重算；没有新增 MutationObserver 或轮询。
- scripts/leader-lines-smoke.mjs 在 1440/1180/900/390px 窗口和单独缩小图片时检查全部11个图像落点、标签起点误差小于1px，并逐个核对点击后的编辑标题。浏览器及模拟原生回归通过。
- 前后对照在 artifacts/leader-before.png、leader-1180.png；窄窗口在 leader-390.png，检查结果 leader-results.json。本次仅校准图像标注，不代表已完成设备物理按键逐一输出核验。

## v0.3.3 按键弹窗（2026-12-03）

- 修饰键和单键共用单选组；连续选择 Ctrl/Shift 只保留 Shift，切回单键可保存纯键码。旧多修饰键草稿不会自动截断或写回，需重新选一项才允许保存。
- 录入按钮初始显示“自定义按键”，点击后空白，收到有效键后按钮内显示键名；已移除 Win 行组合预览、按钮旁标签及录入提示文案。未录入完成不能保存。
- 弹窗宽 540px，桌面选项 16px、录入键名 17px；窄屏保留 15/16px。浏览器及模拟原生回归通过，390px 弹窗没有水平溢出。截图在 artifacts/blue-key-dialog.png 和 blue-key-dialog-mobile.png。
- 本轮未修改 HID 编码与设备事务。真机脚本的组合键选择流程同步改为单修饰键。
- v0.3.3 最终 EXE 已通过只读设备检查与真实弹窗草稿回归：540×536px、按钮17px；单选、留空、F8按钮内展示和取消后设备不变均通过。结果在 artifacts/native-key-dialog-results.json，截图 native-key-dialog.png。EXE SHA256 为 `6bba21509e2a927f60dbdddc3328f8430be3c4784803bdbbca0e36e7f2ffe3eb`，与构建清单一致。9项状态测试与代码复审通过。

## v0.3.2 基本动作与兼容迁移（2026-12-03）

- 11 项 Rust 测试、9 项 JavaScript 测试、Clippy `-D warnings`、格式与语法检查通过。浏览器及模拟原生回归通过；Rust 和 UI/测试独立复审无阻断问题。
- 原厂名称表及转换分支确认前进/后退与滚动的区别，修正旧版错误编码，并测试 action_codec 一次性迁移：原生配置及默认模板保留旧硬件行为，新设置使用正确导航编码，独立设备偏好不变。
- 最终根目录 EXE（SHA256 `5e98cfd3249a777b91f81e2640fcbce3907f80d8f68363811ad074509826b94d`）与构建清单的前端、controller、actions 哈希一致。
- 真机弹窗逐项写入并回读 14 个基本动作：前进/后退、四向滚动、我的电脑、DPI 切换、关闭窗口、锁定、运行、显示桌面和缩放。每项检查其他 10 键、DPI、报告率、指针速度保持不变。
- 单键、5 组组合键、禁用、独立 DPI/四档报告率/Windows 速度及进程自动切换再次通过。未实际按下物理按钮触发这些动作。
- 5 轮窗口销毁/重建通过，每轮 WebView2 子进程全部退出，原生 PID 和保存状态保持，导航仍可点击。末轮工作集 39,596,032 字节（约 37.8 MiB），私有提交 11,337,728 字节（约 10.8 MiB）；较首轮仍有增长，不证明长时间稳定。
- `deviceRestored=true`：完整 11 键、7 档 DPI 表、3200 DPI、250 Hz、Windows 指针速度均与本轮基线一致，原配置文件和 localStorage 已恢复。

本轮最新结果在 `artifacts/native-exe-results.json`、`native-device-before.json`、`native-device-after.json`、`native-build.json`。仍待物理按键输出/完整键位、底部 DIY、热插拔/休眠、实际 USB 间隔与长时间内存测试。

## v0.3.1 自动回归（2026-12-03）

- JavaScript 9 项、Rust 9 项测试通过；语法、Clippy `-D warnings`、Rust 格式检查通过。
- 浏览器页面与模拟原生回归通过，新增覆盖组合键保存/重开、禁用/恢复默认，以及默认值本身为组合键或禁用时的弹窗状态。
- 迁移测试等待 `data-native-ready`，不再硬编码旧版号。
- 真机脚本使用动态本机调试端口，操作前核对监听进程归属；应用意外退出时尝试重启恢复，保存基线并检查设备恢复结果。

## v0.3.1 最终 EXE 真机验收（2026-12-03）

根目录 `RapooControl.exe` 构建清单与当前前端、controller、actions 源码哈希一致。

- 实际弹窗写入 F8、Ctrl+Q、Shift+F8、Alt+Tab、Win+R、Ctrl+Shift+Alt+Win+Delete，逐项回读一致，其他 10 键与独立设备偏好保持不变。
- 禁用动作回读 `func=7/value=0`，已验证设备接受；未实按物理按键验证输出。
- DPI 2450、四档报告率寄存器、Windows 指针速度 7，以及前台进程自动切换再次通过。
- 连续 5 轮窗口销毁/同实例重建，每轮 WebView2 子进程均退出，原生 PID 不变，重开导航可点击且保存状态保持。
- 关闭窗口样本：工作集从 39,182,336 增至 40,161,280 字节（末轮约 38.3 MiB）；私有提交从 8,400,896 增至 9,515,008 字节（末轮约 9.1 MiB）。短时样本有增长，不能宣称长期稳定或固定内存上限。
- 完整 11 键、7 档 DPI 表、3200 DPI、250 Hz 和原 Windows 指针速度与本轮基线一致；配置文件及 localStorage 已恢复。结果 `deviceRestored=true`。
- 复审未发现阻断问题；调试端口归属与异常恢复分支已审查，但未额外注入进程崩溃验证该分支。

证据仍在 `artifacts/native-exe-results.json`、`native-device-before.json`、`native-device-after.json` 与 `native-build.json`，这些文件记录最新一次运行。

## v0.3 历史验证

日期：2026-12-02，Windows 本机 MT760（2.4G）。

## 自动检查

- JavaScript语法、9项状态测试通过。
- 7项Rust测试通过：单键/原始编码、报文、DPI与报告率转换、进程归属、原子存储、持久化失败后的硬件回滚与失败报告。
- cargo check、Clippy `-D warnings`、cargo fmt检查通过。原子文件测试在真实Windows文件系统通过；沙箱的FlushFileBuffers返回os error650。
- 浏览器四页与390px窄窗口、配置图片上传/取消/竞态、进程独占、默认模板回归通过。
- 原生模拟接口回归通过：无DOM反馈循环、真实值展示、写入与磁盘失败、按键草稿profileId、忙时后台事件、旧快照与新偏好版本、首次迁移不丢旧映射。

## 实际 EXE

scripts/native-exe-smoke.mjs 实际启动编译的原生程序，经WebView2调试接口操作同一套界面：

1. 导航可点击；实时读到电量80%、3200DPI、250Hz、11个键。
2. DPI滑块写2450，125/250/500/1000Hz逐档写入并读回。这里只证明寄存器往返，不宣称实测USB报告间隔。
3. Windows指针速度改7并回读。
4. 通过真实按键弹窗将设备索引5改为F8，回读func1/value65；其他10键、DPI和报告率保持。
5. 为临时配置绑定应用进程，实际前台检测自动切换成功。
6. 关闭设置后WebView销毁，原生后台存活；再次启动同一个EXE，原进程重建窗口并恢复配置。
7. 恢复完整11键、7档DPI表、3200DPI、250Hz和原Windows速度12，确认与基线一致；恢复原生配置文件和localStorage，移除验证期间的临时配置。

证据：artifacts/native-device-before.json、native-device-after.json、native-exe-results.json、native-exe-settings.png。构建哈希见artifacts/native-build.json。产物为本地检查数据，Git忽略。

## 后台进程样本

关闭设置窗口3秒后，进程树只剩原生进程，所有WebView2子进程已退出。原生进程工作集29,712,384字节（约28.3MiB），私有提交6,447,104字节（约6.1MiB）。打开时采样包含开启调试的WebView2子进程，不能据此推断普通模式峰值。

## 独立审查

Rust与JavaScript分别审查，已修复设备/磁盘部分成功、回滚错误丢失、自动切换无重试、草稿归属错误、忙时事件丢失、旧快照覆盖新值和迁移覆盖旧按键。复审通过。

## 未宣称

没有逐一物理按下全部11个按钮核对图中位置；组合键和禁用已完成设备写入回读，物理按键输出尚未实测。全部特殊功能、底部DIY、125/500Hz实际USB报告间隔、热插拔/休眠和长时间内存稳定性仍待验证。开机启动入口已实现，尚未开启系统启动项做验收。既有增强版及其配置未修改。
## v0.3.21 指针目录、仓库与系统启用（2026-12-04）

- 已构建并备份/替换根固定入口RapooControl.exe，5,868,032字节，SHA256 `faa9c803cc4ea46d57e14ca79b1c98dbe192ed4346cd4a38a15cfb81af88cdd4`；内嵌dist与当前前端源码一致。未终止用户进程或自动启动客户端。

- 19款GitHub固定版本Windows包，包含Bibata、BreezeX、Rosé Pine、Rainbow、Glass Glow、Retrosmart和Banana配色。提供名称搜索与全部/极简/拟物/磨砂/霓虹/像素风/二次元/动态筛选；设置页集中管理已下载。二次元收集库缺少明确作品授权，目前只提供来源入口，不列为可下载主题。
- 下载后卡片显示删除/启用，成功后已启用；删除活动皮肤先恢复原Windows方案。备份在皮肤目录cursor-scheme.json，持久化失败回滚；外部方案或备份引用安装目录时拒绝破坏性删除。不运行下载包内脚本。
- Node22项通过；Rust46项通过、2项默认忽略（真实HID写入与手动指定的只读包检查）。语法、Clippy所有目标零警告、格式检查通过。覆盖仓库首次进入/缓存后切换/重试模式、筛选和搜索叠加、延迟下载响应不会覆盖启用/删除、失败保留已启用状态、ZIP范围/CRC/重复/路径和Windows角色映射。
- 额外手动指定Rosé Pine、Rainbow、Glass Glow、Retrosmart与Banana五个原作者发布ZIP，以Windows LoadCursorFromFileW逐角色只读加载通过；未调用系统切换，不改用户实际Windows指针或鼠标硬件设置。不据此宣称19款每个配色或真实系统启用/恢复全部验收。
- 原作者预览URL路径经GitHub树核对存在，部分raw.githubusercontent.com访问失败/超时，页面保留图片失败占位。Chrome启动仍受spawn EPERM限制，本轮浏览器视觉脚本未运行，真实Windows指针切换和WebView视觉待验证。
- 外部记忆库本轮无写权限未改；本地项目文档与artifacts/cursor-skins-session.json保留状态，不上传内部文档、EXE或构建缓存。

## v0.3.22 二次元主题与滚动位置修复（2026-12-04）

- 二次元不再只有空筛选：加入 Sam Toki Studio 的 Bocchi the Rock! Ahoge，固定 v10.01 ZIP，CC BY-NC-SA 3.0，SHA-256 `d4a1b476ec6f0a35b914ff0c1350b695643fe1bb65ba72f52dddebdd0f720630`。项目同时说明角色素材属于原权利人及个人非商业使用范围；卡片保留来源与许可证入口。
- 原生 ZIP 映射新增 Sam Toki 15 个 Windows 角色名，忽略同包变体和 INF；实际发布 ZIP 在 Windows LoadCursorFromFileW 下逐角色只读加载通过，未执行安装器、未改变系统指针。
- 原生事件刷新重建页面时保留同一视图 `main.scrollTop`，切换导航才归零；新增浏览器回归断言。页面此前自动回顶的原因是设备快照/状态事件触发完整 render。
- 22 项 JS、47 项 Rust 测试通过，2 项默认忽略；`npm run check`、`cargo fmt --check`、Clippy均通过。Chrome视觉脚本仍受spawn EPERM限制。
- v0.3.22 原生构建已完成，并已在旧进程退出后覆盖根固定入口 `RapooControl.exe`；SHA256 `bd2e9898b9aed4291d654f6e8b322b574e1d177cf8194cf924e11b2bb2f19ad0`，5,871,104字节。未自动启动新进程。

- 最终 v0.3.26 已构建并替换根目录与 source\RapooControl.exe 稳定入口；旧根 EXE 备份于 rtifacts/backups/RapooControl-before-0.3.26-20261205-111927.exe。大小 7,394,304 字节，SHA256 22b9e7f8d249a64323230e263d88f55cfe9e4a6785c9cdc60fb8df9a9d843b73；两个入口哈希、版本核对一致。运行前未见 RapooControl 进程。\n

- 2026-12-05 用户确认退出旧进程后，根 RapooControl.exe 已备份并替换 v0.3.33；SHA256 c5a6ae7b79b840f9fd70cf77901a8c5c3731cc7fa3bbfaa3f00afb3cb7cd09ff，与 source 稳定入口及构建清单一致。报告 source/artifacts/upgrade-0.3.33.json；未启动新版或修改用户设置。此前根旧进程占用项已解决，真实联网更新仍待普通桌面验收。

- v0.3.35交付：source/RapooControl.exe 7,662,592B，SHA256 5ca79cd5a5a47d9ae7edc9ead2acda9cd92de68a634fb13b1217676ab0b82b91，源码manifest核对通过，source旧入口已备份，根PID31956运行未替换。最终独立审查通过；只读扫描脚本实际执行142应用/0可见窗口（受限桌面，不代表用户无应用），Chrome视觉权限阻挡，均不当作真机验收。

- 2026-12-06发布核查：用户在线更新只看到0.3.34，GitHub只读API确认最新正式版v0.3.34，v0.3.35从未上传。source/artifacts/publish-v0.3.35已整理EXE/校验和/更新日志/草稿release.json（不含内部协议资料）。SHA256 5ca79cd5a5a47d9ae7edc9ead2acda9cd92de68a634fb13b1217676ab0b82b91。不能将本地构建称为上线；已有GitHub远端写入自动审批拒绝且本会话无Release上传工具，未绕过。后续须发布后核对public release/asset digest再通知用户应用内升级，不再要求手动退出。
- 2026-12-06 v0.3.36：新增默认关闭的 launcherUsesDefault，启动器前台使用daily、游戏仍继承/直接绑定。85 Rust通过/4 ignored，37 JS通过，Clippy所有目标零警告、fmt/check通过；Chrome模拟原生设置开关默认/保存/重开/关闭及配置不变通过，截图source/artifacts/device-battery-radio.png。旧native-smoke脚本data-key同时选中polyline/button，在artifacts临时副本限定button后10组交互通过，未改产品来迁就测试。两个独立审查未发现问题；真实三角洲与硬件行为待试用。预发布v0.3.36已上线，EXE SHA256 dbb5a268fd9a369d9de64c5a87d3f7e74a80c8e0aa55950d7a02834d8b9b5fe8与GitHub digest一致；正式latest仍0.3.34。未替换用户实例、未推源码、未写生产配置/HID。
# 2026-12-06 正式版0.3.41与本地0.3.42

- 已提交/推送main b560cbe并发布正式v0.3.41（tag同提交，latest已核对）。EXE 7,680,000字节，远端SHA256 f9f18357349b50d6b01694edf934aec14ae2ba0f15b591f81729683059aeb628与本地一致。89Rust/38JS及Clippy/格式/语法通过。没有更改正在运行的用户实例或生产配置/HID。
- 随后本地0.3.42包含托盘临时锁定、独立低电量提醒及后台恢复调度，feature/tray-lock-battery-health三次提交95085b5/170bff0/2f79309。94Rust通过、4项设备/网络测试跳过；39JS、Clippy所有目标、格式/语法通过，通用/Rust/JS独立复核通过。未推送/发布该分支。
- scripts/settings-runtime-smoke.mjs：预览开关/阈值持久化、390px无水平溢出、原生模拟state-changed锁定与load_state重建保持锁定/阈值10通过；10组native-smoke并发/回滚/草稿/旧快照回归通过，修正其旧选择器为button[data-key]以排除引线polyline重名。
- 原生popup测试：无焦点/点击穿透、动画结束和禁用后的100ms空闲timer、低电量截图、低电量期间延后最新切换且不倒序重播、隐藏窗接收模拟resume/device广播推进epoch通过。RecoveryGate测试事件合并、旧完成不吞新epoch、有界三次失败退出。真实Windows休眠/实际硬件重连未在本轮操作。
- 隔离--taskbar-lifecycle-smoke三轮WebView创建/销毁、无WebView时任务栏timer/开关继续运行通过。约9秒资源样本首末工作集29,188,096→37,818,368B、私有提交4,231,168→6,545,408B、handles248→322；含窗口初始化，不代表长期后台内存稳定或优化幅度。报告source/artifacts/background-lifecycle-resources.json；不应宣称真机长期验收。
- 本地EXE source/artifacts/publish-v0.3.42/RapooControl.exe，ProductVersion0.3.42，SHA256 3e44631e5706dd7e059c9c6309e2065a9c2139a84cd29065f08028265e09d665；32项构建清单源文件哈希核对一致，新增lowBatteryBackend清单字段。正式更新通道仍0.3.41。

# v0.3.45 任务栏电量独立缓存（2026-12-06）

- 用户确认故障为“图标还在，变成--%”，不是任务栏窗口消失。旧版新增真实controller调用序列：record_battery(Radio,81)→record_battery(Radio,None)，taskbar读取立即None，回归先失败后通过。后台原逻辑snapshot.is_some()把失败当成功而延后30秒；现在使用有效电量判断并5秒重试、IO忙1秒、到期任务先于新自动切换。
- 任务栏DisplayCache只接受真实读取路径的有效0..100值续期，失败不续期，Radio最多90秒，连接方式变化/恢复事件失效；BT失败仍未知。原始配置Snapshot保持即时未知，缓存不误认硬件配置确认，不改变低电量判断。独立try_lock缓存不再等待snapshot锁。98Rust通过、4设备/网络测试跳过，39JS、Clippy所有目标、格式/语法及两轮独立Rust/通用review通过。
- --taskbar-lifecycle-smoke使用隔离Controller和模拟81%（不是用户真实电量），连续3轮创建/销毁WebView并注入无电量快照，任务栏均alive/visible=true/battery81且timer推进；关闭/恢复开关可重建81%。source/artifacts/taskbar-lifecycle.json。原生产PID43388在测试前后保留，未打开其配置、未发送真实鼠标包。真实长期后台和深睡后的恢复仍待用户实际验收。

# v0.3.47 自定义组合键（2026-12-07）

- 原生codec已支持combo格式，本次主要解开编辑器限制：显式custom分离独立modifier radio和自定义组合，捕获物理event.code及四修饰flags，重新录入清旧值，保存/重开/默认combo完整保留。native-smoke通过Ctrl+C、Alt+A、Ctrl+Shift+S、Ctrl+Alt+F8、Ctrl+Enter、Shift+Space、Shift+Tab、Alt+Escape与F8，以及录入纯修饰未完成、取消不写、独立Ctrl替代旧F8、草稿profileId和并发状态等11组回归。
- 新src/key-capture.js两个单测覆盖编码选择/持久化/IME/重复/AltGraph/无效主键及修饰；Rust补录入组合wire断言和decode_for_profile别名保留/不匹配回退。106Rust通过/4设备网络跳过、42JS、严格Clippy/check/fmt通过，JS/Rust专项和通用复核。原始106Rust含重复#[test]已删除，新增1项别名测试后仍106，不是删除测试场景。
- 浏览器key-capture-smoke：合成四修饰+Delete仅验证编辑器，不触发Windows安全序列；保存重载与1180/900/390px无溢出通过，图片source/artifacts/key-shortcut-*.png。真实物理快捷键输出本轮未执行，未写生产配置/HID，生产PID27932保持运行。
- 上版皮肤扩大目录后缩略图数旧断言19、预算1.1MB失败，实际25个/唯一图片1,281,340B；修为唯一远程fallback rose-pine明确集合与1.4MB预算，逐资源格式/路径/哈希元数据校验保留。上一版严格Clippy重复test/map_or/类型复杂/values/from_ref告警做等效小修，独立提交2034aea并经Rust复核，未扩展皮肤功能。

