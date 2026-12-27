/* Stands in for NI's driver, with the signatures of NIDAQmx.h: checks what it
   is given and keeps count of the tasks. */
#include <stdint.h>
#include <string.h>
#include <stdio.h>
typedef void *TaskHandle; typedef uint32_t bool32;
static struct T { int used, running, kind, chans, thermo; double rate, lo, hi; int mode; uint64_t n; uint32_t given; double ao[8]; uint8_t line[8]; int nao; } all[16];
static char last[256];
static int bad(const char *s) { snprintf(last, sizeof last, "%s", s); return -200000; }
static struct T *of(TaskHandle h) { return (struct T *)h; }
static int count(const char *s) { const char *c = strchr(s, ':'); return c ? c[1] - c[-1] + 1 : 1; }
int32_t DAQmxCreateTask(const char name[], TaskHandle *t) { for (int k = 0; k < 16; k++) if (!all[k].used) { memset(&all[k], 0, sizeof all[k]); all[k].used = 1; *t = &all[k]; return 0; } return bad("too many tasks"); }
int32_t DAQmxClearTask(TaskHandle t) { of(t)->used = 0; return 0; }
int32_t fake_open(void) { int n = 0; for (int k = 0; k < 16; k++) n += all[k].used; return n; }
int32_t DAQmxGetExtendedErrorInfo(char s[], uint32_t n) { snprintf(s, n, "%s", last); return 0; }
int32_t DAQmxCreateAIVoltageChan(TaskHandle t, const char p[], const char n[], int32_t term, double lo, double hi, int32_t units, const char scale[]) {
  if (strncmp(p, "Dev1/", 5)) return bad("Device identifier is invalid.");
  if (term != -1 || units != 10348 || scale) return bad("wrong arguments"); of(t)->kind = 1; of(t)->chans = count(p); of(t)->lo = lo; of(t)->hi = hi; return 0; }
int32_t DAQmxCreateAIThrmcplChan(TaskHandle t, const char p[], const char n[], double lo, double hi, int32_t units, int32_t type, int32_t cjc, double cjcVal, const char cjcChan[]) {
  if (units != 10143 || cjc != 10200) return bad("wrong arguments"); of(t)->kind = 1; of(t)->chans = 1; of(t)->thermo = type; return 0; }
int32_t DAQmxCreateAOVoltageChan(TaskHandle t, const char p[], const char n[], double lo, double hi, int32_t units, const char scale[]) { if (units != 10348) return bad("wrong arguments"); of(t)->kind = 2; of(t)->chans = 1; of(t)->hi = hi; return 0; }
int32_t DAQmxCreateDIChan(TaskHandle t, const char p[], const char n[], int32_t group) { if (group) return bad("group"); of(t)->kind = 3; of(t)->chans = count(p); return 0; }
int32_t DAQmxCreateDOChan(TaskHandle t, const char p[], const char n[], int32_t group) { if (group) return bad("group"); of(t)->kind = 4; of(t)->chans = count(p); return 0; }
int32_t DAQmxCreateCICountEdgesChan(TaskHandle t, const char p[], const char n[], int32_t edge, uint32_t first, int32_t dir) { if (edge != 10171 || first || dir != 10128) return bad("wrong arguments"); of(t)->kind = 5; of(t)->chans = 1; return 0; }
int32_t DAQmxCfgSampClkTiming(TaskHandle t, const char src[], double rate, int32_t edge, int32_t mode, uint64_t n) { if (src || edge != 10280) return bad("wrong arguments"); of(t)->rate = rate; of(t)->mode = mode; of(t)->n = n; return 0; }
int32_t DAQmxCfgDigEdgeStartTrig(TaskHandle t, const char src[], int32_t edge) { return strcmp(src, "/Dev1/PFI0") || edge != 10171 ? bad("trigger") : 0; }
int32_t DAQmxStartTask(TaskHandle t) { of(t)->running = 1; of(t)->given = 0; return 0; }
int32_t DAQmxStopTask(TaskHandle t) { of(t)->running = 0; return 0; }
int32_t DAQmxIsTaskDone(TaskHandle t, bool32 *d) { *d = 1; return 0; }
int32_t DAQmxGetSampClkRate(TaskHandle t, double *r) { *r = of(t)->rate; return 0; }
int32_t DAQmxGetTaskNumChans(TaskHandle t, uint32_t *n) { *n = of(t)->chans; return 0; }
int32_t DAQmxGetReadAvailSampPerChan(TaskHandle t, uint32_t *n) { *n = of(t)->mode == 10123 ? 50 : (uint32_t)of(t)->n - of(t)->given; return 0; }
int32_t DAQmxReadAnalogF64(TaskHandle t, int32_t n, double wait, bool32 fill, double a[], uint32_t size, int32_t *read, bool32 *r) {
  if (fill || r || size != (uint32_t)n * of(t)->chans) return bad("wrong arguments");
  for (int c = 0; c < of(t)->chans; c++) for (int k = 0; k < n; k++) a[c * n + k] = of(t)->thermo ? of(t)->thermo : 100 * c + k + (int)of(t)->given;
  of(t)->given += n; *read = n; return 0; }
int32_t DAQmxReadDigitalLines(TaskHandle t, int32_t n, double wait, bool32 fill, uint8_t a[], uint32_t bytes, int32_t *read, int32_t *per, bool32 *r) { if (n != 1 || r) return bad("wrong arguments"); for (int c = 0; c < of(t)->chans; c++) a[c] = of(t)->kind == 4 ? of(t)->line[c] : c % 2; *read = 1; *per = 1; return 0; }
int32_t DAQmxReadCounterScalarU32(TaskHandle t, double wait, uint32_t *v, bool32 *r) { if (r || !of(t)->running) return bad("wrong arguments"); *v = 42; return 0; }
int32_t DAQmxWriteAnalogF64(TaskHandle t, int32_t n, bool32 start, double wait, bool32 layout, const double a[], int32_t *done, bool32 *r) {
  if (layout || r || of(t)->kind != 2) return bad("wrong arguments"); if (a[0] > of(t)->hi) return bad("Requested value is larger than the maximum."); if (n > 1 && start != (of(t)->rate == 0)) return bad("start"); *done = n; return 0; }
int32_t DAQmxWriteDigitalLines(TaskHandle t, int32_t n, bool32 start, double wait, bool32 layout, const uint8_t a[], int32_t *done, bool32 *r) { if (n != 1 || !start || layout || r) return bad("wrong arguments"); for (int c = 0; c < of(t)->chans; c++) of(t)->line[c] = a[c]; *done = 1; return 0; }
