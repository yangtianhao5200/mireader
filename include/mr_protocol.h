#ifndef MR_PROTOCOL_H
#define MR_PROTOCOL_H
#include <stdint.h>

#define MR_PROTO_HEADER 24u
#define MR_PROTO_FRAME_MAX 480u
#define MR_PROTO_PAYLOAD_MAX (MR_PROTO_FRAME_MAX - MR_PROTO_HEADER)
#define MR_PROTO_BEGIN_FIXED 8u
#define MR_PROTO_MAX_FILE (16u * 1024u * 1024u)

enum mr_proto_type {
    MR_PROTO_HELLO = 1, MR_PROTO_BEGIN = 2, MR_PROTO_DATA = 3,
    MR_PROTO_END = 4, MR_PROTO_ABORT = 5, MR_PROTO_ACK = 0x80
};
enum mr_proto_status {
    MR_STATUS_OK = 0, MR_STATUS_FORMAT = 1, MR_STATUS_PATH = 2,
    MR_STATUS_OFFSET = 3, MR_STATUS_SIZE = 4, MR_STATUS_CRC = 5,
    MR_STATUS_IO = 6, MR_STATUS_BUSY = 7, MR_STATUS_UNSUPPORTED = 8
};
struct mr_proto_frame {
    uint8_t type, flags;
    uint32_t session, offset;
    const uint8_t *payload;
    uint16_t payload_len;
};

uint32_t mr_crc32(uint32_t crc, const void *data, uint32_t len);
int32_t mr_proto_decode(const void *data, uint32_t len, struct mr_proto_frame *out);
int32_t mr_proto_encode(uint8_t type, uint8_t flags, uint32_t session, uint32_t offset,
                        const void *payload, uint16_t payload_len,
                        void *out, uint32_t out_cap);
int32_t mr_proto_path(const char *path, uint32_t *out_len);
int32_t mr_proto_ack(uint8_t status, uint32_t session, uint32_t offset,
                     void *out, uint32_t out_cap);

#endif
