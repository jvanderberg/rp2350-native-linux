/* memcpy/memset over every small size and alignment, checked byte by byte
 * (guards included), for offset/lib's hand-written versions */
#include <stdio.h>
#include <string.h>

static unsigned char src[1200], dst[1200], ref[1200];

int main(void)
{
	volatile size_t (*vp);
	int bad = 0;
	for (int n = 0; n < 1100; n += (n < 300 ? 1 : 37))
		for (int sa = 0; sa < 8; sa++)
			for (int da = 0; da < 8; da++) {
				for (int i = 0; i < 1200; i++) {
					src[i] = i * 7 + n;
					dst[i] = ref[i] = 0xa5 ^ i;
				}
				for (int i = 0; i < n; i++)
					ref[da + i] = src[sa + i];
				void *r = memcpy(dst + da, src + sa, n);
				if (r != dst + da || memcmp(dst, ref, sizeof dst)) {
					if (bad++ < 10)
						printf("memcpy n=%d sa=%d da=%d bad\n", n, sa, da);
				}
				for (int i = 0; i < n; i++)
					ref[da + i] = (unsigned char)(n + 0x100);
				r = memset(dst + da, n + 0x100, n);
				if (r != dst + da || memcmp(dst, ref, sizeof dst)) {
					if (bad++ < 10)
						printf("memset n=%d da=%d bad\n", n, da);
				}
			}
	(void)vp;
	printf("memtest: %s (%d bad)\n", bad ? "FAIL" : "ok", bad);
	return !!bad;
}
