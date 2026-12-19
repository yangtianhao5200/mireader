# 墨阅 MiReader

面向 **小米手环 10 Pro（固件 3.101.043）** 的 TXT 原生电子书应用。手表端全部是 **C11 / Canopus ABI 2 原生 ARM 模块**，没有快应用、JS 注入、WebView 或 JS UI。界面使用 10 Pro 3.101.043 原生 LVGL v9 UI 宿主能力：系统 Launcher、MiSans 字体、导航标题、原生布局与样式、圆角卡片、开关、按钮、原生进度条、虚拟滚动列表、原生 msgbox 对话框，以及系统多路由 push/pop 和右滑返回动画。

## 目标设备与支持边界

- 唯一打包目标：`xiaomi-band-10-pro-3.101.043`
  - 设备：小米手环 10 Pro（family `xiaomi-band-10-pro`，device model `Xiaomi Band 10 Pro`）
  - 固件：`3.101.043`
  - 屏幕：336 × 480；原生模块内容视口 336 × 424
- 小米手环 9 Pro 不再作为本仓库的打包目标；`dist/` 中既有的 1.0.0 / 1.0.1 产物仅作为回退保留，不会被 1.1.0 覆盖。
- 参考 Canopus 仓库中的 `3.101.043` target pack 是从精确 IDB 恢复的静态适配，仍标注 device gates pending；本轮只在主机伪宿主、交叉编译、ELF 静态校验与包校验上验证，**尚未在真实小米手环 10 Pro（3.101.043）上验证**：
  - 模块安装、加载、重启后恢复；
  - Launcher 显示 LVGL v9 图标并打开“墨阅”；
  - 真机实际排版、MiSans 任意字号、卡片样式、原生滚动/虚拟列表窗口刷新；
  - 多路由 push/pop、系统右滑返回动画、原生 msgbox 对话框；
  - 真机文件夹读写、进度保存、删除操作、常亮锁与振动；
  - 真机无线传书、系统通知与 AstroBox 插件端到端流程。

## 功能

- **原生阅读页**：不再使用 9 Pro LVGL v8 的 22 列 × 7 行分页、4+3 文本节点拆分或 4 行裁切假设。每次从文件读取最多 4 KiB，提取一个不超过 1023 字节的合法 UTF-8 文本块，交给 10 Pro 原生标签自动换行与原生滚动；支持 UTF-8、BOM、CRLF 归一化、Tab 转空格、中文/英文混排、空书与非法编码提示。正文使用 `MiSans Medium 26 px` 原生字体（`CAP_FONT`），通过 `SCROLL` 虚拟内容承载并保留原生滚动位置。
- **阅读进度**：原生 `PROGRESS` 进度条显示已读百分比；上一页/下一页按合法 UTF-8 文本块边界移动，不拆码点；自动保存每本书的字节偏移与块内滚动位置，支持“继续阅读”；离开阅读页或关闭应用时保存并释放常亮锁。
- **原生视觉与布局**：使用 `LAYOUT`、`STYLE`、`VISUAL` 与 `SECTION` 圆角卡片、透明工具容器、`IMAGE` 图标（`CONTAIN` 适配）等 10 Pro 原生能力；页面标题使用系统导航标题栏，不重复绘制标题。
- **多路由原生页面栈（`page_count = 6`）**：首页、书库、阅读、接收书籍、设置、确认删除。使用 `on_open`、`on_resume`、`on_pause`、`on_close`、`on_event`、`on_back` 与固件原生 `page_goto` / `page_finish` 转场；返回交由固件页面栈完成原生 pop / 右滑返回动画，模块不重复关闭页面。
- **书库虚拟列表**：书库条目超过可视区时不把全部条目塞进 32 节点快照，而是用 `SCROLL` + `VIRTUAL_CONTENT` + 原生滚动事件维护 5 行窗口；行节点用 `ABSOLUTE` 定位到真实滚动偏移，`content_height = 条目数 × 104`。支持真实嵌套目录、文件夹优先排序、非 TXT/隐藏文件过滤、新建文件夹（自动编号）、返回上级、管理模式下点击删除，以及宿主支持时的长按删除入口。
- **原生删除确认对话框**：确认删除页使用 10 Pro 原生 `DIALOG` msgbox（一个消息文本 + 取消/永久删除两个按钮）；删除失败时把错误原因直接更新到 msgbox 消息中，文件夹必须为空，FS v1 阻止删除目录，FS v2 使用 `rmdir`。
- **无线传书**：CanopusConnect + MRT1 协议，会话、顺序偏移、CRC32、临时 `.part` 文件、同步和原子替换；接收页使用原生 `PROGRESS` 进度条显示字节进度；运行时检测 CanopusConnect，缺失时明确提示。异步刷新只作用于当前接收页路由。
- **设置**：原生 `SWITCH_ROW` 控制“阅读时保持亮屏”“翻页振动”；说明卡片展示 10 Pro 原生字体、原生转场与滚动能力。振动使用 `CANOPUS_HAPTIC_CLICK`。
- **原创图标**：手环 Launcher 使用 117×117 **LVGL v9 ARGB8888** `.bin`（12 字节头：magic `0x19`、format `0x10`、reserved 0、117×117、stride 468、reserved 0，共 54,768 字节）；AstroBox 插件使用 512×512 RGBA PNG。
- **AstroBox 传书插件**：Rust/WASI 组件后端（API level 4），版本 1.1.0，与 10 Pro 模块通用；支持 UTF-8 / UTF-16LE/BE / GBK/GB18030 转 UTF-8，可选择 `子文件夹/书名.txt`，响应任意前端 `element-id`，从路径或编码 URI 提取 `.txt` 文件名。

| 固件 target | 原生 UI / 阅读 / 书库 | 无线传书 |
|---|---|---|
| `xiaomi-band-10-pro-3.101.043` | 交叉编译、ELF 校验、包校验与主机伪宿主测试通过；真机未验证 | MRT1、CRC 与原子替换主机测试通过；运行时检测 CanopusConnect；真机未验证 |

包内产物绑定上述确切设备与固件身份，不能复制到其他型号或版本。本项目的产物**不能宣称为已完成真机验证的可用版本**。

## 安装（真机验证前请谨慎）

1. 确认手环为**小米手环 10 Pro**，固件精确为 `3.101.043`；按 Canopus 文档安装匹配的 Supervisor/启动环境（该 target 的 device gates 仍待真机确认）。
2. 在 AstroBox 本地资源中导入 `dist/mireader-1.1.0.canopus`，安装并启用 `mireader`；本次版本为 1.1.0 / versionCode 3，Launcher 定义与资源变化后请重启手环再打开。
3. 系统应用列表应出现带书本图标的“墨阅”（本轮 LVGL v9 图标尚未真机复验）。
4. 无线传书还需导入 `dist/mireader-sender-1.1.0.abp`，授予设备、文件选择及 CanopusConnect 权限。
5. 手环打开“墨阅 → 接收书籍”，手机运行“墨阅传书”，选择文件并等待“手环已确认”。

> 编译、主机测试和 ELF 静态校验不等于真机验证。首次在真机尝试时请先确认固件版本，并依次测试安装、重启加载、Launcher 图标与打开、原生字体/排版/滚动、传一本小书、翻页与进度恢复、虚拟列表滚动、删除确认、右滑返回动画和振动。

## 测试与产物记录

`make test` 覆盖：

- C 核心 UTF-8 文本块提取、BOM/CRLF/Tab 归一化、码点不拆分、原生标签高度计算与 MRT1 帧/路径/CRC 单元测试；
- Python 与 C/Rust 的 CRC32 交叉回归；
- 主机伪宿主集成测试（`tests/test_mireader.c`）：ABI 描述符、10 Pro target ID、stage 1 `set_entry` / stage 2 Launcher 发布与图标路径、幂等与失败路径、多路由 push 与固件原生 back pop、陈旧事件忽略；
- 10 Pro 完整能力位与伪宿主约束校验（32 节点/8 层/1536 字节字符串、行 padding 限制、任意字体门控、虚拟内容仅滚动节点、IMAGE 正宽高）；
- 首页原生卡片 + IMAGE 图标、设置开关与原生说明卡片、阅读页单文本节点/26 px 字体/虚拟滚动/原生进度条/上一页下一页边界/滚动位置恢复/书签回退/空书与非法编码、常亮锁、CLICK 振动；
- 书库虚拟列表窗口随原生 SCROLL 事件更新、绝对定位行、文件夹排序/嵌套/新建/管理删除、原生 msgbox 对话框结构与取消/确认/失败消息、FS v1/v2 删除保护；
- 传书 HELLO/BEGIN/DATA/END/ABORT、原生进度条字节进度、CRC 失败保留原书、原子替换、通知、异步 UI 刷新只作用于当前路由、缺少 CanopusConnect 提示；
- 图标格式与品牌回归（PNG 尺寸、LVGL v9 头/长度/像素、资源打包声明、非默认图标哈希）；
- AstroBox Rust 传书插件单元测试。

本次构建与校验（本机主机测试，非真机）：

```
make test                         PASS（C core、host integration、protocol interop、icon、Rust 2 tests）
canopus package verify            package OK: mireader v1.1.0 (1 artifact)
ELF verify summary                PASS (252 sections, 29007 resident bytes, 0 undefined, 719 relocs, 1 ctors, 0 dtors)
ELF SHA-256                       86b8bb202943ee45dbc4eb5e219b9e6a5508823305e69446581b25212d5ea19d
package                           dist/mireader-1.1.0.canopus (108544 bytes, 1 target, versionCode 3)
package SHA-256                   06f8a10e3746ff11323bd60d2c3bd763fba1c1bf7191446da74563afced70479
companion                         dist/mireader-sender-1.1.0.abp (184717 bytes)
companion SHA-256                 2822fce915033abb9d65f28c145f51ada21e2e3fc83ee863915a8844547edebf
icon                              assets/mireader_icon.bin (54768 bytes, LVGL v9 ARGB8888)
icon SHA-256                      b4e266bf1853e82a5ad079106626dfcb56556bb54ccfb84f4b924b7fa815da53
```

既有 9 Pro 回退包仍保留在 `dist/`：`mireader-1.0.0.canopus`、`mireader-1.0.1.canopus`、`mireader-sender-1.0.0.abp`、`mireader-sender-1.0.1.abp`。更详细的验证边界见 `docs/VALIDATION.md`。

## 构建

依赖：Clang/LLD、Rust stable、`wasm32-wasip2`、Canopus CLI、Python 3、C 编译器。

```sh
rustup target add wasm32-wasip2
cargo install canopus-cli
make test
canopus package --manifest Canopus.toml --build
canopus package verify dist/mireader-1.1.0.canopus
cargo build --manifest-path companion/Cargo.toml --release --target wasm32-wasip2
python3 tools/package_companion.py
```

## 目录

```
src/mireader.c       设备业务、10 Pro 原生 UI、多路由、虚拟列表、阅读分块与传输事务
src/mr_text.c        UTF-8 文本块提取、归一化与原生标签高度计算
src/mr_protocol.c    MRT1 帧、路径检查、CRC32
companion/src/lib.rs AstroBox Rust/WASI 传书插件
tests/               C 主机单元/伪宿主测试与 ABI 2 stub
tools/               跨语言协议回归、原创图标生成/校验与 ABP 打包
assets/              手环 Launcher LVGL v9 ARGB8888 图标资源
docs/PROTOCOL.md     传输线格式与状态码
docs/VALIDATION.md   已验证项、未验证项与产物校验和
```

许可：MIT（见 `LICENSE`）。Canopus/AstroBox 名称及固件属于各自项目；本项目与小米官方无关。
