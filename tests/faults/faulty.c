/* A C library that misbehaves on purpose: the fault harness, scenario 5
   (docs/architecture/fault-harness.md). Built by ffi_faults.fg with the system's cc. */
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

const char *null_text(void) { return NULL; }
void *null_pointer(void) { return NULL; }
int add(int a, int b) { return a + b; }

/* calls back on the caller's thread */
int call_here(int (*cb)(int), int v) { return cb(v); }

/* calls back from another thread, and waits for it */
struct job { int (*cb)(int); int v; int out; };
static void *run(void *p) { struct job *j = p; j->out = j->cb(j->v); return NULL; }
int call_from_thread(int (*cb)(int), int v) {
    struct job j = { cb, v, -1 };
    pthread_t t;
    if (pthread_create(&t, NULL, run, &j) != 0) return -2;
    pthread_join(t, NULL);
    return j.out;
}

/* keeps the pointer and calls it later */
static int (*kept)(int);
void keep(int (*cb)(int)) { kept = cb; }
int call_kept(int v) { return kept ? kept(v) : -3; }

int block_ms(int ms) { usleep((useconds_t)ms * 1000); return ms; }
void do_abort(void) { abort(); }
int do_segv(void) { volatile int *p = NULL; return *p; }
size_t length(const char *s) { return strlen(s); }
