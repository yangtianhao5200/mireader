//! Device-side business state: files, bookmarks, folders and wireless transfer.

use core::{
    ffi::{c_char, c_void},
    ptr::{addr_of_mut, null_mut},
    sync::atomic::{AtomicPtr, Ordering},
};

use canopus_abi::*;
use canopus_runtime::{connect, display, haptics, kv};

use crate::{
    model::{sort_entries, Entry, FixedStr},
    protocol,
    text,
};

pub const LIBRARY: &str = "books";
pub const MAX_ENTRIES: usize = 64;
pub const TEXT_MAX: usize = 1024;

#[derive(Copy, Clone)]
pub struct Book {
    pub path: FixedStr<256>,
    pub name: FixedStr<64>,
    pub text: [u8; TEXT_MAX],
    pub text_len: usize,
    pub input: [u8; text::READ_MAX],
    pub size: u32,
    pub start: u32,
    pub end: u32,
    pub serial: u32,
    pub scroll: i32,
    pub wake_id: i32,
}

impl Book {
    const fn new() -> Self {
        Self {
            path: FixedStr::new(),
            name: FixedStr::new(),
            text: [0; TEXT_MAX],
            text_len: 0,
            input: [0; text::READ_MAX],
            size: 0,
            start: 0,
            end: 0,
            serial: 0,
            scroll: 0,
            wake_id: -1,
        }
    }
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.text[..self.text_len]).unwrap_or("")
    }
}

#[derive(Copy, Clone)]
pub struct Rx {
    pub fd: i32,
    pub session: u32,
    pub total: u32,
    pub received: u32,
    pub crc: u32,
    pub status: u8,
    pub target: FixedStr<320>,
    pub temp: FixedStr<328>,
    pub name: FixedStr<64>,
}

impl Rx {
    const fn new() -> Self {
        Self {
            fd: -1,
            session: 0,
            total: 0,
            received: 0,
            crc: 0,
            status: 0,
            target: FixedStr::new(),
            temp: FixedStr::new(),
            name: FixedStr::new(),
        }
    }
}

pub struct App {
    pub cwd: FixedStr<192>,
    pub entries: [Entry; MAX_ENTRIES],
    pub count: usize,
    pub managing: bool,
    pub item_first: usize,
    pub list_scroll: i32,
    pub last_book: FixedStr<256>,
    pub wake: bool,
    pub haptic: bool,
    pub brightness_level: u8,
    pub book: Book,
    pub rx: Rx,
    pub note: FixedStr<96>,
    pub delete_path: FixedStr<320>,
    pub delete_is_dir: bool,
}

impl App {
    const fn new() -> Self {
        Self {
            cwd: FixedStr::new(),
            entries: [Entry::EMPTY; MAX_ENTRIES],
            count: 0,
            managing: false,
            item_first: 0,
            list_scroll: 0,
            last_book: FixedStr::new(),
            wake: false,
            haptic: true,
            brightness_level: 3,
            book: Book::new(),
            rx: Rx::new(),
            note: FixedStr::new(),
            delete_path: FixedStr::new(),
            delete_is_dir: false,
        }
    }
}

static mut APP: App = App::new();
static CONTEXT: AtomicPtr<CanopusContext> = AtomicPtr::new(null_mut());
static mut LIST_LOADED: bool = false;

pub fn app() -> &'static mut App {
    unsafe { &mut *addr_of_mut!(APP) }
}

pub fn set_context(ctx: *const ContextV1) {
    CONTEXT.store(ctx.cast_mut().cast::<CanopusContext>(), Ordering::Release);
}

pub fn cctx() -> *const CanopusContext {
    CONTEXT.load(Ordering::Acquire)
}

pub fn ctxv1() -> *const ContextV1 {
    cctx().cast::<ContextV1>()
}

pub fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn joined<const N: usize>(a: &str, b: &str) -> FixedStr<N> {
    let mut out = FixedStr::new();
    out.set(a);
    if !b.is_empty() {
        if !out.is_empty() && !a.ends_with('/') {
            out.push_str("/");
        }
        out.push_str(b);
    }
    out
}

pub fn push_u32<const N: usize>(out: &mut FixedStr<N>, mut value: u32) {
    let mut digits = [0u8; 10];
    let mut n = 0usize;
    loop {
        digits[n] = b'0' + (value % 10) as u8;
        n += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let mut forward = [0u8; 10];
    for i in 0..n {
        forward[i] = digits[n - 1 - i];
    }
    if let Ok(s) = core::str::from_utf8(&forward[..n]) {
        out.push_str(s);
    }
}

fn cbuf(path: &str, out: &mut [u8]) -> Result<(), i32> {
    if path.len() + 1 > out.len() {
        return Err(-22);
    }
    out[..path.len()].copy_from_slice(path.as_bytes());
    out[path.len()] = 0;
    Ok(())
}

// ---- FS primitives with long paths --------------------------------------

fn fs_obj() -> Result<*const CanopusFsObj, i32> {
    let c = cctx();
    if c.is_null() {
        return Err(-22);
    }
    let fs = unsafe { (*c).fs };
    if fs.is_null() { Err(-38) } else { Ok(fs) }
}

pub fn fs_stat(path: &str) -> Result<CanopusFsStat, i32> {
    let fs = fs_obj()?;
    let mut p = [0u8; 384];
    cbuf(path, &mut p)?;
    let mut st = unsafe { core::mem::zeroed::<CanopusFsStat>() };
    let rc = unsafe {
        ((*fs).stat)(ctxv1(), p.as_ptr().cast::<c_char>(), &mut st)
    };
    if rc < 0 { Err(rc) } else { Ok(st) }
}

pub fn fs_exists(path: &str) -> bool {
    let Ok(fs) = fs_obj() else { return false };
    let mut p = [0u8; 384];
    if cbuf(path, &mut p).is_err() {
        return false;
    }
    unsafe { ((*fs).exists)(ctxv1(), p.as_ptr().cast::<c_char>()) == 1 }
}

pub fn fs_mkdir(path: &str) -> Result<(), i32> {
    let fs = fs_obj()?;
    let mut p = [0u8; 384];
    cbuf(path, &mut p)?;
    let rc = unsafe { ((*fs).mkdir)(ctxv1(), p.as_ptr().cast::<c_char>()) };
    if rc < 0 { Err(rc) } else { Ok(()) }
}

pub fn ensure_dir(path: &str) -> Result<(), i32> {
    match fs_mkdir(path) {
        Ok(()) => Ok(()),
        Err(-17) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn fs_remove(path: &str) -> Result<(), i32> {
    let fs = fs_obj()?;
    let mut p = [0u8; 384];
    cbuf(path, &mut p)?;
    let rc = unsafe { ((*fs).remove)(ctxv1(), p.as_ptr().cast::<c_char>()) };
    if rc < 0 { Err(rc) } else { Ok(()) }
}

pub fn fs_rmdir(path: &str) -> Result<(), i32> {
    let fs = fs_obj()?;
    if !unsafe { services_has(ctxv1(), SVC_FS, 2) } {
        return Err(-38);
    }
    let mut p = [0u8; 384];
    cbuf(path, &mut p)?;
    let rc = unsafe { ((*fs).rmdir)(ctxv1(), p.as_ptr().cast::<c_char>()) };
    if rc < 0 { Err(rc) } else { Ok(()) }
}

pub fn fs_rename(old: &str, new: &str) -> Result<(), i32> {
    let fs = fs_obj()?;
    let mut a = [0u8; 384];
    let mut b = [0u8; 384];
    cbuf(old, &mut a)?;
    cbuf(new, &mut b)?;
    let rc = unsafe {
        ((*fs).rename)(
            ctxv1(),
            a.as_ptr().cast::<c_char>(),
            b.as_ptr().cast::<c_char>(),
        )
    };
    if rc < 0 { Err(rc) } else { Ok(()) }
}

fn fs_open(path: &str, flags: u32) -> Result<i32, i32> {
    let fs = fs_obj()?;
    let mut p = [0u8; 384];
    cbuf(path, &mut p)?;
    let fd = unsafe { ((*fs).open)(ctxv1(), p.as_ptr().cast::<c_char>(), flags) };
    if fd < 0 { Err(fd) } else { Ok(fd) }
}

fn fs_read(fd: i32, out: &mut [u8]) -> Result<usize, i32> {
    let fs = fs_obj()?;
    let rc = unsafe {
        ((*fs).read)(
            ctxv1(),
            fd,
            out.as_mut_ptr().cast::<c_void>(),
            out.len() as u32,
        )
    };
    if rc < 0 { Err(rc) } else { Ok(rc as usize) }
}

fn fs_write(fd: i32, data: &[u8]) -> Result<usize, i32> {
    let fs = fs_obj()?;
    let rc = unsafe {
        ((*fs).write)(
            ctxv1(),
            fd,
            data.as_ptr().cast::<c_void>(),
            data.len() as u32,
        )
    };
    if rc < 0 { Err(rc) } else { Ok(rc as usize) }
}

fn fs_seek(fd: i32, offset: i64) -> Result<i64, i32> {
    let fs = fs_obj()?;
    let rc = unsafe { ((*fs).seek)(ctxv1(), fd, offset, FS_SEEK_SET) };
    if rc < 0 { Err(rc as i32) } else { Ok(rc) }
}

fn fs_close(fd: i32) {
    if let Ok(fs) = fs_obj() {
        let _ = unsafe { ((*fs).close)(ctxv1(), fd) };
    }
}

fn fs_sync(fd: i32) {
    if let Ok(fs) = fs_obj() {
        let _ = unsafe { ((*fs).sync)(ctxv1(), fd) };
    }
}

fn write_full(fd: i32, mut data: &[u8]) -> Result<(), i32> {
    while !data.is_empty() {
        let n = fs_write(fd, data)?;
        if n == 0 {
            return Err(-5);
        }
        data = &data[n..];
    }
    Ok(())
}

/// Writes the whole buffer, looping over short firmware writes and syncing
/// before close. Used for files such as the launcher icon that are written
/// in a single large call.
pub fn write_file(path: &str, data: &[u8]) -> Result<(), i32> {
    let fd = fs_open(path, FS_WRITE | FS_CREATE | FS_TRUNC)?;
    let result = write_full(fd, data);
    if result.is_ok() {
        fs_sync(fd);
    }
    fs_close(fd);
    result
}

// ---- KV string helpers --------------------------------------------------

fn kv_get_string(key: &str, out: &mut [u8]) -> Result<(), i32> {
    let c = cctx();
    if c.is_null() {
        return Err(-22);
    }
    let kv_obj = unsafe { (*c).kv };
    if kv_obj.is_null() {
        return Err(-38);
    }
    let mut k = [0u8; 32];
    cbuf(key, &mut k)?;
    let rc = unsafe {
        ((*kv_obj).get_string)(
            ctxv1(),
            k.as_ptr().cast::<c_char>(),
            out.as_mut_ptr().cast::<c_char>(),
            out.len() as u32,
        )
    };
    if rc < 0 { Err(rc) } else { Ok(()) }
}

fn kv_set_string(key: &str, val: &str) -> Result<(), i32> {
    let c = cctx();
    if c.is_null() {
        return Err(-22);
    }
    let kv_obj = unsafe { (*c).kv };
    if kv_obj.is_null() {
        return Err(-38);
    }
    let mut k = [0u8; 32];
    let mut v = [0u8; 512];
    cbuf(key, &mut k)?;
    cbuf(val, &mut v)?;
    let rc = unsafe {
        ((*kv_obj).set_string)(
            ctxv1(),
            k.as_ptr().cast::<c_char>(),
            v.as_ptr().cast::<c_char>(),
        )
    };
    if rc < 0 { Err(rc) } else { Ok(()) }
}

fn cstr_from_slice(bytes: &[u8]) -> &str {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    core::str::from_utf8(&bytes[..end]).unwrap_or("")
}

// ---- Bookmarks ----------------------------------------------------------

fn bookmark_key<const N: usize>(prefix: &str, path: &str) -> FixedStr<N> {
    let mut out = FixedStr::new();
    out.set(prefix);
    let value = text::fnv1a(path.as_bytes());
    let hex = b"0123456789abcdef";
    let mut digits = [0u8; 8];
    for i in 0..8 {
        digits[i] = hex[((value >> (28 - i * 4)) & 15) as usize];
    }
    if let Ok(s) = core::str::from_utf8(&digits) {
        out.push_str(s);
    }
    out
}

pub fn save_progress() {
    let a = app();
    if a.book.path.is_empty() {
        return;
    }
    let path = a.book.path.as_str();
    let bkey = bookmark_key::<12>("b_", path);
    let okey = bookmark_key::<12>("o_", path);
    let skey = bookmark_key::<12>("s_", path);
    let _ = kv_set_string(bkey.as_str(), path);
    let _ = kv::set_int(cctx(), okey.as_str(), a.book.start as i32);
    let _ = kv::set_int(cctx(), skey.as_str(), a.book.scroll);
    a.last_book.set(path);
    let _ = kv_set_string("last_book", path);
}

pub fn clear_last_book() {
    let a = app();
    a.last_book.clear();
    let _ = kv_set_string("last_book", "");
}

pub fn validate_last_book() {
    let last = {
        let a = app();
        let mut copy = FixedStr::<256>::new();
        copy.set(a.last_book.as_str());
        copy
    };
    if last.is_empty() {
        return;
    }
    let path = joined::<288>(LIBRARY, last.as_str());
    match fs_stat(path.as_str()) {
        Ok(st) if st.is_dir == 0 => {}
        _ => clear_last_book(),
    }
}

pub fn open_book(relative: &str) -> Result<(), i32> {
    let a = app();
    let full = joined::<320>(LIBRARY, relative);
    let st = fs_stat(full.as_str())?;
    if st.is_dir != 0 || st.size > protocol::MAX_FILE {
        return Err(-2);
    }
    a.book.path.set(relative);
    a.book.name.set(base_name(relative));
    a.book.size = st.size;
    a.book.start = 0;
    a.book.end = 0;
    a.book.scroll = 0;
    a.book.text_len = 0;
    a.book.text[0] = 0;
    a.book.serial = a.book.serial.wrapping_add(1);
    let bkey = bookmark_key::<12>("b_", relative);
    let mut saved = [0u8; 256];
    if kv_get_string(bkey.as_str(), &mut saved).is_ok() && cstr_from_slice(&saved) == relative {
        let okey = bookmark_key::<12>("o_", relative);
        let off = kv::get_int(cctx(), okey.as_str(), 0);
        if off >= 0 && (off as u32) < st.size {
            a.book.start = off as u32;
        }
        let skey = bookmark_key::<12>("s_", relative);
        let scroll = kv::get_int(cctx(), skey.as_str(), 0);
        if scroll > 0 {
            a.book.scroll = scroll;
        }
    }
    Ok(())
}

fn set_empty_placeholder_on(a: &mut App) {
    let placeholder = "（空书籍）";
    let n = placeholder.len().min(TEXT_MAX - 1);
    a.book.text[..n].copy_from_slice(&placeholder.as_bytes()[..n]);
    a.book.text[n] = 0;
    a.book.text_len = n;
}

pub fn load_page(offset: u32) -> Result<(), i32> {
    let a = app();
    let path = joined::<320>(LIBRARY, a.book.path.as_str());
    let fd = fs_open(path.as_str(), FS_READ)?;
    if fs_seek(fd, i64::from(offset)).is_err() {
        fs_close(fd);
        return Err(-5);
    }
    let n = match fs_read(fd, &mut a.book.input) {
        Ok(n) => n,
        Err(e) => {
            fs_close(fd);
            return Err(e);
        }
    };
    fs_close(fd);
    if n == 0 && offset < a.book.size {
        return Err(-5);
    }
    let final_input = offset.saturating_add(n as u32) >= a.book.size;
    let result = text::chunk_page(&a.book.input[..n], 0, final_input, &mut a.book.text);
    let chunk = match result {
        Ok(c) => c,
        Err(_) if offset != 0 => {
            a.book.start = 0;
            a.book.scroll = 0;
            return load_page(0);
        }
        Err(e) => return Err(e),
    };
    if (chunk.output_len == 0 && a.book.size != 0) || a.book.size == 0 {
        set_empty_placeholder_on(a);
    } else {
        a.book.text[chunk.output_len] = 0;
        a.book.text_len = chunk.output_len;
    }
    a.book.start = offset;
    a.book.end = offset + chunk.end as u32;
    Ok(())
}

fn previous_page() -> Result<u32, i32> {
    let a = app();
    if a.book.start == 0 {
        return Err(-2);
    }
    let from = a.book.start.saturating_sub((2 * text::PAGE_MAX) as u32);
    let path = joined::<320>(LIBRARY, a.book.path.as_str());
    let fd = fs_open(path.as_str(), FS_READ)?;
    if fs_seek(fd, i64::from(from)).is_err() {
        fs_close(fd);
        return Err(-5);
    }
    let n = match fs_read(fd, &mut a.book.input) {
        Ok(n) => n,
        Err(e) => {
            fs_close(fd);
            return Err(e);
        }
    };
    fs_close(fd);
    let delta = a.book.start - from;
    if n as u32 <= delta {
        return Err(-5);
    }
    let final_input = from.saturating_add(n as u32) >= a.book.size;
    let mut scratch = [0u8; text::PAGE_MAX];
    for off in 0..delta as usize {
        if (a.book.input[off] & 0xc0) == 0x80 {
            continue;
        }
        if let Ok(p) = text::chunk_page(&a.book.input[..n], off, final_input, &mut scratch) {
            if p.end > off && p.end as u32 == delta {
                return Ok(from + off as u32);
            }
        }
    }
    Ok(0)
}

pub fn next_page() -> Result<(), i32> {
    let next = {
        let a = app();
        if a.book.end >= a.book.size {
            return Err(-2);
        }
        a.book.end
    };
    load_page(next)?;
    {
        let a = app();
        a.book.scroll = 0;
        a.book.serial = a.book.serial.wrapping_add(1);
    }
    save_progress();
    Ok(())
}

pub fn prev_page() -> Result<(), i32> {
    let start = previous_page()?;
    load_page(start)?;
    {
        let a = app();
        a.book.scroll = 0;
        a.book.serial = a.book.serial.wrapping_add(1);
    }
    save_progress();
    Ok(())
}

pub fn leave_reader() {
    if !app().book.path.is_empty() {
        save_progress();
    }
    release_wake();
}

// ---- Wake lock & haptics ------------------------------------------------

pub fn release_wake() {
    let a = app();
    if a.book.wake_id >= 0 {
        let _ = display::release_wake_lock(cctx(), a.book.wake_id);
        a.book.wake_id = -1;
    }
}

pub fn sync_reader_wake() {
    let (wake, has_lock) = {
        let a = app();
        (a.wake, a.book.wake_id >= 0)
    };
    if wake && !has_lock {
        if let Ok(id) = display::acquire_wake_lock(cctx(), WAKELOCK_SCREEN) {
            app().book.wake_id = id;
        }
    } else if !wake && has_lock {
        release_wake();
    }
}

pub fn tick() {
    let a = app();
    if a.haptic && unsafe { services_has(ctxv1(), SVC_HAPTICS, 1) } {
        let _ = haptics::vibrate_preset(cctx(), HAPTIC_CLICK);
    }
}

pub fn brightness_percent(level: u8) -> u32 {
    (u32::from(level.min(4)) + 1) * 20
}

// ---- Library ------------------------------------------------------------

pub fn load_entries() -> Result<(), i32> {
    let a = app();
    a.count = 0;
    let fs = fs_obj()?;
    let dir_path = if a.cwd.is_empty() {
        joined::<256>(LIBRARY, "")
    } else {
        joined::<256>(LIBRARY, a.cwd.as_str())
    };
    let mut p = [0u8; 384];
    cbuf(dir_path.as_str(), &mut p)?;
    let dir = unsafe { ((*fs).opendir)(ctxv1(), p.as_ptr().cast::<c_char>()) };
    if dir.is_null() {
        return Err(-5);
    }
    loop {
        let mut de = unsafe { core::mem::zeroed::<CanopusFsDirent>() };
        let rc = unsafe { ((*fs).readdir)(ctxv1(), dir, &mut de) };
        if rc > 0 {
            break;
        }
        if rc < 0 {
            let _ = unsafe { ((*fs).closedir)(ctxv1(), dir) };
            a.count = 0;
            return Err(rc);
        }
        let name = cstr_from_slice(&de.name);
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        if de.is_dir == 0 && !text::is_txt(name) {
            continue;
        }
        if a.count < MAX_ENTRIES {
            let e = &mut a.entries[a.count];
            e.name.set(name);
            e.is_dir = de.is_dir != 0;
            a.count += 1;
        }
    }
    let _ = unsafe { ((*fs).closedir)(ctxv1(), dir) };
    sort_entries(&mut a.entries[..a.count]);
    clamp_window(a);
    Ok(())
}

fn clamp_window(a: &mut App) {
    let max_first = a.count.saturating_sub(5);
    let content = (a.count as i32) * 106;
    let max_scroll = (content - 310).max(0);
    if a.list_scroll < 0 {
        a.list_scroll = 0;
    }
    if a.list_scroll > max_scroll {
        a.list_scroll = max_scroll;
    }
    if a.count == 0 {
        a.item_first = 0;
        a.list_scroll = 0;
        return;
    }
    let first = (a.list_scroll / 106) as usize;
    a.item_first = first.min(max_first);
}

pub fn prepare_library() {
    let a = app();
    a.cwd.clear();
    a.managing = false;
    a.item_first = 0;
    a.list_scroll = 0;
    unsafe { LIST_LOADED = false };
}

pub fn library_loaded() -> bool {
    unsafe { LIST_LOADED }
}

pub fn mark_library_loaded(loaded: bool) {
    unsafe { LIST_LOADED = loaded };
}

pub fn enter_entry(idx: usize) -> Result<(), i32> {
    let rel = {
        let a = app();
        if idx >= a.count {
            return Err(-22);
        }
        joined::<256>(a.cwd.as_str(), a.entries[idx].name.as_str())
    };
    {
        let a = app();
        a.cwd.set(rel.as_str());
        a.item_first = 0;
        a.list_scroll = 0;
    }
    load_entries()
}

pub fn go_up() -> Result<bool, i32> {
    let next = {
        let a = app();
        if a.cwd.is_empty() {
            return Ok(false);
        }
        let mut n = a.cwd.as_str().len();
        let bytes = a.cwd.as_str().as_bytes();
        while n > 0 && bytes[n - 1] != b'/' {
            n -= 1;
        }
        if n > 0 {
            n -= 1;
        }
        let mut next = FixedStr::<192>::new();
        next.set(&a.cwd.as_str()[..n]);
        next
    };
    {
        let a = app();
        a.cwd.set(next.as_str());
        a.item_first = 0;
        a.list_scroll = 0;
    }
    load_entries()?;
    Ok(true)
}

pub fn new_folder() -> Result<(), i32> {
    let a = app();
    for i in 0u32..100 {
        let mut name = FixedStr::<48>::new();
        name.set("新建文件夹");
        if i != 0 {
            name.push_str(" ");
            push_u32(&mut name, i);
        }
        let rel = joined::<256>(a.cwd.as_str(), name.as_str());
        let full = joined::<320>(LIBRARY, rel.as_str());
        match fs_mkdir(full.as_str()) {
            Ok(()) => return Ok(()),
            Err(-17) => continue,
            Err(e) => return Err(e),
        }
    }
    Err(-17)
}

pub fn open_entry(idx: usize) -> Result<(), i32> {
    let rel = {
        let a = app();
        if idx >= a.count {
            return Err(-22);
        }
        joined::<256>(a.cwd.as_str(), a.entries[idx].name.as_str())
    };
    open_book(rel.as_str())?;
    let start = app().book.start;
    load_page(start)
}

pub fn open_last_book() -> Result<(), i32> {
    let last = {
        let a = app();
        if a.last_book.is_empty() {
            return Err(-2);
        }
        let mut copy = FixedStr::<256>::new();
        copy.set(a.last_book.as_str());
        copy
    };
    open_book(last.as_str())?;
    let start = app().book.start;
    load_page(start)
}

pub fn prepare_delete(idx: usize) -> Result<(), i32> {
    let a = app();
    if idx >= a.count {
        return Err(-22);
    }
    let rel = joined::<256>(a.cwd.as_str(), a.entries[idx].name.as_str());
    let full = joined::<320>(LIBRARY, rel.as_str());
    a.delete_path.set(full.as_str());
    a.delete_is_dir = a.entries[idx].is_dir;
    Ok(())
}

pub fn delete_prepared() -> Result<(), i32> {
    let (path, is_dir) = {
        let a = app();
        (joined::<320>(a.delete_path.as_str(), ""), a.delete_is_dir)
    };
    let st = fs_stat(path.as_str())?;
    if st.is_dir != 0 || is_dir {
        if !unsafe { services_has(ctxv1(), SVC_FS, 2) } {
            return Err(-38);
        }
        fs_rmdir(path.as_str())?;
    } else {
        fs_remove(path.as_str())?;
    }
    let _ = load_entries();
    Ok(())
}

// ---- Settings -----------------------------------------------------------

pub fn load_settings() {
    let ctx = cctx();
    if ctx.is_null() {
        return;
    }
    let a = app();
    a.wake = kv::get_bool(ctx, "wake", false);
    a.haptic = kv::get_bool(ctx, "haptic", true);
    let level = kv::get_int(ctx, "brightness_level", 3).clamp(0, 4) as u8;
    a.brightness_level = level;
    let _ = display::set_brightness(ctx, brightness_percent(level));
    let mut saved = [0u8; 256];
    if kv_get_string("last_book", &mut saved).is_ok() {
        a.last_book.set(cstr_from_slice(&saved));
    } else {
        a.last_book.clear();
    }
}

pub fn set_wake(value: bool) {
    let a = app();
    a.wake = value;
    let _ = kv::set_bool(cctx(), "wake", value);
}

pub fn set_haptic(value: bool) {
    let a = app();
    a.haptic = value;
    let _ = kv::set_bool(cctx(), "haptic", value);
}

pub fn set_brightness_level(level: u8) {
    let a = app();
    let level = level.min(4);
    a.brightness_level = level;
    let percent = brightness_percent(level);
    let _ = kv::set_int(cctx(), "brightness_level", i32::from(level));
    let _ = display::set_brightness(cctx(), percent);
}

// ---- Wireless transfer --------------------------------------------------

fn rx_close_with(rx: &mut Rx, remove_temp: bool) {
    if rx.fd >= 0 {
        fs_close(rx.fd);
        rx.fd = -1;
    }
    if remove_temp && !rx.temp.is_empty() {
        let tmp = joined::<328>(rx.temp.as_str(), "");
        let _ = fs_remove(tmp.as_str());
        rx.temp.clear();
    }
}

fn rx_close(remove_temp: bool) {
    rx_close_with(&mut app().rx, remove_temp);
}

fn rx_ack(status: u8, session: u32, offset: u32) {
    let mut out = [0u8; 64];
    if let Ok(n) = protocol::ack(status, session, offset, &mut out) {
        let _ = connect::send_binary(cctx(), &out[..n]);
    }
}

fn ensure_parents(relative: &str) -> Result<(), i32> {
    let bytes = relative.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'/' {
            let mut path = FixedStr::<256>::new();
            path.set(LIBRARY);
            path.push_str("/");
            path.push_str(&relative[..i]);
            ensure_dir(path.as_str())?;
        }
    }
    Ok(())
}

fn make_book_path(relative: &str) -> Result<FixedStr<320>, i32> {
    if protocol::valid_path(relative).is_err() || relative.len() + 6 >= 320 {
        return Err(-22);
    }
    Ok(joined::<320>(LIBRARY, relative))
}

pub fn remote_listening() -> Option<bool> {
    let c = cctx();
    if c.is_null() || !unsafe { services_has(ctxv1(), SVC_CONNECT, 1) } {
        return None;
    }
    if unsafe { (*c).connect }.is_null() {
        return None;
    }
    connect::remote_listening(c).ok()
}

pub fn set_library_scroll(y: i32) -> bool {
    let a = app();
    a.list_scroll = y.max(0);
    let max_first = a.count.saturating_sub(5);
    let first = ((a.list_scroll as usize) / 106).min(max_first);
    if a.count == 0 {
        a.item_first = 0;
        return false;
    }
    if first != a.item_first {
        a.item_first = first;
        true
    } else {
        false
    }
}

pub unsafe extern "C" fn on_connect(
    _ctx: *const ContextV1,
    kind: u32,
    data: *const c_void,
    len: u32,
    _user: *mut c_void,
) {
    if kind != CONNECT_BINARY {
        return;
    }
    let bytes: &[u8] = if len == 0 {
        &[]
    } else if data.is_null() {
        return;
    } else {
        unsafe { core::slice::from_raw_parts(data.cast::<u8>(), len as usize) }
    };
    let frame = match protocol::decode(bytes) {
        Ok(f) => f,
        Err(_) => {
            rx_ack(protocol::STATUS_FORMAT, 0, 0);
            return;
        }
    };
    let ui_event: u8;
    if frame.kind == protocol::ABORT {
        {
            let a = app();
            if frame.session == a.rx.session {
                rx_close_with(&mut a.rx, true);
                a.rx.total = 0;
                a.rx.received = 0;
                a.rx.crc = 0;
                a.rx.status = 0;
                a.rx.name.clear();
                a.rx.target.clear();
            }
        }
        rx_ack(protocol::STATUS_OK, frame.session, 0);
        ui_event = 5;
    } else if frame.kind == protocol::HELLO {
        rx_ack(protocol::STATUS_OK, frame.session, 1);
        ui_event = 1;
    } else if frame.kind == protocol::BEGIN {
        let mut status = protocol::STATUS_OK;
        rx_close(true);
        {
            let a = app();
            a.rx.received = 0;
            a.rx.total = 0;
            a.rx.crc = 0;
            a.rx.session = frame.session;
            a.rx.status = 0;
        }
        if frame.payload.len() < protocol::BEGIN_FIXED {
            status = protocol::STATUS_FORMAT;
        } else {
            let p = frame.payload;
            let size = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            let path_len = usize::from(u16::from_le_bytes([p[4], p[5]]));
            if size > protocol::MAX_FILE
                || path_len == 0
                || path_len + 8 != p.len()
                || path_len >= 256
            {
                status = protocol::STATUS_SIZE;
            } else if let Ok(relative) = core::str::from_utf8(&p[8..8 + path_len]) {
                if protocol::valid_path(relative).is_err() {
                    status = protocol::STATUS_PATH;
                } else if ensure_parents(relative).is_err() {
                    status = protocol::STATUS_IO;
                } else if let Ok(target) = make_book_path(relative) {
                    let a = app();
                    a.rx.target.set(target.as_str());
                    a.rx.name.set(base_name(relative));
                    a.note.clear();
                    a.rx.temp.set(target.as_str());
                    a.rx.temp.push_str(".part");
                    let temp = joined::<328>(a.rx.temp.as_str(), "");
                    match fs_open(temp.as_str(), FS_WRITE | FS_CREATE | FS_TRUNC) {
                        Ok(fd) => {
                            a.rx.fd = fd;
                            a.rx.total = size;
                            a.rx.received = 0;
                            a.rx.status = 0;
                        }
                        Err(_) => status = protocol::STATUS_IO,
                    }
                } else {
                    status = protocol::STATUS_IO;
                }
            } else {
                status = protocol::STATUS_PATH;
            }
        }
        let a = app();
        if status != protocol::STATUS_OK {
            rx_close_with(&mut a.rx, true);
            a.rx.status = status;
        }
        rx_ack(status, frame.session, a.rx.received);
        ui_event = if status == protocol::STATUS_OK { 1 } else { 4 };
    } else if frame.kind == protocol::DATA {
        let (status, session, received) = {
            let a = app();
            let session = a.rx.session;
            let mut received = a.rx.received;
            let mut status = protocol::STATUS_OK;
            if a.rx.fd < 0 || frame.session != a.rx.session {
                status = protocol::STATUS_BUSY;
            } else if frame.offset != a.rx.received
                || frame.offset.saturating_add(frame.payload.len() as u32) > a.rx.total
            {
                status = protocol::STATUS_OFFSET;
                rx_close_with(&mut a.rx, true);
            } else if write_full(a.rx.fd, frame.payload).is_err() {
                status = protocol::STATUS_IO;
                rx_close_with(&mut a.rx, true);
            } else {
                a.rx.crc = protocol::crc32(a.rx.crc, frame.payload);
                a.rx.received += frame.payload.len() as u32;
                received = a.rx.received;
            }
            (status, session, received)
        };
        if status != protocol::STATUS_OK {
            app().rx.status = status;
            rx_ack(status, session, received);
            ui_event = 4;
        } else {
            ui_event = 2;
        }
    } else if frame.kind == protocol::END {
        let (status, session, received) = {
            let a = app();
            let session = a.rx.session;
            let received = a.rx.received;
            let mut status = protocol::STATUS_OK;
            if a.rx.fd < 0 || frame.session != a.rx.session || frame.payload.len() != 4 {
                status = protocol::STATUS_FORMAT;
            } else {
                let expected = u32::from_le_bytes([
                    frame.payload[0],
                    frame.payload[1],
                    frame.payload[2],
                    frame.payload[3],
                ]);
                if a.rx.received != a.rx.total {
                    status = protocol::STATUS_SIZE;
                } else if expected != a.rx.crc {
                    status = protocol::STATUS_CRC;
                } else {
                    fs_sync(a.rx.fd);
                    fs_close(a.rx.fd);
                    a.rx.fd = -1;
                    let target = joined::<320>(a.rx.target.as_str(), "");
                    let mut backup = FixedStr::<328>::new();
                    backup.set(target.as_str());
                    backup.push_str(".bak");
                    let _ = fs_remove(backup.as_str());
                    if fs_rename(target.as_str(), backup.as_str()).is_err()
                        && fs_exists(target.as_str())
                    {
                        status = protocol::STATUS_IO;
                    } else if fs_rename(a.rx.temp.as_str(), target.as_str()).is_err() {
                        let _ = fs_rename(backup.as_str(), target.as_str());
                        status = protocol::STATUS_IO;
                    } else {
                        let _ = fs_remove(backup.as_str());
                    }
                }
            }
            if status != protocol::STATUS_OK {
                rx_close_with(&mut a.rx, true);
                a.rx.status = status;
            } else {
                a.rx.status = 0;
                a.note.set("接收完成 ");
                a.note.push_str(a.rx.name.as_str());
                notify_done(a.rx.name.as_str());
                a.rx.total = 0;
                a.rx.received = 0;
                a.rx.crc = 0;
                a.rx.temp.clear();
                a.rx.target.clear();
                a.rx.name.clear();
            }
            (status, session, received)
        };
        rx_ack(status, session, received);
        ui_event = if status == protocol::STATUS_OK { 3 } else { 4 };
    } else {
        let status = protocol::STATUS_FORMAT;
        let (session, received) = {
            let a = app();
            a.rx.status = status;
            (a.rx.session, a.rx.received)
        };
        rx_ack(status, session, received);
        ui_event = 4;
    }
    crate::ui::transfer_event(ui_event);
}

fn notify_done(name: &str) {
    let c = cctx();
    if c.is_null() {
        return;
    }
    let notify = unsafe { (*c).notify };
    if notify.is_null() {
        return;
    }
    let mut title = [0u8; 64];
    let _ = cbuf("墨阅：传书完成", &mut title);
    let mut body = [0u8; 128];
    let _ = cbuf(name, &mut body);
    let rc = unsafe {
        ((*notify).post)(
            ctxv1(),
            title.as_ptr().cast::<c_char>(),
            body.as_ptr().cast::<c_char>(),
        )
    };
    let _ = rc;
}

pub fn start_connect() {
    let ctx = cctx();
    if ctx.is_null() {
        return;
    }
    if unsafe { services_has(ctxv1(), SVC_CONNECT, 1) } && !unsafe { (*ctx).connect }.is_null() {
        let _ = connect::listen(ctx, on_connect, null_mut());
    }
}

pub fn shutdown() {
    leave_reader();
    rx_close(true);
    let ctx = cctx();
    if !ctx.is_null() && unsafe { services_has(ctxv1(), SVC_CONNECT, 1) } {
        let _ = connect::unlisten(ctx);
    }
}
