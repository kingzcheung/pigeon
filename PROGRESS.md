# PROGRESS

## 当前状态

**阶段：M0/M1/M2 完成；M3 代码进行中（真机链路待恢复验证）**
更新日期：2026-12-14

## 已完成

- 项目初始化（cargo 包 `pigeon`，edition 2024）。
- 环境与能力探测（只读，未改设备）：
  - 真机：HUAWEI Mate 80（`VYG-AL30`），`OpenHarmony-7.0.0.130`，API 26，HongMeng Kernel 1.13.0 aarch64。
  - hdc 3.2.0f 可用：`/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/hdc`，server 监听 `127.0.0.1:8710`。
  - `hdc shell` 身份 `uid=2000(shell)`；`/storage/media/100/local/files` 无读权限；`/sdcard` 不存在。
  - 截图链路验证通过：`snapshot_display` → `/data/local/tmp` → `file recv`（4.6MB/s）。
  - `bm dump -a` / `bm dump -n <bundle>` 可用；`hilog -x -z <n>` 可做快照式日志读取。
  - 构建环境：Rust 1.100.1，仅 CommandLineTools，无 Xcode；GPUI 开 `runtime_shaders` 后 build 通过（cbindgen/libclang 风险已排除）。
- **M0-1 依赖锁定**：`gpui = "=0.3.0"`、`gpui_platform = "=0.3.0"`（features `font-kit`、`runtime_shaders`）、`mtp-rs 0.43`、`futures-lite 2`、`rfd 0.15`、`thiserror 2`、`anyhow 1`。
- **M0-2 窗口骨架 + 验收**：1180×780 / 最小 960×640 / 透明标题栏 / `QuitMode::LastWindowClosed` / `--probe` 诊断模式。截图验收：中文「斑鸠助手」渲染正常、深色主题跟随系统、红绿灯按钮正常；AppleScript 点关闭按钮后进程退出（关窗即退验证通过）。
- **M0-3 hdc 模块**：`src/hdc/{mod,error,paths,parse,client}.rs`；真机 `--probe` 通过（序列号、机型、API 版本解析正确）。
- **M0-4 质量门禁**：`scripts/check.sh`（fmt --check / check / test / clippy -D warnings）；当前全绿。
- **M0-5 模块空壳**：`src/state.rs`、`src/mtp/mod.rs`、`src/ui/mod.rs`；`src/theme.rs` 18 色 × 双主题 + WCAG 对比度单测。
- **M0-6 GPUI spike（代码层）**：`examples/spike_gpui.rs` 覆盖 6 项能力，编译通过、clippy 全绿；结论与 12 条 API 坑清单写入 `docs/spike-gpui.md`。
- **M0-7 MTP 真机冒烟**：`examples/mtp_smoke.rs` 全链路通过——连接（`reuse_existing_session(1)`，见 D-018）、列存储（我的手机，476GB）、根目录 8 个媒体目录、下钻 Download、下载 470B 文件字节数校验。
- **M1-1 语义 token 验收守卫**：`scripts/check.sh` 新增「视图无硬编码色值」检查（grep `src/ui/` 下 `0x......` 字面量即失败）；theme.rs 与计划 5.2 规范 18 色 × 双主题逐项对齐。
- **M1-2 主题运行时切换 + 持久化 + 外观监听**：`ThemeMode`（跟随系统/浅色/深色）+ `theme::resolve`；`state.rs` 手写单键配置 `~/Library/Application Support/Pigeon/settings.toml`（不引入 serde）；根视图注册 `cx.observe_window_appearance` + 临时切换胶囊（M1-6 移入设置页）。真机验收：
  - 系统切浅色 → UI 即时变浅；切回深色 → UI 变深（监听双向生效）；
  - 点击胶囊即时切换 + 写盘（用户实测「深色」，配置文件生成）；
  - 手写 `theme = "light"` 重启后系统深色下 UI 为浅色（加载 + 覆盖 + 持久化）；
  - 单测：存读往返、损坏配置回退跟随系统（17 passed）。
- **M1-3 侧栏 + 最小路由**：`ui/sidebar.rs`（品牌区、设备胶囊、6 项导航、底部传输摘要）；`state.rs` 加 `Page`/`ConnState` + `available_for`（4.3 状态机表）+ 矩阵单测；根视图 = 侧栏 + 页壳内容区 + 临时连接态循环控件（M2 接探针后移除）。真机验收：
  - 未连接态仅「设置」可用且选中，其余禁用弱色；受限模式态 5 页解锁（黄点胶囊）；
  - CGEvent 真点击验证：点导航「文件」→ 内容页标题与选中行同步切换（点击切页）；
  - 解读记录：4.3 表 HdcOnly 未列「设置」，但设置承载全局功能（M4-5），按任何状态可用实现；计划说「7 页」但 5.4 只规格 6 页，先按 6 项导航落地。
- **M1-4 顶栏**：`ui/topbar.rs`（56px、页标题、面包屑插槽、操作区）；`Page::topbar_actions` 每页操作映射 + 单测；操作点击记录 last_action 展示于内容区（M2-M4 接真实逻辑后改 Toast）。真机验收：设置页无操作、文件页「刷新」、截图页「截图」标题与操作均正确；操作点击后说明行出现；Ready 态绿点全解锁。面包屑插槽为空结构占位，M3-4 接 Crumb。
- **侧栏红绿灯避让修复**：用户反馈品牌区与系统窗口按钮重叠；侧栏全高布局下红绿灯落在侧栏顶部，品牌区 `pt_4`→`pt_12`（48px）让开系统按钮区，截图复验无重叠。
- **lucide 图标集成**（用户指定 lucide.dev）：SVG 子集 vendored 到 `assets/icons/`（ISC 许可证随附，现 13 个：导航 6 + refresh/download + chevron×2 + close + info/check）；`ui/icons.rs` 用 `include_str!` 嵌入 + `Svg::data` 渲染；导航与顶栏操作已接图标。真机双主题验收：tint 随选中/可点/禁用三态变化。三个坑：`Svg` 必须设 `text_color`（否则静默不画，gpui 把该色交给 resvg 解析 currentColor）；布局尺寸取 style 而非 SVG 固有尺寸（需 `.w()/.h()`）；`Styled` trait 不在 prelude 需显式导入。
- **M1-6 路由容器化**：内容区统一容器（`RootView::content`：固定内边距 + 垂直滚动容器 + 调试行），页内元素由新模块 `ui/pages.rs` 按路由产出，切页仅替换子树、容器不重排；设置页落地外观主题卡（三态按钮，M1-2 临时胶囊移入）；`save_error` 从 RootView 收编进 AppState（写盘失败在设置页三句式提示）；移除走查入口与 gallery 模块（组件库保留，`components/mod.rs` 加模块级 `allow(dead_code)` 注明接线随 M2-M4）。真机验收：六页逐个点击切换，顶栏标题/侧栏选中/内容同步且容器几何一致无抖动；设置页切浅色 → 重启后保持；环境已恢复（配置清除、应用关闭）。
- **M1-7 双主题视觉走查**：六页 × 深浅两主题窗口级截图逐页核对（切页无抖动、图标三态 tint、连接态联动、主题持久化、对比度以 theme.rs WCAG 单测为基线），无阻塞视觉问题；走查记录落档 `docs/m1-walkthrough.md`。曾疑似浅色选中图标偏色，裁切复验为小图误判。环境已恢复。
- **M2-1 探针完整化**：`DeviceInfo` 补 brand（`const.product.brand`）/os_version（`const.ohos.fullname`）/kernel（`uname -r`，真机验证唯一稳定来源）；新增 `HdcError::VersionMismatch`（stderr 含 version/connect failed 归类）+ `kind()` 类别标识；`cargo test -- --ignored` 真机确认全字段有值（HUAWEI / OpenHarmony-7.0.0.130 / HongMeng Kernel 1.13.0 / API 26）。
- **M2-2 轮询 + 差量回写**：`RootView::start_probe_loop` 用 `cx.spawn` async 闭包 + `background_executor` 2s 顺序轮询（上轮结束才下轮，不堆积），探针在后台线程、UI 线程只做差量回写（设备/连接态/错误类别有变才 notify）；移除模拟连接态调试行（cycle_conn）。真机验收：`HDC_BIN` 空输出桩 → 灰点「未连接」（NoDevice 分支）；真 hdc → 黄点「受限模式」；`hdc kill` 不能模拟拔线（client 会自动重启 server），物理拔插留待 M2-6 人工回归。gpui 坑：`cx.spawn` 是 async 闭包形式 `async move |this, cx|`（this 为 WeakEntity），普通闭包形式推断失败。
- **M2-3 概览设备卡 + M2-4 快捷操作**：设备卡按用户要求改为**手机壳样式**（外框 + 挖孔摄像头 + 屏内型号/系统/脱敏序列号/kernel + 「— 需要 MTP 连接」+ home 指示条），右侧连接态胶囊 + 2×2 指标；快捷操作四卡（截图/装应用/日志跳页，重启二次确认面板）。真机验收：双主题截图核对；二次确认面板渲染与取消正确。重启执行路径改 `hdc target boot`（`hdc shell reboot` 不可靠：need connect-key 且退出码 0）；client 层加 `[Fail]` 输出守卫判失败（有单测）。**重启执行按用户要求不再主动实测**；断开→回退→恢复链路有一次误触发实测佐证。
- **M2-5 错误引导空状态**：`ui/empty_states.rs` 按探针错误类别给三句式 + 可复制命令 + 重新检测；概览改为任何连接态可用（承载错误引导，对 4.3 表的解读偏差已记此处）；修复未授权态 targets 带序列号时的污染（has_unauthorized 优先判）。桩验证：NoDevice/Unauthorized/VersionMismatch 三类空状态截图核对；复制命令 pbpaste 验证通过。
- **M2-6 回归记录**：`docs/m2-regression.md`；软件等价态五类已验，物理拔插/睡眠唤醒/换口留人工清单。
- **M3-1 会话管理（代码完成，真机验收被链路挡）**：`mtp/session.rs` 退避打开（首试 + 1s/2s/4s）、`close()` 消费式释放、`storages()` 枚举视图、`MtpError` 三句式；实测发现 close 后手机侧间歇忙窗口 → 独占也纳入退避重试。10 次开关残留测试（ignored）被链路中断挡住，后台任务在等链路恢复后自动跑。
- **M3-2 容量回填（代码完成）**：探针循环里设备在线时挂 MTP 会话、断开即释放；`state.storages` 差量回写；概览手机壳与指标卡容量回填真实值（`format::human_bytes`，十进制 GB，有单测）；未接通保持「—」口径。
- **M3-3 目录模型（代码完成）**：`mtp/list.rs` Entry 映射 + 目录优先不区分大小写稳定排序（单测）；`list_dir(storage_id, parent)` 读一层；根目录对照真机测试（ignored）待跑。
- **M3-2 容量回填（真机验收通过）**：概览指标卡与手机壳回填真实容量（总 476.3 GB / 可用 373.6 GB，与手机设置口径一致）；传输类指标保持「—」。
- **M3-3 目录模型（真机验收通过）**：根目录 9 个媒体目录与手机一致；目录优先 + 不区分大小写稳定排序。
- **M3-4 文件页导航（真机验收通过）**：下钻 Movies 三层文件带大小、返回回根目录、根目录返回按钮禁用、面包屑跳转；门禁全绿。
- **文件管理器式改造 + 点击预览（真机验收通过）**：三列可排序表头/对齐列/状态栏/预览卡/空目录文案/不支持三句式/关闭均截图核对；**图片预览渲染真机验过**：截图目录 jpg 经 MTP `download_to_vec` 下载后渲染在预览卡（/tmp/pv-8.png 佐证）。
- 排查记录：MTP 独占残留曾来自漏杀的应用实例；视图差异（9 中文目录 vs 8 目录）是手机 MTP 媒体/文件两种 USB 视图模式，非 bug。
- **文件页布局迭代（用户反馈驱动，真机验收）**：返回/刷新/面包屑上顶栏；内容区无预览时整个给文件管理器；预览改右栏定宽面板且撑满高度；列确定性宽度（视口减法）+ 长名截断；布局坑四条落档 `docs/spike-gpui.md`。
- **M3-7 上传（引擎完成 + 拒收验收；GUI 对话框操作/拖拽/文件视图 happy path 留人工）**：`run_upload` 流式 256KB 分块（unfold，整文件不进内存）+ 设备侧冲突改名 `device_name`（单测）+ 取消经 progress 回调 Break + 失败/取消清理半成品；顶栏「上传」+ rfd 选文件 + 文件区拖拽入队（`on_drop::<ExternalPaths>`）；**真机 quirk：Mate 80 媒体视图拒收 SendObject（InvalidParentObject→StaleHandle），ignored 探针双结果验收通过（拒收无残留）**；happy path 需手机切 USB「传输文件」后复测。
- **崩溃修复（真机 crash 实录）**：rfd 模态曾跑在 `update_entity` 回调里 → 模态循环排主队列时探针任务 `entity.update` 撞 `AppCell::borrow_mut` abort；已改为对话框放 `cx.spawn` 任务里跑（下载/上传同修）；坑落档 `docs/spike-gpui.md`；修复后真机走完对话框开关循环不崩。
- **概览布局再优化（用户反馈驱动）**：截图块从 Hero 卡之后的独立空卡收进 Hero 右栏（连接行/2×2 指标之下，上分隔线区隔），图限宽 360/高 420；删「装应用」快捷卡（用户：没有意义——应用页是列表浏览，装 hap 未落地前入口误导）；快捷操作剩日志 + 重启。门禁 33 passed / clippy 0；真机渲染确认。
- **截图并入概览（用户反馈驱动重构）**：撤销独立截图页（Page::Screenshot 变体/导航/路由/快捷卡全删，侧栏 5 项）；`ui/screenshot.rs` 改 `panel()` 卡片内嵌概览 Hero 卡之后（手机壳同区域）；抓取/保存/复制/耗时/三句式不变；Icon::Camera 随快捷卡删除而移除变体。门禁 33 passed / clippy 0 / check.sh 全过；概览内嵌面板真机渲染确认，概览内点抓取按钮留人工。
- **M4-2 应用列表（真机验收通过）**：`hdc/apps.rs`（`bm dump -a` 解析纯逻辑单测 + ignored 真机测试）；应用页搜索框（TextInput observer 实时过滤）+ 统计 + 虚拟列表；**真机 261 个 bundle 渲染、顺序与 `bm dump -a` 一致**；过程修两个真 bug：① `hdc -t` 放 shell 之后会 [Fail] 且退出码 0（screenshot/apps 同修，-t 必须全局前置）；② render 里经 entity map update 自己 → 递归更新 panic（搜索框实体改住 RootView 字段、render 直接赋值）；③ uniform_list 列缺 h_full 列表高度 0。留人工：搜索框中文 IME 组字、数量与手机设置页比对。
- **连接态判定 bug 修复（用户反馈：能传文件却显示受限模式）**：`ConnState::Ready/MtpBlocked` 生产代码从未赋值（M3 欠账），2s 探针成功一律写 `HdcOnly` 且会把已建立的 MTP 态降级。修复：`state::probe_conn` 纯函数（成功只升不降）+ 单测回归；`attach_mtp` 接通即升 `Ready`；探针循环里 MTP 打开失败分类——`Exclusive→MtpBlocked`（设备被占用）、其余维持 `HdcOnly`。真机复验：侧栏与概览连接行均显示「已连接」。
- **概览第三轮重构 + 传输指标接真数据（用户多轮反馈）**：手机壳改苹果式比例（屏内径 268×593 = 截图 1280×2832 同比例，截图满屏无黑边、图自身圆角贴合防溢角）；壳内规格表（型号/系统/API/脱敏序列号/内核/品牌·型号 + 中央 Lucide 手机图标锚点 + 存储用量小条），解决「太空洞」「信息太靠边」；右栏 stretch 填满 + 快捷卡/指标/存储条等分；**本次传输/平均速度接真实队列**（TransferItem 加 started/ended，poller 记录；空闲显「空闲」、完成传输算均速；`state::avg_speed` 纯函数 + 单测）。真机复验：壳内规格与存储条渲染正确、空闲态文案正确。
- **M4-3 安装 hap + 卸载（引擎真机验收通过；rfd 对话框 UI 操作留人工）**：`hdc/apps.rs` 加 `install_hap`（`hdc install -r`）/`uninstall_bundle`（`bm uninstall -n`）+ 错误翻译纯函数 `translate_install_error`/`translate_uninstall_error`（签名/版本冲突/权限/系统应用/不存在，各三句式 + 单测）。**真机 quirk 实录**：安装/卸载失败时 hdc 退出码仍为 0、错误埋在 stdout（`error: ... code:9568320 no signature file` / `code:9568380 uninstall system app error`），引擎按 stdout 关键字判失败。真机 CLI 验收：unsigned 包→签名错误文案、signed 包（com.kingzcheung.ximamusic）→install successfully、卸载→successfully、系统应用卸载→system 错误文案。UI：应用页头「安装 hap」按钮 + 行内卸载图标 + 二次确认面板 + 结果行（成功绿/失败红三句式）；rfd 选文件放任务里跑（崩溃教训）。顺带修 `bm dump -a` 首行 `ID: 100:` 被当应用名的解析漏网（统计 261→260）。留人工：rfd 对话框内选包安装/卸载的 GUI 操作、卸载后列表即时刷新观察。
- **M4-4 日志（引擎真机验收通过；过滤/搜索/导出 GUI 操作留人工）**：新建 `hdc/logs.rs`（`hilog -x` 全 buffer 非阻塞 dump + 客户端取 tail 500；真机 quirk：`-x -z` 组合报 CODE -31、`-z` 打完继续阻塞 follow，故用 `-x` + 客户端 tail；`parse_hilog_line`/`keep_level` 纯函数 + 3 组单测）；新建 `ui/logs.rs`（级别 pills 选中级别及以上、搜索框 tag/消息子串、导出 rfd 存盘放任务里跑、耗时上屏）；`AppState.logs: LogState`；`go_to` 懒加载；`logs_search` 懒建同 apps_search 模式（render 直接赋值防递归 panic）。真机复验：500 行渲染、抓取 0.27s（出口条件 500 行 <2s ✓）、级别着色（W 警告/E 危险）正确。留人工：级别 pill 点击、搜索框输入（中文 IME）、导出存盘观察。
- **品牌图标定稿（用户自绘，两次迭代）**：`assets/brand/dove-avatar.svg` 现为字母 P 品牌标识（P for Pigeon）：暖纸色 squircle 底板 + 石板灰几何字干/字碗 + 铁锈红短锥喙（根部凹弧贴合字碗外沿），4 图形、无 clipPath/mask/filter、渲染器无关；macOS 规范（边距 ~8%、rx ≈ 0.22、光学居中、不出血）。M5 由它渲染 10 尺寸 PNG 集 + `iconutil` 出 `Pigeon.icns`，Dock/DMG 均已应用并真机确认。
- **M5-2 release 构建（真机验收通过）**：`cargo build --release` 产出 15.2 MiB 二进制；release bundle 真机启动 2.4s（首启含 runtime_shaders 编译）、概览真机数据渲染与 debug 一致；数字与可选优化（预编译 metallib）记录在 `docs/m5-release.md`。
- **M5-3 ad-hoc 签名（本机验收通过）**：`codesign --force --sign -` + `--verify` 通过、DR 满足；签名后 release bundle 启动正常。另一台 Mac 放行验收留人工清单。
- **M5-4 DMG（本机验收通过）**：`scripts/release.sh` 一条链（build → bundle → 签名 → DMG，staging 含 Applications 软链）；DMG 6.1 MiB，`hdiutil verify` VALID，挂载/卸载实测干净。出口条件「干净 Mac 安装后识别设备并完成一次传输」留人工。
- **M5-5 文档（完成）**：README（能力/不做什么/安装/已知限制/开发/署名）、CHANGELOG 0.1.0、LICENSE（MIT + Lucide ISC + gpui examples Apache-2.0 署名）。
- **目录拖拽上传 + 上传完成自动刷新（用户反馈驱动；引擎真机验收通过，GUI 拖拽用户实测通）**：
  文件页 `on_drop` 分流文件/目录：目录走 `start_upload_dir` 入队为**一个传输作业**（面板不炸成逐文件条目）。
  `mtp/transfer.rs` 新增 `walk_local`（纯逻辑：目录优先 + 不区分大小写、symlink 整体跳过、总字节）
  + `ensure_dir`（create_folder 冲突加序号；句柄报 0 退化为重列按名匹配）+ `run_upload_dir`
  （设备侧建同名文件夹、镜像树、逐文件流式上传、总字节累计进度、取消在文件间检查、已建目录保留）；
  `run_upload` 的流式核心抽成 `stream_upload`（`done_base` 累计参数单文件/目录共用，失败半成品清理同迁）；
  `RetrySpec::UploadDir` + `TransferJob::UploadDir` 重试可跑；队列面板标签「上传·目录」。
  真机探针 `upload_dir_roundtrip_then_cleanup`（ignored）通过：建树 + sub 镜像 + 2 文件 + 字节校验 + 递归清理全对
  （媒体视图直接收下，无拒收）；用户 GUI 实测拖目录入队成功。坑两条：LIFO 栈下目录要在**出栈时**产出才是前序（发现时产出会乱序，单测抓出）；探针被运行中的 app 挡独占，退 app 再跑。
- **上传完成自动刷新当前目录（用户反馈：传完列表不刷）**：poller 检测上传终态且目标句柄 == 当前浏览目录 → `load_dir` 重载（当前目录在循环前读，避免循环内 `&mut transfers` 撞借用；取消/失败也刷——可能已有部分文件落盘）；`state::upload_hits_current` 纯函数 + 单测（edition 2024 let-chain，clippy collapsible_if 踩过）。
  门禁 43 passed / 8 ignored / clippy 0 / check.sh 全绿；release bundle 重打换上 `/Applications/Pigeon.app`。**留人工**：拖完目录后列表自动刷出观察（含单文件上传后刷新）。
- **版本号 0.1.1 + GitHub Actions 发布 CI（用户要求）**：版本五处同步（Cargo.toml / Info.plist /
  release.sh DMG 名 / README / CHANGELOG；设置页「关于」走 `env!("CARGO_PKG_VERSION")` 自动跟）。
  新增 `.github/workflows/release.yml`：`push` `v*` tag 或 Release `published` 触发，macos-latest（arm64）
  跑同一条 `scripts/release.sh` 链（不另写构建逻辑），`softprops/action-gh-release` 附 DMG 到对应 Release
  （幂等，无 Release 则建）+ upload-artifact 兑底；防呆：tag 版本 != Cargo.toml 版本直接失败；
  concurrency 按 ref 串行（tag push 与 release published 可能先后触发）。README 开发段补发布说明。
  产物为 arm64 ad-hoc 签名（D-015 口径）；未来可矩阵 arm64/x86_64 或 universal，未做。
  0.1.1 bundle 已重打换上 `/Applications` 并真机重启确认。
- **README 改版（用户反馈：CI 不写进 README，写明项目是什么 + 给截图）**：删开发段的 CI 段落
  （CI 说明留在 workflow 注释与本文件）；开头加四张真机窗口级截图（`assets/screenshots/`，
  概览/文件 × 深浅两主题，概览手机壳内为真机实拍）。截图工具链：`screencapture -l <winid> -o`；
  坑两条：应用主题若被设置页钉死（settings.toml `theme`）则切系统外观无效，要改配置重启；
  截图按钮与文件行同坐标，先确认当前页再点。
- **验收工具坑（记录防再踩）**：`.app` 经 LaunchServices 启动时窗口 owner 名是 **CFBundleDisplayName「斑鸠助手」**，直跑二进制时才是进程名 `pigeon`。`/tmp/winid.swift` 曾按 `owner == "pigeon"` 匹配，导致 bundle 实例被误判「无窗口」，排查浪费一轮；已改为双名匹配。排障时先 `CGWindowListCopyWindowInfo` 全量 dump owner，别信单一名字匹配。
- **概览页布局重构（两轮用户反馈驱动，终版合并设计）**：第一轮弃手机壳改纯仪表盘 → 用户反馈「手机样式就是为了显示好看」→ 终版合并：**左栏手机壳视觉锚点**（beautified：细边框 + `shadow_lg` 投影 + 大圆角 + 灵动岛/home 条；idle 态屏内相机图标 + 两行引导，截图满屏不变）+ **右栏现代仪表盘**（身份 header：型号/系统/内核/脱敏序列号 + 连接胶囊 + 截图按钮 → 存储/本次传输双 tile（空卡删除，均速并入小字）→ 最近传输历史卡（最新在前 5 行，空态居中引导，有完成项给「清空完成」）→ 紧凑按钮行日志/重启）。`TransferShared::current_state()` 只读访问器。**坑记录**：brand svg 走 gpui svg 渲染器（usvg）不出图且错误静默（无 logger 时 `log::warn` 丢弃），idle 态改用 lucide 相机图标；brand svg 仅用于 icns。（灵动岛/home 条贴左 bug 已修：beautified 重写漏了屏幕容器 `items_center`，真机复验居中）。
- **应用列表中文名映射（用户拍板：应用内维护表）**：真机实测 `bm dump -n` 只给资源引用（`$string:app_name`/`$media:layered_image`），资源库 shell 拒读 → 中文名/真图标无法从设备解析。新增 `src/appnames.rs`：24 条「真机确认存在 + 名称有把握」的 bundle→中文映射（宁缺毋滥，键唯一/格式单测）；应用页双行（中文主名 + bundle 副名），未映射回落 bundle 名；搜索框文案改「中文名 / bundle 名」且匹配中文名。真机验证：支付宝/浏览器/计算器/日历双行渲染正确。**留人工**：搜索框合成按键输入不可达（既有清单同类），中文搜索匹配待人工验。
- **搜索框无响应双根因修复（用户报告：退格无响应、过滤不生效）**：
  1. **TextInput 从来没有点击聚焦**：TextElement 纯 paint 零鼠标处理，输入框永远拿不到焦点、键无处可去。补 `.id()` + `on_click` → `window.focus`。**gpui 0.3 坑：fluent `on_click` 只在 `Stateful<Div>` 上（`.id()` 转换后），裸 Div 没有**——topbar/button 的链都以 `.id()` 开头所以从未暴露；探针实证（无 id → E0599，有 id → 解析到 Stateful）。
  2. **搜索 observer 订阅被 drop**：`let _keep_sub = cx.observe(...)` 局部变量 render 结束即释放、观察立即失效，filter 永不更新。改存 `RootView.input_subs: Vec<Subscription>` 字段。
  3. **编辑键 action 声明了却没绑键**：`actions!` 只声明 `Backspace/Delete/Left/Right/Home/End`，main 里只绑了 enter/escape → 按下退格无 action 派发，文本删不掉（用户二轮报告「输入的无法删除」）。main `bind_keys` 补六个编辑键绑定，无输入框聚焦时 action 空转、无副作用。
  验证：on_click/replace_text 探针真机确认聚焦与文本注入链路通；合成键盘路径在本机不稳定（CGEvent session/pid 直投多数不通，且 Rime 会拦截合成键：`a` 组字成「工」、return 被候选确认吃掉），**过滤/退格端到端留人工清单**：真实键盘验应用页与日志页搜索、退格、中文匹配。
- **M5-1 应用元信息（Dock 图标真机验收通过）**：斑鸠图标（用户定稿 svg）→ qlmanage 渲 10 尺寸 iconset → `iconutil` 出 `assets/brand/Pigeon.icns`；`assets/brand/Info.plist`（bundle id `com.kingzcheung.pigeon`、显示名斑鸠助手、v0.1.0、LSMinimumSystemVersion 13.0、developer-tools 类目）；`scripts/bundle.sh` 组装 `.app`（MacOS/pigeon + Resources/icns + Info.plist）。真机复验：`open Pigeon.app` 启动、菜单栏名「Pigeon」、Dock 显示斑鸠剪影图标（奶油底 squircle）。
- **改代码后必须重打 bundle 才是用户跑的那个（本轮踩过）**：`cargo check/test` 只进 target 缓存；用户实测拖目录无反应，根因是 `/Applications/Pigeon.app` 还是 M5 旧二进制。改动要真机 GUI 验收时跑 `scripts/release.sh` 并 `cp -R` 到 `/Applications` 再重启。
- **M4-5 设置页（真机渲染验收通过；rfd 选路径 GUI 操作留人工）**：四卡布局——连接（hdc 路径覆盖：`paths::set_hdc_override` 进程级 OnceLock 槽，`find_hdc()` 最优先读它，六处后台 spawn 调用点不改签名即即时生效；更改…/恢复自动探测）、传输（下载目录显式入口，复用 M3-6 记住逻辑）、外观（跟随系统/浅色/深色三 pills）、关于（版本 + 定位 + Lucide ISC / gpui examples Apache-2.0 署名）。配置格式加 `hdc_path` 键（手写单键解析扩展 + save 写出）。真机复验：四卡等宽渲染、pills 状态正确。留人工：更改… 弹 rfd 选 hdc/选目录、覆盖后 hdc 探测生效观察。
- **M4 里程碑完成**：四个工具页（应用/日志/截图并入概览/设置）全部真实数据，出口条件「无示例数据」达成；留人工清单见各节。
- **M4-1 截图全链路（真机出图验收通过）**：`hdc/screenshot.rs`（snapshot_display → file recv → 远端 rm 清理 → 读字节；端到端耗时上屏；锁屏/未授权/无设备三句式 `failure_message`）；`ui/screenshot.rs`（抓取/保存…/复制三按钮；保存走 rfd 任务里跑——update_entity 模态会 abort 的教训；复制走 gpui 图片剪贴板条目）；`ShotView` 状态（loading/bytes/image/error/elapsed/saved）；真机走查：截图页路由通、无设备文案与按钮禁用正确；**手机在线后抓取成功出图**（锁屏状态也能抓到锁屏画面，故锁屏不报错属设备行为）；留人工：保存…/复制、耗时读数核对。**概览化重构完成并真机复验**：截图并入概览——快捷操作卡（右栏顶部）点击直接抓取、结果显示在手机壳屏幕内 + 壳下结果行（耗时 + 「图为抓取时刻的实时画面」语义明示 + 保存/复制）；独立截图页撤销；手机壳按反馈放大到 292×620（挖孔摄像头/侧键/home 指示条）。真机复验：点击抓取 0.7s 出图、壳内显图、快捷卡三枚在右栏顶部；「截图与手机当前画面对不上」确认为手机状态在点击后变化（点击时锁屏、查看时已解锁），非管线问题。
- **M3-10 能力边界提示（完成）**：`MtpError` 新增 `WriteDenied`/`Busy`/`UnsupportedOp`/`Gone` 四变体（三句式），`from_mtp` 映射 StaleHandle/AccessDenied→WriteDenied、Busy、Unsupported、NotFound→Gone，未知进 Other 保留原文（映射单测）；文件页表头 info 开关弹「能力边界卡」：媒体目录映射说明 / 写操作需切「传输文件」/ 厂商能力不提供；全库无「读取失败」误导文案（grep 守卫过）。
- **M3-9 增删改（代码完成；GUI 交互留人工）**：`mtp/ops.rs`（create_folder/rename/delete + `validate_name` 纯逻辑单测）；文件页表头尾「新建文件夹」入口 + 行内重命名/删除（二次确认）；`components/text_input.rs` 移植 gpui examples/input.rs（Apache-2.0 署名；保留 EntityInputHandler 支持中文 IME；enter/escape 全局绑定 Confirm/Cancel）；操作失败三句式进状态栏（danger 色）；新增 theme token `text_placeholder`/`selection_bg`（双主题）；门禁 30 passed / clippy 0 / check.sh 全过。
- **M3-8 传输队列（代码完成；GUI 排队观察留人工）**：`ui/transfers.rs` 队列面板（摘要计数 + 排队/传输中/完成/失败标签 + 速度 B/s + 重试 + 清空完成项）；串行 worker（`claim_next` 单消费者 + `TransferJob` owned 作业）保证同时只跑一个传输；排队中取消直接终态；重试换全新 shared（清取消标志）重新入队；轮询线程 200ms 差分算速度，全终态自停；门禁 29 passed / clippy 0。
- **M3-6 下载（真机验收通过）**：`src/mtp/transfer.rs`（分块下载 + 共享原子进度 + 取消）；行尾下载图标 → 首次 rfd 选夹对话框（真机验弹出）并记住 `download_dir` 配置；冲突改名 `name (1).ext` 真机验（ls 见 `(1).jpg`）；传输面板：名称/进度条/百分比/终态/目标路径/取消；真机下载 623.7KB 落盘字节一致；取消验收走 ignored 真机测试（全扫取最大文件 + 50ms 置标志）：Cancelled + 半成品删除 + <3s 通过；预览头长文件名顶掉关闭按钮的 bug 已修（名称列截断 + 关闭按钮 flex_shrink_0）。
- **M3-5 虚拟列表（代码完成，真机验交互；大规模性能留人工复测）**：文件页列表改 gpui `uniform_list`（只渲染可见区间，行高固定 44px）；真机验：55 项目录滚轮 30/60 格上下滚动、行点击下钻/预览、hover、状态栏钉底均正常；**真机无 1k/10k 条目目录（截图 55 项、微信 17 项为最大），60fps/不卡死标准列人工复测**，待 M3-7 上传功能造大目录后复测；排查中「点击无反应」一段是我根目录行映射算错（微信=326、截图=376），非功能缺陷。
- **M1-5 基础组件库**：`ui/components/`（button/nav/cards/feedback/data/controls 六模块 + mod 回调类型别名 ClickCb/ToggleCb/CrumbCb；gallery 走查页随入口在 M1-6 移除）；12 组件按 5.3 落地：Button 四变体 + 禁用/loading（loading 以禁用外观 + 文案简化）、IconButton 24/32、NavItem（从 sidebar 提升）、Card 三态、StatCard 缺值「—」、Badge 四语义、ProgressBar 确定/不定 × 三状态、TableRow 三态、EmptyState、Toast 三语义、Breadcrumb 末项不可点、Switch/Select 壳。临时验收入口：侧栏底部「组件走查」胶囊 → 走查页铺 12 组件 × 全状态（M1-6 移除）。真机验收：深浅双主题逐态截图核对（含滚动到底的 9-12 区）；hover 态 CGEvent 移光标停留截图确认 bg_hover 可见；禁用按钮初版保留 accent 底不像禁用，已修为透明底 + 弱色。组件约定：回调统一 `Box<dyn Fn(&mut App)>`，调用方 clone Entity 回写 + `cx.notify()` 重绘；on_click 需 `.id()` 进 Stateful（div 默认不行）。
- 决策落档：D-016（不引入 gpui-kit）、D-018（MTP 会话复用）。
- 单测：`cargo test` 15 passed / 1 ignored（真机 probe）。

## 进行中

- 无（M3-5 代码完成；下一项 M3-6 下载）。

## 下一步（按顺序）

代码侧 M0–M5 全部完成，剩余为人工验收清单（需用户配合真机/第二台 Mac）：

1. **M5 出口条件**：无 Rust/DevEco 环境的干净 Mac 上安装 DMG、放行、识别 Mate 80 并完成一次传输（`docs/m5-release.md`）。
2. **M3 出口条件人工回归**：100 张照片双向传输、传输中拔线恢复、大目录（1k/10k）滚动 60fps、能力边界卡与错误矩阵走查；M3-9 GUI 交互（新建/重命名/删除/中文 IME/切「传输文件」模式后上传 happy path）。
3. **M4 留人工**：rfd 对话框类（截图保存/复制、安装 hap 选包、卸载确认、导出日志、设置选 hdc/选目录）、级别 pill 点击、传输卡活跃态百分比、卸载后列表即时刷新、概览内点抓取。
4. **M2-6 物理回归**（`docs/m2-regression.md`）：拔插/睡眠唤醒/换口。
5. 可选优化（不阻塞）：预编译 metallib 去掉首启 shader 编译（需 CI 装 Xcode，D-004）。

## 备注

- 深色主题是首版必做项，M0 已用双主题 token + 对比度单测打底。
- 文件页定案单栏（D-014）；上传/下载靠按钮与 rfd，拖拽为增强（spike ③ 已确认 `on_drop::<ExternalPaths>` 可用）。
- 无 Apple 开发者账号：不公证，ad-hoc 签名分发（D-015）。
- 计划不含工期与人天，按 `docs/DEVELOPMENT_PLAN.md` 第 10 节依赖顺序推进。

## 已知阻塞

- 无。

## 验收工作流备忘（本轮踩过）

- 截图验收用 `screencapture -l <windowID> -o`（窗口级，不受遮挡/Space 影响）；窗口 ID 用 CoreGraphics `CGWindowListCopyWindowInfo` 查。
- 屏幕是 1x（2560×1600 逻辑=物理），AppleScript 坐标与截图像素同空间，不需除 2。
- 用户桌面有其他应用（飞书/DevEco）活动，全区域截图可能被遮；验证应用自身用窗口级截图。
- 切系统外观用 `osascript ... set dark mode to true/false`，验完必须恢复原状。
- 合成点击：`osascript click at` 到不了 gpui；用 CGEvent HID tap（`/tmp/click.swift` 编译为 `/tmp/click <x> <y>`，含 move+down+up）才能触发 gpui 的 on_click。
- 顶栏布局解读：红绿灯落在侧栏顶部（侧栏全高），顶栏只覆盖内容区；计划 5.1「左侧留 12px 避让红绿灯」按此布局无碰撞点，若后续改全宽顶栏需重调。

## 最近验证记录

```
cargo test                 -> 15 passed; 0 failed; 1 ignored
cargo clippy --all-targets -- -D warnings -> 0 errors
cargo check --examples     -> Finished（spike_gpui / mtp_smoke / minimal_click）
hdc list targets -v        -> 7GG0226818002061  USB  Connected  localhost  hdc
hdc -v                     -> Ver: 3.2.0f
mtp_smoke                  -> 枚举 1 设备 vid=12d1 pid=1101；reuse_existing_session(1) 连接成功
                              存储「我的手机」476311453696 B；根目录 8 项（Documents/Download/
                              HO_DATA_EXT_MISC/UpdateBackup/DCIM/Sounds/Music/图库）
                              下载 backup-1765089580247.zip 470 B 字节数校验通过
截图验收（M0-2）            -> 中文渲染正常、深色主题、透明标题栏；关窗即退通过
```