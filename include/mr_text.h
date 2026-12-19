#ifndef MR_TEXT_H
#define MR_TEXT_H
#include <stdint.h>

/* 10 Pro native labels wrap and scroll themselves. A page snapshot still has a
 * bounded string arena (1536 bytes total), so one reader chunk keeps the text
 * payload at 1 KiB and leaves room for title, controls and error text. */
#define MR_TEXT_PAGE_MAX 1024u
#define MR_TEXT_READ_MAX 4096u

enum {
    MR_TEXT_OK = 0,
    MR_TEXT_ARGUMENT = -22,
    MR_TEXT_ENCODING = -84,
    MR_TEXT_NOSPACE = -28
};

struct mr_text_page {
    uint32_t start;
    uint32_t end;
    uint32_t output_len;
};

/* Extracts one valid UTF-8 chunk from input[offset..] for a native label.
 * No column/row wrapping is imposed: the 10 Pro label wraps natively. CRLF is
 * normalised to LF, tabs become one space, a UTF-8 BOM at offset 0 is skipped,
 * and code points are never split across chunks. */
int32_t mr_text_page(const uint8_t *input, uint32_t input_len, uint32_t offset,
                     int input_is_final, char *output, uint32_t output_cap,
                     struct mr_text_page *page);
/* Mirrors the 10 Pro host's native label height calculation (font_px advance
 * font/2, ASCII width 1, non-ASCII width 2, line height font_px + 8). */
uint32_t mr_text_height(const char *text, uint32_t width, uint32_t font_px);
uint32_t mr_fnv1a(const char *text);
int mr_text_is_txt(const char *path);

#endif
