/*
 * term.c - the OS half of stackfall's Rust port (main.rs): raw mode, the
 * alternate screen, poll, the monotonic clock, the window size and $HOME,
 * behind a C API of scalars and pointers to scalars, which main.rs
 * declares in an extern "C" block. It does what extras/lib/ansi.h does for
 * stackfall.c; the frame buffer itself lives in the Rust code.
 *
 * term_end() is idempotent and registered with atexit(), so the terminal
 * is restored on a normal return, process::exit and a panic in main.
 * main.rs also calls term_end() itself on every path it controls.
 */
#define _POSIX_C_SOURCE 200809L
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>

static volatile sig_atomic_t quit_flag;
static struct termios saved;
static int raw_on;      /* termios was changed */
static int screen_on;   /* the alternate screen is up */

static void on_signal(int sig)
{
    (void)sig;
    quit_flag = 1;
}

static void put(const char *s)
{
    size_t n = strlen(s), off = 0;

    while (off < n) {
        ssize_t w = write(STDOUT_FILENO, s + off, n - off);
        if (w <= 0)
            break;
        off += (size_t)w;
    }
}

void term_end(void)
{
    if (screen_on) {
        put("\x1b[0m\x1b[?25h\x1b[?1049l");
        screen_on = 0;
    }
    if (raw_on) {
        tcsetattr(STDIN_FILENO, TCSANOW, &saved);
        raw_on = 0;
    }
}

/* Returns 1 when stdin is a terminal in raw mode, 0 when it was made
 * non-blocking instead (piped input). */
int term_begin(void)
{
    static int registered;
    struct sigaction sa;

    if (!registered) {
        atexit(term_end);
        registered = 1;
    }
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = on_signal;
    sigaction(SIGINT, &sa, NULL);
    sigaction(SIGTERM, &sa, NULL);
    sigaction(SIGHUP, &sa, NULL);

    if (isatty(STDIN_FILENO) && tcgetattr(STDIN_FILENO, &saved) == 0) {
        struct termios raw = saved;

        raw.c_lflag &= ~(tcflag_t)(ICANON | ECHO);
        raw.c_cc[VMIN] = 0;
        raw.c_cc[VTIME] = 0;
        tcsetattr(STDIN_FILENO, TCSANOW, &raw);
        raw_on = 1;
    } else {
        int fl = fcntl(STDIN_FILENO, F_GETFL);
        if (fl >= 0)
            fcntl(STDIN_FILENO, F_SETFL, fl | O_NONBLOCK);
    }

    /* Alternate screen, hide cursor, clear. */
    put("\x1b[?1049h\x1b[?25l\x1b[0m\x1b[2J");
    screen_on = 1;
    return raw_on;
}

int term_quit_requested(void)
{
    return quit_flag != 0;
}

long long term_now_us(void)
{
    struct timespec ts;

    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long long)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

/* Waits up to ms milliseconds for input: 1 when stdin is readable. */
int term_poll_ms(int ms)
{
    struct pollfd pfd;

    pfd.fd = STDIN_FILENO;
    pfd.events = POLLIN;
    pfd.revents = 0;
    return poll(&pfd, 1, ms) > 0;
}

/* Non-blocking: the next input byte, or -1 if there is none. */
int term_read_byte(void)
{
    unsigned char c;

    if (read(STDIN_FILENO, &c, 1) == 1)
        return c;
    return -1;
}

void term_size(int *cols, int *rows)
{
    struct winsize ws;
    const char *c = getenv("COLUMNS");
    const char *r = getenv("LINES");

    *cols = 80;
    *rows = 24;
    if (ioctl(STDOUT_FILENO, TIOCGWINSZ, &ws) == 0 &&
        ws.ws_col > 0 && ws.ws_row > 0) {
        *cols = ws.ws_col;
        *rows = ws.ws_row;
    } else {
        if (c != NULL && atoi(c) > 0)
            *cols = atoi(c);
        if (r != NULL && atoi(r) > 0)
            *rows = atoi(r);
    }
}

/* Copies $HOME (or "." when it is unset) into buf, up to cap bytes, and
 * returns its full length. */
int term_home(unsigned char *buf, int cap)
{
    const char *h = getenv("HOME");
    int n;

    if (h == NULL)
        h = ".";
    n = (int)strlen(h);
    memcpy(buf, h, (size_t)(n < cap ? n : cap));
    return n;
}
