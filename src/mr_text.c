#include "mr_text.h"

static uint32_t decode(const uint8_t *s, uint32_t left, uint32_t *cp)
{
    uint32_t a, b, c, d;
    if (left == 0u) return 0u;
    a = s[0];
    if (a < 0x80u) { *cp = a; return 1u; }
    if (a >= 0xc2u && a <= 0xdfu && left >= 2u && (s[1] & 0xc0u) == 0x80u) {
        *cp = ((a & 0x1fu) << 6) | (s[1] & 0x3fu); return 2u;
    }
    if (a >= 0xe0u && a <= 0xefu && left >= 3u &&
        (s[1] & 0xc0u) == 0x80u && (s[2] & 0xc0u) == 0x80u) {
        b = s[1]; c = s[2];
        if ((a == 0xe0u && b < 0xa0u) || (a == 0xedu && b >= 0xa0u)) return 0u;
        *cp = ((a & 15u) << 12) | ((b & 63u) << 6) | (c & 63u); return 3u;
    }
    if (a >= 0xf0u && a <= 0xf4u && left >= 4u &&
        (s[1] & 0xc0u) == 0x80u && (s[2] & 0xc0u) == 0x80u &&
        (s[3] & 0xc0u) == 0x80u) {
        b = s[1]; c = s[2]; d = s[3];
        if ((a == 0xf0u && b < 0x90u) || (a == 0xf4u && b >= 0x90u)) return 0u;
        *cp = ((a & 7u) << 18) | ((b & 63u) << 12) | ((c & 63u) << 6) | (d & 63u);
        return 4u;
    }
    return 0u;
}

int32_t mr_text_page(const uint8_t *input, uint32_t input_len, uint32_t offset,
                     int input_is_final, char *output, uint32_t output_cap,
                     struct mr_text_page *page)
{
    uint32_t i = offset, out = 0u, cp, n;
    if (!input || !output || !page || offset > input_len || output_cap == 0u)
        return MR_TEXT_ARGUMENT;
    if (offset == 0u && input_len >= 3u && input[0] == 0xefu &&
        input[1] == 0xbbu && input[2] == 0xbfu) i = 3u;
    while (i < input_len) {
        n = decode(input + i, input_len - i, &cp);
        if (n == 0u) {
            if (!input_is_final && input_len - i < 4u) break;
            return MR_TEXT_ENCODING;
        }
        if (cp == 0u || (cp < 0x20u && cp != '\n' && cp != '\r' && cp != '\t'))
            return MR_TEXT_ENCODING;
        if (cp == '\r') {
            /* Keep a trailing CR for the next read so CRLF is never split. */
            if (i + 1u >= input_len && !input_is_final) break;
            if (out + 1u >= output_cap) break;
            output[out++] = '\n';
            i += (i + 1u < input_len && input[i + 1u] == '\n') ? 2u : 1u;
            continue;
        }
        if (cp == '\n') {
            if (out + 1u >= output_cap) break;
            output[out++] = '\n'; i += n; continue;
        }
        if (cp == '\t') {
            if (out + 1u >= output_cap) break;
            output[out++] = ' '; i += n; continue;
        }
        if (out + n >= output_cap) break;
        {
            uint32_t k;
            for (k = 0u; k < n; k++) output[out++] = (char)input[i + k];
        }
        i += n;
    }
    output[out] = 0;
    page->start = offset;
    page->end = i;
    page->output_len = out;
    if (out == 0u && i < input_len) return MR_TEXT_NOSPACE;
    return MR_TEXT_OK;
}

uint32_t mr_text_height(const char *text, uint32_t width, uint32_t font_px)
{
    uint32_t advance = font_px > 1u ? font_px / 2u : 1u;
    uint32_t lines = 1u, column = 0u, columns = width / advance;
    const uint8_t *p = (const uint8_t *)text;
    if (columns == 0u) columns = 1u;
    while (p && *p != 0u) {
        if (*p == '\n') { lines++; column = 0u; }
        else if ((*p & 0xc0u) != 0x80u) {
            column += *p < 0x80u ? 1u : 2u;
            if (column > columns) { lines++; column = 1u; }
        }
        p++;
    }
    return lines * (font_px + 8u);
}

uint32_t mr_fnv1a(const char *text)
{
    uint32_t h = 2166136261u;
    while (*text) { h ^= (uint8_t)*text++; h *= 16777619u; }
    return h;
}

int mr_text_is_txt(const char *path)
{
    uint32_t n = 0u;
    if (!path) return 0;
    while (path[n]) n++;
    return n >= 4u && path[n-4u] == '.' &&
        (path[n-3u] == 't' || path[n-3u] == 'T') &&
        (path[n-2u] == 'x' || path[n-2u] == 'X') &&
        (path[n-1u] == 't' || path[n-1u] == 'T');
}
