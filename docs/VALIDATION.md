# 验证记录与边界

日期：2026-12-26

## 目标与版本

- 唯一打包 target：`xiaomi-band-10-pro-3.101.043`（小米手环 10 Pro，固件 3.101.043）。
- 模块使用 **Rust `no_std` Canopus ABI 2 + Aeris UI 组件库**，当前版本 `1.2.5` / `versionCode 9`；描述符 `module_version` 已同步为 `1.2.5`。
- 依赖：
  - Canopus：`b12b70d35b74f7bfabb447517aa77afbc4dd2746`
  - Aeris UI：`749f67e5ffe85a80fcc1b67872469bfac38acfcd`，feature `band-10-pro`
  - 本地 vendored Aeris UI 仅修改 `src/device/router.rs` 返回手势边缘宽度，记录见 `vendor/aeris-ui/PATCHES.md`；上游许可证保留在 `vendor/*/LICENSE`。
- 未修改固件、Supervisor、Manager 或启动链。

## 1.2.5 Launcher 入口缺失排查

- 真机反馈：1.2.4 安装、重启并激活后模块运行，但应用列表没有“墨阅”，模块详情也没有错误。此前文档中的本地/CI 校验不构成 Launcher 注册验收。
- 已核对官方 `native-app-demo`、Supervisor 发布源码、ELF 构造函数和描述符重定位：当前发布回调、原生页数组及描述符结构与官方路径一致。
- 1.2.5 将 Launcher 注册图标改为官方示例的系统资源 `/resource/app/launcher/compass.bin`，移除运行时自定义图标写入，隔离自定义图标解码/资源路径对 `app_launcher_add` 的影响。应用名称仍为“墨阅”，阅读器 UI 未改变。
- `query` 状态增加 `READY` 与实际进入过的 `PUBLISH_STAGE`，便于区分回调未执行与已执行；本地无真机读取结果。
- **这是一项有明确判别目的的隔离修订，不是已证实的 Launcher 修复**：出现入口则指向自定义图标资源链；仍无入口则继续检查 Supervisor/固件发布与 Launcher 列表。

## 1.2.4 流畅度与返回修复

- **首页返回不闪跳、不回顶**：`resume_home` 不再销毁并重建全部卡片，也不再强制 `scroll_to_y(0)`；滚动位置保留在原生滚动容器中。三个 JumpCard 只创建一次，StatusCard 仅在最近书名变化时替换。
- **去掉高频重绘效果**：移除首页、书库、传书、设置页的 `reveal_cards_on_scroll`，滚动时不再逐帧遍历/缩放所有卡片；首页关闭 `large_title` 与滚动回调 `header.update_scroll`，改为固定标题栏，不再逐帧写字体透明度/位移动画。
- **书库按钮不再割裂**：工具栏三个按钮只创建一次；管理模式通过显隐“管理/完成”两个同位置按钮并原地更新“上级”透明度实现，不再在点击回调中删除并重建整个按钮组。
- **书库虚拟列表增量复用**：滚动跨行时保留仍在窗口内且模式未变的 JumpCard，只创建新进入窗口的行并删除离开窗口的行，不再每跨一行就重建最多 5 张卡片。
- **传书页减少整页重建**：根据监听状态、接收状态、文件名、说明与进度条存在条件生成签名；签名未变化时直接跳过内容重建。实时进度事件仅更新百分比标签与原生 ProgressBar。
- **首页右滑不退出**：`ui::system_back()` 始终消费固件返回完成事件；子页与弹窗仍交由 Aeris Router 处理，首页消费后不再交给系统关闭应用。
- **返回手势范围**：vendored Aeris Router 将自定义路由交互式返回边缘从 `3 apx`（约 19 px）加宽到 `8 apx`（336 px 屏宽上约 50 px），仍使用原生 `SwipeBack::Interactive` 转场与松手阈值；仅在存在子页时显示。

## 1.2.3 基础修订（保留）

- 正文左对齐，使用 24 px 原生字体与 LVGL 内容自适应高度；阅读区、进度条与翻页按钮统一定义在 `src/layout.rs`。
- 传书页按“状态 → 实时进度 → 操作 → 说明”排序；完成校验后可进入书库。进度条父对象独立追踪并在重绘时释放。
- 首页和设置页文案精简；书库文件名不再被“[文件夹]”前缀挤占，类型放在副标题；读取失败与真实空目录分开显示，并提供“重新读取”。
- 所有固定字符串与 C 字符串转换共用 UTF-8 边界安全复制；测试覆盖 0/1 容量、中文与 Emoji。
- 停止/销毁路径统一调用幂等清理，页面暂停或销毁时停止定时器、落位组件动画并隐藏弹窗与浮层。

## 原生 Aeris UI 结构

- **模块入口**：Rust `staticlib`，`#![no_std]`，`canopus_module_descriptor` 使用 `FLAG_HAS_NATIVE_APP | FLAG_NATIVE_APP_STANDALONE | FLAG_REGISTERS_LAUNCHER_ENTRY | FLAG_REQUIRES_UI_DISPATCHER | FLAG_APP_UNREGISTER_REBOOT_REQUIRED`；stage 1 注册单个 10 Pro `firmware_page_descriptor` 与 Launcher 应用“墨阅”，stage 2 置 READY。
- **Aeris 初始化**：`prepare/activate` 调用 `device::set_context`；页面创建时尽力调用 `device::assets::ensure()` 与 `ensure_fonts()` 解包位图与字体资源。**缺失位图时不保证组件可用或自动降级为纯文本**；此路径尚未通过真机验证。
- **路由与动画**：页面内使用 `Router<5>`（Home/Library/Reader/Transfer/Settings），子页使用自定义路由 `SwipeBack::Interactive` 提供交互式右滑返回、push/pop 位移与标题动画；接入 `firmware_back` 完成阶段回调处理系统返回，首页消费返回事件。
- **组件清单**：
  - `HeaderBar`（首页固定 `Top` 标题栏；子页使用 `Navigation` 返回）；
  - `page::scroll_in` 原生纵向滚动容器（不启用滚动入场）；
  - `StatusCard`、`JumpCard`、`TextBlock`、`page::button_with_options` 胶囊按钮；
  - `Choice::toggle` 开关卡片与 220 ms 缓出过渡；
  - `SteppedSlider` 五档亮度滑块与 180 ms 填充动画；
  - `ProgressBar` 横向进度条；
  - `dialog::confirm_in` 原生模糊/淡入确认弹窗与自动取消按钮；
  - `confirmation_overlay` 结果浮层（成功、文件夹非空、旧 FS 不支持等）。
- **保留业务逻辑**：嵌套目录、文件夹优先排序、新建文件夹自动编号、管理模式逐项确认删除、UTF-8 分块/CRLF/BOM/Tab 归一化、阅读进度与滚动位置、亮屏锁、翻页振动、MRT1 无线传书、CRC32、原子替换、通知、CanopusConnect 运行时检测。
- **图标资源**：包内继续保留 117×117 LVGL v9 ARGB8888 自定义 `.bin`（12 字节头，magic `0x19`、format `0x10`、stride 468、54,768 字节）；1.2.5 的 Launcher 注册使用系统 `compass.bin`，不读取该自定义资源。

## 已完成的本地静态/单元验证

- `make test`：Rust 9 个核心单元测试（UTF-8 安全截断/C 字符串终止、阅读区几何、全像素偏移的书库窗口覆盖、排序、协议帧/CRC/路径）、Python 协议与图标回归、companion 2 个单元测试全部通过。
- `make check`（`CANOPUS_TARGET_ID=xiaomi-band-10-pro-3.101.043`）：设备目标 `cargo check` 通过。
- 设备目标 `cargo clippy --target thumbv8m.main-none-eabi --no-default-features --features device -- -D warnings`：通过。
- 本地 `canopus package --manifest Canopus.toml --build` 与 `canopus package verify dist/mireader-1.2.5.canopus`：通过，16 sections、661,800 resident bytes、0 undefined、3,537 relocs、1 ctors、1 dtors；包 773,632 bytes。
- 以上只证明纯逻辑、目标编译/链接与包结构结果；**交付仍以 GitHub Actions 本次运行上传的 artifact 为准**。

## 自动化构建（GitHub Actions）

- 仓库：<https://github.com/yangtianhao5200/mireader>（Public）
- 工作流：`.github/workflows/build.yml`，每次 push/PR 自动执行：
  1. 安装 `clang lld llvm` 与 Rust 目标 `thumbv8m.main-none-eabi`、`wasm32-wasip2`；
  2. 从 Canopus `b12b70d3` 构建 `canopus` CLI；
  3. `make test`；
  4. `make check` 与设备 `cargo clippy -D warnings`；
  5. `canopus package --manifest Canopus.toml --build` 并校验 `dist/mireader-1.2.5.canopus`；
  6. 构建并打包传书插件 `dist/mireader-sender-1.1.0.abp`；
  7. 上传 `mireader-1.2.5` artifact（`.canopus`、`.abp`、`mireader.elf`）。
- **构建产物以 GitHub Actions 本次运行上传的 artifact 为准，本文档不粘贴本地 ELF/包哈希。**

## 尚未验证（必须在真机确认）

- 真实小米手环 10 Pro `3.101.043` 安装、加载、Launcher 图标与启动。
- Aeris UI 原生组件渲染与布局：固定标题栏、卡片圆角/状态卡、胶囊按钮、文本换行、TextBlock 高度、进度条、滑块与开关动画。
- 1.2.4 流畅度修复的真机效果：首页滚动返回位置恢复、书库工具栏点击稳定、虚拟列表跨行滚动帧率、传书进度更新。
- 首页右滑确实不退出应用；子页加宽到约 50 px 的左边缘右滑与固件系统返回回调（完成阶段 `0x4a`）不会重复触发或阻塞页面交互。
- 虚拟书库窗口滚动性能、行命中与删除确认 dialog 模糊遮罩动画。
- 自定义路由器 push/pop/交互式右滑返回、页面暂停清理与连续开关应用/息屏恢复的生命周期边界。
- 真机 CanopusConnect 传书、通知、亮屏锁、振动与亮度设置。
- 真机固件的资源解包失败、缺失资源与旧版本回退边界。

## 限制说明

- 主机单元测试只覆盖纯 Rust 核心逻辑；Aeris UI 设备组件需在目标编译/链接及真机上验证。
- 本地静态检查不等于真机验证；即使 CI 打包与 ELF 校验通过，也不能替代真机触摸、渲染与性能确认。
- `docs/USER_GUIDE.md` 与 UI 预览文件仅保存在本地，未提交到仓库。
