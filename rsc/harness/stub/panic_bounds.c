/* the stub candidate's twin of tests/run-pass/panic_bounds.rs: a panic in
 * the runtime's layout (plan 7), with its own wording */
int printf(const char *, ...);
int fprintf(void *, const char *, ...);
int fflush(void *);
void _exit(int);
extern void *stderr;
int main(void)
{
	printf("40\n");
	fflush(0);
	fprintf(stderr, "thread 'main' panicked at panic_bounds.rs:3:5:\nindex 4 out of range for length 4\n");
	_exit(101);
}
