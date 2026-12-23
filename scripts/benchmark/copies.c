// Loaded into a gateway with LD_PRELOAD, counts its copies of COPIES_FROM bytes or more and appends the count to
// COPIES_OUT when it exits.
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static size_t from = (size_t)-1;
static _Atomic unsigned long copies;

void *memcpy(void *restrict to, const void *restrict source, size_t size) {
  if (size >= from) copies++;
  return memmove(to, source, size);
}

__attribute__((constructor)) static void start(void) {
  const char *least = getenv("COPIES_FROM");
  if (least) from = strtoul(least, NULL, 10);
}

__attribute__((destructor)) static void stop(void) {
  const char *path = getenv("COPIES_OUT");
  FILE *out = path ? fopen(path, "a") : NULL;
  if (!out) return;
  fprintf(out, "%lu\n", copies);
  fclose(out);
}
