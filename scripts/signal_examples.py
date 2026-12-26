"""Examples of the signal blocks. Called by examples.py."""
from more_examples import B, big, num, whole

DESIGNS = "Butterworth, Chebyshev, Inverse Chebyshev, Bessel, Elliptic"
ring = lambda items, v=0: num("ring", 0, items.count(","), v, "i32", items=items)
hz = lambda lo, hi, v: num("slider", lo, hi, v)

p = B("Signals: design a digital filter", "signal-design")
with p.loop("while") as l:
    band, kind = p.ask("band", "Type", (20, 20, 190, 64), ring("Low-pass, High-pass, Band-pass, Band-stop")), p.ask("kind", "Design", (225, 20, 190, 64), ring(DESIGNS, 4))
    lo, hi, n = p.ask("lo", "Low cutoff (Hz)", (430, 10, 190, 86), hz(5, 240, 100)), p.ask("hi", "High cutoff (Hz)", (630, 10, 190, 86), hz(250, 450, 300)), p.ask("n", "Order", (830, 20, 120, 74), whole("stepper", 1, 12, 5))
    f, db, _ = p.fn("sig_iir_response", band, kind, 1000.0, lo, hi, n); p.plot(p.pair(f, db), "g", "What it lets through (dB)", (20, 106, 460, 300), auto=False, min=-90, max=5, xlabel="Hz")
    x = p.fn("sig_gnoise", 4096, 1.0); y = p.fn("sig_iir", x, band, kind, 1000.0, lo, hi, n); q = p.fn("sig_power", y, 1000.0, 256)
    p.plot(p.pair(q[0], q[2]), "s", "White noise that went through it (dB)", (490, 106, 460, 300), auto=False, min=-110, max=-20, xlabel="Hz"); p.stop(l, (20, 420, 130, 70), 150)
p.save()

p = B("Signals: clean a noisy signal, six ways", "signal-clean")
with p.loop("while") as l:
    noise, how = p.ask("noise", "Noise", (20, 20, 220, 86), num("slider", 0, 0.6, 0.2)), p.ask("w", "Width", (260, 20, 220, 86), whole("slider", 3, 61, 21))
    true = p.fn("sig_square", 800, 1.0, 3.0, 800.0) * 0.5 + p.fn("sig_triangle", 800, 0.5, 5.0, 800.0); x = true + p.fn("sig_gnoise", 800, noise)
    ways = (("Moving average", p.fn("sig_smooth", x, how)), ("Median", p.fn("sig_median", x, how)), ("Savitzky-Golay", p.fn("sig_savgol", x, how)), ("Wavelets", p.fn("sig_wavelet_denoise", x)), ("Kalman", p.fn("sig_kalman", x, 0.02, 0.2)), ("FFT filter, to 40 Hz", p.fn("sig_band", x, 800.0, 0.0, 40.0)))
    p.plot(p.many(x, true), "x", "Measured, and the truth", (20, 116, 910, 190), "graph", auto=False, min=-2, max=2, names="Measured, Truth", looks="points, line")
    for k, (name, y) in enumerate(ways): p.plot(y, f"g{k}", name, (20 + 305 * (k % 3), 316 + 180 * (k // 3), 300, 170), "graph", auto=False, min=-1.6, max=1.6)
    p.stop(l, (500, 25, 130, 70), 250)
p.save()

p = B("Signals: spectrogram of a siren", "signal-spectrogram")
with p.loop("while") as l:
    top, size = p.ask("top", "Highest tone (Hz)", (20, 20, 220, 86), hz(100, 900, 700)), p.ask("size", "Samples in a piece", (260, 20, 190, 64), whole("stepper", 32, 1024, 256))
    x = p.fn("sig_chirp", 8000, 1.0, 50.0, top, 2000.0) + p.fn("sig_damped", 8000, 1.0, 300.0, 2000.0, 1.5) + p.fn("sig_gnoise", 8000, 0.3); pic, t, f = p.fn("sig_spectrogram", x, 2000.0, size)
    p.plot(x, "x", "The sound", (20, 116, 700, 150), "graph"); p.plot(pic, "g", "Frequency against time (dB)", (20, 276, 700, 330), "intensity_graph", map="inferno", auto=False, min=-60, max=0, xlabel="Piece", ylabel="Frequency line")
    p.show(p.fn("array_index", f, 1), "df", "Hz from line to line", (470, 20, 170, 74), big(2)); p.stop(l, (660, 25, 60, 64), 200)
p.save()

p = B("Signals: a small oscilloscope", "signal-scope")
with p.loop("while") as l:
    f, duty, rc = p.ask("f", "Frequency (Hz)", (20, 10, 140, 140), num("knob", 5, 50, 12)), p.ask("duty", "Duty (%)", (170, 10, 140, 140), num("knob", 10, 90, 40)), p.ask("rc", "Cable cutoff (Hz)", (320, 10, 140, 140), num("knob", 50, 1000, 200))
    level = p.ask("level", "Trigger level", (480, 20, 180, 86), num("slider", -1, 1, 0)); on = p.flip("on", "Trigger", (680, 20, 110, 74), value=True)
    raw = p.fn("sig_low", p.fn("sig_square", 3000, 1.0, f, 5000.0, p.fn("random") * 360.0, duty), 5000.0, rc) + p.fn("sig_noise", 3000, 0.03)
    trig = p.fn("sig_trigger", raw, level, 0, 0.1, 100); seen = p.fn("array_subset", p.pick(trig[0], on, raw), 0, 1000)
    p.plot(seen, "g", "Screen (0.2 ms a sample)", (20, 160, 640, 330), "graph", auto=False, min=-1.5, max=1.5); m = p.fn("sig_transitions", raw, 5000.0)
    for k, (name, v, d) in enumerate((("Frequency (Hz)", m[3], 3), ("Duty (%)", m[4], 2), ("Rise time (ms)", m[6] * 1000.0, 3), ("Peak to peak", p.fn("sig_amplitude", raw)[2], 3))): p.show(v, f"m{k}", name, (680, 160 + 84 * k, 180, 74), big(d))
    p.stop(l, (480, 112, 130, 42), 120)
p.save()

p = B("Signals: a tone and its distortion", "signal-distortion")
with p.loop("while") as l:
    drive, noise = p.ask("drive", "Loudness", (20, 10, 140, 140), num("knob", 0.1, 3, 1.2)), p.ask("noise", "Noise", (170, 10, 140, 140), num("knob", 0, 0.1, 0.002))
    x = p.fn("tanh", p.fn("sig_sine", 4096, 1.0, 440.0, 20000.0) * drive) + p.fn("sig_gnoise", 4096, noise); d = p.fn("sig_distortion", x, 20000.0); s = p.fn("sig_power", x, 20000.0, 0, 4)
    p.plot(p.fn("array_subset", x, 0, 200), "x", "An amplifier that is driven hard", (330, 10, 480, 190), "graph", auto=False, min=-1.2, max=1.2); p.plot(p.pair(s[0], s[2]), "g", "Its overtones (dB)", (330, 210, 480, 270), auto=False, min=-140, max=0, xauto=False, xmin=0, xmax=5000, xlabel="Hz")
    for k, (name, v, q) in enumerate((("Tone (Hz)", d[0], 3), ("Distortion, THD (%)", d[1], 3), ("Signal to noise (dB)", d[2], 1))): p.show(v, f"m{k}", name, (20, 160 + 84 * k, 290, 74), big(q))
    p.stop(l, (20, 416, 130, 64), 200)
p.save()

p = B("Signals: how far is the echo?", "signal-echo")
with p.loop("while") as l:
    far, noise = p.ask("far", "True distance (m)", (20, 20, 220, 86), num("slider", 0.5, 8, 3)), p.ask("noise", "Noise", (260, 20, 220, 86), num("slider", 0, 2, 0.5)); ping = p.fn("sig_pad", p.fn("sig_chirp", 400, 1.0, 1000.0, 8000.0, 40000.0), 4000)
    echo = p.fn("sig_shift", ping, p.fn("to_i32", far * 2.0 / 343.0 * 40000.0)) * 0.3 + p.fn("sig_gnoise", 4000, noise); lag, like = p.fn("sig_correlate", echo, ping); wait = p.fn("sig_find_delay", ping, echo, 40000.0)[0]
    p.plot(p.many(echo, ping), "x", "Sent and heard", (20, 116, 640, 190), "graph", names="Heard, Sent"); p.plot(p.pair(lag, like), "g", "How alike they are, against the delay", (20, 316, 640, 200), xlabel="Samples")
    p.show(wait * 343.0 / 2.0, "d", "Distance found (m)", (500, 20, 160, 74), big(3)); p.stop(l, (20, 530, 130, 64), 300)
p.save()

p = B("Signals: peaks on a sloping ground", "signal-baseline")
x = p.fn("range", 0.0, 100.0, 0.1); stiff = p.ask("stiff", "Stiffness (power of ten)", (20, 20, 240, 86), num("slider", 2, 9, 6))
y = p.fn("formula", p.text("20 + 30*exp(-x/40) + 40*exp(-(x-30)^2/4) + 25*exp(-(x-55)^2/8) + 15*exp(-(x-75)^2/3)"), x) + p.fn("sig_gnoise", 1001, 0.5)
flat, base = p.fn("sig_baseline", y, stiff, 0.005)
p.plot(p.many(p.pair(x, y), p.pair(x, base)), "g", "Measured, and the ground found", (20, 116, 640, 230), names="Measured, Ground"); p.plot(p.pair(x, p.fn("sig_savgol", flat, 15)), "f", "Without the ground, smoothed", (20, 356, 640, 230))
p.show(p.fn("array_maxmin", flat)[0], "h", "Highest peak (true: 40)", (280, 20, 200, 74), big(2)); p.save()
