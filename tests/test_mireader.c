/* Host-side integration tests for the MiReader Canopus module.
 * They run the real src/mireader.c against an in-memory FS/KV/UI/Launcher
 * fixture that mirrors the ABI 2 service contracts. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "canopus_ui.h"
#include "mr_text.h"
#include "mr_protocol.h"

#include "../src/mireader.c"

#define CHECK(cond) do { \
    if (!(cond)) { \
        fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #cond); \
        exit(1); \
    } \
} while (0)

#define HOST_FS_NODES 160
#define HOST_FS_FDS 24
#define HOST_FS_DIRS 12
#define HOST_KV_ENTRIES 96
#define HOST_UI_STATES 128
#define HOST_SENT_FRAMES 16
#define HOST_POSTS 8
#define HOST_CAP_ACTIONS 32
#define HOST_CAP_BUTTONS 16
#define HOST_CAP_TEXTS 16
#define HOST_CAP_SWITCHES 8

struct fs_node {
    int used;
    int is_dir;
    char path[256];
    uint8_t *data;
    size_t len;
    size_t cap;
};

struct fs_fd {
    int used;
    int node;
    int64_t pos;
    uint32_t flags;
};

struct fs_dir {
    int used;
    int next;
    int count;
    int children[HOST_FS_NODES];
};

struct kv_entry {
    int used;
    char key[40];
    char val[512];
};

struct cap_action {
    char label[80];
    char detail[160];
    uint32_t event_id;
    int enabled;
};

struct cap_button {
    char label[64];
    uint32_t event_id;
    int enabled;
};

struct cap_switch {
    char label[64];
    char detail[96];
    uint32_t event_id;
    int checked;
};

struct cap_node {
    uint32_t key;
    uint32_t type;
    uint32_t parent;
    char primary[1024];
    char secondary[256];
    uint32_t event_id;
    uint32_t flags;
    int32_t value;
    int32_t minimum;
    int32_t maximum;
    uint32_t resource_id;
    struct canopus_ui_layout_v1 layout;
    struct canopus_ui_style_v1 style;
    struct canopus_ui_visual_v1 visual;
    int style_set;
    int layout_set;
    int visual_set;
};

struct ui_snapshot {
    int rendered;
    uint32_t route_key;
    char title[64];
    int node_count;
    struct cap_node nodes[CANOPUS_UI_MAX_NODES];
    uint16_t string_used;
    int action_count;
    struct cap_action actions[HOST_CAP_ACTIONS];
    int button_count;
    struct cap_button buttons[HOST_CAP_BUTTONS];
    int text_count;
    char texts[HOST_CAP_TEXTS][1024];
    int switch_count;
    struct cap_switch switches[HOST_CAP_SWITCHES];
    int progress_count;
    int32_t progress_value;
    int32_t progress_max;
    int layout_calls;
    uint32_t layout_key;
    int16_t layout_w;
    int16_t layout_h;
    int style_calls;
    int visual_calls;
    int scroll_count;
    uint32_t scroll_key;
    int32_t scroll_y;
    uint32_t content_height;
    int virtual_content;
    uint16_t scroll_font_px;
    int image_count;
    char image_path[256];
    uint16_t image_fit;
    int16_t image_w;
    int16_t image_h;
    int dialog_count;
    int dialog_native;
    char dialog_message[512];
    int dialog_button_count;
    char dialog_labels[2][64];
    uint32_t dialog_events[2];
    uint32_t dialog_message_key;
    uint32_t dialog_button_keys[2];
};

struct ui_state;

struct fake_tree {
    struct canopus_ui_tree_v1 pub;
    struct ui_state *owner;
    int building;
    int ended;
    uint32_t parent_stack[CANOPUS_UI_MAX_DEPTH];
    uint32_t depth;
    uint16_t string_used;
};

struct ui_state {
    struct canopus_ui_context_v1 pub;
    struct fake_tree tree;
    struct ui_snapshot staging;
    struct ui_snapshot committed;
    uint32_t id;
    uint32_t generation;
    int commits;
};

struct post_item {
    canopus_ui_task_fn callback;
    void *user_data;
    const struct canopus_context_v1 *ctx;
};

struct sent_frame {
    uint32_t len;
    uint8_t data[MR_PROTO_FRAME_MAX];
};

struct test_host {
    struct canopus_context_v1 ctx;
    struct canopus_services_v1 services;
    struct canopus_fs_obj fs;
    struct canopus_kv_obj kv;
    struct canopus_ui_obj ui;
    struct canopus_launcher_obj launcher;
    struct canopus_connect_obj connect;
    struct canopus_display_obj display;
    struct canopus_haptics_obj haptics;
    struct canopus_notify_obj notify;

    struct fs_node nodes[HOST_FS_NODES];
    struct fs_fd fds[HOST_FS_FDS];
    struct fs_dir dirs[HOST_FS_DIRS];
    struct kv_entry kv_store[HOST_KV_ENTRIES];

    struct ui_state ui_states[HOST_UI_STATES];
    int ui_state_count;
    struct ui_state *cur_ui;
    uint32_t route_stack[16];
    int route_depth;
    int pending_route;
    int has_pending_route;
    int route_fail_next;
    int32_t route_fail_code;
    int readdir_fail_after;
    int32_t readdir_fail_code;
    int dir_close_calls;
    const struct canopus_ui_entry_v1 *ui_entry;
    int ui_set_entry_calls;
    int ui_entry_clears;

    int launcher_calls;
    int launcher_visible;
    char launcher_label[64];
    char launcher_icon[96];
    uint32_t launcher_page_count;
    int32_t launcher_app_id;

    int connect_listen_calls;
    canopus_connect_callback_t connect_cb;
    void *connect_cookie;
    int remote_listening;
    struct sent_frame sent[HOST_SENT_FRAMES];
    int sent_count;

    int wake_active;
    int32_t wake_active_id;
    int32_t wake_next_id;
    int wake_acquires;
    int wake_releases;
    int wake_bad_releases;

    int haptic_ticks;
    uint32_t last_haptic_preset;

    int notify_count;
    char notify_title[96];
    char notify_body[96];

    struct post_item posts[HOST_POSTS];
    int post_count;

    int fd_open_count;
};

static struct test_host g_host;

static void copy_str(char *dst, size_t cap, const char *src)
{
    size_t n = 0u;
    if (cap == 0u) return;
    while (src && src[n] && n + 1u < cap) { dst[n] = src[n]; n++; }
    dst[n] = 0;
}

/* ---- in-memory FS ---------------------------------------------------- */

static int fs_find(const char *path)
{
    int i;
    for (i = 0; i < HOST_FS_NODES; i++)
        if (g_host.nodes[i].used && strcmp(g_host.nodes[i].path, path) == 0) return i;
    return -1;
}

static int fs_parent_ok(const char *path)
{
    const char *slash = strrchr(path, '/');
    char parent[256];
    int idx;
    if (!slash) return 1;
    if (slash == path) return 0;
    {
        size_t n = (size_t)(slash - path);
        if (n >= sizeof(parent)) return 0;
        memcpy(parent, path, n);
        parent[n] = 0;
    }
    idx = fs_find(parent);
    return idx >= 0 && g_host.nodes[idx].is_dir;
}

static int fs_direct_child(const char *parent, const char *path)
{
    size_t n = strlen(parent);
    const char *rest;
    if (strncmp(path, parent, n) != 0 || path[n] != '/') return 0;
    rest = path + n + 1u;
    return rest[0] != 0 && strchr(rest, '/') == NULL;
}

static int fs_node_has_children(int idx)
{
    int i;
    const char *parent = g_host.nodes[idx].path;
    for (i = 0; i < HOST_FS_NODES; i++) {
        if (i == idx || !g_host.nodes[i].used) continue;
        if (fs_direct_child(parent, g_host.nodes[i].path)) return 1;
    }
    return 0;
}

static int fs_alloc_node(const char *path, int is_dir)
{
    int i;
    for (i = 0; i < HOST_FS_NODES; i++) {
        if (!g_host.nodes[i].used) {
            struct fs_node *node = &g_host.nodes[i];
            memset(node, 0, sizeof(*node));
            node->used = 1;
            node->is_dir = is_dir;
            copy_str(node->path, sizeof(node->path), path);
            return i;
        }
    }
    return -1;
}

static void fs_free_node(int idx)
{
    if (idx < 0 || idx >= HOST_FS_NODES) return;
    free(g_host.nodes[idx].data);
    memset(&g_host.nodes[idx], 0, sizeof(g_host.nodes[idx]));
}

static int32_t fs_open(const struct canopus_context_v1 *ctx, const char *path, uint32_t flags)
{
    int node, fd;
    (void)ctx;
    if (!path || !path[0]) return CANOPUS_SVC_ERR_ARGUMENT;
    node = fs_find(path);
    if ((flags & (CANOPUS_FS_WRITE | CANOPUS_FS_CREATE | CANOPUS_FS_TRUNC)) != 0u) {
        if (node >= 0 && g_host.nodes[node].is_dir) return -21;
        if (node < 0) {
            if ((flags & CANOPUS_FS_CREATE) == 0u) return -2;
            if (!fs_parent_ok(path)) return -2;
            node = fs_alloc_node(path, 0);
            if (node < 0) return CANOPUS_SVC_ERR_NOMEM;
        }
        if ((flags & CANOPUS_FS_TRUNC) != 0u) g_host.nodes[node].len = 0u;
    } else {
        if (node < 0) return -2;
        if (g_host.nodes[node].is_dir) return -21;
    }
    for (fd = 0; fd < HOST_FS_FDS; fd++) {
        if (!g_host.fds[fd].used) {
            g_host.fds[fd].used = 1;
            g_host.fds[fd].node = node;
            g_host.fds[fd].pos = 0;
            g_host.fds[fd].flags = flags;
            g_host.fd_open_count++;
            return fd;
        }
    }
    return CANOPUS_SVC_ERR_NOMEM;
}

static int32_t fs_read(const struct canopus_context_v1 *ctx, int32_t fd, void *buffer, uint32_t size)
{
    struct fs_fd *f;
    struct fs_node *node;
    int64_t avail;
    uint32_t n;
    (void)ctx;
    if (fd < 0 || fd >= HOST_FS_FDS || !g_host.fds[fd].used || !buffer) return CANOPUS_SVC_ERR_ARGUMENT;
    f = &g_host.fds[fd];
    node = &g_host.nodes[f->node];
    if (f->pos < 0 || (uint64_t)f->pos > node->len) return 0;
    avail = (int64_t)node->len - f->pos;
    n = size;
    if ((int64_t)n > avail) n = (uint32_t)avail;
    if (n) memcpy(buffer, node->data + f->pos, n);
    f->pos += n;
    return (int32_t)n;
}

static int32_t fs_write(const struct canopus_context_v1 *ctx, int32_t fd, const void *buffer, uint32_t size)
{
    struct fs_fd *f;
    struct fs_node *node;
    size_t need;
    (void)ctx;
    if (fd < 0 || fd >= HOST_FS_FDS || !g_host.fds[fd].used || (size && !buffer)) return CANOPUS_SVC_ERR_ARGUMENT;
    f = &g_host.fds[fd];
    node = &g_host.nodes[f->node];
    if (f->pos < 0) return CANOPUS_SVC_ERR_ARGUMENT;
    need = (size_t)f->pos + size;
    if (need > node->cap) {
        size_t cap = node->cap ? node->cap : 64u;
        uint8_t *grown;
        while (cap < need) cap *= 2u;
        grown = (uint8_t *)realloc(node->data, cap);
        if (!grown) return CANOPUS_SVC_ERR_NOMEM;
        node->data = grown;
        node->cap = cap;
    }
    if ((size_t)f->pos > node->len)
        memset(node->data + node->len, 0, (size_t)f->pos - node->len);
    if (size) memcpy(node->data + f->pos, buffer, size);
    f->pos += size;
    if ((size_t)f->pos > node->len) node->len = (size_t)f->pos;
    return (int32_t)size;
}

static int64_t fs_seek(const struct canopus_context_v1 *ctx, int32_t fd, int64_t offset, int32_t whence)
{
    struct fs_fd *f;
    int64_t base;
    (void)ctx;
    if (fd < 0 || fd >= HOST_FS_FDS || !g_host.fds[fd].used) return -1;
    f = &g_host.fds[fd];
    if (whence == CANOPUS_FS_SEEK_SET) base = 0;
    else if (whence == CANOPUS_FS_SEEK_CUR) base = f->pos;
    else if (whence == CANOPUS_FS_SEEK_END) base = (int64_t)g_host.nodes[f->node].len;
    else return -1;
    if (base + offset < 0) return -1;
    f->pos = base + offset;
    return f->pos;
}

static int64_t fs_tell(const struct canopus_context_v1 *ctx, int32_t fd)
{
    (void)ctx;
    if (fd < 0 || fd >= HOST_FS_FDS || !g_host.fds[fd].used) return -1;
    return g_host.fds[fd].pos;
}

static int64_t fs_size_fn(const struct canopus_context_v1 *ctx, int32_t fd)
{
    (void)ctx;
    if (fd < 0 || fd >= HOST_FS_FDS || !g_host.fds[fd].used) return -1;
    return (int64_t)g_host.nodes[g_host.fds[fd].node].len;
}

static int32_t fs_sync(const struct canopus_context_v1 *ctx, int32_t fd)
{
    (void)ctx;
    return (fd >= 0 && fd < HOST_FS_FDS && g_host.fds[fd].used) ? 0 : CANOPUS_SVC_ERR_ARGUMENT;
}

static int32_t fs_close(const struct canopus_context_v1 *ctx, int32_t fd)
{
    (void)ctx;
    if (fd < 0 || fd >= HOST_FS_FDS || !g_host.fds[fd].used) return CANOPUS_SVC_ERR_ARGUMENT;
    g_host.fds[fd].used = 0;
    g_host.fd_open_count--;
    return 0;
}

static int32_t fs_remove(const struct canopus_context_v1 *ctx, const char *path)
{
    int idx;
    (void)ctx;
    if (!path) return CANOPUS_SVC_ERR_ARGUMENT;
    idx = fs_find(path);
    if (idx < 0) return -2;
    if (g_host.nodes[idx].is_dir) return -21;
    fs_free_node(idx);
    return 0;
}

static int32_t fs_rename(const struct canopus_context_v1 *ctx, const char *old_path, const char *new_path)
{
    int src, dst, i;
    char old_prefix[258];
    size_t old_len;
    (void)ctx;
    if (!old_path || !new_path) return CANOPUS_SVC_ERR_ARGUMENT;
    src = fs_find(old_path);
    if (src < 0) return -2;
    if (!fs_parent_ok(new_path)) return -2;
    dst = fs_find(new_path);
    if (dst >= 0) {
        if (g_host.nodes[dst].is_dir) return -21;
        fs_free_node(dst);
    }
    old_len = strlen(old_path);
    memcpy(old_prefix, old_path, old_len + 1u);
    copy_str(g_host.nodes[src].path, sizeof(g_host.nodes[src].path), new_path);
    if (g_host.nodes[src].is_dir) {
        for (i = 0; i < HOST_FS_NODES; i++) {
            char updated[256];
            const char *tail;
            if (i == src || !g_host.nodes[i].used) continue;
            if (strncmp(g_host.nodes[i].path, old_prefix, old_len) != 0 ||
                g_host.nodes[i].path[old_len] != '/') continue;
            tail = g_host.nodes[i].path + old_len;
            if (strlen(new_path) + strlen(tail) + 1u > sizeof(updated)) continue;
            strcpy(updated, new_path);
            strcat(updated, tail);
            copy_str(g_host.nodes[i].path, sizeof(g_host.nodes[i].path), updated);
        }
    }
    return 0;
}

static int32_t fs_stat(const struct canopus_context_v1 *ctx, const char *path, struct canopus_fs_stat *out)
{
    int idx;
    (void)ctx;
    if (!path || !out) return CANOPUS_SVC_ERR_ARGUMENT;
    idx = fs_find(path);
    if (idx < 0) return -2;
    memset(out, 0, sizeof(*out));
    out->size = (uint32_t)g_host.nodes[idx].len;
    out->is_dir = (uint8_t)(g_host.nodes[idx].is_dir ? 1 : 0);
    out->mtime = 1u;
    return 0;
}

static int32_t fs_exists(const struct canopus_context_v1 *ctx, const char *path)
{
    (void)ctx;
    return path && fs_find(path) >= 0 ? 1 : 0;
}

static int32_t fs_mkdir(const struct canopus_context_v1 *ctx, const char *path)
{
    int idx;
    (void)ctx;
    if (!path || !path[0]) return CANOPUS_SVC_ERR_ARGUMENT;
    if (fs_find(path) >= 0) return CANOPUS_SVC_ERR_EXIST;
    if (!fs_parent_ok(path)) return -2;
    idx = fs_alloc_node(path, 1);
    return idx >= 0 ? 0 : CANOPUS_SVC_ERR_NOMEM;
}

static void *fs_opendir(const struct canopus_context_v1 *ctx, const char *path)
{
    int idx, d, i;
    (void)ctx;
    if (!path) return NULL;
    idx = fs_find(path);
    if (idx < 0 || !g_host.nodes[idx].is_dir) return NULL;
    for (d = 0; d < HOST_FS_DIRS; d++) {
        if (!g_host.dirs[d].used) {
            struct fs_dir *dir = &g_host.dirs[d];
            memset(dir, 0, sizeof(*dir));
            dir->used = 1;
            for (i = 0; i < HOST_FS_NODES; i++) {
                if (!g_host.nodes[i].used || i == idx) continue;
                if (fs_direct_child(path, g_host.nodes[i].path))
                    dir->children[dir->count++] = i;
            }
            return dir;
        }
    }
    return NULL;
}

static int32_t fs_readdir(const struct canopus_context_v1 *ctx, void *dirp, struct canopus_fs_dirent *out)
{
    struct fs_dir *dir = (struct fs_dir *)dirp;
    const char *name;
    (void)ctx;
    if (!dir || !out) return CANOPUS_SVC_ERR_ARGUMENT;
    if (!dir->used) return CANOPUS_SVC_ERR_ARGUMENT;
    if (g_host.readdir_fail_after == 0)
        return g_host.readdir_fail_code ? g_host.readdir_fail_code : CANOPUS_SVC_ERR_IO;
    if (g_host.readdir_fail_after > 0) g_host.readdir_fail_after--;
    if (dir->next >= dir->count) return 1; /* EOF, matching Canopus FS */
    memset(out, 0, sizeof(*out));
    name = strrchr(g_host.nodes[dir->children[dir->next]].path, '/');
    copy_str(out->name, sizeof(out->name), name ? name + 1 : g_host.nodes[dir->children[dir->next]].path);
    out->is_dir = (uint8_t)(g_host.nodes[dir->children[dir->next]].is_dir ? 1 : 0);
    dir->next++;
    return 0; /* entry written */
}

static int32_t fs_closedir(const struct canopus_context_v1 *ctx, void *dirp)
{
    struct fs_dir *dir = (struct fs_dir *)dirp;
    (void)ctx;
    if (!dir) return CANOPUS_SVC_ERR_ARGUMENT;
    if (dir->used) g_host.dir_close_calls++;
    dir->used = 0;
    return 0;
}

static int32_t fs_get_data_path(const struct canopus_context_v1 *ctx, char *buffer, uint32_t max_size)
{
    (void)ctx;
    if (!buffer || max_size == 0u) return CANOPUS_SVC_ERR_ARGUMENT;
    copy_str(buffer, max_size, "/data/mireader");
    return 0;
}

static int32_t fs_rmdir(const struct canopus_context_v1 *ctx, const char *path)
{
    int idx;
    (void)ctx;
    if (!path) return CANOPUS_SVC_ERR_ARGUMENT;
    idx = fs_find(path);
    if (idx < 0) return -2;
    if (!g_host.nodes[idx].is_dir) return -20;
    if (fs_node_has_children(idx)) return CANOPUS_SVC_ERR_NOTEMPTY;
    fs_free_node(idx);
    return 0;
}

/* ---- in-memory KV ---------------------------------------------------- */

static struct kv_entry *kv_find(const char *key)
{
    int i;
    for (i = 0; i < HOST_KV_ENTRIES; i++)
        if (g_host.kv_store[i].used && strcmp(g_host.kv_store[i].key, key) == 0)
            return &g_host.kv_store[i];
    return NULL;
}

static int32_t kv_get_int(const struct canopus_context_v1 *ctx, const char *key, int32_t def)
{
    struct kv_entry *e = kv_find(key);
    (void)ctx;
    return e ? (int32_t)strtol(e->val, NULL, 10) : def;
}

static int32_t kv_set_int(const struct canopus_context_v1 *ctx, const char *key, int32_t val)
{
    char buf[24];
    (void)ctx;
    snprintf(buf, sizeof(buf), "%ld", (long)val);
    return g_host.kv.set_string(&g_host.ctx, key, buf);
}

static int32_t kv_set_string(const struct canopus_context_v1 *ctx, const char *key, const char *val)
{
    struct kv_entry *e;
    int i;
    (void)ctx;
    if (!key || !val || strlen(key) >= 32u || strlen(val) >= 512u) return CANOPUS_SVC_ERR_ARGUMENT;
    e = kv_find(key);
    if (!e) {
        for (i = 0; i < HOST_KV_ENTRIES; i++)
            if (!g_host.kv_store[i].used) { e = &g_host.kv_store[i]; break; }
    }
    if (!e) return CANOPUS_SVC_ERR_NOMEM;
    e->used = 1;
    copy_str(e->key, sizeof(e->key), key);
    copy_str(e->val, sizeof(e->val), val);
    return 0;
}

static int32_t kv_get_string(const struct canopus_context_v1 *ctx, const char *key, char *buf, uint32_t cap)
{
    struct kv_entry *e = kv_find(key);
    (void)ctx;
    if (!e) return -2;
    if (!buf || cap == 0u) return CANOPUS_SVC_ERR_ARGUMENT;
    copy_str(buf, cap, e->val);
    return 0;
}

static int kv_get_bool(const struct canopus_context_v1 *ctx, const char *key, int def)
{
    struct kv_entry *e = kv_find(key);
    (void)ctx;
    return e ? (atoi(e->val) != 0) : def;
}

static int32_t kv_set_bool(const struct canopus_context_v1 *ctx, const char *key, int val)
{
    return kv_set_int(ctx, key, val ? 1 : 0);
}

static int32_t kv_remove(const struct canopus_context_v1 *ctx, const char *key)
{
    struct kv_entry *e = kv_find(key);
    (void)ctx;
    if (!e) return -2;
    e->used = 0;
    return 0;
}

static int32_t kv_clear(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    memset(g_host.kv_store, 0, sizeof(g_host.kv_store));
    return 0;
}
/* ---- native UI fixture (10 Pro 3.101.043 ABI 2) --------------------- */

static struct ui_state *ui_state_of(struct canopus_ui_context_v1 *ui)
{
    return (struct ui_state *)(void *)ui;
}

static struct fake_tree *tree_of(struct canopus_ui_tree_v1 *tree)
{
    return (struct fake_tree *)(void *)tree;
}

static uint32_t ui_capabilities(const struct canopus_ui_context_v1 *ui)
{
    (void)ui;
    return CANOPUS_UI_CAP_EXTENDED_COMPONENTS | CANOPUS_UI_CAP_STYLE |
           CANOPUS_UI_CAP_LAYOUT | CANOPUS_UI_CAP_VALUES |
           CANOPUS_UI_CAP_NAVIGATION_HEADER | CANOPUS_UI_CAP_IMAGE |
           CANOPUS_UI_CAP_PROGRESS | CANOPUS_UI_CAP_VISUAL |
           CANOPUS_UI_CAP_SCROLL | CANOPUS_UI_CAP_TRANSLATE |
           CANOPUS_UI_CAP_CAPTURE | CANOPUS_UI_CAP_POINTER_EVENTS |
           CANOPUS_UI_CAP_IMAGE_FIT_CONTAIN | CANOPUS_UI_CAP_IMAGE_FIT_COVER |
           CANOPUS_UI_CAP_IMAGE_FIT_STRETCH | CANOPUS_UI_CAP_VIRTUAL_CONTENT |
           CANOPUS_UI_CAP_FONT;
}

static void copy_prop(char *dst, size_t cap, const char *src, uint32_t len)
{
    size_t n = len;
    if (!src || cap == 0u) { if (cap) dst[0] = 0; return; }
    if (n >= cap) n = cap - 1u;
    memcpy(dst, src, n);
    dst[n] = 0;
}

static int32_t ui_tree_begin(struct canopus_ui_context_v1 *ui, struct canopus_ui_tree_v1 **out)
{
    struct ui_state *s;
    if (!ui || !out) return CANOPUS_UI_ERR_ARGUMENT;
    s = ui_state_of(ui);
    if (s->tree.building) return CANOPUS_UI_ERR_STATE;
    memset(&s->staging, 0, sizeof(s->staging));
    s->tree.owner = s;
    s->tree.building = 1;
    s->tree.ended = 0;
    s->tree.depth = 0u;
    s->tree.string_used = 0u;
    *out = &s->tree.pub;
    return 0;
}

static int tree_ready(struct canopus_ui_tree_v1 *tree)
{
    struct fake_tree *t = tree_of(tree);
    return t && t->building && t->owner;
}

static int snap_key_exists(const struct ui_snapshot *st, uint32_t key)
{
    int i;
    for (i = 0; i < st->node_count; i++) if (st->nodes[i].key == key) return 1;
    return 0;
}

static int32_t snap_copy_string(struct ui_snapshot *st, const char *src, uint32_t len, char *dst, size_t cap)
{
    uint32_t need;
    if (len == 0u) { dst[0] = 0; return 0; }
    if (!src) return CANOPUS_UI_ERR_ARGUMENT;
    need = len + 1u;
    if (need > CANOPUS_UI_STRING_CAPACITY - st->string_used) return CANOPUS_UI_ERR_CAPACITY;
    st->string_used = (uint16_t)(st->string_used + need);
    copy_prop(dst, cap, src, len);
    return 0;
}

static int ui_is_row_type(uint32_t type)
{
    return type == CANOPUS_UI_NODE_STATUS_ROW || type == CANOPUS_UI_NODE_BUTTON ||
           type == CANOPUS_UI_NODE_ACTION_ROW || type == CANOPUS_UI_NODE_SWITCH_ROW ||
           type == CANOPUS_UI_NODE_CHECKBOX || type == CANOPUS_UI_NODE_RADIO_ROW;
}
static int ui_is_label_type(uint32_t type)
{
    return type == CANOPUS_UI_NODE_TEXT || type == CANOPUS_UI_NODE_RICH_TEXT;
}
static int ui_is_scroll_type(uint32_t type)
{
    return type == CANOPUS_UI_NODE_NAVIGATION_PAGE || type == CANOPUS_UI_NODE_LIST ||
           type == CANOPUS_UI_NODE_SCROLL;
}
static int ui_type_supported(uint32_t type)
{
    return type == CANOPUS_UI_NODE_NAVIGATION_PAGE || type == CANOPUS_UI_NODE_SECTION ||
           ui_is_label_type(type) || ui_is_row_type(type) ||
           type == CANOPUS_UI_NODE_LIST || type == CANOPUS_UI_NODE_SCROLL ||
           type == CANOPUS_UI_NODE_DIALOG || type == CANOPUS_UI_NODE_IMAGE ||
           type == CANOPUS_UI_NODE_ICON || type == CANOPUS_UI_NODE_PROGRESS ||
           type == CANOPUS_UI_NODE_DIVIDER || type == CANOPUS_UI_NODE_SPACER ||
           type == CANOPUS_UI_NODE_NAVIGATION_HEADER;
}

static int32_t append_node(struct canopus_ui_tree_v1 *tree, uint32_t key, uint32_t type,
                           const char *primary, uint32_t plen,
                           const char *secondary, uint32_t slen,
                           uint32_t event_id, uint32_t flags, int push_container)
{
    struct fake_tree *t;
    struct ui_snapshot *st;
    struct cap_node *n;
    uint16_t mark;
    int32_t rc;
    uint32_t parent = 0u;
    if (!tree_ready(tree) || key == 0u) return CANOPUS_UI_ERR_ARGUMENT;
    t = tree_of(tree);
    st = &t->owner->staging;
    if (st->node_count >= (int)CANOPUS_UI_MAX_NODES) return CANOPUS_UI_ERR_CAPACITY;
    if (snap_key_exists(st, key)) return -4;
    if (type == CANOPUS_UI_NODE_NAVIGATION_PAGE) {
        if (st->node_count != 0 || t->depth != 0u) return CANOPUS_UI_ERR_STATE;
    } else if (t->depth == 0u) {
        return CANOPUS_UI_ERR_STATE;
    }
    if (push_container && t->depth >= CANOPUS_UI_MAX_DEPTH) return CANOPUS_UI_ERR_CAPACITY;
    if (t->depth > 0u) parent = t->parent_stack[t->depth - 1u];
    n = &st->nodes[st->node_count];
    memset(n, 0, sizeof(*n));
    n->key = key; n->type = type; n->parent = parent;
    n->event_id = event_id; n->flags = flags;
    n->layout = (struct canopus_ui_layout_v1)CANOPUS_UI_LAYOUT_DEFAULT;
    n->style = (struct canopus_ui_style_v1)CANOPUS_UI_STYLE_DEFAULT;
    n->visual = (struct canopus_ui_visual_v1)CANOPUS_UI_VISUAL_DEFAULT;
    mark = st->string_used;
    rc = snap_copy_string(st, primary, plen, n->primary, sizeof(n->primary));
    if (rc == 0) rc = snap_copy_string(st, secondary, slen, n->secondary, sizeof(n->secondary));
    if (rc != 0) { st->string_used = mark; return rc; }
    st->node_count++;
    if (push_container) t->parent_stack[t->depth++] = key;
    if (type == CANOPUS_UI_NODE_NAVIGATION_PAGE) {
        st->route_key = key;
        copy_prop(st->title, sizeof(st->title), primary, plen);
    }
    return 0;
}

static int32_t validate_snapshot(const struct ui_snapshot *st)
{
    int i;
    if (st->node_count <= 0 || st->node_count > (int)CANOPUS_UI_MAX_NODES) return CANOPUS_UI_ERR_STATE;
    if (st->nodes[0].type != CANOPUS_UI_NODE_NAVIGATION_PAGE) return CANOPUS_UI_ERR_STATE;
    for (i = 0; i < st->node_count; i++) {
        const struct cap_node *n = &st->nodes[i];
        const struct canopus_ui_layout_v1 *l = &n->layout;
        const struct canopus_ui_visual_v1 *v = &n->visual;
        if (!ui_type_supported(n->type)) return CANOPUS_UI_ERR_UNSUPPORTED;
        if (n->type == CANOPUS_UI_NODE_IMAGE && (l->width <= 0 || l->height <= 0))
            return CANOPUS_UI_ERR_ARGUMENT;
        if (n->type == CANOPUS_UI_NODE_NAVIGATION_HEADER &&
            (v->flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT))
            return CANOPUS_UI_ERR_UNSUPPORTED;
        if (v->font_px != 0u && v->font_px != 24u && v->font_px != 28u &&
            !(ui_is_label_type(n->type) ||
              (n->type == CANOPUS_UI_NODE_SECTION && n->primary[0] != 0) ||
              n->type == CANOPUS_UI_NODE_CHECKBOX || n->type == CANOPUS_UI_NODE_RADIO_ROW))
            return CANOPUS_UI_ERR_UNSUPPORTED;
        if (ui_is_row_type(n->type) && n->type != CANOPUS_UI_NODE_CHECKBOX &&
            n->type != CANOPUS_UI_NODE_RADIO_ROW &&
            (l->padding_left || l->padding_right || l->padding_top || l->padding_bottom))
            return CANOPUS_UI_ERR_UNSUPPORTED;
        if (l->grow != 0u || l->shrink != 1u) return CANOPUS_UI_ERR_UNSUPPORTED;
        if ((v->flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT) != 0u &&
            !ui_is_scroll_type(n->type)) return CANOPUS_UI_ERR_ARGUMENT;
        if ((v->flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT) == 0u &&
            (v->content_height != 0u || v->scroll_y != 0)) return CANOPUS_UI_ERR_ARGUMENT;
        if (v->scroll_y < 0) return CANOPUS_UI_ERR_ARGUMENT;
        if (v->image_fit != CANOPUS_UI_IMAGE_FIT_NATIVE &&
            n->type != CANOPUS_UI_NODE_IMAGE) return CANOPUS_UI_ERR_ARGUMENT;
        if (n->style.background > CANOPUS_UI_COLOR_TRANSPARENT ||
            n->style.foreground > CANOPUS_UI_COLOR_TRANSPARENT ||
            n->style.corner_radius < -1 || n->style.border_width < -1)
            return CANOPUS_UI_ERR_ARGUMENT;
        /* 3.101.043 exposes radius/clip/opacity/colour through FW_UI_STYLE_SET
         * but not FW_UI_STYLE_BORDER_WIDTH/BORDER_COLOR; host_validate rejects
         * explicit border fields. */
        if (n->style.border_width >= 0 ||
            n->style.border_color != CANOPUS_UI_COLOR_INHERIT)
            return CANOPUS_UI_ERR_UNSUPPORTED;
    }
    return 0;
}

static void scan_committed_components(struct ui_snapshot *st)
{
    int i;
    int dialog_index = -1;
    int buttons = 0;
    st->progress_count = 0;
    st->image_count = 0;
    st->scroll_count = 0;
    st->dialog_count = 0;
    st->dialog_native = 0;
    st->dialog_button_count = 0;
    st->dialog_message[0] = 0;
    for (i = 0; i < st->node_count; i++) {
        const struct cap_node *n = &st->nodes[i];
        if (n->type == CANOPUS_UI_NODE_PROGRESS) {
            st->progress_count++;
            st->progress_value = n->value;
            st->progress_max = n->maximum;
        } else if (n->type == CANOPUS_UI_NODE_IMAGE && st->image_count++ == 0) {
            copy_str(st->image_path, sizeof(st->image_path), n->primary);
            st->image_fit = n->visual.image_fit;
            st->image_w = n->layout.width;
            st->image_h = n->layout.height;
        } else if (n->type == CANOPUS_UI_NODE_SCROLL && st->scroll_count++ == 0) {
            st->scroll_key = n->key;
            st->scroll_y = n->visual.scroll_y;
            st->content_height = n->visual.content_height;
            st->virtual_content = (n->visual.flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT) != 0u;
            if (st->node_count > 1) {
                int j;
                for (j = 0; j < st->node_count; j++)
                    if (st->nodes[j].type == CANOPUS_UI_NODE_TEXT) {
                        st->scroll_font_px = st->nodes[j].visual.font_px;
                        break;
                    }
            }
        } else if (n->type == CANOPUS_UI_NODE_DIALOG && dialog_index < 0) {
            dialog_index = i;
            st->dialog_count++;
        }
    }
    if (dialog_index >= 0) {
        for (i = dialog_index + 1; i < st->node_count; i++) {
            const struct cap_node *n = &st->nodes[i];
            if (n->type == CANOPUS_UI_NODE_TEXT && st->dialog_message[0] == 0) {
                copy_str(st->dialog_message, sizeof(st->dialog_message), n->primary);
                st->dialog_message_key = n->key;
            } else if ((n->type == CANOPUS_UI_NODE_BUTTON || n->type == CANOPUS_UI_NODE_ACTION_ROW) &&
                       buttons < 2) {
                copy_str(st->dialog_labels[buttons], sizeof(st->dialog_labels[0]), n->primary);
                st->dialog_events[buttons] = n->event_id;
                st->dialog_button_keys[buttons] = n->key;
                buttons++;
            }
        }
        st->dialog_button_count = buttons;
        st->dialog_native = st->dialog_message[0] != 0 && buttons == 2;
    }
}

static int32_t ui_tree_commit(struct canopus_ui_tree_v1 *tree)
{
    struct fake_tree *t;
    struct ui_state *s;
    int32_t rc;
    if (!tree) return CANOPUS_UI_ERR_ARGUMENT;
    t = tree_of(tree);
    s = t->owner;
    if (!t->building || !s || t->depth != 0u) return CANOPUS_UI_ERR_STATE;
    rc = validate_snapshot(&s->staging);
    if (rc != 0) return rc;
    s->staging.rendered = 1;
    scan_committed_components(&s->staging);
    s->committed = s->staging;
    s->generation++;
    s->commits++;
    t->building = 0;
    t->ended = 0;
    return 0;
}

static void ui_tree_abort(struct canopus_ui_tree_v1 *tree)
{
    struct fake_tree *t;
    if (!tree) return;
    t = tree_of(tree);
    t->building = 0;
    t->ended = 0;
    t->depth = 0u;
}

static int32_t ui_end(struct canopus_ui_tree_v1 *tree)
{
    struct fake_tree *t;
    if (!tree) return CANOPUS_UI_ERR_ARGUMENT;
    t = tree_of(tree);
    if (!t->building || t->depth == 0u) return CANOPUS_UI_ERR_STATE;
    t->depth--;
    t->ended = t->depth == 0u;
    return 0;
}

static int32_t ui_navigation_page(struct canopus_ui_tree_v1 *tree, uint32_t key,
                                  const struct canopus_ui_navigation_page_props_v1 *props)
{
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    return append_node(tree, key, CANOPUS_UI_NODE_NAVIGATION_PAGE,
                       props->title, props->title_len, NULL, 0u, 0u,
                       CANOPUS_UI_NODE_FLAG_VISIBLE, 1);
}

static int32_t stub_ui_section(struct canopus_ui_tree_v1 *tree, uint32_t key,
                               const struct canopus_ui_section_props_v1 *props)
{
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    return append_node(tree, key, CANOPUS_UI_NODE_SECTION,
                       props->title, props->title_len, NULL, 0u, 0u,
                       CANOPUS_UI_NODE_FLAG_VISIBLE, 1);
}

static int32_t stub_ui_text(struct canopus_ui_tree_v1 *tree, uint32_t key,
                            const struct canopus_ui_text_props_v1 *props)
{
    struct ui_state *s;
    struct ui_snapshot *st;
    int32_t rc;
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (props->style > CANOPUS_UI_TEXT_WARNING) return CANOPUS_UI_ERR_ARGUMENT;
    s = tree_of(tree)->owner;
    st = &s->staging;
    if (st->text_count >= HOST_CAP_TEXTS) return CANOPUS_UI_ERR_CAPACITY;
    rc = append_node(tree, key, CANOPUS_UI_NODE_TEXT, props->text, props->text_len,
                     NULL, 0u, 0u, CANOPUS_UI_NODE_FLAG_VISIBLE, 0);
    if (rc == 0) {
        st->nodes[st->node_count - 1].style.text_style = (uint16_t)props->style;
        copy_prop(st->texts[st->text_count], sizeof(st->texts[0]), props->text, props->text_len);
        st->text_count++;
    }
    return rc;
}

static int32_t ui_status_row(struct canopus_ui_tree_v1 *tree, uint32_t key,
                             const struct canopus_ui_status_row_props_v1 *props)
{
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    return append_node(tree, key, CANOPUS_UI_NODE_STATUS_ROW,
                       props->label, props->label_len, props->value, props->value_len,
                       0u, CANOPUS_UI_NODE_FLAG_VISIBLE, 0);
}

static int32_t stub_ui_button(struct canopus_ui_tree_v1 *tree, uint32_t key,
                              const struct canopus_ui_button_props_v1 *props)
{
    struct ui_state *s;
    struct ui_snapshot *st;
    struct cap_button *b;
    int32_t rc;
    uint32_t flags;
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (props->event_id == 0u) return CANOPUS_UI_ERR_ARGUMENT;
    s = tree_of(tree)->owner;
    st = &s->staging;
    if (st->button_count >= HOST_CAP_BUTTONS) return CANOPUS_UI_ERR_CAPACITY;
    flags = CANOPUS_UI_NODE_FLAG_VISIBLE | (props->enabled ? CANOPUS_UI_NODE_FLAG_ENABLED : 0u);
    rc = append_node(tree, key, CANOPUS_UI_NODE_BUTTON, props->label, props->label_len,
                     NULL, 0u, props->event_id, flags, 0);
    if (rc == 0) {
        b = &st->buttons[st->button_count++];
        copy_prop(b->label, sizeof(b->label), props->label, props->label_len);
        b->event_id = props->event_id;
        b->enabled = props->enabled != 0u;
    }
    return rc;
}

static int32_t ui_action_row(struct canopus_ui_tree_v1 *tree, uint32_t key,
                             const struct canopus_ui_action_row_props_v1 *props)
{
    struct ui_state *s;
    struct ui_snapshot *st;
    struct cap_action *a;
    int32_t rc;
    uint32_t flags;
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (props->enabled && props->event_id == 0u) return CANOPUS_UI_ERR_ARGUMENT;
    s = tree_of(tree)->owner;
    st = &s->staging;
    if (st->action_count >= HOST_CAP_ACTIONS) return CANOPUS_UI_ERR_CAPACITY;
    flags = CANOPUS_UI_NODE_FLAG_VISIBLE | (props->enabled ? CANOPUS_UI_NODE_FLAG_ENABLED : 0u);
    rc = append_node(tree, key, CANOPUS_UI_NODE_ACTION_ROW, props->label, props->label_len,
                     props->detail, props->detail_len, props->event_id, flags, 0);
    if (rc == 0) {
        a = &st->actions[st->action_count++];
        copy_prop(a->label, sizeof(a->label), props->label, props->label_len);
        copy_prop(a->detail, sizeof(a->detail), props->detail, props->detail_len);
        a->event_id = props->event_id;
        a->enabled = props->enabled != 0u;
    }
    return rc;
}

static int32_t ui_switch_row(struct canopus_ui_tree_v1 *tree, uint32_t key,
                             const struct canopus_ui_switch_row_props_v1 *props)
{
    struct ui_state *s;
    struct ui_snapshot *st;
    struct cap_switch *sw;
    int32_t rc;
    uint32_t flags;
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (props->event_id == 0u) return CANOPUS_UI_ERR_ARGUMENT;
    s = tree_of(tree)->owner;
    st = &s->staging;
    if (st->switch_count >= HOST_CAP_SWITCHES) return CANOPUS_UI_ERR_CAPACITY;
    flags = CANOPUS_UI_NODE_FLAG_VISIBLE | (props->enabled ? CANOPUS_UI_NODE_FLAG_ENABLED : 0u) |
            (props->checked ? CANOPUS_UI_NODE_FLAG_CHECKED : 0u);
    rc = append_node(tree, key, CANOPUS_UI_NODE_SWITCH_ROW, props->label, props->label_len,
                     props->detail, props->detail_len, props->event_id, flags, 0);
    if (rc == 0) {
        sw = &st->switches[st->switch_count++];
        copy_prop(sw->label, sizeof(sw->label), props->label, props->label_len);
        copy_prop(sw->detail, sizeof(sw->detail), props->detail, props->detail_len);
        sw->event_id = props->event_id;
        sw->checked = props->checked != 0u;
    }
    return rc;
}

static int32_t ui_navigation_header(struct canopus_ui_tree_v1 *tree, uint32_t key,
                                    const struct canopus_ui_navigation_header_props_v1 *props)
{
    struct ui_state *s;
    uint32_t flags;
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    s = tree_of(tree)->owner;
    if (!(ui_capabilities(&s->pub) & CANOPUS_UI_CAP_NAVIGATION_HEADER))
        return CANOPUS_UI_ERR_UNSUPPORTED;
    if (props->show_back && props->back_event_id == 0u) return CANOPUS_UI_ERR_ARGUMENT;
    flags = CANOPUS_UI_NODE_FLAG_VISIBLE;
    if (props->show_back) flags |= CANOPUS_UI_NODE_FLAG_HEADER_BACK;
    if (props->centered) flags |= CANOPUS_UI_NODE_FLAG_HEADER_CENTERED;
    if (props->elevated) flags |= CANOPUS_UI_NODE_FLAG_HEADER_ELEVATED;
    return append_node(tree, key, CANOPUS_UI_NODE_NAVIGATION_HEADER,
                       props->title, props->title_len, props->subtitle, props->subtitle_len,
                       props->back_event_id, flags, 1);
}

static int32_t ui_component(struct canopus_ui_tree_v1 *tree, uint32_t key, uint16_t type,
                            const struct canopus_ui_component_props_v1 *props)
{
    struct ui_state *s;
    uint32_t caps;
    int push;
    if (!tree || !props || props->struct_size != sizeof(*props) || !tree_ready(tree))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (!ui_type_supported(type) || type < CANOPUS_UI_NODE_LIST || type == 11u || type == 17u)
        return CANOPUS_UI_ERR_ARGUMENT;
    s = tree_of(tree)->owner;
    caps = ui_capabilities(&s->pub);
    if (!(caps & CANOPUS_UI_CAP_EXTENDED_COMPONENTS) ||
        (type == CANOPUS_UI_NODE_NAVIGATION_HEADER && !(caps & CANOPUS_UI_CAP_NAVIGATION_HEADER)) ||
        (type == CANOPUS_UI_NODE_IMAGE && !(caps & CANOPUS_UI_CAP_IMAGE)) ||
        (type == CANOPUS_UI_NODE_PROGRESS && !(caps & CANOPUS_UI_CAP_PROGRESS)) ||
        ((props->value != 0 || props->minimum != 0 || props->maximum != 0 ||
          props->step != 0 || props->resource_id != 0u) && !(caps & CANOPUS_UI_CAP_VALUES)))
        return CANOPUS_UI_ERR_UNSUPPORTED;
    if ((type == CANOPUS_UI_NODE_CHECKBOX || type == CANOPUS_UI_NODE_RADIO_ROW) && props->event_id == 0u)
        return CANOPUS_UI_ERR_ARGUMENT;
    if (type == CANOPUS_UI_NODE_IMAGE && (props->resource_id == 0u || !props->primary || props->primary_len == 0u))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (type == CANOPUS_UI_NODE_PROGRESS &&
        (props->minimum >= props->maximum || props->value < props->minimum ||
         props->value > props->maximum || props->step < 0))
        return CANOPUS_UI_ERR_ARGUMENT;
    push = type == CANOPUS_UI_NODE_LIST || type == CANOPUS_UI_NODE_SCROLL ||
           type == CANOPUS_UI_NODE_DIALOG || type == CANOPUS_UI_NODE_NAVIGATION_HEADER;
    {
        int32_t rc = append_node(tree, key, type, props->primary, props->primary_len,
                                 props->secondary, props->secondary_len,
                                 props->event_id, props->flags, push);
        if (rc == 0) {
            struct cap_node *n = &s->staging.nodes[s->staging.node_count - 1];
            n->value = props->value;
            n->minimum = props->minimum;
            n->maximum = props->maximum;
            n->resource_id = props->resource_id;
        }
        return rc;
    }
}

static int find_staging_node(struct fake_tree *t, uint32_t key)
{
    int i;
    for (i = 0; i < t->owner->staging.node_count; i++)
        if (t->owner->staging.nodes[i].key == key) return i;
    return -1;
}

static int32_t ui_node_set_style(struct canopus_ui_tree_v1 *tree, uint32_t key,
                                 const struct canopus_ui_style_v1 *style)
{
    struct fake_tree *t;
    int idx;
    if (!tree || !style || !tree_ready(tree)) return CANOPUS_UI_ERR_ARGUMENT;
    if (style->variant > CANOPUS_UI_VARIANT_COMPACT || style->text_style > CANOPUS_UI_TEXT_WARNING ||
        style->foreground > CANOPUS_UI_COLOR_TRANSPARENT ||
        style->background > CANOPUS_UI_COLOR_TRANSPARENT ||
        style->accent > CANOPUS_UI_COLOR_TRANSPARENT ||
        style->border_color > CANOPUS_UI_COLOR_TRANSPARENT ||
        style->corner_radius < -1 || style->border_width < -1 || style->opacity > 1000u ||
        style->reserved != 0u)
        return CANOPUS_UI_ERR_ARGUMENT;
    t = tree_of(tree);
    idx = find_staging_node(t, key);
    if (idx < 0) return CANOPUS_UI_ERR_ARGUMENT;
    t->owner->staging.nodes[idx].style = *style;
    t->owner->staging.nodes[idx].style_set = 1;
    t->owner->staging.style_calls++;
    return 0;
}

static int32_t ui_node_set_layout(struct canopus_ui_tree_v1 *tree, uint32_t key,
                                  const struct canopus_ui_layout_v1 *layout)
{
    struct fake_tree *t;
    int idx;
    if (!tree || !layout || !tree_ready(tree)) return CANOPUS_UI_ERR_ARGUMENT;
    if (layout->width < -1 || layout->height < -1 || layout->min_width < -1 ||
        layout->min_height < -1 || layout->max_width < -1 || layout->max_height < -1 ||
        layout->gap < -1 || layout->axis > CANOPUS_UI_AXIS_HORIZONTAL ||
        layout->align > CANOPUS_UI_ALIGN_STRETCH ||
        layout->justify > CANOPUS_UI_JUSTIFY_SPACE_EVENLY ||
        layout->reserved[0] || layout->reserved[1] || layout->reserved[2])
        return CANOPUS_UI_ERR_ARGUMENT;
    t = tree_of(tree);
    idx = find_staging_node(t, key);
    if (idx < 0) return CANOPUS_UI_ERR_ARGUMENT;
    t->owner->staging.nodes[idx].layout = *layout;
    t->owner->staging.nodes[idx].layout_set = 1;
    t->owner->staging.layout_calls++;
    t->owner->staging.layout_key = key;
    t->owner->staging.layout_w = layout->width;
    t->owner->staging.layout_h = layout->height;
    return 0;
}

static int32_t ui_node_set_visual(struct canopus_ui_tree_v1 *tree, uint32_t key,
                                  const struct canopus_ui_visual_v1 *visual)
{
    struct fake_tree *t;
    struct cap_node *n;
    int idx;
    uint32_t known = CANOPUS_UI_VISUAL_FLAG_FOREGROUND_RGB |
        CANOPUS_UI_VISUAL_FLAG_BACKGROUND_RGB | CANOPUS_UI_VISUAL_FLAG_BORDER_RGB |
        CANOPUS_UI_VISUAL_FLAG_ABSOLUTE | CANOPUS_UI_VISUAL_FLAG_CLIP |
        CANOPUS_UI_VISUAL_FLAG_OPACITY | CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT;
    if (!tree || !visual || !tree_ready(tree)) return CANOPUS_UI_ERR_ARGUMENT;
    if ((visual->flags & ~known) != 0u || visual->foreground_rgb > 0xffffffu ||
        visual->background_rgb > 0xffffffu || visual->border_rgb > 0xffffffu ||
        visual->image_fit > CANOPUS_UI_IMAGE_FIT_STRETCH ||
        ((visual->flags & CANOPUS_UI_VISUAL_FLAG_ABSOLUTE) == 0u && (visual->x != 0 || visual->y != 0)) ||
        ((visual->flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT) == 0u &&
         (visual->content_height != 0u || visual->scroll_y != 0)) ||
        visual->content_height > 0x7fffffffu || visual->scroll_y < 0)
        return CANOPUS_UI_ERR_ARGUMENT;
    t = tree_of(tree);
    idx = find_staging_node(t, key);
    if (idx < 0) return CANOPUS_UI_ERR_ARGUMENT;
    n = &t->owner->staging.nodes[idx];
    if ((visual->flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT) != 0u && !ui_is_scroll_type(n->type))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (visual->image_fit != CANOPUS_UI_IMAGE_FIT_NATIVE && n->type != CANOPUS_UI_NODE_IMAGE)
        return CANOPUS_UI_ERR_ARGUMENT;
    n->visual = *visual;
    n->visual_set = 1;
    t->owner->staging.visual_calls++;
    return 0;
}

static int32_t ui_set_entry(const struct canopus_context_v1 *ctx,
                            const struct canopus_ui_entry_v1 *entry)
{
    (void)ctx;
    g_host.ui_set_entry_calls++;
    if (!entry) {
        g_host.ui_entry = NULL;
        g_host.ui_entry_clears++;
        return 0;
    }
    if (entry->struct_size != sizeof(*entry) ||
        entry->page_count > CANOPUS_UI_ENTRY_PAGES_MAX ||
        entry->on_open == 0 ||
        (entry->page_count > 1u && (entry->on_resume == 0 || entry->on_pause == 0)))
        return CANOPUS_UI_ERR_ARGUMENT;
    if (entry->label && strlen(entry->label) >= CANOPUS_UI_ENTRY_LABEL_MAX)
        return CANOPUS_UI_ERR_ARGUMENT;
    g_host.ui_entry = entry;
    return 0;
}

static int32_t ui_close_page(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    return g_host.cur_ui ? 0 : CANOPUS_UI_ERR_STATE;
}

static int32_t ui_route(const struct canopus_context_v1 *ctx, uint32_t route)
{
    (void)ctx;
    if (g_host.route_fail_next) {
        g_host.route_fail_next = 0;
        return g_host.route_fail_code;
    }
    if (!g_host.ui_entry || g_host.ui_entry->page_count == 0u)
        return CANOPUS_UI_ERR_UNSUPPORTED;
    if (route >= g_host.ui_entry->page_count) return CANOPUS_UI_ERR_ARGUMENT;
    if (g_host.has_pending_route) return CANOPUS_SVC_ERR_BUSY;
    g_host.pending_route = (int)route;
    g_host.has_pending_route = 1;
    return 0;
}

static int32_t ui_control(struct canopus_ui_context_v1 *ui, uint32_t generation,
                          uint32_t key, uint32_t operation, int32_t a, int32_t b, void *out)
{
    struct ui_state *s;
    int i;
    if (!ui) return CANOPUS_UI_ERR_ARGUMENT;
    s = ui_state_of(ui);
    if (!s->committed.rendered || generation != s->generation) return CANOPUS_UI_ERR_STALE;
    for (i = 0; i < s->committed.node_count; i++)
        if (s->committed.nodes[i].key == key) break;
    if (i >= s->committed.node_count) return CANOPUS_UI_ERR_STALE;
    if (operation == CANOPUS_UI_CONTROL_SCROLL_QUERY) {
        struct canopus_ui_scroll_metrics_v1 *m = (struct canopus_ui_scroll_metrics_v1 *)out;
        if (!m || a != 0 || b != 0) return CANOPUS_UI_ERR_ARGUMENT;
        m->y = s->committed.scroll_y;
        m->viewport_height = s->committed.nodes[i].layout.height;
        m->content_height = (int32_t)s->committed.content_height;
        return 0;
    }
    if (out) return CANOPUS_UI_ERR_ARGUMENT;
    if (operation == CANOPUS_UI_CONTROL_SCROLL_TO) {
        if (a < 0 || b != 0) return CANOPUS_UI_ERR_ARGUMENT;
        return 0;
    }
    if (operation == CANOPUS_UI_CONTROL_TRANSLATE ||
        operation == CANOPUS_UI_CONTROL_CAPTURE ||
        operation == CANOPUS_UI_CONTROL_RELEASE_CAPTURE)
        return 0;
    return CANOPUS_UI_ERR_UNSUPPORTED;
}

static int32_t stub_ui_post(const struct canopus_context_v1 *ctx,
                            canopus_ui_task_fn callback, void *user_data)
{
    if (!callback) return CANOPUS_SVC_ERR_ARGUMENT;
    if (g_host.post_count >= HOST_POSTS) return CANOPUS_SVC_ERR_NOMEM;
    g_host.posts[g_host.post_count].callback = callback;
    g_host.posts[g_host.post_count].user_data = user_data;
    g_host.posts[g_host.post_count].ctx = ctx;
    g_host.post_count++;
    return 0;
}

/* ---- Launcher / display / haptics / notify / connect ----------------- */

static int32_t launcher_register_app(const struct canopus_context_v1 *ctx,
                                     const struct canopus_app_entry_v1 *entry)
{
    (void)ctx;
    if (!entry || entry->struct_size != sizeof(*entry) || !entry->label)
        return CANOPUS_SVC_ERR_ARGUMENT;
    if (entry->page_count > 0u && entry->pages == 0) return CANOPUS_SVC_ERR_ARGUMENT;
    if (entry->label[0] == 0 || strlen(entry->label) >= 24u) return CANOPUS_SVC_ERR_ARGUMENT;
    if (entry->icon != 0 &&
        (entry->icon[0] != '/' || strlen(entry->icon) >= sizeof(g_host.launcher_icon)))
        return CANOPUS_SVC_ERR_ARGUMENT;
    if (entry->page_count == 0u && !g_host.ui_entry) return CANOPUS_SVC_ERR_STATE;
    if (entry->page_count == 0u && g_host.ui_entry && g_host.ui_entry->page_count == 0u)
        return CANOPUS_SVC_ERR_STATE;
    g_host.launcher_calls++;
    if (g_host.launcher_visible && strcmp(g_host.launcher_label, entry->label) == 0 &&
        strcmp(g_host.launcher_icon, entry->icon != 0 ? entry->icon : "") == 0 &&
        g_host.launcher_page_count == entry->page_count)
        return g_host.launcher_app_id;
    if (g_host.launcher_visible) return CANOPUS_SVC_ERR_BUSY;
    copy_str(g_host.launcher_label, sizeof(g_host.launcher_label), entry->label);
    copy_str(g_host.launcher_icon, sizeof(g_host.launcher_icon), entry->icon != 0 ? entry->icon : "");
    g_host.launcher_page_count = entry->page_count;
    g_host.launcher_visible = 1;
    g_host.launcher_app_id = 7;
    return g_host.launcher_app_id;
}

static uint32_t display_get_brightness(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    return 50u;
}

static int32_t display_set_brightness(const struct canopus_context_v1 *ctx, uint32_t percent)
{
    (void)ctx; (void)percent;
    return 0;
}

static int display_is_screen_on(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    return 1;
}

static int32_t display_wake_screen(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    return 0;
}

static int32_t display_acquire_wake_lock(const struct canopus_context_v1 *ctx, uint32_t flags)
{
    (void)ctx;
    if (flags != CANOPUS_WAKELOCK_SCREEN) return CANOPUS_SVC_ERR_ARGUMENT;
    g_host.wake_active++;
    g_host.wake_active_id = ++g_host.wake_next_id;
    g_host.wake_acquires++;
    return g_host.wake_active_id;
}

static int32_t display_release_wake_lock(const struct canopus_context_v1 *ctx, int32_t lock_id)
{
    (void)ctx;
    if (lock_id != g_host.wake_active_id || g_host.wake_active <= 0) {
        g_host.wake_bad_releases++;
        return CANOPUS_SVC_ERR_ARGUMENT;
    }
    g_host.wake_active--;
    g_host.wake_releases++;
    if (g_host.wake_active == 0) g_host.wake_active_id = 0;
    return 0;
}

static void display_get_resolution(const struct canopus_context_v1 *ctx, uint32_t *w, uint32_t *h)
{
    (void)ctx;
    if (w) *w = 336u;
    if (h) *h = 480u;
}

static int32_t haptics_vibrate(const struct canopus_context_v1 *ctx, uint32_t ms)
{
    (void)ctx; (void)ms;
    return 0;
}

static int32_t haptics_vibrate_pattern(const struct canopus_context_v1 *ctx,
                                       const uint16_t *pattern, uint32_t count)
{
    (void)ctx; (void)pattern; (void)count;
    return 0;
}

static int32_t haptics_vibrate_preset(const struct canopus_context_v1 *ctx, uint32_t preset)
{
    (void)ctx;
    g_host.haptic_ticks++;
    g_host.last_haptic_preset = preset;
    return 0;
}

static int32_t haptics_cancel(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    return 0;
}

static int32_t notify_post(const struct canopus_context_v1 *ctx, const char *title, const char *body)
{
    (void)ctx;
    g_host.notify_count++;
    copy_str(g_host.notify_title, sizeof(g_host.notify_title), title);
    copy_str(g_host.notify_body, sizeof(g_host.notify_body), body);
    return 0;
}

static int32_t notify_post_with_icon(const struct canopus_context_v1 *ctx, const char *title,
                                     const char *body, const char *icon, int vibrate)
{
    (void)icon; (void)vibrate;
    return notify_post(ctx, title, body);
}

static int32_t connect_send(const struct canopus_context_v1 *ctx, uint32_t kind,
                            const void *data, uint32_t len)
{
    (void)ctx;
    if (kind != CANOPUS_CONNECT_BINARY || (!data && len) || len > MR_PROTO_FRAME_MAX)
        return CANOPUS_SVC_ERR_ARGUMENT;
    if (g_host.sent_count >= HOST_SENT_FRAMES) return CANOPUS_SVC_ERR_NOMEM;
    g_host.sent[g_host.sent_count].len = len;
    if (len) memcpy(g_host.sent[g_host.sent_count].data, data, len);
    g_host.sent_count++;
    return (int32_t)len;
}

static int32_t connect_listen(const struct canopus_context_v1 *ctx,
                              canopus_connect_callback_t cb, void *user_data)
{
    (void)ctx;
    g_host.connect_listen_calls++;
    g_host.connect_cb = cb;
    g_host.connect_cookie = user_data;
    return 0;
}

static int connect_remote_listening(const struct canopus_context_v1 *ctx)
{
    (void)ctx;
    return g_host.remote_listening;
}

/* ---- host helpers ---------------------------------------------------- */

static void host_reset(void)
{
    int i;
    for (i = 0; i < HOST_FS_NODES; i++) free(g_host.nodes[i].data);
    memset(&g_host, 0, sizeof(g_host));

    g_host.fs.open = fs_open;
    g_host.fs.read = fs_read;
    g_host.fs.write = fs_write;
    g_host.fs.seek = fs_seek;
    g_host.fs.tell = fs_tell;
    g_host.fs.size = fs_size_fn;
    g_host.fs.sync = fs_sync;
    g_host.fs.close = fs_close;
    g_host.fs.remove = fs_remove;
    g_host.fs.rename = fs_rename;
    g_host.fs.stat = fs_stat;
    g_host.fs.exists = fs_exists;
    g_host.fs.mkdir = fs_mkdir;
    g_host.fs.opendir = fs_opendir;
    g_host.fs.readdir = fs_readdir;
    g_host.fs.closedir = fs_closedir;
    g_host.fs.get_data_path = fs_get_data_path;
    g_host.fs.rmdir = fs_rmdir;

    g_host.kv.get_int = kv_get_int;
    g_host.kv.set_int = kv_set_int;
    g_host.kv.get_string = kv_get_string;
    g_host.kv.set_string = kv_set_string;
    g_host.kv.get_bool = kv_get_bool;
    g_host.kv.set_bool = kv_set_bool;
    g_host.kv.remove = kv_remove;
    g_host.kv.clear = kv_clear;

    g_host.ui.capabilities = ui_capabilities;
    g_host.ui.tree_begin = ui_tree_begin;
    g_host.ui.tree_commit = ui_tree_commit;
    g_host.ui.tree_abort = ui_tree_abort;
    g_host.ui.end = ui_end;
    g_host.ui.navigation_page = ui_navigation_page;
    g_host.ui.section = stub_ui_section;
    g_host.ui.text = stub_ui_text;
    g_host.ui.status_row = ui_status_row;
    g_host.ui.button = stub_ui_button;
    g_host.ui.action_row = ui_action_row;
    g_host.ui.switch_row = ui_switch_row;
    g_host.ui.navigation_header = ui_navigation_header;
    g_host.ui.component = ui_component;
    g_host.ui.node_set_style = ui_node_set_style;
    g_host.ui.node_set_layout = ui_node_set_layout;
    g_host.ui.set_entry = ui_set_entry;
    g_host.ui.close_page = ui_close_page;
    g_host.ui.route = ui_route;
    g_host.ui.node_set_visual = ui_node_set_visual;
    g_host.ui.control = ui_control;
    g_host.ui.post = stub_ui_post;

    g_host.launcher.register_app = launcher_register_app;
    g_host.display.get_brightness = display_get_brightness;
    g_host.display.set_brightness = display_set_brightness;
    g_host.display.is_screen_on = display_is_screen_on;
    g_host.display.wake_screen = display_wake_screen;
    g_host.display.acquire_wake_lock = display_acquire_wake_lock;
    g_host.display.release_wake_lock = display_release_wake_lock;
    g_host.display.get_resolution = display_get_resolution;
    g_host.haptics.vibrate = haptics_vibrate;
    g_host.haptics.vibrate_pattern = haptics_vibrate_pattern;
    g_host.haptics.vibrate_preset = haptics_vibrate_preset;
    g_host.haptics.cancel = haptics_cancel;
    g_host.notify.post = notify_post;
    g_host.notify.post_with_icon = notify_post_with_icon;
    g_host.connect.send = connect_send;
    g_host.connect.listen = connect_listen;
    g_host.connect.remote_listening = connect_remote_listening;

    g_host.services.struct_size = (uint32_t)sizeof(g_host.services);
    g_host.services.group_version[CANOPUS_SVC_FS] = 2u;
    g_host.services.group_version[CANOPUS_SVC_KV] = 1u;
    g_host.services.group_version[CANOPUS_SVC_CONNECT] = 1u;
    g_host.services.group_version[CANOPUS_SVC_LAUNCHER] = 1u;
    g_host.services.group_version[CANOPUS_SVC_DISPLAY] = 1u;
    g_host.services.group_version[CANOPUS_SVC_HAPTICS] = 1u;
    g_host.services.group_version[CANOPUS_SVC_NOTIFY] = 1u;

    g_host.ctx.struct_size = (uint32_t)sizeof(g_host.ctx);
    g_host.ctx.abi = (CANOPUS_ABI_MAJOR << 16) | CANOPUS_ABI_MINOR;
    g_host.ctx.services = &g_host.services;
    g_host.ctx.target_id = CANOPUS_TARGET_ID;
    g_host.ctx.module_id = "mireader";
    g_host.ctx.fs = &g_host.fs;
    g_host.ctx.kv = &g_host.kv;
    g_host.ctx.ui = &g_host.ui;
    g_host.ctx.launcher = &g_host.launcher;
    g_host.ctx.connect = &g_host.connect;
    g_host.ctx.display = &g_host.display;
    g_host.ctx.haptics = &g_host.haptics;
    g_host.ctx.notify = &g_host.notify;
    g_host.wake_next_id = 1000;
    g_host.readdir_fail_after = -1;
}

static void host_ensure_dir(const char *path)
{
    char buf[256];
    size_t i, n;
    if (!path || !path[0]) return;
    n = strlen(path);
    for (i = 1u; i <= n; i++) {
        if (path[i] == '/' || path[i] == 0) {
            int rc;
            memcpy(buf, path, i);
            buf[i] = 0;
            if (fs_find(buf) >= 0) continue;
            rc = fs_mkdir(&g_host.ctx, buf);
            CHECK(rc == 0);
        }
    }
}

static void host_put_file(const char *path, const void *data, size_t len)
{
    char parent[256];
    const char *slash = strrchr(path, '/');
    int idx;
    if (slash) {
        size_t n = (size_t)(slash - path);
        CHECK(n < sizeof(parent));
        memcpy(parent, path, n);
        parent[n] = 0;
        host_ensure_dir(parent);
    }
    idx = fs_find(path);
    if (idx >= 0) fs_free_node(idx);
    idx = fs_alloc_node(path, 0);
    CHECK(idx >= 0);
    if (len) {
        g_host.nodes[idx].data = (uint8_t *)malloc(len);
        CHECK(g_host.nodes[idx].data != NULL);
        memcpy(g_host.nodes[idx].data, data, len);
        g_host.nodes[idx].len = len;
        g_host.nodes[idx].cap = len;
    }
}

static void host_put_str(const char *path, const char *text)
{
    host_put_file(path, text, strlen(text));
}

static int host_file_is(const char *path, const void *data, size_t len)
{
    int idx = fs_find(path);
    if (idx < 0 || g_host.nodes[idx].is_dir || g_host.nodes[idx].len != len) return 0;
    if (len && memcmp(g_host.nodes[idx].data, data, len) != 0) return 0;
    return 1;
}

static void host_activate(void)
{
    CHECK(s_descriptor.abi_major == CANOPUS_ABI_MAJOR);
    CHECK(s_descriptor.abi_minor == CANOPUS_ABI_MINOR);
    CHECK(memcmp(s_descriptor.module_id, "mireader", 9u) == 0);
    CHECK(strcmp((const char *)s_descriptor.target_id, CANOPUS_TARGET_ID) == 0);
    CHECK(s_descriptor.publish_native_app_stage != 0);
    CHECK(s_descriptor.prepare(&g_host.ctx) == 0);
    CHECK(s_descriptor.activate(&g_host.ctx) == 0);
}

static void host_publish(void)
{
    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 1u) == 0);
    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 2u) == 0);
    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 2u) == 0);
}

static void host_open_app(void)
{
    struct ui_state *s;
    int32_t rc;
    CHECK(g_host.ui_entry != 0);
    CHECK(g_host.ui_state_count < HOST_UI_STATES);
    s = &g_host.ui_states[g_host.ui_state_count++];
    memset(s, 0, sizeof(*s));
    s->id = (uint32_t)g_host.ui_state_count;
    s->pub.context_id = s->id;
    s->pub.active = 1;
    g_host.cur_ui = s;
    g_host.route_stack[0] = R_HOME;
    g_host.route_depth = 1;
    rc = g_host.ui_entry->on_open(&g_host.ctx, &s->pub, g_host.ui_entry->user_data);
    CHECK(rc == 0);
    CHECK(s->committed.rendered);
    CHECK(s->committed.route_key == 100u + (uint32_t)R_HOME * 100u);
}

static void host_complete_route(void)
{
    struct ui_state *s;
    int target, old_route;
    int32_t rc;
    CHECK(g_host.has_pending_route);
    CHECK(g_host.ui_entry != 0);
    target = g_host.pending_route;
    g_host.has_pending_route = 0;
    old_route = (int)g_host.route_stack[g_host.route_depth - 1];
    if (g_host.ui_entry->on_pause)
        g_host.ui_entry->on_pause(&g_host.ctx, (uint32_t)old_route, g_host.ui_entry->user_data);
    if (g_host.route_depth >= 2 && g_host.route_stack[g_host.route_depth - 2] == (uint32_t)target) {
        g_host.route_depth--;
    } else {
        CHECK(g_host.route_depth < 16);
        g_host.route_stack[g_host.route_depth++] = (uint32_t)target;
    }
    CHECK(g_host.ui_state_count < HOST_UI_STATES);
    s = &g_host.ui_states[g_host.ui_state_count++];
    memset(s, 0, sizeof(*s));
    s->id = (uint32_t)g_host.ui_state_count;
    s->pub.context_id = s->id;
    s->pub.active = 1;
    g_host.cur_ui = s;
    rc = g_host.ui_entry->on_resume(&g_host.ctx, &s->pub, (uint32_t)target,
                                    g_host.ui_entry->user_data);
    CHECK(rc == 0);
    CHECK(s->committed.rendered);
    CHECK(s->committed.route_key == 100u + (uint32_t)target * 100u);
}

static int32_t host_event_on(struct ui_state *s, uint32_t event_id, uint32_t type)
{
    struct canopus_ui_event_v1 ev;
    CHECK(g_host.ui_entry != 0);
    CHECK(s != NULL);
    memset(&ev, 0, sizeof(ev));
    ev.struct_size = (uint32_t)sizeof(ev);
    ev.generation = s->generation;
    ev.event_id = event_id;
    ev.type = type;
    return g_host.ui_entry->on_event(&g_host.ctx, &s->pub, &ev, g_host.ui_entry->user_data);
}

static void host_event(uint32_t event_id, uint32_t type)
{
    CHECK(g_host.cur_ui != NULL);
    CHECK(host_event_on(g_host.cur_ui, event_id, type) == 0);
    CHECK(g_host.cur_ui->committed.rendered);
}

static void host_scroll(uint32_t key, int32_t y)
{
    struct canopus_ui_event_v1 ev;
    CHECK(g_host.cur_ui != NULL && g_host.ui_entry != NULL);
    memset(&ev, 0, sizeof(ev));
    ev.struct_size = (uint32_t)sizeof(ev);
    ev.generation = g_host.cur_ui->generation;
    ev.key = key;
    ev.event_id = 0u;
    ev.type = CANOPUS_UI_EVENT_SCROLL;
    ev.scroll_y = y;
    ev.viewport_height = 256;
    ev.content_height = (int32_t)g_host.cur_ui->committed.content_height;
    CHECK(g_host.ui_entry->on_event(&g_host.ctx, &g_host.cur_ui->pub, &ev,
                                    g_host.ui_entry->user_data) == 0);
    CHECK(g_host.cur_ui->committed.rendered);
}

static void host_dialog_press(int index)
{
    CHECK(g_host.cur_ui != NULL);
    CHECK(index >= 0 && index < g_host.cur_ui->committed.dialog_button_count);
    host_event(g_host.cur_ui->committed.dialog_events[index], CANOPUS_UI_EVENT_ACTIVATE);
}

static int32_t host_back_on(struct ui_state *s)
{
    CHECK(g_host.ui_entry != 0);
    return g_host.ui_entry->on_back(&g_host.ctx, &s->pub, g_host.ui_entry->user_data);
}

static void host_native_pop(void)
{
    struct ui_state *s;
    uint32_t old_route, target;
    int32_t rc;
    CHECK(!g_host.has_pending_route && g_host.route_depth > 1);
    old_route = g_host.route_stack[g_host.route_depth - 1];
    g_host.route_depth--;
    target = g_host.route_stack[g_host.route_depth - 1];
    if (g_host.ui_entry->on_pause)
        g_host.ui_entry->on_pause(&g_host.ctx, old_route, g_host.ui_entry->user_data);
    CHECK(g_host.ui_state_count < HOST_UI_STATES);
    s = &g_host.ui_states[g_host.ui_state_count++];
    memset(s, 0, sizeof(*s));
    s->id = (uint32_t)g_host.ui_state_count;
    s->pub.context_id = s->id;
    s->pub.active = 1;
    g_host.cur_ui = s;
    rc = g_host.ui_entry->on_resume(&g_host.ctx, &s->pub, target,
                                    g_host.ui_entry->user_data);
    CHECK(rc == 0 && s->committed.rendered);
}

static int32_t host_back(void)
{
    int32_t rc;
    CHECK(g_host.cur_ui != NULL);
    rc = host_back_on(g_host.cur_ui);
    /* The real firmware owns the pop and its stock exit animation whenever
     * the module leaves back unhandled. Model that separately from ui.route. */
    if (rc != 0 && g_host.route_depth > 1) host_native_pop();
    return rc;
}

static int32_t host_run_posts(void)
{
    int ran = 0;
    while (g_host.post_count > 0) {
        struct post_item item = g_host.posts[0];
        int i;
        for (i = 1; i < g_host.post_count; i++) g_host.posts[i - 1] = g_host.posts[i];
        g_host.post_count--;
        item.callback(item.ctx, item.user_data);
        ran++;
    }
    return ran;
}

static void host_deliver_connect(const uint8_t *data, uint32_t len)
{
    CHECK(g_host.connect_cb != 0);
    g_host.connect_cb(&g_host.ctx, CANOPUS_CONNECT_BINARY, data, len, g_host.connect_cookie);
}

static int host_sent_decode(int index, struct mr_proto_frame *out)
{
    CHECK(index >= 0 && index < g_host.sent_count);
    return mr_proto_decode(g_host.sent[index].data, g_host.sent[index].len, out) == 0;
}

/* ---- snapshot inspection helpers ------------------------------------- */

static const struct cap_action *snap_find_action(const struct ui_snapshot *snap, const char *label)
{
    int i;
    for (i = 0; i < snap->action_count; i++)
        if (strcmp(snap->actions[i].label, label) == 0) return &snap->actions[i];
    return NULL;
}

static const struct cap_button *snap_find_button(const struct ui_snapshot *snap, const char *label)
{
    int i;
    for (i = 0; i < snap->button_count; i++)
        if (strcmp(snap->buttons[i].label, label) == 0) return &snap->buttons[i];
    return NULL;
}

static const struct cap_switch *snap_find_switch(const struct ui_snapshot *snap, const char *label)
{
    int i;
    for (i = 0; i < snap->switch_count; i++)
        if (strcmp(snap->switches[i].label, label) == 0) return &snap->switches[i];
    return NULL;
}

static int snap_has_text(const struct ui_snapshot *snap, const char *needle)
{
    int i;
    for (i = 0; i < snap->text_count; i++)
        if (strstr(snap->texts[i], needle) != NULL) return 1;
    return 0;
}

static const struct cap_node *snap_find_node(const struct ui_snapshot *snap, uint32_t key)
{
    int i;
    for (i = 0; i < snap->node_count; i++)
        if (snap->nodes[i].key == key) return &snap->nodes[i];
    return NULL;
}

static const struct cap_node *snap_find_type(const struct ui_snapshot *snap, uint32_t type)
{
    int i;
    for (i = 0; i < snap->node_count; i++)
        if (snap->nodes[i].type == type) return &snap->nodes[i];
    return NULL;
}

static int snap_has_absolute_row(const struct ui_snapshot *snap, uint32_t key)
{
    const struct cap_node *n = snap_find_node(snap, key);
    return n && n->type == CANOPUS_UI_NODE_ACTION_ROW &&
           (n->visual.flags & CANOPUS_UI_VISUAL_FLAG_ABSOLUTE) != 0u;
}

static int make_frame(uint8_t type, uint32_t session, uint32_t offset,
                      const void *payload, uint16_t payload_len,
                      uint8_t *out, uint32_t out_cap)
{
    int32_t n = mr_proto_encode(type, 0u, session, offset, payload, payload_len, out, out_cap);
    CHECK(n > 0);
    return (int)n;
}

/* ---- publication / lifecycle ----------------------------------------- */

static void test_publication(void)
{
    const struct canopus_ui_entry_v1 *entry;
    host_reset();
    CHECK(s_descriptor.struct_size == sizeof(s_descriptor));
    CHECK((s_descriptor.flags & CANOPUS_FLAG_HAS_NATIVE_APP) != 0u);
    CHECK((s_descriptor.flags & CANOPUS_FLAG_REGISTERS_LAUNCHER_ENTRY) != 0u);
    CHECK((s_descriptor.flags & CANOPUS_FLAG_REQUIRES_UI_DISPATCHER) != 0u);
    CHECK((s_descriptor.flags & CANOPUS_FLAG_APP_UNREGISTER_REBOOT_REQUIRED) != 0u);
    CHECK(strcmp((const char *)s_descriptor.module_version, "1.1.0") == 0);
    CHECK(strcmp((const char *)s_descriptor.build_id, "native-txt-reader") == 0);
    CHECK(strcmp((const char *)s_descriptor.target_id, "xiaomi-band-10-pro-3.101.043") == 0);
    CHECK(s_descriptor.prepare != 0 && s_descriptor.activate != 0);
    CHECK(s_descriptor.deactivate != 0 && s_descriptor.stop == s_descriptor.deactivate);
    CHECK(s_descriptor.publish_native_app == 0);
    CHECK(s_descriptor.publish_native_app_stage != 0);

    host_activate();
    CHECK(g_host.connect_listen_calls == 1 && g_host.connect_cb != 0);

    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 0u) == CANOPUS_SVC_ERR_ARGUMENT);
    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 3u) == CANOPUS_SVC_ERR_ARGUMENT);
    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 2u) == CANOPUS_SVC_ERR_STATE);
    CHECK(g_host.launcher_calls == 0);

    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 1u) == 0);
    entry = g_host.ui_entry;
    CHECK(entry != 0 && entry == &s_entry);
    CHECK(entry->page_count == MR_PAGE_COUNT);
    CHECK(entry->page_count == 6u && entry->page_count <= CANOPUS_UI_ENTRY_PAGES_MAX);
    CHECK(entry->on_open != 0 && entry->on_event != 0 && entry->on_back != 0 &&
          entry->on_close != 0 && entry->on_resume != 0 && entry->on_pause != 0);
    CHECK(strcmp(entry->label, "墨阅") == 0);
    CHECK(g_host.ui_set_entry_calls == 1);
    CHECK(g_host.launcher_calls == 0 && !g_host.launcher_visible);

    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 1u) == 0);
    CHECK(g_host.ui_set_entry_calls == 2);
    CHECK(g_host.ui_entry == entry && g_host.launcher_calls == 0);

    g_host.services.group_version[CANOPUS_SVC_LAUNCHER] = 0u;
    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 2u) == CANOPUS_SVC_ERR_UNSUPPORTED);
    CHECK(g_host.launcher_calls == 0);
    g_host.services.group_version[CANOPUS_SVC_LAUNCHER] = 1u;

    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 2u) == 0);
    CHECK(g_host.launcher_calls == 1);
    CHECK(g_host.launcher_visible);
    CHECK(strcmp(g_host.launcher_label, "墨阅") == 0);
    CHECK(strcmp(g_host.launcher_icon, "/data/canopus/m.mireader/mireader_icon.bin") == 0);
    CHECK(g_host.launcher_page_count == 0u);
    CHECK(g_host.launcher_app_id == 7);

    CHECK(s_descriptor.publish_native_app_stage(&g_host.ctx, 2u) == 0);
    CHECK(g_host.launcher_calls == 1);

    CHECK(s_descriptor.deactivate(&g_host.ctx) == 0);
    CHECK(g_host.ui_entry == 0 && g_host.ui_entry_clears == 1);
    CHECK(g_host.connect_cb == 0);
    CHECK(g_host.connect_listen_calls == 2);

    host_reset();
    g_host.ctx.launcher = 0;
    g_host.services.group_version[CANOPUS_SVC_LAUNCHER] = 0u;
    CHECK(s_descriptor.activate(&g_host.ctx) == CANOPUS_SVC_ERR_UNSUPPORTED);
}

/* ---- Home, settings, routing, stale events and failure paths -------- */

static void test_navigation_and_back(void)
{
    struct ui_state *home, *lib, *cur;
    const struct cap_action *a;
    const struct cap_switch *sw;
    const struct cap_button *b;
    const struct cap_node *img;
    uint32_t gen;

    host_reset();
    host_activate();
    host_publish();
    host_open_app();

    home = g_host.cur_ui;
    CHECK(home->committed.rendered);
    CHECK(home->committed.node_count <= (int)CANOPUS_UI_MAX_NODES);
    CHECK(home->committed.string_used <= CANOPUS_UI_STRING_CAPACITY);
    CHECK(strcmp(home->committed.title, "墨阅") == 0);
    CHECK(home->committed.action_count == 4);
    CHECK(home->committed.layout_calls > 0 && home->committed.style_calls > 0 &&
          home->committed.visual_calls > 0);
    a = snap_find_action(&home->committed, "继续阅读");
    CHECK(a != 0 && a->event_id == EV_CONTINUE && a->enabled == 0);
    CHECK(strcmp(a->detail, "暂无阅读记录") == 0);
    CHECK(snap_find_action(&home->committed, "书库") != 0);
    CHECK(snap_find_action(&home->committed, "接收书籍") != 0);
    CHECK(snap_find_action(&home->committed, "阅读设置") != 0);
    img = snap_find_type(&home->committed, CANOPUS_UI_NODE_IMAGE);
    CHECK(img != 0);
    CHECK(strcmp(img->primary, "/data/canopus/m.mireader/mireader_icon.bin") == 0);
    CHECK(home->committed.image_count == 1 && home->committed.image_fit == CANOPUS_UI_IMAGE_FIT_CONTAIN);
    CHECK(home->committed.image_w == 72 && home->committed.image_h == 72);
    CHECK(snap_has_text(&home->committed, "把整本书装进腕间"));

    host_event(EV_LIBRARY, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_LIBRARY);
    gen = home->generation;
    CHECK(host_event_on(home, EV_TRANSFER, CANOPUS_UI_EVENT_ACTIVATE) == 0);
    CHECK(host_back_on(home) == 0);
    CHECK(home->generation == gen && g_host.pending_route == R_LIBRARY);

    host_complete_route();
    lib = g_host.cur_ui;
    CHECK(lib != home);
    CHECK(strcmp(lib->committed.title, "书库") == 0);
    CHECK(g_host.route_depth == 2);
    CHECK(g_host.route_stack[0] == R_HOME && g_host.route_stack[1] == R_LIBRARY);
    CHECK(snap_find_button(&lib->committed, "新建文件夹") != 0);
    CHECK(snap_find_button(&lib->committed, "管理") != 0);
    CHECK(snap_find_button(&lib->committed, "上级") == 0);
    CHECK(snap_find_action(&lib->committed, "新建文件夹") == 0);
    CHECK(snap_has_text(&lib->committed, "这里还没有书籍"));
    CHECK(lib->committed.scroll_count == 0);

    gen = lib->generation;
    CHECK(host_event_on(home, EV_BACK, CANOPUS_UI_EVENT_ACTIVATE) == 0);
    CHECK(host_back_on(home) == 0);
    CHECK(!g_host.has_pending_route && lib->generation == gen);

    CHECK(host_back() != 0);
    CHECK(!g_host.has_pending_route);
    CHECK(g_host.cur_ui != lib);
    CHECK(g_host.cur_ui->committed.route_key == 100u + R_HOME * 100u);
    CHECK(g_host.route_depth == 1);

    host_event(EV_SETTINGS, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_SETTINGS);
    host_complete_route();
    cur = g_host.cur_ui;
    CHECK(strcmp(cur->committed.title, "阅读设置") == 0);
    CHECK(cur->committed.switch_count == 2);
    sw = snap_find_switch(&cur->committed, "阅读时保持亮屏");
    CHECK(sw != 0 && sw->event_id == EV_WAKE && sw->checked == 0);
    sw = snap_find_switch(&cur->committed, "翻页振动");
    CHECK(sw != 0 && sw->event_id == EV_HAPTIC && sw->checked == 1);
    CHECK(snap_has_text(&cur->committed, "MiSans Medium 26 px"));
    CHECK(snap_has_text(&cur->committed, "原生转场"));

    host_event(EV_WAKE, CANOPUS_UI_EVENT_VALUE_CHANGED);
    sw = snap_find_switch(&cur->committed, "阅读时保持亮屏");
    CHECK(sw != 0 && sw->checked == 1);
    CHECK(g_host.kv.get_bool(&g_host.ctx, "wake", 0) == 1);
    CHECK(g_host.wake_active == 0 && g_host.wake_acquires == 0);

    host_event(EV_HAPTIC, CANOPUS_UI_EVENT_ACTIVATE);
    sw = snap_find_switch(&cur->committed, "翻页振动");
    CHECK(sw != 0 && sw->checked == 0);
    CHECK(g_host.kv.get_bool(&g_host.ctx, "haptic", 1) == 0);
    CHECK(g_host.haptic_ticks == 0);
    host_event(EV_HAPTIC, CANOPUS_UI_EVENT_VALUE_CHANGED);
    sw = snap_find_switch(&cur->committed, "翻页振动");
    CHECK(sw != 0 && sw->checked == 1);
    CHECK(g_host.kv.get_bool(&g_host.ctx, "haptic", 0) == 1);
    CHECK(g_host.haptic_ticks == 1 && g_host.last_haptic_preset == CANOPUS_HAPTIC_CLICK);

    CHECK(host_back() != 0);
    CHECK(g_host.cur_ui->committed.route_key == 100u + R_HOME * 100u);

    cur = g_host.cur_ui;
    gen = cur->generation;
    g_host.route_fail_next = 1;
    g_host.route_fail_code = CANOPUS_UI_ERR_UNSUPPORTED;
    host_event(EV_LIBRARY, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(!g_host.has_pending_route);
    CHECK(g_host.cur_ui == cur && cur->generation == gen + 1u);
    CHECK(snap_has_text(&cur->committed, "无法打开书库"));
    CHECK(cur->committed.route_key == 100u + R_HOME * 100u);

    host_event(EV_LIBRARY, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route);
    host_complete_route();
    cur = g_host.cur_ui;
    CHECK(strcmp(cur->committed.title, "书库") == 0);
    CHECK(!snap_has_text(&cur->committed, "无法打开书库"));

    g_host.route_fail_next = 1;
    g_host.route_fail_code = CANOPUS_SVC_ERR_UNSUPPORTED;
    CHECK(host_back() != 0);
    CHECK(!g_host.has_pending_route);
    CHECK(g_host.cur_ui != cur && g_host.route_depth == 1);
    CHECK(g_host.cur_ui->committed.route_key == 100u + R_HOME * 100u);
    CHECK(g_host.route_fail_next == 1);
    g_host.route_fail_next = 0;

    CHECK(host_back() != 0);
    CHECK(!g_host.has_pending_route);

    host_event(EV_TRANSFER, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    cur = g_host.cur_ui;
    CHECK(strcmp(cur->committed.title, "接收书籍") == 0);
    CHECK(snap_has_text(&cur->committed, "AstroBox"));
    CHECK(snap_has_text(&cur->committed, "等待传书工具连接"));
    b = snap_find_button(&cur->committed, "刷新状态");
    CHECK(b != 0 && b->event_id == EV_REFRESH && b->enabled == 1);
    g_host.remote_listening = 1;
    host_event(EV_REFRESH, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(snap_has_text(&cur->committed, "传书工具已连接"));
    CHECK(!snap_has_text(&cur->committed, "等待传书工具连接"));
    CHECK(host_back() != 0);
    CHECK(g_host.route_depth == 1);
}

/* ---- Reader chunks, native scroll, bookmarks, wake lock, errors ------ */

static void open_library_action(const char *label, uint32_t type)
{
    const struct cap_action *act = snap_find_action(&g_host.cur_ui->committed, label);
    CHECK(act != 0);
    host_event(act->event_id, type);
}

static void test_reader_progress_and_wakelock(void)
{
    char longtxt[2501];
    char key[12];
    char saved[256];
    const struct cap_action *act;
    const struct cap_button *b;
    struct ui_state *reader;
    int32_t saved_off;

    memset(longtxt, 'a', 2500u);
    longtxt[2500] = 0;
    host_reset();
    host_put_str("books/long.txt", longtxt);
    host_put_str("books/empty.txt", "");
    {
        const uint8_t bad[] = { 0xe4u, 0xb8u };
        host_put_file("books/bad.txt", bad, sizeof(bad));
    }
    host_activate();
    host_publish();
    host_open_app();

    host_event(EV_LIBRARY, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);

    /* Empty book opens, shows its placeholder and has a native progress bar. */
    open_library_action("empty.txt", CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_READER);
    host_complete_route();
    reader = g_host.cur_ui;
    CHECK(strcmp(reader->committed.title, "empty.txt") == 0);
    CHECK(snap_has_text(&reader->committed, "（空书籍）"));
    b = snap_find_button(&reader->committed, "上一页");
    CHECK(b != 0 && b->enabled == 0);
    b = snap_find_button(&reader->committed, "下一页");
    CHECK(b != 0 && b->enabled == 0);
    CHECK(reader->committed.progress_count == 1);
    CHECK(reader->committed.progress_value == 100 && reader->committed.progress_max == 100);
    CHECK(host_back() != 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);

    /* Invalid UTF-8 is reported on the Library page without navigating. */
    {
        struct ui_state *lib = g_host.cur_ui;
        uint32_t gen = lib->generation;
        open_library_action("bad.txt", CANOPUS_UI_EVENT_ACTIVATE);
        CHECK(!g_host.has_pending_route);
        CHECK(g_host.cur_ui == lib && lib->generation == gen + 1u);
        CHECK(snap_has_text(&lib->committed, "无法打开书籍"));
    }

    /* Open a 2500-byte ASCII book. The first chunk is 1023 bytes; 10 Pro
     * labels wrap and scroll natively, so there is a single text node. */
    open_library_action("long.txt", CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_READER);
    CHECK(strcmp(s_book.path, "long.txt") == 0);
    CHECK(s_book.start == 0u && s_book.end == 1023u);
    host_complete_route();
    reader = g_host.cur_ui;
    CHECK(strcmp(reader->committed.title, "long.txt") == 0);
    CHECK(reader->committed.text_count == 1);
    CHECK(strcmp(reader->committed.texts[0], s_book.text) == 0);
    CHECK(strlen(reader->committed.texts[0]) == 1023u);
    CHECK(reader->committed.layout_calls > 0);
    CHECK(reader->committed.scroll_count == 1 && reader->committed.virtual_content == 1);
    CHECK(reader->committed.scroll_key == reader_scroll_key());
    CHECK(reader->committed.scroll_y == 0);
    CHECK(reader->committed.scroll_font_px == MR_READER_FONT_PX);
    CHECK(reader->committed.content_height ==
          mr_text_height(s_book.text, MR_READER_TEXT_WIDTH, MR_READER_FONT_PX) + 2u * MR_READER_PAD);
    {
        const struct cap_node *sc = snap_find_node(&reader->committed, reader->committed.scroll_key);
        CHECK(sc != 0 && sc->type == CANOPUS_UI_NODE_SCROLL);
        CHECK(sc->layout.width == MR_PAGE_WIDTH && sc->layout.height == MR_READER_SCROLL_HEIGHT);
        CHECK((sc->visual.flags & CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT) != 0u);
        CHECK(sc->style.background == CANOPUS_UI_COLOR_SURFACE_ALT && sc->style.corner_radius == 16);
    }
    b = snap_find_button(&reader->committed, "上一页");
    CHECK(b != 0 && b->enabled == 0);
    b = snap_find_button(&reader->committed, "下一页");
    CHECK(b != 0 && b->enabled == 1);
    CHECK(reader->committed.progress_value == 40);
    CHECK(g_host.wake_acquires == 0 && g_host.haptic_ticks == 0);

    host_event(EV_NEXT_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 1023u && s_book.end == 2046u);
    CHECK(g_host.cur_ui->committed.progress_value == 81);
    CHECK(g_host.haptic_ticks == 1 && g_host.last_haptic_preset == CANOPUS_HAPTIC_CLICK);
    bookmark_key(key, "o_", "long.txt");
    CHECK(g_host.kv.get_int(&g_host.ctx, key, -1) == 1023);
    bookmark_key(key, "b_", "long.txt");
    CHECK(g_host.kv.get_string(&g_host.ctx, key, saved, sizeof(saved)) == 0 &&
          strcmp(saved, "long.txt") == 0);
    CHECK(g_host.kv.get_string(&g_host.ctx, "last_book", saved, sizeof(saved)) == 0 &&
          strcmp(saved, "long.txt") == 0);
    CHECK(strcmp(s.last_book, "long.txt") == 0);

    host_event(EV_NEXT_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 2046u && s_book.end == 2500u);
    CHECK(g_host.cur_ui->committed.progress_value == 100);
    b = snap_find_button(&g_host.cur_ui->committed, "下一页");
    CHECK(b != 0 && b->enabled == 0);
    CHECK(g_host.haptic_ticks == 2);

    host_event(EV_NEXT_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 2046u && s_book.end == 2500u);
    CHECK(g_host.haptic_ticks == 2);

    host_event(EV_PREV_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 1023u && s_book.end == 2046u);
    CHECK(g_host.haptic_ticks == 3);
    host_event(EV_PREV_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 0u && s_book.end == 1023u);
    b = snap_find_button(&g_host.cur_ui->committed, "上一页");
    CHECK(b != 0 && b->enabled == 0);
    CHECK(g_host.haptic_ticks == 4);
    host_event(EV_PREV_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 0u && g_host.haptic_ticks == 4);

    /* Native scroll position is tracked and restored when returning. */
    host_scroll(g_host.cur_ui->committed.scroll_key, 80);
    CHECK(s_book.scroll == 80);
    CHECK(host_back() != 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);
    bookmark_key(key, "o_", "long.txt");
    saved_off = g_host.kv.get_int(&g_host.ctx, key, -1);
    CHECK(saved_off == 0);
    bookmark_key(key, "s_", "long.txt");
    CHECK(g_host.kv.get_int(&g_host.ctx, key, -1) == 80);

    CHECK(host_back() != 0);
    CHECK(g_host.route_depth == 1);
    act = snap_find_action(&g_host.cur_ui->committed, "继续阅读");
    CHECK(act != 0 && act->enabled == 1);
    CHECK(strcmp(act->detail, "long.txt") == 0);

    host_event(EV_CONTINUE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_READER);
    host_complete_route();
    reader = g_host.cur_ui;
    CHECK(s_book.start == 0u && s_book.end == 1023u);
    CHECK(s_book.scroll == 80 && reader->committed.scroll_y == 80);
    CHECK(strcmp(reader->committed.title, "long.txt") == 0);
    CHECK(host_back() != 0);
    CHECK(g_host.route_depth == 1);

    /* Wake setting: lock is acquired only on Reader and released on pause/close. */
    host_event(EV_SETTINGS, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    host_event(EV_WAKE, CANOPUS_UI_EVENT_VALUE_CHANGED);
    CHECK(g_host.kv.get_bool(&g_host.ctx, "wake", 0) == 1);
    CHECK(g_host.wake_acquires == 0 && g_host.wake_active == 0);
    CHECK(host_back() != 0);

    host_event(EV_CONTINUE, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(g_host.wake_acquires == 1 && g_host.wake_active == 1);
    CHECK(s_book.wake_id >= 0 && s_book.wake_id == g_host.wake_active_id);
    host_event(EV_NEXT_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.wake_acquires == 1 && g_host.wake_active == 1);
    CHECK(host_back() != 0);
    CHECK(g_host.wake_active == 0 && g_host.wake_releases == 1);
    CHECK(s_book.wake_id == -1 && g_host.wake_bad_releases == 0);

    host_event(EV_CONTINUE, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(g_host.wake_acquires == 2 && g_host.wake_active == 1);
    g_host.ui_entry->on_close(&g_host.ctx, g_host.ui_entry->user_data);
    g_host.cur_ui = NULL;
    CHECK(g_host.wake_active == 0 && g_host.wake_releases == 2);
    CHECK(s_book.wake_id == -1 && g_host.wake_bad_releases == 0);
    CHECK(g_host.kv.get_bool(&g_host.ctx, "wake", 0) == 1);
}

static void test_cjk_chunks_and_bookmark_fallback(void)
{
    char cjk[1201];
    char first[MR_TEXT_PAGE_MAX];
    char key[12];
    const struct cap_action *act;
    size_t i;

    for (i = 0u; i < 100u; i++) memcpy(cjk + i * 12u, "中文测试", 12u);
    cjk[1200] = 0;
    host_reset();
    host_put_str("books/cjk.txt", cjk);
    host_activate();
    host_publish();
    host_open_app();

    host_event(EV_LIBRARY, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    open_library_action("cjk.txt", CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(s_book.start == 0u && s_book.end == 1023u);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "中文测试"));
    strcpy(first, g_host.cur_ui->committed.texts[0]);
    CHECK(strlen(first) == 1023u);

    host_event(EV_NEXT_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 1023u && s_book.end == 1200u);
    CHECK(strlen(g_host.cur_ui->committed.texts[0]) == 177u);
    {
        char joined[1201];
        strcpy(joined, first);
        strcat(joined, g_host.cur_ui->committed.texts[0]);
        CHECK(memcmp(joined, cjk, 1200u) == 0);
    }
    host_event(EV_PREV_PAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s_book.start == 0u && s_book.end == 1023u);

    host_scroll(g_host.cur_ui->committed.scroll_key, 40);
    CHECK(host_back() != 0);
    bookmark_key(key, "s_", "cjk.txt");
    CHECK(g_host.kv.get_int(&g_host.ctx, key, -1) == 40);

    /* A bookmark pointing inside a UTF-8 sequence falls back to page 0. */
    bookmark_key(key, "o_", "cjk.txt");
    CHECK(g_host.kv.set_int(&g_host.ctx, key, 1) == 0);
    act = snap_find_action(&g_host.cur_ui->committed, "cjk.txt");
    CHECK(act != 0);
    host_event(act->event_id, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(s_book.start == 0u && s_book.end == 1023u);
    CHECK(s_book.scroll == 0 && g_host.cur_ui->committed.scroll_y == 0);
    CHECK(strncmp(g_host.cur_ui->committed.texts[0], "中文测试", 12u) == 0);
}

/* ---- Wireless transfer: protocol, atomic replace, async UI refresh -- */

static void put_le16(uint8_t *p, uint16_t v)
{
    p[0] = (uint8_t)v;
    p[1] = (uint8_t)(v >> 8);
}

static void put_le32(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)v;
    p[1] = (uint8_t)(v >> 8);
    p[2] = (uint8_t)(v >> 16);
    p[3] = (uint8_t)(v >> 24);
}

static int send_begin(uint32_t session, const char *rel, uint32_t size)
{
    uint8_t payload[8 + 128];
    uint8_t frame[MR_PROTO_FRAME_MAX];
    size_t plen = strlen(rel);
    int n;
    CHECK(plen + 8u <= sizeof(payload));
    put_le32(payload, size);
    put_le16(payload + 4, (uint16_t)plen);
    put_le16(payload + 6, 0u);
    memcpy(payload + 8, rel, plen);
    n = make_frame(MR_PROTO_BEGIN, session, 0u, payload, (uint16_t)(8u + plen),
                   frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
    return n;
}

static void send_end(uint32_t session, uint32_t len, uint32_t crc)
{
    uint8_t crc_payload[4];
    uint8_t frame[MR_PROTO_FRAME_MAX];
    int n;
    put_le32(crc_payload, crc);
    n = make_frame(MR_PROTO_END, session, len, crc_payload, 4u, frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
}

static void check_ack(int sent_index, uint32_t session, uint8_t status, uint32_t offset)
{
    struct mr_proto_frame f;
    uint32_t payload_offset;
    CHECK(host_sent_decode(sent_index, &f));
    CHECK(f.type == MR_PROTO_ACK);
    CHECK(f.session == session);
    CHECK(f.payload_len == 8u);
    CHECK(f.payload[0] == status);
    CHECK(f.offset == offset);
    payload_offset = (uint32_t)f.payload[4] | ((uint32_t)f.payload[5] << 8) |
                     ((uint32_t)f.payload[6] << 16) | ((uint32_t)f.payload[7] << 24);
    CHECK(payload_offset == offset);
}

static void test_transfer_and_async_refresh(void)
{
    char newbook[601];
    const char *replacement = "REPLACEMENT";
    const char *rel = "新目录/传书.txt";
    const struct cap_button *b;
    uint8_t frame[MR_PROTO_FRAME_MAX];
    uint32_t crc;
    int n;
    uint32_t gen;

    memset(newbook, 'B', 600u);
    newbook[600] = 0;
    host_reset();
    host_put_str("books/原书.txt", "OLD");
    host_activate();
    host_publish();
    host_open_app();

    host_event(EV_TRANSFER, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "接收书籍") == 0);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "AstroBox"));
    CHECK(snap_has_text(&g_host.cur_ui->committed, "等待传书工具连接"));
    CHECK(g_host.cur_ui->committed.progress_count == 0);
    g_host.remote_listening = 1;
    host_event(EV_REFRESH, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "传书工具已连接"));
    b = snap_find_button(&g_host.cur_ui->committed, "刷新状态");
    CHECK(b != 0 && b->enabled == 1 && b->event_id == EV_REFRESH);

    n = make_frame(MR_PROTO_HELLO, 42u, 0u, NULL, 0u, frame, sizeof(frame));
    gen = g_host.cur_ui->generation;
    host_deliver_connect(frame, (uint32_t)n);
    CHECK(g_host.sent_count == 1 && g_host.post_count == 1);
    CHECK(g_host.cur_ui->generation == gen);
    CHECK(host_run_posts() == 1);
    CHECK(g_host.cur_ui->generation == gen + 1u);
    check_ack(0, 42u, MR_STATUS_OK, 1u);

    send_begin(42u, rel, 600u);
    CHECK(g_host.sent_count == 2 && g_host.post_count == 1);
    CHECK(s_rx.fd >= 0 && s_rx.total == 600u && s_rx.received == 0u);
    CHECK(fs_find("books/新目录") >= 0);
    CHECK(fs_find("books/新目录/传书.txt.part") >= 0);
    check_ack(1, 42u, MR_STATUS_OK, 0u);
    CHECK(host_run_posts() == 1);
    CHECK(g_host.cur_ui->committed.progress_count == 1);
    CHECK(g_host.cur_ui->committed.progress_value == 0 &&
          g_host.cur_ui->committed.progress_max == 600);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "传书.txt"));

    n = make_frame(MR_PROTO_DATA, 42u, 0u, newbook, 456u, frame, sizeof(frame));
    gen = g_host.cur_ui->generation;
    host_deliver_connect(frame, (uint32_t)n);
    CHECK(g_host.sent_count == 2 && s_rx.received == 456u && g_host.post_count == 1);
    CHECK(g_host.cur_ui->generation == gen);
    CHECK(host_run_posts() == 1);
    CHECK(g_host.cur_ui->generation == gen + 1u);
    CHECK(g_host.cur_ui->committed.progress_value == 456 &&
          g_host.cur_ui->committed.progress_max == 600);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "传书.txt"));

    n = make_frame(MR_PROTO_DATA, 42u, 456u, newbook + 456, 144u, frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
    CHECK(g_host.sent_count == 2 && s_rx.received == 600u);
    CHECK(host_run_posts() == 1);
    CHECK(g_host.cur_ui->committed.progress_value == 600);

    crc = mr_crc32(0u, newbook, 600u);
    send_end(42u, 600u, crc);
    CHECK(g_host.sent_count == 3);
    check_ack(2, 42u, MR_STATUS_OK, 600u);
    CHECK(host_file_is("books/新目录/传书.txt", newbook, 600u));
    CHECK(fs_find("books/新目录/传书.txt.part") < 0);
    CHECK(fs_find("books/新目录/传书.txt.bak") < 0);
    CHECK(g_host.notify_count == 1);
    CHECK(strcmp(g_host.notify_title, "墨阅：传书完成") == 0);
    CHECK(strcmp(g_host.notify_body, "传书.txt") == 0);
    CHECK(s_rx.status == MR_STATUS_OK && s_rx.fd < 0);
    CHECK(g_host.fd_open_count == 0);
    CHECK(host_run_posts() == 1);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "接收完成 传书.txt"));

    send_begin(43u, "原书.txt", (uint32_t)strlen(replacement));
    CHECK(host_run_posts() == 1);
    n = make_frame(MR_PROTO_DATA, 43u, 0u, replacement, (uint16_t)strlen(replacement),
                   frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
    CHECK(host_run_posts() == 1);
    {
        uint32_t good = mr_crc32(0u, replacement, (uint32_t)strlen(replacement));
        send_end(43u, (uint32_t)strlen(replacement), good ^ 1u);
    }
    check_ack(g_host.sent_count - 1, 43u, MR_STATUS_CRC, (uint32_t)strlen(replacement));
    CHECK(host_file_is("books/原书.txt", "OLD", 3u));
    CHECK(fs_find("books/原书.txt.part") < 0);
    CHECK(s_rx.status == MR_STATUS_CRC && g_host.notify_count == 1);
    CHECK(g_host.fd_open_count == 0);
    CHECK(host_run_posts() == 1);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "传输失败：请重试，原书未被覆盖。"));

    send_begin(44u, "../evil.txt", 1u);
    check_ack(g_host.sent_count - 1, 44u, MR_STATUS_PATH, 0u);
    CHECK(s_rx.status == MR_STATUS_PATH && g_host.fd_open_count == 0);
    CHECK(fs_find("books/../evil.txt") < 0);
    CHECK(host_run_posts() == 1);

    {
        const char *newer = "NEWER";
        uint32_t newer_crc = mr_crc32(0u, newer, 5u);
        send_begin(45u, "原书.txt", 5u);
        CHECK(host_run_posts() == 1);
        n = make_frame(MR_PROTO_DATA, 45u, 0u, newer, 5u, frame, sizeof(frame));
        host_deliver_connect(frame, (uint32_t)n);
        send_end(45u, 5u, newer_crc);
        check_ack(g_host.sent_count - 1, 45u, MR_STATUS_OK, 5u);
        CHECK(host_file_is("books/原书.txt", newer, 5u));
        CHECK(fs_find("books/原书.txt.part") < 0 && fs_find("books/原书.txt.bak") < 0);
        CHECK(g_host.notify_count == 2 && g_host.fd_open_count == 0);
        CHECK(host_run_posts() == 2);
    }

    send_begin(46u, "aborted.txt", 4u);
    CHECK(host_run_posts() == 1);
    n = make_frame(MR_PROTO_DATA, 46u, 0u, "AB", 2u, frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
    CHECK(host_run_posts() == 1);
    CHECK(s_rx.received == 2u);
    n = make_frame(MR_PROTO_ABORT, 46u, 0u, NULL, 0u, frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
    check_ack(g_host.sent_count - 1, 46u, MR_STATUS_OK, 0u);
    CHECK(fs_find("books/aborted.txt.part") < 0 && fs_find("books/aborted.txt") < 0);
    CHECK(s_rx.total == 0u && s_rx.received == 0u && s_rx.status == MR_STATUS_OK);
    CHECK(host_run_posts() == 1);

    CHECK(host_back() != 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "墨阅") == 0);
    gen = g_host.cur_ui->generation;
    n = make_frame(MR_PROTO_HELLO, 99u, 0u, NULL, 0u, frame, sizeof(frame));
    host_deliver_connect(frame, (uint32_t)n);
    CHECK(g_host.post_count == 1);
    CHECK(host_run_posts() == 1);
    CHECK(g_host.cur_ui->generation == gen);
    CHECK(strcmp(g_host.cur_ui->committed.title, "墨阅") == 0);

    send_begin(47u, "deact.txt", 10u);
    CHECK(host_run_posts() == 1);
    CHECK(s_rx.fd >= 0 && fs_find("books/deact.txt.part") >= 0);
    CHECK(s_descriptor.deactivate(&g_host.ctx) == 0);
    CHECK(fs_find("books/deact.txt.part") < 0);
    CHECK(g_host.fd_open_count == 0);
    CHECK(g_host.connect_cb == 0 && g_host.ui_entry == 0);
}

static void test_transfer_without_connect(void)
{
    host_reset();
    g_host.services.group_version[CANOPUS_SVC_CONNECT] = 0u;
    g_host.ctx.connect = 0;
    host_activate();
    CHECK(g_host.connect_listen_calls == 0 && g_host.connect_cb == 0);
    host_publish();
    host_open_app();
    host_event(EV_TRANSFER, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "接收书籍") == 0);
    CHECK(snap_has_text(&g_host.cur_ui->committed,
                        "当前固件未提供 CanopusConnect，无法无线传书"));
    CHECK(!snap_has_text(&g_host.cur_ui->committed, "等待传书工具连接"));
}

/* ---- Library virtual list, folders, sorting, deletion protection ----- */

static uint32_t action_event_for(const char *label)
{
    const struct cap_action *a = snap_find_action(&g_host.cur_ui->committed, label);
    CHECK(a != 0);
    return a->event_id;
}

static void test_folders_sorting_and_delete(void)
{
    const struct cap_action *a;
    const struct cap_button *b;
    uint32_t id;
    char key[12];
    char saved[256];
    int32_t off;

    host_reset();
    host_ensure_dir("books/A目录/子目录");
    host_ensure_dir("books/B目录");
    host_put_str("books/A目录/内.txt", "内文");
    host_put_str("books/a.txt", "A");
    host_put_str("books/b.txt", "B");
    host_put_str("books/c.TXT", "C");
    host_put_str("books/d.txt", "D");
    host_put_str("books/e.txt", "E");
    host_put_str("books/note.md", "ignored");
    host_put_str("books/.hidden.txt", "ignored");

    host_activate();
    host_publish();
    host_open_app();
    host_event(EV_LIBRARY, CANOPUS_UI_EVENT_ACTIVATE);
    host_complete_route();

    /* Root sort: folders first (A, B), then TXT files; non-TXT/hidden skipped.
     * Only a five-row window exists in the snapshot (32-node limit), placed
     * absolutely inside a virtual SCROLL surface. */
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);
    CHECK(g_host.cur_ui->committed.node_count <= (int)CANOPUS_UI_MAX_NODES);
    CHECK(g_host.cur_ui->committed.action_count == 5);
    CHECK(g_host.cur_ui->committed.scroll_count == 1 && g_host.cur_ui->committed.virtual_content == 1);
    CHECK(g_host.cur_ui->committed.content_height == 7u * MR_LIB_ROW_PITCH);
    CHECK(g_host.cur_ui->committed.scroll_y == 0);
    CHECK(g_host.cur_ui->committed.scroll_key == library_scroll_key());
    CHECK(snap_find_button(&g_host.cur_ui->committed, "新建文件夹") != 0);
    CHECK(snap_find_button(&g_host.cur_ui->committed, "管理") != 0);
    CHECK(snap_find_button(&g_host.cur_ui->committed, "上级") == 0);
    a = snap_find_action(&g_host.cur_ui->committed, "[文件夹] A目录");
    CHECK(a != 0 && a->event_id == EV_ITEM + 0u && a->enabled == 1);
    CHECK(strcmp(a->detail, "打开") == 0);
    CHECK(snap_has_absolute_row(&g_host.cur_ui->committed, 1000u));
    CHECK(snap_find_node(&g_host.cur_ui->committed, 1000u)->visual.y == 0);
    CHECK(snap_find_node(&g_host.cur_ui->committed, 1000u)->layout.width == MR_LIB_ROW_WIDTH);
    CHECK(snap_find_node(&g_host.cur_ui->committed, 1004u)->visual.y == 4 * MR_LIB_ROW_PITCH);
    a = snap_find_action(&g_host.cur_ui->committed, "[文件夹] B目录");
    CHECK(a != 0 && a->event_id == EV_ITEM + 1u);
    a = snap_find_action(&g_host.cur_ui->committed, "a.txt");
    CHECK(a != 0 && a->event_id == EV_ITEM + 2u);
    CHECK(strcmp(a->detail, "阅读") == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "b.txt") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "c.TXT") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "d.txt") == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "note.md") == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, ".hidden.txt") == 0);

    /* Native SCROLL events advance the virtual window. */
    host_scroll(library_scroll_key(), MR_LIB_ROW_PITCH);
    CHECK(s.item_first == 1u && g_host.cur_ui->committed.scroll_y == MR_LIB_ROW_PITCH);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] A目录") == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "d.txt") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "e.txt") == 0);
    host_scroll(library_scroll_key(), 2 * MR_LIB_ROW_PITCH);
    CHECK(s.item_first == 2u);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "e.txt") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] A目录") == 0);

    /* New folders use real directories and auto-number duplicates. */
    host_event(EV_NEW_FOLDER, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(fs_find("books/新建文件夹") >= 0 && g_host.nodes[fs_find("books/新建文件夹")].is_dir);
    CHECK(s.item_first == 0u && s.list_scroll == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] 新建文件夹") != 0);
    host_event(EV_NEW_FOLDER, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(fs_find("books/新建文件夹 1") >= 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] 新建文件夹 1") != 0);
    CHECK(g_host.cur_ui->committed.action_count == 5);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "a.txt") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "b.txt") == 0);

    /* Management mode makes every item a delete entry. */
    b = snap_find_button(&g_host.cur_ui->committed, "管理");
    CHECK(b != 0 && b->event_id == EV_MANAGE);
    host_event(EV_MANAGE, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s.managing == 1);
    CHECK(snap_find_button(&g_host.cur_ui->committed, "完成") != 0);
    a = snap_find_action(&g_host.cur_ui->committed, "[文件夹] 新建文件夹 1");
    CHECK(a != 0 && strcmp(a->detail, "点击确认删除") == 0);
    id = action_event_for("[文件夹] 新建文件夹 1");
    host_event(id, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_DELETE);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "确认删除") == 0);
    CHECK(g_host.cur_ui->committed.dialog_count == 1);
    CHECK(g_host.cur_ui->committed.dialog_native == 1);
    CHECK(g_host.cur_ui->committed.dialog_button_count == 2);
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "books/新建文件夹 1") != 0);
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "此操作不可撤销") != 0);
    CHECK(strcmp(g_host.cur_ui->committed.dialog_labels[0], "取消") == 0);
    CHECK(strcmp(g_host.cur_ui->committed.dialog_labels[1], "永久删除") == 0);
    CHECK(g_host.cur_ui->committed.dialog_events[0] == EV_DELETE_CANCEL);
    CHECK(g_host.cur_ui->committed.dialog_events[1] == EV_DELETE_YES);
    host_dialog_press(1);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_LIBRARY);
    host_complete_route();
    CHECK(fs_find("books/新建文件夹 1") < 0);
    CHECK(s.managing == 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);
    CHECK(snap_find_button(&g_host.cur_ui->committed, "管理") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] 新建文件夹 1") == 0);

    /* Enter nested directory A目录 and read its file. */
    id = action_event_for("[文件夹] A目录");
    host_event(id, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(!g_host.has_pending_route);
    CHECK(strcmp(s.cwd, "A目录") == 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "A目录") == 0);
    b = snap_find_button(&g_host.cur_ui->committed, "上级");
    CHECK(b != 0 && b->event_id == EV_UP);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] 子目录") != 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "内.txt") != 0);
    CHECK(g_host.cur_ui->committed.action_count == 2);

    id = action_event_for("内.txt");
    host_event(id, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_READER);
    CHECK(strcmp(s_book.path, "A目录/内.txt") == 0);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "内.txt") == 0);
    CHECK(snap_has_text(&g_host.cur_ui->committed, "内文"));
    CHECK(host_back() != 0);
    CHECK(strcmp(s.cwd, "A目录") == 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "A目录") == 0);

    host_event(EV_UP, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(s.cwd[0] == 0 && s.item_first == 0u && s.list_scroll == 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);
    bookmark_key(key, "o_", "A目录/内.txt");
    off = g_host.kv.get_int(&g_host.ctx, key, -1);
    CHECK(off == 0);
    CHECK(g_host.kv.get_string(&g_host.ctx, "last_book", saved, sizeof(saved)) == 0 &&
          strcmp(saved, "A目录/内.txt") == 0);

    /* Long-press a non-empty folder: dialog, rmdir failure keeps it. */
    id = action_event_for("[文件夹] A目录");
    host_event(id, CANOPUS_UI_EVENT_LONG_PRESS);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_DELETE);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "确认删除") == 0);
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "books/A目录") != 0);
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "此操作不可撤销") != 0);
    host_dialog_press(1);
    CHECK(!g_host.has_pending_route);
    CHECK(fs_find("books/A目录") >= 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "确认删除") == 0);
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "删除失败：文件夹可能非空") != 0);
    CHECK(host_back() != 0);
    CHECK(!g_host.has_pending_route);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);
    CHECK(!snap_has_text(&g_host.cur_ui->committed, "删除失败"));

    /* FS v1 blocks folder removal; FS v2 allows deleting an empty folder. */
    id = action_event_for("[文件夹] B目录");
    host_event(id, CANOPUS_UI_EVENT_LONG_PRESS);
    host_complete_route();
    g_host.services.group_version[CANOPUS_SVC_FS] = 1u;
    host_dialog_press(1);
    CHECK(!g_host.has_pending_route);
    CHECK(fs_find("books/B目录") >= 0);
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "当前固件不支持删除文件夹") != 0);

    g_host.services.group_version[CANOPUS_SVC_FS] = 2u;
    host_dialog_press(1);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_LIBRARY);
    host_complete_route();
    CHECK(fs_find("books/B目录") < 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "[文件夹] B目录") == 0);

    /* Cancelling via back leaves the file intact. */
    id = action_event_for("b.txt");
    host_event(id, CANOPUS_UI_EVENT_LONG_PRESS);
    host_complete_route();
    CHECK(strcmp(g_host.cur_ui->committed.title, "确认删除") == 0);
    CHECK(host_back() != 0);
    CHECK(!g_host.has_pending_route);
    CHECK(fs_find("books/b.txt") >= 0);

    /* Dialog cancel button also returns to Library without deleting. */
    id = action_event_for("c.TXT");
    host_event(id, CANOPUS_UI_EVENT_LONG_PRESS);
    host_complete_route();
    host_dialog_press(0);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_LIBRARY);
    host_complete_route();
    CHECK(fs_find("books/c.TXT") >= 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "书库") == 0);

    /* Delete the book that last_book points to, then Home clears the record. */
    id = action_event_for("[文件夹] A目录");
    host_event(id, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(strcmp(s.cwd, "A目录") == 0);
    id = action_event_for("内.txt");
    host_event(id, CANOPUS_UI_EVENT_LONG_PRESS);
    host_complete_route();
    CHECK(strstr(g_host.cur_ui->committed.dialog_message, "books/A目录/内.txt") != 0);
    host_dialog_press(1);
    CHECK(g_host.has_pending_route && g_host.pending_route == R_LIBRARY);
    host_complete_route();
    CHECK(fs_find("books/A目录/内.txt") < 0);
    CHECK(strcmp(s.cwd, "A目录") == 0);
    CHECK(strcmp(g_host.cur_ui->committed.title, "A目录") == 0);
    CHECK(snap_find_action(&g_host.cur_ui->committed, "内.txt") == 0);

    host_event(EV_UP, CANOPUS_UI_EVENT_ACTIVATE);
    CHECK(host_back() != 0);
    CHECK(g_host.cur_ui->committed.route_key == 100u + R_HOME * 100u);
    CHECK(s.last_book[0] == 0);
    CHECK(g_host.kv.get_string(&g_host.ctx, "last_book", saved, sizeof(saved)) == 0 &&
          saved[0] == 0);
    a = snap_find_action(&g_host.cur_ui->committed, "继续阅读");
    CHECK(a != 0 && a->enabled == 0);
    CHECK(strcmp(a->detail, "暂无阅读记录") == 0);
}

static void test_ui_backend_capabilities(void)
{
    struct canopus_ui_tree_v1 *t = NULL;
    struct canopus_ui_navigation_page_props_v1 nav;
    struct canopus_ui_section_props_v1 sec;
    struct canopus_ui_text_props_v1 tx;
    struct canopus_ui_component_props_v1 cp;
    struct canopus_ui_layout_v1 lay;
    struct canopus_ui_visual_v1 vis;
    struct canopus_ui_style_v1 st;
    struct canopus_ui_button_props_v1 bp;
    uint32_t expected = CANOPUS_UI_CAP_EXTENDED_COMPONENTS | CANOPUS_UI_CAP_STYLE |
        CANOPUS_UI_CAP_LAYOUT | CANOPUS_UI_CAP_VALUES | CANOPUS_UI_CAP_NAVIGATION_HEADER |
        CANOPUS_UI_CAP_IMAGE | CANOPUS_UI_CAP_PROGRESS | CANOPUS_UI_CAP_VISUAL |
        CANOPUS_UI_CAP_SCROLL | CANOPUS_UI_CAP_TRANSLATE | CANOPUS_UI_CAP_CAPTURE |
        CANOPUS_UI_CAP_POINTER_EVENTS | CANOPUS_UI_CAP_IMAGE_FIT_CONTAIN |
        CANOPUS_UI_CAP_IMAGE_FIT_COVER | CANOPUS_UI_CAP_IMAGE_FIT_STRETCH |
        CANOPUS_UI_CAP_VIRTUAL_CONTENT | CANOPUS_UI_CAP_FONT;
    struct canopus_ui_scroll_metrics_v1 metrics;

    host_reset();
    host_activate();
    host_publish();
    host_open_app();
    CHECK(g_host.ui.capabilities(&g_host.cur_ui->pub) == expected);

    CHECK(g_host.ui.tree_begin(&g_host.cur_ui->pub, &t) == 0);
    memset(&nav, 0, sizeof(nav));
    nav.struct_size = (uint32_t)sizeof(nav);
    nav.title = "能力";
    nav.title_len = (uint32_t)strlen(nav.title);
    CHECK(g_host.ui.navigation_page(t, 900u, &nav) == 0);

    memset(&sec, 0, sizeof(sec));
    sec.struct_size = (uint32_t)sizeof(sec);
    sec.title = "分组";
    sec.title_len = (uint32_t)strlen(sec.title);
    CHECK(g_host.ui.section(t, 901u, &sec) == 0);

    memset(&tx, 0, sizeof(tx));
    tx.struct_size = (uint32_t)sizeof(tx);
    tx.text = "原生文本";
    tx.text_len = (uint32_t)strlen(tx.text);
    tx.style = CANOPUS_UI_TEXT_TITLE;
    CHECK(g_host.ui.text(t, 902u, &tx) == 0);
    vis = (struct canopus_ui_visual_v1)CANOPUS_UI_VISUAL_DEFAULT;
    vis.font_px = 26u;
    CHECK(g_host.ui.node_set_visual(t, 902u, &vis) == 0);

    memset(&cp, 0, sizeof(cp));
    cp.struct_size = (uint32_t)sizeof(cp);
    cp.primary = "/data/canopus/m.mireader/mireader_icon.bin";
    cp.primary_len = (uint32_t)strlen(cp.primary);
    cp.flags = CANOPUS_UI_NODE_FLAG_VISIBLE;
    cp.resource_id = 1u;
    CHECK(g_host.ui.component(t, 903u, CANOPUS_UI_NODE_IMAGE, &cp) == 0);
    lay = (struct canopus_ui_layout_v1)CANOPUS_UI_LAYOUT_DEFAULT;
    lay.width = 32; lay.height = 32;
    CHECK(g_host.ui.node_set_layout(t, 903u, &lay) == 0);
    vis = (struct canopus_ui_visual_v1)CANOPUS_UI_VISUAL_DEFAULT;
    vis.image_fit = CANOPUS_UI_IMAGE_FIT_CONTAIN;
    CHECK(g_host.ui.node_set_visual(t, 903u, &vis) == 0);

    memset(&cp, 0, sizeof(cp));
    cp.struct_size = (uint32_t)sizeof(cp);
    cp.flags = CANOPUS_UI_NODE_FLAG_VISIBLE;
    cp.value = 5; cp.minimum = 0; cp.maximum = 10;
    CHECK(g_host.ui.component(t, 904u, CANOPUS_UI_NODE_PROGRESS, &cp) == 0);

    memset(&cp, 0, sizeof(cp));
    cp.struct_size = (uint32_t)sizeof(cp);
    cp.flags = CANOPUS_UI_NODE_FLAG_VISIBLE;
    CHECK(g_host.ui.component(t, 905u, CANOPUS_UI_NODE_SCROLL, &cp) == 0);
    lay = (struct canopus_ui_layout_v1)CANOPUS_UI_LAYOUT_DEFAULT;
    lay.width = 200; lay.height = 100;
    CHECK(g_host.ui.node_set_layout(t, 905u, &lay) == 0);
    vis = (struct canopus_ui_visual_v1)CANOPUS_UI_VISUAL_DEFAULT;
    vis.flags = CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT;
    vis.content_height = 200;
    CHECK(g_host.ui.node_set_visual(t, 905u, &vis) == 0);

    {
        struct canopus_ui_action_row_props_v1 ap;
        memset(&ap, 0, sizeof(ap));
        ap.struct_size = (uint32_t)sizeof(ap);
        ap.label = "条目";
        ap.label_len = (uint32_t)strlen(ap.label);
        ap.event_id = 77u;
        ap.enabled = 1u;
        CHECK(g_host.ui.action_row(t, 906u, &ap) == 0);
    }
    vis = (struct canopus_ui_visual_v1)CANOPUS_UI_VISUAL_DEFAULT;
    vis.flags = CANOPUS_UI_VISUAL_FLAG_ABSOLUTE;
    vis.x = 4; vis.y = 104;
    CHECK(g_host.ui.node_set_visual(t, 906u, &vis) == 0);

    CHECK(g_host.ui.end(t) == 0); /* scroll */
    CHECK(g_host.ui.end(t) == 0); /* section */
    CHECK(g_host.ui.end(t) == 0); /* page */
    CHECK(g_host.ui.tree_commit(t) == 0);
    CHECK(g_host.cur_ui->committed.node_count == 7);
    CHECK(g_host.cur_ui->committed.image_count == 1);
    CHECK(g_host.cur_ui->committed.progress_count == 1 && g_host.cur_ui->committed.progress_value == 5);
    CHECK(g_host.cur_ui->committed.scroll_count == 1 && g_host.cur_ui->committed.content_height == 200);
    CHECK(snap_find_node(&g_host.cur_ui->committed, 906u)->visual.y == 104);
    CHECK(g_host.ui.control(&g_host.cur_ui->pub, g_host.cur_ui->generation, 905u,
                            CANOPUS_UI_CONTROL_SCROLL_QUERY, 0, 0, &metrics) == 0);
    CHECK(metrics.y == 0 && metrics.viewport_height == 100 && metrics.content_height == 200);

    /* Row padding and non-label arbitrary fonts are rejected at commit. */
    CHECK(g_host.ui.tree_begin(&g_host.cur_ui->pub, &t) == 0);
    CHECK(g_host.ui.navigation_page(t, 910u, &nav) == 0);
    memset(&bp, 0, sizeof(bp));
    bp.struct_size = (uint32_t)sizeof(bp);
    bp.label = "坏行";
    bp.label_len = (uint32_t)strlen(bp.label);
    bp.event_id = 1u;
    bp.enabled = 1u;
    CHECK(g_host.ui.button(t, 911u, &bp) == 0);
    lay = (struct canopus_ui_layout_v1)CANOPUS_UI_LAYOUT_DEFAULT;
    lay.padding_left = 4;
    CHECK(g_host.ui.node_set_layout(t, 911u, &lay) == 0);
    CHECK(g_host.ui.end(t) == 0);
    CHECK(g_host.ui.tree_commit(t) == CANOPUS_UI_ERR_UNSUPPORTED);
    g_host.ui.tree_abort(t);

    CHECK(g_host.ui.tree_begin(&g_host.cur_ui->pub, &t) == 0);
    CHECK(g_host.ui.navigation_page(t, 920u, &nav) == 0);
    CHECK(g_host.ui.text(t, 921u, &tx) == 0);
    vis = (struct canopus_ui_visual_v1)CANOPUS_UI_VISUAL_DEFAULT;
    vis.flags = CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT;
    vis.content_height = 10;
    CHECK(g_host.ui.node_set_visual(t, 921u, &vis) == CANOPUS_UI_ERR_ARGUMENT);
    st = (struct canopus_ui_style_v1)CANOPUS_UI_STYLE_DEFAULT;
    CHECK(g_host.ui.node_set_style(t, 921u, &st) == 0);
    g_host.ui.tree_abort(t);
}

static void test_readdir_semantics_and_errors(void)
{
    host_reset();
    host_activate();
    CHECK(load_entries() == 0);
    CHECK(s.count == 0u);
    CHECK(g_host.dir_close_calls == 1);

    host_reset();
    host_put_str("books/a.txt", "A");
    host_put_str("books/b.txt", "B");
    host_activate();
    CHECK(load_entries() == 0);
    CHECK(s.count == 2u);
    CHECK(strcmp(s.entries[0].name, "a.txt") == 0);
    CHECK(strcmp(s.entries[1].name, "b.txt") == 0);
    CHECK(g_host.dir_close_calls == 1);

    host_reset();
    host_put_str("books/a.txt", "A");
    host_put_str("books/b.txt", "B");
    host_activate();
    g_host.readdir_fail_after = 1;
    g_host.readdir_fail_code = CANOPUS_SVC_ERR_IO;
    CHECK(load_entries() == CANOPUS_SVC_ERR_IO);
    CHECK(s.count == 0u);
    CHECK(g_host.dir_close_calls == 1);
}

int main(void)
{
    test_publication();
    test_navigation_and_back();
    test_reader_progress_and_wakelock();
    test_cjk_chunks_and_bookmark_fallback();
    test_transfer_and_async_refresh();
    test_transfer_without_connect();
    test_folders_sorting_and_delete();
    test_ui_backend_capabilities();
    test_readdir_semantics_and_errors();
    puts("mireader host tests: PASS");
    return 0;
}
