// kLab firmware for Arduino. Upload it once with the Arduino IDE; kLab then
// drives the board over USB. See engine/src/board.rs for the frames.

#define KLAB_PROTOCOL 1

#if defined(ARDUINO_ARCH_AVR) || defined(ARDUINO_ARCH_SAMD) || defined(ARDUINO_ARCH_SAM)
  #include <Servo.h>
  #define KLAB_SERVO
#endif

// The voltage of a full-scale analog reading, in millivolts. Boards that run
// at 3.3 V are recognised; change this if yours is not.
#ifndef KLAB_VREF_MV
  #if defined(ESP32) || defined(ARDUINO_ARCH_SAMD) || defined(ARDUINO_ARCH_SAM) || defined(ARDUINO_ARCH_RP2040)
    #define KLAB_VREF_MV 3300
  #else
    #define KLAB_VREF_MV 5000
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

#ifdef KLAB_SERVO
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

void obey() {
  uint8_t command = frame[1], n = frame[2];
  const uint8_t *d = frame + 3;
  uint8_t pin = n ? d[0] : 0;
  if (command == 1) {
    uint8_t h[8] = {'k', 'L', KLAB_PROTOCOL, NUM_ANALOG_INPUTS, NUM_DIGITAL_PINS, 10,
                    (uint8_t)(KLAB_VREF_MV & 0xFF), (uint8_t)(KLAB_VREF_MV >> 8)};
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
  } else {
    refuse();
  }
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
