/*
 * ws.c - WebSocket framing, PTY shell spawning, and X11 socket multiplexing.
 */
#include "crystalx.h"

#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>

static int ws_append_hdr(struct buf *out, uint8_t opcode, size_t len)
{
    uint8_t hdr[10];
    size_t hlen = 0;

    hdr[hlen++] = (uint8_t)(0x80 | (opcode & 0x0f));
    if (len < 126) {
        hdr[hlen++] = (uint8_t)len;
    } else if (len <= 0xffffu) {
        hdr[hlen++] = 126;
        hdr[hlen++] = (uint8_t)((len >> 8) & 0xff);
        hdr[hlen++] = (uint8_t)(len & 0xff);
    } else {
        uint64_t l64 = (uint64_t)len;
        int i;
        hdr[hlen++] = 127;
        for (i = 7; i >= 0; i--)
            hdr[hlen++] = (uint8_t)((l64 >> (i * 8)) & 0xff);
    }
    return buf_append(out, hdr, hlen);
}

int ws_queue_frame(struct ws_session *s, uint8_t opcode,
                   const uint8_t *payload, size_t len)
{
    if (buf_avail(&s->out) + len + 10 > WS_MAX_OUT)
        return -1;
    if (ws_append_hdr(&s->out, opcode, len) < 0)
        return -1;
    if (len > 0 && buf_append(&s->out, payload, len) < 0)
        return -1;
    return 0;
}

void ws_send_u32(struct ws_session *s, uint8_t tag, uint32_t a)
{
    uint8_t msg[5];
    msg[0] = tag;
    put_u32_le(msg + 1, a);
    if (ws_queue_frame(s, 0x2, msg, sizeof msg) < 0)
        s->closing = 1;
}

void ws_send_u32_u32(struct ws_session *s, uint8_t tag, uint32_t a, uint32_t b)
{
    uint8_t msg[9];
    msg[0] = tag;
    put_u32_le(msg + 1, a);
    put_u32_le(msg + 5, b);
    if (ws_queue_frame(s, 0x2, msg, sizeof msg) < 0)
        s->closing = 1;
}

void ws_send_u32_bytes(struct ws_session *s, uint8_t tag, uint32_t id,
                       const uint8_t *data, size_t n)
{
    uint8_t prefix[5];
    size_t total = 5 + n;

    if (buf_avail(&s->out) + total + 10 > WS_MAX_OUT) {
        s->closing = 1;
        return;
    }
    prefix[0] = tag;
    put_u32_le(prefix + 1, id);
    if (ws_append_hdr(&s->out, 0x2, total) < 0 ||
        buf_append(&s->out, prefix, sizeof prefix) < 0 ||
        (n > 0 && buf_append(&s->out, data, n) < 0)) {
        s->closing = 1;
    }
}

void x11_close_slot(struct ws_session *s, struct x11_conn *x, int notify_ws)
{
    uint32_t cid;
    if (!x->active)
        return;
    cid = x->conn_id;
    if (x->fd >= 0)
        close(x->fd);
    buf_free(&x->out);
    x->fd = -1;
    x->active = 0;
    if (notify_ws && !s->closing)
        ws_send_u32(s, S_X11_CLOSE, cid);
}

void term_close_slot(struct ws_session *s, struct term_slot *t, int notify_ws)
{
    int i;
    uint32_t tid, disp;

    if (!t->active)
        return;
    tid = t->term_id;
    disp = t->display;

    if (t->ptm_fd >= 0) {
        close(t->ptm_fd);
        t->ptm_fd = -1;
    }
    if (t->pid > 0) {
        kill(-t->pid, SIGHUP);
        waitpid(t->pid, NULL, WNOHANG);
        t->pid = -1;
    }
    if (t->x_listen_fd >= 0) {
        close(t->x_listen_fd);
        t->x_listen_fd = -1;
    }
    if (t->x_sock_path[0]) {
        unlink(t->x_sock_path);
        t->x_sock_path[0] = '\0';
    }
    buf_free(&t->pty_out);
    t->active = 0;

    for (i = 0; i < MAX_X11; i++) {
        if (s->xconns[i].active && s->xconns[i].display == disp)
            x11_close_slot(s, &s->xconns[i], notify_ws);
    }

    if (notify_ws && !s->closing)
        ws_send_u32(s, S_TERM_CLOSED, tid);
}

void ws_destroy(struct ws_session *s)
{
    int i;
    if (!s)
        return;
    for (i = 0; i < MAX_TERMS; i++)
        if (s->terms[i].active)
            term_close_slot(s, &s->terms[i], 0);
    for (i = 0; i < MAX_X11; i++)
        if (s->xconns[i].active)
            x11_close_slot(s, &s->xconns[i], 0);
    if (s->fd >= 0)
        close(s->fd);
    buf_free(&s->in);
    buf_free(&s->out);
    buf_free(&s->frag);
    free(s);
}

static struct term_slot *find_term(struct ws_session *s, uint32_t term_id)
{
    int i;
    for (i = 0; i < MAX_TERMS; i++)
        if (s->terms[i].active && s->terms[i].term_id == term_id)
            return &s->terms[i];
    return NULL;
}

static struct x11_conn *find_x11(struct ws_session *s, uint32_t conn_id)
{
    int i;
    for (i = 0; i < MAX_X11; i++)
        if (s->xconns[i].active && s->xconns[i].conn_id == conn_id)
            return &s->xconns[i];
    return NULL;
}

static void handle_open_term(struct ws_session *s, uint32_t term_id,
                             uint16_t cols, uint16_t rows)
{
    struct term_slot *t = NULL;
    struct winsize ws;
    char pts_name[128], argv0[64], disp_env[32], x_path[64];
    int m = -1, xfd = -1, i;
    uint32_t display = 0;
    pid_t pid;

    if (find_term(s, term_id))
        return;
    for (i = 0; i < MAX_TERMS; i++) {
        if (!s->terms[i].active) {
            t = &s->terms[i];
            break;
        }
    }
    if (!t) {
        ws_send_u32(s, S_TERM_CLOSED, term_id);
        return;
    }

    if (cols < 2) cols = 80;
    if (rows < 1) rows = 24;

    x_path[0] = '\0';
    xfd = bind_x11_listener(&display, x_path, sizeof x_path);
    if (xfd < 0) {
        ws_send_u32(s, S_TERM_CLOSED, term_id);
        return;
    }

    m = posix_openpt(O_RDWR | O_NOCTTY);
    if (m < 0 || fcntl(m, F_SETFD, FD_CLOEXEC) < 0 ||
        grantpt(m) != 0 || unlockpt(m) != 0 || ptsname(m) == NULL) {
        if (m >= 0) close(m);
        close(xfd);
        unlink(x_path);
        ws_send_u32(s, S_TERM_CLOSED, term_id);
        return;
    }
    snprintf(pts_name, sizeof pts_name, "%s", ptsname(m));

    memset(&ws, 0, sizeof ws);
    ws.ws_col = cols;
    ws.ws_row = rows;
    snprintf(argv0, sizeof argv0, "-%s", base_name(g_shell));
    snprintf(disp_env, sizeof disp_env, ":%u", (unsigned)display);

    pid = fork();
    if (pid < 0) {
        close(m);
        close(xfd);
        unlink(x_path);
        ws_send_u32(s, S_TERM_CLOSED, term_id);
        return;
    }
    if (pid == 0) {
        int sl, fd;
        long maxfd;

        setsid();
        sl = open(pts_name, O_RDWR);
        if (sl < 0)
            _exit(127);
#ifdef TIOCSCTTY
        ioctl(sl, TIOCSCTTY, 0);
#endif
        ioctl(sl, TIOCSWINSZ, &ws);
        dup2(sl, 0);
        dup2(sl, 1);
        dup2(sl, 2);
        if (sl > 2)
            close(sl);
        maxfd = sysconf(_SC_OPEN_MAX);
        if (maxfd < 256)
            maxfd = 256;
        else if (maxfd > 1024)
            maxfd = 1024;
        for (fd = 3; fd < (int)maxfd; fd++)
            close(fd);

        signal(SIGCHLD, SIG_DFL);
        signal(SIGPIPE, SIG_DFL);
        signal(SIGHUP, SIG_DFL);
        signal(SIGTERM, SIG_DFL);
        signal(SIGINT, SIG_DFL);

        {
            const char *home = getenv("HOME");
            if (!home || !home[0] || strcmp(home, "/") == 0) {
                home = "/root";
                setenv("HOME", home, 1);
            }
            if (!getenv("USER"))
                setenv("USER", "root", 1);
            if (!getenv("LOGNAME"))
                setenv("LOGNAME", "root", 1);
            if (!getenv("PATH"))
                setenv("PATH", "/usr/sbin:/usr/bin:/sbin:/bin", 1);
            (void)chdir(home);
        }
        setenv("DISPLAY", disp_env, 1);
        if (g_xauth_path[0])
            setenv("XAUTHORITY", g_xauth_path, 1);
        setenv("TERM", "xterm-256color", 1);
        setenv("COLORTERM", "truecolor", 1);
        setenv("TERM_PROGRAM", "crystalX", 1);
        unsetenv("COLUMNS");
        unsetenv("LINES");

        execl(g_shell, argv0, (char *)NULL);
        execl("/bin/sh", "-sh", (char *)NULL);
        _exit(127);
    }

    ioctl(m, TIOCSWINSZ, &ws);
    set_nonblock_cloexec(m);

    memset(t, 0, sizeof *t);
    t->active = 1;
    t->term_id = term_id;
    t->display = display;
    t->ptm_fd = m;
    t->pid = pid;
    t->x_listen_fd = xfd;
    snprintf(t->x_sock_path, sizeof t->x_sock_path, "%s", x_path);

    ws_send_u32_u32(s, S_TERM_OPENED, term_id, display);
}

static void ws_handle_app_msg(struct ws_session *s, const uint8_t *msg, size_t len)
{
    if (len < 1)
        return;

    switch (msg[0]) {
    case C_OPEN_TERM:
        if (len >= 9)
            handle_open_term(s, get_u32_le(msg + 1), get_u16_le(msg + 5), get_u16_le(msg + 7));
        break;
    case C_TERM_INPUT:
        if (len > 5) {
            struct term_slot *t = find_term(s, get_u32_le(msg + 1));
            if (t) {
                size_t add = len - 5;
                if (buf_avail(&t->pty_out) + add > PEER_OUT_MAX ||
                    buf_append(&t->pty_out, msg + 5, add) < 0)
                    term_close_slot(s, t, 1);
            }
        }
        break;
    case C_TERM_RESIZE:
        if (len >= 9) {
            struct term_slot *t = find_term(s, get_u32_le(msg + 1));
            if (t && t->ptm_fd >= 0) {
                struct winsize ws;
                memset(&ws, 0, sizeof ws);
                ws.ws_col = get_u16_le(msg + 5);
                ws.ws_row = get_u16_le(msg + 7);
                if (ws.ws_col < 2) ws.ws_col = 2;
                if (ws.ws_row < 1) ws.ws_row = 1;
                ioctl(t->ptm_fd, TIOCSWINSZ, &ws);
            }
        }
        break;
    case C_CLOSE_TERM:
        if (len >= 5) {
            struct term_slot *t = find_term(s, get_u32_le(msg + 1));
            if (t)
                term_close_slot(s, t, 0);
        }
        break;
    case C_X11_DATA:
        if (len > 5) {
            struct x11_conn *x = find_x11(s, get_u32_le(msg + 1));
            if (x) {
                size_t add = len - 5;
                if (buf_avail(&x->out) + add > PEER_OUT_MAX ||
                    buf_append(&x->out, msg + 5, add) < 0)
                    x11_close_slot(s, x, 1);
            }
        }
        break;
    case C_X11_CLOSE:
        if (len >= 5) {
            struct x11_conn *x = find_x11(s, get_u32_le(msg + 1));
            if (x)
                x11_close_slot(s, x, 0);
        }
        break;
    default:
        break;
    }
}

void ws_parse_frames(struct ws_session *s)
{
    while (!s->closing) {
        const uint8_t *p = s->in.data + s->in.off;
        size_t avail = buf_avail(&s->in);
        uint8_t b0, b1, opcode, mask[4];
        int fin, masked;
        uint64_t plen;
        size_t hlen, i;
        uint8_t *payload;

        if (avail < 2)
            break;
        b0 = p[0];
        b1 = p[1];
        fin = (b0 & 0x80) != 0;
        opcode = b0 & 0x0f;
        masked = (b1 & 0x80) != 0;
        plen = b1 & 0x7f;
        hlen = 2;

        if (plen == 126) {
            if (avail < hlen + 2)
                break;
            plen = ((uint64_t)p[2] << 8) | (uint64_t)p[3];
            hlen += 2;
        } else if (plen == 127) {
            if (avail < hlen + 8)
                break;
            plen = 0;
            for (i = 0; i < 8; i++)
                plen = (plen << 8) | (uint64_t)p[2 + i];
            hlen += 8;
        }
        if (masked) {
            if (avail < hlen + 4)
                break;
            memcpy(mask, p + hlen, 4);
            hlen += 4;
        }
        if (plen > WS_MAX_FRAME) {
            s->closing = 1;
            break;
        }
        if (avail < hlen + (size_t)plen)
            break;

        payload = s->in.data + s->in.off + hlen;
        if (masked) {
            for (i = 0; i < (size_t)plen; i++)
                payload[i] ^= mask[i & 3];
        }
        s->in.off += hlen + (size_t)plen;

        if (opcode == 0x8) {
            ws_queue_frame(s, 0x8, NULL, 0);
            s->closing = 1;
            break;
        } else if (opcode == 0x9) {
            if (!fin || plen > 125 || ws_queue_frame(s, 0xa, payload, (size_t)plen) < 0) {
                s->closing = 1;
                break;
            }
        } else if (opcode == 0xa) {
            if (!fin || plen > 125) {
                s->closing = 1;
                break;
            }
        } else if (opcode == 0x1 || opcode == 0x2) {
            if (s->frag_opcode != 0) {
                /* RFC 6455: new data frame while a fragmented message is open */
                s->closing = 1;
                break;
            }
            if (fin) {
                if (opcode == 0x2)
                    ws_handle_app_msg(s, payload, (size_t)plen);
            } else {
                s->frag.off = s->frag.len = 0;
                s->frag_opcode = opcode;
                if (buf_append(&s->frag, payload, (size_t)plen) < 0 ||
                    s->frag.len > WS_MAX_FRAME) {
                    s->closing = 1;
                    break;
                }
            }
        } else if (opcode == 0x0 && s->frag_opcode != 0) {
            if (buf_append(&s->frag, payload, (size_t)plen) < 0 ||
                s->frag.len > WS_MAX_FRAME) {
                s->closing = 1;
                break;
            }
            if (fin) {
                uint8_t fop = s->frag_opcode;
                s->frag_opcode = 0;
                if (fop == 0x2)
                    ws_handle_app_msg(s, s->frag.data, s->frag.len);
                s->frag.off = s->frag.len = 0;
                buf_compact(&s->frag);
            }
        }
    }
    buf_compact(&s->in);
}

void accept_x11(struct ws_session *s, struct term_slot *t)
{
    for (;;) {
        int cfd = accept(t->x_listen_fd, NULL, NULL);
        int i, slot = -1;
        if (cfd < 0) {
            if (errno == EINTR)
                continue;
            break;
        }
        set_nonblock_cloexec(cfd);
        for (i = 0; i < MAX_X11; i++) {
            if (!s->xconns[i].active) {
                slot = i;
                break;
            }
        }
        if (slot < 0) {
            close(cfd);
            continue;
        }
        memset(&s->xconns[slot], 0, sizeof s->xconns[slot]);
        s->xconns[slot].active = 1;
        s->xconns[slot].conn_id = s->next_conn_id++;
        if (s->next_conn_id == 0)
            s->next_conn_id = 1;
        s->xconns[slot].display = t->display;
        s->xconns[slot].fd = cfd;
        ws_send_u32_u32(s, S_X11_OPEN, s->xconns[slot].conn_id, t->display);
    }
}
