//! 按需将压缩素材还原为固件可读的 LVGL 位图。

#[cfg(not(target_arch = "wasm32"))]
use canopus_abi::{CanopusContext, FS_CREATE, FS_TRUNC, FS_WRITE};
#[cfg(not(target_arch = "wasm32"))]
use canopus_runtime::{fs, mem};

#[cfg(not(target_arch = "wasm32"))]
use super::{context, packed_assets};

use crate::theme::{self, AccentButton, BitmapRole, Color};

pub(crate) fn round_glass_tint(name: &str) -> Option<(AccentButton, [u8; 3])> {
    let shape = name
        .strip_prefix("round-")?
        .strip_suffix("-glass-accent-v2.bin")?;
    let accent = theme::resolved_accent_button();
    if accent.fill == Color::Accent.default_rgb() {
        return None;
    }
    let stock = match shape {
        "standard" | "wide" => [29, 134, 243],
        "top" | "bottom" => [35, 139, 250],
        _ => return None,
    };
    Some((accent, stock))
}

pub(crate) use crate::theme::status_art_tint;

pub const HEADER_LEFT: &[u8] = asset_path!("header-left.bin");
pub const HEADER_RIGHT: &[u8] = asset_path!("header-right.bin");
pub const HEADER_BACKGROUND: &[u8] = asset_path!("header-background.bin");
pub const FOOTER_BACKGROUND: &[u8] = asset_path!("footer-background.bin");

pub const BUTTON_BLACK: &[u8] = asset_path!("header-button-black.bin");
pub const BUTTON_ABOUT: &[u8] = asset_path!("header-button-about.bin");
pub const BUTTON_PRIMARY: &[u8] = asset_path!("header-button-primary.bin");
pub const ICON_SETTINGS: &[u8] = asset_path!("header-icon-settings.bin");
pub const ICON_ADD: &[u8] = asset_path!("header-icon-add.bin");
pub const ICON_ADD_ORANGE: &[u8] = asset_path!("header-icon-add-orange.bin");
pub const ICON_BACK: &[u8] = asset_path!("header-icon-back.bin");
pub const ICON_HIDE: &[u8] = asset_path!("header-icon-hide.bin");
pub const ICON_X: &[u8] = asset_path!("header-icon-x.bin");
pub const ICON_PLAY: &[u8] = asset_path!("header-icon-play.bin");
pub const ICON_PAUSE: &[u8] = asset_path!("header-icon-pause.bin");

pub(super) const STATUS_SUCCESS_BACKGROUND: &[u8] = asset_path!("status-success-background.bin");
pub(super) const STATUS_WARNING_BACKGROUND: &[u8] = asset_path!("status-warning-background.bin");
pub(super) const STATUS_ERROR_BACKGROUND: &[u8] = asset_path!("status-error-background.bin");
pub(super) const STATUS_SUCCESS_ICON: &[u8] = asset_path!("status-success-icon.bin");
pub(super) const STATUS_WARNING_ICON: &[u8] = asset_path!("status-warning-icon.bin");
pub(super) const STATUS_ERROR_ICON: &[u8] = asset_path!("status-error-icon.bin");
pub(super) const STATUS_SUCCESS_SIMPLE_ICON: &[u8] = asset_path!("status-success-simple-icon.bin");
pub(super) const STATUS_WARNING_SIMPLE_ICON: &[u8] = asset_path!("status-warning-simple-icon.bin");
pub(super) const STATUS_ERROR_SIMPLE_ICON: &[u8] = asset_path!("status-error-simple-icon.bin");
pub(super) const STATUS_DISCLOSURE: &[u8] = asset_path!("status-disclosure-icon.bin");
pub(super) const CARD_UP_DOWN: &[u8] = asset_path!("card-up-down.bin");
pub(super) const PROGRESS_RING_FILL: [&[u8]; 4] = [
    asset_path!("progress-ring-fill-0.bin"),
    asset_path!("progress-ring-fill-1.bin"),
    asset_path!("progress-ring-fill-2.bin"),
    asset_path!("progress-ring-fill-3.bin"),
];
pub(super) const PROGRESS_RING_FILL_START: &[u8] = asset_path!("progress-ring-fill-start.bin");
pub(super) const PROGRESS_RING_FILL_ENDS: [&[u8]; 1] =
    [asset_path!("progress-ring-fill-ends-0.bin")];
pub(super) const PROGRESS_RING_TRACK: &[u8] = asset_path!("progress-ring-track.bin");
pub(super) const PROGRESS_RING_INDETERMINATE: &[u8] =
    asset_path!("progress-ring-indeterminate.bin");
pub(super) const TEXT_BLOCK_LIGHTBULB: &[u8] = asset_path!("text-block-lightbulb.bin");

pub const CARD_FACE: &[u8] = asset_path!("card-face.bin");
pub const CHECKBOX_MINUS: &[u8] = asset_path!("checkbox-minus.bin");
pub const CHECKBOX_CHECK: &[u8] = asset_path!("checkbox-check.bin");
pub(super) const CONFIRMATION_SUCCESS: &[u8] = asset_path!("confirmation-success.bin");
pub const SLIDER_MINUS: &[u8] = asset_path!("slider-minus.bin");
pub const SLIDER_PLUS: &[u8] = asset_path!("slider-plus.bin");

pub const CAPSULE_LEFT: &[u8] = asset_path!("capsule-left.bin");
pub const CAPSULE_CENTER_WIDE: &[u8] = asset_path!("capsule-center-wide.bin");
pub const CAPSULE_RIGHT: &[u8] = asset_path!("capsule-right.bin");
pub const CAPSULE_LARGE_LEFT: &[u8] = asset_path!("capsule-large-neutral-v2-left.bin");
pub const CAPSULE_LARGE_CENTER_WIDE: &[u8] =
    asset_path!("capsule-large-neutral-v2-center-wide.bin");
pub const CAPSULE_LARGE_RIGHT: &[u8] = asset_path!("capsule-large-neutral-v2-right.bin");
pub const CAPSULE_PRIMARY_LEFT: &[u8] = if cfg!(feature = "gallery-assets") {
    asset_path!("gallery-capsule-primary-left.bin")
} else {
    asset_path!("capsule-primary-left.bin")
};
pub const CAPSULE_PRIMARY_CENTER_WIDE: &[u8] = if cfg!(feature = "gallery-assets") {
    asset_path!("gallery-capsule-primary-center-wide.bin")
} else {
    asset_path!("capsule-primary-center-wide.bin")
};
pub const CAPSULE_PRIMARY_RIGHT: &[u8] = if cfg!(feature = "gallery-assets") {
    asset_path!("gallery-capsule-primary-right.bin")
} else {
    asset_path!("capsule-primary-right.bin")
};

pub const CARD_TIMER_START: &[u8] = asset_path!("card-timer-start.bin");
pub const CARD_TIMER_PLAY: &[u8] = asset_path!("card-timer-play.bin");
pub const CARD_TIMER_PAUSE: &[u8] = asset_path!("card-timer-pause.bin");
pub const CARD_CHEVRON: &[u8] = asset_path!("card-chevron.bin");
pub const EDITOR_STAGE_PREV: &[u8] = asset_path!("editor-stage-prev.bin");
pub const EDITOR_STAGE_NEXT: &[u8] = asset_path!("editor-stage-next.bin");
pub const EDITOR_WHEEL_SHADE: &[u8] = asset_path!("editor-wheel-shade.bin");
pub const CARD_SWITCH_ON_BG: &[u8] = asset_path!("card-switch-on-bg.bin");
pub const CARD_SWITCH_OFF_BG: &[u8] = asset_path!("card-switch-off-bg.bin");
pub const CARD_SWITCH_THUMB: &[u8] = asset_path!("card-switch-thumb.bin");
#[cfg(feature = "gallery-assets")]
pub const CARD_STATUS_WARNING: &[u8] = asset_path!("card-status-warning.bin");
#[cfg(feature = "gallery-assets")]
pub const CARD_STATUS_ERROR: &[u8] = asset_path!("card-status-error.bin");
pub const CARD_STATUS_SUCCESS: &[u8] = asset_path!("card-status-success.bin");

pub const TIMER_DETAIL_TRACK: &[u8] = asset_path!("timer-detail-track.bin");
pub const TIMER_CAPSULE_SHORT: &[u8] = asset_path!("timer-capsule-shortbg.bin");

pub const CARD_RING_TILES: [&[u8]; 4] = [
    asset_path!("timer-ring-card-0.bin"),
    asset_path!("timer-ring-card-1.bin"),
    asset_path!("timer-ring-card-2.bin"),
    asset_path!("timer-ring-card-3.bin"),
];
pub const CARD_RING_START: &[u8] = asset_path!("timer-ring-card-start.bin");
pub const CARD_RING_ENDS: [&[u8]; 1] = [asset_path!("timer-ring-card-ends-0.bin")];
pub const DETAIL_RING_TILES: [&[u8]; 4] = [
    asset_path!("timer-ring-detail-0.bin"),
    asset_path!("timer-ring-detail-1.bin"),
    asset_path!("timer-ring-detail-2.bin"),
    asset_path!("timer-ring-detail-3.bin"),
];
pub const DETAIL_RING_START: &[u8] = asset_path!("timer-ring-detail-start.bin");
pub const DETAIL_RING_ENDS: [&[u8]; 2] = [
    asset_path!("timer-ring-detail-ends-0.bin"),
    asset_path!("timer-ring-detail-ends-1.bin"),
];

pub const STOP_TRACK: &[u8] = asset_path!("stop-track-88.bin");
pub const STOP_FORE: &[u8] = asset_path!("stop-slider-fore.bin");
pub const EXIT_FORE: &[u8] = asset_path!("exit-slider-fore.bin");
#[cfg(feature = "gallery-assets")]
pub const STOP_CAPTION_ICON: &[u8] = asset_path!("stop-caption-icon.bin");
#[cfg(feature = "gallery-assets")]
pub const EXIT_CAPTION_ICON: &[u8] = asset_path!("exit-caption-icon.bin");

pub(super) const BAND11_CARET_RIGHT: &[u8] = asset_path!("band11-caret-right.bin");
pub(super) const BAND11_CARET_UP_DOWN: &[u8] = asset_path!("band11-caret-up-down.bin");
pub(super) const BAND11_PAUSE: &[u8] = asset_path!("band11-pause.bin");
pub(super) const BAND11_PLAY: &[u8] = asset_path!("band11-play.bin");
pub(super) const BAND11_RESUME: &[u8] = asset_path!("band11-resume.bin");
pub(super) const BAND11_SLIDE_ARROW: &[u8] = asset_path!("band11-slide-arrow.bin");
pub(super) const BAND11_SLIDE_GLASS: &[u8] = asset_path!("band11-slide-glass.bin");
#[cfg(any(feature = "band-11", target_os = "emscripten"))]
pub(crate) const BAND11_SLIDE_GLASS_RGB: [u8; 3] = [29, 134, 243];
pub(super) const BAND11_STATUS_ERROR_SIMPLE: &[u8] = asset_path!("band11-status-error-simple.bin");
pub(super) const BAND11_STATUS_ERROR: &[u8] = asset_path!("band11-status-error.bin");
pub(super) const BAND11_STATUS_SUCCESS_SIMPLE: &[u8] =
    asset_path!("band11-status-success-simple.bin");
pub(super) const BAND11_STATUS_SUCCESS: &[u8] = asset_path!("band11-status-success.bin");
pub(super) const BAND11_STATUS_WARNING_SIMPLE: &[u8] =
    asset_path!("band11-status-warning-simple.bin");
pub(super) const BAND11_STATUS_WARNING: &[u8] = asset_path!("band11-status-warning.bin");
pub(super) const BAND11_SWITCH_OFF: &[u8] = asset_path!("band11-switch-off.bin");
pub(super) const BAND11_SWITCH_ON: &[u8] = asset_path!("band11-switch-on.bin");
pub(super) const BAND11_SWITCH_THUMB: &[u8] = asset_path!("band11-switch-thumb.bin");

macro_rules! asset {
    ($name:literal, $file:literal) => {
        (
            $name,
            include_bytes!(concat!("../../assets/", $file, ".lz4")),
        )
    };
}

pub const ALL: &[(&str, &[u8])] = &[
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-caret-right.bin", "band11-caret-right.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-caret-up-down.bin", "band11-caret-up-down.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-pause.bin", "band11-pause.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-play.bin", "band11-play.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-resume.bin", "band11-resume.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-slide-arrow.bin", "band11-slide-arrow.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-slide-glass.bin", "band11-slide-glass.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!(
        "band11-status-error-simple.bin",
        "band11-status-error-simple.bin"
    ),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-status-error.bin", "band11-status-error.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!(
        "band11-status-success-simple.bin",
        "band11-status-success-simple.bin"
    ),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-status-success.bin", "band11-status-success.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!(
        "band11-status-warning-simple.bin",
        "band11-status-warning-simple.bin"
    ),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-status-warning.bin", "band11-status-warning.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-switch-off.bin", "band11-switch-off.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-switch-on.bin", "band11-switch-on.bin"),
    #[cfg(any(feature = "band-11", target_os = "emscripten"))]
    asset!("band11-switch-thumb.bin", "band11-switch-thumb.bin"),
    asset!("button-normal-center.bin", "button-normal-center.bin"),
    asset!("button-normal-dimmed-center.bin", "button-normal-dimmed-center.bin"),
    asset!("button-normal-dimmed-left.bin", "button-normal-dimmed-left.bin"),
    asset!("button-normal-dimmed-right.bin", "button-normal-dimmed-right.bin"),
    asset!("button-normal-left.bin", "button-normal-left.bin"),
    asset!("button-normal-right.bin", "button-normal-right.bin"),
    asset!("button-regular-center.bin", "button-regular-center.bin"),
    asset!("button-regular-left.bin", "button-regular-left.bin"),
    asset!("button-regular-right.bin", "button-regular-right.bin"),
    asset!("button-secondary-center.bin", "button-secondary-center.bin"),
    asset!("button-secondary-left.bin", "button-secondary-left.bin"),
    asset!("button-secondary-right.bin", "button-secondary-right.bin"),
    asset!("round-add-wide.bin", "round-add-wide.bin"),
    asset!("round-back-edge.bin", "round-back-edge.bin"),
    asset!("round-back-wide.bin", "round-back-wide.bin"),
    asset!("round-bottom-glass-accent-v2.bin", "round-bottom-glass-accent.bin"),
    asset!("round-bottom-glass-neutral-v2.bin", "round-bottom-glass-neutral.bin"),
    asset!("round-bottom-normal-accent-v2.bin", "round-bottom-normal-accent.bin"),
    asset!("round-bottom-normal-neutral-v2.bin", "round-bottom-normal-neutral.bin"),
    asset!("round-check-edge.bin", "round-check-edge.bin"),
    asset!("round-close-wide.bin", "round-close-wide.bin"),
    asset!("round-settings-edge.bin", "round-settings-edge.bin"),
    asset!("round-settings-wide.bin", "round-settings-wide.bin"),
    asset!("round-standard-glass-accent-v2.bin", "round-standard-glass-accent.bin"),
    asset!("round-standard-glass-neutral-v2.bin", "round-standard-glass-neutral.bin"),
    asset!("round-standard-normal-accent-v2.bin", "round-standard-normal-accent.bin"),
    asset!("round-standard-normal-neutral-v2.bin", "round-standard-normal-neutral.bin"),
    asset!("round-top-glass-accent-v2.bin", "round-top-glass-accent.bin"),
    asset!("round-top-glass-neutral-v2.bin", "round-top-glass-neutral.bin"),
    asset!("round-top-normal-accent-v2.bin", "round-top-normal-accent.bin"),
    asset!("round-top-normal-neutral-v2.bin", "round-top-normal-neutral.bin"),
    asset!("round-wide-glass-accent-v2.bin", "round-wide-glass-accent.bin"),
    asset!("round-wide-glass-neutral-v2.bin", "round-wide-glass-neutral.bin"),
    asset!("round-wide-normal-accent-v2.bin", "round-wide-normal-accent.bin"),
    asset!("round-wide-normal-neutral-v2.bin", "round-wide-normal-neutral.bin"),
    asset!("confirmation-success.bin", "confirmation-success.bin"),
    asset!("footer-background.bin", "footer-background.bin"),
    asset!("timer-ring-card-0.bin", "timer-ring-card-0.bin"),
    asset!("timer-ring-card-1.bin", "timer-ring-card-1.bin"),
    asset!("timer-ring-card-2.bin", "timer-ring-card-2.bin"),
    asset!("timer-ring-card-3.bin", "timer-ring-card-3.bin"),
    asset!("timer-ring-card-start.bin", "timer-ring-card-start.bin"),
    asset!("timer-ring-card-ends-0.bin", "timer-ring-card-ends-0.bin"),
    asset!("timer-ring-detail-0.bin", "timer-ring-detail-0.bin"),
    asset!("timer-ring-detail-1.bin", "timer-ring-detail-1.bin"),
    asset!("timer-ring-detail-2.bin", "timer-ring-detail-2.bin"),
    asset!("timer-ring-detail-3.bin", "timer-ring-detail-3.bin"),
    asset!("timer-ring-detail-start.bin", "timer-ring-detail-start.bin"),
    asset!(
        "timer-ring-detail-ends-0.bin",
        "timer-ring-detail-ends-0.bin"
    ),
    asset!(
        "timer-ring-detail-ends-1.bin",
        "timer-ring-detail-ends-1.bin"
    ),
    asset!("timer-detail-track.bin", "timer-detail-track.bin"),
    asset!("timer-capsule-shortbg.bin", "timer-capsule-shortbg.bin"),
    asset!("card-timer-start.bin", "card-timer-start.bin"),
    asset!("card-timer-play.bin", "card-timer-play.bin"),
    asset!("card-timer-pause.bin", "card-timer-pause.bin"),
    asset!("card-chevron.bin", "card-chevron.bin"),
    asset!("editor-stage-prev.bin", "editor-stage-prev.bin"),
    asset!("editor-stage-next.bin", "editor-stage-next.bin"),
    asset!("editor-wheel-shade.bin", "editor-wheel-shade.bin"),
    asset!("card-switch-on-bg.bin", "card-switch-on-bg.bin"),
    asset!("card-switch-off-bg.bin", "card-switch-off-bg.bin"),
    asset!("card-switch-thumb.bin", "card-switch-thumb.bin"),
    #[cfg(feature = "gallery-assets")]
    asset!("card-status-warning.bin", "card-status-warning.bin"),
    #[cfg(feature = "gallery-assets")]
    asset!("card-status-error.bin", "card-status-error.bin"),
    asset!("card-status-success.bin", "card-status-success.bin"),
    asset!("stop-track-88.bin", "stop-track.bin"),
    asset!("stop-slider-fore.bin", "stop-slider-fore.bin"),
    asset!("exit-slider-fore.bin", "exit-slider-fore.bin"),
    #[cfg(feature = "gallery-assets")]
    asset!("stop-caption-icon.bin", "stop-caption-icon.bin"),
    #[cfg(feature = "gallery-assets")]
    asset!("exit-caption-icon.bin", "exit-caption-icon.bin"),
    asset!("header-button-about.bin", "header-button-about.bin"),
    asset!("header-left.bin", "header-left.bin"),
    asset!("header-right.bin", "header-right.bin"),
    asset!("header-background.bin", "header-background.bin"),
    asset!(
        "status-success-background.bin",
        "status-success-background.bin"
    ),
    asset!(
        "status-warning-background.bin",
        "status-warning-background.bin"
    ),
    asset!("status-error-background.bin", "status-error-background.bin"),
    asset!("status-success-icon.bin", "status-success-icon.bin"),
    asset!("status-warning-icon.bin", "status-warning-icon.bin"),
    asset!("status-error-icon.bin", "status-error-icon.bin"),
    asset!(
        "status-success-simple-icon.bin",
        "status-success-simple-icon.bin"
    ),
    asset!(
        "status-warning-simple-icon.bin",
        "status-warning-simple-icon.bin"
    ),
    asset!(
        "status-error-simple-icon.bin",
        "status-error-simple-icon.bin"
    ),
    asset!("status-disclosure-icon.bin", "status-disclosure-icon.bin"),
    asset!("card-up-down.bin", "card-up-down.bin"),
    asset!("progress-ring-fill-0.bin", "progress-ring-fill-0.bin"),
    asset!("progress-ring-fill-1.bin", "progress-ring-fill-1.bin"),
    asset!("progress-ring-fill-2.bin", "progress-ring-fill-2.bin"),
    asset!("progress-ring-fill-3.bin", "progress-ring-fill-3.bin"),
    asset!(
        "progress-ring-fill-start.bin",
        "progress-ring-fill-start.bin"
    ),
    asset!(
        "progress-ring-fill-ends-0.bin",
        "progress-ring-fill-ends-0.bin"
    ),
    asset!("progress-ring-track.bin", "progress-ring-track.bin"),
    asset!(
        "progress-ring-indeterminate.bin",
        "progress-ring-indeterminate.bin"
    ),
    asset!("text-block-lightbulb.bin", "text-block-lightbulb.bin"),
    asset!("card-face.bin", "card-face.bin"),
    asset!("checkbox-minus.bin", "checkbox-minus.bin"),
    asset!("checkbox-check.bin", "checkbox-check.bin"),
    asset!("slider-minus.bin", "slider-minus.bin"),
    asset!("slider-plus.bin", "slider-plus.bin"),
    asset!("capsule-left.bin", "capsule-left.bin"),
    asset!("capsule-center-wide.bin", "capsule-center-wide.bin"),
    asset!("capsule-right.bin", "capsule-right.bin"),
    asset!(
        "capsule-large-neutral-v2-left.bin",
        "capsule-large-left.bin"
    ),
    asset!(
        "capsule-large-neutral-v2-center-wide.bin",
        "capsule-large-center-wide.bin"
    ),
    asset!(
        "capsule-large-neutral-v2-right.bin",
        "capsule-large-right.bin"
    ),
    #[cfg(not(feature = "gallery-assets"))]
    asset!("capsule-primary-left.bin", "capsule-primary-left.bin"),
    #[cfg(not(feature = "gallery-assets"))]
    asset!(
        "capsule-primary-center-wide.bin",
        "capsule-primary-center-wide.bin"
    ),
    #[cfg(not(feature = "gallery-assets"))]
    asset!("capsule-primary-right.bin", "capsule-primary-right.bin"),
    #[cfg(feature = "gallery-assets")]
    asset!(
        "gallery-capsule-primary-left.bin",
        "gallery-capsule-primary-left.bin"
    ),
    #[cfg(feature = "gallery-assets")]
    asset!(
        "gallery-capsule-primary-center-wide.bin",
        "gallery-capsule-primary-center-wide.bin"
    ),
    #[cfg(feature = "gallery-assets")]
    asset!(
        "gallery-capsule-primary-right.bin",
        "gallery-capsule-primary-right.bin"
    ),
    asset!("header-button-black.bin", "header-button-black.bin"),
    asset!("header-button-primary.bin", "header-button-primary.bin"),
    asset!("header-icon-settings.bin", "header-icon-settings.bin"),
    asset!("header-icon-add.bin", "header-icon-add.bin"),
    asset!("header-icon-add-orange.bin", "header-icon-add-orange.bin"),
    asset!("header-icon-back.bin", "header-icon-back.bin"),
    asset!("header-icon-hide.bin", "header-icon-hide.bin"),
    asset!("header-icon-x.bin", "header-icon-x.bin"),
    asset!("header-icon-play.bin", "header-icon-play.bin"),
    asset!("header-icon-pause.bin", "header-icon-pause.bin"),
];

pub(crate) fn compiled_path<'a>(name: &[u8], role: BitmapRole, output: &'a mut [u8; 64]) -> Option<&'a [u8]> {
    theme::compiled()?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let bitmaps = theme::compiled()?.bitmaps;
        let index = bitmaps.binary_search_by(|bitmap| {
            bitmap.logical.cmp(name).then_with(|| (bitmap.role as u8).cmp(&(role as u8)))
        }).ok()?;
        let bitmap = &bitmaps[index];
        let path = output.get_mut(..bitmap.file.len())?;
        path.copy_from_slice(bitmap.file);
        Some(path)
    }
    #[cfg(target_os = "emscripten")]
    {
        let len = unsafe {
            crate::devbox::bindings::devbox_theme_asset(name.as_ptr(), name.len(), role as u32, output.as_mut_ptr(), output.len())
        };
        (len > 0).then(|| output.get(..len)).flatten()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn needs_write(ctx: *const CanopusContext, name: &str, data: &[u8]) -> bool {
    let size = packed_assets::decoded_len(data);
    size.is_none() || fs::stat(ctx, name).ok().map(|stat| stat.size as usize) != size
}

#[cfg(not(target_arch = "wasm32"))]
fn unpack(
    ctx: *const CanopusContext,
    name: &str,
    data: &[u8],
    scratch: &mut [u8],
    shade: impl FnMut(&mut [u8]),
) -> bool {
    // 页面和启动器均在 UI 线程发布，可复用同一个临时文件。
    const STAGING: &str = "asset.unpack";
    let Ok(mut file) = fs::File::open(ctx, STAGING, FS_WRITE | FS_CREATE | FS_TRUNC) else {
        return false;
    };
    let mut shade = shade;
    let written = packed_assets::decode(data, scratch, |chunk| {
        shade(chunk);
        let mut chunk: &[u8] = chunk;
        while !chunk.is_empty() {
            let count = file.write(chunk).ok()?;
            if count == 0 {
                return None;
            }
            chunk = chunk.get(count..)?;
        }
        Some(())
    });
    let synced = written.is_some() && file.sync().is_ok();
    drop(file);
    if synced && fs::rename(ctx, STAGING, name).is_ok() {
        return true;
    }
    let _ = fs::remove(ctx, STAGING);
    false
}

#[cfg(not(target_arch = "wasm32"))]
/// 将应用提供的压缩位图解包到当前模块的数据目录。
pub fn ensure_files(entries: &[(&str, &[u8])]) -> bool {
    ensure_entries(entries.iter().copied())
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_entries<'a>(entries: impl Iterator<Item = (&'a str, &'a [u8])>) -> bool {
    let ctx = context();
    if ctx.is_null() {
        return false;
    }
    let mut missing = entries
        .filter(|&(name, data)| needs_write(ctx, name, data))
        .peekable();
    if missing.peek().is_none() {
        return true;
    }

    let capacity = packed_assets::BLOCK_SIZE;
    let buffer = mem::alloc(ctx, capacity);
    if buffer.is_null() {
        return false;
    }
    let success = unsafe {
        buffer.write_bytes(0, capacity);
        let scratch = core::slice::from_raw_parts_mut(buffer, capacity);
        missing.all(|(name, data)| unpack(ctx, name, data, scratch, |_| {}))
    };
    mem::free(ctx, buffer);
    success
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_transformed(
    ctx: *const CanopusContext,
    path: &str,
    packed: &[u8],
    mut transform: impl FnMut(&mut [[u8; 4]]),
) -> bool {
    if !needs_write(ctx, path, packed) {
        return true;
    }
    let buffer = mem::alloc(ctx, packed_assets::BLOCK_SIZE);
    if buffer.is_null() {
        return false;
    }
    let mut header = 12;
    let success = unsafe {
        buffer.write_bytes(0, packed_assets::BLOCK_SIZE);
        let scratch = core::slice::from_raw_parts_mut(buffer, packed_assets::BLOCK_SIZE);
        unpack(ctx, path, packed, scratch, |chunk| {
            transform(chunk[header..].as_chunks_mut::<4>().0);
            header = 0;
        })
    };
    mem::free(ctx, buffer);
    success
}

#[cfg(not(target_arch = "wasm32"))]
const HEX: &[u8; 16] = b"0123456789abcdef";

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn themed_status_path<'a>(path: &[u8], name: &'a mut [u8; 96]) -> Option<&'a [u8]> {
    let source = core::str::from_utf8(path.strip_suffix(b"\0")?).ok()?;
    let tint = status_art_tint(source)?;
    let (_, packed) = ALL.iter().find(|(entry, _)| *entry == source)?;
    let stem = source.strip_suffix(".bin")?.as_bytes();
    let end = stem.len();
    let output = name.get_mut(..end + 10)?;
    output[..end].copy_from_slice(stem);
    output[end..].copy_from_slice(b"-m000.bin\0");
    for (index, shift) in [8, 4, 0].into_iter().enumerate() {
        output[end + 2 + index] = HEX[usize::from(tint.key() >> shift & 15)];
    }
    let target = core::str::from_utf8(&output[..output.len() - 1]).ok()?;
    let ctx = context();
    if ctx.is_null() || !ensure_transformed(ctx, target, packed, |pixels| tint.pixels(pixels)) {
        return None;
    }
    Some(output)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn horizontal_slider_path<'a>(path: &[u8], name: &'a mut [u8; 96]) -> Option<&'a [u8]> {
    let source = core::str::from_utf8(path.strip_suffix(b"\0")?).ok()?;
    let mut slider = crate::theme::SliderArt::for_asset(source)?;
    let mode = if slider.glass { b'g' } else { b'f' };
    themed_rgb_path(source, name, mode, slider.palette.fill, |pixels| {
        slider.pixels(pixels)
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn themed_round_path<'a>(path: &[u8], name: &'a mut [u8; 96]) -> Option<&'a [u8]> {
    let source = core::str::from_utf8(path.strip_suffix(b"\0")?).ok()?;
    let (accent, stock) = round_glass_tint(source)?;
    themed_rgb_path(source, name, b'a', accent.fill, |pixels| {
        accent.tint_pixels(pixels, stock)
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn themed_rgb_path<'a>(
    source: &str,
    name: &'a mut [u8; 96],
    mode: u8,
    color: u32,
    transform: impl FnMut(&mut [[u8; 4]]),
) -> Option<&'a [u8]> {
    let stem = source.strip_suffix(".bin")?.as_bytes();
    let (_, packed) = ALL.iter().find(|(entry, _)| *entry == source)?;
    let end = stem.len();
    let output = name.get_mut(..end + 13)?;
    output[..end].copy_from_slice(stem);
    output[end..].copy_from_slice(b"-g000000.bin\0");
    output[end + 1] = mode;
    for (pair, channel) in output[end + 2..end + 8]
        .chunks_exact_mut(2)
        .zip(color.to_be_bytes()[1..].iter().copied())
    {
        pair.copy_from_slice(&[
            HEX[usize::from(channel >> 4)],
            HEX[usize::from(channel & 15)],
        ]);
    }
    let target = core::str::from_utf8(&output[..output.len() - 1]).ok()?;
    let ctx = context();
    if ctx.is_null() || !ensure_transformed(ctx, target, packed, transform) {
        return None;
    }
    Some(output)
}

#[cfg(all(not(target_arch = "wasm32"), feature = "band-11"))]
pub(super) fn themed_slide_glass<'a>(
    accent: &crate::theme::AccentButton,
    name: &'a mut [u8; b"band11-slide-glass-000000.bin\0".len()],
) -> Option<&'a [u8]> {
    const PACKED: &[u8] = include_bytes!("../../assets/band11-slide-glass.bin.lz4");
    *name = *b"band11-slide-glass-000000.bin\0";
    for (index, &channel) in accent.fill.to_be_bytes()[1..].iter().enumerate() {
        let start = b"band11-slide-glass-".len() + index * 2;
        name[start] = HEX[usize::from(channel >> 4)];
        name[start + 1] = HEX[usize::from(channel & 15)];
    }

    let ctx = context();
    if ctx.is_null() {
        return None;
    }
    let path = core::str::from_utf8(&name[..name.len() - 1]).ok()?;
    if !ensure_transformed(ctx, path, PACKED, |pixels| {
        accent.tint_pixels(pixels, BAND11_SLIDE_GLASS_RGB);
    }) {
        return None;
    }
    Some(name)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn ensure() -> bool {
    let Some(theme) = theme::compiled() else {
        return ensure_files(ALL);
    };
    let ctx = context();
    if ctx.is_null() || !theme.bitmaps.iter().all(|bitmap| {
        core::ffi::CStr::from_bytes_with_nul(bitmap.file).ok()
            .and_then(|name| name.to_str().ok())
            .and_then(|name| fs::stat(ctx, name).ok())
            .is_some_and(|stat| stat.size == bitmap.size as _)
    }) {
        return false;
    }
    ensure_entries(ALL.iter().copied().filter(|(name, _)| {
        !theme.bitmaps.iter().any(|bitmap| {
            bitmap.role == BitmapRole::Default && bitmap.logical.strip_suffix(b"\0") == Some(name.as_bytes())
        })
    }))
}

#[cfg(not(target_arch = "wasm32"))]
static FONTS_READY: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

#[cfg(not(target_arch = "wasm32"))]
pub fn ensure_fonts() {
    let ready = ensure_files(super::font_assets::ALL);
    FONTS_READY.store(ready, core::sync::atomic::Ordering::Relaxed);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn fonts_ready() -> bool {
    FONTS_READY.load(core::sync::atomic::Ordering::Relaxed)
}

#[cfg(target_os = "emscripten")]
pub fn ensure_files(entries: &[(&str, &[u8])]) -> bool {
    let mut scratch = [0; super::packed_assets::BLOCK_SIZE];
    entries
        .iter()
        .all(|&(name, data)| unsafe { crate::devbox::assets::register(name, data, &mut scratch) })
}

#[cfg(target_os = "emscripten")]
pub fn ensure() -> bool {
    ensure_files(ALL)
}

#[cfg(target_os = "emscripten")]
pub fn ensure_fonts() {
    crate::devbox::assets::load_fonts();
    let _ = ensure_files(super::font_assets::ALL);
}

#[cfg(target_os = "emscripten")]
pub fn fonts_ready() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::{packed_assets, ALL};
    use crate::theme_slots::{Alpha, App, SLOTS};

    #[test]
    fn slider_art_keeps_the_same_chevron_across_decode_blocks_and_styles() {
        use crate::theme::{AccentButton, SliderArt};

        for name in ["stop-slider-fore.bin", "exit-slider-fore.bin"] {
            let (_, packed) = ALL.iter().find(|(entry, _)| *entry == name).unwrap();
            let mut original = Vec::new();
            packed_assets::decode(packed, &mut [0; packed_assets::BLOCK_SIZE], |chunk| {
                original.extend_from_slice(chunk);
                Some(())
            })
            .unwrap();
            let pixels = original[12..].as_chunks::<4>().0;
            for glass in [false, true] {
                let make_art = || {
                    let mut art = SliderArt::for_asset(name).unwrap();
                    art.palette = AccentButton {
                        fill: 0xFFDC37,
                        foreground: 0,
                    };
                    art.glass = glass;
                    art
                };
                let mut whole = pixels.to_vec();
                make_art().pixels(&mut whole);
                let mut streamed = pixels.to_vec();
                let mut art = make_art();
                for chunk in streamed.chunks_mut(199) {
                    art.pixels(chunk);
                }
                assert_eq!(streamed, whole);
                assert!(whole.iter().zip(pixels).all(|(out, src)| out[3] == src[3]));
                assert!(whole[38 * 104 + 52][..3].iter().all(|c| *c <= 5));
                let top = whole[4 * 104 + 30];
                let middle = whole[38 * 104 + 32];
                assert_eq!(middle, [55, 220, 255, 255]);
                assert_eq!(top != middle, glass);
            }
        }
    }

    #[test]
    fn theme_slots_match_stock_bitmaps() {
        let app = if cfg!(feature = "gallery-assets") {
            App::Gallery
        } else {
            App::Timer
        };
        for (index, slot) in SLOTS.iter().enumerate() {
            assert!(SLOTS[..index]
                .iter()
                .all(|other| other.id != slot.id && other.file != slot.file));
            if !slot.supports(app) {
                continue;
            }
            let &(_, packed) = ALL
                .iter()
                .find(|(name, _)| *name == slot.file)
                .expect(slot.file);
            let mut bitmap = Vec::new();
            packed_assets::decode(packed, &mut [0; packed_assets::BLOCK_SIZE], |chunk| {
                bitmap.extend_from_slice(chunk);
                Some(())
            })
            .expect(slot.file);
            let stride = slot.width * 4;
            assert_eq!(
                bitmap.len(),
                12 + usize::from(stride) * usize::from(slot.height),
                "{}",
                slot.id
            );
            assert_eq!(&bitmap[..4], &[0x19, 0x10, 0, 0], "{}", slot.id);
            assert_eq!(&bitmap[4..6], &slot.width.to_le_bytes(), "{}", slot.id);
            assert_eq!(&bitmap[6..8], &slot.height.to_le_bytes(), "{}", slot.id);
            assert_eq!(&bitmap[8..10], &stride.to_le_bytes(), "{}", slot.id);
            if slot.alpha == Alpha::TransparentBorder {
                for (y, row) in bitmap[12..].chunks_exact(usize::from(stride)).enumerate() {
                    for (x, pixel) in row.chunks_exact(4).enumerate() {
                        if x == 0
                            || y == 0
                            || x + 1 == usize::from(slot.width)
                            || y + 1 == usize::from(slot.height)
                        {
                            assert_eq!(pixel[3], 0, "{} ({x}, {y})", slot.id);
                        }
                    }
                }
            }
        }
    }
}
