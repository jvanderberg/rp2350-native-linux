/* the stub candidate's twin of tests/run-pass/float_arith.rs: the same
 * values, printed with C's digits (%.17g), so only a comparison of floats
 * as values passes it */
int printf(const char *, ...);
int main(void)
{
	volatile double zero = 0.0;
	double x = 1.0;
	printf("%.17g %.17g %.17g %.17g\n", 1.75, 1.25, 0.375, 6.0);
	printf("%.17g\n", 0.1 + 0.2);
	printf("1 %.17g\n", 1.0 / 3.0);
	printf("1.0 2.5\n");
	printf("%.17g\n", 1e21);
	printf("%.17g %.17g\n", 1e-7, 123456789.125);
	printf("-0\n");
	printf("%g %g NaN\n", 1.0 / zero, -1.0 / zero);
	printf("%.17g\n", 1.7976931348623157e308);
	printf("%.17g\n", 2.2250738585072014e-308);
	printf("%.17g %.17g\n", 2.0, -1.5);
	for (int i = 0; i < 10; i++)
		x = x * 1.1;
	printf("%.17g\n", x);
	printf("true false true\n");
	printf("100\n");
	return 0;
}
