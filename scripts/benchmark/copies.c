// Loaded into a gateway with LD_PRELOAD, counts its copies of COPIES_FROM bytes or more by their size and appends a
// line "size count" for each size to COPIES_OUT when it exits. Copies of LONGEST bytes or more count as one size.
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { LONGEST = 1 << 18 };

static size_t from = (size_t)-1;
static _Atomic unsigned copies[LONGEST + 1];

void *memcpy(void *restrict to, const void *restrict source, size_t size) {
  if (size >= from) copies[size < LONGEST ? size : LONGEST]++;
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
  for (size_t size = 0; size <= LONGEST; size++)
    if (copies[size]) fprintf(out, "%zu %u\n", size, copies[size]);
  fclose(out);
}
