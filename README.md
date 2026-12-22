# 斑鸠助手（Pigeon）

macOS 上的鸿蒙（HarmonyOS / OpenHarmony）设备桌面客户端。Rust + GPUI 构建，定位「文件传输 + 开发者小工具」。

## 能做什么

- **设备概览**：型号 / 系统 / API / 序列号（脱敏后 4 位）/ 存储用量；连接态四态胶囊（未连接 / 受限模式 / 已连接 / 设备被占用）
- **文件管理（MTP）**：目录浏览、排序、上传、下载、新建文件夹、重命名、删除、拖拽入队；传输队列串行执行，实时速度 / 进度 / 取消 / 重试
- **截图**：概览一键抓取，结果显示在手机壳内，可保存 / 复制
- **应用列表**：`bm dump -a` 实时读取，搜索过滤，一键安装 hap、卸载（二次确认）
- **日志**：`hilog` buffer 抓取（500 行 < 2s），级别过滤 / 搜索 / 导出
- **设置**：hdc 路径覆盖、下载目录、外观（浅色 / 深色 / 跟随系统）

## 明确不做什么

- **不做备份 / 恢复**：联系人、短信、通话记录、备忘录、日程等依赖手机侧助手组件与未公开协议，桌面客户端拿不到（见 DECISIONS D-006）
- **不做应用市场**、不做厂商私有能力承诺
- 不假设 root：hdc shell 身份是 `uid=2000(shell)`

## 安装

1. 下载 `Pigeon-0.1.1.dmg`，拖入「应用程序」
2. 首次打开：右键 →「打开」（ad-hoc 签名，未公证）
3. 需要本机已有 hdc（DevEco Studio 或 Command Line Tools 自带）；也可在设置页指定 hdc 路径

## 已知限制

- 鸿蒙 5+ 的 MTP 只映射媒体目录，看不到系统全盘是设计如此
- Mate 80 媒体视图（USB 默认模式）拒收写操作：上传 / 新建 / 重命名 / 删除需手机通知栏把 USB 模式切到「传输文件」
- 同一时间只能有一个 MTP 客户端：照片.app / ptpcamerad 抢占时会提示「设备被占用」
- hdc client / server 版本必须匹配，不匹配时提示重启 server

## 开发

```sh
cargo run        # 启动
cargo test       # 单测（纯逻辑全覆盖）
sh scripts/check.sh   # fmt + clippy + 色值/文案守卫
sh scripts/release.sh # release + bundle + ad-hoc 签名 + DMG
```

发布走 CI：打 `v*` tag（如 `v0.1.1`，需与 Cargo.toml 版本一致）或在 GitHub 上发布 Release，
`.github/workflows/release.yml` 在 macOS arm64 runner 上跑同一条 `release.sh` 链，
把 `Pigeon-<版本>.dmg` 附到对应 Release（没有就创建）。产物为 ad-hoc 签名未公证，
干净机器首启需右键「打开」放行（见上方安装说明）。

## 许可与署名

- 本项目代码：MIT（见 `LICENSE`）
- UI 图标：[Lucide](https://lucide.dev)（ISC，全文见 `assets/icons/LICENSE`）
- 内联输入组件移植自 [gpui examples](https://github.com/zed-industries/zed)（Apache-2.0，署名见 `src/ui/components/text_input.rs` 文件头）
- 品牌图标：自绘（`assets/brand/dove-avatar.svg`）