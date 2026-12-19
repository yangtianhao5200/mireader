#ifndef CANOPUS_UI_STUB_H
#define CANOPUS_UI_STUB_H

/* Host-side mirror of the Canopus ABI 2 C headers used by src/mireader.c.
 * Field order matches sdk/c/canopus_abi.h, canopus_services.h and canopus_ui.h
 * so host tests exercise the same service slots as the device build. */
#include <stddef.h>
#include <stdint.h>

#define CANOPUS_ABI_MAJOR 2u
#define CANOPUS_ABI_MINOR 0u
#define CANOPUS_TARGET_ID "xiaomi-band-10-pro-3.101.043"

#define CANOPUS_FLAG_HAS_NATIVE_APP        (1u << 0)
#define CANOPUS_FLAG_REGISTERS_LAUNCHER_ENTRY (1u << 3)
#define CANOPUS_FLAG_REQUIRES_UI_DISPATCHER (1u << 4)
#define CANOPUS_FLAG_APP_UNREGISTER_REBOOT_REQUIRED (1u << 5)

#define CANOPUS_SVC_OK 0
#define CANOPUS_SVC_ERR_ARGUMENT (-22)
#define CANOPUS_SVC_ERR_UNSUPPORTED (-38)
#define CANOPUS_SVC_ERR_IO (-5)
#define CANOPUS_SVC_ERR_STATE (-16)
#define CANOPUS_SVC_ERR_NOMEM (-12)
#define CANOPUS_SVC_ERR_NOTFOUND (-2)
#define CANOPUS_SVC_ERR_BUSY (-16)
#define CANOPUS_SVC_ERR_EXIST (-17)
#define CANOPUS_SVC_ERR_NOTDIR (-20)
#define CANOPUS_SVC_ERR_ISDIR (-21)
#define CANOPUS_SVC_ERR_NOTEMPTY (-39)

enum canopus_service_group {
    CANOPUS_SVC_MODULE = 0,
    CANOPUS_SVC_LOG = 1,
    CANOPUS_SVC_FS = 2,
    CANOPUS_SVC_TIME = 3,
    CANOPUS_SVC_MEM = 4,
    CANOPUS_SVC_NOTIFY = 5,
    CANOPUS_SVC_HOOK = 6,
    CANOPUS_SVC_SYSTEM = 7,
    CANOPUS_SVC_BLUETOOTH = 8,
    CANOPUS_SVC_KV = 9,
    CANOPUS_SVC_HAPTICS = 10,
    CANOPUS_SVC_DISPLAY = 11,
    CANOPUS_SVC_BUS = 12,
    CANOPUS_SVC_CONNECT = 13,
    CANOPUS_SVC_LAUNCHER = 14,
    CANOPUS_SVC_QUICKAPP = 15,
    CANOPUS_SVC_GROUP_COUNT = 16
};

struct canopus_services_v1 {
    uint32_t struct_size;
    uint8_t group_version[CANOPUS_SVC_GROUP_COUNT];
};

#define CANOPUS_FS_READ 0x0001u
#define CANOPUS_FS_WRITE 0x0002u
#define CANOPUS_FS_CREATE 0x0008u
#define CANOPUS_FS_TRUNC 0x0010u
#define CANOPUS_FS_SEEK_SET 0
#define CANOPUS_FS_SEEK_CUR 1
#define CANOPUS_FS_SEEK_END 2

#define CANOPUS_UI_CAP_EXTENDED_COMPONENTS (1u << 0)
#define CANOPUS_UI_CAP_STYLE               (1u << 1)
#define CANOPUS_UI_CAP_LAYOUT              (1u << 2)
#define CANOPUS_UI_CAP_VALUES              (1u << 3)
#define CANOPUS_UI_CAP_NAVIGATION_HEADER   (1u << 4)
#define CANOPUS_UI_CAP_IMAGE               (1u << 5)
#define CANOPUS_UI_CAP_PROGRESS            (1u << 6)
#define CANOPUS_UI_CAP_VISUAL              (1u << 7)
#define CANOPUS_UI_CAP_SCROLL              (1u << 8)
#define CANOPUS_UI_CAP_TRANSLATE           (1u << 9)
#define CANOPUS_UI_CAP_CAPTURE             (1u << 10)
#define CANOPUS_UI_CAP_POINTER_EVENTS      (1u << 11)
#define CANOPUS_UI_CAP_IMAGE_FIT_CONTAIN   (1u << 12)
#define CANOPUS_UI_CAP_IMAGE_FIT_COVER     (1u << 13)
#define CANOPUS_UI_CAP_IMAGE_FIT_STRETCH   (1u << 14)
#define CANOPUS_UI_CAP_VIRTUAL_CONTENT     (1u << 15)
#define CANOPUS_UI_CAP_FONT                (1u << 17)

#define CANOPUS_UI_OK 0
#define CANOPUS_UI_ERR_ARGUMENT -1
#define CANOPUS_UI_ERR_STATE -2
#define CANOPUS_UI_ERR_CAPACITY -3
#define CANOPUS_UI_ERR_STALE -6
#define CANOPUS_UI_ERR_UNSUPPORTED -8

#define CANOPUS_UI_MAX_NODES 32u
#define CANOPUS_UI_MAX_DEPTH 8u
#define CANOPUS_UI_STRING_CAPACITY 1536u
#define CANOPUS_UI_ENTRY_PAGES_MAX 8u
#define CANOPUS_UI_ENTRY_LABEL_MAX 24u
#define CANOPUS_UI_NODE_FLAG_ENABLED (1u << 0)
#define CANOPUS_UI_NODE_FLAG_CHECKED (1u << 1)
#define CANOPUS_UI_NODE_FLAG_SELECTED (1u << 2)
#define CANOPUS_UI_NODE_FLAG_INDETERMINATE (1u << 3)
#define CANOPUS_UI_NODE_FLAG_VISIBLE (1u << 4)
#define CANOPUS_UI_NODE_FLAG_WRAP (1u << 5)
#define CANOPUS_UI_NODE_FLAG_HEADER_BACK (1u << 6)
#define CANOPUS_UI_NODE_FLAG_HEADER_CENTERED (1u << 7)
#define CANOPUS_UI_NODE_FLAG_HEADER_ELEVATED (1u << 8)

enum canopus_ui_node_type {
    CANOPUS_UI_NODE_NAVIGATION_PAGE = 1,
    CANOPUS_UI_NODE_SECTION = 2,
    CANOPUS_UI_NODE_TEXT = 3,
    CANOPUS_UI_NODE_STATUS_ROW = 4,
    CANOPUS_UI_NODE_BUTTON = 5,
    CANOPUS_UI_NODE_ACTION_ROW = 6,
    CANOPUS_UI_NODE_SWITCH_ROW = 7,
    CANOPUS_UI_NODE_LIST = 8,
    CANOPUS_UI_NODE_SCROLL = 9,
    CANOPUS_UI_NODE_DIALOG = 10,
    CANOPUS_UI_NODE_IMAGE = 12,
    CANOPUS_UI_NODE_ICON = 13,
    CANOPUS_UI_NODE_RICH_TEXT = 14,
    CANOPUS_UI_NODE_CHECKBOX = 15,
    CANOPUS_UI_NODE_RADIO_ROW = 16,
    CANOPUS_UI_NODE_PROGRESS = 18,
    CANOPUS_UI_NODE_DIVIDER = 19,
    CANOPUS_UI_NODE_SPACER = 20,
    CANOPUS_UI_NODE_NAVIGATION_HEADER = 21
};

enum canopus_ui_component_variant {
    CANOPUS_UI_VARIANT_DEFAULT = 0,
    CANOPUS_UI_VARIANT_PLAIN,
    CANOPUS_UI_VARIANT_FILLED,
    CANOPUS_UI_VARIANT_OUTLINED,
    CANOPUS_UI_VARIANT_TONAL,
    CANOPUS_UI_VARIANT_DESTRUCTIVE,
    CANOPUS_UI_VARIANT_COMPACT
};

enum canopus_ui_color_role {
    CANOPUS_UI_COLOR_INHERIT = 0,
    CANOPUS_UI_COLOR_SURFACE,
    CANOPUS_UI_COLOR_SURFACE_ALT,
    CANOPUS_UI_COLOR_TEXT_PRIMARY,
    CANOPUS_UI_COLOR_TEXT_SECONDARY,
    CANOPUS_UI_COLOR_ACCENT,
    CANOPUS_UI_COLOR_SUCCESS,
    CANOPUS_UI_COLOR_WARNING,
    CANOPUS_UI_COLOR_DANGER,
    CANOPUS_UI_COLOR_DISABLED,
    CANOPUS_UI_COLOR_TRANSPARENT
};

#define CANOPUS_UI_TEXT_BODY 0u
#define CANOPUS_UI_TEXT_TITLE 1u
#define CANOPUS_UI_TEXT_DESCRIPTION 2u
#define CANOPUS_UI_TEXT_WARNING 3u
#define CANOPUS_UI_AXIS_VERTICAL 0u
#define CANOPUS_UI_AXIS_HORIZONTAL 1u
#define CANOPUS_UI_ALIGN_AUTO 0u
#define CANOPUS_UI_ALIGN_START 1u
#define CANOPUS_UI_ALIGN_CENTER 2u
#define CANOPUS_UI_ALIGN_END 3u
#define CANOPUS_UI_ALIGN_STRETCH 4u
#define CANOPUS_UI_JUSTIFY_START 0u
#define CANOPUS_UI_JUSTIFY_CENTER 1u
#define CANOPUS_UI_JUSTIFY_END 2u
#define CANOPUS_UI_JUSTIFY_SPACE_BETWEEN 3u
#define CANOPUS_UI_JUSTIFY_SPACE_AROUND 4u
#define CANOPUS_UI_JUSTIFY_SPACE_EVENLY 5u

#define CANOPUS_UI_VISUAL_FLAG_FOREGROUND_RGB (1u << 0)
#define CANOPUS_UI_VISUAL_FLAG_BACKGROUND_RGB (1u << 1)
#define CANOPUS_UI_VISUAL_FLAG_BORDER_RGB     (1u << 2)
#define CANOPUS_UI_VISUAL_FLAG_ABSOLUTE       (1u << 3)
#define CANOPUS_UI_VISUAL_FLAG_CLIP           (1u << 4)
#define CANOPUS_UI_VISUAL_FLAG_OPACITY        (1u << 5)
#define CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT (1u << 6)

#define CANOPUS_UI_IMAGE_FIT_NATIVE 0u
#define CANOPUS_UI_IMAGE_FIT_CONTAIN 1u
#define CANOPUS_UI_IMAGE_FIT_COVER 2u
#define CANOPUS_UI_IMAGE_FIT_STRETCH 3u

#define CANOPUS_UI_LAYOUT_DEFAULT \
    { -1, -1, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, \
      CANOPUS_UI_AXIS_VERTICAL, CANOPUS_UI_ALIGN_AUTO, \
      CANOPUS_UI_JUSTIFY_START, 0u, 1u, { 0u, 0u, 0u } }
#define CANOPUS_UI_STYLE_DEFAULT \
    { CANOPUS_UI_VARIANT_DEFAULT, CANOPUS_UI_TEXT_BODY, \
      CANOPUS_UI_COLOR_INHERIT, CANOPUS_UI_COLOR_INHERIT, \
      CANOPUS_UI_COLOR_INHERIT, CANOPUS_UI_COLOR_INHERIT, \
      -1, -1, 0u, 0u }
#define CANOPUS_UI_VISUAL_DEFAULT \
    { 0u, 0u, 0u, 0u, 0, 0, 0, 0, 0u, CANOPUS_UI_IMAGE_FIT_NATIVE, 0u, 0 }

#define CANOPUS_UI_CONTROL_SCROLL_QUERY 1u
#define CANOPUS_UI_CONTROL_SCROLL_TO 2u
#define CANOPUS_UI_CONTROL_TRANSLATE 3u
#define CANOPUS_UI_CONTROL_CAPTURE 4u
#define CANOPUS_UI_CONTROL_RELEASE_CAPTURE 5u

#define CANOPUS_HAPTIC_CLICK 1u
#define CANOPUS_HAPTIC_DOUBLE_CLICK 2u
#define CANOPUS_HAPTIC_HEAVY 3u
#define CANOPUS_HAPTIC_ALERT 4u
#define CANOPUS_HAPTIC_TICK 5u
#define CANOPUS_WAKELOCK_SCREEN 1u
#define CANOPUS_CONNECT_BINARY 2u

struct canopus_context_v1;

enum canopus_ui_event_type {
    CANOPUS_UI_EVENT_ACTIVATE = 1,
    CANOPUS_UI_EVENT_VALUE_CHANGED,
    CANOPUS_UI_EVENT_PRESS,
    CANOPUS_UI_EVENT_LONG_PRESS,
    CANOPUS_UI_EVENT_MOVE,
    CANOPUS_UI_EVENT_RELEASE,
    CANOPUS_UI_EVENT_CANCEL,
    CANOPUS_UI_EVENT_SCROLL
};

struct canopus_ui_layout_v1 {
    int16_t width, height, min_width, min_height, max_width, max_height;
    int16_t margin_top, margin_right, margin_bottom, margin_left;
    int16_t padding_top, padding_right, padding_bottom, padding_left;
    int16_t gap;
    uint8_t axis, align, justify, grow, shrink, reserved[3];
};

struct canopus_ui_navigation_page_props_v1 {
    uint32_t struct_size;
    const char *title;
    uint32_t title_len;
};
struct canopus_ui_section_props_v1 {
    uint32_t struct_size;
    const char *title;
    uint32_t title_len;
};
struct canopus_ui_text_props_v1 {
    uint32_t struct_size;
    const char *text;
    uint32_t text_len;
    uint32_t style;
};
struct canopus_ui_status_row_props_v1 {
    uint32_t struct_size;
    const char *label;
    uint32_t label_len;
    const char *value;
    uint32_t value_len;
};
struct canopus_ui_button_props_v1 {
    uint32_t struct_size;
    const char *label;
    uint32_t label_len;
    uint32_t event_id;
    uint32_t enabled;
};
struct canopus_ui_action_row_props_v1 {
    uint32_t struct_size;
    const char *label;
    uint32_t label_len;
    const char *detail;
    uint32_t detail_len;
    uint32_t event_id;
    uint32_t enabled;
};
struct canopus_ui_switch_row_props_v1 {
    uint32_t struct_size;
    const char *label;
    uint32_t label_len;
    const char *detail;
    uint32_t detail_len;
    uint32_t event_id;
    uint32_t checked;
    uint32_t enabled;
};
struct canopus_ui_navigation_header_props_v1 {
    uint32_t struct_size;
    const char *title;
    uint32_t title_len;
    const char *subtitle;
    uint32_t subtitle_len;
    uint32_t back_event_id;
    uint32_t show_back;
    uint32_t centered;
    uint32_t elevated;
};
struct canopus_ui_component_props_v1 {
    uint32_t struct_size;
    const char *primary;
    uint32_t primary_len;
    const char *secondary;
    uint32_t secondary_len;
    uint32_t event_id;
    uint32_t flags;
    int32_t value;
    int32_t minimum;
    int32_t maximum;
    int32_t step;
    uint32_t resource_id;
};
struct canopus_ui_style_v1 {
    uint16_t variant, text_style, foreground, background, accent, border_color;
    int16_t corner_radius, border_width;
    uint16_t opacity, reserved;
};
struct canopus_ui_visual_v1 {
    uint32_t flags;
    uint32_t foreground_rgb;
    uint32_t background_rgb;
    uint32_t border_rgb;
    int16_t x, y, translate_x, translate_y;
    uint16_t font_px, image_fit;
    uint32_t content_height;
    int32_t scroll_y;
};
struct canopus_ui_scroll_metrics_v1 {
    int32_t y;
    int32_t viewport_height;
    int32_t content_height;
};
struct canopus_ui_event_v1 {
    uint32_t struct_size;
    uint32_t generation;
    uint32_t key;
    uint32_t event_id;
    uint32_t type;
    uint32_t time_ms;
    int32_t x, y, delta_x, delta_y, scroll_y, viewport_height, content_height;
};

struct canopus_ui_context_v1 {
    uint32_t context_id;
    uint8_t active;
};
struct canopus_ui_tree_v1 {
    uint32_t staging_id;
};

typedef void (*canopus_ui_task_fn)(const struct canopus_context_v1 *ctx, void *user_data);

struct canopus_ui_entry_v1 {
    uint32_t struct_size;
    const char *label;
    int32_t (*on_open)(const struct canopus_context_v1 *ctx,
                       struct canopus_ui_context_v1 *ui, void *user_data);
    int32_t (*on_event)(const struct canopus_context_v1 *ctx,
                        struct canopus_ui_context_v1 *ui,
                        const struct canopus_ui_event_v1 *event, void *user_data);
    int32_t (*on_back)(const struct canopus_context_v1 *ctx,
                       struct canopus_ui_context_v1 *ui, void *user_data);
    void (*on_close)(const struct canopus_context_v1 *ctx, void *user_data);
    void *user_data;
    uint32_t page_count;
    int32_t (*on_resume)(const struct canopus_context_v1 *ctx,
                         struct canopus_ui_context_v1 *ui,
                         uint32_t route, void *user_data);
    void (*on_pause)(const struct canopus_context_v1 *ctx,
                     uint32_t route, void *user_data);
};

struct canopus_ui_obj {
    uint32_t (*capabilities)(const struct canopus_ui_context_v1 *context);
    int32_t (*tree_begin)(struct canopus_ui_context_v1 *context, struct canopus_ui_tree_v1 **out_tree);
    int32_t (*tree_commit)(struct canopus_ui_tree_v1 *tree);
    void (*tree_abort)(struct canopus_ui_tree_v1 *tree);
    int32_t (*end)(struct canopus_ui_tree_v1 *tree);
    int32_t (*navigation_page)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                               const struct canopus_ui_navigation_page_props_v1 *props);
    int32_t (*section)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                       const struct canopus_ui_section_props_v1 *props);
    int32_t (*text)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                    const struct canopus_ui_text_props_v1 *props);
    int32_t (*status_row)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                          const struct canopus_ui_status_row_props_v1 *props);
    int32_t (*button)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                      const struct canopus_ui_button_props_v1 *props);
    int32_t (*action_row)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                          const struct canopus_ui_action_row_props_v1 *props);
    int32_t (*switch_row)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                          const struct canopus_ui_switch_row_props_v1 *props);
    int32_t (*navigation_header)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                                 const struct canopus_ui_navigation_header_props_v1 *props);
    int32_t (*component)(struct canopus_ui_tree_v1 *tree, uint32_t key, uint16_t type,
                         const struct canopus_ui_component_props_v1 *props);
    int32_t (*node_set_style)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                              const struct canopus_ui_style_v1 *style);
    int32_t (*node_set_layout)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                               const struct canopus_ui_layout_v1 *layout);
    int32_t (*set_entry)(const struct canopus_context_v1 *ctx,
                         const struct canopus_ui_entry_v1 *entry);
    int32_t (*close_page)(const struct canopus_context_v1 *ctx);
    int32_t (*route)(const struct canopus_context_v1 *ctx, uint32_t route);
    int32_t (*node_set_visual)(struct canopus_ui_tree_v1 *tree, uint32_t key,
                               const struct canopus_ui_visual_v1 *visual);
    int32_t (*control)(struct canopus_ui_context_v1 *ui, uint32_t generation,
                       uint32_t key, uint32_t operation, int32_t a, int32_t b,
                       void *out);
    int32_t (*post)(const struct canopus_context_v1 *ctx,
                    canopus_ui_task_fn callback, void *user_data);
};

struct canopus_app_entry_v1 {
    uint32_t struct_size;
    const char *label;
    const char *icon;
    void *const *pages;
    uint32_t page_count;
};
struct canopus_launcher_obj {
    int32_t (*register_app)(const struct canopus_context_v1 *ctx,
                            const struct canopus_app_entry_v1 *entry);
};

struct canopus_fs_stat {
    uint32_t size;
    uint8_t is_dir;
    uint8_t _pad[3];
    uint32_t mtime;
};
struct canopus_fs_dirent {
    char name[64];
    uint8_t is_dir;
    uint8_t _pad[3];
};
struct canopus_fs_obj {
    int32_t (*open)(const struct canopus_context_v1 *ctx, const char *path, uint32_t flags);
    int32_t (*read)(const struct canopus_context_v1 *ctx, int32_t fd, void *buffer, uint32_t size);
    int32_t (*write)(const struct canopus_context_v1 *ctx, int32_t fd, const void *buffer, uint32_t size);
    int64_t (*seek)(const struct canopus_context_v1 *ctx, int32_t fd, int64_t offset, int32_t whence);
    int64_t (*tell)(const struct canopus_context_v1 *ctx, int32_t fd);
    int64_t (*size)(const struct canopus_context_v1 *ctx, int32_t fd);
    int32_t (*sync)(const struct canopus_context_v1 *ctx, int32_t fd);
    int32_t (*close)(const struct canopus_context_v1 *ctx, int32_t fd);
    int32_t (*remove)(const struct canopus_context_v1 *ctx, const char *path);
    int32_t (*rename)(const struct canopus_context_v1 *ctx, const char *old_path, const char *new_path);
    int32_t (*stat)(const struct canopus_context_v1 *ctx, const char *path, struct canopus_fs_stat *out_stat);
    int32_t (*exists)(const struct canopus_context_v1 *ctx, const char *path);
    int32_t (*mkdir)(const struct canopus_context_v1 *ctx, const char *path);
    void *(*opendir)(const struct canopus_context_v1 *ctx, const char *path);
    int32_t (*readdir)(const struct canopus_context_v1 *ctx, void *dir, struct canopus_fs_dirent *out_entry);
    int32_t (*closedir)(const struct canopus_context_v1 *ctx, void *dir);
    int32_t (*read_all)(const struct canopus_context_v1 *ctx, const char *path, void *buffer, uint32_t max_size);
    int32_t (*write_all)(const struct canopus_context_v1 *ctx, const char *path, const void *buffer, uint32_t size);
    int32_t (*get_data_path)(const struct canopus_context_v1 *ctx, char *buffer, uint32_t max_size);
    int32_t (*rmdir)(const struct canopus_context_v1 *ctx, const char *path);
};
struct canopus_kv_obj {
    int32_t (*get_int)(const struct canopus_context_v1 *ctx, const char *key, int32_t default_val);
    int32_t (*set_int)(const struct canopus_context_v1 *ctx, const char *key, int32_t val);
    int32_t (*get_string)(const struct canopus_context_v1 *ctx, const char *key, char *buf, uint32_t buf_size);
    int32_t (*set_string)(const struct canopus_context_v1 *ctx, const char *key, const char *val);
    int (*get_bool)(const struct canopus_context_v1 *ctx, const char *key, int default_val);
    int32_t (*set_bool)(const struct canopus_context_v1 *ctx, const char *key, int val);
    int32_t (*remove)(const struct canopus_context_v1 *ctx, const char *key);
    int32_t (*clear)(const struct canopus_context_v1 *ctx);
};
struct canopus_display_obj {
    uint32_t (*get_brightness)(const struct canopus_context_v1 *ctx);
    int32_t (*set_brightness)(const struct canopus_context_v1 *ctx, uint32_t percent);
    int (*is_screen_on)(const struct canopus_context_v1 *ctx);
    int32_t (*wake_screen)(const struct canopus_context_v1 *ctx);
    int32_t (*acquire_wake_lock)(const struct canopus_context_v1 *ctx, uint32_t lock_flags);
    int32_t (*release_wake_lock)(const struct canopus_context_v1 *ctx, int32_t lock_id);
    void (*get_resolution)(const struct canopus_context_v1 *ctx, uint32_t *width, uint32_t *height);
};
struct canopus_haptics_obj {
    int32_t (*vibrate)(const struct canopus_context_v1 *ctx, uint32_t duration_ms);
    int32_t (*vibrate_pattern)(const struct canopus_context_v1 *ctx, const uint16_t *pattern_ms, uint32_t count);
    int32_t (*vibrate_preset)(const struct canopus_context_v1 *ctx, uint32_t preset);
    int32_t (*cancel)(const struct canopus_context_v1 *ctx);
};
struct canopus_notify_obj {
    int32_t (*post)(const struct canopus_context_v1 *ctx, const char *title, const char *body);
    int32_t (*post_with_icon)(const struct canopus_context_v1 *ctx, const char *title, const char *body,
                              const char *icon_path, int vibrate);
};
typedef void (*canopus_connect_callback_t)(const struct canopus_context_v1 *ctx,
                                           uint32_t kind, const void *data,
                                           uint32_t len, void *user_data);
struct canopus_connect_obj {
    int32_t (*send)(const struct canopus_context_v1 *ctx, uint32_t kind,
                    const void *data, uint32_t len);
    int32_t (*listen)(const struct canopus_context_v1 *ctx,
                      canopus_connect_callback_t cb, void *user_data);
    int (*remote_listening)(const struct canopus_context_v1 *ctx);
};

struct canopus_status_writer_v1 { int dummy; };

struct canopus_mem_obj;
struct canopus_time_obj;
struct canopus_hook_obj;
struct canopus_log_obj;
struct canopus_system_obj;
struct canopus_bluetooth_obj;
struct canopus_bus_obj;
struct canopus_quickapp_obj;

struct canopus_context_v1 {
    uint32_t struct_size;
    uint32_t abi;
    const struct canopus_services_v1 *services;
    uint32_t slot;
    const char *target_id;
    const char *module_id;
    const struct canopus_fs_obj *fs;
    const struct canopus_kv_obj *kv;
    const struct canopus_mem_obj *mem;
    const struct canopus_time_obj *time;
    const struct canopus_hook_obj *hook;
    const struct canopus_log_obj *log;
    const struct canopus_notify_obj *notify;
    const struct canopus_system_obj *system;
    const struct canopus_bluetooth_obj *bt;
    const struct canopus_haptics_obj *haptics;
    const struct canopus_display_obj *display;
    const struct canopus_bus_obj *bus;
    const struct canopus_ui_obj *ui;
    const struct canopus_connect_obj *connect;
    const struct canopus_launcher_obj *launcher;
    const struct canopus_quickapp_obj *quickapp;
};

struct canopus_module_descriptor_v1 {
    uint32_t struct_size;
    uint16_t abi_major;
    uint16_t abi_minor;
    uint32_t flags;
    uint8_t module_id[32];
    uint8_t module_version[16];
    uint8_t build_id[32];
    uint8_t target_id[32];
    int32_t (*prepare)(const struct canopus_context_v1 *context);
    int32_t (*activate)(const struct canopus_context_v1 *context);
    int32_t (*deactivate)(const struct canopus_context_v1 *context);
    int32_t (*stop)(const struct canopus_context_v1 *context);
    int32_t (*query)(struct canopus_status_writer_v1 *writer);
    int32_t (*publish_native_app)(const struct canopus_context_v1 *context);
    int32_t (*publish_native_app_stage)(const struct canopus_context_v1 *context, uint32_t stage);
};

static inline uint32_t canopus_context_size_for_group(uint32_t group)
{
    switch (group) {
    case CANOPUS_SVC_MODULE:
        return (uint32_t)(offsetof(struct canopus_context_v1, services) +
                          sizeof(((const struct canopus_context_v1 *)0)->services));
    case CANOPUS_SVC_LOG:
        return (uint32_t)(offsetof(struct canopus_context_v1, log) +
                          sizeof(((const struct canopus_context_v1 *)0)->log));
    case CANOPUS_SVC_FS:
        return (uint32_t)(offsetof(struct canopus_context_v1, fs) +
                          sizeof(((const struct canopus_context_v1 *)0)->fs));
    case CANOPUS_SVC_TIME:
        return (uint32_t)(offsetof(struct canopus_context_v1, time) +
                          sizeof(((const struct canopus_context_v1 *)0)->time));
    case CANOPUS_SVC_MEM:
        return (uint32_t)(offsetof(struct canopus_context_v1, mem) +
                          sizeof(((const struct canopus_context_v1 *)0)->mem));
    case CANOPUS_SVC_NOTIFY:
        return (uint32_t)(offsetof(struct canopus_context_v1, notify) +
                          sizeof(((const struct canopus_context_v1 *)0)->notify));
    case CANOPUS_SVC_HOOK:
        return (uint32_t)(offsetof(struct canopus_context_v1, hook) +
                          sizeof(((const struct canopus_context_v1 *)0)->hook));
    case CANOPUS_SVC_SYSTEM:
        return (uint32_t)(offsetof(struct canopus_context_v1, system) +
                          sizeof(((const struct canopus_context_v1 *)0)->system));
    case CANOPUS_SVC_BLUETOOTH:
        return (uint32_t)(offsetof(struct canopus_context_v1, bt) +
                          sizeof(((const struct canopus_context_v1 *)0)->bt));
    case CANOPUS_SVC_KV:
        return (uint32_t)(offsetof(struct canopus_context_v1, kv) +
                          sizeof(((const struct canopus_context_v1 *)0)->kv));
    case CANOPUS_SVC_HAPTICS:
        return (uint32_t)(offsetof(struct canopus_context_v1, haptics) +
                          sizeof(((const struct canopus_context_v1 *)0)->haptics));
    case CANOPUS_SVC_DISPLAY:
        return (uint32_t)(offsetof(struct canopus_context_v1, display) +
                          sizeof(((const struct canopus_context_v1 *)0)->display));
    case CANOPUS_SVC_BUS:
        return (uint32_t)(offsetof(struct canopus_context_v1, bus) +
                          sizeof(((const struct canopus_context_v1 *)0)->bus));
    case CANOPUS_SVC_CONNECT:
        return (uint32_t)(offsetof(struct canopus_context_v1, connect) +
                          sizeof(((const struct canopus_context_v1 *)0)->connect));
    case CANOPUS_SVC_LAUNCHER:
        return (uint32_t)(offsetof(struct canopus_context_v1, launcher) +
                          sizeof(((const struct canopus_context_v1 *)0)->launcher));
    case CANOPUS_SVC_QUICKAPP:
        return (uint32_t)(offsetof(struct canopus_context_v1, quickapp) +
                          sizeof(((const struct canopus_context_v1 *)0)->quickapp));
    default:
        return 0u;
    }
}

static inline int canopus_services_has(const struct canopus_context_v1 *ctx,
                                       uint32_t service, uint32_t version)
{
    uint32_t required;
    uint32_t services_required;
    if (ctx == 0 || service >= CANOPUS_SVC_GROUP_COUNT) return 0;
    required = canopus_context_size_for_group(service);
    if (required == 0u || ctx->struct_size < required || ctx->services == 0)
        return 0;
    services_required =
        (uint32_t)(offsetof(struct canopus_services_v1, group_version) + service + 1u);
    if (ctx->services->struct_size < services_required) return 0;
    return ctx->services->group_version[service] >= version &&
           ctx->services->group_version[service] != 0u;
}

#endif
