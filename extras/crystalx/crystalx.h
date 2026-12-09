#ifndef CRYSTALX_WEB_H
#define CRYSTALX_WEB_H

#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif

#include <stddef.h>
#include <stdint.h>
#include <sys/types.h>

/* Wire protocol tags (matches crystalx src/web_proto.rs) */
#define C_OPEN_TERM   0x01  /* [u32 term_id][u16 cols][u16 rows] */
#define C_TERM_INPUT  0x02  /* [u32 term_id][bytes...] */
#define C_TERM_RESIZE 0x03  /* [u32 term_id][u16 cols][u16 rows] */
#define C_CLOSE_TERM  0x04  /* [u32 term_id] */
#define C_X11_DATA    0x05  /* [u32 conn_id][bytes...] */
#define C_X11_CLOSE   0x06  /* [u32 conn_id] */

#define S_HELLO       0x80  /* [16-byte cookie][optional UTF-8 host label] */
#define S_TERM_OPENED 0x81  /* [u32 term_id][u32 display] */
#define S_TERM_OUTPUT 0x82  /* [u32 term_id][bytes...] */
#define S_TERM_CLOSED 0x83  /* [u32 term_id] */
#define S_X11_OPEN    0x84  /* [u32 conn_id][u32 display] */
#define S_X11_DATA    0x85  /* [u32 conn_id][bytes...] */
#define S_X11_CLOSE   0x86  /* [u32 conn_id] */

#define MAX_HTTP      8
#define HTTP_TIMEOUT_S 15
#define PEER_OUT_MAX  (256 * 1024)
#define MAX_WS        8
#define MAX_TERMS     4
#define MAX_X11       16
#define HTTP_REQ_MAX  2048
#define FILE_CHUNK    4096
#define IO_CHUNK      4096
#define WS_MAX_FRAME  (1024 * 1024)
#define WS_MAX_OUT    (1024 * 1024)
/* Above this much waiting for the browser, a session's terminals and X
 * clients aren't read: they wait in write() for the link to catch up,
 * instead of the board buffering what the link can't carry. What is
 * waiting goes in a buffer of WS_OUT_KEEP, made when the session opens
 * and kept, so a busy session never asks for memory: when a game holds
 * nearly all of it, the buffer couldn't grow, and the session would close. */
#define WS_HIGH_WATER (16 * 1024)
#define WS_OUT_KEEP   (32 * 1024)
#define BUF_SHRINK_AT 32768
#define AUTH_TOKEN_HEX 32

struct buf {
    uint8_t *data;
    size_t len;
    size_t off;
    size_t cap;
    int keep;           /* not freed when empty (buf_keep) */
};

enum http_state {
    HTTP_FREE = 0,
    HTTP_READ_REQ,
    HTTP_SEND_RESP
};

struct http_conn {
    enum http_state state;
    int fd;
    long last_active;
    char rbuf[HTTP_REQ_MAX];
    size_t rlen;
    uint8_t wbuf[FILE_CHUNK];
    size_t wlen;
    size_t woff;
    int file_fd;
};

struct term_slot {
    int active;
    uint32_t term_id;
    uint32_t display;
    int ptm_fd;
    pid_t pid;
    int x_listen_fd;
    char x_sock_path[64];
    struct buf pty_out;
};

struct x11_conn {
    int active;
    uint32_t conn_id;
    uint32_t display;
    int fd;
    struct buf out;
};

struct ws_session {
    int active;
    int fd;
    int closing;
    struct buf in;
    struct buf out;
    uint8_t frag_opcode;
    struct buf frag;
    uint32_t next_conn_id;
    struct term_slot terms[MAX_TERMS];
    struct x11_conn xconns[MAX_X11];
};

extern char g_asset_dir[512];
extern char g_shell[256];
extern char g_hostname[128];
extern char g_xauth_path[128];
extern uint8_t g_cookie[16];
extern int g_no_auth;
extern struct http_conn g_http[MAX_HTTP];
extern struct ws_session *g_ws[MAX_WS];

/* util.c */
uint16_t get_u16_le(const uint8_t *p);
uint32_t get_u32_le(const uint8_t *p);
void put_u32_le(uint8_t *p, uint32_t v);
void buf_free(struct buf *b);
void buf_compact(struct buf *b);
int buf_keep(struct buf *b, size_t cap);
int buf_append(struct buf *b, const void *src, size_t n);
size_t buf_avail(const struct buf *b);
int flush_buf(int fd, struct buf *b);
void ws_accept_key(const char *client_key, char out[32]);
void set_nonblock_cloexec(int fd);
void set_nodelay(int fd);
const char *base_name(const char *p);
int file_exists(const char *path);
long monotonic_sec(void);
int random_bytes(uint8_t *dst, size_t n);
int write_xauthority(void);
int bind_x11_listener(uint32_t *out_display, char *out_path, size_t path_cap);

/* ws.c */
int ws_queue_frame(struct ws_session *s, uint8_t opcode, const uint8_t *payload, size_t len);
void ws_send_u32(struct ws_session *s, uint8_t tag, uint32_t a);
void ws_send_u32_u32(struct ws_session *s, uint8_t tag, uint32_t a, uint32_t b);
void ws_send_u32_bytes(struct ws_session *s, uint8_t tag, uint32_t id, const uint8_t *data, size_t n);
void ws_parse_frames(struct ws_session *s);
void ws_destroy(struct ws_session *s);
void term_close_slot(struct ws_session *s, struct term_slot *t, int notify_ws);
void x11_close_slot(struct ws_session *s, struct x11_conn *x, int notify_ws);
void accept_x11(struct ws_session *s, struct term_slot *t);

/* auth.c */
enum auth_result {
    AUTH_OK = 0,
    AUTH_DENY,
    AUTH_FORBIDDEN
};
enum auth_result auth_check(const char *req, size_t hdr_end, int is_ws,
                            char out_new_sid[AUTH_TOKEN_HEX + 1]);

/* http.c */
int http_find_header(const char *req, size_t req_len, const char *name,
                     char *val, size_t val_cap);
void http_close(struct http_conn *h);
void http_on_read(struct http_conn *h);
void http_on_write(struct http_conn *h);
void http_reap_idle(void);
void accept_http(int lfd);

#endif
