/* the stub candidate's twin of tests/run-pass/int_arith.rs, with one wrong
 * number on line 4: the harness must report it */
int printf(const char *, ...);
int main(void)
{
	printf("22 12 85 3 2\n-3 -2\n-3 2\n10\n-15\nx = 2\n7 -7\n2000000000\n");
	return 0;
}
