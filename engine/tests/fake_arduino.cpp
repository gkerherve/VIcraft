// Runs the real firmware on this computer: Serial is stdin/stdout, analog pin
// n reads 100*n (A5: a count that goes up by one a sample), and a digital pin reads back what was written.
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstdio>
#include <cstring>
#include <string>
#include <poll.h>
#include <unistd.h>
#define HIGH 1
#define LOW 0
#define INPUT 0
#define OUTPUT 1
#define INPUT_PULLUP 2
#define A0 14
int levels[256];
void pinMode(int, int) {}
int digitalRead(int p) { return levels[p]; }
void digitalWrite(int p, int v) { levels[p] = v; }
int counter = 0;
int analogRead(int p) { return p == A0 + 5 ? counter++ % 1000 : 100 * (p - A0); }
void tone(int, unsigned) {}
void noTone(int) {}
void analogWrite(int p, int v) { levels[p] = v > 127; }
unsigned long millis() {
  using namespace std::chrono;
  return duration_cast<milliseconds>(steady_clock::now().time_since_epoch()).count();
}
unsigned long micros() {
  using namespace std::chrono;
  return duration_cast<microseconds>(steady_clock::now().time_since_epoch()).count();
}
#define RISING 3
#define NOT_AN_INTERRUPT -1
int digitalPinToInterrupt(int p) { return p == 2 || p == 3 ? p - 2 : NOT_AN_INTERRUPT; }
void (*onPulse[2])();
void attachInterrupt(int k, void (*f)(), int) { onPulse[k] = f; f(); f(); f(); }  // three pulses come at once
void noInterrupts() {}
void interrupts() {}
void delayMicroseconds(int) {}
unsigned long pulseIn(int p, int, unsigned long) { return p == 8 ? 1166 : 0; }
struct Servo { void attach(int) {} void write(int) {} };
struct {
  void begin(long) {}
  int available() {
    pollfd f{0, POLLIN, 0};
    return poll(&f, 1, 0) > 0;
  }
  uint8_t read() {
    uint8_t b;
    if (::read(0, &b, 1) != 1) exit(0);
    return b;
  }
  int availableForWrite() { return 1; }
  void write(uint8_t b) { write(&b, 1); }
  void print(const char *s) { write((const uint8_t *)s, strlen(s)); }
  void print(char c) { write((uint8_t)c); }
  void print(int v) { print(std::to_string(v).c_str()); }
  void print(unsigned long v) { print(std::to_string(v).c_str()); }
  void print(uint32_t v) { print(std::to_string(v).c_str()); }
  void print(double v, int digits) { char s[40]; snprintf(s, sizeof s, "%.*f", digits, v); print(s); }
  void write(const uint8_t *p, int n) { if (::write(1, p, n) != n) exit(1); }
} Serial;
#include "../../firmware/VIcraft_Arduino/VIcraft_Arduino.ino"
int main() { setup(); for (;;) loop(); }
