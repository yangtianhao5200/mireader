# MRT1 传书协议 v1

MRT1 在 CanopusConnect 的 `binary` 消息上承载，模块 id 为 `mireader`。每条消息最多 480 字节，所有整数小端。

当前打包目标唯一为 **小米手环 10 Pro 固件 3.101.043**（`xiaomi-band-10-pro-3.101.043`）。模块在运行时检测 CanopusConnect；若固件不提供该服务，接收书籍页会提示“当前固件未提供 CanopusConnect，无法无线传书”。协议、CRC 与原子替换已通过主机伪宿主测试，但尚未在真实手环 10 Pro 上验证，详见 `docs/VALIDATION.md`。

## 帧

| 偏移 | 长度 | 内容 |
|---|---:|---|
| 0 | 4 | `MRT1` |
| 4 | 1 | 类型 |
| 5 | 1 | flags，v1 为 0 |
| 6 | 2 | header size，固定 24 |
| 8 | 4 | session |
| 12 | 4 | offset |
| 16 | 2 | payload 长度，0..456 |
| 18 | 2 | 保留，0 |
| 20 | 4 | CRC32（IEEE），覆盖 0..19 与 payload，不包含本字段 |
| 24 | N | payload |

类型：`HELLO=1`、`BEGIN=2`、`DATA=3`、`END=4`、`ABORT=5`、`ACK=0x80`。

- BEGIN payload：`file_size:u32 | path_len:u16 | reserved:u16 | relative_utf8_path`。
- DATA：offset 必须等于设备累计接收字节，payload 是原始 UTF-8 文件内容。成功不逐块 ACK，CanopusConnect RPC 本身保证已交付回调；失败立即 ACK。
- END：offset 为总大小，payload 为整本书 CRC32。设备校验尺寸与 CRC、关闭并同步文件，再提交。
- ACK payload：`status:u8 | reserved[3] | accepted_offset:u32`。HELLO 的 ACK offset=1 表示协议版本。

相对路径只能指向 `.txt`，禁止绝对路径、反斜杠、控制字符、空段、`.`、`..`。设备在模块私有 `books/` 下创建父目录，单书最大 16 MiB。

设备先写 `目标.part`。提交时旧书临时改名 `.bak`，新文件改名成功后再删除备份；失败恢复旧书。CRC、尺寸或写入失败不会用半截文件覆盖原书。新 BEGIN 或 ABORT 会清理当前临时文件。

状态：0 成功，1 格式，2 路径，3 偏移，4 尺寸，5 CRC，6 I/O，7 会话/忙，8 不支持。

`companion/mireader_protocol.py` 是同一格式的独立参考实现，回归测试使用 Python `zlib.crc32` 交叉检查 C/Rust 算法。