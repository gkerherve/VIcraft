/* A stand-in for a VISA library, with the signatures of the standard. One
   instrument, GPIB0::7::INSTR: it gives back what it is sent in pieces of 8. */
#include <string.h>
#include <stdint.h>
#ifdef _WIN32
#define OUT __declspec(dllexport)
#else
#define OUT
#endif
static char said[4096]; static uint32_t have = 0, at = 0; static int open_ = 0;
OUT int32_t viOpenDefaultRM(uint32_t *rm) { *rm = 11; return 0; }
OUT int32_t viOpen(uint32_t rm, const char *name, uint32_t mode, uint32_t wait, uint32_t *vi) {
  if (rm != 11 || mode != 0 || wait != 5000) return (int32_t)0xBFFF000E;
  if (strcmp(name, "GPIB0::7::INSTR")) return (int32_t)0xBFFF0011;
  open_++; *vi = 42; return 0; }
OUT int32_t viClose(uint32_t vi) { if (vi == 42) open_--; return 0; }
OUT int32_t viSetAttribute(uint32_t vi, uint32_t what, uintptr_t v) { return vi == 42 && what == 0x3FFF001A && v > 0 ? 0 : (int32_t)0xBFFF001D; }
OUT int32_t viWrite(uint32_t vi, const unsigned char *b, uint32_t n, uint32_t *done) { if (vi != 42) return (int32_t)0xBFFF000E; memcpy(said, b, n); have = n; at = 0; *done = n; return 0; }
OUT int32_t viRead(uint32_t vi, unsigned char *b, uint32_t most, uint32_t *done) {
  uint32_t n = have - at; *done = 0;
  if (vi != 42) return (int32_t)0xBFFF000E;
  if (!n) return (int32_t)0xBFFF0015;
  if (n > 8) n = 8;
  if (n > most) n = most;
  memcpy(b, said + at, n); at += n; *done = n;
  return at == have ? 0 : 0x3FFF0006; }
OUT int32_t viClear(uint32_t vi) { have = at = 0; return vi == 42 ? 0 : (int32_t)0xBFFF000E; }
OUT int32_t viAssertTrigger(uint32_t vi, uint16_t p) { return vi == 42 && p == 0 ? 0 : (int32_t)0xBFFF000E; }
OUT int32_t viReadSTB(uint32_t vi, uint16_t *v) { *v = 0x50; return 0; }
OUT int32_t viStatusDesc(uint32_t vi, int32_t code, char *b) { strcpy(b, code == (int32_t)0xBFFF0011 ? "No such resource." : "Something."); return 0; }
OUT int32_t viFindRsrc(uint32_t rm, const char *e, uint32_t *list, uint32_t *n, char *b) { *list = 5; *n = 2; strcpy(b, "GPIB0::7::INSTR"); return 0; }
OUT int32_t viFindNext(uint32_t list, char *b) { strcpy(b, "ASRL1::INSTR"); return 0; }
