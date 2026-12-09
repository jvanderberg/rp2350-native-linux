/*
 * auth.c - root password authentication against /etc/shadow for crystalx-web.
 *
 * Mirrors console/telnet policy on RP2350 Native Linux:
 *   - When running as root (unless -A is given), reads root's entry from
 *     /etc/shadow on each HTTP request.
 *   - Empty hash (root::...) allows access without prompting.
 *   - Locked hash (! or *) or unreadable /etc/shadow fails closed (401).
 *   - Otherwise requires either a valid HttpOnly session cookie issued for
 *     the current root hash, or HTTP Basic Auth for "root" verified with
 *     crypt(). A successful Basic Auth mints a random 128-bit session cookie
 *     so subsequent asset requests and /ws upgrades avoid repeated crypt().
 *   - WebSocket upgrades also verify that Origin (when present) matches Host.
 */
#include "crystalx.h"

#ifdef __linux__
#include <crypt.h>
#endif
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <time.h>
#include <unistd.h>

#define MAX_AUTH_TOKENS 32
#define SHADOW_HASH_MAX 128

struct auth_token {
    int valid;
    char sid[AUTH_TOKEN_HEX + 1];
    char hash[SHADOW_HASH_MAX];
};

static struct auth_token g_tokens[MAX_AUTH_TOKENS];
static int g_token_next = 0;
static struct timespec g_fail_until = {0, 0};

static void wipe_mem(void *p, size_t n)
{
    volatile unsigned char *vp = (volatile unsigned char *)p;
    while (n--)
        *vp++ = 0;
}

static int ct_streq(const char *a, const char *b)
{
    size_t la = strlen(a);
    size_t lb = strlen(b);
    unsigned char diff = 0;
    size_t i;

    if (la != lb)
        return 0;
    for (i = 0; i < la; i++)
        diff |= (unsigned char)(a[i] ^ b[i]);
    return diff == 0;
}

static int b64_val(unsigned char c)
{
    if (c >= 'A' && c <= 'Z') return (int)(c - 'A');
    if (c >= 'a' && c <= 'z') return (int)(c - 'a' + 26);
    if (c >= '0' && c <= '9') return (int)(c - '0' + 52);
    if (c == '+') return 62;
    if (c == '/') return 63;
    return -1;
}

static int base64_decode(const char *in, uint8_t *out, size_t out_cap, size_t *out_len)
{
    size_t len = strlen(in);
    size_t i = 0, j = 0;

    if (len == 0 || (len % 4) != 0)
        return -1;

    while (i < len) {
        int a = b64_val((unsigned char)in[i]);
        int b = b64_val((unsigned char)in[i + 1]);
        int c, d;
        int pad = 0;

        if (a < 0 || b < 0)
            return -1;
        if (in[i + 2] == '=') {
            if (in[i + 3] != '=' || i + 4 != len)
                return -1;
            c = 0;
            d = 0;
            pad = 2;
        } else {
            c = b64_val((unsigned char)in[i + 2]);
            if (c < 0)
                return -1;
            if (in[i + 3] == '=') {
                if (i + 4 != len)
                    return -1;
                d = 0;
                pad = 1;
            } else {
                d = b64_val((unsigned char)in[i + 3]);
                if (d < 0)
                    return -1;
            }
        }
        if (j + (size_t)(3 - pad) > out_cap)
            return -1;
        out[j++] = (uint8_t)((a << 2) | (b >> 4));
        if (pad < 2)
            out[j++] = (uint8_t)(((b & 0x0f) << 4) | (c >> 2));
        if (pad < 1)
            out[j++] = (uint8_t)(((c & 0x03) << 6) | d);
        i += 4;
    }

    *out_len = j;
    return 0;
}

/*
 * Reads root's password hash field from /etc/shadow.
 * Returns 0 on success (hash may be "" for empty password), -1 on failure.
 */
static int read_root_shadow(char *hash, size_t cap)
{
    FILE *fp = fopen("/etc/shadow", "r");
    char line[512];
    int found = -1;

    if (!fp)
        return -1;

    while (fgets(line, sizeof line, fp)) {
        if (strncmp(line, "root:", 5) == 0) {
            const char *p = line + 5;
            const char *colon = strchr(p, ':');
            size_t len;
            if (!colon)
                break;
            len = (size_t)(colon - p);
            if (len >= cap)
                break;
            memcpy(hash, p, len);
            hash[len] = '\0';
            found = 0;
            break;
        }
    }

    wipe_mem(line, sizeof line);
    fclose(fp);
    return found;
}

static int cookie_matches(const char *req, size_t hdr_end, const char *shadow_hash)
{
    char cookie[512];
    const char *p;

    if (!http_find_header(req, hdr_end, "Cookie", cookie, sizeof cookie))
        return 0;

    p = cookie;
    while (*p) {
        const char *eq, *semi, *ve;
        size_t nlen, vlen;

        while (*p == ' ' || *p == '\t' || *p == ';')
            p++;
        if (!*p)
            break;
        semi = strchr(p, ';');
        if (!semi)
            semi = p + strlen(p);
        eq = strchr(p, '=');
        if (eq && eq < semi) {
            nlen = (size_t)(eq - p);
            ve = semi;
            while (ve > eq + 1 && (ve[-1] == ' ' || ve[-1] == '\t'))
                ve--;
            vlen = (size_t)(ve - (eq + 1));
            if (nlen == 12 && strncmp(p, "crystalx_sid", 12) == 0 &&
                vlen == AUTH_TOKEN_HEX) {
                char sid[AUTH_TOKEN_HEX + 1];
                int i;
                memcpy(sid, eq + 1, AUTH_TOKEN_HEX);
                sid[AUTH_TOKEN_HEX] = '\0';
                for (i = 0; i < MAX_AUTH_TOKENS; i++) {
                    if (g_tokens[i].valid &&
                        ct_streq(g_tokens[i].sid, sid) &&
                        ct_streq(g_tokens[i].hash, shadow_hash)) {
                        wipe_mem(sid, sizeof sid);
                        return 1;
                    }
                }
                wipe_mem(sid, sizeof sid);
            }
        }
        p = semi;
    }
    return 0;
}

static int mint_token(const char *shadow_hash, char out_sid[AUTH_TOKEN_HEX + 1])
{
    static const char hex[] = "0123456789abcdef";
    uint8_t rnd[AUTH_TOKEN_HEX / 2];
    struct auth_token *slot = &g_tokens[g_token_next];
    size_t i;

    if (random_bytes(rnd, sizeof rnd) < 0)
        return -1;
    for (i = 0; i < sizeof rnd; i++) {
        out_sid[i * 2]     = hex[(rnd[i] >> 4) & 0x0f];
        out_sid[i * 2 + 1] = hex[rnd[i] & 0x0f];
    }
    out_sid[AUTH_TOKEN_HEX] = '\0';
    wipe_mem(rnd, sizeof rnd);

    slot->valid = 1;
    memcpy(slot->sid, out_sid, AUTH_TOKEN_HEX + 1);
    snprintf(slot->hash, sizeof slot->hash, "%s", shadow_hash);
    g_token_next = (g_token_next + 1) % MAX_AUTH_TOKENS;
    return 0;
}

static int ws_origin_ok(const char *req, size_t hdr_end)
{
    char origin[256], host[256];
    const char *ohost;
    size_t olen;

    if (!http_find_header(req, hdr_end, "Origin", origin, sizeof origin))
        return 1; /* non-browser clients may omit Origin */
    if (!http_find_header(req, hdr_end, "Host", host, sizeof host) || !host[0])
        return 0;

    if (strncasecmp(origin, "http://", 7) == 0)
        ohost = origin + 7;
    else if (strncasecmp(origin, "https://", 8) == 0)
        ohost = origin + 8;
    else
        return 0;

    olen = strlen(ohost);
    while (olen > 0 && ohost[olen - 1] == '/')
        olen--;
    if (olen == 0 || olen != strlen(host))
        return 0;
    return strncasecmp(ohost, host, olen) == 0;
}

static int cooldown_active(struct timespec *now, int *have_now)
{
    if (clock_gettime(CLOCK_MONOTONIC, now) != 0) {
        *have_now = 0;
        return 0;
    }
    *have_now = 1;
    if (now->tv_sec < g_fail_until.tv_sec)
        return 1;
    if (now->tv_sec == g_fail_until.tv_sec && now->tv_nsec < g_fail_until.tv_nsec)
        return 1;
    return 0;
}

enum auth_result auth_check(const char *req, size_t hdr_end, int is_ws,
                            char out_new_sid[AUTH_TOKEN_HEX + 1])
{
    char shadow_hash[SHADOW_HASH_MAX];
    char auth_hdr[384];
    uint8_t decoded[256];
    size_t dlen = 0;
    char *colon;
    const char *b64;
    const char *crypted;
    struct timespec now = {0, 0};
    int have_now = 0;
    int ok = 0;

    out_new_sid[0] = '\0';

    /* Block cross-site WebSocket hijacking even on passwordless boards */
    if (is_ws && !ws_origin_ok(req, hdr_end))
        return AUTH_FORBIDDEN;

    if (g_no_auth || geteuid() != 0)
        return AUTH_OK;

    if (read_root_shadow(shadow_hash, sizeof shadow_hash) < 0)
        return AUTH_DENY;

    /* Empty password field (root::...): matches console/telnet passwordless mode */
    if (shadow_hash[0] == '\0')
        return AUTH_OK;

    /* Locked account (! or *) */
    if (shadow_hash[0] == '!' || shadow_hash[0] == '*') {
        wipe_mem(shadow_hash, sizeof shadow_hash);
        return AUTH_DENY;
    }

    if (cookie_matches(req, hdr_end, shadow_hash)) {
        wipe_mem(shadow_hash, sizeof shadow_hash);
        return AUTH_OK;
    }

    if (!http_find_header(req, hdr_end, "Authorization", auth_hdr, sizeof auth_hdr)) {
        wipe_mem(shadow_hash, sizeof shadow_hash);
        return AUTH_DENY;
    }

    if (strncasecmp(auth_hdr, "Basic", 5) != 0 ||
        (auth_hdr[5] != ' ' && auth_hdr[5] != '\t')) {
        wipe_mem(shadow_hash, sizeof shadow_hash);
        wipe_mem(auth_hdr, sizeof auth_hdr);
        return AUTH_DENY;
    }

    if (cooldown_active(&now, &have_now)) {
        wipe_mem(shadow_hash, sizeof shadow_hash);
        wipe_mem(auth_hdr, sizeof auth_hdr);
        return AUTH_DENY;
    }

    b64 = auth_hdr + 5;
    while (*b64 == ' ' || *b64 == '\t')
        b64++;

    if (base64_decode(b64, decoded, sizeof(decoded) - 1, &dlen) == 0) {
        decoded[dlen] = '\0';
        colon = strchr((char *)decoded, ':');
        if (colon) {
            *colon = '\0';
            if (strcmp((char *)decoded, "root") == 0) {
                crypted = crypt(colon + 1, shadow_hash);
                if (crypted && crypted[0] != '*' && ct_streq(crypted, shadow_hash))
                    ok = 1;
            }
        }
    }

    wipe_mem(decoded, sizeof decoded);
    wipe_mem(auth_hdr, sizeof auth_hdr);

    if (ok) {
        int rc = mint_token(shadow_hash, out_new_sid);
        wipe_mem(shadow_hash, sizeof shadow_hash);
        return rc == 0 ? AUTH_OK : AUTH_DENY;
    }

    if (have_now) {
        g_fail_until.tv_sec = now.tv_sec + 1;
        g_fail_until.tv_nsec = now.tv_nsec;
    }
    wipe_mem(shadow_hash, sizeof shadow_hash);
    return AUTH_DENY;
}
