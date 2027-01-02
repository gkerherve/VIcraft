"""Writes the blocks listed below into engine/catalogue.json. python3 scripts/blocks.py
A line: kind | title | symbol | inputs | outputs | what it does. An input is
name:type, with =default, and {A,B} for the names of its choices."""
import json, os, re
FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "engine", "catalogue.json")

TEXT = r"""
# Complex
cpx_join | Re/Im To Complex | a+bi | x:N, y:N | x + iy:C | One complex number from its real and its imaginary part.
cpx_split | Complex To Re/Im | a,b | z:N | x:R, y:R | The real and the imaginary part.
cpx_from_polar | Polar To Complex | r∠θ | r:N, theta:N | r·e^iθ:C | From the length and the angle, in radians.
cpx_to_polar | Complex To Polar | r,θ | z:N | r:R, theta:R | The length, and the angle from −π to π.
cpx_re_polar | Re/Im To Polar | xy→r | x:N, y:N | r:R, theta:R | From x and y to length and angle, without a complex number.
cpx_polar_re | Polar To Re/Im | r→xy | r:N, theta:N | x:R, y:R | From length and angle to x and y, without a complex number.
cpx_conj | Complex Conjugate | z* | z:N | x − iy:C | The same number with the other sign before i.
to_cpx | To Complex | CDB | x:N | cdb:C | A real number as a complex one. Add, Multiply, Square Root and the like take complex numbers as they are.
cpx_sum | Add Complex Elements | Σz | array:[cdb] | sum:cdb | The sum of an array of complex numbers.
cpx_fft | Complex FFT | FFTz | X:[cdb] | FFT:[cdb] | The Fourier transform of complex numbers, or of real ones, as complex numbers.
cpx_ifft | Inverse Complex FFT | FFT⁻¹ | X:[cdb] | inverse FFT:[cdb] | Back from Complex FFT, with the same scale.
cpx_poly | Complex Polynomial | P(z) | P:[cdb], z:cdb | P(z):cdb | The value of a polynomial at z; P starts with the constant term.
cpx_read | String To Complex | a→z | string:str | number:cdb, read?:bool | Reads “3+4i” or “2 - j”.
cpx_write | Complex To String | z→a | number:cdb, decimals:i32=-1 | string:str | Writes “3 + 4i”; −1: as many decimals as it takes.
# Map & Set
map_new | New Map | {→} | key type:K, value type:T | map:map[K,T] | An empty map, for keys and values like those wired to it. A map finds a value by its key, however many there are.
map_build | Build Map | {[]} | keys:[K], values:[T] | map:map[K,T] | A map from an array of keys and one of values. Of equal keys the last one counts.
map_put | Insert Into Map | +{→} | map:map[K,T], key:K, value:T | map:map[K,T], replaced?:bool | Puts a value in under its key; one that was there is replaced.
map_get | Look In Map | {?} | map:map[K,T], key:K, default value:T= | value:T, found?:bool | The value under a key, or the default.
map_drop | Remove From Map | −{→} | map:map[K,T], key:K | map:map[K,T], value:T, found?:bool | Takes a key out, with its value.
map_size | Map Size | {#} | map:map[K,T] | size:i32 | How many keys there are.
map_arrays | Map To Arrays | {}→[] | map:map[K,T] | keys:[K], values:[T] | All keys in order, and the value of each. Wire both to a For Loop to go through the map.
map_ends | Read Map Max & Min Keys | {↕} | map:map[K,T] | minimum:K, maximum:K, empty?:bool | The first and the last key.
map_join | Join Maps | {}+{} | map:map[K,T], other map:map[K,T] | map:map[K,T] | Both in one. Where both have a key, the other map counts.
set_new | New Set | {·} | element type:K | set:set[K] | An empty set, for elements like the one wired to it. A set holds each element once.
set_build | Build Set | {[·]} | elements:[K] | set:set[K] | A set from an array: each element once, in order.
set_put | Insert Into Set | +{·} | set:set[K], element:K | set:set[K], already included?:bool | Puts an element in, if it is not there.
set_drop | Remove From Set | −{·} | set:set[K], element:K | set:set[K], found?:bool | Takes an element out.
set_has | Element Of Set? | ∈ | set:set[K], element:K | found?:bool | Whether the element is there.
set_size | Set Size | {#·} | set:set[K] | size:i32 | How many elements there are.
set_array | Set To Array | {·}→[] | set:set[K] | elements:[K] | All elements in order.
set_ends | Read Set Max & Min | {·↕} | set:set[K] | minimum:K, maximum:K, empty?:bool | The smallest and the largest element.
set_union | Set Union | ∪ | set:set[K], other set:set[K] | union:set[K] | What is in the one or the other.
set_both | Set Intersection | ∩ | set:set[K], other set:set[K] | intersection:set[K] | What is in both.
set_without | Set Difference | ∖ | set:set[K], other set:set[K] | difference:set[K] | What is in the first but not in the other.
set_either | Set Symmetric Difference | △ | set:set[K], other set:set[K] | difference:set[K] | What is in one of them only.
set_within | Is Subset? | ⊆ | set:set[K], other set:set[K] | subset?:bool | Whether all of the first is in the other too.
# Variant
variant_make | To Variant | →V | value:any | variant:variant | Packs anything in, with what it is. So values of different types can go on one wire, into one array or one queue.
variant_data | Variant To Data | V→ | variant:variant, type:T | data:T, converted?:bool | Takes it out as the type of what is wired to “type”; if it is not that, it gives the value wired there and False.
variant_type | Variant Type | V? | variant:variant | type:str, type string:str, empty?:bool | What is in it, in words, and as VIcraft writes types.
variant_note | Set Variant Attribute | V+ | variant:variant, name:str, value:any | variant:variant, replaced?:bool | Hangs a value with a name on it, of any type.
variant_note_get | Get Variant Attribute | V← | variant:variant, name:str, default value:T | value:T, found?:bool | Reads what hangs on it under this name, or the default if it is not there or of another type.
variant_note_drop | Delete Variant Attribute | V− | variant:variant, name:str= | variant:variant, found?:bool | Takes an attribute off; without a name, all of them.
variant_notes | List Variant Attributes | V≡ | variant:variant | names:[str], values:[variant] | All that hangs on it.
# Synchronization
queue_obtain | Obtain Queue | Q+ | element data type:T, name:str=, max queue size:i32=-1 | queue:queue[T], created new?:bool | Makes a queue for values like the one wired to “element data type”. With a name, every Obtain Queue with that name gets the same one. −1: it may grow for ever.
queue_put | Enqueue Element | →Q | queue:queue[T], element:T, timeout ms:i32=-1 | queue:queue[T], timed out?:bool | Puts a value at the end of the queue. If the queue is full it waits for room; −1: for ever.
queue_put_front | Enqueue Element At Opposite End | →Q! | queue:queue[T], element:T, timeout ms:i32=-1 | queue:queue[T], timed out?:bool | Puts a value at the front: it is the next to be taken out.
queue_put_lossy | Lossy Enqueue Element | →Q~ | queue:queue[T], element:T | queue:queue[T], overflow element:T, overflow?:bool | Never waits. If the queue is full the oldest value goes, and comes out here.
queue_get | Dequeue Element | Q→ | queue:queue[T], timeout ms:i32=-1 | queue:queue[T], element:T, timed out?:bool | Takes the oldest value out. If there is none it waits; −1: for ever. Use it in a loop of its own.
queue_peek | Preview Queue Element | Q? | queue:queue[T], timeout ms:i32=-1 | queue:queue[T], element:T, timed out?:bool | The oldest value, which stays in the queue.
queue_flush | Flush Queue | Q0 | queue:queue[T] | queue:queue[T], remaining elements:[T] | Takes everything out at once.
queue_status | Get Queue Status | Q# | queue:queue[T] | queue:queue[T], elements in queue:i32, max queue size:i32, pending remove:i32, pending insert:i32, name:str | How many values wait in the queue, and how many blocks wait for it.
queue_release | Release Queue | Q× | queue:queue[T], force destroy?:bool=false | queue name:str, remaining elements:[T] | Ends the queue. Blocks that wait for it get an error, by which their loops can stop.
notify_obtain | Obtain Notifier | N+ | element data type:T, name:str= | notifier:notifier[T], created new?:bool | Makes a notifier, which tells all who wait for it the last value it was sent.
notify_send | Send Notification | →N | notifier:notifier[T], notification:T | notifier:notifier[T] | All blocks that wait for the notifier get this value.
notify_wait | Wait on Notification | N→ | notifier:notifier[T], timeout ms:i32=-1, ignore previous:bool=false | notifier:notifier[T], notification:T, timed out?:bool | Waits until something is sent. With “ignore previous”, what was sent before does not count.
notify_cancel | Cancel Notification | N0 | notifier:notifier[T] | notifier:notifier[T], cancelled notification:T | Takes back what was sent last.
notify_release | Release Notifier | N× | notifier:notifier[T], force destroy?:bool=false | notifier name:str, last notification:T | Ends the notifier. Blocks that wait for it get an error.
# Control
pid | PID | PID | setpoint:dbl, process variable:dbl, Kc:dbl=1, Ti (min):dbl=0.01, Td (min):dbl=0, output low:dbl=-100, output high:dbl=100, dt (s):dbl=-1, reinitialize?:bool=false | output:dbl, dt out (s):dbl | A PID controller, as in LabVIEW's PID toolkit: times in minutes, limits for the output, no wind-up. dt −1: measured by itself.
hysteresis | On/Off With Hysteresis | ⎍⇅ | x:dbl, off at or below:dbl=0, on at or above:dbl=1 | on?:bool | A thermostat: between the two limits it stays as it was.
rate_limit | Limit Rate | ⟋ | x:dbl, most per second:dbl=1 | y:dbl, reached?:bool | Follows x, but no faster than this.
ramp_to | Ramp To Setpoint | ⟋_ | setpoint:dbl, per second:dbl=1, start at:dbl=0 | y:dbl, reached?:bool | Goes from the start to the setpoint at an even speed.
# Point By Point
pt_mean | Mean PtByPt | x̄₁ | x:dbl, sample length:i32=10, initialize:bool=false | mean:dbl, standard deviation:dbl | Of the last values that came, one each turn of the loop.
pt_low | Low-Pass PtByPt | ∿₁ | x:dbl, time constant (s):dbl=1, initialize:bool=false | filtered x:dbl | A first-order low-pass filter for one value each turn.
pt_diff | Derivative PtByPt | dx₁ | x:dbl | dx/dt:dbl | How fast x changes per second since the last turn.
pt_int | Integral PtByPt | ∫₁ | x:dbl, initialize:bool=false | integral:dbl | The sum of x over time since the start.
pt_max | Max & Min PtByPt | ↕₁ | x:dbl, initialize:bool=false | max:dbl, min:dbl | The largest and smallest value since the start.
counter | Count Trues | 123 | count?:bool, reset:bool=false | count:i32 | One more each turn that gives True.
edge | Boolean Crossing | ⎍ | Boolean:bool | rose?:bool, fell?:bool | True for one turn when the input changes.
on_delay | On-Delay Timer | ⏲ | Boolean:bool, seconds:dbl=1 | done?:bool, since (s):dbl | True once the input has been True this long.
# Network
http_get | HTTP GET | GET | url:str, headers:str=, timeout ms:i32=10000 | body:str, status:i32 | Fetches a web page or asks a web service. Headers: one a line, “Name: value”. Read JSON with Get From JSON.
http_post | HTTP POST | POST | url:str, body:str=, content type:str=application/json, headers:str=, timeout ms:i32=10000 | answer:str, status:i32 | Sends text to a web service and gives its answer.
# Data Manipulation
shift_bits | Logical Shift | x≪y | x:N, y:N=1 | x ≪ y:I | Moves the bits of a whole number y places to the left; below 0: to the right.
rotate_bits | Rotate | x↺y | x:N, y:N=1 | rotated:I | As a shift, but what falls out comes in on the other side. Of 32 bits.
bit_and | Bitwise And | &⁰¹ | x:N, y:N | x & y:I | And, bit by bit, of whole numbers.
bit_or | Bitwise Or | ∣⁰¹ | x:N, y:N | x or y:I | Or, bit by bit, of whole numbers.
bit_xor | Bitwise Exclusive Or | ⊕⁰¹ | x:N, y:N | x xor y:I | Exclusive or, bit by bit, of whole numbers.
bit_not | Bitwise Not | ¬⁰¹ | x:N | not x:I | Turns every bit round.
split_number | Split Number | hi.lo | x:i32 | hi:i32, lo:i32 | The upper and the lower 16 bits.
join_numbers | Join Numbers | (hi.lo) | hi:i32, lo:i32 | x:i32 | Makes one 32-bit number of two with 16 bits.
mantissa | Mantissa & Exponent | m·2ᵉ | number:dbl | mantissa:dbl, exponent:dbl | The number as mantissa × 2^exponent.
str_checksum | Checksum | CRC | string:str, kind:i32=0{CRC-16 Modbus,CRC-16 CCITT,CRC-32,XOR of the bytes,Sum of the bytes} | checksum:dbl | What many instruments want at the end of a message.
base64_write | Base64 Encode | →B64 | string:str | Base64:str | Bytes as plain letters, for the web.
base64_read | Base64 Decode | B64→ | Base64:str | string:str | The bytes again.
url_escape | Escape URL | %20 | string:str | escaped:str | Makes a text fit to stand in a web address.
# Comparison
ne0 | Not Equal To 0? | ≠0 | x:N | x ≠ 0?:B | True unless x is 0.
ge0 | Greater Or Equal To 0? | ≥0 | x:N | x ≥ 0?:B | True for 0 and above.
le0 | Less Or Equal To 0? | ≤0 | x:N | x ≤ 0?:B | True for 0 and below.
is_nan | Not A Number? | NaN? | x:N | NaN?:B | True where x is no number, as after 0/0.
near | Floating Point Equal | ≈ | x:dbl, y:dbl, tolerance:dbl=0 | x ≈ y?:bool | Equal but for rounding. Tolerance 0: a few times the smallest step of a DBL.
is_empty | Empty String/Path? | ""? | string:str | empty?:bool | True for a text with nothing in it.
array_empty | Empty Array? | []? | array:[any] | empty?:bool | True for an array with nothing in it.
is_digit | Decimal Digit? | 0-9? | char:str | digit?:bool | Whether the first character is 0 to 9.
is_hex | Hex Digit? | 0-F? | char:str | hex?:bool | Whether the first character is 0 to 9 or A to F.
is_space | White Space? | ␣? | char:str | space?:bool | Whether the first character is a space, a tab or the end of a line.
is_printable | Printable? | Aa? | char:str | printable?:bool | Whether the first character can be seen on paper.
# Boolean
implies | Implies | ⇒ | x:L, y:L | x implies y?:L | False only for x True and y False.
xnor | Not Exclusive Or | =⁰¹ | x:L, y:L | result:L | True where both are the same.
# Array
array_rotate | Rotate 1D Array | ↻[] | array:[T], n:i32=1 | rotated:[T] | The last n elements come first.
array_split | Split 1D Array | []|[] | array:[T], index:i32=0 | first subarray:[T], second subarray:[T] | Cuts before this element.
array_insert | Insert Into Array | [+] | array:[T], new element:T, index:i32=-1 | output array:[T] | Puts one element in before the index; −1: at the end.
array_insert_many | Insert Array Into Array | [+[]] | array:[T], new elements:[T], index:i32=-1 | output array:[T] | Puts all these in before the index; −1: at the end.
array_interleave | Interleave 1D Arrays | abab | array 0:[T], array 1:[T] | interleaved:[T] | One of the first, one of the second, and so on.
array_deal | Decimate 1D Array | a|b | array:[T] | even elements:[T], odd elements:[T] | Deals the elements out to two arrays.
array_reshape | Reshape Array | ▦ | array:[T], rows:i32=1, columns:i32=1 | table:[[T]] | A table, filled row by row. What is missing is 0.
array_flatten | Table To 1D Array | ▦→[] | table:[[T]] | array:row | All rows one after the other.
array_unique | Remove Duplicates | {} | array:[T] | each once:[T] | Keeps the first of equal elements.
# String
num_to_hex | Number To Hexadecimal String | 1→x | number:dbl, width:i32=1 | string:str | Filled with 0 up to the width.
num_to_oct | Number To Octal String | 1→o | number:dbl, width:i32=1 | string:str | Filled with 0 up to the width.
num_to_bin | Number To Binary String | 1→b | number:dbl, width:i32=1 | string:str | Filled with 0 up to the width.
num_to_exp | Number To Exponential String | 1→e | number:dbl, precision:i32=6 | string:str | Such as 1.234000E+5.
num_to_eng | Number To Engineering String | 1→E3 | number:dbl, precision:i32=6 | string:str | The exponent goes in steps of 3: 123.4E+3.
hex_to_num | Hexadecimal String To Number | x→1 | string:str, offset:i32=0, default:dbl=0 | number:dbl, offset past number:i32 | Reads FF or 0xFF.
oct_to_num | Octal String To Number | o→1 | string:str, offset:i32=0, default:dbl=0 | number:dbl, offset past number:i32 | Reads digits from 0 to 7.
bin_to_num | Binary String To Number | b→1 | string:str, offset:i32=0, default:dbl=0 | number:dbl, offset past number:i32 | Reads 0 and 1.
str_scan | Scan From String | %→ | input string:str, format string:str=%f, offset:i32=0 | number:dbl, text:str, numbers:[dbl], texts:[str], remaining string:str, offset past scan:i32 | Takes a text apart, such as “T=%f C, %s”. %d %f %x %s %c %[a-z]; %* leaves one out.
str_reverse | Reverse String | cba | string:str | reversed:str | The last character first.
str_rotate | Rotate String | bca | string:str | first char last:str | The first character goes to the end.
str_pick | Append True/False String | T/F… | string:str=, true string:str=, false string:str=, selector:bool | output string:str | Adds one of two texts.
str_overwrite | Replace Substring | a[b]c | string:str, substring:str, offset:i32=0, length:i32=-1 | result string:str, replaced substring:str | Puts a text in the place of another. Length −1: as long as the new one.
# Timing
first_call | First Call? | 1st? | | first call?:bool | True the first time this block runs since the program started.
date_parts | Seconds To Date/Time | 🗓→ | time stamp:dbl=0, UTC?:bool=false | year:i32, month:i32, day:i32, hour:i32, minute:i32, second:dbl, day of week:i32, day of year:i32 | 0: now. Sunday is day 1 of the week.
date_make | Date/Time To Seconds | →🗓 | year:i32=2000, month:i32=1, day:i32=1, hour:i32=0, minute:i32=0, second:dbl=0, UTC?:bool=false | time stamp:dbl | Seconds since 1904, as all times here.
date_read | Scan Date/Time String | %→🗓 | date/time string:str, time format string:str=%Y-%m-%d %H:%M:%S, UTC?:bool=false | time stamp:dbl | Reads a date that was written down.
# Raspberry Pi
pi_open | Open Raspberry Pi | OPEN | | board:board | Takes the pins of the Raspberry Pi that VIcraft runs on, or of a simulated one. Choose which in the right-click menu. Pins go by their GPIO number, not by their place on the header.
pi_digital_read | Pi Digital Read | IN | board:board, pin:i32=27, pull-up:bool=true | board:board, level:bool | Whether a pin is high. With the pull-up, a button between the pin and ground reads low while it is pressed.
pi_digital_write | Pi Digital Write | OUT | board:board, pin:i32=17, level:bool | board:board | Sets a pin high (True, 3.3 V) or low. A pin drives an LED with a resistor; a motor or relay needs a driver.
pi_pwm | Pi PWM Write | PWM | board:board, pin:i32=18, duty %:dbl | board:board | Switches a pin on and off 200 times a second, for this share of the time. Any pin can; it is timed by VIcraft, so a lamp may flicker a little when the Pi is busy.
pi_servo | Pi Servo Write | SERVO | board:board, pin:i32=18, angle °:dbl | board:board | Turns a servo to an angle from 0 to 180. Any pin can; it may tremble a little when the Pi is busy.
pi_tone | Pi Tone | TONE | board:board, pin:i32=12, Hz:dbl | board:board | Sounds a passive buzzer, up to 5000 Hz. 0 is silence.
pi_distance | Pi Ultrasonic Distance | ))) | board:board, trigger pin:i32=23, echo pin:i32=24 | board:board, cm:dbl | The distance an HC-SR04 sees; NaN if nothing answers. Its echo is 5 V: bring it down to 3.3 V with two resistors, or the Pi is damaged.
pi_count | Pi Count Pulses | 123 | board:board, pin:i32=25 | board:board, count:i32 | How often a pin went high since this was first asked, with the pull-up on. Good for fans and flow meters, up to some 2000 pulses a second; much faster ones can run together.
pi_analog_read | Pi Analog Read (MCP3008) | A IN | board:board, channel:i32=0 | board:board, volts:dbl | Volts at a channel of an MCP3008 converter on SPI, device 0. A Raspberry Pi has no analog inputs of its own.
pi_analog_many | Pi Analog Read All (MCP3008) | A[ ] | board:board, channels:i32=8 | board:board, volts:[dbl] | Volts at the first channels of an MCP3008 converter on SPI, device 0.
pi_i2c_scan | Pi I²C Find Devices | I²C ? | board:board | board:board, addresses:[i32] | The addresses that answer on I²C bus 1 (GPIO 2 and 3).
pi_i2c_read | Pi I²C Read Registers | I²C → | board:board, address:i32=72, register:i32=0, bytes:i32=2 | board:board, data:[i32] | Reads bytes from an I²C device, from a register on.
pi_i2c_write | Pi I²C Write Registers | I²C ← | board:board, address:i32=72, register:i32=0, data:[i32] | board:board | Writes bytes to an I²C device, from a register on.
pi_spi | Pi SPI Transfer | SPI | board:board, device:i32=0{CE0,CE1}, data:[i32] | board:board, answer:[i32] | Sends bytes to an SPI device at 1 MHz, mode 0, and gives the bytes that came back meanwhile.
pi_thermometers | Pi 1-Wire Thermometers | °C | board:board | board:board, °C:[dbl] | The temperature of each DS18B20 on the 1-Wire pin (GPIO 4). Each takes about a second.
pi_health | Pi Temperature And Load | CPU | board:board | board:board, processor °C:dbl, busy %:dbl, memory %:dbl | How warm the processor is, how busy, and how full the memory.
pi_close | Close Raspberry Pi | CLOSE | board:board | | Lets go of the pins. PWM, servo and tone end.
# Dialog & Error
err_make | Make Error | !+ | message:str=Something is wrong., error?:bool=true, error in:err | error out:err | An error of your own. One that comes in goes on unchanged.
err_clear | Clear Errors | !× | error in:err | error?:bool, message:str, no error:err | Tells of the error and lets the rest go on without it.
# Signal Measurement
v_to_dbm | Volts To dBm | V→dBm | V rms:N | dBm:D | Power in 50 Ω.
dbm_to_v | dBm To Volts | dBm→V | dBm:N | V rms:D | In 50 Ω.
percent_of | Percent Of | % | x:N, y:N | 100·x/y:D | How many percent of y x is.
# Instruments
visa_open | VISA Open | OPEN | address:str | port:serial | Opens an instrument by its VISA address: TCPIP::192.168.0.5::INSTR, TCPIP::192.168.0.5::5025::SOCKET, USB0::…::INSTR, GPIB0::12::INSTR, a serial port, or SimInstrument. Write, Read, Flush and Close of the Serial group work on it too.
visa_query | Query | ? | port:serial, command:str=*IDN?, timeout ms:i32=5000 | port:serial, answer:str | Sends a command and waits for the line that comes back.
visa_query_numbers | Query Numbers | ?1.2 | port:serial, command:str=READ?, timeout ms:i32=5000 | port:serial, numbers:[dbl] | Sends a command and reads the numbers in the answer, such as “+1.2E0,3.4”.
visa_query_block | Query Waveform | ?∿ | port:serial, command:str=CURV?, format:i32=2{U8,I8,I16 big-endian,I16 little-endian,I32 big-endian,I32 little-endian,SGL big-endian,SGL little-endian,DBL big-endian,DBL little-endian}, timeout ms:i32=10000 | port:serial, data:[dbl] | Sends a command and reads a binary block (#…), as oscilloscopes send their curves.
visa_command | Command | ! | port:serial, command:str, check:bool=false | port:serial | Sends a command with a line feed. With “check” it then asks SYST:ERR? and gives what the instrument complains about as an error.
visa_status | Read Status Byte | STB | port:serial | port:serial, status:i32 | The status byte of an instrument (serial poll).
visa_clear | Device Clear | CLR | port:serial | port:serial | Ends what the instrument is doing and empties its buffers.
visa_trigger | Assert Trigger | TRG | port:serial | port:serial | Gives the instrument its trigger.
visa_find | Find Instruments | LIST | seconds:dbl=1 | addresses:[str] | The addresses of the serial ports, of what the VISA library sees, and of the instruments that answer on the network.
# Network
tcp_open | TCP Open Connection | TCP | address:str=127.0.0.1, remote port:i32=5025, timeout ms:i32=5000 | port:serial | Connects to a program or instrument on the network. Write, Read, Read Line and Close of the Serial group work on it.
tcp_listen | TCP Listen | TCP… | local port:i32=6340, timeout ms:i32=60000 | port:serial, from:str | Waits until somebody connects to this port of this computer.
udp_open | UDP Open | UDP | local port:i32=0 | port:serial | Opens a UDP socket. Port 0: any free one.
udp_write | UDP Write | UDP→ | port:serial, text:str, address:str=127.0.0.1, remote port:i32=61557 | port:serial | Sends one datagram. The address 255.255.255.255 reaches everybody on the network.
udp_read | UDP Read | →UDP | port:serial, timeout ms:i32=5000 | port:serial, text:str, address:str, from port:i32 | Waits for one datagram, and tells who sent it.
modbus_read | Modbus Read | MB→ | port:serial, unit:i32=1, table:i32=2{Coils,Discrete inputs,Holding registers,Input registers}, address:i32=0, count:i32=1, values are:i32=0{0 to 65535,−32768 to 32767,32-bit whole,32-bit float}, low word first:bool=false, timeout ms:i32=1000 | port:serial, values:[dbl] | Reads from a PLC, drive or sensor: RTU over a serial port, TCP over TCP Open Connection with port 502. The first address is 0.
modbus_write | Modbus Write | →MB | port:serial, unit:i32=1, table:i32=1{Coils,Holding registers}, address:i32=0, values:[dbl], values are:i32=0{0 to 65535,−32768 to 32767,32-bit whole,32-bit float}, low word first:bool=false, timeout ms:i32=1000 | port:serial | Writes coils or holding registers of a PLC or drive.
# Constants
c_pi | Pi | π | | π:dbl | 3.14159…
c_2pi | 2 Pi | 2π | | 2π:dbl | A full turn in radians.
c_e | Euler's Number | e | | e:dbl | 2.71828…, the base of the natural logarithm.
c_inf | Infinity | ∞ | | ∞:dbl | Larger than every number.
c_nan | Not a Number | NaN | | NaN:dbl | No number. A curve has a gap there.
c_eps | Machine Epsilon | ε | | ε:dbl | The smallest step a DBL can make at 1.
c_light | Speed of Light | c | | c:dbl | 299 792 458 m/s.
c_planck | Planck Constant | h | | h:dbl | 6.62607015e−34 J s.
c_boltzmann | Boltzmann Constant | kB | | kB:dbl | 1.380649e−23 J/K.
c_avogadro | Avogadro Constant | NA | | NA:dbl | 6.02214076e23 per mol.
c_charge | Elementary Charge | q | | q:dbl | 1.602176634e−19 C.
c_gas | Gas Constant | R | | R:dbl | 8.314462618 J/(mol K).
c_gravity | Gravitational Constant | G | | G:dbl | 6.6743e−11 m³/(kg s²).
c_faraday | Faraday Constant | F | | F:dbl | 96 485.33 C/mol.
c_electron | Electron Mass | me | | me:dbl | 9.10938e−31 kg.
# Numeric
sign | Sign | ± | x:N | sign:D | −1, 0 or 1.
trunc | Round Toward Zero | trunc | x:N | whole:D | Drops the decimals.
frac | Fractional Part | frac | x:N | fraction:D | What stands after the decimal point.
cbrt | Cube Root | ∛x | x:N | ∛x:D | The cube root, also of numbers below 0.
round_to | Round To Multiple | ≈n | x:N, step:dbl=1 | rounded:D | To the nearest multiple of the step.
scale2 | Scale By Power Of 2 | x2ⁿ | x:N, n:dbl=1 | x2ⁿ:D | Multiplies by 2 n times.
# Trigonometric
asin | Inverse Sine | asin | x:N | asin x:D | The angle, in radians, with this sine.
acos | Inverse Cosine | acos | x:N | acos x:D | The angle, in radians, with this cosine.
atan | Inverse Tangent | atan | x:N | atan x:D | The angle, in radians, with this tangent.
sec | Secant | sec | x:N | sec x:D | 1 / cos x.
csc | Cosecant | csc | x:N | csc x:D | 1 / sin x.
cot | Cotangent | cot | x:N | cot x:D | 1 / tan x.
asec | Inverse Secant | asec | x:N | asec x:D | The angle with this secant.
acsc | Inverse Cosecant | acsc | x:N | acsc x:D | The angle with this cosecant.
acot | Inverse Cotangent | acot | x:N | acot x:D | The angle with this cotangent, from 0 to π.
sincos | Sine & Cosine | sin cos | x:N | sin x:D, cos x:D | Both at once.
sinc | Sinc | sinc | x:N | sinc x:D | sin(x) / x, and 1 at 0.
hypot | Hypotenuse | √x²+y² | x:N, y:N | length:D | The square root of x² + y².
deg2rad | Degrees To Radians | °→rad | degrees:N | radians:D | Multiplies by π/180.
rad2deg | Radians To Degrees | rad→° | radians:N | degrees:D | Multiplies by 180/π.
wrap_angle | Wrap Angle | ±π | radians:N | wrapped:D | The same angle between −π and π.
# Hyperbolic
sinh | Hyperbolic Sine | sinh | x:N | sinh x:D | (eˣ − e⁻ˣ) / 2.
cosh | Hyperbolic Cosine | cosh | x:N | cosh x:D | (eˣ + e⁻ˣ) / 2.
tanh | Hyperbolic Tangent | tanh | x:N | tanh x:D | sinh x / cosh x.
sech | Hyperbolic Secant | sech | x:N | sech x:D | 1 / cosh x.
csch | Hyperbolic Cosecant | csch | x:N | csch x:D | 1 / sinh x.
coth | Hyperbolic Cotangent | coth | x:N | coth x:D | 1 / tanh x.
asinh | Inverse Hyperbolic Sine | asinh | x:N | asinh x:D | The number with this hyperbolic sine.
acosh | Inverse Hyperbolic Cosine | acosh | x:N | acosh x:D | The number with this hyperbolic cosine.
atanh | Inverse Hyperbolic Tangent | atanh | x:N | atanh x:D | The number with this hyperbolic tangent.
# Exponential
exp2 | Power Of 2 | 2ˣ | x:N | 2ˣ:D | 2 to the power of x.
exp10 | Power Of 10 | 10ˣ | x:N | 10ˣ:D | 10 to the power of x.
expm1 | Exponential Minus 1 | eˣ−1 | x:N | eˣ−1:D | Exact also for very small x.
log2 | Logarithm Base 2 | log₂ | x:N | log₂ x:D | How often 2 goes into x as a factor.
ln1p | Natural Logarithm Of 1+x | ln 1+x | x:N | ln(1+x):D | Exact also for very small x.
logb | Logarithm Base B | logb | x:N, base:dbl=10 | log x:D | The logarithm to any base.
root | N-th Root | ⁿ√x | x:N, n:dbl=3 | root:D | The number that gives x when multiplied by itself n times.
logistic | Logistic Function | S | x:N | y:D | 1 / (1 + e⁻ˣ): rises from 0 to 1.
to_db | Linear To Decibels | →dB | amplitude:N | dB:D | 20 log₁₀ of an amplitude.
from_db | Decibels To Linear | dB→ | dB:N | amplitude:D | The amplitude for so many decibels.
# Discrete Math
gcd | Greatest Common Divisor | gcd | x:N, y:N | gcd:D | The largest whole number that divides both.
lcm | Least Common Multiple | lcm | x:N, y:N | lcm:D | The smallest number that both divide.
mod | Modulo | mod | x:N, y:N | x mod y:D | What is left of a division, never with another sign than y.
rem | Remainder | rem | x:N, y:N | remainder:D | What is left of a division, with the sign of x.
factorial | Factorial | n! | n:N | n!:D | 1 · 2 · 3 … n.
binomial | Binomial Coefficient | n k | n:N, k:N | n over k:D | In how many ways k of n things can be picked.
permutations | Permutations | nPk | n:N, k:N | arrangements:D | In how many ways k of n things can be put in a row.
is_prime | Prime Number? | p? | x:dbl | prime?:bool | Whether only 1 and the number itself divide it.
factors | Prime Factors | 2·3·5 | x:dbl | factors:[dbl] | The primes whose product is x.
primes | Prime Numbers Up To N | 2,3,5 | N:i32 | primes:[dbl] | All primes up to N.
# Special Functions
gamma | Gamma Function | Γ | x:N | Γ(x):D | (x − 1)! for whole numbers, smooth between.
ln_gamma | Logarithm of Gamma | ln Γ | x:N | ln Γ(x):D | For x where Γ itself is too large.
digamma | Digamma | ψ | x:N | ψ(x):D | The slope of ln Γ.
beta | Beta Function | B | a:N, b:N | B:D | Γ(a) Γ(b) / Γ(a + b).
gamma_inc | Incomplete Gamma | P(a,x) | a:N, x:N | P(a,x):D | The part of Γ(a) up to x, from 0 to 1.
erf | Error Function | erf | x:N | erf x:D | From −1 to 1.
erfc | Complementary Error Function | erfc | x:N | erfc x:D | 1 − erf x, exact also where that is tiny.
bessel_j | Bessel Function J | Jₙ | n:N, x:N | Jₙ(x):D | First kind, of whole order n.
bessel_y | Bessel Function Y | Yₙ | n:N, x:N | Yₙ(x):D | Second kind, of whole order n.
bessel_i | Modified Bessel Function I | Iₙ | n:N, x:N | Iₙ(x):D | Modified, first kind, of whole order n.
bessel_k | Modified Bessel Function K | Kₙ | n:N, x:N | Kₙ(x):D | Modified, second kind, of whole order n.
sin_int | Sine Integral | Si | x:N | Si(x):D | The area under sin(t)/t from 0 to x.
cos_int | Cosine Integral | Ci | x:N | Ci(x):D | For x above 0.
exp_int | Exponential Integral | Ei | x:N | Ei(x):D | The area under eᵗ/t up to x.
elliptic_k | Elliptic Integral K | K(m) | m:N | K:D | Complete, first kind; m is k².
elliptic_e | Elliptic Integral E | E(m) | m:N | E:D | Complete, second kind; m is k².
chebyshev | Chebyshev Polynomial | Tₙ | n:N, x:N | Tₙ(x):D | Of degree n.
legendre | Legendre Polynomial | Pₙ | n:N, x:N | Pₙ(x):D | Of degree n.
hermite | Hermite Polynomial | Hₙ | n:N, x:N | Hₙ(x):D | Of degree n, as physicists write it.
laguerre | Laguerre Polynomial | Lₙ | n:N, x:N | Lₙ(x):D | Of degree n.
# Formula
formula | Formula | f(x) | formula:str=a*sin(x)+b, x:N, a:dbl=1, b:dbl=0, c:dbl=0 | y:D | Works out a formula you write, for a number or a whole array. + − * / ^ %, < > == && ||, if(c, t, f), pi, e, and sin, exp, ln, log, sqrt, abs, round, min, max, atan2, mod…
formula_plot | Plot Formula | y=f(x) | formula:str=sin(x)/x, from:dbl=-10, to:dbl=10, points:i32=500 | X:[dbl], Y:[dbl], curve:{[dbl],[dbl]} | The points of a formula of x. Wire “curve” to an XY graph.
formula_xy | Formula Of X And Y | f(x,y) | formula:str=sin(x)*cos(y), X:[dbl], Y:[dbl] | table:[[dbl]] | A table with the formula at each X and Y, for an intensity graph.
find_zero | Find Zero | f=0 | formula:str=cos(x)-x, start:dbl=0, end:dbl=1 | zero:dbl | Where the formula of x is 0. Its sign must differ at the start and the end.
all_zeros | Find All Zeros | f=0 ⋯ | formula:str=sin(x), start:dbl=0, end:dbl=10 | zeros:[dbl] | All places in the range where the formula of x crosses 0.
minimum | Find Minimum | min f | formula:str=x^2-2*x, start:dbl=-10, end:dbl=10 | x:dbl, minimum:dbl | Where in the range the formula of x is lowest. For the highest, put a minus before it.
minimum_many | Minimum of Several Variables | min f⃗ | formula:str=(x0-1)^2+(x1-2)^2, start:[dbl] | x:[dbl], minimum:dbl | Goes downhill from the start. The formula has x0, x1…, one for each starting value.
ode | Solve Differential Equations | dy/dt | formulas:[str], start values:[dbl], t start:dbl=0, t end:dbl=10, steps:i32=500 | t:[dbl], y:[[dbl]] | One formula for the slope of each of y0, y1…; they may use t and all the y. Row k of the table is yk.
# Linear Algebra
mat_mul | Matrix Multiply | A×B | A:[[dbl]], B:[[dbl]] | A×B:[[dbl]] | Rows times columns.
mat_vec | Matrix × Vector | A×v | A:[[dbl]], v:[dbl] | A×v:[dbl] | Rows times the vector.
dot | Dot Product | a·b | a:[dbl], b:[dbl] | a·b:dbl | The sum of the products.
cross | Cross Product | a×b | a:[dbl], b:[dbl] | a×b:[dbl] | A vector at right angles to both; for vectors of three.
outer | Outer Product | a⊗b | a:[dbl], b:[dbl] | table:[[dbl]] | Every number of a times every number of b.
unit_vector | Unit Vector | v/|v| | v:[dbl] | unit:[dbl], length:dbl | The same direction with length 1.
solve | Solve Linear Equations | Ax=b | A:[[dbl]], b:[dbl] | x:[dbl] | The x for which A·x = b; the best one, if there are more equations than unknowns.
inverse | Inverse Matrix | A⁻¹ | A:[[dbl]] | A⁻¹:[[dbl]] | The matrix that undoes A.
pseudo_inverse | Pseudoinverse | A⁺ | A:[[dbl]] | A⁺:[[dbl]] | As near to an inverse as there is, for any shape.
det | Determinant | det | A:[[dbl]] | det A:dbl | 0 if the matrix has no inverse.
trace | Trace | tr | A:[[dbl]] | trace:dbl | The sum of the diagonal.
mat_rank | Matrix Rank | rank | A:[[dbl]] | rank:i32 | How many rows say something new.
mat_norm | Matrix Norm | ‖A‖ | A:[[dbl]], kind:i32=0{Frobenius,Largest column sum,Largest row sum,Largest singular value} | norm:dbl | How large the matrix is.
mat_cond | Condition Number | cond | A:[[dbl]] | condition:dbl | How much errors can grow when it is solved.
eigen | Eigenvalues and Vectors | λ v | A:[[dbl]] | values:[dbl], vectors:[[dbl]] | For a symmetric matrix, largest first. Each column is a vector.
eigen_any | Eigenvalues of Any Matrix | λ | A:[[dbl]] | real:[dbl], imaginary:[dbl] | Also those that are complex.
lu | LU Factorization | L U | A:[[dbl]] | L:[[dbl]], U:[[dbl]], P:[[dbl]] | P·A = L·U.
qr | QR Factorization | Q R | A:[[dbl]] | Q:[[dbl]], R:[[dbl]] | A = Q·R, the columns of Q at right angles.
cholesky | Cholesky Factorization | L Lᵀ | A:[[dbl]] | L:[[dbl]] | A = L·Lᵀ, for a symmetric positive definite matrix.
svd | Singular Value Decomposition | U S V | A:[[dbl]] | U:[[dbl]], S:[dbl], V:[[dbl]] | A = U·S·Vᵀ.
mat_power | Matrix Power | Aⁿ | A:[[dbl]], n:i32=2 | Aⁿ:[[dbl]] | The matrix times itself n times.
mat_exp | Matrix Exponential | eᴬ | A:[[dbl]] | eᴬ:[[dbl]] | As the series of e, with matrices.
kronecker | Kronecker Product | A⊗B | A:[[dbl]], B:[[dbl]] | A⊗B:[[dbl]] | B, once for every number of A.
identity | Identity Matrix | I | size:i32=3 | I:[[dbl]] | Ones on the diagonal.
diag | Diagonal Matrix | diag | diagonal:[dbl] | A:[[dbl]] | These numbers on the diagonal, else 0.
diag_of | Get Diagonal | ⋱ | A:[[dbl]] | diagonal:[dbl] | The numbers on the diagonal.
# Fitting
fit_poly | Polynomial Fit | aₙxⁿ | X:[dbl], Y:[dbl], order:i32=2 | coefficients:[dbl], fit:[dbl], R²:dbl | The best polynomial of this order; the coefficient of x⁰ comes first.
fit_exp | Exponential Fit | a·eᵇˣ | X:[dbl], Y:[dbl], with offset:bool=false | a:dbl, b:dbl, offset:dbl, errors:[dbl], fit:[dbl], R²:dbl | y = a·exp(b·x) + offset.
fit_power | Power Fit | a·xᵇ | X:[dbl], Y:[dbl] | a:dbl, b:dbl, errors:[dbl], fit:[dbl], R²:dbl | y = a·xᵇ.
fit_log | Logarithm Fit | a+b ln | X:[dbl], Y:[dbl] | a:dbl, b:dbl, errors:[dbl], fit:[dbl], R²:dbl | y = a + b·ln x.
fit_gauss | Gaussian Peak Fit | ∧ | X:[dbl], Y:[dbl] | height:dbl, center:dbl, sigma:dbl, offset:dbl, errors:[dbl], fit:[dbl], R²:dbl | One peak on a flat ground. For several, use Peak Fit.
fit_formula | Nonlinear Curve Fit | fit f | X:[dbl], Y:[dbl], formula:str=a*exp(-x/b)+c, first guess:[dbl] | values:[dbl], errors:[dbl], fit:[dbl], R²:dbl | Fits any formula of x with the unknowns a, b, c, d, f, g, h, k; one first guess for each.
fit_linear | General Linear Fit | ΣcₖHₖ | H:[[dbl]], Y:[dbl] | coefficients:[dbl], errors:[dbl], fit:[dbl], R²:dbl | The best sum of the rows of H.
fit_robust | Robust Line Fit | ⟋ ° | X:[dbl], Y:[dbl] | slope:dbl, intercept:dbl, fit:[dbl], R²:dbl | A line that points far off do not pull away (Theil–Sen).
fit_quality | Goodness of Fit | R² | Y:[dbl], fit:[dbl] | R²:dbl, RMSE:dbl, SSE:dbl, residuals:[dbl] | How well a fit describes the data.
# Interpolation
interpolate | Interpolate 1D | ∙╱∙ | X:[dbl], Y:[dbl], x:N, method:i32=1{Nearest,Linear,Cubic spline,Smooth (no overshoot)}, outside:i32=0{NaN,Hold the end values,Go on} | y:D | The value between the points.
resample | Resample Evenly | ∙∙∙ | X:[dbl], Y:[dbl], points:i32=500, method:i32=2{Nearest,Linear,Cubic spline,Smooth (no overshoot)} | X new:[dbl], Y new:[dbl] | The same curve at even steps of X.
interpolate_poly | Polynomial Interpolation | Pₙ | X:[dbl], Y:[dbl], x:N | y:D | The one polynomial through all points. For more than ten points use a spline.
threshold | Threshold 1D Array | ⊣y | array:[dbl], y:dbl | index:dbl | At which index, with a fraction, the array first crosses y. NaN if it does not.
interpolate_index | Interpolate 1D Array | [i,f] | array:[dbl], index:N | value:D | The value at an index with a fraction.
interpolate_2d | Interpolate 2D | ▦ | table:[[dbl]], row:dbl, column:dbl | value:dbl | The value between four neighbours of a table.
# Integration & Differentiation
area_steps | Numeric Integration | ∫ | Y:[dbl], dt:dbl=1, method:i32=1{Trapezoidal,Simpson} | area:dbl | The area under samples at even steps.
area_xy | Integrate X And Y | ∫dx | X:[dbl], Y:[dbl] | area:dbl | The area under points at any X.
area_formula | Integrate Formula | ∫f | formula:str=exp(-x^2), from:dbl=0, to:dbl=1 | area:dbl | The area under a formula of x.
slope_xy | Derivative Of X And Y | dy/dx | X:[dbl], Y:[dbl] | dY/dX:[dbl] | The slope at each point.
slope_formula | Derivative Of Formula | f′ | formula:str=sin(x), x:N | slope:D | The slope of a formula at x.
second_diff | Second Derivative | d²y | Y:[dbl], dt:dbl=1 | d²Y/dt²:[dbl] | How the slope changes.
arc_length | Arc Length | ⌒ | X:[dbl], Y:[dbl] | length:dbl | How long the curve through the points is.
diff | Differences | Δ | Y:[dbl] | ΔY:[dbl] | Each number minus the one before; one fewer than there were.
cumsum | Cumulative Sum | Σ… | X:[dbl] | sums:[dbl] | The sum so far, at each number.
cumprod | Cumulative Product | Π… | X:[dbl] | products:[dbl] | The product so far, at each number.
array_product | Multiply Array Elements | Π | X:[dbl] | product:dbl | All numbers multiplied.
# Statistics
median | Median | x̃ | X:[dbl] | median:dbl | The one in the middle.
mode | Mode | mode | X:[dbl] | mode:dbl, times:i32 | The value that comes most often.
variance | Variance | σ² | X:[dbl] | sample:dbl, population:dbl | The mean square distance from the mean.
std_error | Standard Error | σ/√n | X:[dbl] | standard error:dbl | How uncertain the mean is.
spread | Range | ↔ | X:[dbl] | range:dbl, min:dbl, max:dbl | From the smallest to the largest.
percentile | Percentile | % | X:[dbl], percent:N | value:D | So many percent of the numbers are below it.
quartiles | Quartiles | ¼½¾ | X:[dbl] | lower:dbl, median:dbl, upper:dbl, distance:dbl | They cut the sorted numbers into four equal parts.
skewness | Skewness | skew | X:[dbl] | skewness:dbl | Above 0: a longer tail to the right.
kurtosis | Kurtosis | kurt | X:[dbl] | kurtosis:dbl | 3 for a normal distribution; more with heavy tails.
moment | Moment About Mean | mₙ | X:[dbl], order:i32=2 | moment:dbl | The mean of (x − mean) to this power.
mean_geo | Geometric Mean | ⁿ√Π | X:[dbl] | mean:dbl | For growth rates.
mean_harm | Harmonic Mean | n/Σ | X:[dbl] | mean:dbl | For speeds.
mean_weighted | Weighted Mean | Σwx | X:[dbl], weights:[dbl] | mean:dbl, std dev:dbl | Some numbers count more.
mean_trimmed | Trimmed Mean | x̄ ✂ | X:[dbl], percent left out:dbl=20 | mean:dbl | Without the smallest and the largest.
mad | Median Absolute Deviation | MAD | X:[dbl] | MAD:dbl | A spread that outliers do not change.
zscore | Standardize | z | X:[dbl] | z:[dbl], mean:dbl, std dev:dbl | Mean 0 and standard deviation 1.
normalise | Normalize 0 To 1 | 0…1 | X:[dbl] | scaled:[dbl] | The smallest becomes 0, the largest 1.
rank_values | Ranks | 1 2 3 | X:[dbl] | ranks:[dbl] | 1 for the smallest; equal ones share.
covariance | Covariance | cov | X:[dbl], Y:[dbl] | covariance:dbl | How two rows of numbers go together.
correlation | Correlation | r | X:[dbl], Y:[dbl] | r:dbl, p:dbl, rank r:dbl | From −1 to 1; p tells how likely chance gives that. Rank r is Spearman's.
cov_matrix | Covariance Matrix | cov▦ | rows:[[dbl]] | covariance:[[dbl]], correlation:[[dbl]] | Every row with every other.
confidence | Confidence Interval | ├x̄┤ | X:[dbl], percent:dbl=95 | low:dbl, mean:dbl, high:dbl | Where the true mean lies, with this confidence.
t_test_one | T Test, One Sample | t₁ | X:[dbl], expected mean:dbl=0 | t:dbl, p:dbl, degrees of freedom:dbl | Is the mean another than expected? Small p: yes.
t_test_two | T Test, Two Samples | t₂ | X:[dbl], Y:[dbl], kind:i32=0{Different variances,Equal variances,Paired} | t:dbl, p:dbl, degrees of freedom:dbl | Do two means differ? Small p: yes.
f_test | F Test | F | X:[dbl], Y:[dbl] | F:dbl, p:dbl | Do two variances differ? Small p: yes.
chi2_test | Chi Square Test | χ² | observed:[dbl], expected:[dbl] | χ²:dbl, p:dbl, degrees of freedom:dbl | Do the counts differ from those expected? Small p: yes.
anova | ANOVA, One Way | F▦ | groups:[[dbl]] | F:dbl, p:dbl, between:dbl, within:dbl | Do the means of several groups differ? One group in each row.
# Probability
normal_pdf | Normal Density | ∩ | x:N, mean:dbl=0, std dev:dbl=1 | density:D | The bell curve.
normal_cdf | Normal Distribution | Φ | x:N, mean:dbl=0, std dev:dbl=1 | probability:D | The part below x.
normal_inv | Inverse Normal | Φ⁻¹ | probability:N, mean:dbl=0, std dev:dbl=1 | x:D | Below which x lies this part.
t_cdf | T Distribution | T | t:N, degrees of freedom:dbl=10 | probability:D | The part below t.
t_inv | Inverse T | T⁻¹ | probability:N, degrees of freedom:dbl=10 | t:D | Below which t lies this part.
chi2_cdf | Chi Square Distribution | Χ² | x:N, degrees of freedom:dbl=10 | probability:D | The part below x.
chi2_inv | Inverse Chi Square | Χ²⁻¹ | probability:N, degrees of freedom:dbl=10 | x:D | Below which x lies this part.
f_cdf | F Distribution | F(x) | x:N, numerator:dbl=5, denominator:dbl=10 | probability:D | The part below x.
f_inv | Inverse F | F⁻¹ | probability:N, numerator:dbl=5, denominator:dbl=10 | x:D | Below which x lies this part.
exp_cdf | Exponential Distribution | 1−e | x:N, mean:dbl=1 | probability:D | Waiting times.
weibull_cdf | Weibull Distribution | Wb | x:N, shape:dbl=2, scale:dbl=1 | probability:D | How long things last.
binomial_p | Binomial Distribution | Bin | hits:dbl, tries:dbl=10, chance:dbl=0.5 | exactly:dbl, at most:dbl | How likely are so many hits.
poisson_p | Poisson Distribution | Poi | events:dbl, mean:dbl=5 | exactly:dbl, at most:dbl | How likely are so many events.
rand_uniform | Uniform Random Numbers | ⚄… | samples:i32=100, min:dbl=0, max:dbl=1 | numbers:[dbl] | All equally likely.
rand_normal | Gaussian Random Numbers | ⚄∩ | samples:i32=100, mean:dbl=0, std dev:dbl=1 | numbers:[dbl] | Bell-shaped, like most noise.
rand_exp | Exponential Random Numbers | ⚄e | samples:i32=100, mean:dbl=1 | numbers:[dbl] | Times between chance events.
rand_poisson | Poisson Random Numbers | ⚄P | samples:i32=100, mean:dbl=5 | numbers:[dbl] | Counts of chance events.
rand_whole | Random Whole Number | ⚄ | min:i32=1, max:i32=6 | number:i32 | Like a die.
shuffle | Shuffle | ⤮ | X:[dbl] | shuffled:[dbl] | The same numbers in a random order.
# Polynomial
poly_value | Polynomial Evaluation | P(x) | P:[dbl], x:N | P(x):D | The coefficient of x⁰ comes first, in all these blocks.
poly_add | Add Polynomials | P+Q | P:[dbl], Q:[dbl] | P+Q:[dbl] | Coefficient by coefficient.
poly_mul | Multiply Polynomials | P·Q | P:[dbl], Q:[dbl] | P·Q:[dbl] | Every term with every other.
poly_div | Divide Polynomials | P/Q | P:[dbl], Q:[dbl] | quotient:[dbl], remainder:[dbl] | P = quotient · Q + remainder.
poly_slope | Polynomial Derivative | P′ | P:[dbl] | P′:[dbl] | The slope as a polynomial.
poly_area | Polynomial Integral | ∫P | P:[dbl] | ∫P:[dbl] | The area as a polynomial, 0 at 0.
poly_roots | Polynomial Roots | P=0 | P:[dbl] | real:[dbl], imaginary:[dbl] | All roots, also the complex ones.
poly_from_roots | Polynomial From Roots | (x−r) | roots:[dbl] | P:[dbl] | The polynomial that is 0 there.
quadratic | Quadratic Equation | ax² | a:dbl, b:dbl, c:dbl | real:[dbl], imaginary:[dbl] | Both x for which a·x² + b·x + c = 0.
# Geometry
to_polar | Cartesian To Polar | r,θ | x:N, y:N | r:D, θ:D | Length and angle in radians.
from_polar | Polar To Cartesian | x,y | r:N, θ:N | x:D, y:D | From length and angle in radians.
to_sphere | Cartesian To Spherical | r,θ,φ | x:dbl, y:dbl, z:dbl | r:dbl, θ:dbl, φ:dbl | θ from the z axis, φ round it.
from_sphere | Spherical To Cartesian | x,y,z | r:dbl, θ:dbl, φ:dbl | x:dbl, y:dbl, z:dbl | θ from the z axis, φ round it.
rotate_2d | Rotate Points | ↺ | X:[dbl], Y:[dbl], degrees:dbl=90 | X turned:[dbl], Y turned:[dbl] | Round 0, 0, against the clock.
rotate_3d | Rotate Point In Space | ↺xyz | point:[dbl], x °:dbl=0, y °:dbl=0, z °:dbl=0 | turned:[dbl] | Round x, then y, then z.
distance | Distance | ↔d | a:[dbl], b:[dbl] | distance:dbl | Between two points of any dimension.
angle_between | Angle Between Vectors | ∠ | a:[dbl], b:[dbl] | degrees:dbl | From 0 to 180.
polygon | Polygon Area | ⬠ | X:[dbl], Y:[dbl] | area:dbl, perimeter:dbl, center x:dbl, center y:dbl | From its corners in order.
inside_polygon | Point In Polygon? | ⬠? | X:[dbl], Y:[dbl], x:dbl, y:dbl | inside?:bool | Whether the point lies inside.
# Array
range | Number Range | a:s:b | from:dbl=0, to:dbl=10, step:dbl=1 | numbers:[dbl] | From, to and every step between.
logspace | Logarithmic Range | 1,10,… | from:dbl=1, to:dbl=1000, points:i32=50 | numbers:[dbl] | Each one the same factor larger.
# Signal Generation
sig_square | Square Wave | ⊓⊔ | samples:i32=1000, amplitude:dbl=1, frequency Hz:dbl=10, rate Hz:dbl=1000, phase °:dbl=0, duty %:dbl=50 | wave:[dbl] | High for so much of each turn, then low.
sig_triangle | Triangle Wave | /\/ | samples:i32=1000, amplitude:dbl=1, frequency Hz:dbl=10, rate Hz:dbl=1000, phase °:dbl=0 | wave:[dbl] | Goes straight up and down.
sig_sawtooth | Sawtooth Wave | /|/| | samples:i32=1000, amplitude:dbl=1, frequency Hz:dbl=10, rate Hz:dbl=1000, phase °:dbl=0 | wave:[dbl] | Rises, then falls at once.
sig_formula | Formula Waveform | f(t) | formula:str=sin(2*pi*10*t), samples:i32=1000, rate Hz:dbl=1000 | t:[dbl], wave:[dbl] | Any formula of the time t in seconds.
sig_chirp | Chirp | ∿∿ᵐ | samples:i32=1000, amplitude:dbl=1, from Hz:dbl=1, to Hz:dbl=50, rate Hz:dbl=1000, sweep:i32=0{Linear,Logarithmic} | chirp:[dbl] | A sine whose frequency goes from one to the other.
sig_tones | Multitone | Σ∿ | samples:i32=1000, amplitudes:[dbl], frequencies Hz:[dbl], rate Hz:dbl=1000 | wave:[dbl] | Several sines at once.
sig_damped | Damped Sine | ∿↘ | samples:i32=1000, amplitude:dbl=1, frequency Hz:dbl=20, rate Hz:dbl=1000, decay s:dbl=0.2 | wave:[dbl] | Dies away; after the decay time it has 37 % left.
sig_impulse | Impulse | ⊥ | samples:i32=128, amplitude:dbl=1, at:i32=0 | impulse:[dbl] | One sample, all others 0.
sig_step | Step | _⎾ | samples:i32=128, amplitude:dbl=1, at:i32=64 | step:[dbl] | 0 before, the amplitude from there on.
sig_pulse | Pulse | ⊓ | samples:i32=128, amplitude:dbl=1, at:i32=32, width:i32=32 | pulse:[dbl] | High for so many samples.
sig_sinc | Sinc Wave | sinc | samples:i32=128, amplitude:dbl=1, center:dbl=64, width:dbl=8 | wave:[dbl] | sin(πx)/(πx), with zeros at each width.
sig_gauss_pulse | Gaussian Pulse | ∩ | samples:i32=128, amplitude:dbl=1, center:dbl=64, sigma:dbl=10 | pulse:[dbl] | A bell, in samples.
sig_gnoise | Gaussian White Noise | noise∩ | samples:i32=1000, std dev:dbl=1 | noise:[dbl] | As strong at all frequencies.
sig_pink | Pink Noise | 1/f | samples:i32=1000, std dev:dbl=1, exponent:dbl=1 | noise:[dbl] | Weaker at high frequencies: 1 is pink, 2 brown.
sig_prbs | Random Binary Signal | 0110 | samples:i32=1000, amplitude:dbl=1, hold:i32=10 | signal:[dbl] | High or low by chance, each held for some samples.
# Signal Operation
sig_convolve | Convolution | X∗H | X:[dbl], H:[dbl], length:i32=0{Full,As X} | X∗H:[dbl] | X with the response H at every sample.
sig_deconvolve | Deconvolution | ∗⁻¹ | X∗H:[dbl], H:[dbl], softness:dbl=0 | X:[dbl] | Undoes a convolution. With noise, a softness such as 0.001 helps.
sig_correlate | Cross-Correlation | X⋆Y | X:[dbl], Y:[dbl], normalize:bool=true | lag:[dbl], correlation:[dbl] | How alike two signals are when one is shifted.
sig_autocorrelate | Autocorrelation | X⋆X | X:[dbl] | correlation:[dbl] | How alike a signal is to itself later on; 1 at the start. Shows what repeats.
sig_find_delay | Delay Between Signals | Δt | X:[dbl], Y:[dbl], rate Hz:dbl=1000 | delay s:dbl, likeness:dbl | How much later Y comes than X.
sig_shift | Shift | →n | X:[dbl], samples:i32=1, turn round:bool=false | shifted:[dbl] | Later by so many samples; what falls out comes in again if it turns round.
sig_pad | Zero Pad | …000 | X:[dbl], length (0 = power of 2):i32=0 | padded:[dbl] | Zeros at the end.
sig_clip | Clip | ⎴⎵ | X:[dbl], lower:dbl=-1, upper:dbl=1 | clipped:[dbl], how many:i32 | Holds a signal between two limits.
sig_detrend | Detrend | ⟋→_ | X:[dbl], take out:i32=1{Mean,Straight line} | flat:[dbl], slope:dbl, start:dbl | Takes the mean or the best line away.
sig_decimate | Decimate | ↓n | X:[dbl], factor:i32=2, how:i32=2{Every n-th,Mean of n,Low-pass first} | fewer:[dbl] | Fewer samples.
sig_resample | Change Sampling Rate | ⇅Hz | X:[dbl], rate Hz:dbl=1000, new rate Hz:dbl=500 | resampled:[dbl] | The same signal at another rate, without false tones.
sig_unwrap | Unwrap Phase | 2π↗ | phase:[dbl], unit:i32=0{Radians,Degrees} | unwrapped:[dbl] | Takes out the jumps of whole turns.
sig_quantize | Quantize | ⌗bits | X:[dbl], bits:i32=8, min:dbl=-1, max:dbl=1 | quantized:[dbl], step:dbl | As a converter with so many bits would give it.
sig_segments | Cut Into Segments | ▤ | X:[dbl], length:i32=100, step:i32=100 | segments:[[dbl]] | One row for each piece.
sig_average | Average of Rows | x̄▤ | rows:[[dbl]] | mean:[dbl], std dev:[dbl] | Many recordings of the same thing, averaged point by point.
sig_envelope | Envelope Of Extremes | ⎴∿⎵ | X:[dbl], width:i32=21 | upper:[dbl], lower:[dbl] | Lines along the tops and the bottoms.
# Windows
sig_window | Apply Window | ∩× | X:[dbl], window:i32=1{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top,Triangle,Cosine,Kaiser,Gaussian,Tukey}, parameter (0 = usual):dbl=0 | windowed:[dbl], gain:dbl, noise bandwidth:dbl | Fades both ends, so that a spectrum gets clean peaks. The parameter is for Kaiser, Gaussian and Tukey.
sig_window_make | Window | ∩ | samples:i32=128, window:i32=1{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top,Triangle,Cosine,Kaiser,Gaussian,Tukey}, parameter (0 = usual):dbl=0 | window:[dbl] | The window by itself.
# Filters
sig_iir | Digital Filter (IIR) | IIR | X:[dbl], type:i32=0{Low-pass,High-pass,Band-pass,Band-stop}, design:i32=0{Butterworth,Chebyshev,Inverse Chebyshev,Bessel,Elliptic}, rate Hz:dbl=1000, low cutoff Hz:dbl=50, high cutoff Hz:dbl=100, order:i32=4, ripple dB:dbl=0.5, attenuation dB:dbl=60, no delay:bool=false | filtered:[dbl] | The classical filters. Low-pass and high-pass use the low cutoff. “No delay” runs it forwards and backwards.
sig_iir_response | Filter Response | dB(f) | type:i32=0{Low-pass,High-pass,Band-pass,Band-stop}, design:i32=0{Butterworth,Chebyshev,Inverse Chebyshev,Bessel,Elliptic}, rate Hz:dbl=1000, low cutoff Hz:dbl=50, high cutoff Hz:dbl=100, order:i32=4, ripple dB:dbl=0.5, attenuation dB:dbl=60, points:i32=500 | frequency:[dbl], gain dB:[dbl], phase °:[dbl] | What Digital Filter (IIR) does with each frequency.
sig_fir | FIR Filter | FIR | X:[dbl], type:i32=0{Low-pass,High-pass,Band-pass,Band-stop}, rate Hz:dbl=1000, low cutoff Hz:dbl=50, high cutoff Hz:dbl=100, taps:i32=101, window:i32=2{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top,Triangle,Cosine} | filtered:[dbl], coefficients:[dbl] | Keeps the shape of a signal and does not delay it. More taps make it steeper.
sig_fir_apply | FIR Filter With Coefficients | b | X:[dbl], coefficients:[dbl] | filtered:[dbl] | Your own weights, their middle on each sample.
sig_iir_apply | IIR Filter With Coefficients | b/a | X:[dbl], forward:[dbl], reverse:[dbl] | filtered:[dbl] | a₀·yₖ = Σ b·x − Σ a·y, as in textbooks.
sig_notch | Notch Filter | ⊔ Hz | X:[dbl], rate Hz:dbl=1000, frequency Hz:dbl=50, sharpness:dbl=30 | filtered:[dbl] | Takes one frequency out, such as mains hum.
sig_band | FFT Filter | ⊓ Hz | X:[dbl], rate Hz:dbl=1000, from Hz:dbl=0, to Hz:dbl=50, take out:bool=false | filtered:[dbl] | Keeps exactly these frequencies, or takes them out.
sig_median | Median Filter | med | X:[dbl], width:i32=5 | filtered:[dbl] | Removes spikes and keeps edges.
sig_savgol | Savitzky-Golay Filter | SG | X:[dbl], width:i32=11, order:i32=3, derivative:i32=0{None,First,Second}, dt:dbl=1 | filtered:[dbl] | Smooths and keeps the height of peaks; also gives smooth derivatives.
sig_gauss_smooth | Gaussian Smoothing | ∩avg | X:[dbl], sigma:dbl=2 | smoothed:[dbl] | A mean in which near samples count more.
sig_exp_smooth | Exponential Smoothing | α | X:[dbl], alpha:dbl=0.2 | smoothed:[dbl] | Each new value counts so much, the past the rest.
sig_kalman | Kalman Filter | Kal | X:[dbl], process noise:dbl=0.01, measurement noise:dbl=1 | estimate:[dbl] | The best guess of a value that drifts slowly under noise.
sig_hampel | Remove Outliers | ⋅ₓ⋅ | X:[dbl], width:i32=11, limit:dbl=3 | cleaned:[dbl], how many:i32 | Puts the median in place of what lies too many standard deviations off (Hampel).
sig_baseline | Remove Baseline | ∧_ | X:[dbl], stiffness (log):dbl=5, asymmetry:dbl=0.01 | flat:[dbl], baseline:[dbl] | Finds the slow ground under peaks and takes it away.
# Spectral Analysis
sig_power | Power Spectral Density | PSD | X:[dbl], rate Hz:dbl=1000, segment (0 = all):i32=0, window:i32=1{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top} | frequency:[dbl], density:[dbl], dB:[dbl] | Power per Hz (Welch). Shorter segments give less noise and coarser frequencies.
sig_amp_phase | Amplitude and Phase Spectrum | A φ | X:[dbl], rate Hz:dbl=1000, window:i32=0{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top} | frequency:[dbl], amplitude:[dbl], phase °:[dbl] | Flat top gives the truest amplitudes.
sig_spectrogram | Spectrogram | t f ▦ | X:[dbl], rate Hz:dbl=1000, segment:i32=256, overlap %:dbl=50, window:i32=1{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top}, in dB:bool=true | picture:[[dbl]], times:[dbl], frequencies:[dbl] | How the spectrum changes in time, for an intensity graph.
sig_transfer | Frequency Response | Y/X | X in:[dbl], Y out:[dbl], rate Hz:dbl=1000, segment (0 = all):i32=256, window:i32=1{None,Hann,Hamming,Blackman,Blackman-Harris,Flat top} | frequency:[dbl], gain dB:[dbl], phase °:[dbl], coherence:[dbl] | What a system does with each frequency, from its input and output. Coherence near 1: to be trusted.
sig_goertzel | Single Tone At Frequency | 1 Hz | X:[dbl], rate Hz:dbl=1000, frequency Hz:dbl=50 | amplitude:dbl, phase °:dbl | Only this one frequency, quickly.
sig_zoom | Zoom Spectrum | 🔍︎Hz | X:[dbl], rate Hz:dbl=1000, from Hz:dbl=45, to Hz:dbl=55, points:i32=200 | frequency:[dbl], amplitude:[dbl] | A narrow band in fine steps.
sig_lomb | Spectrum of Uneven Samples | L-S | t:[dbl], X:[dbl], from Hz:dbl=0.01, to Hz:dbl=1, points:i32=500 | frequency:[dbl], power:[dbl] | For measurements at any times (Lomb–Scargle).
sig_cepstrum | Cepstrum | ceps | X:[dbl], rate Hz:dbl=1000 | quefrency s:[dbl], cepstrum:[dbl] | Shows echoes and the pitch of a voice.
sig_octaves | Octave Analysis | ⅓oct | X:[dbl], rate Hz:dbl=44100, bands:i32=1{Octave,Third octave} | center Hz:[dbl], level dB:[dbl] | Levels in the bands of acoustics.
# Transforms
sig_fft_complex | FFT | FFT | real:[dbl], imaginary:[dbl] | real part:[dbl], imaginary part:[dbl] | The bare transform; leave “imaginary” open for real signals.
sig_ifft | Inverse FFT | FFT⁻¹ | real:[dbl], imaginary:[dbl] | real part:[dbl], imaginary part:[dbl] | Back from the spectrum to the signal.
sig_fft_2d | 2D FFT | FFT▦ | table:[[dbl]], in dB:bool=true | magnitude:[[dbl]] | Of an image; frequency 0 in the middle.
sig_hilbert | Hilbert Transform | ℋ | X:[dbl], rate Hz:dbl=1000 | envelope:[dbl], phase °:[dbl], frequency Hz:[dbl], transform:[dbl] | Amplitude, phase and frequency at each moment, of a signal with one tone.
sig_dct | DCT | DCT | X:[dbl] | DCT:[dbl] | Cosines only, as in JPEG.
sig_idct | Inverse DCT | DCT⁻¹ | DCT:[dbl] | X:[dbl] | Back from the DCT.
sig_wavelet | Wavelet Transform | WT | X:[dbl], wavelet:i32=1{Haar,Daubechies 4,Daubechies 8}, levels:i32=4 | levels:[[dbl]] | The details, finest first; the last row is what remains.
sig_wavelet_back | Inverse Wavelet Transform | WT⁻¹ | levels:[[dbl]], wavelet:i32=1{Haar,Daubechies 4,Daubechies 8} | X:[dbl] | Back from the levels.
sig_wavelet_denoise | Wavelet Denoise | WT ∿ | X:[dbl], wavelet:i32=2{Haar,Daubechies 4,Daubechies 8}, levels:i32=5, strength:dbl=1 | denoised:[dbl] | Takes noise out and keeps sudden changes.
sig_scalogram | Continuous Wavelet (Morlet) | CWT▦ | X:[dbl], rate Hz:dbl=1000, from Hz:dbl=1, to Hz:dbl=100, rows:i32=100 | picture:[[dbl]], frequencies:[dbl] | Time and frequency, finer in time at high frequencies.
sig_walsh | Walsh-Hadamard Transform | WHT | X:[dbl] | transform:[dbl] | With square waves in place of sines.
# Signal Measurement
sig_amplitude | Amplitude and Levels | ↕ | X:[dbl] | min:dbl, max:dbl, peak to peak:dbl, mean:dbl, rms:dbl, rms without mean:dbl, crest factor:dbl | All about the height of a signal.
sig_tone | Extract Single Tone | f A φ | X:[dbl], rate Hz:dbl=1000 | frequency Hz:dbl, amplitude:dbl, phase °:dbl, offset:dbl | The strongest sine, far finer than the steps of an FFT.
sig_distortion | Distortion (THD, SNR, SINAD) | THD | X:[dbl], rate Hz:dbl=1000, harmonics:i32=10 | frequency Hz:dbl, THD %:dbl, SNR dB:dbl, SINAD dB:dbl | How clean a tone is.
sig_transitions | Pulse and Transition | ⊓ ms | X:[dbl], rate Hz:dbl=1000 | low:dbl, high:dbl, period s:dbl, frequency Hz:dbl, duty %:dbl, width s:dbl, rise time s:dbl, fall time s:dbl | Measures a square wave; rise and fall from 10 to 90 %.
sig_crossings | Level Crossings | ⨯— | X:[dbl], level:dbl=0, direction:i32=0{Rising,Falling,Both}, hysteresis:dbl=0 | places:[dbl], how many:i32 | Where the signal crosses a level, with fractions of a sample.
sig_trigger | Trigger | ⎍▸ | X:[dbl], level:dbl=0, edge:i32=0{Rising,Falling}, hysteresis:dbl=0, samples before:i32=0 | from trigger:[dbl], triggered?:bool, place:dbl | The signal from the first crossing on, as on an oscilloscope.
sig_limits | Limit Test | ✓⎴⎵ | X:[dbl], lower:[dbl], upper:[dbl] | passed?:bool, failures:[dbl] | Whether each sample is within its limits; a single limit holds for all.
sig_a_weight | A-Weighting | dB(A) | X:[dbl], rate Hz:dbl=44100 | weighted:[dbl] | As the ear hears it.
# File I/O
file_lines | Read Lines | →≡ | path:str, first line:i32=0, how many:i32=-1 | lines:[str], lines in file:i32 | Lines of a text file from the first line on, counted from 0. Below 0: all.
file_write_lines | Write Lines | ≡→ | path:str, lines:[str], append:bool=false | | Each text becomes a line.
file_read_sheet | Read Delimited Spreadsheet | →▦ | path:str, delimiter:i32=0{Found by itself,Comma,Semicolon,Tab,Spaces}, skip rows:i32=0 | rows:[[dbl]], columns:[[dbl]], header:[str] | The numbers of a CSV or text file, by rows and by columns, and the names above them. What is no number becomes NaN.
file_read_cells | Read Table Of Texts | →▦a | path:str, delimiter:i32=0{Found by itself,Comma,Semicolon,Tab,Spaces}, skip rows:i32=0 | cells:[[str]] | Every cell as text, also within quotes.
file_write_sheet | Write Delimited Spreadsheet | ▦→ | path:str, rows:[[dbl]], header:str=, delimiter:i32=0{Comma,Semicolon,Tab,Space}, by columns:bool=false, decimals:i32=-1, append:bool=false | | Writes a table of numbers. Names for the header stand between commas; it goes only into a new or empty file.
file_write_cells | Write Table Of Texts | ▦a→ | path:str, cells:[[str]], delimiter:i32=0{Comma,Semicolon,Tab,Space}, append:bool=false | | Writes a table of texts, with quotes where they are needed.
# File Handling
file_info | File Information | i | path:str | exists?:bool, folder?:bool, bytes:dbl, changed:dbl, read only?:bool | Whether a file or folder is there, its size, and when it was changed (for Format Date/Time String).
file_list | List Folder | ▤ | folder:str, pattern:str=*, with subfolders:bool=false | files:[str], folders:[str] | The files that fit a pattern such as *.csv;*.txt, with their whole paths, in order of name.
file_folder_new | Create Folder | +▭ | path:str | | Makes a folder, and those it lies in. One that is there already is left as it is.
file_copy | Copy File | ⧉ | from:str, to:str, replace:bool=false | new path:str | To a new name or into a folder.
file_move | Move Or Rename File | ⇥ | from:str, to:str, replace:bool=false | new path:str | To a new name or into a folder.
file_delete | Delete File | ✕ | path:str | | Deletes a file, or a folder that is empty. It does not go to the bin.
file_next | Next Free File Name | -001 | folder:str, name:str=data.csv | path:str | data-001.csv, data-002.csv and so on: the first that is not there yet.
file_md5 | MD5 Checksum Of File | MD5 | path:str | checksum:str | Tells whether two files are the same.
# File Paths
path_build | Build Path | /+ | folder:str, name:str | path:str | A name put to a folder.
path_strip | Strip Path | /− | path:str | folder:str, name:str, name without ending:str, ending:str | Takes a path apart.
path_ending | Change Ending | .x | path:str, ending:str=txt | path:str | The same path with another ending; none if it is empty.
path_parts | Path To Array Of Texts | /→[ ] | path:str | parts:[str] | Every folder, and the name.
path_join | Array Of Texts To Path | [ ]→/ | parts:[str] | path:str | Back from the parts.
path_known | Known Folder | ⌂ | which:i32=0{Home,Temporary files,Desktop,Documents,Downloads,Pictures,Music} | path:str | Where this computer keeps such files.
# Configuration Files
file_config_read | Read Setting | ⚙→ | path:str, section:str, key:str, default:str= | value:str, number:dbl, found?:bool | One value of an INI file, or the default if it is not there, also when there is no file yet.
file_config_write | Write Setting | →⚙ | path:str, section:str, key:str, value:str | | Writes one value and leaves all else in the file, remarks too, as it is.
file_config_keys | List Settings | ⚙≡ | path:str, section:str= | sections:[str], keys:[str], values:[str] | All sections, and what one of them holds.
file_config_remove | Remove Setting | ⚙✕ | path:str, section:str, key:str= | | Takes a key out; without a key, the whole section.
# Binary Files
file_bytes | Read Bytes | →01 | path:str, from byte:i32=0, how many:i32=-1 | bytes:[i32], bytes in file:dbl | From byte: below 0 it counts from the end. How many: below 0 it is all.
file_write_bytes | Write Bytes | 01→ | path:str, bytes:[i32], append:bool=false | | Numbers from 0 to 255.
file_read_numbers | Read From Binary File | →f64 | path:str, format:i32=8{U8,I8,U16,I16,U32,I32,I64,SGL (4 bytes),DBL (8 bytes)}, byte order:i32=0{Little-endian (PC),Big-endian (LabVIEW)}, from byte:i32=0, how many:i32=-1 | numbers:[dbl], bytes in file:dbl | Numbers that lie one after another, from other programs too.
file_write_numbers | Write To Binary File | f64→ | path:str, numbers:[dbl], format:i32=8{U8,I8,U16,I16,U32,I32,I64,SGL (4 bytes),DBL (8 bytes)}, byte order:i32=0{Little-endian (PC),Big-endian (LabVIEW)}, append:bool=false | | Small and fast to read again. What does not fit a format becomes the nearest number that does.
# TDMS and Sound
file_tdms_write | TDMS Write | →TDMS | path:str, group:str=Data, channel:str=Signal, numbers:[dbl], rate Hz:dbl=0, append:bool=true | | LabVIEW's own data file, with channels in groups. Later pieces of a channel go on at its end.
file_tdms_read | TDMS Read | TDMS→ | path:str | names:[str], channels:[[dbl]], rates Hz:[dbl], text names:[str], texts:[[str]], properties:[str] | All channels of a TDMS file, as group/channel, with their rates and properties.
file_wav_read | Read Sound File | →♪ | path:str | left:[dbl], right:[dbl], rate Hz:dbl, seconds:dbl | A WAV file, from −1 to 1. With one channel both sides are the same.
file_wav_write | Write Sound File | ♪→ | path:str, left:[dbl], right:[dbl]=, rate Hz:dbl=44100, format:i32=0{16 bits,24 bits,32 bits (float)} | | A WAV file from numbers between −1 and 1. Without the right side it has one channel.
# String
sheet_read | Spreadsheet String To Array | a▦ | text:str, delimiter:i32=0{Found by itself,Comma,Semicolon,Tab,Spaces} | rows:[[dbl]], header:[str] | The numbers in a table that is written as text.
sheet_cells | Spreadsheet String To Texts | a▦a | text:str, delimiter:i32=0{Found by itself,Comma,Semicolon,Tab,Spaces} | cells:[[str]] | Every cell of a table that is written as text.
sheet_write | Array To Spreadsheet String | ▦a | rows:[[dbl]], delimiter:i32=2{Comma,Semicolon,Tab,Space}, decimals:i32=-1 | text:str | A table of numbers as text.
sheet_text | Texts To Spreadsheet String | a▦→ | cells:[[str]], delimiter:i32=2{Comma,Semicolon,Tab,Space} | text:str | A table of texts as one text.
# Dialog & Error
dlg_message | One Button Dialog | OK | message:str, button:str=OK | | Shows a message; the program goes on after the click.
dlg_choice | Two Button Dialog | Y/N | message:str, true button:str=OK, false button:str=Cancel | true?:bool | Asks a question with two answers.
dlg_three | Three Button Dialog | 1/2/3 | message:str, button 0:str=Yes, button 1:str=No, button 2:str=Cancel | which:i32 | Asks a question with three answers, counted from 0.
dlg_text | Prompt For Text | ab? | message:str, start with:str= | text:str, cancelled?:bool | Asks for a text. If it is cancelled, the text is the one it started with.
dlg_values | Prompt User For Input | ⊞? | message:str, values:T | new values:T, cancelled?:bool | Asks for all the elements of a cluster at once, each with its name.
dlg_file | File Dialog | ▭? | title:str=, what:i32=0{Open a file,Save a file,Choose a folder}, name:str=, endings:str= | path:str, cancelled?:bool | The computer's own dialog for a file or folder. Endings are such as csv, txt.
"""

def spec(text, inputs):
    out = []
    for q in filter(None, (s.strip() for s in re.split(r", (?![^{]*\})", text))):
        name, rest = q.split(":", 1) if not q.startswith("x °") else q.split(":", 1)
        m = re.fullmatch(r"(\{.*?\}|(?:queue|notifier|map|set)\[[KT,]+\]|\[.*?\]+|[A-Za-z0-9]+)(?:=([^{]*))?(?:\{(.*)\})?", rest)
        d = dict(name=name, type=m[1])
        if m[2] == "" and m[1] == "T": d["default"] = None
        elif m[2] is not None: d["default"] = {"dbl": float, "i32": int, "N": float, "bool": lambda s: s == "true"}.get(m[1], str)(m[2])
        if m[3]: d["choices"] = m[3].split(",")
        out.append(d)
    return out

def blocks():
    group, out = "", []
    for line in TEXT.strip().splitlines():
        if line.startswith("# "): group = line[2:]; continue
        q = line.split(" | ") if " | | " not in line else line.replace(" | | ", " |  | ").split(" | ")
        kind, title, symbol, ins, outs, about = q
        ins, outs = spec(ins, True), spec(outs, False)
        if kind.startswith(("file_", "dlg_", "visa_", "tcp_", "udp_", "modbus_", "queue_", "notify_", "http_", "pi_")): ins.append({"name": "error in", "type": "err", "default": None}); outs.append({"name": "error out", "type": "err"})
        for q in ins:
            if q["type"] == "err": q.setdefault("default", None)
        more = {"props": {"port": "Simulated Pi"}} if kind == "pi_open" else {}
        out.append(dict(kind=kind, title=title, group=group, symbol=symbol, **{"in": ins, "out": outs}, **more, help=about))
    return out

if __name__ == "__main__":
    new = blocks(); mine = {b["kind"] for b in new}
    old = [b for b in json.load(open(FILE)) if b["kind"] not in mine]
    assert len(mine) == len(new), "a block is there twice"
    open(FILE, "w").write("[\n" + ",\n".join(" " + json.dumps(b, ensure_ascii=False) for b in old + new) + "\n]\n")
    print(len(new), "blocks,", len(old) + len(new), "in all")
