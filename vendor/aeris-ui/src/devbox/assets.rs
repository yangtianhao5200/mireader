//! 浏览器预览的字形和位图注册。

use crate::device::packed_assets;
use crate::{free, gallery_asset, gallery_font, malloc};

pub(crate) fn load_fonts() {
    macro_rules! font {
        ($family:expr, $size:expr, $file:literal) => {
            unsafe {
                gallery_font(
                    $family,
                    $size,
                    include_bytes!(concat!("../../assets/linoval-", $file, ".font")).as_ptr(),
                )
            }
        };
    }
    font!(0, 24, "regular-24");
    font!(0, 22, "regular-22");
    font!(0, 30, "regular-30");
    font!(0, 25, "regular-25");
    font!(0, 26, "regular-26");
    font!(0, 27, "regular-27");
    font!(0, 28, "regular-28");
    font!(1, 24, "medium-24");
    font!(1, 22, "medium-22");
    font!(1, 25, "medium-25");
    font!(1, 26, "medium-26");
    font!(1, 27, "medium-27");
    font!(1, 30, "medium-30");
    font!(2, 28, "medium-28");
    font!(2, 27, "medium-27");
    font!(2, 30, "medium-30");
    font!(2, 25, "medium-25");
    font!(2, 34, "medium-34");
    font!(3, 32, "medium-32");
    font!(3, 40, "digits-40");
    font!(3, 36, "number-36");
    font!(3, 41, "number-41");
    font!(3, 44, "number-44");
    font!(3, 49, "number-49");
    font!(3, 28, "medium-28");
    font!(3, 31, "medium-31");
    font!(3, 30, "medium-30");
    font!(3, 34, "medium-34");
    font!(3, 38, "medium-38");
    font!(4, 44, "rounded-44");
    font!(4, 39, "rounded-39");
    font!(4, 47, "rounded-47");
    font!(4, 53, "rounded-53");
    font!(5, 44, "title-44");
    font!(6, 22, "clock-22");
}

pub(crate) fn register_compiled() -> bool {
    use crate::devbox::bindings::devbox_theme_bitmap;

    if crate::theme::compiled().is_none() {
        return true;
    }
    for index in 0.. {
        let mut name = [0; 64];
        let len = unsafe { devbox_theme_bitmap(index, name.as_mut_ptr(), name.len(), core::ptr::null_mut()) };
        if len == 0 {
            return true;
        }
        let Some(name_len) = name.iter().position(|&byte| byte == 0) else {
            return false;
        };
        let bytes = unsafe { malloc(len).cast::<u8>() };
        if bytes.is_null() {
            return false;
        }
        unsafe {
            if devbox_theme_bitmap(index, name.as_mut_ptr(), name.len(), bytes) != len
                || !gallery_asset(name.as_ptr(), name_len, bytes, len)
            {
                free(bytes.cast());
                return false;
            }
        }
    }
    unreachable!()
}

pub(crate) unsafe fn register(name: &str, data: &[u8], scratch: &mut [u8]) -> bool {
    if crate::theme::compiled().is_some() {
        let mut alias = [0; 64];
        let mut logical = [0; 64];
        if name.len() < logical.len() {
            logical[..name.len()].copy_from_slice(name.as_bytes());
            if crate::device::assets::compiled_path(
                &logical[..=name.len()], crate::theme::BitmapRole::Default, &mut alias,
            ).is_some() {
                return true;
            }
        }
    }
    let Some(len) = packed_assets::decoded_len(data) else {
        return false;
    };
    let bytes = unsafe { malloc(len).cast::<u8>() };
    if bytes.is_null() {
        return false;
    }
    let out = unsafe { core::slice::from_raw_parts_mut(bytes, len) };
    let mut offset = 0;
    let decoded = packed_assets::decode(data, scratch, |chunk| {
        out.get_mut(offset..offset + chunk.len())?
            .copy_from_slice(chunk);
        offset += chunk.len();
        Some(())
    });
    if decoded.is_some() && crate::theme::compiled().is_some() {
        if unsafe { gallery_asset(name.as_ptr(), name.len(), bytes, len) } {
            return true;
        }
    } else if decoded.is_some() {
        let stock_fill = match name {
            "header-button-primary.bin" => Some([255, 157, 0]),
            "band11-slide-glass.bin" => Some(crate::device::assets::BAND11_SLIDE_GLASS_RGB),
            "capsule-primary-left.bin"
            | "capsule-primary-center-wide.bin"
            | "capsule-primary-right.bin" => Some([255, 132, 0]),
            _ => None,
        };
        if let Some(stock_fill) = stock_fill {
            let accent = crate::theme::resolved_accent_button();
            // The first 12 bytes are the LVGL image header.
            accent.tint_pixels(out[12..].as_chunks_mut::<4>().0, stock_fill);
        }
        if let Some(mut slider) = crate::theme::SliderArt::for_asset(name) {
            slider.pixels(out[12..].as_chunks_mut::<4>().0);
        }
        if let Some(tint) = crate::device::assets::status_art_tint(name) {
            tint.pixels(out[12..].as_chunks_mut::<4>().0);
        }
        if let Some((accent, stock)) = crate::device::assets::round_glass_tint(name) {
            accent.tint_pixels(out[12..].as_chunks_mut::<4>().0, stock);
        }
        if unsafe { gallery_asset(name.as_ptr(), name.len(), bytes, len) } {
            return true;
        }
    }
    unsafe { free(bytes.cast()) };
    false
}
