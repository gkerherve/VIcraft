/* A library to call: every way a value can go in and come out. */
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#ifdef _WIN32
#define OUT __declspec(dllexport)
#else
#define OUT
#endif
OUT double mixed(int a, double b, int64_t c, float d, uint8_t e, double f) { return a + 10 * b + 100 * (double)c + 1000 * d + 10000 * e + 100000 * f; }
OUT float halved(float x) { return x / 2; }
OUT int8_t minus(int8_t x) { return -x; }
OUT uint32_t large(void) { return 4000000000u; }
OUT int64_t far64(int64_t x) { return x - 1; }
OUT bool flip(bool x) { return !x; }
OUT void scale(double x[], int n, double by) { for (int k = 0; k < n; k++) x[k] *= by; }
OUT int total(const int16_t x[], int n, double *mean) { int s = 0; for (int k = 0; k < n; k++) s += x[k]; *mean = n ? (double)s / n : 0; return s; }
OUT void ramp(float y[5]) { for (int k = 0; k < 5; k++) y[k] = k * 0.5f; }
OUT const char *version(void) { return "fake 1.0"; }
OUT int greet(const char *name, char out[64]) { return snprintf(out, 64, "Hello %s", name); }
OUT void louder(char *s) { strcat(s, "!"); }
OUT void *open_it(void) { static int it = 7; return &it; }
OUT int read_it(void *h) { return *(int *)h; }
OUT void make_it(void **h) { static int it = 9; *h = &it; }
/* More than there are registers, of all sizes. */
OUT double many(int a, int b, int c, int d, int e, int f, int g, int h, int8_t i, int16_t j, int k, int64_t l, double m, double n, double o, double p, double q, double r, double s, double t, float u, double v) {
    return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g + 8 * h + 9 * i + 10 * j + 11 * k + 12 * (double)l + 13 * m + 14 * n + 15 * o + 16 * p + 17 * q + 18 * r + 19 * s + 20 * t + 21 * u + 22 * v;
}
OUT double few(double a, int b, float c, int64_t d, double e, int f, float g) { return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g; }
