# 验证记录与边界

日期：2026-12-20

## 目标与版本

- 唯一打包 target：`xiaomi-band-10-pro-3.101.043`（小米手环 10 Pro，固件 3.101.043）。
- 本轮把原 C 原生 UI 模块重写为 **Rust `no_std` Canopus ABI 2 模块 + Aeris UI 组件库**，模块版本 `1.2.3` / `versionCode 7`。
- 依赖统一：
  - Canopus：`b12b70d35b74f7bfabb447517aa77afbc4dd2746`
  - Aeris UI：`749f67e5ffe85a80fcc1b67872469bfac38acfcd`，feature `band-10-pro`
- 未修改固件、Supervisor、Manager 或启动链。

## 1.2.3 UI 复核与修订

- 正文从居中改为左对齐，使用 24 px 原生字体等比显示与 LVGL v9 的内容自适应高度，删除手工字符数估高；空书/纯空白块有明确提示。
- 阅读区、进度条与两颗翻页按钮统一定义在 src/layout.rs，按钮底部保留 12 px；纯逻辑测试检查边界与区间分离。实际字体测量和末行可达性仍需真机验证。
- 传书页按“状态 → 实时百分比/字节量 → 操作 → 说明”排序，完成后可直接前往书库。进度条使用独立、可追踪销毁的父对象，重绘时释放内部 track/fill；卡片仍为 scroll 直接子对象，保留 Aeris 滚动入场。
- 首页和设置页去掉技术介绍式文案，改为简洁功能说明与省电提醒；按 TextBlock 的标题/正文行高扩展说明区域，列表底部增 16 px 留白。
- 书库文件名不再被“[文件夹]”前缀挤占，类型移到副标题。读取失败与真实空目录分开显示，提供原生重试按钮；重绘期间屏蔽嵌套滚动回调。目录路径占用的 40 px 计入虚拟窗口与恢复范围。
- 所有固定字符串与 C 字符串转换共用 UTF-8 边界安全复制；测试包含 0/1 容量、中文和 Emoji，确保截断后有效且终止字节不越界。
- 移除 Busy 时无条件销毁可能失效旧根的猜测性恢复；停止路径统一调用现有幂等 destroy，包含路由内部计时器清理。固件生命周期时序仍列为真机验证项。
- 经官方 Gallery 对照，原先 scroll_bars + header.content_top 用法正确，并非重复留白；书库固定工具栏与列表分属不同父对象，其坐标也不构成重叠，本轮没有错误挪动它们。
- 未运行本应用的 Mirage/DevBox 截图测试，没有真机截图或触摸结果；以下测试只证明纯逻辑与目标编译/打包结果。

## 原生 Aeris UI 结构

- **模块入口**：Rust `staticlib`，`#![no_std]`，`canopus_module_descriptor` 使用 `FLAG_HAS_NATIVE_APP | FLAG_NATIVE_APP_STANDALONE | FLAG_REGISTERS_LAUNCHER_ENTRY | FLAG_REQUIRES_UI_DISPATCHER | FLAG_APP_UNREGISTER_REBOOT_REQUIRED`；stage 1 注册单个 10 Pro `firmware_page_descriptor` 与 Launcher 应用“墨阅”，stage 2 置 READY。
- **Aeris 初始化**：`prepare/activate` 调用 `device::set_context`；页面创建时以尽力而为方式调用 `device::assets::ensure()` 与 `ensure_fonts()` 解包 Aeris 位图与字体资源，资源写入失败时会在下次启动重试。**不能保证缺失位图时组件可用或自动降级为纯文本**；这条路径未通过真机验证，不应把页面创建成功等同于界面完整。
- **路由与动画**：页面内使用 `Router<5>`（Home/Library/Reader/Transfer/Settings），自定义路由以 `SwipeBack::Interactive` 提供交互式右滑返回、push/pop 位移淡出与标题动画；接入 `firmware_back` 完成阶段回调处理系统返回。
- **组件清单**：
  - `HeaderBar`（Home 使用 `Top + large_title` 滚动折叠；子页使用 `Navigation` 返回）；
  - `page::scroll_in_with_options` + `ScrollOptions { reveal_cards_on_scroll: true }`；
  - `StatusCard`、`JumpCard`、`TextBlock`、`page::button_with_options` 胶囊按钮；
  - `Choice::toggle` 开关卡片与 220 ms 缓出过渡；
  - `SteppedSlider` 五档亮度滑块与 180 ms 填充动画；
  - `ProgressBar` 横向进度条；
  - `dialog::confirm_in` 原生模糊/淡入确认弹窗与自动取消按钮；
  - `confirmation_overlay` 结果浮层（成功、文件夹非空、旧 FS 不支持等）。
- **功能完善**：
  - 新增五档屏幕亮度设置，持久化到 KV 并即时调用系统亮度服务；
  - 首页/书库/设置启用滚动卡片入场，Home 启用大标题折叠；
  - 删除确认改为 Aeris 原生 dialog，删除结果使用 ConfirmationOverlay；
  - 传书完成增加 ConfirmationOverlay，同时保留系统通知与状态卡；
  - 页面暂停/销毁时停止帧定时器、落位开关/滑块动画、隐藏弹窗与浮层，避免后台动画继续访问 LVGL 对象。
- **保留业务逻辑**：嵌套目录、文件夹优先排序、新建文件夹自动编号、管理模式删除、UTF-8 分块/CRLF/BOM/Tab 归一化、书签与块内滚动位置保存、亮屏锁、CLICK 振动、MRT1 协议、CRC32、原子替换、通知、CanopusConnect 运行时检测。
- **Launcher 图标**：保持 117×117 LVGL v9 ARGB8888 `.bin`（12 字节头，magic `0x19`、format `0x10`、stride 468、54,768 字节）。

## 已完成的本地静态/单元验证

- `cargo test --no-default-features --lib`：9 个核心单元测试通过（新增 UTF-8 安全截断/C 字符串终止、阅读区几何与全像素偏移的书库窗口覆盖）。
- `cargo check --target thumbv8m.main-none-eabi --no-default-features --features device`（`CANOPUS_TARGET_ID=xiaomi-band-10-pro-3.101.043`）：Rust 设备端代码与 Aeris UI/Canopus 依赖编译检查通过。
- `cargo clippy`（设备目标，`-D warnings`）：通过；CI 新增设备检查和严格 Clippy 步骤。
- 本地 `canopus package --build` 与 `canopus package verify`：通过，16 sections、717,108 resident bytes、0 undefined、3,548 relocs；包 829,440 bytes。交付仍以 CI artifact 为准。
- `python3 tools/test_protocol.py`：与 companion 协议 Python 实现的帧/CRC/编码回归通过。
- `python3 tools/test_icons.py`：LVGL v9 图标头、长度、像素、资源清单与 10 Pro target 校验通过。
- `cargo test --manifest-path companion/Cargo.toml --lib`：传书插件 2 个单元测试通过。

## 自动化构建（GitHub Actions）

- 仓库：<https://github.com/yangtianhao5200/mireader>（Public）
- 工作流：`.github/workflows/build.yml`，每次 push/PR 自动执行：
  1. 安装 `clang lld llvm` 与 Rust 目标 `thumbv8m.main-none-eabi`、`wasm32-wasip2`；
  2. 从 Canopus `b12b70d3` 构建 `canopus` CLI；
  3. `make test`；
  4. `make check` 与设备 `cargo clippy -D warnings`；再运行 `canopus package --manifest Canopus.toml --build` 并校验 `dist/mireader-1.2.3.canopus`；
  5. 构建并打包传书插件 `dist/mireader-sender-1.1.0.abp`；
  6. 上传 `mireader-1.2.3` artifact（`.canopus`、`.abp`、`mireader.elf`）。
- **构建产物以 GitHub Actions 本次运行上传的 artifact 为准，本文档不再粘贴本地 ELF/包哈希。**

## Skills 载入

- 上传的 `Canopus开发文档.zip`（44 篇离线文档 + 图片）已解压到：
  `/root/.local/share/opencode/docs/canopus-dev`
- 已创建 OpenCode skill：
  `/root/.config/opencode/skills/canopus-dev/SKILL.md`
  包含 Canopus/Aeris UI 文档索引、依赖修订、资源解包、动画推进与生命周期注意事项。

## 尚未验证（必须在真机确认）

- 真实小米手环 10 Pro `3.101.043` 安装、加载、Launcher 图标与启动。
- Aeris UI 原生组件渲染与布局：大标题折叠、卡片圆角/状态卡、胶囊按钮、文本换行、TextBlock 高度、进度条、滑块与开关动画。
- 虚拟书库窗口滚动性能、行命中与删除确认 dialog 模糊遮罩动画。
- ConfirmationOverlay 在传书完成与删除结果时的动画/自动关闭行为。
- 自定义路由器 push/pop/交互式右滑返回与系统返回完成阶段 `0x4a` 适配、页面暂停清理。
- 真机 CanopusConnect 传书、通知、亮屏锁、振动与亮度设置。
- 真机固件的资源解包失败、连续开关应用、息屏/恢复与模块停止的生命周期边界。

## 限制说明

- 主机单元测试只覆盖纯 Rust 核心逻辑；Aeris UI 设备组件需在目标编译/链接及真机上验证。
- 本地静态检查不等于真机验证；即使 CI 打包与 ELF 校验通过，也不能替代真机体验与性能确认。
