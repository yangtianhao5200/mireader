//! Canopus module descriptor, Launcher native page and lifecycle glue.

use core::{
    ffi::c_void,
    mem::size_of,
    ptr::{addr_of, addr_of_mut, null_mut},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};

use aeris_ui::device::router::{firmware_back, RouteError};
use canopus_abi::*;
use canopus_runtime::{launcher, status_put_u32, status_writer_publish};
use canopus_target_private::firmware_page_descriptor;

use crate::{app, ui};

const APP_NAME: &core::ffi::CStr = c"墨阅";
const APP_ICON: &core::ffi::CStr = c"/data/canopus/m.mireader/mireader_icon.bin";
const ICON_FILE: &str = "mireader_icon.bin";
const ICON_BYTES: &[u8] = include_bytes!("../assets/mireader_icon.bin");
const PAGE_NAME: &[u8] = b"mireader\0";
const MAGIC: u32 = 0x4d49_4552; // "MIER"

static ACTIVE: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static APP_ID: AtomicU32 = AtomicU32::new(0);
static LAST_ERROR: AtomicU32 = AtomicU32::new(0);

static mut PAGE: firmware_page_descriptor = unsafe { core::mem::zeroed() };
static mut LIVE: *mut firmware_page_descriptor = null_mut();
static mut FOREGROUND: *mut firmware_page_descriptor = null_mut();

fn page_index(page: *mut firmware_page_descriptor) -> bool {
    !page.is_null() && page == addr_of_mut!(PAGE)
}

#[no_mangle]
pub extern "C" fn canopus_mod_prepare(ctx: *const ContextV1) -> i32 {
    if ctx.is_null() {
        return -22;
    }
    app::set_context(ctx);
    unsafe { aeris_ui::device::set_context(ctx.cast::<canopus_abi::CanopusContext>()) };
    ACTIVE.store(false, Ordering::Release);
    READY.store(false, Ordering::Release);
    LAST_ERROR.store(0, Ordering::Release);
    0
}

extern "C" fn activate(ctx: *const ContextV1) -> i32 {
    if ctx.is_null() {
        return -22;
    }
    app::set_context(ctx);
    unsafe { aeris_ui::device::set_context(ctx.cast::<canopus_abi::CanopusContext>()) };
    let c = app::cctx();
    if c.is_null() || unsafe { (*c).fs.is_null() || (*c).launcher.is_null() } {
        return -38;
    }
    if app::ensure_dir(app::LIBRARY).is_err() {
        return -22;
    }
    app::load_settings();
    app::validate_last_book();
    app::start_connect();
    ACTIVE.store(true, Ordering::Release);
    0
}

extern "C" fn deactivate(ctx: *const ContextV1) -> i32 {
    if !ctx.is_null() {
        app::set_context(ctx);
        unsafe { aeris_ui::device::set_context(ctx.cast::<canopus_abi::CanopusContext>()) };
    }
    ACTIVE.store(false, Ordering::Release);
    READY.store(false, Ordering::Release);
    ui::shutdown();
    app::shutdown();
    0
}

#[no_mangle]
pub extern "C" fn canopus_mod_stop(ctx: *const ContextV1) -> i32 {
    deactivate(ctx)
}

extern "C" fn query(writer: *mut StatusWriterV1) -> i32 {
    let Some(writer) = (unsafe { writer.as_mut() }) else {
        return -1;
    };
    if !unsafe { status_put_u32(writer, MAGIC) }
        || !unsafe { status_put_u32(writer, ACTIVE.load(Ordering::Acquire) as u32) }
        || !unsafe { status_put_u32(writer, LAST_ERROR.load(Ordering::Acquire)) }
        || !unsafe { status_put_u32(writer, APP_ID.load(Ordering::Acquire)) }
    {
        return -1;
    }
    status_writer_publish(writer);
    0
}

unsafe extern "C" fn signal(
    _page: *mut firmware_page_descriptor,
    _event: u32,
    _payload: *mut c_void,
) -> i32 {
    0
}

fn route_error_code(error: RouteError) -> u32 {
    match error {
        RouteError::Inactive => 1,
        RouteError::Busy => 2,
        RouteError::StackFull => 3,
        RouteError::NoMemory => 4,
        RouteError::SystemUnavailable => 5,
        RouteError::Mount(code) => 0x100u32.wrapping_add(code as u32),
        RouteError::System(code) => 0x200u32.wrapping_add(code as u32),
    }
}

extern "C" fn create(
    page: *mut firmware_page_descriptor,
    root: *mut c_void,
    _data: *mut c_void,
) -> i32 {
    if !page_index(page) || root.is_null() {
        return -1;
    }
    match ui::mount(root, page) {
        Ok(()) => {
            unsafe {
                *addr_of_mut!(LIVE) = page;
                *addr_of_mut!(FOREGROUND) = page;
            }
            0
        }
        Err(error) => {
            LAST_ERROR.store(1 + route_error_code(error), Ordering::Release);
            unsafe {
                *addr_of_mut!(LIVE) = null_mut();
                *addr_of_mut!(FOREGROUND) = null_mut();
            }
            -1
        }
    }
}

extern "C" fn resume(page: *mut firmware_page_descriptor) -> i32 {
    if !page_index(page) {
        return -1;
    }
    unsafe { *addr_of_mut!(FOREGROUND) = page };
    ui::resume();
    0
}

extern "C" fn pause(page: *mut firmware_page_descriptor) -> i32 {
    if !page_index(page) {
        return -1;
    }
    unsafe {
        if *addr_of!(FOREGROUND) == page {
            *addr_of_mut!(FOREGROUND) = null_mut();
        }
    }
    ui::pause();
    0
}

extern "C" fn destroy_ui(page: *mut firmware_page_descriptor) -> i32 {
    if !page_index(page) {
        return -1;
    }
    unsafe {
        if *addr_of!(FOREGROUND) == page {
            *addr_of_mut!(FOREGROUND) = null_mut();
        }
        *addr_of_mut!(LIVE) = null_mut();
    }
    ui::destroy();
    0
}

extern "C" fn system_back(page: *mut firmware_page_descriptor, payload: *const u8) -> i32 {
    if page != unsafe { *addr_of!(FOREGROUND) } || !unsafe { firmware_back::completed(payload) } {
        return 0;
    }
    i32::from(ui::system_back())
}

#[no_mangle]
pub extern "C" fn canopus_mod_publish_native_app_stage(ctx: *const ContextV1, stage: u32) -> i32 {
    let result = unsafe { install_stage(ctx, stage) }
        .map(|()| 0)
        .unwrap_or_else(|error| error);
    if result != 0 {
        LAST_ERROR.store(result as u32, Ordering::Release);
    }
    result
}

unsafe fn install_stage(ctx: *const ContextV1, stage: u32) -> Result<(), i32> {
    match stage {
        1 if APP_ID.load(Ordering::Acquire) == 0 => {
            if ctx.is_null() {
                return Err(-22);
            }
            let page = addr_of_mut!(PAGE);
            unsafe {
                (*page).page_name = PAGE_NAME.as_ptr() as *mut c_void;
                (*page).page_id = 0;
                (*page).on_signal = signal as *const () as *mut c_void;
                (*page).on_create = create as *const () as *mut c_void;
                (*page).on_resume = resume as *const () as *mut c_void;
                (*page).on_pause = pause as *const () as *mut c_void;
                (*page).on_ui_destroy = destroy_ui as *const () as *mut c_void;
                firmware_back::install(page, system_back);
            }
            // Package resources normally land in the module data dir. Write it
            // again from the embedded copy if extraction did not happen, so the
            // launcher icon path is always valid.
            let c = ctx.cast::<canopus_abi::CanopusContext>();
            let icon_ok = || {
                canopus_runtime::fs::stat(c, ICON_FILE)
                    .is_ok_and(|stat| stat.size as usize == ICON_BYTES.len())
            };
            if !icon_ok() {
                let _ = app::write_file(ICON_FILE, ICON_BYTES);
            }
            let icon = if icon_ok() {
                APP_ICON.as_ptr()
            } else {
                core::ptr::null()
            };
            let entries: [*mut c_void; 1] = [page.cast::<c_void>()];
            let entry = AppEntryV1 {
                struct_size: size_of::<AppEntryV1>() as u32,
                label: APP_NAME.as_ptr(),
                icon,
                pages: entries.as_ptr(),
                page_count: 1,
            };
            let id = unsafe {
                launcher::register_app(ctx.cast::<canopus_abi::CanopusContext>(), &entry)
            }?;
            APP_ID.store(u32::from(id), Ordering::Release);
            Ok(())
        }
        1 => Ok(()),
        2 if APP_ID.load(Ordering::Acquire) != 0 => {
            READY.store(true, Ordering::Release);
            Ok(())
        }
        2 => Err(-1),
        _ => Err(-22),
    }
}

const fn pack<const N: usize>(s: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < s.len() && i < N {
        out[i] = s[i];
        i += 1;
    }
    out
}

#[no_mangle]
pub static canopus_module_descriptor: ModuleDescriptorV1 = ModuleDescriptorV1 {
    struct_size: size_of::<ModuleDescriptorV1>() as u32,
    abi_major: ABI_MAJOR,
    abi_minor: ABI_MINOR,
    flags: FLAG_HAS_NATIVE_APP
        | FLAG_NATIVE_APP_STANDALONE
        | FLAG_REGISTERS_LAUNCHER_ENTRY
        | FLAG_REQUIRES_UI_DISPATCHER
        | FLAG_APP_UNREGISTER_REBOOT_REQUIRED,
    module_id: pack(b"mireader"),
    module_version: pack(b"1.2.4"),
    build_id: pack(b"aeris-ui-txt-reader"),
    target_id: pack(env!("CANOPUS_TARGET_ID").as_bytes()),
    prepare: Some(canopus_mod_prepare),
    activate: Some(activate),
    deactivate: Some(deactivate),
    stop: Some(canopus_mod_stop),
    query: Some(query),
    publish_native_app: None,
    publish_native_app_stage: Some(canopus_mod_publish_native_app_stage),
};

#[cfg(all(feature = "device", not(test)))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}
