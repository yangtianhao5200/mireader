#include "canopus_module_entry.h"
#include "canopus_ui.h"
#include "mr_text.h"
#include "mr_protocol.h"

#define MR_ID "mireader"
#define MR_LIBRARY "books"
#define MR_MAX_ENTRIES 64u
#define MR_PAGE_COUNT 6u
#define MR_PAGE_KEY(route) (100u + (route) * 100u)
#define MR_ON (CANOPUS_UI_NODE_FLAG_ENABLED | CANOPUS_UI_NODE_FLAG_VISIBLE)
#define MR_PAGE_WIDTH 328
#define MR_LIB_SCROLL_BASE 100000u
#define MR_LIB_SCROLL_HEIGHT 288
#define MR_LIB_ROW_WIDTH 320
#define MR_LIB_ROW_HEIGHT 96
#define MR_LIB_ROW_PITCH 104
#define MR_LIB_WINDOW 5u
#define MR_READER_SCROLL_BASE 1000u
#define MR_READER_SCROLL_HEIGHT 256
#define MR_READER_PAD 12
#define MR_READER_FONT_PX 26u
#define MR_READER_TEXT_WIDTH 304u
#define MR_ICON_PATH "/data/canopus/m.mireader/mireader_icon.bin"

enum { R_HOME = 0, R_LIBRARY, R_READER, R_TRANSFER, R_SETTINGS, R_DELETE };
enum {
    EV_CONTINUE=1, EV_LIBRARY, EV_TRANSFER, EV_SETTINGS, EV_BACK,
    EV_NEW_FOLDER, EV_MANAGE, EV_UP, EV_PREV_ITEMS, EV_NEXT_ITEMS,
    EV_PREV_PAGE, EV_NEXT_PAGE, EV_WAKE, EV_HAPTIC, EV_REFRESH,
    EV_DELETE_YES, EV_DELETE_CANCEL, EV_ITEM=100
};

struct mr_entry { char name[64]; uint8_t is_dir; };
static const struct canopus_context_v1 *s_ctx;
static struct canopus_ui_context_v1 *s_ui;
static struct {
    uint32_t route, item_first;
    int32_t list_scroll;
    uint32_t list_serial;
    char cwd[192], error[96], last_book[256];
    struct mr_entry entries[MR_MAX_ENTRIES];
    uint32_t count;
    uint8_t wake, haptic, managing;
} s;
static struct {
    char path[256], name[64], text[MR_TEXT_PAGE_MAX];
    uint8_t input[MR_TEXT_READ_MAX];
    uint32_t size, start, end, serial;
    int32_t scroll;
    int32_t wake_id;
} s_book;
static struct {
    int32_t fd;
    uint32_t session, total, received, crc, status;
    char target[256], temp[266], name[64];
} s_rx;
static char s_delete_path[256];
static char s_transfer_note[96];
static uint8_t s_ui_registered;
static uint8_t s_launcher_published;

static uint32_t slen(const char *x) { uint32_t n=0u; while (x && x[n]) n++; return n; }
static void scopy(char *d, uint32_t cap, const char *src)
{ uint32_t i=0u; if (!cap) return; while (src && src[i] && i+1u<cap) { d[i]=src[i]; i++; } d[i]=0; }
static int seq(const char *a,const char *b)
{ uint32_t i=0u; while(a[i]&&a[i]==b[i])i++; return (uint8_t)a[i]-(uint8_t)b[i]; }
static void sadd(char *d,uint32_t cap,const char *x)
{ uint32_t n=slen(d),i=0u; while(x&&x[i]&&n+1u<cap)d[n++]=x[i++]; d[n]=0; }
static void u32s(char *out,uint32_t v)
{ char r[12];uint32_t n=0u,i;do{r[n++]=(char)('0'+v%10u);v/=10u;}while(v);for(i=0u;i<n;i++)out[i]=r[n-1u-i];out[n]=0; }
static void hex8(char *out,uint32_t v)
{ const char h[]="0123456789abcdef";int i;for(i=7;i>=0;i--){out[i]=h[v&15u];v>>=4;}out[8]=0; }
static const char *base_name(const char *p)
{ const char *b=p;while(*p){if(*p=='/')b=p+1;p++;}return b; }
static void join(char *out,uint32_t cap,const char *a,const char *b)
{ scopy(out,cap,a);if(b&&b[0]){if(out[0]&&out[slen(out)-1u]!='/')sadd(out,cap,"/");sadd(out,cap,b);} }
static int32_t write_full(int32_t fd,const void *buf,uint32_t len)
{ const uint8_t*p=(const uint8_t*)buf;uint32_t n=0u;while(n<len){int32_t r=s_ctx->fs->write(s_ctx,fd,p+n,len-n);if(r<=0)return r?r:-5;n+=(uint32_t)r;}return 0; }
static int32_t ensure_dir(const char *path)
{ int32_t r=s_ctx->fs->mkdir(s_ctx,path);return r==CANOPUS_SVC_ERR_EXIST?0:r; }
static int32_t ensure_parents(const char *relative)
{ char p[256];uint32_t i,n=slen(relative);scopy(p,sizeof(p),MR_LIBRARY);
    for(i=0u;i<n;i++)if(relative[i]=='/'){uint32_t k,used=slen(p);if(used+i+2u>=sizeof(p))return -22;p[used]='/';for(k=0u;k<i;k++)p[used+1u+k]=relative[k];p[used+1u+i]=0;{int32_t r=ensure_dir(p);if(r<0)return r;}}
    return 0;
}
static int32_t make_book_path(char *out,uint32_t cap,const char *relative)
{ uint32_t n;if(mr_proto_path(relative,&n)!=0||n+6u>=cap)return -22;join(out,cap,MR_LIBRARY,relative);return 0; }
static void bookmark_key(char *out,const char *prefix,const char *path)
{ char h[9];hex8(h,mr_fnv1a(path));scopy(out,12,prefix);sadd(out,12,h); }
static void tick(void)
{ /* 10 Pro 3.101.043 implements the stock CLICK preset. */
  if(s.haptic&&s_ctx->haptics&&s_ctx->haptics->vibrate_preset)(void)s_ctx->haptics->vibrate_preset(s_ctx,CANOPUS_HAPTIC_CLICK); }

/* ---- native UI helpers ------------------------------------------------ */

static struct canopus_ui_layout_v1 layout_default(void)
{ struct canopus_ui_layout_v1 l = CANOPUS_UI_LAYOUT_DEFAULT; return l; }

static int32_t ui_set_layout(struct canopus_ui_tree_v1 *t, uint32_t key,
                             const struct canopus_ui_layout_v1 *l)
{ return s_ctx->ui->node_set_layout(t, key, l); }
static int32_t ui_set_style(struct canopus_ui_tree_v1 *t, uint32_t key,
                            const struct canopus_ui_style_v1 *st)
{ return s_ctx->ui->node_set_style(t, key, st); }
static int32_t ui_set_visual(struct canopus_ui_tree_v1 *t, uint32_t key,
                             const struct canopus_ui_visual_v1 *v)
{ return s_ctx->ui->node_set_visual(t, key, v); }

static int32_t ui_action(struct canopus_ui_tree_v1*t,uint32_t key,const char*a,const char*b,uint32_t ev,int enabled)
{ struct canopus_ui_action_row_props_v1 p={sizeof(p),a,slen(a),b,slen(b),ev,(uint32_t)(enabled?1:0)};return s_ctx->ui->action_row(t,key,&p); }
static int32_t ui_text(struct canopus_ui_tree_v1*t,uint32_t key,const char*x)
{ struct canopus_ui_text_props_v1 p={sizeof(p),x,slen(x),CANOPUS_UI_TEXT_BODY};return s_ctx->ui->text(t,key,&p); }
static int32_t ui_text_ex(struct canopus_ui_tree_v1*t,uint32_t key,const char*x,
                          uint16_t text_style,uint16_t font_px)
{
    struct canopus_ui_text_props_v1 p={sizeof(p),x,slen(x),text_style};
    struct canopus_ui_style_v1 st=CANOPUS_UI_STYLE_DEFAULT;
    struct canopus_ui_visual_v1 v=CANOPUS_UI_VISUAL_DEFAULT;
    int32_t rc=s_ctx->ui->text(t,key,&p);
    st.text_style=text_style;
    if(text_style==CANOPUS_UI_TEXT_DESCRIPTION)st.foreground=CANOPUS_UI_COLOR_TEXT_SECONDARY;
    else if(text_style==CANOPUS_UI_TEXT_WARNING)st.foreground=CANOPUS_UI_COLOR_WARNING;
    if(rc==0)rc=ui_set_style(t,key,&st);
    if(rc==0&&font_px){v.font_px=font_px;rc=ui_set_visual(t,key,&v);}
    return rc;
}
static int32_t ui_button(struct canopus_ui_tree_v1*t,uint32_t key,const char*x,uint32_t ev,int enabled)
{ struct canopus_ui_button_props_v1 p={sizeof(p),x,slen(x),ev,(uint32_t)(enabled?1:0)};return s_ctx->ui->button(t,key,&p); }
static int32_t ui_button_w(struct canopus_ui_tree_v1*t,uint32_t key,const char*x,uint32_t ev,int enabled,int16_t width)
{
    struct canopus_ui_layout_v1 l=layout_default();
    int32_t rc=ui_button(t,key,x,ev,enabled);
    if(rc==0){l.width=width;rc=ui_set_layout(t,key,&l);}
    return rc;
}
static int32_t ui_switch(struct canopus_ui_tree_v1*t,uint32_t key,const char*a,const char*b,uint32_t ev,int checked)
{ struct canopus_ui_switch_row_props_v1 p={sizeof(p),a,slen(a),b,slen(b),ev,(uint32_t)(checked?1:0),1u};return s_ctx->ui->switch_row(t,key,&p); }
static int32_t ui_section(struct canopus_ui_tree_v1*t,uint32_t key,const char*title)
{ struct canopus_ui_section_props_v1 p={sizeof(p),title,slen(title)};return s_ctx->ui->section(t,key,&p); }

/* A native SECTION card (or transparent row/column container when card == 0). */
static int32_t ui_section_box(struct canopus_ui_tree_v1*t,uint32_t key,const char*title,
                              int16_t width,int16_t height,int16_t padding,int16_t gap,
                              uint8_t axis,int card)
{
    struct canopus_ui_layout_v1 l=layout_default();
    struct canopus_ui_style_v1 st=CANOPUS_UI_STYLE_DEFAULT;
    struct canopus_ui_visual_v1 v=CANOPUS_UI_VISUAL_DEFAULT;
    int32_t rc=ui_section(t,key,title);
    l.width=width;l.height=height;l.gap=gap;l.axis=axis;
    l.padding_top=padding;l.padding_bottom=padding;l.padding_left=padding;l.padding_right=padding;
    if(card){st.background=CANOPUS_UI_COLOR_SURFACE_ALT;st.corner_radius=16;v.flags=CANOPUS_UI_VISUAL_FLAG_CLIP;}
    else {st.background=CANOPUS_UI_COLOR_TRANSPARENT;st.corner_radius=0;}
    if(rc==0)rc=ui_set_layout(t,key,&l);
    if(rc==0)rc=ui_set_style(t,key,&st);
    if(rc==0)rc=ui_set_visual(t,key,&v);
    return rc;
}
static int32_t ui_scroll_box(struct canopus_ui_tree_v1*t,uint32_t key,int16_t width,int16_t height,
                             int16_t padding,uint32_t content_height,int32_t scroll_y,int card)
{
    struct canopus_ui_component_props_v1 p={sizeof(p),"",0u,"",0u,0u,CANOPUS_UI_NODE_FLAG_VISIBLE,0,0,0,0,0u};
    struct canopus_ui_layout_v1 l=layout_default();
    struct canopus_ui_style_v1 st=CANOPUS_UI_STYLE_DEFAULT;
    struct canopus_ui_visual_v1 v=CANOPUS_UI_VISUAL_DEFAULT;
    int32_t rc=s_ctx->ui->component(t,key,CANOPUS_UI_NODE_SCROLL,&p);
    l.width=width;l.height=height;l.gap=0;
    l.padding_top=padding;l.padding_bottom=padding;l.padding_left=padding;l.padding_right=padding;
    if(card){st.background=CANOPUS_UI_COLOR_SURFACE_ALT;st.corner_radius=16;}
    else st.background=CANOPUS_UI_COLOR_TRANSPARENT;
    v.flags=CANOPUS_UI_VISUAL_FLAG_VIRTUAL_CONTENT|CANOPUS_UI_VISUAL_FLAG_CLIP;
    v.content_height=content_height;v.scroll_y=scroll_y;
    if(rc==0)rc=ui_set_layout(t,key,&l);
    if(rc==0)rc=ui_set_style(t,key,&st);
    if(rc==0)rc=ui_set_visual(t,key,&v);
    return rc;
}
static int32_t ui_progress(struct canopus_ui_tree_v1*t,uint32_t key,int32_t value,
                           int32_t minimum,int32_t maximum,int16_t width)
{
    struct canopus_ui_component_props_v1 p={sizeof(p),"",0u,"",0u,0u,CANOPUS_UI_NODE_FLAG_VISIBLE,
                                            value,minimum,maximum,0,0u};
    struct canopus_ui_layout_v1 l=layout_default();
    int32_t rc=s_ctx->ui->component(t,key,CANOPUS_UI_NODE_PROGRESS,&p);
    if(rc==0){l.width=width;rc=ui_set_layout(t,key,&l);}
    return rc;
}
static int32_t ui_image(struct canopus_ui_tree_v1*t,uint32_t key,const char*path,
                        int16_t width,int16_t height)
{
    struct canopus_ui_component_props_v1 p={sizeof(p),path,slen(path),"",0u,0u,
                                            CANOPUS_UI_NODE_FLAG_VISIBLE,0,0,0,0,1u};
    struct canopus_ui_layout_v1 l=layout_default();
    struct canopus_ui_visual_v1 v=CANOPUS_UI_VISUAL_DEFAULT;
    int32_t rc=s_ctx->ui->component(t,key,CANOPUS_UI_NODE_IMAGE,&p);
    l.width=width;l.height=height;
    v.image_fit=CANOPUS_UI_IMAGE_FIT_CONTAIN;
    if(rc==0)rc=ui_set_layout(t,key,&l);
    if(rc==0)rc=ui_set_visual(t,key,&v);
    return rc;
}
static int32_t ui_dialog(struct canopus_ui_tree_v1*t,uint32_t key,const char*title)
{
    struct canopus_ui_component_props_v1 p={sizeof(p),title,slen(title),"",0u,0u,
                                            CANOPUS_UI_NODE_FLAG_VISIBLE,0,0,0,0,0u};
    return s_ctx->ui->component(t,key,CANOPUS_UI_NODE_DIALOG,&p);
}

static int32_t render(const struct canopus_context_v1*,struct canopus_ui_context_v1*);

static int32_t load_entries(void)
{
    void*d;struct canopus_fs_dirent de;char path[256];uint32_t i,j;s.count=0u;
    join(path,sizeof(path),MR_LIBRARY,s.cwd);d=s_ctx->fs->opendir(s_ctx,path);if(!d)return -5;
    while(s.count<MR_MAX_ENTRIES){
        int32_t rc=s_ctx->fs->readdir(s_ctx,d,&de);
        /* Canopus FS contract: 0 = entry written, 1 = EOF, <0 = error. */
        if(rc>0)break;
        if(rc<0){(void)s_ctx->fs->closedir(s_ctx,d);s.count=0u;return rc;}
        if(de.name[0]=='.'||!de.name[0])continue;
        if(!de.is_dir&&!mr_text_is_txt(de.name))continue;
        scopy(s.entries[s.count].name,64,de.name);s.entries[s.count].is_dir=de.is_dir;s.count++;}
    (void)s_ctx->fs->closedir(s_ctx,d);
    for(i=0u;i<s.count;i++)for(j=i+1u;j<s.count;j++){
        int swap=(s.entries[i].is_dir<s.entries[j].is_dir)||(s.entries[i].is_dir==s.entries[j].is_dir&&seq(s.entries[i].name,s.entries[j].name)>0);
        if(swap){struct mr_entry x=s.entries[i];s.entries[i]=s.entries[j];s.entries[j]=x;}}
    {
        uint32_t max_first=s.count>MR_LIB_WINDOW?s.count-MR_LIB_WINDOW:0u;
        int32_t content=(int32_t)(s.count*MR_LIB_ROW_PITCH);
        int32_t max_scroll=content>MR_LIB_SCROLL_HEIGHT?content-MR_LIB_SCROLL_HEIGHT:0;
        uint32_t first;
        if(s.list_scroll<0)s.list_scroll=0;
        if(s.list_scroll>max_scroll)s.list_scroll=max_scroll;
        if(s.count==0u){s.list_scroll=0;s.item_first=0u;return 0;}
        first=(uint32_t)s.list_scroll/(uint32_t)MR_LIB_ROW_PITCH;
        if(first>max_first)first=max_first;
        s.item_first=first;
    }
    return 0;
}
static void library_reset_scroll(void)
{ s.list_scroll=0;s.item_first=0u;s.list_serial++; }
static uint32_t library_scroll_key(void)
{ return MR_LIB_SCROLL_BASE+(s.list_serial%1000000u); }

static int32_t open_reader(const char *relative)
{
    char path[288];struct canopus_fs_stat st;char key[12],saved[256];int32_t off,scroll;
    join(path,sizeof(path),MR_LIBRARY,relative);if(s_ctx->fs->stat(s_ctx,path,&st)<0||st.is_dir||st.size>MR_PROTO_MAX_FILE)return -2;
    scopy(s_book.path,sizeof(s_book.path),relative);scopy(s_book.name,sizeof(s_book.name),base_name(relative));
    s_book.size=st.size;s_book.start=0u;s_book.end=0u;s_book.scroll=0;s_book.text[0]=0;
    s_book.serial++;
    bookmark_key(key,"b_",relative);
    if(s_ctx->kv->get_string(s_ctx,key,saved,sizeof(saved))>=0&&seq(saved,relative)==0){
        bookmark_key(key,"o_",relative);off=s_ctx->kv->get_int(s_ctx,key,0);if(off>=0&&(uint32_t)off<st.size)s_book.start=(uint32_t)off;
        bookmark_key(key,"s_",relative);scroll=s_ctx->kv->get_int(s_ctx,key,0);if(scroll>0)s_book.scroll=scroll;
    }
    return 0;
}
static int32_t load_page(uint32_t offset)
{
    char path[288];int32_t fd,r,n;struct mr_text_page p;int final;
    join(path,sizeof(path),MR_LIBRARY,s_book.path);fd=s_ctx->fs->open(s_ctx,path,CANOPUS_FS_READ);if(fd<0)return fd;
    if(s_ctx->fs->seek(s_ctx,fd,offset,CANOPUS_FS_SEEK_SET)<0){s_ctx->fs->close(s_ctx,fd);return -5;}
    n=s_ctx->fs->read(s_ctx,fd,s_book.input,MR_TEXT_READ_MAX);s_ctx->fs->close(s_ctx,fd);if(n<0)return n;
    if(n==0&&offset<s_book.size)return -5;
    final=(offset+(uint32_t)n>=s_book.size);r=mr_text_page(s_book.input,(uint32_t)n,0u,final,s_book.text,sizeof(s_book.text),&p);
    if(r<0&&offset!=0u){s_book.start=0u;s_book.scroll=0;return load_page(0u);}if(r<0)return r;
    if(p.output_len==0u&&s_book.size!=0u)scopy(s_book.text,sizeof(s_book.text),"（空书籍）");
    else if(s_book.size==0u)scopy(s_book.text,sizeof(s_book.text),"（空书籍）");
    s_book.start=offset;s_book.end=offset+p.end;return 0;
}
static void save_progress(void)
{ char key[12];if(!s_book.path[0])return;bookmark_key(key,"b_",s_book.path);s_ctx->kv->set_string(s_ctx,key,s_book.path);
  bookmark_key(key,"o_",s_book.path);s_ctx->kv->set_int(s_ctx,key,(int32_t)s_book.start);
  bookmark_key(key,"s_",s_book.path);s_ctx->kv->set_int(s_ctx,key,s_book.scroll);
  scopy(s.last_book,sizeof(s.last_book),s_book.path);s_ctx->kv->set_string(s_ctx,"last_book",s.last_book); }
static void clear_last_book(const struct canopus_context_v1 *ctx)
{ s.last_book[0]=0;if(ctx&&ctx->kv)ctx->kv->set_string(ctx,"last_book",""); }
static void validate_last_book(const struct canopus_context_v1 *ctx)
{ char path[288];struct canopus_fs_stat st;if(!s.last_book[0]||!ctx||!ctx->fs)return;
  join(path,sizeof(path),MR_LIBRARY,s.last_book);
  if(ctx->fs->stat(ctx,path,&st)<0||st.is_dir)clear_last_book(ctx); }

/* Find the chunk start immediately before s_book.start. A chunk can consume
 * up to two input bytes per output byte (CRLF -> LF), so a 2 KiB window before
 * the current start plus bytes beyond it is enough to test every boundary. */
static int32_t previous_page(uint32_t *result)
{
    char path[288],out[MR_TEXT_PAGE_MAX];int32_t fd,n;uint32_t from,off;int final;
    if(s_book.start==0u)return -2;
    from=s_book.start>2u*MR_TEXT_PAGE_MAX?s_book.start-2u*MR_TEXT_PAGE_MAX:0u;
    join(path,sizeof(path),MR_LIBRARY,s_book.path);fd=s_ctx->fs->open(s_ctx,path,CANOPUS_FS_READ);if(fd<0)return fd;
    if(s_ctx->fs->seek(s_ctx,fd,(int64_t)from,CANOPUS_FS_SEEK_SET)<0){s_ctx->fs->close(s_ctx,fd);return -5;}
    n=s_ctx->fs->read(s_ctx,fd,s_book.input,MR_TEXT_READ_MAX);s_ctx->fs->close(s_ctx,fd);if(n<0)return n;
    if((uint32_t)n<=s_book.start-from)return -5;
    final=(from+(uint32_t)n>=s_book.size);
    for(off=0u;off<s_book.start-from;off++){
        struct mr_text_page p;int32_t r;
        if((s_book.input[off]&0xc0u)==0x80u)continue;
        r=mr_text_page(s_book.input,(uint32_t)n,off,final,out,sizeof(out),&p);
        if(r==0&&p.end>off&&p.end==s_book.start-from){*result=from+off;return 0;}
    }
    *result=0u;return 0;
}
static void release_wake_lock(void)
{
    if(s_book.wake_id>=0&&s_ctx&&s_ctx->display){s_ctx->display->release_wake_lock(s_ctx,s_book.wake_id);s_book.wake_id=-1;}
}
static void leave_reader(void)
{
    if(s_book.path[0])save_progress();
    release_wake_lock();
}
static void sync_reader_wake(const struct canopus_context_v1 *ctx)
{
    if(!ctx||!ctx->display)return;
    if(s.wake&&s.route==R_READER&&s_ui&&s_book.wake_id<0)
        s_book.wake_id=ctx->display->acquire_wake_lock(ctx,CANOPUS_WAKELOCK_SCREEN);
    else if((!s.wake||s.route!=R_READER||!s_ui)&&s_book.wake_id>=0)
        release_wake_lock();
}
static int32_t new_folder(void)
{
    char path[256],name[48],num[12];uint32_t i;int32_t r;
    for(i=0u;i<100u;i++){scopy(name,sizeof(name),"新建文件夹");if(i){u32s(num,i);sadd(name,sizeof(name)," ");sadd(name,sizeof(name),num);}
        join(path,sizeof(path),s.cwd,name);{char full[288];join(full,sizeof(full),MR_LIBRARY,path);r=s_ctx->fs->mkdir(s_ctx,full);}if(r==0)return 0;if(r!=CANOPUS_SVC_ERR_EXIST)return r;}
    return -17;
}

static void rx_close(int remove_temp)
{ if(s_rx.fd>=0){s_ctx->fs->close(s_ctx,s_rx.fd);s_rx.fd=-1;}if(remove_temp&&s_rx.temp[0])s_ctx->fs->remove(s_ctx,s_rx.temp); }
static void rx_ack(uint8_t status,uint32_t session,uint32_t offset)
{ uint8_t out[MR_PROTO_HEADER+8u];int32_t n=mr_proto_ack(status,session,offset,out,sizeof(out));if(n>0&&s_ctx->connect)(void)s_ctx->connect->send(s_ctx,CANOPUS_CONNECT_BINARY,out,(uint32_t)n); }
static void ui_post(const struct canopus_context_v1*ctx,void*user)
{ (void)user;if(s_ui&&s.route==R_TRANSFER)(void)render(ctx,s_ui); }
static void on_connect(const struct canopus_context_v1*ctx,uint32_t kind,const void*data,uint32_t len,void*user)
{
    struct mr_proto_frame f;uint8_t status=MR_STATUS_OK;(void)ctx;(void)user;if(kind!=CANOPUS_CONNECT_BINARY)return;
    if(mr_proto_decode(data,len,&f)!=0){rx_ack(MR_STATUS_FORMAT,0u,0u);return;}
    if(f.type==MR_PROTO_ABORT){if(f.session==s_rx.session)rx_close(1);s_rx.total=s_rx.received=0u;s_rx.status=MR_STATUS_OK;rx_ack(0,f.session,0u);goto post;}
    if(f.type==MR_PROTO_HELLO){rx_ack(0,f.session,1u);goto post;}
    if(f.type==MR_PROTO_BEGIN){
        uint32_t size,path_len;char relative[256];
        rx_close(1);s_rx.received=0u;s_rx.total=0u;s_rx.crc=0u;s_rx.session=f.session;
        if(f.payload_len<MR_PROTO_BEGIN_FIXED){status=MR_STATUS_FORMAT;goto done;}
        size=(uint32_t)f.payload[0]|((uint32_t)f.payload[1]<<8)|((uint32_t)f.payload[2]<<16)|((uint32_t)f.payload[3]<<24);
        path_len=(uint32_t)f.payload[4]|((uint32_t)f.payload[5]<<8);
        if(size>MR_PROTO_MAX_FILE||path_len==0u||path_len+8u!=f.payload_len||path_len>=sizeof(relative)){status=MR_STATUS_SIZE;goto done;}
        {uint32_t i;for(i=0u;i<path_len;i++)relative[i]=(char)f.payload[8u+i];relative[path_len]=0;}
        if(mr_proto_path(relative,0)!=0){status=MR_STATUS_PATH;goto done;}
        if(ensure_parents(relative)<0||make_book_path(s_rx.target,sizeof(s_rx.target),relative)<0){status=MR_STATUS_IO;goto done;}
        scopy(s_rx.name,sizeof(s_rx.name),base_name(relative));s_transfer_note[0]=0;
        s_rx.temp[0]=0;sadd(s_rx.temp,sizeof(s_rx.temp),s_rx.target);sadd(s_rx.temp,sizeof(s_rx.temp),".part");
        s_rx.fd=s_ctx->fs->open(s_ctx,s_rx.temp,CANOPUS_FS_WRITE|CANOPUS_FS_CREATE|CANOPUS_FS_TRUNC);
        if(s_rx.fd<0){status=MR_STATUS_IO;goto done;}s_rx.total=size;s_rx.received=0u;s_rx.status=0u;
    } else if(f.type==MR_PROTO_DATA){
        if(s_rx.fd<0||f.session!=s_rx.session){status=MR_STATUS_BUSY;goto done;}
        if(f.offset!=s_rx.received||f.offset+f.payload_len>s_rx.total){status=MR_STATUS_OFFSET;rx_close(1);goto done;}
        if(write_full(s_rx.fd,f.payload,f.payload_len)<0){status=MR_STATUS_IO;rx_close(1);goto done;}
        s_rx.crc=mr_crc32(s_rx.crc,f.payload,f.payload_len);s_rx.received+=f.payload_len;
    } else if(f.type==MR_PROTO_END){
        uint32_t expected;if(s_rx.fd<0||f.session!=s_rx.session||f.payload_len!=4u){status=MR_STATUS_FORMAT;goto done;}
        expected=(uint32_t)f.payload[0]|((uint32_t)f.payload[1]<<8)|((uint32_t)f.payload[2]<<16)|((uint32_t)f.payload[3]<<24);
        if(s_rx.received!=s_rx.total){status=MR_STATUS_SIZE;rx_close(1);goto done;}
        if(expected!=s_rx.crc){status=MR_STATUS_CRC;rx_close(1);goto done;}
        s_ctx->fs->sync(s_ctx,s_rx.fd);s_ctx->fs->close(s_ctx,s_rx.fd);s_rx.fd=-1;
        {char backup[266];scopy(backup,sizeof(backup),s_rx.target);sadd(backup,sizeof(backup),".bak");s_ctx->fs->remove(s_ctx,backup);
         if(s_ctx->fs->rename(s_ctx,s_rx.target,backup)<0&&s_ctx->fs->exists(s_ctx,s_rx.target)==1){status=MR_STATUS_IO;goto done;}
         if(s_ctx->fs->rename(s_ctx,s_rx.temp,s_rx.target)<0){s_ctx->fs->rename(s_ctx,backup,s_rx.target);status=MR_STATUS_IO;goto done;}
         s_ctx->fs->remove(s_ctx,backup);}
        s_rx.status=0u;scopy(s_transfer_note,sizeof(s_transfer_note),"接收完成 ");sadd(s_transfer_note,sizeof(s_transfer_note),s_rx.name);
        if(s_ctx->notify)(void)s_ctx->notify->post(s_ctx,"墨阅：传书完成",s_rx.name);
    } else status=MR_STATUS_FORMAT;
done:
    if(status){s_rx.status=status;rx_close(1);}if(f.type!=MR_PROTO_DATA)rx_ack(status,f.session,s_rx.received);
    if(f.type==MR_PROTO_DATA&&status)rx_ack(status,f.session,s_rx.received);
post:
    if(s_ui&&s_ctx->ui)(void)s_ctx->ui->post(s_ctx,ui_post,0);
}

static int32_t route_request(const struct canopus_context_v1 *ctx,
                             struct canopus_ui_context_v1 *ui,uint32_t target)
{
    int32_t rc;
    if(!s_ui||s_ui!=ui||!ctx||!ctx->ui||!ctx->ui->route)return CANOPUS_SVC_ERR_STATE;
    rc=ctx->ui->route(ctx,target);
    if(rc==0)s_ui=0;
    return rc;
}
static const char *route_title(void)
{
    return s.route==R_HOME?"墨阅":s.route==R_LIBRARY?(s.cwd[0]?base_name(s.cwd):"书库"):
        s.route==R_READER?(s_book.name[0]?s_book.name:"阅读"):s.route==R_TRANSFER?"接收书籍":
        s.route==R_SETTINGS?"阅读设置":"确认删除";
}
static uint32_t reader_scroll_key(void)
{ return MR_READER_SCROLL_BASE+(s_book.serial%1000000u); }

static int32_t render_home(struct canopus_ui_tree_v1 *t)
{
    int32_t rc=ui_section_box(t,10,"",MR_PAGE_WIDTH,104,12,12,CANOPUS_UI_AXIS_HORIZONTAL,1);
    if(rc==0)rc=ui_image(t,11,MR_ICON_PATH,72,72);
    if(rc==0)rc=ui_section_box(t,12,"",220,-1,0,2,CANOPUS_UI_AXIS_VERTICAL,0);
    if(rc==0)rc=ui_text_ex(t,13,"墨阅",CANOPUS_UI_TEXT_TITLE,0u);
    if(rc==0)rc=ui_text_ex(t,14,"把整本书装进腕间",CANOPUS_UI_TEXT_DESCRIPTION,0u);
    if(rc==0)rc=s_ctx->ui->end(t);
    if(rc==0)rc=s_ctx->ui->end(t);
    if(rc==0)rc=ui_action(t,20,"继续阅读",s.last_book[0]?base_name(s.last_book):"暂无阅读记录",EV_CONTINUE,s.last_book[0]);
    if(rc==0)rc=ui_action(t,21,"书库","TXT 书籍与文件夹",EV_LIBRARY,1);
    if(rc==0)rc=ui_action(t,22,"接收书籍","通过 AstroBox 无线传书",EV_TRANSFER,1);
    if(rc==0)rc=ui_action(t,23,"阅读设置","亮屏、振动与阅读偏好",EV_SETTINGS,1);
    if(rc==0&&s.error[0])rc=ui_text_ex(t,30,s.error,CANOPUS_UI_TEXT_WARNING,0u);
    return rc;
}
static int32_t render_library(struct canopus_ui_tree_v1 *t)
{
    int32_t rc=ui_section_box(t,10,"",MR_PAGE_WIDTH,96,0,4,CANOPUS_UI_AXIS_HORIZONTAL,0);
    if(rc==0&&s.cwd[0]){
        rc=ui_button_w(t,11,"上级",EV_UP,1,80);
        if(rc==0)rc=ui_button_w(t,12,"新建文件夹",EV_NEW_FOLDER,1,160);
        if(rc==0)rc=ui_button_w(t,13,s.managing?"完成":"管理",EV_MANAGE,1,80);
    }else if(rc==0){
        rc=ui_button_w(t,12,"新建文件夹",EV_NEW_FOLDER,1,244);
        if(rc==0)rc=ui_button_w(t,13,s.managing?"完成":"管理",EV_MANAGE,1,80);
    }
    if(rc==0)rc=s_ctx->ui->end(t);
    if(rc==0&&s.count>0u){
        uint32_t i,end=s.item_first+MR_LIB_WINDOW;if(end>s.count)end=s.count;
        rc=ui_scroll_box(t,library_scroll_key(),MR_PAGE_WIDTH,MR_LIB_SCROLL_HEIGHT,0,
                         s.count*MR_LIB_ROW_PITCH,s.list_scroll,1);
        for(i=s.item_first;rc==0&&i<end;i++){
            char label[80];struct canopus_ui_layout_v1 l=layout_default();struct canopus_ui_visual_v1 v=CANOPUS_UI_VISUAL_DEFAULT;
            scopy(label,sizeof(label),s.entries[i].is_dir?"[文件夹] ":"");sadd(label,sizeof(label),s.entries[i].name);
            rc=ui_action(t,1000u+i,label,s.managing?"点击确认删除":(s.entries[i].is_dir?"打开":"阅读"),EV_ITEM+i,1);
            l.width=MR_LIB_ROW_WIDTH;
            if(rc==0)rc=ui_set_layout(t,1000u+i,&l);
            v.flags=CANOPUS_UI_VISUAL_FLAG_ABSOLUTE;v.x=4;v.y=(int16_t)(i*(uint32_t)MR_LIB_ROW_PITCH);
            if(rc==0)rc=ui_set_visual(t,1000u+i,&v);
        }
        if(rc==0)rc=s_ctx->ui->end(t);
    }else if(rc==0){
        rc=ui_text_ex(t,30,"这里还没有书籍，请使用“接收书籍”或新建文件夹。",CANOPUS_UI_TEXT_DESCRIPTION,0u);
    }
    if(rc==0&&s.error[0])rc=ui_text_ex(t,31,s.error,CANOPUS_UI_TEXT_WARNING,0u);
    return rc;
}
static int32_t render_reader(struct canopus_ui_tree_v1 *t)
{
    const char *text=s_book.text[0]?s_book.text:"（空书籍）";
    uint32_t text_h=mr_text_height(text,MR_READER_TEXT_WIDTH,MR_READER_FONT_PX);
    uint32_t content_h=text_h+2u*MR_READER_PAD;
    int32_t max_scroll=(int32_t)content_h>MR_READER_SCROLL_HEIGHT?(int32_t)content_h-MR_READER_SCROLL_HEIGHT:0;
    uint32_t percent;
    int32_t rc;
    if(s_book.scroll<0)s_book.scroll=0;
    if(s_book.scroll>max_scroll)s_book.scroll=max_scroll;
    rc=ui_scroll_box(t,reader_scroll_key(),MR_PAGE_WIDTH,MR_READER_SCROLL_HEIGHT,MR_READER_PAD,
                     content_h,s_book.scroll,1);
    if(rc==0)rc=ui_text_ex(t,11,text,CANOPUS_UI_TEXT_BODY,MR_READER_FONT_PX);
    if(rc==0)rc=s_ctx->ui->end(t);
    percent=s_book.size?(s_book.end*100u)/s_book.size:100u;if(percent>100u)percent=100u;
    if(rc==0)rc=ui_progress(t,20,(int32_t)percent,0,100,MR_PAGE_WIDTH);
    if(rc==0)rc=ui_section_box(t,30,"",MR_PAGE_WIDTH,96,0,8,CANOPUS_UI_AXIS_HORIZONTAL,0);
    if(rc==0)rc=ui_button_w(t,31,"上一页",EV_PREV_PAGE,s_book.start>0u,160);
    if(rc==0)rc=ui_button_w(t,32,"下一页",EV_NEXT_PAGE,s_book.end<s_book.size,160);
    if(rc==0)rc=s_ctx->ui->end(t);
    if(rc==0&&s.error[0])rc=ui_text_ex(t,40,s.error,CANOPUS_UI_TEXT_WARNING,0u);
    return rc;
}
static int32_t render_transfer(struct canopus_ui_tree_v1 *t)
{
    int listening=s_ctx->connect?s_ctx->connect->remote_listening(s_ctx):0;
    const char *status=!s_ctx->connect?"当前固件未提供 CanopusConnect，无法无线传书":
        (listening>0?"传书工具已连接":"等待传书工具连接…");
    int32_t rc=ui_section_box(t,10,"",MR_PAGE_WIDTH,-1,12,4,CANOPUS_UI_AXIS_VERTICAL,1);
    if(rc==0)rc=ui_text_ex(t,11,status,CANOPUS_UI_TEXT_TITLE,0u);
    if(rc==0)rc=ui_text_ex(t,12,"在 AstroBox 中运行“墨阅传书”，选择 TXT 文件。支持 UTF-8 / GBK / UTF-16，工具会统一转换为 UTF-8。",CANOPUS_UI_TEXT_DESCRIPTION,0u);
    if(rc==0)rc=s_ctx->ui->end(t);
    if(rc==0&&s_rx.total){
        char info[128],num[12];
        scopy(info,sizeof(info),s_rx.name[0]?s_rx.name:"准备接收");sadd(info,sizeof(info),"  ");
        u32s(num,s_rx.received/1024u);sadd(info,sizeof(info),num);sadd(info,sizeof(info)," / ");
        u32s(num,s_rx.total/1024u);sadd(info,sizeof(info),num);sadd(info,sizeof(info)," KiB");
        rc=ui_section_box(t,20,"",MR_PAGE_WIDTH,-1,12,4,CANOPUS_UI_AXIS_VERTICAL,1);
        if(rc==0)rc=ui_text_ex(t,21,info,CANOPUS_UI_TEXT_BODY,0u);
        if(rc==0)rc=ui_progress(t,22,(int32_t)s_rx.received,0,(int32_t)s_rx.total,304);
        if(rc==0)rc=s_ctx->ui->end(t);
    }
    if(rc==0&&s_transfer_note[0])rc=ui_text_ex(t,30,s_transfer_note,CANOPUS_UI_TEXT_BODY,0u);
    if(rc==0&&s_rx.status)rc=ui_text_ex(t,31,"传输失败：请重试，原书未被覆盖。",CANOPUS_UI_TEXT_WARNING,0u);
    if(rc==0)rc=ui_button_w(t,40,"刷新状态",EV_REFRESH,1,MR_PAGE_WIDTH);
    if(rc==0&&s.error[0])rc=ui_text_ex(t,41,s.error,CANOPUS_UI_TEXT_WARNING,0u);
    return rc;
}
static int32_t render_settings(struct canopus_ui_tree_v1 *t)
{
    int32_t rc=ui_switch(t,1,"阅读时保持亮屏","仅阅读页生效",EV_WAKE,s.wake);
    if(rc==0)rc=ui_switch(t,2,"翻页振动","轻微触感反馈",EV_HAPTIC,s.haptic);
    if(rc==0)rc=ui_section_box(t,10,"原生阅读体验",MR_PAGE_WIDTH,-1,12,4,CANOPUS_UI_AXIS_VERTICAL,1);
    if(rc==0)rc=ui_text_ex(t,11,"正文使用 MiSans Medium 26 px 原生字体，自动换行并可流畅滚动。",CANOPUS_UI_TEXT_BODY,0u);
    if(rc==0)rc=ui_text_ex(t,12,"页面切换、列表滚动与右滑返回均由系统原生转场和手势驱动。",CANOPUS_UI_TEXT_BODY,0u);
    if(rc==0)rc=ui_text_ex(t,13,"翻页时使用系统触感反馈，阅读进度自动保存。",CANOPUS_UI_TEXT_BODY,0u);
    if(rc==0)rc=s_ctx->ui->end(t);
    if(rc==0&&s.error[0])rc=ui_text_ex(t,20,s.error,CANOPUS_UI_TEXT_WARNING,0u);
    return rc;
}
static int32_t render_delete(struct canopus_ui_tree_v1 *t)
{
    char msg[400];
    int32_t rc=ui_dialog(t,10,"删除确认");
    scopy(msg,sizeof(msg),s_delete_path);sadd(msg,sizeof(msg),"\n");
    if(s.error[0])sadd(msg,sizeof(msg),s.error);else sadd(msg,sizeof(msg),"此操作不可撤销。文件夹必须为空。");
    if(rc==0)rc=ui_text_ex(t,11,msg,CANOPUS_UI_TEXT_BODY,0u);
    if(rc==0)rc=ui_button(t,12,"取消",EV_DELETE_CANCEL,1);
    if(rc==0)rc=ui_button(t,13,"永久删除",EV_DELETE_YES,1);
    if(rc==0)rc=s_ctx->ui->end(t);
    return rc;
}

static int32_t render_page(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui)
{
    struct canopus_ui_tree_v1*t=0;struct canopus_ui_navigation_page_props_v1 p;
    struct canopus_ui_layout_v1 root=layout_default();
    const char*title=route_title();int32_t rc;
    root.padding_top=8;root.padding_bottom=8;root.padding_left=4;root.padding_right=4;
    root.gap=s.route==R_READER?6:8;
    rc=ctx->ui->tree_begin(ui,&t);if(rc<0)return rc;
    p.struct_size=sizeof(p);p.title=title;p.title_len=slen(title);
    rc=ctx->ui->navigation_page(t,MR_PAGE_KEY(s.route),&p);
    if(rc==0)rc=ui_set_layout(t,MR_PAGE_KEY(s.route),&root);
    if(rc==0){
        if(s.route==R_HOME)rc=render_home(t);
        else if(s.route==R_LIBRARY)rc=render_library(t);
        else if(s.route==R_READER)rc=render_reader(t);
        else if(s.route==R_TRANSFER)rc=render_transfer(t);
        else if(s.route==R_SETTINGS)rc=render_settings(t);
        else if(s.route==R_DELETE)rc=render_delete(t);
    }
    if(rc==0)rc=ctx->ui->end(t);
    if(rc==0)return ctx->ui->tree_commit(t);
    ctx->ui->tree_abort(t);return rc;
}
/* Minimal fallback keeps a route target creatable if a backend rejects the
 * full page snapshot; the module remains navigable instead of deadlocking. */
static int32_t render_fallback(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui)
{
    struct canopus_ui_tree_v1*t=0;struct canopus_ui_navigation_page_props_v1 p;int32_t rc;
    const char*title=route_title();
    rc=ctx->ui->tree_begin(ui,&t);if(rc<0)return rc;
    p.struct_size=sizeof(p);p.title=title;p.title_len=slen(title);
    rc=ctx->ui->navigation_page(t,MR_PAGE_KEY(s.route),&p);
    if(rc==0)rc=ui_text(t,1,"页面暂时无法完整显示，请返回后重试。");
    if(rc==0)rc=ctx->ui->end(t);
    if(rc==0)return ctx->ui->tree_commit(t);
    ctx->ui->tree_abort(t);return rc;
}
static int32_t render(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui)
{
    int32_t rc=render_page(ctx,ui);
    if(rc==0)return 0;
    return render_fallback(ctx,ui);
}

static int32_t on_open(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui,void*user)
{
    (void)user;s_ctx=ctx;s_ui=ui;s.route=R_HOME;s.cwd[0]=0;s.item_first=0u;s.list_scroll=0;s.list_serial=0u;
    s.count=0u;s.error[0]=0;s.managing=0;validate_last_book(ctx);return render(ctx,ui);
}
static int32_t on_resume(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui,uint32_t route,void*user)
{
    (void)user;
    if(route>=MR_PAGE_COUNT)return CANOPUS_UI_ERR_ARGUMENT;
    s_ctx=ctx;s_ui=ui;s.route=route;s.error[0]=0;
    if(route==R_HOME)validate_last_book(ctx);
    else if(route==R_LIBRARY){if(load_entries()<0)scopy(s.error,sizeof(s.error),"无法读取书库");}
    else if(route==R_READER)sync_reader_wake(ctx);
    return render(ctx,ui);
}
static void on_pause(const struct canopus_context_v1*ctx,uint32_t route,void*user)
{
    (void)ctx;(void)user;
    if(route==R_READER)leave_reader();else release_wake_lock();
    s_ui=0;
}
static int32_t on_back(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui,void*user)
{
    (void)ctx;(void)user;
    if(!s_ui||ui!=s_ui)return 0;
    /* Leave back unhandled so the 10 Pro firmware page stack owns the stock
     * pop animation, including completed right-swipe gestures on .043. */
    return 1;
}
static void on_close(const struct canopus_context_v1*ctx,void*user)
{
    (void)ctx;(void)user;
    if(s.route==R_READER)leave_reader();else release_wake_lock();
    s_ui=0;
}
static int32_t on_event(const struct canopus_context_v1*ctx,struct canopus_ui_context_v1*ui,const struct canopus_ui_event_v1*e,void*user)
{
    uint32_t id=e->event_id;(void)user;
    if(!s_ui||ui!=s_ui)return 0;
    if(e->type==CANOPUS_UI_EVENT_SCROLL){
        if(s.route==R_READER&&e->key==reader_scroll_key()){
            s_book.scroll=e->scroll_y;return 0;
        }
        if(s.route==R_LIBRARY&&e->key==library_scroll_key()){
            uint32_t max_first=s.count>MR_LIB_WINDOW?s.count-MR_LIB_WINDOW:0u;
            uint32_t first;
            s.list_scroll=e->scroll_y;
            if(s.count==0u)return 0;
            first=(uint32_t)s.list_scroll/(uint32_t)MR_LIB_ROW_PITCH;
            if(first>max_first)first=max_first;
            if(first!=s.item_first){s.item_first=first;return render(ctx,ui);}
            return 0;
        }
        return 0;
    }
    if(e->type!=CANOPUS_UI_EVENT_ACTIVATE&&e->type!=CANOPUS_UI_EVENT_VALUE_CHANGED&&e->type!=CANOPUS_UI_EVENT_LONG_PRESS)return 0;
    if(id>=EV_ITEM&&id<EV_ITEM+MR_MAX_ENTRIES&&s.route==R_LIBRARY){
        uint32_t idx=id-EV_ITEM;char rel[256],full[288];if(idx>=s.count)return -22;join(rel,sizeof(rel),s.cwd,s.entries[idx].name);
        if(e->type==CANOPUS_UI_EVENT_LONG_PRESS||s.managing){join(full,sizeof(full),MR_LIBRARY,rel);scopy(s_delete_path,sizeof(s_delete_path),full);
            s.error[0]=0;if(route_request(ctx,ui,R_DELETE)==0)return 0;scopy(s.error,sizeof(s.error),"无法打开确认页");return render(ctx,ui);}
        if(s.entries[idx].is_dir){scopy(s.cwd,sizeof(s.cwd),rel);library_reset_scroll();if(load_entries()<0)scopy(s.error,sizeof(s.error),"无法读取书库");return render(ctx,ui);}
        s.error[0]=0;
        if(open_reader(rel)==0&&load_page(s_book.start)==0){if(route_request(ctx,ui,R_READER)==0)return 0;scopy(s.error,sizeof(s.error),"无法打开阅读页");}
        else scopy(s.error,sizeof(s.error),"无法打开书籍");
    }else switch(id){
    case EV_CONTINUE:
        s.error[0]=0;
        if(open_reader(s.last_book)==0&&load_page(s_book.start)==0){if(route_request(ctx,ui,R_READER)==0)return 0;scopy(s.error,sizeof(s.error),"无法打开阅读页");}
        else scopy(s.error,sizeof(s.error),"无法打开书籍");
        break;
    case EV_LIBRARY:
        s.cwd[0]=0;s.managing=0;s.error[0]=0;library_reset_scroll();(void)load_entries();
        if(route_request(ctx,ui,R_LIBRARY)==0)return 0;
        scopy(s.error,sizeof(s.error),"无法打开书库");
        break;
    case EV_TRANSFER:
        s.error[0]=0;if(route_request(ctx,ui,R_TRANSFER)==0)return 0;scopy(s.error,sizeof(s.error),"无法打开接收页");break;
    case EV_SETTINGS:
        s.error[0]=0;if(route_request(ctx,ui,R_SETTINGS)==0)return 0;scopy(s.error,sizeof(s.error),"无法打开设置页");break;
    case EV_BACK:return on_back(ctx,ui,0);
    case EV_UP:{uint32_t n=slen(s.cwd);while(n&&s.cwd[n-1u]!='/')n--;if(n)n--;s.cwd[n]=0;library_reset_scroll();if(load_entries()<0)scopy(s.error,sizeof(s.error),"无法读取书库");break;}
    case EV_NEW_FOLDER:if(new_folder()<0)scopy(s.error,sizeof(s.error),"新建文件夹失败");else{s.error[0]=0;library_reset_scroll();(void)load_entries();}break;
    case EV_MANAGE:s.managing=(uint8_t)!s.managing;s.error[0]=0;break;
    case EV_PREV_ITEMS:case EV_NEXT_ITEMS:break;
    case EV_PREV_PAGE:{
        uint32_t p;
        if(previous_page(&p)==0&&load_page(p)==0){s_book.scroll=0;s_book.serial++;s.error[0]=0;save_progress();tick();}
        else scopy(s.error,sizeof(s.error),"无法读取上一页");
        break;}
    case EV_NEXT_PAGE:
        if(s_book.end<s_book.size){uint32_t next=s_book.end;if(load_page(next)==0){s_book.scroll=0;s_book.serial++;s.error[0]=0;save_progress();tick();}else scopy(s.error,sizeof(s.error),"无法读取下一页");}
        break;
    case EV_WAKE:s.wake=!s.wake;ctx->kv->set_bool(ctx,"wake",s.wake);sync_reader_wake(ctx);break;
    case EV_HAPTIC:s.haptic=!s.haptic;ctx->kv->set_bool(ctx,"haptic",s.haptic);tick();break;
    case EV_REFRESH:break;
    case EV_DELETE_YES:{
        struct canopus_fs_stat st;int32_t r=ctx->fs->stat(ctx,s_delete_path,&st);
        if(r==0){
            if(st.is_dir){
                if(!canopus_services_has(ctx,CANOPUS_SVC_FS,2)){scopy(s.error,sizeof(s.error),"当前固件不支持删除文件夹");break;}
                r=ctx->fs->rmdir(ctx,s_delete_path);
            }else r=ctx->fs->remove(ctx,s_delete_path);
        }
        if(r<0){scopy(s.error,sizeof(s.error),"删除失败：文件夹可能非空");break;}
        s.error[0]=0;s.managing=0;if(route_request(ctx,ui,R_LIBRARY)==0)return 0;scopy(s.error,sizeof(s.error),"已删除，但无法返回书库");break;}
    case EV_DELETE_CANCEL:
        s.error[0]=0;if(route_request(ctx,ui,R_LIBRARY)==0)return 0;scopy(s.error,sizeof(s.error),"无法返回书库");break;
    default:return 0;}
    return render(ctx,ui);
}

static const struct canopus_ui_entry_v1 s_entry={
    sizeof(s_entry),"墨阅",on_open,on_event,on_back,on_close,0,MR_PAGE_COUNT,on_resume,on_pause};
static int32_t prepare(const struct canopus_context_v1*ctx){(void)ctx;return 0;}
static int32_t activate(const struct canopus_context_v1*ctx)
{
    int32_t rc;
    if(!ctx->fs||!ctx->kv||!ctx->ui||!ctx->launcher)return CANOPUS_SVC_ERR_UNSUPPORTED;
    s_ctx=ctx;s_ui=0;s.route=R_HOME;s.cwd[0]=0;s.item_first=0u;s.list_scroll=0;s.list_serial=0u;
    s.count=0;s.error[0]=0;s.managing=0;
    s_rx.fd=-1;s_rx.session=s_rx.total=s_rx.received=s_rx.crc=s_rx.status=0u;
    s_rx.target[0]=0;s_rx.temp[0]=0;s_rx.name[0]=0;
    s_book.path[0]=0;s_book.name[0]=0;s_book.text[0]=0;s_book.size=0u;s_book.start=0u;s_book.end=0u;
    s_book.serial=0u;s_book.scroll=0;s_book.wake_id=-1;
    s_delete_path[0]=0;s_transfer_note[0]=0;
    s_ui_registered=0u;s_launcher_published=0u;
    s.wake=ctx->kv->get_bool(ctx,"wake",0);s.haptic=ctx->kv->get_bool(ctx,"haptic",1);
    if(ctx->kv->get_string(ctx,"last_book",s.last_book,sizeof(s.last_book))<0)s.last_book[0]=0;
    rc=ensure_dir(MR_LIBRARY);if(rc<0)return rc;
    if(canopus_services_has(ctx,CANOPUS_SVC_CONNECT,1)&&ctx->connect)(void)ctx->connect->listen(ctx,on_connect,0);
    return 0;
}
static int32_t deactivate(const struct canopus_context_v1*ctx)
{
    if(s.route==R_READER)leave_reader();else release_wake_lock();
    rx_close(1);
    if(ctx&&ctx->connect)ctx->connect->listen(ctx,0,0);
    if(ctx&&ctx->ui)ctx->ui->set_entry(ctx,0);
    s_ui=0;s_ctx=0;
    s_ui_registered=0u;s_launcher_published=0u;
    return 0;
}
static int32_t publish_native_app_stage(const struct canopus_context_v1*ctx,uint32_t stage)
{
    /* Stage 1 registers the managed multi-page UI entry; the Supervisor calls
     * stage 2 on the next UI heartbeat to publish the Launcher entry. Both
     * stages are idempotent because the Supervisor may retry or reactivate. */
    if(stage==1u){
        int32_t rc;
        if(!ctx||!ctx->ui||!ctx->ui->set_entry)return CANOPUS_SVC_ERR_UNSUPPORTED;
        rc=ctx->ui->set_entry(ctx,&s_entry);if(rc<0)return rc;
        s_ui_registered=1u;
        return 0;
    }
    if(stage==2u){
        struct canopus_app_entry_v1 e;int32_t rc;
        if(!ctx||!canopus_services_has(ctx,CANOPUS_SVC_LAUNCHER,1)||
           !ctx->launcher||!ctx->launcher->register_app)
            return CANOPUS_SVC_ERR_UNSUPPORTED;
        if(!s_ui_registered)return CANOPUS_SVC_ERR_STATE;
        if(s_launcher_published)return 0;
        e.struct_size=sizeof(e);e.label="墨阅";e.icon=MR_ICON_PATH;e.pages=0;e.page_count=0u;
        rc=ctx->launcher->register_app(ctx,&e);
        if(rc<0)return rc;
        s_launcher_published=1u;
        return 0;
    }
    return CANOPUS_SVC_ERR_ARGUMENT;
}
static int32_t query(struct canopus_status_writer_v1*w){(void)w;return 0;}
static const struct canopus_module_descriptor_v1 s_descriptor={
 sizeof(s_descriptor),CANOPUS_ABI_MAJOR,CANOPUS_ABI_MINOR,
 CANOPUS_FLAG_HAS_NATIVE_APP|CANOPUS_FLAG_REGISTERS_LAUNCHER_ENTRY|CANOPUS_FLAG_APP_UNREGISTER_REBOOT_REQUIRED|CANOPUS_FLAG_REQUIRES_UI_DISPATCHER,
 MR_ID,"1.1.0","native-txt-reader",CANOPUS_TARGET_ID,prepare,activate,deactivate,deactivate,query,0,publish_native_app_stage};
CANOPUS_MODULE_ENTRY(s_descriptor)
