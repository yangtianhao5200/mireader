//! LVGL and launcher bindings for REDMI Watch 6 firmware 3.100.043.

use core::{ffi::c_void, mem::transmute, ptr::null};

use canopus_target_generated as fw;

type Obj = *mut c_void;
pub type LvxEventCallback = extern "C" fn(Obj);
pub use fw::stock_timespec_t;
pub const TARGET_ID: &str = "redmi-watch-6-3.100.043";
pub const EVENT_CLICKED: u32 = 7;
pub const LV_LABEL_LONG_SCROLL_CIRCULAR: u32 = 3;
pub const LV_STYLE_BORDER_WIDTH: u32 = 48;
pub const LV_STYLE_BORDER_OPA: u32 = 50;
pub const LV_STYLE_CLIP_CORNER: u32 = 45;

macro_rules! binding {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? = $address:expr;)*) => {
        $(
            pub unsafe fn $name($($arg: $ty),*) $(-> $ret)? {
                let function: unsafe extern "C" fn($($ty),*) $(-> $ret)? =
                    unsafe { transmute($address) };
                unsafe { function($($arg),*) }
            }
        )*
    };
}

binding! {
    fn object_create(parent: Obj, flags: *const u8) -> Obj = fw::CANOPUS_FW_LV_OBJ_CREATE_CALLABLE;
    fn image_create(parent: Obj, flags: *const u8) -> Obj = fw::CANOPUS_FW_LV_IMG_CREATE_CALLABLE;
    fn remove_styles(object: Obj) = fw::CANOPUS_FW_LV_OBJ_REMOVE_STYLE_ALL_CALLABLE;
    fn lvx_object_delete(object: Obj) = fw::CANOPUS_FW_LV_OBJ_DELETE_CALLABLE;
    fn lvx_object_set_size(object: Obj, width: i32, height: i32) = fw::CANOPUS_FW_LV_OBJ_SET_SIZE_CALLABLE;
    fn lvx_object_align(object: Obj, align: u32, x: i32, y: i32) = fw::CANOPUS_FW_P65_CALENDAR_ALIGN_CALLABLE;
    fn lvx_object_add_flag(object: Obj, flags: u32) = fw::CANOPUS_FW_LV_OBJ_ADD_FLAG_CALLABLE;
    fn lvx_object_clear_flag(object: Obj, flags: u32) = fw::CANOPUS_FW_LV_OBJ_CLEAR_FLAG_CALLABLE;
    fn object_coords(object: Obj, coords: *mut i32) = fw::CANOPUS_FW_LV_OBJ_GET_COORDS_CALLABLE;
    fn set_style(object: Obj, property: u32, value: u32, selector: u32) = fw::CANOPUS_FW_LV_OBJ_SET_LOCAL_STYLE_PROP_CALLABLE;
    fn lvx_style_apply(object: Obj, style: *const c_void, modes: u32, selector: u32) = fw::CANOPUS_FW_LVX_STYLE_APPLY_CALLABLE;
    fn lvx_image_set_src(object: Obj, src: *const c_void) = fw::CANOPUS_FW_LV_IMG_SET_SRC_CALLABLE;
    fn lvx_image_set_scale(object: Obj, x: i32, y: i32) = fw::CANOPUS_FW_LVX_IMAGE_SET_SCALE_CALLABLE;
    fn lvx_label_create(parent: Obj) -> Obj = fw::CANOPUS_FW_LV_LABEL_CREATE_CALLABLE;
    fn lvx_label_set_text(object: Obj, text: *const u8) = fw::CANOPUS_FW_LV_LABEL_SET_TEXT_CALLABLE;
    fn lvx_label_set_long_mode(object: Obj, mode: u32) = fw::CANOPUS_FW_LV_LABEL_SET_LONG_MODE_CALLABLE;
    fn add_event(object: Obj, callback: LvxEventCallback, code: u32, data: Obj) -> Obj = fw::CANOPUS_FW_LV_OBJ_ADD_EVENT_CB_CALLABLE;
    fn event_code(event: Obj) -> u16 = fw::CANOPUS_FW_LV_EVENT_GET_CODE_CALLABLE;
    fn event_user_data(event: Obj) -> Obj = fw::CANOPUS_FW_LV_EVENT_GET_USER_DATA_CALLABLE;
    fn event_indev(event: Obj) -> Obj = fw::CANOPUS_FW_LV_EVENT_GET_INDEV_CALLABLE;
    fn indev_point(indev: Obj, point: *mut i32) = fw::CANOPUS_FW_LV_INDEV_GET_POINT_CALLABLE;
    fn lvx_object_scroll_x(object: Obj) -> i32 = fw::CANOPUS_FW_LV_OBJ_GET_SCROLL_X_CALLABLE;
    fn lvx_object_scroll_y(object: Obj) -> i32 = fw::CANOPUS_FW_LV_OBJ_GET_SCROLL_Y_CALLABLE;
    fn scroll_to(object: Obj, x: i32, y: i32, animated: u32) = fw::CANOPUS_FW_LV_OBJ_SCROLL_TO_CALLABLE;
    fn lvx_object_scroll_to_y(object: Obj, y: i32, animated: u32) = fw::CANOPUS_FW_LV_OBJ_SCROLL_TO_Y_CALLABLE;
    fn lvx_timer_create(callback: LvxEventCallback, period: u32, data: Obj) -> Obj = fw::CANOPUS_FW_LV_TIMER_CREATE_CALLABLE;
    // Canopus p65 evidence EVID-PLATFORM-HW-P65-001 identifies the timer deleter.
    fn lvx_timer_delete(timer: Obj) = fw::canopus_thumb_callable(0x0c74154cusize);
    fn canopus_fw_clock_gettime(clock: u32, time: *mut stock_timespec_t) -> i32 = fw::CANOPUS_FW_CLOCK_GETTIME_CALLABLE;
    fn calendar_localtime(lo: u32, hi: u32, out: *mut [i32; 11]) -> *mut [i32; 11] = fw::CANOPUS_FW_P65_CALENDAR_LOCALTIME_CALLABLE;
    fn activity_navigate(id: u32, a: u32, b: u32, c: u32) -> i32 = fw::CANOPUS_FW_PAGE_GOTO_CALLABLE;
    fn activity_finish(page: *mut firmware_page_descriptor) -> i32 = fw::CANOPUS_FW_PAGE_FINISH_CALLABLE;
}

pub unsafe fn lvx_object_create(parent: Obj) -> Obj {
    // p65 reads through the optional flags pointer when it is non-null.
    let object = unsafe { object_create(parent, null()) };
    if !object.is_null() {
        unsafe { remove_styles(object) };
    }
    object
}

pub unsafe fn lvx_image_create(parent: Obj) -> Obj {
    unsafe { image_create(parent, null()) }
}

pub unsafe fn lvx_object_coords(object: Obj) -> [i32; 4] {
    let mut coords = [0; 4];
    unsafe { object_coords(object, coords.as_mut_ptr()) };
    coords
}

pub unsafe fn lvx_object_set_local_style_u32(
    object: Obj,
    property: u32,
    value: u32,
    selector: u32,
) {
    // The p65 UI host uses property 12 for radius.
    let property = if property == 44 { 12 } else { property };
    unsafe { set_style(object, property, value, selector) };
}

pub unsafe fn lvx_label_set_text_align_center(object: Obj) {
    unsafe { set_style(object, 94, 2, 0) };
}

pub unsafe fn lvx_set_hidden(object: Obj, hidden: u32) {
    if hidden == 0 {
        unsafe { lvx_object_clear_flag(object, 1) };
    } else {
        unsafe { lvx_object_add_flag(object, 1) };
    }
}

pub unsafe fn lvx_event_add(object: Obj, callback: LvxEventCallback, code: u32, data: Obj) {
    unsafe { add_event(object, callback, code, data) };
}

pub unsafe fn lvx_event_get_code(event: Obj) -> u32 {
    u32::from(unsafe { event_code(event) })
}

pub unsafe fn lvx_event_get_user_data(event: Obj) -> usize {
    unsafe { event_user_data(event) as usize }
}

pub(crate) fn touch_point(event: Obj) -> Option<[i32; 2]> {
    let indev = unsafe { event_indev(event) };
    if indev.is_null() {
        return None;
    }
    let mut point = [0; 2];
    unsafe { indev_point(indev, point.as_mut_ptr()) };
    Some(point)
}

pub unsafe fn lvx_object_scroll_to_x(object: Obj, x: i32, animated: u32) {
    unsafe { scroll_to(object, x, lvx_object_scroll_y(object), animated) };
}

pub unsafe fn lvx_object_scroll_by(object: Obj, dx: i32, dy: i32, animated: u32) {
    let x = unsafe { lvx_object_scroll_x(object) }.saturating_sub(dx);
    let y = unsafe { lvx_object_scroll_y(object) }.saturating_sub(dy);
    unsafe { scroll_to(object, x, y, animated) };
}

pub(crate) unsafe fn localtime(seconds: i64, out: &mut [i32; 11]) -> bool {
    unsafe { !calendar_localtime(seconds as u32, (seconds >> 32) as u32, out).is_null() }
}

/// Manager's v8-family page record on p65, used with the v9 LVGL backend.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct firmware_page_descriptor {
    _header: [u8; 16],
    pub page_name: Obj,
    pub page_id: u16,
    _activity: [u8; 30],
    pub on_signal: Obj,
    _registry: [u8; 20],
    pub on_create: Obj,
    pub on_resume: Obj,
    _on_foreground_data: Obj,
    pub on_pause: Obj,
    _on_destroy: Obj,
    pub on_ui_destroy: Obj,
    _extensions: [Obj; 4],
}

#[cfg(target_pointer_width = "32")]
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(size_of::<firmware_page_descriptor>() == 116);
    assert!(offset_of!(firmware_page_descriptor, on_signal) == 52);
    assert!(offset_of!(firmware_page_descriptor, on_create) == 76);
    assert!(offset_of!(firmware_page_descriptor, on_pause) == 88);
    assert!(offset_of!(firmware_page_descriptor, on_ui_destroy) == 96);
};
