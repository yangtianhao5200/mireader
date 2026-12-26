# 墨阅 MiReader

面向 **小米手环 10 Pro（固件 3.101.043）** 的原生 TXT 阅读器。模块使用 **Rust `no_std` + Canopus ABI 2** 编写，界面全面改用 **Aeris UI 组件库**（`band-10-pro` 原生 LVGL 后端）：系统 Launcher 原生页面、Aeris 导航栏、状态卡/跳转卡、胶囊按钮、开关与滑块动效、原生进度条、模糊背景确认弹窗、结果确认浮层和带交互式右滑返回的路由转场。1.2.4 精简了滚动入场与大标题折叠等高频重绘效果，保留必要功能与原生交互。不使用 WebView、快应用、JS 注入或自绘 UI 框架。

## 目标与边界

- 唯一打包目标：`xiaomi-band-10-pro-3.101.043`
  - 设备：小米手环 10 Pro（`Xiaomi Band 10 Pro`）
  - 固件：`3.101.043`，336 × 480
- 模块入口：Canopus Rust `staticlib`，通过 Launcher 注册一个原生页面描述符，页面内由 Aeris UI `Router` 管理首页/书库/阅读/接收/设置路由。
- 核心依赖统一到同一 Canopus 修订，避免 ABI 类型重复：
  - `AstralSightStudios/Canopus` rev `b12b70d35b74f7bfabb447517aa77afbc4dd2746`
  - `ClaralightDesign/Aeris-UI` rev `749f67e5ffe85a80fcc1b67872469bfac38acfcd`
- 未修改固件、Supervisor、Manager 或启动链。参考 target pack 仍是静态恢复/设备门禁待验证状态；**本项目尚未在真实小米手环 10 Pro（3.101.043）上验证**，包括 Aeris UI 实际渲染、动画流畅度、触摸滚动、振动、亮屏锁、文件夹与无线传书端到端流程。

## 功能

- **首页**
  - `HeaderBar` 固定顶栏：左侧设置、右侧传书；不再启用滚动折叠大标题，滚动时不做逐帧字体缩放/透明度更新。
  - 关闭滚动卡片入场（`reveal_cards_on_scroll`），列表滚动不再逐帧遍历并变换所有卡片。
  - `StatusCard` 仅在最近书名变化时更新；三个 `JumpCard` 只创建一次，返回首页时保持原滚动位置，不重建卡片、不回顶部。
- **书库**
  - 顶栏 Navigation 返回；固定工具栏“上级 / 新建 / 管理（完成）”胶囊按钮组只创建一次，刷新时原地更新样式与显隐，不在点击回调中删除重建按钮。
  - `SCROLL` 列表使用 `JumpCard` 虚拟窗口（5 行窗口 + 透明高度占位）：跨行滚动时复用仍在窗口内的卡片，仅增删进出窗口的卡片，并保留原滚动位置；不再启用滚动入场动效。
  - 保留嵌套目录、文件夹优先排序、隐藏与非 TXT 过滤、自动编号新建文件夹、管理模式逐项确认删除。
  - 读取失败与空目录分别呈现，读取失败可点“重新读取”；嵌套目录路径高度计入滚动恢复。
  - 删除确认使用 Aeris UI 原生 `dialog::confirm_in`（页面快照模糊/压暗、淡入上移、退场动画）；删除成功或失败通过 `confirmation_overlay` 结果浮层反馈（成功、文件夹非空、旧 FS 不支持等）。
- **阅读**
  - 24 px 原生系统字体正文、左对齐自动换行与原生滚动；由 LVGL 按实际字体自适应正文高度，而不是用字符数估算；每块最多 1023 字节合法 UTF-8，不拆码点，支持 BOM、CRLF 归一化、Tab 转空格、空书与非法编码提示。
  - `ProgressBar` 显示当前块进度；胶囊按钮“上一页 / 下一页”按字节块翻页并触发 `HAPTIC_CLICK` 振动。
  - 保存每本书的块起始偏移与块内滚动位置，继续阅读时恢复；阅读页暂停/退出时释放亮屏锁。
- **接收书籍**
  - `StatusCard` 显示 CanopusConnect 连接/等待/接收/完成/失败状态；`TextBlock` 说明 AstroBox 传书流程；`ProgressBar` 显示接收字节进度；胶囊按钮刷新状态，完成后可直接前往书库。
  - 传书完成时弹出 Aeris `ConfirmationOverlay`（PrimarySoft 风格）并发送系统通知。
  - 保留 MRT1 协议：BEGIN/DATA/END/ABORT、顺序偏移、CRC32、`.part` 临时文件、同步与 `.bak` 原子替换；单书上限 16 MiB。
- **阅读设置**
  - 两个 Aeris `Choice::toggle` 开关卡片：“阅读时保持亮屏”“翻页振动”，使用 220 ms 三次缓出过渡，连续点按从当前状态继续。
  - `SteppedSlider` 五档屏幕亮度（20%–100%），支持加减按钮与轨道拖动动画，档位持久化到 KV 并即时调用系统亮度服务。
  - `TextBlock` 提供亮度与省电说明；页面暂停时停止帧定时器并落位所有动画。
- **路由与动画**
  - 页面内使用 Aeris UI `Router<5>` 自定义路由，push/pop 使用自带转场、标题位移淡出与交互式右滑返回（`SwipeBack::Interactive`）。
  - 本地 vendored Aeris UI 补丁把自定义路由返回手势起始区从 3 apx（约 19 px）加宽到 8 apx（约 50 px），仍走原生交互式转场；补丁记录见 `vendor/aeris-ui/PATCHES.md`。
  - 接入 `.043` 固件系统返回完成阶段回调：优先关闭本地路由/弹窗；首页始终消费返回事件，右滑不会退出应用。
  - 所有帧动画仅在组件移动时运行，页面暂停/销毁时停止定时器、隐藏弹窗与浮层。
- **图标与插件**
  - 1.2.5 为隔离“模块运行但没有 Launcher 入口”的问题，注册时改用官方 native-app-demo 同款系统图标 `/resource/app/launcher/compass.bin`，不再让自定义资源决定入口是否出现；应用名称仍为“墨阅”。自定义 117×117 LVGL v9 图标资源继续保留，待真机确认资源链后再恢复。
  - AstroBox 传书插件保持 Rust/WASI API level 4，版本 1.1.0；支持编码转换、远程路径、CRC32 与状态回传。
- **开发文档 Skills**
  - 上传的 Canopus 开发文档已解压到 `/root/.local/share/opencode/docs/canopus-dev`。
  - 已创建可复用 OpenCode skill：`/root/.config/opencode/skills/canopus-dev/SKILL.md`，包含 Aeris UI 接入、生命周期、组件目录、主题、性能与构建验证指引。

## 验证与构建

正式交付以 GitHub Actions artifact 为准；本地也运行测试和 Canopus 打包预检。工作流 `.github/workflows/build.yml` 每次 push/PR 自动执行：

1. 安装 `clang/lld/llvm`、Rust `thumbv8m.main-none-eabi` 与 `wasm32-wasip2` 目标；
2. 从官方 Canopus 修订 `b12b70d3` 构建 `canopus` CLI；
3. `make test`：Rust 单元测试（UTF-8 分块/安全截断、阅读布局、嵌套目录虚拟窗口、MRT1 帧/CRC/路径、排序）、Python 协议/图标回归、AstroBox 插件单元测试；
4. `canopus package --manifest Canopus.toml --build` 并 `canopus package verify dist/mireader-1.2.5.canopus`；
5. 构建并打包 `dist/mireader-sender-1.1.0.abp`；
6. 上传 `mireader-1.2.5.canopus`、`mireader-sender-1.1.0.abp` 与 `mireader.elf` 构建产物。

本地产物目录 `dist/` 中既有的 9 Pro 1.0.x / 10 Pro 1.1.0 回退包继续保留，不会被新版本覆盖。

## 尚未真机验证

- 在真实 10 Pro（`3.101.043`）安装、加载与 Launcher 启动。用户已报告 1.2.4 重启后无模块错误但无 Launcher 入口；1.2.5 的系统图标隔离结果仍需实测。
- Aeris UI 组件实际外观：状态卡/跳转卡、按压反馈、开关/滑块动画、加宽后的返回手势与页面返回后的滚动位置恢复。
- 虚拟列表窗口滚动是否平滑、命中区域是否正确、大列表内存/帧率表现。
- 原生 dialog 模糊遮罩/进出场动画与 Confirmation Overlay。
- 自定义路由 push/pop 与交互式右滑返回动画、首页返回事件拦截，以及系统返回完成阶段回调。
- 真机 CanopusConnect 传书、CRC 校验、通知、亮屏锁、振动与亮度设置。

详见 `docs/VALIDATION.md`。

## 目录

```
Cargo.toml / Cargo.lock   Rust no_std 模块与 Aeris UI 依赖
Canopus.toml              10 Pro 3.101.043 target、版本 1.2.5 / versionCode 9
src/lib.rs                模块入口与纯逻辑模块
src/native.rs             Canopus 描述符、Launcher 原生页面与生命周期
src/app.rs                文件系统、书库、阅读进度、KV、亮屏锁、MRT1 传输
src/ui.rs                 Aeris UI 页面、路由、弹窗、浮层与动画
src/layout.rs             阅读区几何、书库虚拟窗口与纯逻辑回归测试
src/text.rs / protocol.rs / model.rs  单元可测的核心逻辑
companion/                AstroBox Rust/WASI 传书插件
assets/mireader_icon.bin  自定义 LVGL v9 图标资源（1.2.5 暂不用于 Launcher 注册）
vendor/                   本地 Aeris UI 补丁（加宽原生返回手势边缘）与 rolling-digits
tools/                    协议/图标回归与插件打包
.github/workflows/        GitHub Actions 自动构建
```

许可：MIT（见 `LICENSE`）。Canopus/Aeris UI/AstroBox 名称及固件属于各自项目；本项目与小米官方无关。
