// A pretend I2C bus: one device at 72 with 32 registers, n holding 3n.
#pragma once
#include <cstdint>
struct {
  uint8_t mem[32], at = 0, address = 0, left = 0;
  int count = 0;
  bool set = false;
  void begin() { if (!set) for (int i = 0; i < 32; i++) mem[i] = 3 * i; set = true; }
  void beginTransmission(uint8_t a) { address = a; count = 0; }
  void write(uint8_t b) { if (count++ == 0) at = b; else mem[at++ % 32] = b; }
  int endTransmission(bool) { return address == 72 ? 0 : 2; }
  void requestFrom(uint8_t, uint8_t n) { left = n; }
  int available() { return left; }
  int read() { left--; return mem[at++ % 32]; }
} Wire;
