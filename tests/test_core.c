#include <assert.h>
#include <stdio.h>
#include <string.h>
#include "mr_text.h"
#include "mr_protocol.h"

static void text_tests(void)
{
    char out[MR_TEXT_PAGE_MAX];struct mr_text_page p;
    char ascii[1500];char cjk[1200];int i;
    for(i=0;i<1499;i++) { ascii[i]='a'; }
    ascii[1499]=0;
    assert(mr_text_page((uint8_t*)ascii,1499,0,1,out,sizeof(out),&p)==0);
    assert(p.start==0&&p.end==MR_TEXT_PAGE_MAX-1u&&p.output_len==MR_TEXT_PAGE_MAX-1u);
    assert(out[p.output_len]==0);
    assert(mr_text_page((uint8_t*)ascii,1499,p.end,1,out,sizeof(out),&p)==0);
    assert(p.start==1023u&&p.end==1499u&&p.output_len==476u);

    /* Native labels wrap; chunking never splits a UTF-8 code point. */
    for(i=0;i<400;i++) memcpy(cjk+i*3,"中",3);
    {
        char joined[1200];uint32_t at=0u,total=0u;
        while(at<1200u){
            assert(mr_text_page((uint8_t*)cjk,1200,at,1,out,sizeof(out),&p)==0);
            assert(p.start==at&&p.end>at&&p.output_len>0u);
            assert(p.output_len%3u==0u);
            memcpy(joined+total,out,p.output_len);total+=p.output_len;at=p.end;
        }
        assert(total==1200u&&memcmp(joined,cjk,1200)==0);
    }
    {
        char small[16];
        assert(mr_text_page((uint8_t*)cjk,1200,0,0,small,sizeof(small),&p)==0);
        assert(p.output_len==15u&&p.end==15u);
    }
    {
        const char*s="\xef\xbb\xbf第一行\r\n第二行\tX";
        assert(mr_text_page((uint8_t*)s,strlen(s),0,1,out,sizeof(out),&p)==0);
        assert(p.start==0&&p.end==strlen(s));
        assert(strcmp(out,"第一行\n第二行 X")==0);
    }
    {
        const uint8_t bad[]={0xe4,0xb8};
        assert(mr_text_page(bad,2,0,1,out,sizeof(out),&p)==MR_TEXT_ENCODING);
        assert(mr_text_page(bad,2,0,0,out,sizeof(out),&p)==MR_TEXT_NOSPACE&&p.end==0);
    }
    {
        const char*s="abc";
        assert(mr_text_page((uint8_t*)s,3,1,1,out,sizeof(out),&p)==0);
        assert(p.start==1&&p.end==3&&strcmp(out,"bc")==0);
    }
    /* Height mirrors the 10 Pro host: advance=font/2, ASCII=1, CJK=2. */
    assert(mr_text_height("",304u,26u)==34u);
    assert(mr_text_height("abcdefghijklmnopqrstuvw",304u,26u)==34u); /* 23 cols */
    assert(mr_text_height("abcdefghijklmnopqrstuvwx",304u,26u)==68u);
    assert(mr_text_height("一二三四五六七八九十甲",304u,26u)==34u); /* 22 of 23 cols */
    assert(mr_text_height("一二三四五六七八九十甲乙",304u,26u)==68u);
    assert(mr_text_height("a\nb",304u,26u)==68u);
    assert(mr_text_is_txt("A.TXT"));assert(!mr_text_is_txt("a.epub"));
}

static void protocol_tests(void)
{
    uint8_t out[MR_PROTO_FRAME_MAX];struct mr_proto_frame f;int32_t n;
    assert(mr_crc32(0,"123456789",9)==0xcbf43926u);
    n=mr_proto_encode(MR_PROTO_DATA,0,7,456,"abc",3,out,sizeof(out));assert(n==27);
    assert(mr_proto_decode(out,n,&f)==0);assert(f.type==3&&f.session==7&&f.offset==456&&f.payload_len==3);
    out[26]^=1;assert(mr_proto_decode(out,n,&f)==MR_STATUS_CRC);out[26]^=1;
    out[8]^=1;assert(mr_proto_decode(out,n,&f)==MR_STATUS_CRC);out[8]^=1;
    n=mr_proto_ack(0,9,1024,out,sizeof(out));assert(n==32);assert(mr_proto_decode(out,n,&f)==0);
    assert(f.type==MR_PROTO_ACK&&f.payload[0]==0&&f.payload_len==8);
    assert(mr_proto_path("科幻/三体.txt",0)==0);assert(mr_proto_path("../x.txt",0)==MR_STATUS_PATH);
    assert(mr_proto_path("/x.txt",0)==MR_STATUS_PATH);assert(mr_proto_path("a//x.txt",0)==MR_STATUS_PATH);
    assert(mr_proto_path("x.epub",0)==MR_STATUS_PATH);assert(mr_proto_path("x.TXT",0)==0);
}
int main(void){text_tests();protocol_tests();puts("core tests: PASS");return 0;}
