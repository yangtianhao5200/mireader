# 验证记录与边界

日期：2026-12-19

## 目标

- 唯一打包 target：`xiaomi-band-10-pro-3.101.043`（小米手环 10 Pro，固件 3.101.043，device model `Xiaomi Band 10 Pro`，336×480，原生内容视口 336×424）。
- 参考 Canopus target pack 为精确 IDB 静态恢复，仍标注 device gates pending；本轮结论仅覆盖源码、交叉编译、ELF 静态校验、包校验与主机伪宿主测试。
- 未修改固件、Supervisor、Manager 或启动链；仅修改本仓库模块、插件版本/图标资源/测试/文档，可回滚到既有 `dist/mireader-1.0.1.canopus`。

## 本轮迁移（10 Pro 3.101.043，仍待真机复验）

- **目标与版本**：`Canopus.toml` 目标改为 `xiaomi-band-10-pro-3.101.043`；模块与插件版本升至 1.1.0，模块 versionCode=3；新产物 `dist/mireader-1.1.0.canopus` 与 `dist/mireader-sender-1.1.0.abp`，未覆盖 9 Pro 1.0.0/1.0.1 回退包。
- **LVGL v9 图标**：Launcher 图标改为 117×117 LVGL v9 ARGB8888 `.bin`：12 字节头 `<BBHHHHH>` = magic `0x19`、format `0x10`、reserved 0、宽 117、高 117、stride 468、reserved 0，后接 BGRA 像素，总 54,768 字节；`tools/make_icons.py` 与 `tools/test_icons.py` 已同步校验。
- **原生阅读页**：移除 9 Pro v8 的 22 列 × 7 行分页、4+3 文本节点拆分与固定 4 行裁切。`mr_text_page` 改为提取最多 1023 字节的合法 UTF-8 块（支持 BOM、CRLF 归一化、Tab 转空格、不拆码点）；`mr_text_height` 镜像 10 Pro host 标签高度公式（advance = font/2、ASCII 宽 1/CJK 宽 2、行高 font+8）。阅读页使用 328×256 的 `SCROLL` 虚拟内容卡片、`MiSans Medium 26 px` 原生字体标签、原生 `PROGRESS` 进度条与 160 宽上一页/下一页按钮；原生滚动事件更新并保存块内 `scroll_y`，翻块时更换滚动节点 key 复位，返回/继续阅读时按 `visual.scroll_y` 恢复。
- **书库虚拟列表**：32 节点快照限制下不再固定 5 项分页。书库使用 `SCROLL` + `VIRTUAL_CONTENT` + `CLIP`，内容高度 `条目数 × 104`；快照只保留 5 个 `ACTION_ROW`，通过 `VISUAL_FLAG_ABSOLUTE` 放到真实行偏移（x=4、y=index×104、宽 320），原生 `SCROLL` 事件改变窗口时仅重排窗口节点。新建文件夹/进入目录/返回上级时更换滚动节点 key 以复位滚动，从阅读/删除返回时保留并恢复滚动位置。工具栏为 328 宽横向原生按钮组（新建文件夹、管理/完成、上级），管理模式下点击条目进入删除确认，仍兼容宿主长按事件。
- **原生删除确认**：确认删除页使用 10 Pro 原生 `DIALOG` msgbox 路径：一个 `TEXT` 消息（默认 24 px，满足 msgbox 字号限制）+ 取消/永久删除两个按钮。删除失败时更新消息文本显示具体原因（非空目录、FS v1 不支持、无法返回等）；按钮通过原生 dialog dispatch 的 ACTIVATE 事件处理。
- **首页与设置**：首页使用 328 宽圆角 `SECTION` 卡片（`STYLE` 背景 `SURFACE_ALT`、圆角 16、`CLIP`）、72×72 `IMAGE` 图标（`IMAGE_FIT_CONTAIN`，路径 `/data/canopus/m.mireader/mireader_icon.bin`）、内嵌透明列容器与原生标题/描述标签，后接 4 个原生 `ACTION_ROW`。设置页使用 2 个原生 `SWITCH_ROW` 与一张“原生阅读体验”圆角说明卡片。
- **接收页**：连接状态卡片与接收进度卡片使用原生 `SECTION` 卡片；接收中显示 `PROGRESS`（0..total 字节，当前 received）；刷新按钮与错误/完成状态文本保持原有 MRT1 事务和异步刷新行为。
- **多路由与动画**：保持 `page_count = 6` 多页托管 UI 入口；前向路由通过 `ctx->ui->route` 排队由 Manager 调 `page_goto`，后向返回 `on_back` 返回 1 交由固件 `page_finish` 完成原生 pop 与系统右滑返回动画；`on_pause` 保存进度/释放亮屏锁并使旧 `ui` 失效，`on_resume` 以新上下文重建。
- **能力声明**：模块使用 10 Pro 3.101.043 声明的 `EXTENDED_COMPONENTS | STYLE | LAYOUT | VALUES | NAVIGATION_HEADER | IMAGE | PROGRESS | VISUAL | SCROLL | TRANSLATE | CAPTURE | POINTER_EVENTS | IMAGE_FIT_CONTAIN/COVER/STRETCH | VIRTUAL_CONTENT | FONT`；本轮实际使用布局、样式、视觉、SECTION、IMAGE、SCROLL/VIRTUAL_CONTENT、PROGRESS、DIALOG、任意字体与原生标题。3.101.043 的 generated config 暴露 `FW_UI_STYLE_RADIUS`、`FW_UI_STYLE_CLIP_CORNER`、`FW_UI_STYLE_OPA` 与 `FW_UI_STYLE_SET`，但不暴露 `FW_UI_STYLE_BORDER_WIDTH` / `FW_UI_STYLE_BORDER_COLOR`；因此页面只设置背景色、前景色、圆角与裁剪，不设置显式边框，避免被 `host_validate` 以 `UNSUPPORTED` 拒绝；伪宿主校验同步拒绝显式边框字段。
- **伪宿主与测试**：`tests/stub/canopus_ui.h` 同步 10 Pro target ID、完整能力位、节点类型、样式/视觉/图像适配/控制常量；`tests/test_mireader.c` 伪宿主新增 32 节点/8 层/1536 字节字符串限制、重复 key 与 host_validate 关键规则（行 padding、grow/shrink、任意字体范围、虚拟内容类型、IMAGE 正宽高、image_fit 类型）、原生 SCROLL 事件、虚拟列表绝对定位、原生 dialog 结构扫描与按钮事件分发；新增 10 Pro 能力/控件/约束测试、虚拟列表滚动窗口测试、原生 dialog 删除测试、26 px 字体与滚动恢复测试。

## 已执行并通过

1. `PATH=/root/.cargo/bin:$PATH make test`
   - `tests/test_core.c` + `src/mr_text.c` + `src/mr_protocol.c`，UBSan（`-fsanitize=undefined -fno-sanitize-recover=all`）。
   - `tests/test_mireader.c` 伪宿主集成测试，使用真实 `src/mireader.c` 针对内存 FS/KV/UI/Launcher/Display/Haptics/Notify/Connect 运行。
   - `tools/test_protocol.py` 与 Python `zlib.crc32` 交叉校验。
   - `tools/test_icons.py` 校验 PNG 尺寸/格式、LVGL v9 magic/format/尺寸/stride/长度/像素、资源打包声明与 10 Pro target。
   - `cargo test --manifest-path companion/Cargo.toml --lib`（2 个测试）。
2. 伪宿主测试覆盖：
   - ABI 描述符、10 Pro target ID、版本 1.1.0、`publish_native_app_stage` stage 1 `set_entry` / stage 2 Launcher `register_app`、stage 2 未注册返回 `STATE`、缺少 Launcher 返回 `UNSUPPORTED`、重复发布幂等、Launcher 图标绝对路径与 6 路由入口；
   - 首页原生卡片/IMAGE 图标/4 个 ACTION_ROW、设置 2 开关与说明卡片、多路由 push 与固件原生 back pop、陈旧 context 事件/返回忽略、前进路由失败保留当前页并显示错误、系统返回绕过 `ui.route` 与路由失败注入、根页返回交由系统；
   - 10 Pro 完整能力位、LAYOUT/STYLE/VISUAL/IMAGE/PROGRESS/SCROLL/VIRTUAL_CONTENT/FONT 提交、SCROLL_QUERY 控制、行 padding 与非法虚拟内容拒绝；
   - 阅读页空书/非法 UTF-8/ASCII 2500 字节三块连续、1023 字节块边界、单 TEXT 节点、26 px 字体、虚拟滚动 content_height、原生进度条百分比、上一页/下一页边界与 CLICK 振动、块内滚动保存与继续阅读恢复、CJK 1200 字节不拆码点与逐字节拼接、书签落在 UTF-8 序列中回退到 0 并复位滚动、wake lock 获取/暂停释放/关闭释放；
   - 书库 7 条目排序/过滤、5 行虚拟窗口、绝对定位 y 坐标、SCROLL 事件窗口推进、新建文件夹自动编号并复位滚动、管理模式删除空目录、原生 msgbox 结构与取消/永久删除按钮、非空目录删除失败消息、FS v1/v2、返回取消、删除 `last_book` 后首页清理记录；
   - 传书 HELLO/BEGIN/DATA/END/ABORT、原生进度条 0/456/600 字节进度、CRC 失败保留原书、路径穿越拒绝、重复覆盖原子替换、成功通知、异步 `ui->post` 只刷新当前路由、`deactivate` 清理未完成传输、缺失 CanopusConnect 提示；
   - 真实目录 `readdir` 的 `0`=条目/`1`=EOF/`<0`=错误、空目录与错误关闭句柄。
3. `PATH=/root/.cargo/bin:$PATH canopus package --manifest Canopus.toml --build`
   - 构建并校验 10 Pro ELF：`PASS (252 sections, 29007 resident bytes, 0 undefined, 719 relocs, 1 ctors, 0 dtors)`。
   - 写出 `dist/mireader-1.1.0.canopus`（108544 bytes，1 target，versionCode 3，含 54768-byte LVGL v9 图标资源）。
4. `canopus package verify dist/mireader-1.1.0.canopus`
   - `package OK: mireader v1.1.0 (1 artifact(s))`。
5. `cargo build --manifest-path companion/Cargo.toml --release --target wasm32-wasip2 && python3 tools/package_companion.py`
   - 写出 `dist/mireader-sender-1.1.0.abp`（184717 bytes，manifest version 1.1.0，含自定义 icon.png）。

## 产物校验和

| 产物 | SHA-256 |
|---|---|
| `build/xiaomi-band-10-pro-3.101.043/mireader.elf` | `86b8bb202943ee45dbc4eb5e219b9e6a5508823305e69446581b25212d5ea19d` |
| `dist/mireader-1.1.0.canopus` | `06f8a10e3746ff11323bd60d2c3bd763fba1c1bf7191446da74563afced70479` |
| `dist/mireader-sender-1.1.0.abp` | `2822fce915033abb9d65f28c145f51ada21e2e3fc83ee863915a8844547edebf` |
| `companion/icon.png` | `3bb16480987497753f2ebfe8e15544e2716cf1d08aae3e2b2a68bbd484f3fe10` |
| `assets/mireader_icon.bin` | `b4e266bf1853e82a5ad079106626dfcb56556bb54ccfb84f4b924b7fa815da53` |

既有 9 Pro 回退包仍保留在 `dist/`：`mireader-1.0.0.canopus`、`mireader-1.0.1.canopus`、`mireader-sender-1.0.0.abp`、`mireader-sender-1.0.1.abp`。

## 尚未验证（必须在真机上确认）

- 在真实小米手环 10 Pro 固件 3.101.043 上安装、启用模块及重启后加载（target pack 的 device gates 仍 pending）。
- Launcher 是否正确解码并显示 LVGL v9 ARGB8888 117×117 图标并启动“墨阅”。
- 真机原生 UI 宿主是否按预期渲染：圆角 SECTION 卡片、透明容器、横向按钮组、IMAGE CONTAIN 图标、26 px MiSans Medium 字体、原生 PROGRESS、原生 DIALOG msgbox。
- 真机虚拟滚动：书库窗口是否随原生 SCROLL 事件平滑更新且无闪烁/跳变，绝对定位行在滚动中命中是否正确，阅读页块内滚动位置恢复与翻块复位是否正常。
- 多路由原生 push/pop 转场、标题返回、系统右滑返回动画与 `on_pause/on_resume` 状态恢复。
- 真实固件的 UI/Launcher 服务能力、CanopusConnect 可用性、通知、亮屏锁、振动行为。
- 真机文件系统布局、目录 `rmdir` 版本、读写稳定性和性能。
- AstroBox 真机端到端传书、授权流程与进度条刷新。

## 限制说明

- 主机测试使用 `tests/stub/canopus_ui.h` 对齐 ABI 2 的常量、结构布局与服务版本检测，并镜像 10 Pro 3.101.043 后端能力与关键 `host_validate` 规则；它能发现逻辑、快照约束和 ABI 调用错误，但不能替代固件实际渲染、触摸滚动和硬件验证。
- 10 Pro 后端没有通用 Canvas/Chart/自定义绘制、任意变换、阴影/模糊/渐变或自定义动画 API；本轮界面全部由 10 Pro 原生语义组件、布局/样式/视觉和系统转场实现。
- ASan 在当前主机环境异常/超时，测试使用 UBSan。
