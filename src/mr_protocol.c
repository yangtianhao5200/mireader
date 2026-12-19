#include "mr_protocol.h"

static uint16_t get16(const uint8_t *p) { return (uint16_t)(p[0] | ((uint16_t)p[1] << 8)); }
static uint32_t get32(const uint8_t *p) { return (uint32_t)p[0] | ((uint32_t)p[1]<<8) | ((uint32_t)p[2]<<16) | ((uint32_t)p[3]<<24); }
static void put16(uint8_t *p, uint16_t v) { p[0]=(uint8_t)v; p[1]=(uint8_t)(v>>8); }
static void put32(uint8_t *p, uint32_t v) { p[0]=(uint8_t)v; p[1]=(uint8_t)(v>>8); p[2]=(uint8_t)(v>>16); p[3]=(uint8_t)(v>>24); }

uint32_t mr_crc32(uint32_t crc, const void *data, uint32_t len)
{
    const uint8_t *p = (const uint8_t *)data;
    uint32_t i, bit;
    crc = ~crc;
    for (i = 0u; i < len; i++) {
        crc ^= p[i];
        for (bit = 0u; bit < 8u; bit++) crc = (crc >> 1) ^ (0xedb88320u & (uint32_t)-(int32_t)(crc & 1u));
    }
    return ~crc;
}

int32_t mr_proto_decode(const void *data, uint32_t len, struct mr_proto_frame *out)
{
    const uint8_t *p = (const uint8_t *)data;
    uint32_t payload;
    if (!p || !out || len < MR_PROTO_HEADER || p[0] != 'M' || p[1] != 'R' ||
        p[2] != 'T' || p[3] != '1' || get16(p + 6) != MR_PROTO_HEADER)
        return MR_STATUS_FORMAT;
    payload = get16(p + 16);
    if (payload > MR_PROTO_PAYLOAD_MAX || len != MR_PROTO_HEADER + payload)
        return MR_STATUS_FORMAT;
    /* crc32(0, header[0..19] || payload) is not contiguous with the CRC field;
     * validate in two steps with the CRC bytes logically removed. */
    {
        uint32_t expected = get32(p + 20), actual;
        actual = mr_crc32(0u, p, 20u);
        actual = mr_crc32(actual, p + 24, payload);
        if (actual != expected) return MR_STATUS_CRC;
    }
    out->type = p[4]; out->flags = p[5]; out->session = get32(p + 8);
    out->offset = get32(p + 12); out->payload = p + 24; out->payload_len = (uint16_t)payload;
    return 0;
}

int32_t mr_proto_encode(uint8_t type, uint8_t flags, uint32_t session, uint32_t offset,
                        const void *payload, uint16_t payload_len,
                        void *out, uint32_t out_cap)
{
    uint8_t *p = (uint8_t *)out;
    uint32_t i, crc;
    if (!p || (payload_len && !payload) || payload_len > MR_PROTO_PAYLOAD_MAX ||
        out_cap < MR_PROTO_HEADER + payload_len) return -22;
    p[0]='M'; p[1]='R'; p[2]='T'; p[3]='1'; p[4]=type; p[5]=flags;
    put16(p+6, MR_PROTO_HEADER); put32(p+8, session); put32(p+12, offset);
    put16(p+16, payload_len); p[18]=0u; p[19]=0u;
    for (i=0u; i<payload_len; i++) p[24u+i]=((const uint8_t *)payload)[i];
    crc = mr_crc32(0u, p, 20u); crc = mr_crc32(crc, p+24, payload_len);
    put32(p+20, crc);
    return (int32_t)(MR_PROTO_HEADER + payload_len);
}

int32_t mr_proto_path(const char *path, uint32_t *out_len)
{
    uint32_t i=0u, segment=0u, start=0u;
    if (!path || !path[0] || path[0]=='/' || path[0]=='\\') return MR_STATUS_PATH;
    while (1) {
        char c = path[i];
        if ((c != 0 && (unsigned char)c < 0x20u) || c == '\\' || c == ':') return MR_STATUS_PATH;
        if (c=='/' || c==0) {
            uint32_t n=i-start;
            if (n==0u || (n==1u && path[start]=='.') ||
                (n==2u && path[start]=='.' && path[start+1u]=='.') ||
                (c=='/' && i>=254u)) return MR_STATUS_PATH;
            segment++;
            if (c==0) break;
            start=i+1u;
        }
        if (++i>255u) return MR_STATUS_PATH;
    }
    if (segment==0u || i<4u || path[i-4u]!='.' ||
        (path[i-3u]!='t'&&path[i-3u]!='T') ||
        (path[i-2u]!='x'&&path[i-2u]!='X') ||
        (path[i-1u]!='t'&&path[i-1u]!='T')) return MR_STATUS_PATH;
    if (out_len) *out_len=i;
    return MR_STATUS_OK;
}

int32_t mr_proto_ack(uint8_t status, uint32_t session, uint32_t offset,
                     void *out, uint32_t out_cap)
{
    uint8_t body[8];
    body[0]=status; body[1]=0u; body[2]=0u; body[3]=0u; put32(body+4,offset);
    return mr_proto_encode(MR_PROTO_ACK,0u,session,offset,body,8u,out,out_cap);
}
