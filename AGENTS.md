# 斑鸠助手（Pigeon）

## 项目简介

macOS 上的鸿蒙设备桌面客户端，中文名「斑鸠助手」，Rust + GPUI 构建。两条通道严格分工：

- **HDC（控制面）**：设备信息、截图、安装 hap、日志、重启、shell。
- **MTP（数据面）**：用户文件的浏览、上传、下载、删除。

定位是「文件传输 + 开发者小工具」。**不做**备份/恢复、联系人、短信、应用市场 —— 这些依赖华为手机侧助手组件与未公开协议，重写客户端拿不到。

## 当前验证环境

| 项 | 值 |
|---|---|
| 真机 | HUAWEI Mate 80（VYG-AL30），OpenHarmony-7.0.0.130，API 26 |
| hdc | 3.2.0f，`/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/hdc` |
| 系统 | macOS 27.2.1 |
| Rust | 1.100.1 |
| 工具链 | 仅 CommandLineTools，**没有完整 Xcode**（见「已知坑」第 1 条） |

## 技术栈与版本

| 依赖 | 版本 | 说明 |
|---|---|---|
| `gpui` | `=0.3.0` | pre-1.0，必须精确锁版本 |
| `gpui_platform` | `=0.3.0` | features：`font-kit`、`runtime_shaders` |
| `mtp-rs` | `0.43` | 纯 Rust MTP，基于 nusb，无 FFI |
| `futures-lite` | `2` | MTP 的 `block_on`，禁止引入 tokio |
| `rfd` | `0.15` | 系统文件选择框 |
| `thiserror` / `anyhow` | `2` / `1` | 库层 thiserror，边界层 anyhow |

`runtime_shaders` 让 shader 在运行时编译，**本地开发不需要安装 Xcode**。发布构建要预编译 metallib（CI 装 Xcode），这条在 M5 验证。

## 快速开始

```sh
cargo run            # 启动应用（首次会编译较多依赖）
cargo check          # 日常校验
cargo test           # 纯逻辑单测
cargo fmt --check
cargo clippy -- -D warnings
```

真机调试常用命令：

```sh
HDC=/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/hdc
$HDC list targets                                   # 序列号列表
$HDC -t <serial> shell param get const.product.name  # 机型名
$HDC -t <serial> shell param get const.ohos.apiversion
$HDC -t <serial> shell snapshot_display -f /data/local/tmp/shot.jpeg
$HDC -t <serial> file recv /data/local/tmp/shot.jpeg ./shot.jpeg
```

单设备时 `-t` 可省略；多设备必须指定。

## 目录约定

```
src/main.rs      入口、窗口参数、启动流程
src/theme.rs     颜色/字号/圆角/间距 token（唯一来源）
src/state.rs     应用状态、页面路由、传输队列
src/ui/          视图：sidebar / overview / files / apps / screenshot / logs / settings
src/hdc/         HDC 命令封装（同步，std::process）
src/mtp/         MTP 封装（futures-lite block_on，暴露同步 API）
```

当前是单 crate，模块边界就是未来拆 crate 的边界。等 `core` 需要独立测试或复用再拆 workspace，别提前拆。

## 硬性规则（必须遵守）

- 禁止自行提交 git；用户明确要求时才可以。**也不要主动询问是否提交**（用户已明确说不需要提交）；提交与否完全由用户发起。
- 每次只做一个功能点，端到端验证通过后才开始下一个。
- 必须使用中文回复；注释简洁，只解释「为什么」。
- UI 只能引用 `theme.rs` 的语义 token，禁止在视图里散落颜色值和字号。
- 浅色与深色两套主题都必须可用；新增颜色先加语义 token，再补两套取值，不允许只写浅色。
- 计划与文档不记录人天、工期、排期；按依赖顺序推进，做完一项验收一项。
- 不引入 tokio 或第二套异步运行时。
- UI 事件路径禁止 `unwrap()` / `expect()`；错误必须转成「现象 + 原因 + 一步可执行操作」的中文提示。
- 不假设 root / su。hdc shell 身份是 `uid=2000(shell)`。
- 不承诺备份、短信、联系人、应用市场等厂商私有能力。
- 不把设备数据外传；日志中序列号只保留后 4 位。
- 文件页固定**单栏**（只展示设备侧），不做本机目录对照栏。
- 没有 Apple 开发者账号：不接公证，发布用 ad-hoc 签名；README 必须写首次启动放行步骤。

## 已知坑（都实际踩过或验证过）

1. **GPUI 默认构建需要 Metal 编译器**。`gpui_platform_apple` 的 `build.rs` 在未开 `runtime_shaders` 时调用 `xcrun metal`，CLT 里没有，会失败。开 `runtime_shaders` 可绕开；代价是首次启动编译 shader，shader 错误变成运行时 panic。
2. **`ptpcamerad` 和照片.app 会抢占 MTP 设备**。macOS 自带守护进程先声明设备，导致 `mtp-rs` 报独占访问。UI 要识别 `Error::is_exclusive_access()` 并给出处理步骤。
3. **鸿蒙没有 `/sdcard`**。`ls /sdcard` 直接 No such file，别照抄安卓路径。
4. **hdc shell 权限受限**。`/storage/media/100/local/files` 是 `drwxrws--x`，shell 组只有执行权限，列目录 `Permission denied`。用户文件只能走 MTP。
5. **鸿蒙 5+ 的 MTP 只映射媒体目录**。看不到系统全盘是设计如此，不是 bug，UI 文案不要写成「读取失败」。
6. **hdc client/server 版本要匹配**。server 已在 8710 端口；版本不一致会 `connect failed`，要能提示用户重启 server。
7. **GPUI 会 breaking change**。锁 `=0.3.0`，升级单独开一个改动，不和功能混在一起。
8. **同一时间只能有一个 MTP 客户端**。自己开的连接用完要释放，否则下次打开失败。
9. **Mate 80 的 MTP 会话跨进程保持打开**。默认 `open_first()` 报 `SessionAlreadyOpen`（0x201E，CloseSession 被设备拒绝）。必须用 `MtpDevice::builder().reuse_existing_session(1)`（见 D-018，真机冒烟已验证）。

## 工作规则

- 功能点验收必须真机（Mate 80）跑通，不是「代码写完」。
- 不要在实现功能 A 时顺手重构功能 B。
- 纯逻辑（字节格式化、路径处理、hdc 输出解析、排序过滤）必须有单测。
- 性能基线：1k 文件目录首次加载 <1.5s，滚动不掉帧；100MB 传输不得低于 60MB/s（以真机实测为准，不达标先查线材/接口）。
- 错误文案统一三句式：发生了什么 → 为什么 → 现在做什么。

## 每次会话开始时（上班打卡）

1. 读 `PROGRESS.md` 了解当前状态。
2. 读 `DECISIONS.md` 了解已定事项，不要推翻已决策的东西。
3. 从 `PROGRESS.md` 的「下一步」继续。

## 每次会话结束前（下班打卡）

1. 更新 `PROGRESS.md`（完成项、遗留、下一步）。
2. 跑 `cargo check` + `cargo test` + `cargo clippy`，确认状态一致。
3. 不自动提交，等用户确认。

## 当前里程碑

见 `docs/DEVELOPMENT_PLAN.md`。当前处于 **M0（环境与骨架）未开始**。
