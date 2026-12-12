# 原生客户端架构（v0.3.18）

v0.3.52：NSIS增加MUI目录页，InstallDirRegKey带出现有登记目录并保留/D覆盖；GetFullPathNameW支持尚未创建的目标，限制本机非根目录且拒绝覆盖未登记EXE/卸载器。迁移先私有目录备份注册键/入口/卸载器，暂存新EXE并重命名旧登记EXE/卸载器，注册/shortcut/Run全部成功后才清理旧文件，任何提交失败恢复快照与二进制；不递归清目录，跨目录也检查旧版资源防降级，过时卸载器拒绝操作新注册。installation.rs按HKCU登记实际绝对现存目录+固定EXE名及PE版本识别安装，不再对照默认C路径；Status已安装显示实际位置，未安装仅提供建议目录，修复/自启/转发沿用识别结果。配置与皮肤数据仍沿用原AppData，不随程序安装目录移动。

v0.3.51：installation.rs统一当前用户已安装身份、启动转发、WebView2检查、快捷方式/Run修复及UI状态。固定LocalAppData/Programs/Rapoo Control，HKCU安装标记+规范化路径+PE版本共同验证；普通/--background入口只转到同版或更新的有效安装版，--portable和诊断不转发，Run选择亦防降级。在线更新保留原始EXE资产筛选，已安装客户端更新卸载版本信息。NSIS当前用户安装器共享安装/卸载互斥，检查旧版本防降级，以next/previous文件替换及回滚，卸载不递归且保留数据。--check-webview/--prepare-installation在生产单实例/HID前处理；安装器通过命名事件请求退出，既有后台循环在设备worker空闲时检查，Updater忙碌门控及皮肤/Controller IO trylock成功才冻结修改并退出，不taskkill。WebView2缺失时安装微软签名bootstrapper或显示原生下载引导。设置卡片异步读取状态，动作不写UiState，不新增常驻helper/轮询线程；Fixture安装测试隔离注册表、目录、快捷方式及生产退出请求。

v0.3.50：hotkeys.rs在GUI线程拥有一个message-only HWND，以RegisterHotKey/MOD_NOREPEAT注册唯一“锁定／解除自动切换”组合，不安装hook、不轮询、不增常驻线程/helper。global-hotkeys.json独立于UiState配置，避免配置切换覆盖热键；缺省null，80字符上限、明确VK/修饰键表，F12/WinL/WinU/CtrlAltDelete等保留组合拒绝或交给系统注册错误。新注册保持旧绑定，原子持久化成功后swap；失败RAII清理新注册并保留旧值，启动占用保留原偏好并返回registered=false/message。运行期revision拒绝迟到设置，单调ID与WM_HOTKEY lp核对防旧消息执行。GUI命令显式dispatch，shared LockControl门控托盘与热键，Controller.toggle_profile_lock继续在IO锁内序列化，不保存锁定状态；菜单/state-changed同步。录入期间仅客户端前台抑制回调，关闭或销毁窗口重置capture；退出注销热键/销毁HWND。前端单独body dialog避免render破坏录入，保存失败显示内联错误且旧值不变，关闭恢复当前按钮焦点。debug-only hotkeys_smoke在生产single-instance前dispatch，独立identifier/config，不建WebView/不注入键盘/HID，只给自身发送WM_HOTKEY验证共享入口。

v0.3.49：auto_switch_checked在已有IO锁内借用saved来判定无目标或目标已确认；仅需实际切换时clone UiState并释放saved锁，保留匹配后的前台复验/事务/失败恢复。关闭设置窗口仅借用release_window偏好。launcher_ancestors对空roots/path在分配缓存/查询进程前返回。debug-only resource_probe在生产单实例/HID分支之前显式dispatch，独立identifier、配置与WebView profile，只注册模拟读取，使用原生taskbar/OSD timer但不启动设备background；脚本校验二进制调试标记后才运行，最终核对result marker。页面轮换profiles/keys/skins/settings，4次销毁后短测或-Soak五分钟，记录private/WS/CPU/handles/子进程；timerSamples比较ticks递增。正式版剔除该模块，未新增常驻helper或定期压缩工作集。

v0.3.48：DefaultFallback对所有自动daily目标等待连续1500ms，与preserveClientProfile开关独立；每个前台样本在去重前更新，绑定目标或None取消计时，手动切换不经过该门控。switch_notice::Queue按稳定ID daily静默成功，其他ID成功10秒限频（短期记录运行期保留，过期淘汰、关闭开关清空）；任何成功清掉旧pending，错误仍同文本10秒限频。Policy携带持久化active ID，成功Notice携带目标ID，Popup每次tick验证已显示/延后/新通知，自动丢弃过时成功，失败不受active ID过滤，低电量独立。事务回读+落盘成功后才记录成功，不增设备IO/后台线程。浏览器预览同步成功静默/限频，前台进程演示仍为即时交互。

v0.3.47：按键编辑器custom明确区分上方独立modifier radio与自定义录入；src/key-capture.js用event.code与ctrl/shift/alt/meta flags一次捕获，主键限定既有SINGLE_KEYS，忽略纯modifier/IME/repeat/AltGraph，不猜新增设备编码。自定义多个修饰键按Ctrl/Shift/Alt/Win顺序保存combo:，单键继续原字符串；切换独立radio清除旧singleKey，重新录入清除旧modifier。旧combo重开/恢复默认可完整显示与保存。Controller形成transfer后用actions::decode_for_profile仅保留与目标wire重新编码完全相同的combo字符串，避免Win+R/Alt+F4等被decode改名为基本动作；设备写入/回读及事务不变，Snapshot.actions仍按通用decode显示。

v0.3.45：任务栏图标仍在但百分比变--%的路径由一次电量回包缺失复现。battery_status.rs分离DisplayCache与Poll：缓存只由有效读数续期，Radio瞬时缺包最多保留90秒，换连接方式/显式恢复事件清空，BT失败仍未知，过期不续期。Controller.taskbar_battery使用saved+独立缓存try_lock，不再读取配置snapshot锁；原始Snapshot仍即时报告unknown，低电量提醒不使用过期展示缓存。Poll基于有效电量而非“返回Snapshot”判断成功，30秒正常/5秒失败/1秒IO忙；到期查询优先于下一次自动切换，共用原单槽和IO锁，不新增线程/helper/WebView。任务栏原生一秒timer保持独立。

v0.3.42（本地开发版）：运行期profile_locked独立于Settings，托盘切换在IO锁内串行、推进generation并同步StateView，锁定时仅保留active目标（同配置重连仍可核验/恢复），手动切换允许且锁跟随；重启不恢复锁。托盘防重入避免异步回执乱序。低电量开关/阈值分别缺省true/20；原有OSD timer仅try_lock缓存，Reminder未知/断连不重置，回升阈值+5后再下降可重触发。低电量显示4秒，独立通知Policy；其间只保留一个最新配置结果，新结果丢弃过时延后项。原有隐藏OSD HWND记录WM_POWERBROADCAST恢复与DBT_DEVNODES_CHANGED的epoch；后台RecoveryGate合并500ms事件、每epoch最多3次间隔1秒只读恢复核验，未就绪5秒兜底后正常调度，新epoch不被旧完成吞掉。PNP检查移到既有BackgroundTask单槽；不新增线程/helper/WebView，不在广播处理器访问HID。

v0.3.38：配置提示改为当前前台屏工作区右下角通知卡片，距右/底20逻辑像素，宽360、成功高100/失败高132；仍用自身HWND DPI统一布局绘制。白底近直角细边框，左侧蓝/红状态条，上方Rapoo Control标题，下方结果文本（换行/省略）。Popup缓存failed控制绘制，不从正文猜状态。不改变事务/开关/2秒成功/4秒失败/点击穿透与无焦点策略。原生测试追加工作区右下角坐标断言及失败截图。

v0.3.37：Settings.switchNotification缺省true。Controller.save_ui_locked包裹commit，仅活动ID发生变化且原设置开启时，在完整事务（硬件回读+原子持久化/失败恢复）结束后记录运行期Notice；初始化、偏好编辑及同配置重用静默。单槽最新结果，不落盘；相同失败10秒限频。switch_popup.rs为GUI线程WS_EX_TOPMOST/LAYERED/TRANSPARENT/NOACTIVATE/TOOLWINDOW原生窗，100ms timer try_lock读取缓存，前台屏工作区底部显示2秒（失败4秒），禁用立即隐藏，退出销毁；不访问HID、不增WebView/helper、不抢焦点。仅新增窗口重绘用GDI，配置事务时序不变；独占全屏不保证覆盖。前端移除手动成功的重复toast，失败页面提示保留。

v0.3.36：Settings.launcherUsesDefault 缺省 false，软件设置新增“启动器使用默认配置”。自动匹配开启时，EXE 名含 launcher/启动器或常见游戏平台名称的前台进程直接选择 daily，状态规则显示“启动器使用默认配置”；不删改绑定，子进程仍经原祖先链继承，显式游戏绑定仍优先，普通应用不变。识别仅看 EXE 名，不看包含 launcher 的父目录；改名启动器可能无法识别。关闭开关完全沿用原匹配规则。

v0.3.35：绑定匹配增加本次进程生命周期的启动器祖先继承。ToolHelp每秒快照PID/父PID，只有绑定名称及其子树查询image/FILETIME；父出生早于子、PID+出生时间一致才认可边，已核实的边在父退出后保留到子退出，不落盘、不按目录泛化。前台image必须匹配采样路径；网页/显式游戏绑定优先，浏览器与系统shell不从祖先继承，未匹配仍daily。规则解析前后核对前台，目标变化使completed缓存失效。“正在运行的应用”改为主窗口存在且标题非空，PowerShell与已安装目录按路径合并running/windowTitle；无后台helper常驻。

v0.3.32应用绑定：UiState仍为v3，Profile新增serde/default空的applicationPaths（EXE名→完整路径数组）。旧processes不带路径保持名称通配，新选择保存实际本机路径；大小写、分隔符与\\?\前缀规范化，不执行文件。不同配置可用同名EXE但路径必须不相交；通配与任何同名精确规则冲突，32个限制按实际路径数计。前后端共享同等校验，daily不绑定且加载清旧规则。新原生choose_program_files通过Windows多选获取真实路径，仍绑定打开时草稿，取消/迟到结果不得改其他配置；浏览器选择只能取名字且明确按名称匹配，不使用fakepath。

前台采样缓存HWND/完整路径/EXE/标题，HWND变化或每秒重查路径；IO锁内再查当前HWND对应路径与标题，取消后使路径缓存失效。读不到前台不写配置，网页最长标题关键词仍优先于EXE，未匹配daily/600ms防抖/客户端保留策略不变。Transient BindingStatus单独缓存应用、路径、目标配置、命中方式与phase，内容变化才递增sequence并发事件；StateView包含缓存供窗口重建，前端拒绝较旧sequence。状态与硬件applied确认分离，不可用通道不能显示已生效；状态更新不推进配置revision或写磁盘，不增加常驻helper。

v0.3.31：HID匹配事务将固定40ms等待改为20ms及40ms两次检查响应，保留6轮重试和退避；错包/busy只继续读取，不立即重发命令。最初4ms方案在真机读回不稳定，已放弃；20ms是当前接收器验证选择，不是全部固件的已知下限。原始40ms诊断路径仅debug构建保留。638的24字节读块同时解析16字节DPI表及648的byte索引，快照/基线/验证共用，写入集中在事务最终全量回读确认，失败逐项恢复不变。

后台每100ms采样，BackgroundTask单槽运行设备工作，忙时不积压FIFO，完成后重新评估当前目标。ForegroundSample含HWND/进程/标题/revision，锁内复查HWND与网页标题，完成revision与事务锁内状态绑定。调度优先级：配置切换→电量→完整配置核验；后两者每30秒、忙时try_lock跳过并1秒后重试。完整核验保留以发现实体DPI/外部变化，但在worker执行，不阻塞前台采样或任务栏timer。没有新增常驻helper或独立WebView，设备操作使用已有Tauri blocking pool。

过期取消与已确认无需切换须区分：auto_switch_current返回锁内current标志，取消时previous=None，以免A→B→A在完成前回到A后被误认为已处理；同EXE不同HWND也分别采样。

v0.3.30：根据原厂0x52BF4B的byte读取证据，0x648当前DPI索引改为8字节读块首字节（0..6），统一用于快照、事务基线、验证及恢复。旧u32假设在后续状态非零时导致50462723等无效大数，连带拦截按键与DPI事务。其他字节不写入、不推测语义。恢复Windows速度前先GET确认，已在原值则无需SET；需要改变时仍执行SET及回读，失败仍报错。v0.3.29的u32验证假设已被本次原厂及真机证据取代。

v0.3.29（待真机验证）：配置读取不再仅接受 status=1。精确匹配设备信息头 [1,24,32,0] 与配置头 [1,0,0,0]；配置回包没有地址回显，每次读取前先完成设备信息marker，再连续取得两份相同请求长度的配置负载，最多四轮，不稳定则拒绝。写入前同样同步marker，后续保留整体验证。仅 VID24AE/PID1870、FF00/000E、32字节配置集合独占打开，生产事务失败复用同句柄逐项回滚。写入前检查完整键数/块长、u32 DPI索引、当前DPI、报告率和系统指针范围；非活动DPI槽与元数据保持原值。0x648异常不能截断或猜解码。无重试完整事务约1.8秒，快速切换延迟待真机评估。

v0.3.28：任务栏绘制改为UpdateLayeredWindow逐像素预乘alpha，替代v0.3.27色键。SVG与4倍灰度文字mask合成，自动裁剪透明左右边距，30px高时间隔4px；每个Pill仅缓存最后一个Frame，值或高度变化才重建上传。GDI内存DC/DIB由Surface RAII释放，无背景/边框，文字不再用ClearType。

v0.3.27：任务栏电量无背景/无描边，仅绘制细线鼠标与百分比。taskbar.rs沿用黑色color-key原生透明层，独立mouse-taskbar.svg保留外轮廓、减细至64单位，空白SVG像素不预合成浅色底；侧栏原始mouse-status.svg不改。

v0.3.26：后台启动禁用 Tauri 的默认隐形 WebView 创建，窗口仅在用户打开设置时构造。后台循环从启动开始立即设备读取并先更新电量；Radio 读取先取独立电量报文，再读取配置。独立 timer 使用缓存；配置读取/切换故障会失效应用确认，但保留同次已验证的连接/电量，直到下一次读失败或连接消失。不得把此状态当成配置成功。

2026-12-02。Rust/Tauri 2 原生应用复用 src/ 的已确认蓝白界面，浏览器保留演示分支。生产 EXE 内嵌前端，没有 Node 常驻服务。

## 进程与窗口

v0.3.25：实际开发与构建位于独立 `source/` 仓库。任务栏电量不再挂在鼠标通信后台循环末尾，而由 GUI 线程的 message-only HWND 与 1 秒 WM_TIMER 驱动，生命周期独立于 WebView。数据源仅双 try_lock 读取已保存开关和缓存电量；状态忙则跳过本次刷新、保留已显示值，不访问 IO/HID/GATT。退出时停止定时器并销毁自身原生窗口，不增加线程、WebView 或外部 helper。

- HID、磁盘配置、前台程序检测、电量刷新和系统托盘由原生进程拥有。
- 读取/写入在 spawn_blocking 中执行，通过一个 IO mutex 串行；不阻塞 WebView 消息循环。
- 前台检测每 250ms 检查窗口句柄，仅句柄变化时查询程序名。有网页规则且开启自动切换时，对支持浏览器另读取前台标题，标签页切换不要求 HWND 变化；优先最长标题关键词，再匹配 EXE。没有匹配时回daily默认，关闭自动切换则不切。当前EXE前台和空进程跳过，保留手动编辑且不因短暂前台读取失败改硬件；暂时设备错误按5秒退避重试。
- 电量每 30 秒读取；窗口销毁后后台仍工作。任务栏电量复用原生缓存，没有前端 setInterval。
- 设置关闭时按偏好销毁或隐藏 WebView；托盘只提供打开/退出。命名 mutex/event 防止重复进程，第二次启动通知现有进程重新创建窗口。
- 原生按钮执行最小化、最大化、关闭；标题栏拖动使用受限窗口权限。

v0.3.14前台暂停使用is_client_window：查询前台HWND和GA_ROOTOWNER的PID，对比当前进程，涵盖主窗口/内部子控件/所属弹窗。自身前台跳过自动匹配，但不暂停电量轮询；离开自身后清缓存重采样，避免外部窗口标题未变时漏恢复。Controller在IO锁后复查前台归属，防止等待其他操作期间用户回到编辑器仍应用之前采样的兜底。

v0.3.15自身前台暂停由Settings.preserveClientProfile控制，缺省true；automatic_profile集中决定开→None（保留）/关→daily，且尊重autoSwitch关闭。后台预判auto_switch_target和IO锁内执行共用此策略，禁止无条件按当前EXE名跳过。焦点由PID归属、Tauri is_focused和open_window期间RAII opening_client联合判断；WebView重建/显示完成后清opening标记，并明确请求窗口焦点。auto_switch.rs DefaultFallback只在开启保留时把daily目标延迟600ms，进入客户端/匹配规则后清除等待，避免从任务栏回设置的过渡应用触发默认。电量轮询继续，开关修改带原revision保存并立即刷新后台策略。

提示使用单一#toast节点：manual popover独立挂body，在模态dialog之后进入top layer，固定于窗口底部，不改变卡片/弹窗布局。打开/重绘/关闭dialog时重新进入top layer，3.5秒隐藏；旧WebView无popover时改为dialog内fixed节点。aria-live保留，无MutationObserver，禁止恢复sticky插入卡片或仅靠body z-index越过backdrop。

本机 v0.3.1 连续 5 轮销毁/重建后，每轮 WebView2 子进程全部退出；末轮工作集 40,161,280 字节，私有提交 9,515,008 字节。该轮样本仍有增长，长期稳定性待观察。历史单轮为 29,712,384/6,447,104 字节；样本不可当作跨机器固定预算。

v0.3.16 Settings.taskbarBattery 缺省 true（旧设置补 true），只控制 Windows 任务栏鼠标图标＋百分比。taskbar.rs 在 GUI 线程维护一个 Win32/GDI 子窗口，每秒复用 Controller 缓存更新位置/电量，开关关闭销毁，Explorer 重启后重新发现父窗口。窗口点击穿透、不激活；GDI 对象恢复后释放，错误去重。不新增 WebView、外部常驻进程或 HID 轮询。参考旧增强版 osd_pill.cs 的任务栏锚定方式，未修改增强版。主屏横向任务栏使用 TrayNotifyWnd 左侧锚点；竖向、隐藏或空间不足时隐藏，实际多屏布局未验收。

connection.rs 只读识别传输：已验证的配置通道握手优先确认为 Radio；否则枚举活动 RawInput 鼠标 HID 路径、检查 MT760 精确型号及 PnP 父链，BTHLE/BTHENUM 为 Bluetooth，非已知接收器的 USB 父链为 Wired。证据不足返回 None，不能把 VID24AE/PID1870 接收器存在当作有线或无线在线。连接与电量随 Snapshot/StateView 同步；写入失败使二者失效，写入成功确认 Radio。BT/Wired 显示能力不代表已接入其配置写入或电量协议。侧栏颜色映射红/蓝/绿/灰，电量条绿，未知电量显示 --%。

## 数据与同步

v0.3.18 battery.rs使用Windows BluetoothGATTGetCharacteristics/GetCharacteristicValue，只从已确认活动MT760对应的BTHLE\\DEV_父节点下读取Battery Service 180F/Battery Level 2A19。服务/设备集合句柄RAII释放，枚举和缓冲有上限，特征UUID兼容16位和128位，值必须单字节0..100。不写特征、描述符或通知开关。BT读取走专用分支，不向接收器发送配置读命令；进入BT立即调度，之后复用30秒刷新，未知值不借用2.4G旧电量。GATT在原有后台工作线程内执行，不持snapshot/saved锁；Windows调用超时由系统处理，UI线程不直接发起GATT。

应用品牌图标是assets/app-icon.svg，与用户的任务栏鼠标SVG分离；examples/build_icons.rs输出7种尺寸PNG编码的ICO和256px PNG预览，build.rs追踪ICO变化。favicon与侧栏品牌使用同一SVG，原生窗口/托盘使用新ICO。任务栏电量图案仍只渲染用户最新的assets/mouse-status.svg。

v0.3.17 蓝牙识别修复：RawInput返回GUID_DEVINTERFACE_MOUSE，而SetupDi枚举GUID_DEVINTERFACE_HID，完整路径无法直接比较；统一去末尾接口GUID，保留设备实例和COL。Windows登记的“Rapoo BT Mouse”不含MT760，依据本机只读核对的BTHLE服务VID&0224AE_PID&3412补硬件匹配，仍须活动鼠标集合，不能只按品牌/配对记录认定在线。每3秒Controller.refresh_connection在IO try_lock成功时只读检查BT/Wired，状态变化失效电量/applied标记并推送；设备读取确认Radio恢复时推进revision，使同一前台应用重新评估。BT/Wired下暂停自动硬件切换，手动设备修改明确要求2.4G；名称/图片和软件设置仍可保存。

任务栏图标使用assets/mouse-status.svg（来自用户根目录鼠标.svg），resvg关闭默认字体、图片等功能，只在尺寸变化时解析渲染并缓存最多约4KiB BGRA像素。按原胶囊背景合成抗锯齿透明边缘，通过SetDIBitsToDevice绘制；导航直接使用同一SVG，不再手绘鼠标轮廓。不增加WebView或辅助进程。

UiState v3的每份配置拥有名称、图片、按键、进程列表和DPI/报告率/Windows指针速度。顶层三项仅为活动配置镜像。旧v2各配置继承原全局值，新建使用3200DPI/250Hz/速度10；编辑名称、图片不丢性能字段。v0.3.7的default_keys采用固定普通鼠标模板，仅隐藏槽位3保留首次设备原值；新建不复制当前侧键自定义。

v0.3.13 daily是无绑定兜底，应用/网页规则只在非daily配置中匹配。前后端拒绝给daily绑定，且保存不可删daily。读取旧档清其历史processes/websites/applicationNames，不改键位和性能；旧档无daily时补建无绑定普通鼠标默认，保留其他配置/活动ID。容量提升为默认+24份自定义，避免迁移丢满额旧档。读取迁移不立即覆写磁盘，下次事务正常保存落盘。

v0.3.10 添加兼容缺省字段：Profile.applicationNames 是 EXE 文件名到友好名称的显示映射，Profile.websites 是不区分大小写的标题包含关键词（最多32条、每条80个UTF-16单元）。所有配置间同一规范化关键词唯一；最长按 Unicode 字符数比较，同长按配置顺序稳定选择。网页只在支持的浏览器匹配，不推断域名。旧存档缺字段默认为空；应用编辑使用深拷贝，取消不改原配置。

list_applications 在 spawn_blocking 中运行内嵌固定只读 PowerShell，扫描开始菜单快捷方式、App Paths、运行进程、Steam libraryfolders.vdf/appmanifest；不将 UI 字符串拼入命令。图标读取有数量限制，子进程35秒超时、输出8MiB上限；目录只在前端选择器中缓存。Steam EXE 另按选中目录延迟读取，最多6层/30000项/256个EXE及10秒检查，不跟随重解析目录，不执行文件。新应用和游戏不要求先运行，浏览器PWA快捷方式使用标题规则以免误绑整个浏览器。

v0.3.11 手动程序选择器使用一次性隐藏 input 挂到 body，脱离会被 innerHTML 替换的配置弹窗。change/cancel 直接监听并清理，选择结果绑定打开时的草稿引用；弹窗已关闭或草稿已更换时忽略结果。目录与进程异步回调可继续刷新 UI，选中的应用不会丢失或串到其他配置。

v0.3.12 Steam游戏目录扫描仍保留所有EXE，并仅将“安装目录顶层且文件名不含 anticheat/easyanticheat/crash/installer/setup/update/launcher 等辅助标记”的程序标记为recommended。前端置顶推荐候选，将其他程序放入折叠区；搜索时自动展开。无明确候选时不猜测，展示完整列表供人工核对。程序仍不会执行。

默认配置按稳定ID daily识别。加载/首次初始化把其非侧键规范为正常基础，既有侧键5/6保留用户后续修改；保存前原生校验禁止改写其他槽位（3按前值校验），UI点击受保护引线提示“无法在默认配置更改”。本轮交付另按用户要求一次性把当前默认侧键恢复为后退/前进。其他文档的映射不做归一化。

图中10个真实操作对应wire0/1/2、4（顶部DPI）、5/6（侧键）、7/8（侧滚方向）、9/10（竖滚方向）。wire3无UI控件，侧滚轮无按压功能；设备传输仍完整保留11槽，不删除或移位。

原生 Persisted 增加 action_codec=1，旧无标记文件中错误命名的 back/forward 在加载时一次性迁移为 scrollUp/scrollDown，保持原设备值及默认模板行为。新设置的前进/后退使用正确 func3/value16/8；func11/value1/2 表示滚动。系统快捷键和基本动作字节等同时采用基本动作名称显示，编码保持一致。迁移不修改磁盘原件，直到下一次正常原子保存。

原生状态通过 StateView 传输，包含 ui、default_keys、applied_id 和进程内递增 revision。前端提交带 expected revision，过期请求拒绝；忙时收到的新状态排队，操作完成后采用最新版本。较老设备快照不能覆盖较新偏好。

read_snapshot只判断设备是否完整匹配活动配置，不覆盖文档保存的性能。UI始终显示所选文档值，设备偏离时显示尚未应用。set_profile_preference携带profileId/revision，锁内验证后修改对应活动文档；同值设置也强制核验，防止外部改设备后出现假成功。

按键草稿记录 profileId，不能只记索引：用户切出应用后后台可能切换 activeId。图片处理仍采用请求序号、尺寸限制和提交等待。首次原生迁移不会把旧配置的全部按键替换为当前设备快照。

配置文件写入同目录临时文件、刷新并原子替换。磁盘写入失败会尝试恢复设备或启动项，并将恢复结果一起返回。原文件不会被降级为默认数据覆盖。

## 硬件事务

- 主通道 VID24AE/PID1870，Usage FF00/000E，32 字节，报告 ID BA。
- 初始化与设备信息握手后发命令；每次发送等待约 40ms 再 HidD_GetInputReport，忙时有限重试。
- 配置读数据从应答索引4开始，电量在索引2。读取 0x600 的24字节和0x618的20有效字节，得到完整11键。
- 配置切换捕获完整11键、DPI当前表/索引、报告率参数块和Windows速度。按键与性能差量写入，整体验证后落盘；同一事务覆盖自启变更与磁盘保存，任一步失败均尝试恢复所有组件。
- DPI只改当前档，在16字节块中保留其余档和元数据。报告率保留参数块其他字节。
- 回滚逐项尝试，不因某个HID恢复失败而跳过系统速度；失败清除已应用标记与快照确认值、推进revision。DPI物理档位被外部改变时不猜测写回，明确报告恢复不完整。
- Windows速度使用 SystemParametersInfoW；开机启动只使用当前用户 Run 键，命令带 --background。

单键通道使用 func1 + HID键码，鼠标主键使用func3。v0.3.1 增加 func2 组合键（value低字节为修饰键掩码、高字节为HID键码）及 func7/value0 禁用。原厂模型 -1 对应 Disable，0 对应 Null，不能用全零冒充禁用。v0.3.2 的 19 个基本动作由同一编码表双向转换，并修正导航与滚动混淆。完整来源与原值保留规则见 ACTION-CODING.md。无法确认语义的设备值使用raw表示并保持，不将原厂模型func42直接写入设备。完整物理键位映射及未展示的其他动作仍待核验。

## 已修复的两类“无法点击”问题

原桥接通过 MutationObserver 监听整个 app，并在回调里重复改写电量/状态文本，产生微任务反馈循环。受控复现中一次刷新达到51次回调；现在只在状态变化与显式 render 时更新界面。

另外，原生首次读取尚未完成时也可能提交表单，被正确拒绝但看起来没有反应。现在就绪前门控操作并显示读取状态，完成后再开放。构建脚本显式跟踪 dist，防止只改前端后 EXE 内仍是旧资源。

## 保持的边界

指针皮肤 v0.3.22 源码位于独立 `source/` 仓库。内置目录20项，进入皮肤/设置仓库页面才加载目录、远程预览与本地记录；包只按下载动作取回。软件设置的仓库与发现页共用下载状态，过滤已下载项，不增加常驻WebView或轮询。风格筛选与名称搜索可组合，GitHub收集库只作来源入口。Sam Toki Studio 的Bocchi主题注明CC BY-NC-SA 3.0；角色素材版权说明随来源展示。

原生 `cursor_skins.rs` 用串行后台操作管理下载、启用与删除；`cursor_package.rs` 限量读取ZIP，仅提取已知角色CUR/ANI，验证CRC及路径，不执行安装脚本。`cursor_scheme.rs` 使用当前用户Windows指针注册表与SPI_SETCURSORS，写前持久化原方案，回读及刷新成功才确认“已启用”。删除活动皮肤先恢复原方案；仍被系统/恢复方案引用的安装目录拒绝删除。操作不参与鼠标配置事务，不写HID。

所有界面render先保存当前视图main滚动位置，再重建同一视图的DOM并恢复scrollTop；导航改变view后按0初始化。原生电量快照每30秒会触发状态render，此处理避免长列表回顶。

没有修改 `%LOCALAPPDATA%\RapooOfficeDev\CustomKeysPatch\` 或官方配置。用户明确暂不建立 CodeGraph 索引。多设备、宏、云同步、剪贴板共享未纳入当前实现；未知硬件功能不显示假成功。
