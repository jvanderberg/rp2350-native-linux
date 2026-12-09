/*
 * main.c - crystalx-web entry point and poll() loop.
 */
#include "crystalx.h"

#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

char g_asset_dir[512] = ".";
char g_shell[256] = "/bin/sh";
char g_hostname[128] = "device";
char g_xauth_path[128] = "";
uint8_t g_cookie[16];
int g_no_auth = 0;
struct http_conn g_http[MAX_HTTP];
struct ws_session *g_ws[MAX_WS];

static volatile sig_atomic_t g_stop = 0;

static void on_signal(int sig)
{
    (void)sig;
    g_stop = 1;
}

enum fd_kind {
    FD_LISTEN = 0,
    FD_HTTP,
    FD_WS,
    FD_PTY,
    FD_X_LISTEN,
    FD_X_CONN
};

struct fd_tag {
    enum fd_kind kind;
    int a;
    int b;
};

static void reap_children(void)
{
    pid_t pid;
    int i, j;

    while ((pid = waitpid(-1, NULL, WNOHANG)) > 0) {
        for (i = 0; i < MAX_WS; i++) {
            struct ws_session *s = g_ws[i];
            if (!s)
                continue;
            for (j = 0; j < MAX_TERMS; j++) {
                if (s->terms[j].active && s->terms[j].pid == pid)
                    s->terms[j].pid = -1;
            }
        }
    }
}

static void detect_asset_dir(const char *argv0)
{
    char cand[540];
    const char *slash;

    snprintf(cand, sizeof cand, "%s/index.html", g_asset_dir);
    if (file_exists(cand))
        return;

    slash = strrchr(argv0, '/');
    if (slash && slash > argv0) {
        size_t len = (size_t)(slash - argv0);
        if (len < sizeof g_asset_dir) {
            snprintf(cand, sizeof cand, "%.*s/index.html", (int)len, argv0);
            if (file_exists(cand)) {
                memcpy(g_asset_dir, argv0, len);
                g_asset_dir[len] = '\0';
                return;
            }
        }
    }
    if (file_exists("/usr/share/crystalx/index.html"))
        snprintf(g_asset_dir, sizeof g_asset_dir, "/usr/share/crystalx");
}

static void usage(const char *prog)
{
    fprintf(stderr,
            "usage: %s [-p port] [-b addr] [-d dir] [-s shell] [-A]\n"
            "  -p port   TCP port to listen on (default: 8080)\n"
            "  -b addr   bind address (default: 0.0.0.0)\n"
            "  -d dir    directory containing index.html, app.js, crystalx.wasm[.gz]\n"
            "  -s shell  shell for terminal tabs (default: $SHELL or /bin/sh)\n"
            "  -A        disable root password check against /etc/shadow\n",
            prog);
}

int main(int argc, char **argv)
{
    int port = 8080;
    const char *bind_addr = "0.0.0.0";
    int dir_explicit = 0, shell_explicit = 0;
    int opt, lfd, one = 1, i, j, rc_exit = 0;
    struct sockaddr_in sin;

    while ((opt = getopt(argc, argv, "p:b:d:s:Ah")) != -1) {
        switch (opt) {
        case 'p':
            port = atoi(optarg);
            if (port <= 0 || port > 65535) {
                fprintf(stderr, "invalid port: %s\n", optarg);
                return 1;
            }
            break;
        case 'b':
            bind_addr = optarg;
            break;
        case 'd':
            snprintf(g_asset_dir, sizeof g_asset_dir, "%s", optarg);
            dir_explicit = 1;
            break;
        case 's':
            snprintf(g_shell, sizeof g_shell, "%s", optarg);
            shell_explicit = 1;
            break;
        case 'A':
            g_no_auth = 1;
            break;
        case 'h':
        default:
            usage(argv[0]);
            return opt == 'h' ? 0 : 1;
        }
    }

    if (!dir_explicit)
        detect_asset_dir(argv[0]);
    if (!shell_explicit) {
        const char *env_sh = getenv("SHELL");
        if (env_sh && env_sh[0])
            snprintf(g_shell, sizeof g_shell, "%s", env_sh);
    }
    if (gethostname(g_hostname, sizeof g_hostname - 1) != 0 || g_hostname[0] == '\0')
        snprintf(g_hostname, sizeof g_hostname, "device");
    g_hostname[sizeof g_hostname - 1] = '\0';

    signal(SIGPIPE, SIG_IGN);
    signal(SIGINT, on_signal);
    signal(SIGTERM, on_signal);

    for (i = 0; i < MAX_HTTP; i++) {
        g_http[i].fd = -1;
        g_http[i].file_fd = -1;
    }

    if (write_xauthority() < 0) {
        fprintf(stderr, "crystalx-web: failed to write Xauthority\n");
        rc_exit = 1;
        goto cleanup;
    }

    lfd = socket(AF_INET, SOCK_STREAM, 0);
    if (lfd < 0) {
        perror("socket");
        rc_exit = 1;
        goto cleanup;
    }
    setsockopt(lfd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    memset(&sin, 0, sizeof sin);
    sin.sin_family = AF_INET;
    sin.sin_port = htons((uint16_t)port);
    if (inet_pton(AF_INET, bind_addr, &sin.sin_addr) != 1) {
        fprintf(stderr, "invalid bind address: %s\n", bind_addr);
        close(lfd);
        rc_exit = 1;
        goto cleanup;
    }
    if (bind(lfd, (struct sockaddr *)&sin, sizeof sin) < 0) {
        perror("bind");
        close(lfd);
        rc_exit = 1;
        goto cleanup;
    }
    if (listen(lfd, 8) < 0) {
        perror("listen");
        close(lfd);
        rc_exit = 1;
        goto cleanup;
    }
    set_nonblock_cloexec(lfd);

    fprintf(stderr, "crystalx-web: http://%s:%d/ (assets: %s, shell: %s)\n",
            bind_addr, port, g_asset_dir, g_shell);

    while (!g_stop) {
        static struct pollfd pfds[1 + MAX_HTTP + MAX_WS * (1 + 2 * MAX_TERMS + MAX_X11)];
        static struct fd_tag tags[1 + MAX_HTTP + MAX_WS * (1 + 2 * MAX_TERMS + MAX_X11)];
        nfds_t nfds = 0, k;
        int rc;

        pfds[nfds].fd = lfd;
        pfds[nfds].events = POLLIN;
        pfds[nfds].revents = 0;
        tags[nfds].kind = FD_LISTEN;
        nfds++;

        http_reap_idle();

        for (i = 0; i < MAX_HTTP; i++) {
            if (g_http[i].state == HTTP_FREE)
                continue;
            pfds[nfds].fd = g_http[i].fd;
            pfds[nfds].events = (g_http[i].state == HTTP_READ_REQ) ? POLLIN : POLLOUT;
            pfds[nfds].revents = 0;
            tags[nfds].kind = FD_HTTP;
            tags[nfds].a = i;
            nfds++;
        }

        for (i = 0; i < MAX_WS; i++) {
            struct ws_session *s = g_ws[i];
            short in;
            if (!s)
                continue;
            in = buf_avail(&s->out) < WS_HIGH_WATER ? POLLIN : 0;
            pfds[nfds].fd = s->fd;
            pfds[nfds].events = (short)(POLLIN | (buf_avail(&s->out) > 0 ? POLLOUT : 0));
            pfds[nfds].revents = 0;
            tags[nfds].kind = FD_WS;
            tags[nfds].a = i;
            nfds++;

            for (j = 0; j < MAX_TERMS; j++) {
                struct term_slot *t = &s->terms[j];
                if (!t->active)
                    continue;
                if (t->ptm_fd >= 0) {
                    pfds[nfds].fd = t->ptm_fd;
                    pfds[nfds].events = (short)(in | (buf_avail(&t->pty_out) > 0 ? POLLOUT : 0));
                    pfds[nfds].revents = 0;
                    tags[nfds].kind = FD_PTY;
                    tags[nfds].a = i;
                    tags[nfds].b = j;
                    nfds++;
                }
                if (t->x_listen_fd >= 0) {
                    pfds[nfds].fd = t->x_listen_fd;
                    pfds[nfds].events = POLLIN;
                    pfds[nfds].revents = 0;
                    tags[nfds].kind = FD_X_LISTEN;
                    tags[nfds].a = i;
                    tags[nfds].b = j;
                    nfds++;
                }
            }

            for (j = 0; j < MAX_X11; j++) {
                struct x11_conn *x = &s->xconns[j];
                if (!x->active || x->fd < 0)
                    continue;
                pfds[nfds].fd = x->fd;
                pfds[nfds].events = (short)(in | (buf_avail(&x->out) > 0 ? POLLOUT : 0));
                pfds[nfds].revents = 0;
                tags[nfds].kind = FD_X_CONN;
                tags[nfds].a = i;
                tags[nfds].b = j;
                nfds++;
            }
        }

        rc = poll(pfds, nfds, 500);
        if (rc < 0) {
            if (errno == EINTR)
                continue;
            perror("poll");
            break;
        }

        reap_children();

        for (k = 0; k < nfds && rc > 0; k++) {
            short rev = pfds[k].revents;
            struct fd_tag tag = tags[k];

            if (!rev)
                continue;

            switch (tag.kind) {
            case FD_LISTEN:
                if (rev & POLLIN)
                    accept_http(lfd);
                break;

            case FD_HTTP: {
                struct http_conn *h = &g_http[tag.a];
                if (h->state == HTTP_FREE)
                    break;
                if (rev & (POLLERR | POLLNVAL)) {
                    http_close(h);
                } else if (h->state == HTTP_READ_REQ && (rev & (POLLIN | POLLHUP))) {
                    http_on_read(h);
                } else if (h->state == HTTP_SEND_RESP && (rev & POLLOUT)) {
                    http_on_write(h);
                } else if (rev & POLLHUP) {
                    http_close(h);
                }
                break;
            }

            case FD_WS: {
                struct ws_session *s = g_ws[tag.a];
                if (!s)
                    break;
                if (rev & (POLLERR | POLLNVAL)) {
                    s->closing = 1;
                    break;
                }
                if (rev & POLLOUT) {
                    if (flush_buf(s->fd, &s->out) < 0) {
                        s->closing = 1;
                        break;
                    }
                }
                if (rev & (POLLIN | POLLHUP)) {
                    uint8_t tmp[IO_CHUNK];
                    ssize_t r = read(s->fd, tmp, sizeof tmp);
                    if (r > 0) {
                        if (buf_append(&s->in, tmp, (size_t)r) < 0)
                            s->closing = 1;
                        else
                            ws_parse_frames(s);
                    } else if (r == 0 || (errno != EAGAIN && errno != EWOULDBLOCK && errno != EINTR)) {
                        s->closing = 1;
                    }
                }
                break;
            }

            case FD_PTY: {
                struct ws_session *s = g_ws[tag.a];
                struct term_slot *t;
                if (!s || s->closing)
                    break;
                t = &s->terms[tag.b];
                if (!t->active)
                    break;
                if (rev & POLLOUT) {
                    if (flush_buf(t->ptm_fd, &t->pty_out) < 0) {
                        term_close_slot(s, t, 1);
                        break;
                    }
                }
                /* (poll's POLLIN is off above WS_HIGH_WATER, but other
                 * reads in the same pass can have passed it; gate POLLHUP
                 * reads too so s->out stays within WS_OUT_KEEP) */
                if ((rev & (POLLIN | POLLHUP | POLLERR)) &&
                    buf_avail(&s->out) < WS_HIGH_WATER) {
                    uint8_t tmp[IO_CHUNK];
                    ssize_t r = read(t->ptm_fd, tmp, sizeof tmp);
                    if (r > 0) {
                        ws_send_u32_bytes(s, S_TERM_OUTPUT, t->term_id, tmp, (size_t)r);
                    } else if (r == 0 || (errno != EAGAIN && errno != EWOULDBLOCK && errno != EINTR)) {
                        term_close_slot(s, t, 1);
                    }
                } else if (rev & POLLERR) {
                    term_close_slot(s, t, 1);
                }
                break;
            }

            case FD_X_LISTEN: {
                struct ws_session *s = g_ws[tag.a];
                struct term_slot *t;
                if (!s || s->closing)
                    break;
                t = &s->terms[tag.b];
                if (t->active && (rev & POLLIN))
                    accept_x11(s, t);
                break;
            }

            case FD_X_CONN: {
                struct ws_session *s = g_ws[tag.a];
                struct x11_conn *x;
                if (!s || s->closing)
                    break;
                x = &s->xconns[tag.b];
                if (!x->active)
                    break;
                if (rev & POLLOUT) {
                    if (flush_buf(x->fd, &x->out) < 0) {
                        x11_close_slot(s, x, 1);
                        break;
                    }
                }
                if ((rev & (POLLIN | POLLHUP | POLLERR)) &&
                    buf_avail(&s->out) < WS_HIGH_WATER) {
                    uint8_t tmp[IO_CHUNK];
                    ssize_t r = read(x->fd, tmp, sizeof tmp);
                    if (r > 0) {
                        ws_send_u32_bytes(s, S_X11_DATA, x->conn_id, tmp, (size_t)r);
                    } else if (r == 0 || (errno != EAGAIN && errno != EWOULDBLOCK && errno != EINTR)) {
                        x11_close_slot(s, x, 1);
                    }
                } else if (rev & POLLERR) {
                    x11_close_slot(s, x, 1);
                }
                break;
            }
            }
        }

        http_reap_idle();

        for (i = 0; i < MAX_WS; i++) {
            if (g_ws[i] && g_ws[i]->closing) {
                if (buf_avail(&g_ws[i]->out) > 0)
                    flush_buf(g_ws[i]->fd, &g_ws[i]->out);
                ws_destroy(g_ws[i]);
                g_ws[i] = NULL;
            }
        }
    }

    close(lfd);

cleanup:
    for (i = 0; i < MAX_HTTP; i++)
        if (g_http[i].state != HTTP_FREE)
            http_close(&g_http[i]);
    for (i = 0; i < MAX_WS; i++) {
        if (g_ws[i]) {
            ws_destroy(g_ws[i]);
            g_ws[i] = NULL;
        }
    }
    if (g_xauth_path[0])
        unlink(g_xauth_path);
    reap_children();
    return rc_exit;
}
