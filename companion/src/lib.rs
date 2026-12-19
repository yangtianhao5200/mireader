include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

use astrobox::psys_host_v4::{canopusconnect as connect, device, dialog, ui};
use exports::astrobox::psys_plugin_v4::event::{EventType, Guest as EventGuest};
use exports::astrobox::psys_plugin_v4::lifecycle::Guest as LifecycleGuest;
use exports::astrobox::psys_plugin_v4::canopusconnect::Guest as ConnectGuest;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const MODULE: &str = "mireader";
struct Sender;
export!(Sender);
static STATUS: Mutex<String> = Mutex::new(String::new());
static REMOTE_PATH: Mutex<String> = Mutex::new(String::new());
static ELEMENT_ID: Mutex<Option<String>> = Mutex::new(None);
static SENDING: AtomicBool = AtomicBool::new(false);

fn set_status(value: String) {
    *STATUS.lock().unwrap() = value;
    show();
}
fn status() -> String { STATUS.lock().unwrap().clone() }
fn element_id() -> String { ELEMENT_ID.lock().unwrap().clone().unwrap_or_else(|| "main".into()) }
fn remote_path() -> String { REMOTE_PATH.lock().unwrap().clone() }
fn text(value: &str) -> ui::Element {
    ui::Element::new(ui::ElementType::P, Some(value)).margin_bottom(12)
}
fn show() {
    let path = ui::Element::new(ui::ElementType::Input, Some(&remote_path()))
        .prop("placeholder", "可选：子文件夹/书名.txt")
        .on(ui::Event::Input, "path")
        .width_full().margin_bottom(12);
    let button = ui::Element::new(ui::ElementType::Button, Some("选择 TXT 并发送"))
        .on(ui::Event::Click, "send").width_full().margin_bottom(12);
    let root = ui::Element::new(ui::ElementType::Div, None).padding(16)
        .child(text("墨阅传书")).child(text("连接手环后选择文件。GBK、UTF-8、UTF-16 自动转为 UTF-8。"))
        .child(path).child(button).child(text(&status()));
    ui::render(&element_id(), root);
}

fn crc32(mut crc: u32, bytes: &[u8]) -> u32 {
    crc = !crc;
    for b in bytes {
        crc ^= *b as u32;
        for _ in 0..8 { crc = (crc >> 1) ^ (0xedb88320 & (0u32.wrapping_sub(crc & 1))); }
    }
    !crc
}
fn frame(kind: u8, session: u32, offset: u32, payload: &[u8]) -> Result<Vec<u8>, String> {
    if payload.len() > 456 { return Err("frame too large".into()); }
    let mut out = vec![0u8; 24 + payload.len()];
    out[0..4].copy_from_slice(b"MRT1");
    out[4] = kind;
    out[6..8].copy_from_slice(&(24u16).to_le_bytes());
    out[8..12].copy_from_slice(&session.to_le_bytes());
    out[12..16].copy_from_slice(&offset.to_le_bytes());
    out[16..18].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    out[24..].copy_from_slice(payload);
    let crc = crc32(crc32(0, &out[..20]), &out[24..]);
    out[20..24].copy_from_slice(&crc.to_le_bytes());
    Ok(out)
}
async fn send(addr: &str, kind: u8, session: u32, offset: u32, payload: &[u8]) -> Result<(), String> {
    connect::send(addr.to_string(), MODULE.to_string(), connect::Payload::Binary(frame(kind, session, offset, payload)?)).await
}
fn valid_remote(path: &str) -> bool {
    !path.is_empty() && !path.starts_with(['/', '\\']) && path.len() <= 240 &&
        path.to_ascii_lowercase().ends_with(".txt") && !path.contains("\\") &&
        !path.chars().any(|c| (c as u32) < 0x20 || c == ':') &&
        !path.split('/').any(|s| s.is_empty() || s == "." || s == "..")
}
fn picker_path(name: &str) -> String {
    /* Host pickers may report a full path or an encoded content URI as name.
     * Reduce it to a standalone basename; fall back to a safe default name if
     * the picker cannot provide a usable TXT filename. */
    let normalized = name.replace("%2F", "/").replace("%2f", "/");
    let base = normalized.split(['/', '\\']).next_back().unwrap_or("").trim();
    if valid_remote(base) { return base.to_string(); }
    if !base.is_empty() && base != "." && base != ".." {
        let candidate = format!("{base}.txt");
        if valid_remote(&candidate) { return candidate; }
    }
    "传书.txt".into()
}
fn decode_book(bytes: &[u8]) -> Result<String, String> {
    if bytes.starts_with(&[0xff, 0xfe]) {
        if (bytes.len() - 2) % 2 != 0 { return Err("UTF-16LE 文件不完整".into()); }
        return std::char::decode_utf16(bytes[2..].chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])))
            .collect::<Result<String, _>>().map_err(|_| "UTF-16LE 编码无效".to_string());
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        if (bytes.len() - 2) % 2 != 0 { return Err("UTF-16BE 文件不完整".into()); }
        return std::char::decode_utf16(bytes[2..].chunks_exact(2).map(|x| u16::from_be_bytes([x[0], x[1]])))
            .collect::<Result<String, _>>().map_err(|_| "UTF-16BE 编码无效".to_string());
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    match String::from_utf8(bytes.to_vec()) {
        Ok(s) => Ok(s),
        Err(_) => {
            let (s, _, invalid) = encoding_rs::GBK.decode(bytes);
            if invalid { Err("既不是有效 UTF-8，也不是有效 GBK".into()) } else { Ok(s.into_owned()) }
        }
    }
}
async fn pick_and_send() -> Result<(), String> {
    let devices = device::get_connected_device_list().await;
    let dev = devices.first().ok_or("没有已连接的小米手环")?.clone();
    if devices.len() > 1 { return Err("请只保留一台已连接手环，避免传错设备".into()); }
    connect::listen(dev.addr.clone(), MODULE.to_string()).await.map_err(|e| format!("连接墨阅失败：{e}；请确认模块已启用"))?;
    let picked = dialog::pick_file(dialog::PickConfig { read: true, copy_to: None },
        dialog::FilterConfig { multiple: false, extensions: vec!["txt".into()],
            default_directory: String::new(), default_file_name: String::new() }).await?;
    if picked.name.is_empty() && picked.data.is_empty() {
        return Err("未选择文件或文件读取失败".into());
    }
    let mut path = remote_path();
    if path.is_empty() { path = picker_path(&picked.name); }
    if !valid_remote(&path) { return Err("远程路径必须是 .txt，且不能包含绝对路径或 ..".into()); }
    set_status("正在转换编码…".into());
    let data = decode_book(&picked.data)?.into_bytes();
    if data.len() > 16 * 1024 * 1024 { return Err("单本书最大 16 MiB".into()); }
    let session = (crc32(0, path.as_bytes()) ^ data.len() as u32).max(1);
    let mut begin = Vec::with_capacity(8 + path.len());
    begin.extend_from_slice(&(data.len() as u32).to_le_bytes());
    begin.extend_from_slice(&(path.len() as u16).to_le_bytes());
    begin.extend_from_slice(&[0, 0]); begin.extend_from_slice(path.as_bytes());
    send(&dev.addr, 2, session, 0, &begin).await.map_err(|e| format!("创建文件失败：{e}"))?;
    let checksum = crc32(0, &data);
    for (index, chunk) in data.chunks(456).enumerate() {
        let offset = index * 456;
        send(&dev.addr, 3, session, offset as u32, chunk).await.map_err(|e| format!("发送中断于 {offset} 字节：{e}"))?;
        if index % 16 == 0 || offset + chunk.len() == data.len() {
            set_status(format!("已发送 {} / {} KiB", (offset + chunk.len()) / 1024, data.len() / 1024));
        }
    }
    send(&dev.addr, 4, session, data.len() as u32, &checksum.to_le_bytes()).await.map_err(|e| format!("提交失败：{e}"))?;
    set_status("数据已送达，等待手环 CRC 校验回执…".into());
    Ok(())
}

impl LifecycleGuest for Sender { async fn on_load() {} }
impl EventGuest for Sender {
    async fn on_event(_kind: EventType, _payload: String) -> String { String::new() }
    async fn on_ui_event(id: String, event: ui::Event, payload: String) -> String {
        if id == "path" && event == ui::Event::Input { *REMOTE_PATH.lock().unwrap() = payload; }
        if id == "send" && event == ui::Event::Click {
            if SENDING.swap(true, Ordering::SeqCst) {
                set_status("正在发送，请稍候…".into());
                return String::new();
            }
            if let Err(e) = pick_and_send().await { set_status(format!("失败：{e}")); }
            SENDING.store(false, Ordering::SeqCst);
        }
        String::new()
    }
    async fn on_ui_render(id: String) {
        *ELEMENT_ID.lock().unwrap() = Some(id);
        show();
    }
    async fn on_card_render(_id: String) {}
}
impl ConnectGuest for Sender {
    async fn on_message(_addr: String, _module: String, payload: connect::Payload) {
        let connect::Payload::Binary(data) = payload else { return };
        if data.len() == 32 && &data[..4] == b"MRT1" && data[4] == 0x80 {
            let status = data[24];
            let offset = u32::from_le_bytes(data[28..32].try_into().unwrap());
            set_status(if status == 0 { format!("手环已确认：{} 字节", offset) }
                else { format!("手环拒绝数据，状态码 {}（原书未被覆盖）", status) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn vector_and_roundtrip() {
        assert_eq!(crc32(0, b"123456789"), 0xcbf43926);
        let f = frame(3, 7, 456, b"abc").unwrap();
        assert_eq!(&f[..4], b"MRT1"); assert_eq!(f.len(), 27);
        assert_eq!(u32::from_le_bytes(f[20..24].try_into().unwrap()), crc32(crc32(0, &f[..20]), b"abc"));
    }
    #[test] fn paths_and_encodings() {
        assert!(valid_remote("科幻/三体.txt")); assert!(!valid_remote("../x.txt"));
        assert!(!valid_remote("/storage/emulated/0/三体.txt"));
        assert_eq!(picker_path("/storage/emulated/0/Download/三体.txt"), "三体.txt");
        assert_eq!(picker_path("C:\\Users\\me\\三体.TXT"), "三体.TXT");
        assert_eq!(picker_path("content://docs/document/primary%3ADownload%2F三体.txt"), "三体.txt");
        assert_eq!(picker_path("三体"), "三体.txt");
        assert_eq!(picker_path(""), "传书.txt");
        assert_eq!(picker_path(".."), "传书.txt");
        assert_eq!(decode_book("中文".as_bytes()).unwrap(), "中文");
        assert_eq!(decode_book(&encoding_rs::GBK.encode("中文").0).unwrap(), "中文");
    }
}
