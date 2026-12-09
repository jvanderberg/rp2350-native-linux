/*
 * util.c - buffers, SHA-1/Base64 for RFC 6455, Xauthority, X11 socket setup.
 */
#include "crystalx.h"

#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#ifdef __linux__
#include <sys/random.h>
#endif
#include <time.h>
#include <unistd.h>

uint16_t get_u16_le(const uint8_t *p)
{
    return (uint16_t)p[0] | ((uint16_t)p[1] << 8);
}

uint32_t get_u32_le(const uint8_t *p)
{
    return (uint32_t)p[0]
         | ((uint32_t)p[1] << 8)
         | ((uint32_t)p[2] << 16)
         | ((uint32_t)p[3] << 24);
}

void put_u32_le(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)(v & 0xff);
    p[1] = (uint8_t)((v >> 8) & 0xff);
    p[2] = (uint8_t)((v >> 16) & 0xff);
    p[3] = (uint8_t)((v >> 24) & 0xff);
}

void buf_free(struct buf *b)
{
    free(b->data);
    b->data = NULL;
    b->len = b->off = b->cap = 0;
}

void buf_compact(struct buf *b)
{
    if (b->off == 0)
        return;
    if (b->off >= b->len) {
        b->off = b->len = 0;
        if (b->keep) {
            if (b->cap > WS_OUT_KEEP) {
                uint8_t *p = (uint8_t *)realloc(b->data, WS_OUT_KEEP);
                if (p) {
                    b->data = p;
                    b->cap = WS_OUT_KEEP;
                }
            }
        } else if (b->cap > BUF_SHRINK_AT) {
            free(b->data);
            b->data = NULL;
            b->cap = 0;
        }
        return;
    }
    if (b->off >= 4096 && b->off * 2 >= b->len) {
        size_t rem = b->len - b->off;
        memmove(b->data, b->data + b->off, rem);
        b->off = 0;
        b->len = rem;
    }
}

static int buf_reserve(struct buf *b, size_t extra)
{
    size_t need, ncap;
    uint8_t *p;

    if (b->off > 0 && b->off == b->len)
        b->off = b->len = 0;
    if (b->len - b->off + extra <= b->cap && b->len + extra > b->cap) {
        size_t rem = b->len - b->off;
        if (rem > 0)
            memmove(b->data, b->data + b->off, rem);
        b->off = 0;
        b->len = rem;
    }
    need = b->len + extra;
    if (need <= b->cap)
        return 0;
    ncap = b->cap ? b->cap : 512;
    while (ncap < need) {
        if (ncap > (size_t)-1 / 2)
            return -1;
        ncap *= 2;
    }
    p = (uint8_t *)realloc(b->data, ncap);
    if (!p)
        return -1;
    b->data = p;
    b->cap = ncap;
    return 0;
}

/* Make b's room for cap bytes now, and keep it while b lives. */
int buf_keep(struct buf *b, size_t cap)
{
    if (buf_reserve(b, cap) < 0)
        return -1;
    b->keep = 1;
    return 0;
}

int buf_append(struct buf *b, const void *src, size_t n)
{
    if (n == 0)
        return 0;
    if (buf_reserve(b, n) < 0)
        return -1;
    memcpy(b->data + b->len, src, n);
    b->len += n;
    return 0;
}

size_t buf_avail(const struct buf *b)
{
    return b->len - b->off;
}

int flush_buf(int fd, struct buf *b)
{
    while (buf_avail(b) > 0) {
        ssize_t w = write(fd, b->data + b->off, buf_avail(b));
        if (w < 0) {
            if (errno == EINTR)
                continue;
            if (errno == EAGAIN || errno == EWOULDBLOCK)
                return 0;
            return -1;
        }
        if (w == 0)
            return -1;
        b->off += (size_t)w;
    }
    buf_compact(b);
    return 0;
}

static uint32_t rol32(uint32_t v, unsigned n)
{
    return (v << n) | (v >> (32 - n));
}

static void sha1(const uint8_t *msg, size_t len, uint8_t out[20])
{
    uint32_t h[5] = {
        0x67452301u, 0xefcdab89u, 0x98badcfeu, 0x10325476u, 0xc3d2e1f0u
    };
    uint64_t bitlen = (uint64_t)len * 8u;
    size_t padded = ((len + 9u + 63u) / 64u) * 64u;
    uint8_t *buf = (uint8_t *)calloc(1, padded);
    size_t off;
    int i;

    if (!buf) {
        memset(out, 0, 20);
        return;
    }
    memcpy(buf, msg, len);
    buf[len] = 0x80;
    for (i = 0; i < 8; i++)
        buf[padded - 1 - (size_t)i] = (uint8_t)(bitlen >> (i * 8));

    for (off = 0; off < padded; off += 64) {
        uint32_t w[80];
        uint32_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4];
        for (i = 0; i < 16; i++) {
            const uint8_t *p = buf + off + (size_t)i * 4;
            w[i] = ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16)
                 | ((uint32_t)p[2] << 8)  | (uint32_t)p[3];
        }
        for (i = 16; i < 80; i++)
            w[i] = rol32(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
        for (i = 0; i < 80; i++) {
            uint32_t f, k, tmp;
            if (i < 20) {
                f = (b & c) | ((~b) & d);
                k = 0x5a827999u;
            } else if (i < 40) {
                f = b ^ c ^ d;
                k = 0x6ed9eba1u;
            } else if (i < 60) {
                f = (b & c) | (b & d) | (c & d);
                k = 0x8f1bbcdcu;
            } else {
                f = b ^ c ^ d;
                k = 0xca62c1d6u;
            }
            tmp = rol32(a, 5) + f + e + k + w[i];
            e = d; d = c; c = rol32(b, 30); b = a; a = tmp;
        }
        h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e;
    }
    free(buf);

    for (i = 0; i < 5; i++) {
        out[i * 4 + 0] = (uint8_t)(h[i] >> 24);
        out[i * 4 + 1] = (uint8_t)(h[i] >> 16);
        out[i * 4 + 2] = (uint8_t)(h[i] >> 8);
        out[i * 4 + 3] = (uint8_t)(h[i]);
    }
}

static void base64_encode(const uint8_t *in, size_t n, char *out)
{
    static const char tbl[] =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    size_t i = 0, j = 0;

    while (i < n) {
        uint32_t a = in[i++];
        uint32_t b = i < n ? in[i++] : 0;
        uint32_t c = i < n ? in[i++] : 0;
        uint32_t t = (a << 16) | (b << 8) | c;
        out[j++] = tbl[(t >> 18) & 63];
        out[j++] = tbl[(t >> 12) & 63];
        out[j++] = tbl[(t >> 6) & 63];
        out[j++] = tbl[t & 63];
    }
    if (n % 3 == 1) {
        out[j - 2] = '=';
        out[j - 1] = '=';
    } else if (n % 3 == 2) {
        out[j - 1] = '=';
    }
    out[j] = '\0';
}

void ws_accept_key(const char *client_key, char out[32])
{
    static const char guid[] = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    char combined[160];
    uint8_t digest[20];
    int n;

    n = snprintf(combined, sizeof combined, "%s%s", client_key, guid);
    if (n < 0 || (size_t)n >= sizeof combined)
        n = (int)strlen(combined);
    sha1((const uint8_t *)combined, (size_t)n, digest);
    base64_encode(digest, 20, out);
}

void set_nonblock_cloexec(int fd)
{
    int flags = fcntl(fd, F_GETFL, 0);
    if (flags >= 0)
        fcntl(fd, F_SETFL, flags | O_NONBLOCK);
    fcntl(fd, F_SETFD, FD_CLOEXEC);
}

void set_nodelay(int fd)
{
    int one = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
}

const char *base_name(const char *p)
{
    const char *s = strrchr(p, '/');
    return s ? s + 1 : p;
}

int file_exists(const char *path)
{
    struct stat st;
    return stat(path, &st) == 0 && S_ISREG(st.st_mode);
}

long monotonic_sec(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) == 0)
        return (long)ts.tv_sec;
    return (long)time(NULL);
}

int random_bytes(uint8_t *dst, size_t n)
{
    size_t got = 0;

#ifdef __linux__
    while (got < n) {
        ssize_t r = getrandom(dst + got, n - got, 0);
        if (r < 0) {
            if (errno == EINTR)
                continue;
            break;
        }
        got += (size_t)r;
    }
#endif
    if (got < n) {
        int fd = open("/dev/urandom", O_RDONLY | O_CLOEXEC);
        if (fd >= 0) {
            while (got < n) {
                ssize_t r = read(fd, dst + got, n - got);
                if (r < 0 && errno == EINTR)
                    continue;
                if (r <= 0)
                    break;
                got += (size_t)r;
            }
            close(fd);
        }
    }
    return got == n ? 0 : -1;
}

static int write_all_fd(int fd, const uint8_t *buf, size_t len)
{
    size_t off = 0;
    while (off < len) {
        ssize_t w = write(fd, buf + off, len - off);
        if (w < 0) {
            if (errno == EINTR)
                continue;
            return -1;
        }
        if (w == 0)
            return -1;
        off += (size_t)w;
    }
    return 0;
}

static int write_xauth_entry(int fd, const char *disp_str)
{
    static const char proto[] = "MIT-MAGIC-COOKIE-1";
    uint8_t rec[64];
    size_t dlen = strlen(disp_str);
    size_t off = 0;

    /* FamilyWild (0xffff), empty address, explicit display (or "" wildcard) */
    rec[off++] = 0xff; rec[off++] = 0xff;
    rec[off++] = 0x00; rec[off++] = 0x00;
    rec[off++] = (uint8_t)(dlen >> 8); rec[off++] = (uint8_t)(dlen & 0xff);
    if (dlen > 0) {
        memcpy(rec + off, disp_str, dlen);
        off += dlen;
    }
    rec[off++] = 0x00; rec[off++] = 18;
    memcpy(rec + off, proto, 18); off += 18;
    rec[off++] = 0x00; rec[off++] = 16;
    memcpy(rec + off, g_cookie, 16); off += 16;
    return write_all_fd(fd, rec, off);
}

int write_xauthority(void)
{
    int fd, d;
    mode_t old_umask;

    if (random_bytes(g_cookie, sizeof g_cookie) < 0)
        return -1;
    old_umask = umask(0077);
    snprintf(g_xauth_path, sizeof g_xauth_path, "/run/crystalx-web-XXXXXX");
    fd = mkstemp(g_xauth_path);
    if (fd < 0) {
        snprintf(g_xauth_path, sizeof g_xauth_path, "/tmp/crystalx-web-XXXXXX");
        fd = mkstemp(g_xauth_path);
    }
    umask(old_umask);
    if (fd < 0) {
        g_xauth_path[0] = '\0';
        return -1;
    }
    (void)fchmod(fd, 0600);
    /* Write explicit entries for :10..:99 (required by lib/x11.h) plus "" wildcard */
    for (d = 10; d < 100; d++) {
        char num[8];
        snprintf(num, sizeof num, "%d", d);
        if (write_xauth_entry(fd, num) < 0)
            goto fail;
    }
    if (write_xauth_entry(fd, "") < 0)
        goto fail;
    close(fd);
    return 0;
fail:
    close(fd);
    unlink(g_xauth_path);
    g_xauth_path[0] = '\0';
    return -1;
}

static int display_in_use(uint32_t d)
{
    int i, j;

    for (i = 0; i < MAX_WS; i++) {
        struct ws_session *s = g_ws[i];
        if (!s)
            continue;
        for (j = 0; j < MAX_TERMS; j++) {
            if (s->terms[j].active && s->terms[j].display == d)
                return 1;
        }
    }
    return 0;
}

int bind_x11_listener(uint32_t *out_display, char *out_path, size_t path_cap)
{
    uint32_t d;

    mkdir("/tmp/.X11-unix", 01777);

    for (d = 10; d < 100; d++) {
        struct sockaddr_un sa;
        int fd;

        if (display_in_use(d))
            continue;

        snprintf(out_path, path_cap, "/tmp/.X11-unix/X%u", (unsigned)d);
        memset(&sa, 0, sizeof sa);
        sa.sun_family = AF_UNIX;
        snprintf(sa.sun_path, sizeof sa.sun_path, "%s", out_path);

        fd = socket(AF_UNIX, SOCK_STREAM, 0);
        if (fd < 0)
            return -1;

        if (bind(fd, (struct sockaddr *)&sa, sizeof sa) < 0) {
            if (errno == EADDRINUSE) {
                int probe = socket(AF_UNIX, SOCK_STREAM, 0);
                int stale = 0;
                if (probe >= 0) {
                    set_nonblock_cloexec(probe);
                    if (connect(probe, (struct sockaddr *)&sa, sizeof sa) < 0 &&
                        (errno == ECONNREFUSED || errno == ENOENT)) {
                        stale = 1;
                    }
                    close(probe);
                }
                if (stale) {
                    unlink(out_path);
                    if (bind(fd, (struct sockaddr *)&sa, sizeof sa) == 0)
                        goto bound;
                }
            }
            close(fd);
            continue;
        }
bound:
        chmod(out_path, 0666);
        if (listen(fd, 8) < 0) {
            close(fd);
            unlink(out_path);
            continue;
        }
        set_nonblock_cloexec(fd);
        *out_display = d;
        return fd;
    }
    return -1;
}
