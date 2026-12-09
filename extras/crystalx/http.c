/*
 * http.c - static file server (index.html, app.js, crystalx.wasm[.gz])
 * and RFC 6455 WebSocket upgrade on /ws.
 */
#include "crystalx.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <unistd.h>

void http_close(struct http_conn *h)
{
    if (h->fd >= 0)
        close(h->fd);
    if (h->file_fd >= 0)
        close(h->file_fd);
    h->fd = -1;
    h->file_fd = -1;
    h->state = HTTP_FREE;
    h->rlen = h->wlen = h->woff = 0;
}

static void http_send_error(struct http_conn *h, int code, const char *reason)
{
    int n = snprintf((char *)h->wbuf, sizeof h->wbuf,
                     "HTTP/1.1 %d %s\r\n"
                     "Content-Type: text/plain\r\n"
                     "Content-Length: %zu\r\n"
                     "Connection: close\r\n"
                     "\r\n%s\n",
                     code, reason, strlen(reason) + 1, reason);
    h->wlen = n > 0 ? (size_t)n : 0;
    h->woff = 0;
    h->file_fd = -1;
    h->state = HTTP_SEND_RESP;
}

static void http_send_unauthorized(struct http_conn *h)
{
    static const char body[] = "401 Unauthorized\n";
    int n = snprintf((char *)h->wbuf, sizeof h->wbuf,
                     "HTTP/1.1 401 Unauthorized\r\n"
                     "WWW-Authenticate: Basic realm=\"crystalX\"\r\n"
                     "Content-Type: text/plain\r\n"
                     "Content-Length: %zu\r\n"
                     "Cache-Control: no-store\r\n"
                     "Connection: close\r\n"
                     "\r\n%s",
                     sizeof(body) - 1, body);
    h->wlen = n > 0 ? (size_t)n : 0;
    h->woff = 0;
    h->file_fd = -1;
    h->state = HTTP_SEND_RESP;
}

static int ci_contains(const char *haystack, const char *needle)
{
    size_t nlen = strlen(needle);
    const char *p;

    if (nlen == 0)
        return 1;
    for (p = haystack; *p; p++)
        if (strncasecmp(p, needle, nlen) == 0)
            return 1;
    return 0;
}

int http_find_header(const char *req, size_t req_len, const char *name,
                       char *val, size_t val_cap)
{
    size_t nlen = strlen(name);
    const char *p = req;
    const char *end = req + req_len;

    while (p < end && *p != '\n')
        p++;
    if (p < end)
        p++;

    while (p < end) {
        const char *line_end = p;
        while (line_end < end && *line_end != '\r' && *line_end != '\n')
            line_end++;
        if (line_end == p)
            break;
        if ((size_t)(line_end - p) > nlen &&
            strncasecmp(p, name, nlen) == 0 && p[nlen] == ':') {
            const char *v = p + nlen + 1;
            const char *ve = line_end;
            size_t len;
            while (v < ve && (*v == ' ' || *v == '\t'))
                v++;
            while (ve > v && (ve[-1] == ' ' || ve[-1] == '\t'))
                ve--;
            len = (size_t)(ve - v);
            if (len >= val_cap)
                len = val_cap - 1;
            memcpy(val, v, len);
            val[len] = '\0';
            return 1;
        }
        p = line_end;
        if (p < end && *p == '\r') p++;
        if (p < end && *p == '\n') p++;
    }
    return 0;
}

static void upgrade_to_ws(struct http_conn *h, const char *ws_key, size_t hdr_end,
                          const char *new_sid)
{
    struct ws_session *s;
    char accept_val[32], cookie_hdr[128], resp[384];
    uint8_t hello[1 + 16 + 128];
    size_t hlen_host;
    int rn, slot = -1, i;

    for (i = 0; i < MAX_WS; i++) {
        if (!g_ws[i]) {
            slot = i;
            break;
        }
    }
    if (slot < 0) {
        http_send_error(h, 503, "Too Many Sessions");
        return;
    }

    s = (struct ws_session *)calloc(1, sizeof *s);
    if (!s || buf_keep(&s->out, WS_OUT_KEEP) < 0) {
        free(s);
        http_send_error(h, 500, "Out of Memory");
        return;
    }
    s->active = 1;
    s->fd = h->fd;
    s->next_conn_id = 1;
    for (i = 0; i < MAX_TERMS; i++) {
        s->terms[i].ptm_fd = -1;
        s->terms[i].x_listen_fd = -1;
        s->terms[i].pid = -1;
    }
    for (i = 0; i < MAX_X11; i++)
        s->xconns[i].fd = -1;

    set_nodelay(s->fd);

    cookie_hdr[0] = '\0';
    if (new_sid && new_sid[0]) {
        snprintf(cookie_hdr, sizeof cookie_hdr,
                 "Set-Cookie: crystalx_sid=%s; Path=/; HttpOnly; SameSite=Strict\r\n",
                 new_sid);
    }
    ws_accept_key(ws_key, accept_val);
    rn = snprintf(resp, sizeof resp,
                  "HTTP/1.1 101 Switching Protocols\r\n"
                  "Upgrade: websocket\r\n"
                  "Connection: Upgrade\r\n"
                  "Sec-WebSocket-Accept: %s\r\n"
                  "%s"
                  "\r\n",
                  accept_val, cookie_hdr);
    if (buf_append(&s->out, resp, (size_t)rn) < 0) {
        s->fd = -1;
        ws_destroy(s);
        http_send_error(h, 500, "Out of Memory");
        return;
    }

    hello[0] = S_HELLO;
    memcpy(hello + 1, g_cookie, 16);
    hlen_host = strlen(g_hostname);
    if (hlen_host > 120) hlen_host = 120;
    memcpy(hello + 17, g_hostname, hlen_host);
    ws_queue_frame(s, 0x2, hello, 17 + hlen_host);

    if (h->rlen > hdr_end) {
        if (buf_append(&s->in, h->rbuf + hdr_end, h->rlen - hdr_end) < 0) {
            s->fd = -1;
            ws_destroy(s);
            http_send_error(h, 500, "Out of Memory");
            return;
        }
    }

    g_ws[slot] = s;
    h->fd = -1;
    http_close(h);

    if (buf_avail(&s->in) > 0)
        ws_parse_frames(s);
}

/*
 * RFC 9110 §13.1.2 If-None-Match weak comparison across all If-None-Match
 * header lines in req[0..hdr_end]: matches "*" or any comma-separated quoted
 * entity-tag (stripping optional "W/" prefix) equal to opaque_tag.
 */
static int if_none_match_matches(const char *req, size_t hdr_end, const char *opaque_tag)
{
    const char *p = req;
    const char *end = req + hdr_end;
    size_t tag_len = strlen(opaque_tag);

    while (p < end && *p != '\n')
        p++;
    if (p < end)
        p++;

    while (p < end) {
        const char *line_end = p;
        while (line_end < end && *line_end != '\r' && *line_end != '\n')
            line_end++;
        if (line_end == p)
            break;
        if ((size_t)(line_end - p) > 14 &&
            strncasecmp(p, "If-None-Match:", 14) == 0) {
            const char *v = p + 14;
            while (v < line_end) {
                const char *tok_start, *tok_end;
                while (v < line_end && (*v == ' ' || *v == '\t' || *v == ','))
                    v++;
                if (v >= line_end)
                    break;
                if (*v == '*') {
                    const char *after = v + 1;
                    while (after < line_end && (*after == ' ' || *after == '\t'))
                        after++;
                    if (after == line_end || *after == ',')
                        return 1;
                }
                if (v + 2 <= line_end && v[0] == 'W' && v[1] == '/')
                    v += 2;
                if (v < line_end && *v == '"') {
                    tok_start = v;
                    v++;
                    while (v < line_end && *v != '"')
                        v++;
                    if (v < line_end && *v == '"') {
                        v++;
                        tok_end = v;
                        if ((size_t)(tok_end - tok_start) == tag_len &&
                            memcmp(tok_start, opaque_tag, tag_len) == 0)
                            return 1;
                    }
                } else {
                    while (v < line_end && *v != ',')
                        v++;
                }
            }
        }
        p = line_end;
        if (p < end && *p == '\r') p++;
        if (p < end && *p == '\n') p++;
    }
    return 0;
}

static void http_serve_asset(struct http_conn *h, size_t hdr_end, int is_head,
                             const char *filename, const char *ctype,
                             int gzipped, int vary_ae, const char *new_sid)
{
    char full[768], cookie_hdr[128], opaque_tag[64], etag[72];
    const char *vary_hdr = vary_ae ? "Vary: Accept-Encoding\r\n" : "";
    struct stat st;
    int fd, n;

    snprintf(full, sizeof full, "%s/%s", g_asset_dir, filename);
    fd = open(full, O_RDONLY);
    if (fd < 0) {
        http_send_error(h, 404, "Not Found");
        return;
    }
    if (fstat(fd, &st) < 0 || !S_ISREG(st.st_mode)) {
        close(fd);
        http_send_error(h, 404, "Not Found");
        return;
    }
    fcntl(fd, F_SETFD, FD_CLOEXEC);

    snprintf(opaque_tag, sizeof opaque_tag, "\"%llx-%llx%s\"",
             (unsigned long long)st.st_size, (unsigned long long)st.st_mtime,
             gzipped ? "-gz" : "");
    snprintf(etag, sizeof etag, "W/%s", opaque_tag);

    cookie_hdr[0] = '\0';
    if (new_sid && new_sid[0]) {
        snprintf(cookie_hdr, sizeof cookie_hdr,
                 "Set-Cookie: crystalx_sid=%s; Path=/; HttpOnly; SameSite=Strict\r\n",
                 new_sid);
    }
    if (if_none_match_matches(h->rbuf, hdr_end, opaque_tag)) {
        close(fd);
        n = snprintf((char *)h->wbuf, sizeof h->wbuf,
                     "HTTP/1.1 304 Not Modified\r\n"
                     "ETag: %s\r\n"
                     "%s"
                     "%s"
                     "Cache-Control: no-cache\r\n"
                     "Connection: close\r\n"
                     "\r\n",
                     etag, vary_hdr, cookie_hdr);
        h->wlen = n > 0 ? (size_t)n : 0;
        h->woff = 0;
        h->file_fd = -1;
        h->state = HTTP_SEND_RESP;
        return;
    }
    n = snprintf((char *)h->wbuf, sizeof h->wbuf,
                 "HTTP/1.1 200 OK\r\n"
                 "Content-Type: %s\r\n"
                 "%s"
                 "%s"
                 "%s"
                 "ETag: %s\r\n"
                 "Content-Length: %llu\r\n"
                 "Cache-Control: no-cache\r\n"
                 "Connection: close\r\n"
                 "\r\n",
                 ctype,
                 cookie_hdr,
                 gzipped ? "Content-Encoding: gzip\r\n" : "",
                 vary_hdr,
                 etag,
                 (unsigned long long)st.st_size);
    h->wlen = n > 0 ? (size_t)n : 0;
    h->woff = 0;
    if (is_head) {
        close(fd);
        h->file_fd = -1;
    } else {
        h->file_fd = fd;
    }
    h->state = HTTP_SEND_RESP;
}

static void http_process_request(struct http_conn *h, size_t hdr_end)
{
    char method[16], target[256];
    char new_sid[AUTH_TOKEN_HEX + 1];
    char *q;
    int is_head, is_ws;
    enum auth_result ar;

    if (sscanf(h->rbuf, "%15s %255s", method, target) != 2) {
        http_send_error(h, 400, "Bad Request");
        return;
    }
    is_head = strcmp(method, "HEAD") == 0;
    if (strcmp(method, "GET") != 0 && !is_head) {
        http_send_error(h, 405, "Method Not Allowed");
        return;
    }
    q = strchr(target, '?');
    if (q)
        *q = '\0';

    is_ws = strcmp(target, "/ws") == 0;
    ar = auth_check(h->rbuf, hdr_end, is_ws, new_sid);
    if (ar == AUTH_FORBIDDEN) {
        http_send_error(h, 403, "Forbidden");
        return;
    }
    if (ar != AUTH_OK) {
        http_send_unauthorized(h);
        return;
    }

    if (is_ws) {
        char upg[64], key[128];
        if (!is_head &&
            http_find_header(h->rbuf, hdr_end, "Upgrade", upg, sizeof upg) &&
            ci_contains(upg, "websocket") &&
            http_find_header(h->rbuf, hdr_end, "Sec-WebSocket-Key", key, sizeof key) &&
            key[0] != '\0') {
            upgrade_to_ws(h, key, hdr_end, new_sid);
            return;
        }
        http_send_error(h, 400, "WebSocket Upgrade Required");
        return;
    }

    if (strcmp(target, "/") == 0 || strcmp(target, "/index.html") == 0) {
        http_serve_asset(h, hdr_end, is_head, "index.html", "text/html; charset=utf-8", 0, 0, new_sid);
        return;
    }
    if (strcmp(target, "/app.js") == 0) {
        http_serve_asset(h, hdr_end, is_head, "app.js", "text/javascript; charset=utf-8", 0, 0, new_sid);
        return;
    }
    if (strcmp(target, "/crystalx.wasm") == 0) {
        char ae[128], gz_path[768];
        snprintf(gz_path, sizeof gz_path, "%s/crystalx.wasm.gz", g_asset_dir);
        if (http_find_header(h->rbuf, hdr_end, "Accept-Encoding", ae, sizeof ae) &&
            ci_contains(ae, "gzip") && file_exists(gz_path)) {
            http_serve_asset(h, hdr_end, is_head, "crystalx.wasm.gz", "application/wasm", 1, 1, new_sid);
            return;
        }
        http_serve_asset(h, hdr_end, is_head, "crystalx.wasm", "application/wasm", 0, 1, new_sid);
        return;
    }
    if (strcmp(target, "/crystalx.wasm.gz") == 0) {
        http_serve_asset(h, hdr_end, is_head, "crystalx.wasm.gz", "application/wasm", 1, 0, new_sid);
        return;
    }

    http_send_error(h, 404, "Not Found");
}

void http_on_read(struct http_conn *h)
{
    ssize_t r;
    size_t i;

    if (h->rlen >= sizeof(h->rbuf) - 1) {
        http_send_error(h, 413, "Request Too Large");
        return;
    }
    r = read(h->fd, h->rbuf + h->rlen, sizeof(h->rbuf) - 1 - h->rlen);
    if (r < 0) {
        if (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR)
            return;
        http_close(h);
        return;
    }
    if (r == 0) {
        http_close(h);
        return;
    }
    h->rlen += (size_t)r;
    h->last_active = monotonic_sec();
    h->rbuf[h->rlen] = '\0';

    for (i = 0; i + 3 < h->rlen; i++) {
        if (h->rbuf[i] == '\r' && h->rbuf[i + 1] == '\n' &&
            h->rbuf[i + 2] == '\r' && h->rbuf[i + 3] == '\n') {
            http_process_request(h, i + 4);
            return;
        }
    }
    if (h->rlen >= sizeof(h->rbuf) - 1)
        http_send_error(h, 431, "Header Too Large");
}

void http_on_write(struct http_conn *h)
{
    for (;;) {
        if (h->woff < h->wlen) {
            ssize_t w = write(h->fd, h->wbuf + h->woff, h->wlen - h->woff);
            if (w < 0) {
                if (errno == EINTR)
                    continue;
                if (errno == EAGAIN || errno == EWOULDBLOCK)
                    return;
                http_close(h);
                return;
            }
            h->woff += (size_t)w;
            h->last_active = monotonic_sec();
            if (h->woff < h->wlen)
                return;
        }
        if (h->file_fd >= 0) {
            ssize_t r = read(h->file_fd, h->wbuf, sizeof h->wbuf);
            if (r < 0) {
                if (errno == EINTR)
                    continue;
                http_close(h);
                return;
            }
            if (r == 0) {
                http_close(h);
                return;
            }
            h->wlen = (size_t)r;
            h->woff = 0;
            continue;
        }
        http_close(h);
        return;
    }
}

void http_reap_idle(void)
{
    long now = monotonic_sec();
    int i;

    for (i = 0; i < MAX_HTTP; i++) {
        if (g_http[i].state != HTTP_FREE &&
            now - g_http[i].last_active >= HTTP_TIMEOUT_S) {
            http_close(&g_http[i]);
        }
    }
}

void accept_http(int lfd)
{
    for (;;) {
        int cfd = accept(lfd, NULL, NULL);
        int i, placed = 0;
        if (cfd < 0) {
            if (errno == EINTR)
                continue;
            break;
        }
        set_nonblock_cloexec(cfd);
        for (i = 0; i < MAX_HTTP; i++) {
            if (g_http[i].state == HTTP_FREE) {
                memset(&g_http[i], 0, sizeof g_http[i]);
                g_http[i].state = HTTP_READ_REQ;
                g_http[i].fd = cfd;
                g_http[i].file_fd = -1;
                g_http[i].last_active = monotonic_sec();
                placed = 1;
                break;
            }
        }
        if (!placed)
            close(cfd);
    }
}
