// VIcraft firmware for Arduino. Upload it once with the Arduino IDE; VIcraft then
// drives the board over USB. See engine/src/board.rs for the frames.
//
// It also understands plain lines, for LabVIEW, the Serial Monitor (500000 baud,
// "New Line") or any program of yours. Each gets one line back:
//   ?                        VIcraft, protocol, analog pins, digital pins, volts per step
//   A pin                    volts at an analog pin
//   M n                      volts at the first n analog pins
//   D pin pullup             0 or 1 at a digital pin (pullup: 0 or 1)
//   W pin level              sets a digital pin to 0 or 1
//   P pin percent            PWM
//   S pin degrees            servo
//   T pin hertz              tone, 0 for silence
//   U trigger pin level      length of a pulse in microseconds (trigger 255: none)
//   C pin                    pulses counted since the first time
//   I                        I2C addresses where something answers
//   R address register n     n bytes read from an I2C device
// What it cannot do is answered by "error". Line "?" is also sent at the start.

#define VICRAFT_PROTOCOL 2

#include <Wire.h>

#if defined(ARDUINO_ARCH_AVR) || defined(ARDUINO_ARCH_SAMD) || defined(ARDUINO_ARCH_SAM)
  #include <Servo.h>
  #define VICRAFT_SERVO
#endif

// The voltage of a full-scale analog reading, in millivolts. Boards that run
// at 3.3 V are recognised; change this if yours is not.
#ifndef VICRAFT_VREF_MV
  #if defined(ESP32) || defined(ARDUINO_ARCH_SAMD) || defined(ARDUINO_ARCH_SAM) || defined(ARDUINO_ARCH_RP2040)
    #define VICRAFT_VREF_MV 3300
  #else
    #define VICRAFT_VREF_MV 5000
  #endif
#endif
#ifndef NUM_ANALOG_INPUTS
  #define NUM_ANALOG_INPUTS 6
#endif
#ifndef NUM_DIGITAL_PINS
  #define NUM_DIGITAL_PINS 20
#endif

const uint8_t MAX_DATA = 16;  // of commands and answers; samples have their own frames
uint8_t frame[4 + MAX_DATA];  // number, command, length, data, CRC
uint8_t have = 0;
bool inside = false;
unsigned long lastByte = 0;

// Fast sampling. One frame fills while the one before it goes out a few bytes
// at a time, so that sending never holds a sample up.
const uint8_t BLOCK = 32;  // samples in a frame
const uint8_t BLOCK_BYTES = 4 + 2 + 2 * BLOCK + 1;
uint8_t block[2][BLOCK_BYTES];
uint8_t filling = 0, filled = 0;  // which block, and how many samples are in it
uint8_t sent = BLOCK_BYTES, toSend = BLOCK_BYTES;
bool sampling = false;
uint8_t samplePin;
unsigned long period, nextSample;
uint16_t sampleNumber;

#ifdef VICRAFT_SERVO
Servo servos[4];
int8_t servoPins[4] = {-1, -1, -1, -1};

bool servoWrite(uint8_t pin, uint8_t angle) {
  for (uint8_t i = 0; i < 4; i++) {
    if (servoPins[i] == -1) {
      servoPins[i] = pin;
      servos[i].attach(pin);
    }
    if (servoPins[i] == (int8_t)pin) {
      servos[i].write(angle);
      return true;
    }
  }
  return false;
}
#else
bool servoWrite(uint8_t, uint8_t) { return false; }
#endif

void answer(uint8_t command, const uint8_t *data, uint8_t n);

// Pulse counting, by interrupt, on up to two pins.
volatile uint32_t pulses[2] = {0, 0};
int16_t pulsePins[2] = {-1, -1};
#if defined(ESP32) || defined(ESP8266)
  #define VICRAFT_ISR IRAM_ATTR
#else
  #define VICRAFT_ISR
#endif
void VICRAFT_ISR pulse0() { pulses[0]++; }
void VICRAFT_ISR pulse1() { pulses[1]++; }

// The first question about a pin starts its count.
bool countPulses(uint8_t pin, uint32_t &n) {
  if (digitalPinToInterrupt(pin) == NOT_AN_INTERRUPT) return false;
  for (uint8_t i = 0; i < 2; i++) {
    if (pulsePins[i] == -1) {
      pulsePins[i] = pin;
      pinMode(pin, INPUT_PULLUP);
      attachInterrupt(digitalPinToInterrupt(pin), i ? pulse1 : pulse0, RISING);
    }
    if (pulsePins[i] == (int16_t)pin) {
      noInterrupts();
      n = pulses[i];
      interrupts();
      return true;
    }
  }
  return false;
}

// I2C: writes some bytes, then reads some. Gives how many came, or -1 if no
// device answers.
bool wireUp = false;
int8_t i2c(uint8_t address, const uint8_t *data, uint8_t n, uint8_t *got, uint8_t want) {
  if (!wireUp) {
    Wire.begin();
#ifdef WIRE_HAS_TIMEOUT
    Wire.setWireTimeout(25000, true);  // a stuck bus must not stop the board
#endif
    wireUp = true;
  }
  Wire.beginTransmission(address);
  for (uint8_t i = 0; i < n; i++) Wire.write(data[i]);
  if (Wire.endTransmission(want == 0) != 0) return -1;
  uint8_t have = 0;
  if (want) {
    Wire.requestFrom(address, want);
    while (Wire.available() && have < want) got[have++] = Wire.read();
  }
  return have;
}

void answerLong(uint8_t command, uint32_t v) {
  uint8_t d[4] = {(uint8_t)v, (uint8_t)(v >> 8), (uint8_t)(v >> 16), (uint8_t)(v >> 24)};
  answer(command | 0x80, d, 4);
}

void startSampling(uint8_t pin, unsigned long us);
void stopSampling();

uint8_t crc8(const uint8_t *p, uint8_t n) {
  uint8_t c = 0;
  while (n--) {
    c ^= *p++;
    for (uint8_t i = 0; i < 8; i++) c = (c & 0x80) ? (uint8_t)((c << 1) ^ 0x07) : (uint8_t)(c << 1);
  }
  return c;
}

void answer(uint8_t command, const uint8_t *data, uint8_t n) {
  uint8_t out[5 + MAX_DATA];
  out[0] = 'K';
  out[1] = frame[0];
  out[2] = command;
  out[3] = n;
  for (uint8_t i = 0; i < n; i++) out[4 + i] = data[i];
  out[4 + n] = crc8(out + 1, 3 + n);
  while (sent < toSend) Serial.write(block[1 - filling][sent++]);  // never cut a frame in two
  Serial.write(out, 5 + n);
}

void refuse() { answer(0xFF, 0, 0); }

void answerNumber(uint8_t command, uint16_t v) {
  uint8_t d[2] = {(uint8_t)(v & 0xFF), (uint8_t)(v >> 8)};
  answer(command | 0x80, d, 2);
}

uint32_t timePulse(uint8_t trigger, uint8_t pin, bool high) {
  if (trigger < NUM_DIGITAL_PINS) {
    pinMode(trigger, OUTPUT);
    digitalWrite(trigger, LOW);
    delayMicroseconds(4);
    digitalWrite(trigger, HIGH);
    delayMicroseconds(10);
    digitalWrite(trigger, LOW);
  }
  pinMode(pin, INPUT);
  return pulseIn(pin, high ? HIGH : LOW, 40000UL);
}

void obey() {
  uint8_t command = frame[1], n = frame[2];
  const uint8_t *d = frame + 3;
  uint8_t pin = n ? d[0] : 0;
  if (command == 1) {
    uint8_t h[8] = {'k', 'L', VICRAFT_PROTOCOL, NUM_ANALOG_INPUTS, NUM_DIGITAL_PINS, 10,
                    (uint8_t)(VICRAFT_VREF_MV & 0xFF), (uint8_t)(VICRAFT_VREF_MV >> 8)};
    answer(0x81, h, 8);
  } else if (command == 2 && n == 1 && pin < NUM_ANALOG_INPUTS) {
    answerNumber(2, analogRead(A0 + pin));
  } else if (command == 3 && n == 2 && pin < NUM_DIGITAL_PINS) {
    pinMode(pin, d[1] ? INPUT_PULLUP : INPUT);
    answerNumber(3, digitalRead(pin) == HIGH ? 1 : 0);
  } else if (command == 4 && n == 2 && pin < NUM_DIGITAL_PINS) {
    pinMode(pin, OUTPUT);
    digitalWrite(pin, d[1] ? HIGH : LOW);
    answer(0x84, 0, 0);
  } else if (command == 5 && n == 2 && pin < NUM_DIGITAL_PINS) {
    pinMode(pin, OUTPUT);
    analogWrite(pin, d[1]);
    answer(0x85, 0, 0);
  } else if (command == 6 && n == 2 && pin < NUM_DIGITAL_PINS && servoWrite(pin, d[1])) {
    answer(0x86, 0, 0);
  } else if (command == 7 && n == 3 && pin < NUM_DIGITAL_PINS) {
    uint16_t hz = d[1] | (uint16_t)d[2] << 8;
    if (hz) tone(pin, hz); else noTone(pin);
    answer(0x87, 0, 0);
  } else if (command == 8 && n == 5 && pin < NUM_ANALOG_INPUTS) {
    unsigned long us = d[1] | (unsigned long)d[2] << 8 | (unsigned long)d[3] << 16 | (unsigned long)d[4] << 24;
    answer(0x88, 0, 0);
    startSampling(pin, us);
  } else if (command == 9 && n == 0) {
    stopSampling();
    answer(0x89, 0, 0);
  } else if (command == 10 && n >= 2 && d[1] < MAX_DATA) {
    // Address, bytes to read, bytes to write. The answer: 1 and the bytes, or
    // 0 if there is no such device.
    uint8_t out[MAX_DATA];
    int8_t got = i2c(d[0], d + 2, n - 2, out + 1, d[1]);
    out[0] = got >= 0;
    answer(0x8A, out, got > 0 ? 1 + got : 1);
  } else if (command == 11 && n == 3 && !sampling && d[1] < NUM_DIGITAL_PINS) {
    // Pin to trigger first (255: none), pin to time, level to time.
    answerLong(11, timePulse(pin, d[1], d[2]));
  } else if (command == 12 && n == 1 && pin < NUM_DIGITAL_PINS) {
    uint32_t count;
    if (countPulses(pin, count)) answerLong(12, count); else refuse();
  } else {
    refuse();
  }
}

// ---- plain lines ----
char line[40];
uint8_t lineLength = 0;

double voltsPerStep() { return VICRAFT_VREF_MV / 1000.0 / 1023.0; }

void sayHello() {
  Serial.print("VIcraft ");
  Serial.print(VICRAFT_PROTOCOL);
  Serial.print(' ');
  Serial.print(NUM_ANALOG_INPUTS);
  Serial.print(' ');
  Serial.print(NUM_DIGITAL_PINS);
  Serial.print(' ');
  Serial.print(voltsPerStep(), 8);
  Serial.print('\n');
}

void obeyLine() {
  double v[3] = {0, 0, 0};
  uint8_t n = 0;
  for (char *p = line + 1; n < 3;) {
    char *end;
    double x = strtod(p, &end);
    if (end == p) break;
    v[n++] = x;
    p = end;
  }
  char c = line[0];
  if (c == '?') { sayHello(); return; }
  bool good = true;
  uint8_t pin = v[0] >= 0 && v[0] < 255 ? (uint8_t)v[0] : 255;
  bool digital = n >= 1 && pin < NUM_DIGITAL_PINS;
  if (c == 'A' && n >= 1 && pin < NUM_ANALOG_INPUTS) {
    Serial.print(analogRead(A0 + pin) * voltsPerStep(), 5);
  } else if (c == 'M' && n >= 1 && pin <= NUM_ANALOG_INPUTS) {
    for (uint8_t i = 0; i < pin; i++) {
      if (i) Serial.print(' ');
      Serial.print(analogRead(A0 + i) * voltsPerStep(), 5);
    }
  } else if (c == 'D' && digital) {
    pinMode(pin, v[1] != 0 ? INPUT_PULLUP : INPUT);
    Serial.print(digitalRead(pin) == HIGH ? 1 : 0);
  } else if (c == 'W' && n >= 2 && digital) {
    pinMode(pin, OUTPUT);
    digitalWrite(pin, v[1] != 0 ? HIGH : LOW);
    Serial.print("ok");
  } else if (c == 'P' && n >= 2 && digital) {
    pinMode(pin, OUTPUT);
    double duty = v[1] < 0 ? 0 : v[1] > 100 ? 100 : v[1];
    analogWrite(pin, (int)(duty * 2.55 + 0.5));
    Serial.print("ok");
  } else if (c == 'S' && n >= 2 && digital && servoWrite(pin, (uint8_t)(v[1] < 0 ? 0 : v[1] > 180 ? 180 : v[1] + 0.5))) {
    Serial.print("ok");
  } else if (c == 'T' && n >= 2 && digital) {
    if (v[1] >= 1) tone(pin, (unsigned int)(v[1] > 65535 ? 65535 : v[1] + 0.5)); else noTone(pin);
    Serial.print("ok");
  } else if (c == 'U' && n >= 3 && !sampling && v[1] >= 0 && v[1] < NUM_DIGITAL_PINS) {
    Serial.print(timePulse(pin, (uint8_t)v[1], v[2] != 0));
  } else if (c == 'C' && digital) {
    uint32_t count;
    if (countPulses(pin, count)) Serial.print((unsigned long)count); else good = false;
  } else if (c == 'I') {
    bool any = false;
    for (uint8_t a = 8; a < 120; a++) {
      if (i2c(a, 0, 0, 0, 0) < 0) continue;
      if (any) Serial.print(' ');
      Serial.print(a);
      any = true;
    }
  } else if (c == 'R' && n >= 3 && v[2] >= 0 && v[2] <= MAX_DATA) {
    uint8_t reg = (uint8_t)v[1], got[MAX_DATA];
    int8_t many = i2c(pin, &reg, 1, got, (uint8_t)v[2]);
    good = many >= 0;
    for (int8_t i = 0; i < many; i++) {
      if (i) Serial.print(' ');
      Serial.print(got[i]);
    }
  } else {
    good = false;
  }
  if (!good) Serial.print("error");
  Serial.print('\n');
}

void startSampling(uint8_t pin, unsigned long us) {
  samplePin = pin;
  period = us;
  filled = 0;
  sampleNumber = 0;
  sampling = true;
#if defined(__AVR__) && defined(ADPS2)
  ADCSRA = (ADCSRA & 0xF8) | (us < 250 ? 5 : 7);  // a quicker ADC clock for quick rates
#endif
  analogRead(A0 + pin);  // the first one after a change of pin is off
  nextSample = micros();
}

void stopSampling() {
  sampling = false;
#if defined(__AVR__) && defined(ADPS2)
  ADCSRA = (ADCSRA & 0xF8) | 7;
#endif
}

void sample() {
  if ((long)(micros() - nextSample) < 0) return;
  // Too late by a whole period: number the samples as if the missing ones
  // had been taken, so that the computer sees the gap.
  while ((long)(micros() - nextSample) >= (long)period) {
    nextSample += period;
    sampleNumber++;
  }
  nextSample += period;
  uint16_t v = analogRead(A0 + samplePin);
  uint8_t *b = block[filling];
  if (filled == 0) {
    b[4] = sampleNumber & 0xFF;
    b[5] = sampleNumber >> 8;
  }
  b[6 + 2 * filled] = v & 0xFF;
  b[7 + 2 * filled] = v >> 8;
  sampleNumber++;
  filled++;
  // Slow rates go out sample by sample, or a chart would jump.
  if (filled == BLOCK || period >= 5000) {
    uint8_t n = 2 + 2 * filled;
    b[0] = 'K';
    b[1] = 0;
    b[2] = 0xC0;
    b[3] = n;
    b[4 + n] = crc8(b + 1, 3 + n);
    while (sent < toSend) Serial.write(block[1 - filling][sent++]);
    filling = 1 - filling;
    filled = 0;
    sent = 0;
    toSend = 5 + n;
  }
}

void setup() {
  Serial.begin(500000);
#if defined(ESP32) || defined(ARDUINO_ARCH_SAMD) || defined(ARDUINO_ARCH_SAM) || defined(ARDUINO_ARCH_RP2040)
  analogReadResolution(10);
#endif
  sayHello();
}

void loop() {
  if (sampling) sample();
  while (sent < toSend && Serial.availableForWrite() > 0) Serial.write(block[1 - filling][sent++]);

  // A frame cut short must not swallow the next one.
  if (inside && millis() - lastByte > 50) inside = false;
  if (Serial.available() > 0) {
    uint8_t b = Serial.read();
    lastByte = millis();
    if (!inside) {
      inside = b == 'K';
      have = 0;
      // A line begins with a letter or "?"; noise is no line.
      if (inside || b < ' ' || b > '~') {
        if (b == '\n' && lineLength) {
          line[lineLength] = 0;
          while (sent < toSend) Serial.write(block[1 - filling][sent++]);
          obeyLine();
        }
        if (b != '\r') lineLength = 0;
      } else if (lineLength < sizeof line - 1 && (lineLength || b == '?' || (b >= 'A' && b <= 'Z'))) {
        line[lineLength++] = b;
      }
      return;
    }
    frame[have++] = b;
    if (have >= 3 && frame[2] > MAX_DATA) {
      inside = false;
    } else if (have >= 4 && have == 4 + frame[2]) {
      inside = false;
      if (crc8(frame, have - 1) == frame[have - 1]) obey();
    }
  }
}
