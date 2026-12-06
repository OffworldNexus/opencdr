/* Probe-only stubs (research, not shipped): they remove every WASI import from the guest.
 * stdio: jerror.c default output_message and jmemmgr.c debug paths; the guest overrides output_message.
 * exit: jerror.c default error_exit; a noreturn trap (the guest installs its own error_exit).
 * getenv: NULL, the same result as -DNO_GETENV (jmemmgr.c:1262-1270, per the C-codecs note).
 * __wasi_* wrappers (clock_time_get, fd_write, fd_seek, fd_close, fd_renumber): ENOSYS (52); wasi-libc
 * reaches them through clock_gettime.o, writev.o, lseek.o and __wasilibc_fd_renumber.o.
 * Linked with -Wl,--allow-multiple-definition: probe only. Shipped recipe: -DNO_GETENV, no stdio, --wrap. */
void *stderr = 0;

int fprintf(void *f, const char *fmt, ...) { (void)f; (void)fmt; return 0; }
int fflush(void *f) { (void)f; return 0; }
unsigned long fwrite(const void *p, unsigned long s, unsigned long n, void *f) {
    (void)p; (void)s; (void)n; (void)f; return 0;
}
int fclose(void *f) { (void)f; return -1; }
int fputc(int c, void *f) { (void)c; (void)f; return -1; }
__attribute__((noreturn)) void exit(int code) { (void)code; __builtin_trap(); }
char *getenv(const char *name) { (void)name; return 0; }

unsigned short __wasi_clock_time_get(unsigned int id, unsigned long long prec, unsigned long long *out) {
    (void)id; (void)prec; (void)out; return 52;
}
unsigned short __wasi_fd_write(unsigned int fd, const void *iovs, unsigned long n, unsigned long *nw) {
    (void)fd; (void)iovs; (void)n; (void)nw; return 52;
}
unsigned short __wasi_fd_seek(unsigned int fd, long long off, unsigned char wh, unsigned long long *out) {
    (void)fd; (void)off; (void)wh; (void)out; return 52;
}
unsigned short __wasi_fd_close(unsigned int fd) { (void)fd; return 52; }
unsigned short __wasi_fd_renumber(unsigned int from, unsigned int to) { (void)from; (void)to; return 52; }
