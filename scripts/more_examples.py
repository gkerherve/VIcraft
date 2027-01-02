"""Examples of simulations, signals, sums, texts, games, electronics, Arduino.
Written as sums: `a * b + 1` puts the blocks down. Called by examples.py."""
import math
from data_examples import A, Loop, num, xy

class V(str):
    """An output that can be reckoned with."""
    def __new__(c, p, s): v = str.__new__(c, s); v.p = p; return v
def _op(kind, back=False): return (lambda a, b: a.p.o(kind, b, a)) if back else (lambda a, b: a.p.o(kind, a, b))
for _n, _k in dict(add="add", sub="sub", mul="mul", truediv="div", gt="gt", lt="lt", ge="ge", le="le").items(): setattr(V, f"__{_n}__", _op(_k))
for _n, _k in dict(radd="add", rsub="sub", rmul="mul", rtruediv="div").items(): setattr(V, f"__{_n}__", _op(_k, True))
V.__neg__ = lambda a: a.p.o("neg", a)
V.__mod__ = lambda a, b: a.p.o("quotient", a, b)[0]
wrap = lambda p, r: [V(p, q) for q in r] if isinstance(r, list) else V(p, r)

class L(Loop):
    def into(s, *a, **k): return V(s.p, super().into(*a, **k))
    def out(s, *a, **k): return V(s.p, super().out(*a, **k))
    i = property(lambda s: V(s.p, f"{s.id}.i"))
    def keep(s, first):
        """A shift register: what it holds now."""
        if not isinstance(first, str): at, s.p.at = s.p.at, s.before; first = s.p.o("num_const", props=dict(value=first, rep="i32" if isinstance(first, int) else "dbl")); s.p.at = at
        k = s._t("shift", False); s.p.wire(first, f"{s.id}.{k}:init", s.before); return V(s.p, f"{s.id}.{k}:get")
    def then(s, held, v): s.p.wire(v, held[:-3] + "put", s.id); return V(s.p, held[:-3] + "out")
class B(A):
    def o(s, *a, **k): return wrap(s, A.o(s, *a, **k))
    def loop(s, *a, **k): return L(s, A.loop(s, *a, **k).id)
    def fn(s, kind, *a): return s.o(kind, *a)
    def pick(s, yes, when, no): return s.o("select", yes, when, no)
    def lamp(s, v, id, label, panel, style="led", **k): s.show(v, id, label, panel, dict(style=style, **k), "bool_indicator")
    def press(s, id, label, panel, style="button", **k): return s.ask(id, label, panel, dict(style=style, action="latch", value=False, **k), "bool_control")
    def flip(s, id, label, panel, style="switch", value=False, **k): return s.ask(id, label, panel, dict(style=style, action="switch", value=value, **k), "bool_control")
    def plot(s, v, id, label, panel, kind="xy_graph", **k): s.o(kind, v, id=id, label=label, props=xy(**k), panel=panel)
    def live(s, v, id, label, panel, history=600, **k): s.o("chart", v, id=id, label=label, props=dict(dict(history=history, auto=True, min=0, max=10), **k), panel=panel)
    def typed(s, id, label, panel, value, style="line"): return s.ask(id, label, panel, dict(style=style, value=value), "str_control")
whole = lambda style, lo, hi, v, **k: num(style, lo, hi, v, "i32", **k)
big = lambda q=2, **k: num("digital", format="fixed", digits=q, **k)

# --- Maths
p = B("Maths: π by throwing darts", "maths-pi"); n = p.ask("n", "Darts", (20, 20, 220, 86), whole("slider", 100, 10000, 3000))
with p.loop("for", n) as l:
    x, y = p.fn("random") * 2.0 - 1.0, p.fn("random") * 2.0 - 1.0; hit = x * x + y * y <= 1.0; miss = p.fn("not", hit)
    a, b, c, d = l.out(x, True, when=hit), l.out(y, True, when=hit), l.out(x, True, when=miss), l.out(y, True, when=miss)
p.plot(p.many(p.pair(a, b), p.pair(c, d)), "g", "The board", (20, 116, 460, 440), names="In the circle, Outside", looks="points, points"); p.show(p.fn("array_size", a) * 4.0 / n, "pi", "π is about", (260, 20, 220, 86), big(4)); p.save()

p = B("Maths: prime numbers", "maths-primes"); n = p.ask("n", "Up to", (20, 20, 170, 74), whole("stepper", 2, 5000, 200))
with p.loop("for", n) as l:
    with p.loop("for", p.fn("floor", p.fn("sqrt", l.i)) - 1.0) as m: none = m.out(p.o("eq", m.into(l.i) % (m.i + 2), 0), True)
    prime = p.o("and", p.fn("not", p.fn("any", none)), l.i >= 2); found = l.out(l.i, True, when=prime)
p.show(p.fn("array_size", found), "count", "How many", (210, 20, 170, 74), big(0)); p.show(found, "list", "The primes", (20, 104, 170, 340), {}, "array_indicator"); p.plot(found, "g", "How they grow", (210, 104, 480, 340), "graph", xlabel="Which one", ylabel="Prime", look="stairs"); p.save()

p = B("Maths: Fibonacci numbers and the golden ratio", "maths-fibonacci"); n = p.ask("n", "How many", (20, 20, 170, 74), whole("stepper", 2, 60, 24))
with p.loop("for", n) as l:
    a, b = l.keep(0.0), l.keep(1.0); s = a + b; l.then(a, b); l.then(b, s); each, ratio = l.out(a, True), l.out(s / b, True)
p.show(each, "f", "Fibonacci numbers", (20, 104, 190, 330), {}, "array_indicator"); p.plot(ratio, "g", "Each divided by the one before", (230, 104, 460, 330), "graph", look="both", xlabel="Which one"); p.show(p.o("array_index", ratio, p.fn("dec", n)), "phi", "Golden ratio", (230, 20, 230, 74), big(6)); p.save()

p = B("Maths: solve x³ − x = c by halving", "maths-solve"); c = p.ask("c", "c", (20, 20, 200, 86), num("slider", 1, 20, 2))
with p.loop("for", p.o("num_const", props=dict(value=40, rep="i32"))) as l:
    lo, hi = l.keep(1.0), l.keep(4.0); mid = (lo + hi) / 2.0; low = mid * mid * mid - mid < l.into(c); l.then(lo, p.pick(mid, low, lo)); l.then(hi, p.pick(hi, low, mid)); steps, x = l.out(mid, True), l.out(mid)
p.show(x, "x", "x", (240, 20, 230, 74), big(8)); p.show(x * x * x - x, "check", "x³ − x, to check", (490, 20, 200, 64)); p.plot(steps, "g", "Getting closer", (20, 116, 670, 280), "graph", look="both", xlabel="Step", ylabel="x"); p.save()

p = B("Maths: the Mandelbrot set", "maths-mandelbrot"); cx, cy, zoom = p.ask("cx", "Middle, x", (20, 20, 170, 86), num("slider", -2, 1, -0.6)), p.ask("cy", "Middle, y", (200, 20, 170, 86), num("slider", -1.2, 1.2, 0)), p.ask("zoom", "Zoom", (380, 20, 170, 86), num("slider", 1, 50, 1))
rows, cols, deep = (p.o("num_const", props=dict(value=v, rep="i32")) for v in (150, 200, 48))
with p.loop("for", rows) as r:
    b = r.into(cy) + (r.i - 75.0) / (60.0 * r.into(zoom)); cols_, deep_, cx_, zoom_ = r.into(cols), r.into(deep), r.into(cx), r.into(zoom)
    with p.loop("for", cols_) as q:
        a = q.into(cx_) + (q.i - 100.0) / (60.0 * q.into(zoom_)); b_ = q.into(b)
        with p.loop("for", q.into(deep_)) as t:
            x, y, count = t.keep(0.0), t.keep(0.0), t.keep(0.0); xx, yy = x * x, y * y; t.then(x, xx - yy + t.into(a)); t.then(y, x * y * 2.0 + t.into(b_)); last = t.then(count, count + p.fn("bool_to_num", xx + yy < 4.0))
        line = q.out(last, True)
    grid = r.out(line, True)
p.plot(grid, "g", "Steps before it runs away", (20, 116, 640, 480), "intensity_graph", map="inferno"); p.save()

p = B("Maths: Lissajous figures, live", "maths-lissajous")
with p.loop("while") as l:
    fx, fy = p.ask("a", "Across", (20, 20, 130, 150), whole("ringknob", 1, 9, 3)), p.ask("b", "Up and down", (20, 180, 130, 150), whole("ringknob", 1, 9, 4)); turn = p.ask("s", "Turning", (20, 340, 130, 150), num("knob", 0, 10, 2))
    ph = l.keep(0.0); l.then(ph, (ph + turn) % 360.0); p.plot(p.pair(p.o("sig_sine", 600, 1.0, fx, 599.0, ph), p.o("sig_sine", 600, 1.0, fy, 599.0, 0.0)), "g", "Figure", (170, 20, 480, 470), auto=False, min=-1.1, max=1.1, xauto=False, xmin=-1.1, xmax=1.1); p.stop(l, (20, 500, 130, 64), 30)
p.save()

# --- Simulations
p = B("Simulation: bouncing ball", "sim-ball")
with p.loop("while") as l:
    keep = p.ask("e", "Bounce (%)", (20, 20, 130, 150), num("knob", 0, 100, 82)); kick = p.press("kick", "", (20, 180, 130, 70), "arrow", text="Kick")
    y, v = l.keep(8.0), l.keep(0.0); v1 = v - 9.81 * 0.02; y1 = y + v1 * 0.02; ground = p.o("lt0", y1); v2 = p.pick(-v1 * keep / 100.0, ground, v1); l.then(v, p.pick(v2 + 9.0, kick, v2)); now = p.pick(0.0, ground, y1); l.then(y, now)
    p.show(now, "h", "Height (m)", (170, 20, 110, 330), num("vpointer", 0, 10)); p.live(now, "c", "Height", (300, 20, 520, 330), 500, auto=False, ylabel="m"); p.lamp(ground, "hit", "Bounce", (20, 260, 130, 80), "square", tone="#ff9f1a"); p.stop(l, (690, 360, 130, 64), 20)
p.save()

p = B("Simulation: a pendulum with friction", "sim-pendulum"); L_, c = p.ask("len", "Length (m)", (20, 20, 200, 86), num("slider", 0.2, 3, 1)), p.ask("c", "Friction", (240, 20, 200, 86), num("slider", 0, 1, 0.15)); start = p.ask("a", "Start (°)", (460, 20, 200, 86), num("slider", 1, 179, 120)) * math.pi / 180.0
with p.loop("for", p.o("num_const", props=dict(value=4000, rep="i32"))) as l:
    a, w = l.keep(start), l.keep(0.0); w1 = w + (-9.81 / l.into(L_) * p.fn("sin", a) - l.into(c) * w) * 0.005; a1 = a + w1 * 0.005; l.then(w, w1); l.then(a, a1); A_, W, T = l.out(a1 * 180.0 / math.pi, True), l.out(w1, True), l.out(l.i * 0.005, True)
p.plot(p.pair(T, A_), "g", "Angle", (20, 116, 460, 330), xlabel="Second", ylabel="°"); p.plot(p.pair(A_, W), "ph", "Speed against angle", (490, 116, 360, 330), xlabel="°", ylabel="rad/s"); p.save()

p = B("Simulation: rabbits and foxes", "sim-foxes"); eat, die = p.ask("eat", "How well foxes hunt", (20, 20, 210, 86), num("slider", 0.2, 2, 1)), p.ask("die", "How fast foxes starve", (250, 20, 210, 86), num("slider", 0.5, 3, 1.5))
with p.loop("for", p.o("num_const", props=dict(value=6000, rep="i32"))) as l:
    r, f = l.keep(4.0), l.keep(1.0); e = l.into(eat) * r * f * 0.005; r1 = r + r * 0.005 - e; f1 = f + e * 0.6 - l.into(die) * f * 0.005; l.then(r, r1); l.then(f, f1); R_, F_, T = l.out(r1, True), l.out(f1, True), l.out(l.i * 0.005, True)
p.plot(p.many(p.pair(T, R_), p.pair(T, F_)), "g", "How many", (20, 116, 500, 320), names="Rabbits (hundreds), Foxes (tens)", xlabel="Year"); p.plot(p.pair(R_, F_), "ph", "Foxes against rabbits", (530, 116, 330, 320), xlabel="Rabbits", ylabel="Foxes"); p.save()

p = B("Simulation: the Lorenz butterfly", "sim-lorenz"); rho = p.ask("rho", "Rho", (20, 20, 220, 86), num("slider", 1, 50, 28))
with p.loop("for", p.o("num_const", props=dict(value=8000, rep="i32"))) as l:
    x, y, z = l.keep(1.0), l.keep(1.0), l.keep(20.0); dt = 0.005; x1, y1, z1 = x + (y - x) * 10.0 * dt, y + (x * (l.into(rho) - z) - y) * dt, z + (x * y - z * 8.0 / 3.0) * dt
    for q, v in ((x, x1), (y, y1), (z, z1)): l.then(q, v)
    X, Z = l.out(x1, True), l.out(z1, True)
p.plot(p.pair(X, Z), "g", "Butterfly", (20, 116, 460, 400), xlabel="x", ylabel="z"); p.plot(X, "t", "x as time goes on", (490, 116, 400, 400), "graph", xlabel="Step"); p.save()

p = B("Simulation: five hundred random walks", "sim-walks"); steps = p.ask("n", "Steps", (20, 20, 220, 86), whole("slider", 10, 500, 200))
with p.loop("for", p.o("num_const", props=dict(value=500, rep="i32"))) as l:
    with p.loop("for", l.into(steps)) as m: at = m.keep(0.0); end = m.then(at, p.pick(at + 1.0, p.fn("random") > 0.5, at - 1.0)); path = m.out(at, True)
    paths, ends = l.out(path, True), l.out(end, True)
p.plot(p.o("array_subset", paths, 0, 12), "g", "The first twelve", (20, 116, 460, 330), "graph", xlabel="Step", ylabel="Place"); p.plot(ends, "h", "Where all of them end", (490, 116, 370, 330), "stat_graph", view="histogram", bins=20, normal=True)
p.show(p.fn("std", ends), "sd", "Spread", (260, 20, 180, 74), big(1)); p.show(p.fn("sqrt", steps), "want", "√ steps, what it should be", (460, 20, 220, 74), big(1)); p.save()

p = B("Simulation: keep a tank at its level (PI controller)", "sim-tank", "silver")
with p.loop("while") as l:
    sp, kp, ki, leak = p.ask("sp", "Wanted level (%)", (20, 20, 190, 86), num("slider", 0, 100, 60)), p.ask("kp", "Gain", (20, 116, 120, 150), num("pot", 0, 20, 6)), p.ask("ki", "Integral", (150, 116, 120, 150), num("pot", 0, 5, 1)), p.ask("leak", "Outlet open (%)", (20, 276, 190, 86), num("slider", 0, 100, 40))
    lev, tot = l.keep(10.0), l.keep(0.0); err = sp - lev; sum_ = p.o("in_range", 100.0, tot + ki * err * 0.05, 0.0)[0]; u = p.o("in_range", 100.0, kp * err + sum_, 0.0)[0]; l.then(tot, sum_)
    new = p.o("in_range", 100.0, lev + (u * 0.4 - leak * 0.05 * p.fn("sqrt", lev)) * 0.05, 0.0)[0]; l.then(lev, new)
    p.show(new, "tank", "Level (%)", (290, 20, 130, 260), num("tank", 0, 100, format="fixed", digits=1)); p.show(u, "u", "Inlet valve (%)", (290, 290, 160, 150), num("zones", 0, 100, format="fixed", digits=0)); p.lamp(u > 1.0, "v", "Inlet", (180, 372, 100, 90), "valve")
    p.live(p.pair(sp, new), "c", "Wanted and real level", (460, 20, 460, 330), 800, auto=False, min=0, max=100, names="Wanted, Real"); p.stop(l, (790, 360, 130, 64), 25)
p.save()

p = B("Simulation: waves from two sources", "sim-waves"); ny, nx = (p.o("num_const", props=dict(value=v, rep="i32")) for v in (60, 80))
with p.loop("while") as l:
    apart, long = p.ask("d", "Distance between them", (20, 20, 210, 86), num("slider", 0, 40, 20)), p.ask("w", "Wavelength", (250, 20, 210, 86), num("slider", 4, 20, 9)); ph = l.i * 0.35; k = 2 * math.pi / long; half = apart / 2.0; nxi = l.into(nx)
    with p.loop("for", l.into(ny)) as r:
        up, down = r.i - 30.0 - r.into(half), r.i - 30.0 + r.into(half); u2, d2 = up * up, down * down; k_, ph_ = r.into(k), r.into(ph)
        with p.loop("for", r.into(nxi)) as q: xx = p.fn("square", q.i); kk, t = q.into(k_), q.into(ph_); px = q.out(p.fn("sin", p.fn("sqrt", xx + q.into(u2)) * kk - t) + p.fn("sin", p.fn("sqrt", xx + q.into(d2)) * kk - t), True)
        row = r.out(px, True)
    p.plot(row, "g", "Height of the water", (20, 116, 600, 450), "intensity_graph", auto=False, min=-2, max=2, map="coolwarm"); p.stop(l, (490, 30, 130, 64), 40)
p.save()

p = B("Simulation: throw a ball", "sim-throw")
with p.loop("while") as l:
    v, a = p.ask("v", "Speed (m/s)", (20, 20, 130, 150), num("knob", 1, 40, 25)), p.ask("a", "Angle (°)", (20, 180, 130, 150), num("knob", 0, 90, 45)); r = a * math.pi / 180.0; vx, vy = v * p.fn("cos", r), v * p.fn("sin", r); T = vy * 2.0 / 9.81; t = p.o("sig_ramp", 100, 0.0, T)
    p.plot(p.pair(t * vx, t * vy - t * t * 4.905), "g", "Path", (170, 20, 560, 310), auto=False, min=0, max=90, xauto=False, xmin=0, xmax=170, xlabel="m", ylabel="m"); p.show(T * vx, "far", "How far (m)", (170, 340, 170, 74), big(1)); p.show(vy * vy / 19.62, "high", "How high (m)", (350, 340, 170, 74), big(1)); p.show(T, "time", "Seconds in the air", (530, 340, 200, 74), big(2)); p.stop(l, (20, 345, 130, 64), 40)
p.save()

# --- Signals
p = B("Signals: a square wave built from sines", "signal-square")
with p.loop("while") as l:
    n = p.ask("n", "How many sines", (20, 20, 170, 74), whole("stepper", 1, 60, 5)); flat = p.o("array_init", 0.0, 800)
    with p.loop("for", n) as m: k = m.i * 2 + 1; s = m.keep(flat); w = p.o("sig_sine", 800, (4 / math.pi) / k, k, 400.0, 0.0); all_ = m.then(s, s + w)
    p.plot(all_, "g", "Their sum", (20, 104, 640, 300), "graph", auto=False, min=-1.6, max=1.6); f, h = p.o("sig_fft", all_, 400.0); p.plot(p.pair(f, h), "sp", "What it is made of", (20, 414, 640, 220), look="bars", xlabel="Times the lowest one", xauto=False, xmin=0, xmax=60); p.stop(l, (530, 25, 130, 64), 60)
p.save()

p = B("Signals: AM radio", "signal-am")
with p.loop("while") as l:
    fc, fm, deep = p.ask("fc", "Carrier (Hz)", (20, 20, 200, 86), num("slider", 50, 400, 200)), p.ask("fm", "Tone (Hz)", (240, 20, 200, 86), num("slider", 1, 40, 10)), p.ask("d", "Depth", (460, 20, 200, 86), num("slider", 0, 1, 0.8))
    tone = p.o("sig_sine", 1000, 1.0, fm, 1000.0) * deep + 1.0; am = tone * p.o("sig_sine", 1000, 1.0, fc, 1000.0); p.plot(p.many(am, tone), "g", "On the air", (20, 116, 700, 250), "graph", names="Radio wave, Tone", xlabel="ms"); f, h = p.o("sig_fft", am, 1000.0); p.plot(p.pair(f, h), "sp", "Spectrum: the carrier and its two sides", (20, 376, 700, 230), xlabel="Hz"); p.stop(l, (670, 25, 130, 64), 60)
p.save()

p = B("Signals: find a weak tone by averaging", "signal-average"); n = p.ask("n", "Spectra to average", (20, 20, 220, 86), whole("slider", 1, 500, 200)); zero = p.o("array_init", 0.0, 257)
with p.loop("for", n) as l:
    s = l.keep(zero); f, h = p.o("sig_fft", p.o("sig_sine", 512, 0.2, 125.0, 1000.0, p.fn("random") * 360.0) + p.o("sig_noise", 512, 1.0), 1000.0); tot, one, F = l.then(s, s + h), l.out(h), l.out(f)
mean = tot / n; p.plot(p.pair(F, one), "a", "One spectrum", (20, 116, 380, 290), xlabel="Hz"); p.plot(p.pair(F, mean), "b", "Average", (410, 116, 380, 290), xlabel="Hz")
top = p.o("array_maxmin", p.o("array_subset", mean, 1, 255))[1]; p.show(p.o("array_index", F, top + 1), "hz", "The tone is at (Hz)", (410, 20, 220, 74), big(1)); p.save()

p = B("Signals: speed, distance and acceleration", "signal-motion"); v = 15.0 - p.fn("cos", p.o("sig_ramp", 601, 0.0, 2 * math.pi)) * 15.0; t = p.o("sig_ramp", 601, 0.0, 60.0); d = p.o("sig_int", v, 0.1)
for k, (q, title, u) in enumerate(((v, "Speed", "m/s"), (d, "Distance: the integral", "m"), (p.o("sig_diff", v, 0.1), "Acceleration: the slope", "m/s²"))): p.plot(p.pair(t, q), f"g{k}", title, (20, 20 + 190 * k, 560, 180), xlabel="Second", ylabel=u)
p.show(p.o("array_maxmin", d)[0], "far", "Distance (m)", (600, 20, 180, 74), big(1)); p.show(p.o("array_maxmin", v)[0] * 3.6, "top", "Top speed (km/h)", (600, 104, 170, 160), num("gauge", 0, 160, format="fixed", digits=0)); p.save()

p = B("Signals: low and high pass, live", "signal-passes")
with p.loop("while") as l:
    cut = p.ask("f", "Cutoff (Hz)", (20, 20, 220, 86), num("slider", 5, 200, 40)); s = p.o("sig_sine", 600, 1.0, 8.0, 1000.0, l.i * 6.0) + p.o("sig_sine", 600, 0.5, 120.0, 1000.0, l.i * 31.0)
    for k, (q, title) in enumerate(((s, "Slow and fast together"), (p.o("sig_low", s, 1000.0, cut), "Low pass: the slow part"), (p.o("sig_high", s, 1000.0, cut), "High pass: the fast part"))): p.plot(q, f"g{k}", title, (20, 116 + 170 * k, 620, 160), "graph", auto=False, min=-2, max=2)
    p.stop(l, (510, 30, 130, 64), 50)
p.save()

# --- Electronics
p = B("Electronics: RC filter, its curve against frequency", "electro-rc"); R, C = p.ask("r", "Resistor (kΩ)", (20, 20, 200, 86), num("slider", 0.1, 100, 1)), p.ask("c", "Capacitor (nF)", (240, 20, 200, 86), num("slider", 1, 1000, 100)); fc = 1e6 / (R * C * 2 * math.pi)
f = p.o("pow", 10.0, p.o("sig_ramp", 200, 0.0, 6.0)); q = f / fc; db = p.fn("log10", p.fn("sqrt", q * q + 1.0)) * -20.0; ph = p.o("atan2", q, 1.0) * -180.0 / math.pi
p.plot(p.pair(f, db), "g", "Gain", (20, 116, 620, 230), xlog=True, xlabel="Hz", ylabel="dB"); p.plot(p.pair(f, ph), "p", "Phase", (20, 356, 620, 200), xlog=True, xlabel="Hz", ylabel="°"); p.show(fc, "fc", "Cutoff (Hz)", (460, 20, 180, 74), big(0)); p.save()

p = B("Electronics: which resistor for an LED?", "electro-led", "modern")
with p.loop("while") as l:
    U, d, I = p.ask("u", "Supply (V)", (20, 20, 130, 160), num("dial", 0, 12, 5)), p.ask("d", "LED (V)", (160, 20, 130, 160), num("dial", 1.5, 3.5, 2)), p.ask("i", "Current (mA)", (300, 20, 130, 160), num("dial", 1, 30, 15)); left = U - d; ok = left > 0.0; r = p.pick(left / I * 1000.0, ok, 0.0)
    p.show(r, "r", "Resistor (Ω)", (20, 190, 220, 90), num("seven", format="fixed", digits=0)); p.show(p.pick(left * I, ok, 0.0), "w", "Heat in the resistor (mW)", (250, 190, 180, 110), num("hleds", 0, 250, format="fixed", digits=0)); p.lamp(ok, "on", "The LED", (20, 310, 100, 130), "bulb"); p.lamp(p.fn("not", ok), "no", "Not enough volts", (130, 310, 150, 110), "warning"); p.stop(l, (300, 320, 130, 74), 50)
p.save()

p = B("Electronics: from the mains to a steady voltage", "electro-rectifier"); s = p.o("sig_sine", 600, 12.0, 50.0, 10000.0); C = p.ask("c", "Capacitor (µF)", (20, 20, 220, 86), num("slider", 10, 2000, 470)); fall = p.fn("exp", -1.0 / C)
with p.loop("for") as l:
    v = l.into(s, True); held = l.keep(0.0); full = p.fn("abs", v); now = p.o("maxmin", full, held * l.into(fall))[0]; l.then(held, now); half, all_, smooth = l.out(p.pick(v, p.o("gt0", v), 0.0), True), l.out(full, True), l.out(now, True)
for k, (q, t) in enumerate(((s, "Mains, after the transformer"), (half, "One diode"), (all_, "Bridge of four diodes"), (smooth, "Bridge and capacitor"))): p.plot(q, f"g{k}", t, (20 + 390 * (k % 2), 116 + 200 * (k // 2), 380, 190), "graph", auto=False, min=-13, max=13, ylabel="V")
m = p.o("array_maxmin", p.o("array_subset", smooth, 300, 300)); p.show(m[0] - m[2], "rip", "Ripple (V)", (260, 20, 180, 74), big(2)); p.save()

# --- Basics
p = B("Basics: logic gates", "basics-logic")
with p.loop("while") as l:
    a, b = p.flip("a", "A", (20, 40, 100, 130), "lever", True), p.flip("b", "B", (20, 190, 100, 130), "lever")
    for k, kind in enumerate(("and", "or", "xor", "nand", "nor")): p.lamp(p.o(kind, a, b), kind, f"A {kind.upper()} B", (150 + 110 * (k % 3), 40 + 110 * (k // 3), 100, 96), "jewel", tone="#35c45f")
    p.lamp(p.fn("not", a), "not", "NOT A", (370, 150, 100, 96), "jewel", tone="#35c45f"); p.stop(l, (340, 256, 130, 64), 50)
p.save()

p = B("Basics: degrees Celsius, Fahrenheit and kelvin", "basics-temperature")
with p.loop("while") as l:
    c = p.ask("c", "Celsius", (20, 20, 110, 260), num("vslider", -40, 140, 21)); p.show(c * 1.8 + 32.0, "f", "Fahrenheit", (140, 20, 120, 260), num("thermometer", -40, 284, format="fixed", digits=1)); p.show(c + 273.15, "k", "Kelvin", (270, 20, 120, 260), num("thermometer", 233, 413, tone="#7b41b3", format="fixed", digits=1))
    p.words(p.pick(p.text("Ice"), c < 0.0, p.pick(p.text("Steam"), c > 100.0, p.text("Liquid"))), "w", "Water is", (20, 290, 220, 74), "headline"); p.stop(l, (260, 296, 130, 64), 50)
p.save()

p = B("Basics: an alarm that waits for you", "basics-alarm")
with p.loop("while") as l:
    t, lim, ack = p.ask("t", "Temperature (°C)", (20, 20, 130, 250), num("vslider", 0, 120, 40)), p.ask("lim", "Alarm above", (155, 20, 130, 150), num("knob", 0, 120, 80)), p.press("ack", "I have seen it", (155, 190, 130, 80), "button", text="Acknowledge"); hot = t > lim
    on = l.keep("off.value"); now = p.o("or", hot, p.o("and", on, p.fn("not", ack))); l.then(on, now)
    p.lamp(now, "alarm", "Alarm", (305, 20, 130, 140), "beacon"); p.lamp(hot, "hot", "Too hot now", (305, 170, 130, 100), "warning"); p.stop(l, (305, 280, 130, 64), 50)
p.at = None; p.add("bool_const", id="off", props=dict(value=False)); p.save()

p = B("Basics: stopwatch", "basics-stopwatch"); t0 = p.fn("tick")
with p.loop("while") as l:
    go, zero = p.flip("go", "", (20, 180, 150, 80), "stop_start"), p.press("zero", "", (180, 180, 130, 80), "button", text="Back to zero"); now = p.fn("tick"); was = l.keep(t0); l.then(was, now); sum_ = l.keep(0.0); new = p.pick(0.0, zero, p.pick(sum_ + (now - was) / 1000.0, go, sum_)); l.then(sum_, new)
    p.show(new, "t", "Seconds", (20, 20, 290, 130), num("seven", format="fixed", digits=2)); p.show(new % 60.0, "dial", "", (330, 20, 200, 240), num("ringgauge", 0, 60, format="fixed", digits=0)); p.stop(l, (400, 270, 130, 64), 20)
p.save()

p = B("Basics: clock", "basics-clock", "night")
with p.loop("while") as l:
    part = lambda f: p.o("str_to_num", p.o("date_text", p.text(f)), 0.0)
    for k, (v, title, top) in enumerate(((part("%H"), "Hours", 24), (part("%M"), "Minutes", 60), (part("%S"), "Seconds", 60))): p.show(v, f"h{k}", title, (20 + 170 * k, 20, 160, 180), num("ringgauge", 0, top, format="fixed", digits=0))
    p.words(p.o("date_text", p.text("%A %d %B")), "day", "", (20, 210, 330, 74), "headline"); p.stop(l, (360, 215, 130, 64), 100)
p.save()

p = B("Basics: traffic light", "basics-traffic")
with p.loop("while") as l:
    speed = p.ask("s", "Speed", (20, 20, 190, 86), num("slider", 0.5, 5, 1)); at = l.keep(0.0); now = (at + speed * 0.05) % 12.0; l.then(at, now); green, red = now < 5.0, now >= 7.0; amber = p.o("nor", green, red)
    for k, (v, name, c) in enumerate(((red, "Red", "#ff3b30"), (amber, "Amber", "#ffb300"), (green, "Green", "#30d158"))): p.lamp(v, name.lower(), name, (230, 20 + 90 * k, 100, 80), "led", tone=c)
    p.words(p.pick(p.text("Walk"), red, p.text("Wait")), "walk", "People", (20, 120, 190, 80), "headline"); p.show(now, "at", "Seconds", (20, 210, 190, 80), num("hprogress", 0, 12, format="fixed", digits=0)); p.stop(l, (20, 300, 130, 64), 50)
p.save()

p = B("Basics: when something goes wrong", "basics-error"); f = p.typed("path", "File to read", (20, 20, 420, 58), "~/this file is not there.txt", "path"); text, err = p.o("file_read", f); bad, why = p.o("error_status", err)
p.lamp(bad, "bad", "Error", (20, 90, 110, 110), "warning"); p.words(why, "why", "What VIcraft says", (140, 90, 480, 90), "shown"); p.words(p.pick(p.text("The file could not be read. The program goes on."), bad, text), "text", "Text", (20, 210, 600, 120), "paper"); p.save()

p = B("Basics: write a note to a file and read it back", "basics-file"); f = p.typed("path", "File", (20, 20, 420, 58), "~/VIcraft example note.txt", "path"); note = p.typed("note", "Note", (20, 90, 200, 150), "Bought new filters.\nNext check in March.", "note")
e = p.o("file_write", f, note, False); back, e2 = p.o("file_read", f, e); p.words(back, "back", "What is in the file", (240, 90, 300, 150), "paper"); p.show(p.fn("str_len", back), "n", "Characters", (240, 250, 140, 64), num(rep="i32")); p.lamp(p.o("error_status", e2)[0], "bad", "Error", (400, 250, 100, 80)); p.save()

# --- Texts
p = B("Text: add up the numbers in a line", "text-numbers"); s = p.typed("s", "Numbers, with ; between them", (20, 20, 420, 58), "21.4; 22.0; 21.7; 23.1; 22.3")
parts = p.o("str_split", s, p.text(";"))
with p.loop("for") as l: v = l.out(p.o("str_to_num", p.fn("str_trim", l.into(parts, True)), 0.0), True)
p.show(v, "v", "One by one", (20, 90, 150, 190), {}, "array_indicator"); p.show(p.fn("array_sum", v), "sum", "Sum", (190, 90, 180, 74), big(1)); p.show(p.fn("mean", v), "mean", "Mean", (190, 174, 180, 74), big(2)); p.plot(v, "g", "Drawn", (390, 90, 320, 190), "graph", look="both"); p.save()

p = B("Text: secret writing", "text-cipher"); s = p.typed("s", "Message", (20, 20, 420, 70), "Hello world, meet me at noon", "text"); key = p.ask("k", "Key", (460, 20, 150, 74), whole("stepper", 0, 25, 3))
def shift(text, by):
    codes = p.fn("str_to_bytes", p.fn("str_upper", text))
    with p.loop("for") as l: b = l.into(codes, True); letter = p.o("and", b >= 65, b <= 90); r = l.out(p.pick((b - 65 + l.into(by)) % 26 + 65, letter, b), True)
    return p.fn("bytes_to_str", r)
code = shift(s, key); p.words(code, "code", "Secret", (20, 100, 590, 84), "lcd"); p.words(shift(code, 26 - key), "back", "Read back with the same key", (20, 194, 590, 70), "terminal"); p.save()

p = B("Text: which letters come most often?", "text-letters"); s = p.typed("s", "Text", (20, 20, 640, 110), "The quick brown fox jumps over the lazy dog, and then the dog gets up and runs after the fox until they are both tired out.", "text"); by = p.fn("str_to_bytes", p.fn("str_upper", s))
with p.loop("for", p.o("num_const", props=dict(value=26, rep="i32"))) as l:
    want, all_ = l.i + 65, l.into(by)
    with p.loop("for") as m: one = m.out(p.fn("bool_to_num", p.o("eq", m.into(all_, True), m.into(want))), True)
    n = l.out(p.fn("array_sum", one), True)
p.plot(n, "g", "Letters", (20, 140, 640, 280), "stat_graph", view="columns", cats=", ".join("ABCDEFGHIJKLMNOPQRSTUVWXYZ")); top = p.o("array_maxmin", n); p.words(p.o("str_subset", p.text("ABCDEFGHIJKLMNOPQRSTUVWXYZ"), top[1], 1), "top", "Most often", (20, 430, 140, 74), "headline"); p.show(top[0], "times", "Times", (180, 430, 140, 74), big(0)); p.save()

# --- Games
p = B("Game: dice", "game-dice"); none = p.o("array_init", 0.0, 6)
with p.loop("while") as l:
    roll, auto = p.press("roll", "", (20, 150, 150, 70), "button", text="Roll"), p.flip("auto", "By itself", (20, 230, 150, 64), "segment"); go = p.o("or", roll, auto); face = l.keep(1.0); new = p.pick(p.fn("floor", p.fn("random") * 6.0) + 1.0, go, face); l.then(face, new)
    c = l.keep(none); k = p.fn("to_i32", new - 1.0); more = p.pick(p.o("array_replace", c, k, p.o("array_index", c, k) + 1.0), go, c); l.then(c, more)
    p.show(new, "face", "You rolled", (20, 20, 150, 120), num("seven", format="fixed", digits=0)); p.plot(more, "g", "How often each came", (190, 20, 420, 290), "stat_graph", view="columns", cats="1, 2, 3, 4, 5, 6", numbers=True); p.show(p.fn("array_sum", more), "n", "Rolls", (20, 304, 150, 64), num(rep="i32")); p.stop(l, (480, 320, 130, 64), 40)
p.save()

p = B("Game: guess the number", "game-guess"); secret = p.fn("floor", p.fn("random") * 100.0) + 1.0
with p.loop("while") as l:
    g = p.ask("g", "Your guess, 1 to 100", (20, 20, 190, 200), whole("bigdial", 1, 100, 50)); s = l.into(secret); right = p.o("eq", g, s)
    p.words(p.pick(p.text("That is it!"), right, p.pick(p.text("Too low"), g < s, p.text("Too high"))), "say", "", (230, 30, 260, 74), "headline"); p.lamp(right, "ok", "Found", (230, 120, 100, 100), "tick"); p.show(100.0 - p.fn("abs", g - s), "warm", "Warmer", (340, 120, 150, 100), num("hleds", 0, 100)); p.stop(l, (360, 230, 130, 64), 50)
p.save()

# --- Arduino and serial
def board(p): return p.o("arduino_open", props=dict(port="Simulated"))[0]
def shut(p, l, b): p.o("arduino_close", l.out(b))
p = B("Arduino: all six inputs at once", "arduino-six"); b = board(p)
with p.loop("while") as l:
    b1, v, _ = p.o("arduino_analog_many", l.into(b), 6); p.plot(v, "g", "Now", (20, 20, 420, 260), "stat_graph", view="columns", cats="A0, A1, A2, A3, A4, A5", auto=False, min=0, max=5, numbers=True, ylabel="V"); p.live(p.pair(*(p.o("array_index", v, k) for k in range(3))), "c", "A0, A1 and A2", (450, 20, 440, 260), 400, auto=False, min=0, max=5, names="A0, A1, A2", ylabel="V"); p.stop(l, (760, 290, 130, 64), 40)
shut(p, l, b1); p.save()

p = B("Arduino: button and lamp", "arduino-button"); b = board(p)
with p.loop("while") as l:
    b1, up, _ = p.o("arduino_digital_read", l.into(b), 2, True); inv = p.flip("inv", "Other way round", (20, 20, 150, 64)); on = p.o("xor", up, inv); b2, _ = p.o("arduino_digital_write", b1, 13, on); was = l.keep("off.value"); l.then(was, up); n = l.keep(0); new = n + p.fn("bool_to_num", p.o("and", up, p.fn("not", was))); l.then(n, new)
    p.lamp(up, "in", "Button, pin 2", (190, 20, 130, 90)); p.lamp(on, "out", "Lamp, pin 13", (330, 20, 120, 130), "bulb"); p.show(new, "n", "Times pressed", (20, 100, 150, 74), num("digital", rep="i32")); p.stop(l, (320, 160, 130, 64), 20)
shut(p, l, b2); p.add("bool_const", id="off", props=dict(value=False)); p.save()

p = B("Arduino: play a tune", "arduino-tune"); b = board(p); notes = p.o("array_const", props=dict(type="[dbl]", value=[262, 262, 294, 262, 349, 330, 262, 262, 294, 262, 392, 349])); beats = p.o("array_const", props=dict(type="[dbl]", value=[0.75, 0.25, 1, 1, 1, 2, 0.75, 0.25, 1, 1, 1, 2])); slow = p.ask("ms", "One beat (ms)", (20, 20, 210, 86), num("slider", 100, 1000, 350))
with p.loop("for") as l:
    f, d = l.into(notes, True), l.into(beats, True); held = l.keep(b); b1 = p.o("arduino_tone", held, 8, f)[0]; p.o("wait", p.fn("to_i32", d * l.into(slow))); p.show(f, "f", "Now (Hz)", (250, 20, 190, 86), num("seven", format="fixed", digits=0)); end = l.then(held, b1)
p.o("arduino_close", p.o("arduino_tone", end, 8, 0.0)[0]); p.plot(notes, "g", "The tune: put a buzzer on pin 8", (20, 116, 460, 230), "graph", look="stairs", xlabel="Note", ylabel="Hz"); p.save()

p = B("Arduino: speed of a fan from its pulses", "arduino-fan"); b = board(p)
with p.loop("while") as l:
    b1, c, _ = p.o("arduino_count", l.into(b), 2); per = p.ask("per", "Pulses a turn", (20, 20, 150, 74), whole("stepper", 1, 8, 2)); t = p.fn("time"); c0, t0 = l.keep("zero.value"), l.keep("begin.seconds"); l.then(c0, c); l.then(t0, t); rpm = (c - c0) / (t - t0) * 60.0 / per; seen = p.pick(rpm, l.i > 0, 0.0)
    p.show(seen, "rpm", "Turns a minute", (20, 104, 200, 180), num("gauge", 0, 2000, format="fixed", digits=0)); p.lamp(seen > 100.0, "fan", "Fan", (190, 10, 90, 94), "fan"); p.live(seen, "c", "Turns a minute", (290, 20, 460, 264), 200, auto=False, min=0, max=2000); p.stop(l, (620, 294, 130, 64), 500)
shut(p, l, b1); p.add("num_const", id="zero", props=dict(value=0, rep="i32")); p.add("time", id="begin"); p.save()

p = B("Arduino: dim a lamp and measure it", "arduino-dim"); b = board(p)
with p.loop("while") as l:
    d = p.ask("d", "Brightness (%)", (20, 20, 110, 230), num("fader", 0, 100, 40)); b1 = p.o("arduino_pwm", l.into(b), 9, d)[0]; b2, v, _ = p.o("arduino_analog_read", b1, 5); p.show(v, "v", "Measured on A5 (V)", (150, 20, 190, 160), num("meter", 0, 5, format="fixed", digits=2)); p.live(p.pair(d / 20.0, v), "c", "Asked and measured", (360, 20, 420, 260), 300, auto=False, min=0, max=5, names="Asked, Measured", ylabel="V"); p.stop(l, (150, 200, 130, 64), 40)
shut(p, l, b2); p.save()

p = B("Arduino: what board is it?", "arduino-info"); b1, an, di, step, e = p.o("arduino_info", board(p)); b2, who, e2 = p.o("arduino_i2c_scan", b1, e); bad, why = p.o("error_status", p.o("arduino_close", b2, e2))
for k, (v, t, q) in enumerate(((an, "Analog pins", 0), (di, "Digital pins", 0), (step * 1000.0, "Millivolts a step", 2))): p.show(v, f"v{k}", t, (20 + 180 * k, 20, 170, 74), big(q))
p.show(who, "i2c", "I²C addresses found", (20, 104, 170, 130), {}, "array_indicator"); p.lamp(p.fn("not", bad), "ok", "All well", (200, 104, 110, 110), "tick"); p.words(why, "why", "If not, why", (330, 104, 220, 80), "shown"); p.save()

p = B("Serial: read an instrument that sends lines", "serial-instrument"); port, e = p.o("serial_open", 9600, props=dict(port="Loopback", data=8, parity="none", stop=1, flow="none")); nl = "\n"
with p.loop("for", p.ask("n", "Readings", (20, 20, 170, 74), whole("stepper", 1, 500, 60))) as l:
    held = l.keep(port); true = p.fn("sin", l.i / 8.0) * 2.0 + 5.0; line = p.join(p.text("VOLT "), p.o("num_to_str", true, 3), p.text(" V" + nl)); sent = p.o("serial_write", held, line)[0]; port2, got, err = p.o("serial_read_line", sent, p.text(nl)); end = l.then(held, port2)
    v = p.o("str_to_num", p.o("array_index", p.o("str_split", got, p.text(" ")), 1), 0.0); p.live(v, "c", "Read from the line", (20, 104, 560, 260), 500, ylabel="V"); p.words(got, "got", "Last line", (210, 20, 230, 74), "lcd"); vs = l.out(v, True); p.o("wait", 20)
p.o("serial_close", end); p.show(p.fn("mean", vs), "mean", "Mean (V)", (450, 20, 130, 74), big(2)); p.save()

# --- Instruments, on the pretend one
p = B("Instruments: sweep a supply and draw its curve", "instrument-sweep"); who = p.typed("who", "Instrument", (20, 20, 330, 64), "SimInstrument", "port"); port = p.o("visa_open", who)[0]
port, idn, _ = p.o("visa_query", port, p.text("*IDN?")); p.words(idn, "idn", "It says it is", (370, 20, 330, 64), "shown"); port = p.o("visa_command", port, p.text("*RST;OUTP ON"))[0]
with p.loop("for", p.ask("n", "Points", (20, 104, 170, 74), whole("stepper", 2, 200, 31))) as l:
    held = l.keep(port); v = l.i * 0.5; a = p.o("visa_command", held, p.join(p.text("VOLT "), p.o("num_to_str", v, 3)), True)[0]; b, amps, _ = p.o("visa_query_numbers", a, p.text("MEAS:CURR?")); i = p.o("array_index", amps, 0) * 1000.0; end = l.then(held, b); p.live(i, "now", "Current as it comes (mA)", (210, 104, 490, 170), 200, ylabel="mA"); p.o("wait", 30); vs, cs = l.out(v, True), l.out(i, True)
end = p.o("visa_command", end, p.text("OUTP OFF"))[0]; p.o("serial_close", end); p.plot(p.o("bundle", vs, cs), "iv", "Current against voltage", (20, 290, 680, 270), xlabel="Voltage (V)", ylabel="Current (mA)"); p.save()

p = B("Instruments: an oscilloscope, live", "instrument-scope"); who = p.typed("who", "Instrument", (20, 20, 330, 64), "SimInstrument", "port"); port = p.o("visa_open", who)[0]; port = p.o("visa_command", port, p.text("VOLT 4;OUTP ON"))[0]; hz = p.ask("hz", "Signal (Hz)", (20, 104, 170, 170), num("knob", 50, 1000, 300))
with p.loop("while") as l:
    held = l.keep(port); a = p.o("visa_command", held, p.join(p.text("FREQ "), p.o("num_to_str", l.into(hz), 1)))[0]; b, y, _ = p.o("visa_query_block", a, p.text("CURV?"), 2); mv = y / 1000.0; p.plot(mv, "g", "Screen", (210, 104, 490, 300), "graph", xlabel="Sample", ylabel="V"); p.show(p.fn("sig_rms", mv), "rms", "RMS (V)", (20, 290, 170, 74), big(3)); p.stop(l, (570, 20, 130, 64), 100); end = l.then(held, b)
p.o("serial_close", end); p.save()

# --- Queues and control
p = B("Basics: two loops and a queue", "basics-queue"); q = p.o("queue_obtain", p.o("num_const", props=dict(value=0.0, rep="dbl")), label="One queue for both loops")[0]
with p.loop("while") as l:
    held = l.into(q); v = p.fn("sin", l.i * 0.06) + p.o("random") * 0.6; p.show(v, "raw", "Measured", (20, 20, 150, 74), big(2)); put = p.o("queue_put", held, v, label="Puts each value in")[0]; p.stop(l, (350, 20, 130, 64), 20); done = l.out(put)
p.o("queue_release", done, label="Ends the other loop too")
with p.loop("while") as l:
    _, v, _, err = p.o("queue_get", l.into(q), label="Waits for the next one"); end = p.o("error_status", err)[0]; p.wire(end, f"{l.id}.stop", l.id)
    last = l.keep(0.0); now = p.pick(last, end, v); l.then(last, now); p.live(p.o("pt_low", now, 0.3), "trace", "Filtered, in a loop of its own", (20, 104, 680, 300), ylabel="Value", min=-1.5, max=1.8, auto=False); p.show(l.i, "n", "Handled", (190, 20, 140, 74), big(0))
p.N[[n["id"] for n in p.N].index(l.id)]["label"] = "Handles them, at its own pace"
p.save()

p = B("Simulation: PID holds an oven at its temperature", "sim-pid")
with p.loop("while") as l:
    want = p.ask("want", "Set to (°C)", (20, 20, 190, 190), num("knob", 20, 200, 120)); kc = p.ask("kc", "Gain Kc", (20, 220, 190, 74), num("stepper", 0, 50, 4)); ti = p.ask("ti", "Ti (min)", (20, 304, 190, 74), num("stepper", 0, 10, 0.2, format="fixed", digits=2)); td = p.ask("td", "Td (min)", (20, 388, 190, 74), num("stepper", 0, 1, 0.0, format="fixed", digits=2))
    t = l.keep(20.0); heat = p.o("pid", want, t, kc, ti, td, 0, 100, 0.5, label="0 to 100 % of heat")[0]; door = p.flip("door", "Door open", (230, 20, 130, 74)); loss = (t - 20.0) * p.pick(0.05, door, 0.015)
    l.then(t, t + (heat * 0.05 - loss) * 0.5); p.show(t, "t", "Oven (°C)", (380, 20, 150, 74), big(1)); p.show(heat, "heat", "Heat (%)", (550, 20, 150, 74), big(0)); p.o("chart", p.pair(want, t, heat), id="trace", label="Half a second each turn", props=dict(history=600, auto=True, min=0, max=200, names="Set, Oven, Heat (%)"), panel=(230, 104, 620, 358)); p.stop(l, (720, 20, 130, 64), 30)
p.save()

# --- Complex numbers, maps, sets, variants and libraries
p = B("Maths: complex numbers and a filter's response", "maths-complex")
r = p.ask("r", "R (Ω)", (20, 20, 200, 86), num("slider", 100, 10000, 1000)); cap = p.ask("c", "C (nF)", (240, 20, 200, 86), num("slider", 1, 1000, 100)); rc = r * cap * 1e-9
with p.loop("for", p.o("num_const", props=dict(value=200, rep="i32"))) as l:
    f = p.o("pow", 10.0, l.i * 0.02 + 1.0, label="10 Hz to 100 kHz"); top = p.o("cpx_join", 0.0, f * 2.0 * math.pi * l.into(rc), label="iωRC"); h = p.o("div", 1.0, p.o("add", top, 1.0), label="1 / (1 + iωRC)")
    size, turn = p.o("cpx_to_polar", h); fs, db, deg = l.out(f, True), l.out(p.o("log10", size) * 20.0, True), l.out(turn * (180.0 / math.pi), True)
p.plot(p.pair(fs, db), "g", "Size (dB)", (20, 116, 420, 240), xlabel="Frequency (Hz)", ylabel="dB", xlog=True); p.plot(p.pair(fs, deg), "a", "Phase (°)", (460, 116, 420, 240), xlabel="Frequency (Hz)", ylabel="Degrees", xlog=True)
p.show(1.0 / (rc * 2.0 * math.pi), "fc", "Corner at (Hz)", (460, 20, 160, 74), big(0)); p.save()

p = B("Texts: count the words with a map", "texts-map"); t = p.typed("t", "Text", (20, 20, 430, 130), "the cat and the dog and the bird saw the cat", "text")
words = p.o("str_split", p.o("str_lower", t), p.text(" ")); empty = p.o("map_new", p.text(""), p.o("num_const", props=dict(value=0, rep="i32")), label="Word to count")
with p.loop("for", p.fn("array_size", words)) as l:
    w = l.into(words, True); held = l.keep(empty); had = p.o("map_get", held, w, 0, label="How often so far")[0]; all_ = l.then(held, p.o("map_put", held, w, had + 1)[0])
p.show(all_, "m", "The map", (20, 170, 200, 220), {}, "any_indicator"); ks, vs = p.o("map_arrays", all_); p.show(ks, "k", "Words", (240, 170, 100, 220), {}, "array_indicator"); p.show(vs, "v", "Times", (350, 170, 100, 220), {}, "array_indicator"); p.show(p.fn("map_size", all_), "n", "Different words", (470, 20, 150, 74), big(0)); p.save()

p = B("Basics: values of any type in one list", "basics-variant")
a = p.ask("a", "Number", (20, 20, 150, 74), num("numeric", 0, 100, 21.5)); b = p.typed("b", "Text", (190, 20, 170, 64), "ready"); c = p.flip("c", "Switch", (380, 20, 120, 74), value=True)
v = p.o("variant_note", p.o("variant_make", a), p.text("unit"), p.text("°C"), label="Hangs a unit on it")[0]; every = p.many(v, p.o("variant_make", b), p.o("variant_make", c)); k = p.ask("k", "Which one", (520, 20, 150, 74), whole("stepper", 0, 2, 0)); one = p.o("array_index", every, k)
p.show(one, "one", "What is in it", (20, 110, 310, 120), {}, "any_indicator"); num_, ok = p.o("variant_data", one, 0.0)[:2]; p.show(num_, "n", "As a number", (350, 110, 150, 74), big(1)); p.lamp(ok, "ok", "Is a number", (520, 110, 150, 74)); p.save()

p = B("Basics: call a function of a library", "basics-library")
x = p.ask("x", "x", (20, 20, 180, 180), num("knob", 0, 10, 3)); y = p.ask("y", "y", (220, 20, 180, 180), num("knob", 0, 10, 4))
call = p.add("dll_node", props=dict(code="// From the C library of this computer.\ndouble hypot(double x, double y);", ins=[], outs=[]), w=470, h=130); call["label"] = "Writes the function as in C"
p.wire(x, f"{call['id']}.x", None); p.wire(y, f"{call['id']}.y", None); p.show(V(p, f"{call['id']}.result"), "h", "hypot(x, y)", (420, 20, 180, 86), big(3)); p.save()

# --- NI-DAQmx, on the pretend device
p = B("NI-DAQmx: voltages on two channels, live", "daqmx-live"); ch = p.typed("ch", "Channels", (20, 20, 230, 64), "SimDev1/ai0:1"); rate = p.ask("rate", "Samples a second", (270, 20, 200, 64), num("stepper", 10, 100000, 1000)); t = p.o("daq_ai", ch, -10, 10)[0]
t = p.o("daq_start", p.o("daq_timing", t, rate, 1000, 1)[0])[0]
with p.loop("while") as l:
    held = l.keep(t); t1, waves, _ = p.o("daq_read_waves", held, 200); p.o("graph", waves, id="g", label="Voltages", props=xy(names="ai0, ai1", xlabel="Time (s)", ylabel="V"), panel=(20, 104, 660, 320)); p.stop(l, (550, 20, 130, 64)); end = l.then(held, t1)
p.o("daq_clear", end); p.save()

p = B("NI-DAQmx: record and find the frequency", "daqmx-record"); ch = p.typed("ch", "Channel", (20, 20, 200, 64), "SimDev1/ai0"); n = p.ask("n", "Samples", (240, 20, 170, 64), whole("stepper", 10, 100000, 1000)); rate = 1000.0
t = p.o("daq_timing", p.o("daq_ai", ch, -10, 10)[0], 1000, n)[0]; t, v, _ = p.o("daq_read_samples", t, -1, 60.0); p.o("daq_clear", t)
p.plot(v, "g", "What was recorded", (20, 104, 560, 240), "graph", xlabel="Sample", ylabel="V"); freq, amp = p.o("sig_fft", v, 1000); p.show(p.o("array_index", freq, p.o("array_maxmin", amp)[1]), "f", "Frequency (Hz)", (430, 20, 150, 74), big(1)); p.save()

p = B("NI-DAQmx: thermocouple with an alarm", "daqmx-thermocouple"); t = p.o("daq_tc", p.typed("ch", "Channel", (20, 20, 200, 64), "SimDev1/ai0"), 0, 100, 1)[0]; most = p.ask("most", "Alarm above (°C)", (20, 104, 200, 86), num("slider", 20, 30, 24))
with p.loop("while") as l:
    held = l.keep(t); t1, c, _ = p.o("daq_read", held); p.show(c, "c", "Now (°C)", (20, 210, 200, 200), num("thermometer", 10, 40)); p.lamp(c > l.into(most), "hot", "Too warm", (240, 20, 110, 130), "bulb", on="#e02a2a"); p.live(c, "trace", "Temperature", (240, 160, 440, 250), 600, ylabel="°C"); p.stop(l, (550, 20, 130, 64), 100); end = l.then(held, t1)
p.o("daq_clear", end); p.save()

p = B("NI-DAQmx: put out a voltage and read it back", "daqmx-loopback"); a, b = p.o("daq_ao", p.text("SimDev1/ao2"), 0, 5)[0], p.o("daq_ai", p.text("SimDev1/ai2"), 0, 5)[0]
with p.loop("while") as l:
    x, y = l.keep(a), l.keep(b); v = p.ask("v", "Put out (V)", (20, 20, 200, 180), num("knob", 0, 5, 2)); x1, e = p.o("daq_write", x, v); y1, got, _ = p.o("daq_read", y, 10.0, e); p.show(got, "got", "Read back (V)", (240, 20, 200, 180), num("meter", 0, 5)); p.live(got, "trace", "Read back", (20, 220, 560, 200), 400, ylabel="V"); p.stop(l, (450, 20, 130, 64), 20); ex, ey = l.then(x, x1), l.then(y, y1)
p.o("daq_clear", ex); p.o("daq_clear", ey); p.save()

# --- Property Nodes
p = B("Basics: change the panel while it runs", "basics-properties")
def prop(p, of, what, v): p.o("prop_set", v, props=dict({"of": of, "prop": what}))
with p.loop("while") as l:
    t = p.ask("t", "Temperature (°C)", (20, 20, 200, 86), num("slider", 0, 100, 40)); shown = p.flip("adv", "More settings", (240, 20, 130, 74), value=True); lock = p.flip("lock", "Locked", (390, 20, 130, 74))
    p.show(t, "g", "Now", (20, 120, 200, 220), num("gauge", 0, 100)); p.ask("gain", "Gain", (240, 120, 130, 74), num("stepper", 0, 10, 1)); p.ask("mode", "Mode", (390, 120, 170, 74), dict(style="ring", value=0, rep="i32", items="Slow, Fast"))
    hot = t > 80.0; prop(p, "g", "blink", hot); prop(p, "g", "label", p.pick(p.text("TOO HOT"), hot, p.text("Now")))
    for of in ("gain", "mode"): prop(p, of, "visible", shown)
    prop(p, "t", "disabled", p.pick(2, lock, 0)); p.stop(l, (390, 230, 130, 64), 40)
p.save()

# --- Raspberry Pi, on the simulated one: right-click Open to use the real pins
def pi(p): return p.o("pi_open", props=dict(port="Simulated Pi"))[0]
def off(p, b): p.o("pi_close", b)
def hysteresis(p, l, v, on, off_, why, below=False):
    """On past one value, off past the other: what it was in between."""
    was = l.keep("off.value"); start, end = (v < on, v > off_) if below else (v > on, v < off_)
    now = p.o("and", p.o("or", was, start), p.fn("not", end), label=why); l.then(was, now); return now
def false(p): p.add("bool_const", id="off", props=dict(value=False))

p = B("Raspberry Pi: blink an LED", "pi-blink"); b = pi(p)
with p.loop("while") as l:
    ms = p.ask("ms", "Half a blink (ms)", (20, 20, 250, 86), whole("slider", 50, 1000, 400)); on = p.o("eq", l.i % 2, 0); held = l.keep(b); b1 = p.o("pi_digital_write", held, 17, on, label="LED on GPIO 17")[0]; end = l.then(held, b1)
    p.lamp(on, "led", "LED, GPIO 17", (290, 20, 130, 130), "bulb"); p.show(l.i, "n", "Changes", (20, 120, 120, 74), num(rep="i32")); p.o("wait", ms); p.wire(p.ask("stop", "Stop", (150, 120, 120, 64), dict(style="stop", action="latch", value=False), "bool_control"), f"{l.id}.stop", l.id)
off(p, end); p.save()

p = B("Raspberry Pi: button and LED", "pi-button"); b = pi(p); false(p)
with p.loop("while") as l:
    b1, high, _ = p.o("pi_digital_read", l.into(b), 27, True, label="Button from GPIO 27 to ground"); down = p.o("not", high, label="Pressed is low"); b2 = p.o("pi_digital_write", b1, 17, down)[0]; was = l.keep("off.value"); l.then(was, down); n = l.keep(0); new = n + p.fn("bool_to_num", p.o("and", down, p.fn("not", was))); l.then(n, new)
    p.lamp(down, "in", "Button, GPIO 27", (20, 20, 150, 90)); p.lamp(down, "out", "LED, GPIO 17", (190, 20, 130, 130), "bulb"); p.show(new, "n", "Times pressed", (20, 120, 150, 74), num("digital", rep="i32")); p.stop(l, (190, 160, 130, 64), 20); end = l.out(b2)
off(p, end); p.save()

p = B("Raspberry Pi: traffic light", "pi-traffic"); b = pi(p)
with p.loop("while") as l:
    s = l.i % 100; held = l.keep(b); red = p.o("lt", s, 50, label="Red for 5 s"); amber = p.o("or", p.o("and", s >= 40, red), s >= 90, label="Before each change"); green = p.o("and", p.fn("not", red), s < 90)
    a = held
    for q, v, t, y in ((17, red, "Red, GPIO 17", "#e53935"), (27, amber, "Amber, GPIO 27", "#ffb300"), (22, green, "Green, GPIO 22", "#43a047")): a = p.o("pi_digital_write", a, q, v)[0]; p.lamp(v, f"l{q}", t, (20, 20 + 110 * (17, 27, 22).index(q), 150, 100), "led", on=y)
    end = l.then(held, a); p.show((s + 0.0) / 10.0, "s", "Seconds of 10", (190, 20, 160, 160), num("gauge", 0, 10, format="fixed", digits=0)); p.stop(l, (205, 260, 130, 64), 100)
off(p, end); p.save()

p = B("Raspberry Pi: count in binary on four LEDs", "pi-binary"); b = pi(p); pins = p.o("array_const", props=dict(type="[i32]", value=[17, 22, 23, 24]))
with p.loop("while") as l:
    n = l.i % 16; into = l.into(pins); held = l.keep(b)
    with p.loop("for") as m:
        q = m.into(into, True); h = m.keep(held); two = p.o("pow", 2.0, m.i, label="1, 2, 4, 8"); bit = p.o("ge", (m.into(n) % (two * 2.0)), two); b1 = p.o("pi_digital_write", h, q, bit)[0]; bits = m.out(bit, True); done = m.then(h, b1)
    end = l.then(held, done); p.show(n, "n", "Number", (20, 20, 160, 110), num("seven", format="fixed", digits=0)); p.show(bits, "bits", "GPIO 17, 22, 23, 24", (200, 20, 190, 170), {}, "array_indicator"); p.stop(l, (30, 140, 130, 64), 500)
off(p, end); p.save()

p = B("Raspberry Pi: fade an LED and measure it", "pi-fade"); b = pi(p)
with p.loop("while") as l:
    auto = p.flip("auto", "Breathes by itself", (20, 20, 150, 70), value=True); hand = p.ask("d", "By hand (%)", (20, 100, 150, 200), num("fader", 0, 100, 40)); d = p.pick(p.fn("sin", l.i * 0.06) * 50.0 + 50.0, auto, hand)
    b1 = p.o("pi_pwm", l.into(b), 18, d, label="LED on GPIO 18")[0]; b2, v, _ = p.o("pi_analog_read", b1, 5, label="MCP3008, channel 5"); p.show(d, "now", "Brightness (%)", (190, 20, 190, 160), num("meter", 0, 100, format="fixed", digits=0)); p.live(p.pair(d * 0.033, v), "c", "Asked and measured", (400, 20, 440, 280), 300, auto=False, min=0, max=3.5, names="Asked, Measured", ylabel="V"); p.stop(l, (220, 220, 130, 64), 40); end = l.out(b2)
off(p, end); p.save()

p = B("Raspberry Pi: turn a servo", "pi-servo"); b = pi(p)
with p.loop("while") as l:
    auto = p.flip("auto", "Sweeps by itself", (20, 20, 190, 70)); hand = p.ask("a", "Angle (°)", (20, 100, 190, 190), num("knob", 0, 180, 90)); a = p.pick(p.fn("sin", l.i * 0.05) * 90.0 + 90.0, auto, hand); b1 = p.o("pi_servo", l.into(b), 18, a, label="Signal wire on GPIO 18")[0]
    p.show(a, "now", "Servo at (°)", (230, 20, 230, 200), num("gauge", 0, 180, format="fixed", digits=0)); p.stop(l, (280, 226, 130, 64), 30); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: play a tune", "pi-tune"); b = pi(p); notes = p.o("array_const", props=dict(type="[dbl]", value=[330, 330, 349, 392, 392, 349, 330, 294, 262, 262, 294, 330, 330, 294, 294])); beats = p.o("array_const", props=dict(type="[dbl]", value=[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1.5, 0.5, 2])); slow = p.ask("ms", "One beat (ms)", (20, 20, 210, 86), num("slider", 100, 1000, 300))
with p.loop("for") as l:
    f, d = l.into(notes, True), l.into(beats, True); held = l.keep(b); b1 = p.o("pi_tone", held, 12, f, label="Buzzer on GPIO 12")[0]; p.o("wait", p.fn("to_i32", d * l.into(slow))); p.show(f, "f", "Now (Hz)", (250, 20, 190, 86), num("seven", format="fixed", digits=0)); end = l.then(held, b1)
off(p, p.o("pi_tone", end, 12, 0.0, label="Silence")[0]); p.plot(notes, "g", "Ode to Joy, on a passive buzzer", (20, 116, 460, 230), "graph", look="stairs", xlabel="Note", ylabel="Hz"); p.save()

p = B("Raspberry Pi: parking sensor", "pi-distance"); b = pi(p)
with p.loop("while") as l:
    b1, cm, _ = p.o("pi_distance", l.into(b), 23, 24, label="HC-SR04, echo through a divider"); near = p.ask("near", "Too near (cm)", (20, 20, 200, 74), num("stepper", 2, 200, 20)); bad = cm < near; b2 = p.o("pi_tone", b1, 12, p.pick(880.0, bad, 0.0), label="Buzzer")[0]
    p.show(cm, "cm", "Distance (cm)", (20, 110, 200, 170), num("gauge", 0, 60, format="fixed", digits=0)); p.lamp(bad, "bad", "Stop!", (240, 20, 110, 90), "led"); p.live(cm, "c", "Distance (cm)", (240, 120, 440, 220), 200, auto=False, min=0, max=60); p.stop(l, (550, 30, 130, 64), 60); end = l.out(b2)
off(p, end); p.save()

p = B("Raspberry Pi: motion alarm", "pi-motion"); b = pi(p); false(p)
with p.loop("while") as l:
    b1, seen, _ = p.o("pi_digital_read", l.into(b), 22, False, label="PIR sensor on GPIO 22"); armed = p.flip("armed", "Armed", (20, 20, 130, 74), value=True); alarm = p.o("and", seen, armed); b2 = p.o("pi_digital_write", b1, 17, alarm)[0]
    was = l.keep("off.value"); l.then(was, alarm); new = p.o("and", alarm, p.fn("not", was), label="Just now"); n = l.keep(0); more = n + p.fn("bool_to_num", new); l.then(n, more)
    p.lamp(seen, "seen", "Somebody moves", (170, 20, 150, 90)); p.lamp(alarm, "alarm", "Alarm, GPIO 17", (340, 20, 140, 130), "bulb"); p.show(more, "n", "Alarms", (20, 110, 130, 74), num("digital", rep="i32")); p.live(p.fn("bool_to_num", seen), "c", "Motion", (20, 200, 460, 150), 400, auto=False, min=-0.1, max=1.1); p.stop(l, (180, 120, 130, 64), 50); end = l.out(b2)
off(p, end); p.save()

p = B("Raspberry Pi: speed of a fan from its pulses", "pi-fan-speed"); b = pi(p)
with p.loop("while") as l:
    b1, c, _ = p.o("pi_count", l.into(b), 25, label="Tacho wire on GPIO 25"); per = p.ask("per", "Pulses a turn", (20, 20, 150, 74), whole("stepper", 1, 8, 2)); t = p.fn("time"); c0, t0 = l.keep("zero.value"), l.keep("begin.seconds"); l.then(c0, c); l.then(t0, t); seen = p.pick((c - c0) / (t - t0) * 60.0 / per, l.i > 0, 0.0)
    p.show(seen, "rpm", "Turns a minute", (20, 104, 200, 180), num("gauge", 0, 2000, format="fixed", digits=0)); p.lamp(seen > 100.0, "fan", "Fan", (190, 10, 90, 94), "fan"); p.live(seen, "c", "Turns a minute", (290, 20, 460, 264), 200, auto=False, min=0, max=2000); p.stop(l, (620, 294, 130, 64), 500); end = l.out(b1)
off(p, end); p.add("num_const", id="zero", props=dict(value=0, rep="i32")); p.add("time", id="begin"); p.save()

p = B("Raspberry Pi: cool the processor with a fan", "pi-fan"); b = pi(p); false(p)
with p.loop("while") as l:
    b1, heat, busy, full, _ = p.o("pi_health", l.into(b)); hot = p.ask("hot", "Fan on above (°C)", (20, 20, 190, 74), num("stepper", 30, 85, 60)); cool = p.ask("cool", "Off below (°C)", (20, 104, 190, 74), num("stepper", 30, 85, 50)); on = hysteresis(p, l, heat, hot, cool, "On above, off below"); b2 = p.o("pi_digital_write", b1, 17, on, label="Transistor of the fan")[0]
    p.show(heat, "heat", "Processor (°C)", (230, 20, 110, 250), num("thermometer", 20, 90, format="fixed", digits=0)); p.lamp(on, "fan", "Fan", (20, 190, 90, 94), "fan"); p.live(p.pair(heat, hot, cool), "c", "Processor (°C)", (360, 20, 460, 250), 300, auto=False, min=30, max=80, names="Now, On above, Off below"); p.stop(l, (690, 284, 130, 64), 100); end = l.out(b2)
off(p, end); p.save()

p = B("Raspberry Pi: how is it doing?", "pi-health"); b = pi(p)
with p.loop("while") as l:
    b1, heat, busy, full, _ = p.o("pi_health", l.into(b))
    for k, (v, t, hi) in enumerate(((heat, "Processor (°C)", 90), (busy, "Busy (%)", 100), (full, "Memory (%)", 100))): p.show(v, f"v{k}", t, (20 + 200 * k, 20, 190, 170), num("gauge", 0, hi, format="fixed", digits=0))
    p.live(p.pair(heat, busy, full), "c", "As it goes", (20, 200, 590, 220), 300, auto=False, min=0, max=100, names="°C, Busy %, Memory %"); p.stop(l, (480, 430, 130, 64), 200); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: eight voltages with an MCP3008", "pi-analog"); b = pi(p)
with p.loop("while") as l:
    b1, v, _ = p.o("pi_analog_many", l.into(b), 8, label="MCP3008 on SPI, CE0"); p.plot(v, "g", "Now", (20, 20, 420, 260), "stat_graph", view="columns", cats="0, 1, 2, 3, 4, 5, 6, 7", auto=False, min=0, max=3.5, numbers=True, ylabel="V"); p.live(p.pair(*(p.o("array_index", v, k) for k in range(3))), "c", "Channels 0, 1 and 2", (450, 20, 440, 260), 400, auto=False, min=0, max=3.5, names="0, 1, 2", ylabel="V"); p.stop(l, (760, 290, 130, 64), 40); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: talk to a chip over SPI", "pi-spi"); b = pi(p)
with p.loop("while") as l:
    ch = p.ask("ch", "Channel", (20, 20, 150, 74), whole("stepper", 0, 7, 0)); send = p.o("array_build", p.o("num_const", props=dict(value=1, rep="i32")), p.o("mul", p.o("add", ch, 8), 16), p.o("num_const", props=dict(value=0, rep="i32")), props=dict(n=3), label="What an MCP3008 wants to hear"); b1, said, _ = p.o("pi_spi", l.into(b), 0, send)
    raw = p.o("add", (p.o("array_index", said, 1) % 4) * 256, p.o("array_index", said, 2), label="Ten bits in two bytes"); volts = raw * (3.3 / 1023.0); p.show(send, "send", "Sent", (20, 110, 100, 130), {}, "array_indicator"); p.show(said, "said", "Came back", (130, 110, 100, 130), {}, "array_indicator"); p.show(raw, "raw", "As a number", (190, 20, 150, 74), num(rep="i32")); p.show(volts, "v", "Volts", (360, 20, 150, 74), big(3)); p.live(volts, "c", "Volts", (250, 110, 440, 240), 300, auto=False, min=0, max=3.5); p.stop(l, (560, 25, 130, 64), 50); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: who is on the I²C bus?", "pi-i2c-find"); b1, who, e = p.o("pi_i2c_scan", pi(p)); bad, why = p.o("error_status", p.o("pi_close", b1, e))
p.show(who, "i2c", "Addresses that answer", (20, 20, 190, 190), {}, "array_indicator"); p.show(p.fn("array_size", who), "n", "Devices", (230, 20, 140, 74), big(0)); p.lamp(p.fn("not", bad), "ok", "All well", (390, 20, 110, 90), "tick"); p.words(why, "why", "If not, why", (230, 120, 270, 90), "shown"); p.save()

p = B("Raspberry Pi: temperature over I²C (TMP102)", "pi-i2c-temperature"); b = pi(p)
with p.loop("while") as l:
    b1, d, _ = p.o("pi_i2c_read", l.into(b), 72, 0, 2, label="Address 72"); t = p.o("mul", p.o("add", p.o("array_index", d, 0) * 256, p.o("array_index", d, 1)), 1 / 256, label="Two bytes, in °C"); p.show(t, "t", "Temperature (°C)", (20, 20, 120, 260), num("thermometer", 0, 50, format="fixed", digits=1)); p.show(d, "raw", "The two bytes", (160, 20, 120, 120), {}, "array_indicator"); p.live(t, "c", "Temperature (°C)", (300, 20, 440, 260), 300, auto=False, min=18, max=26); p.stop(l, (155, 216, 130, 64), 100); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: lamp that comes on in the dark (BH1750)", "pi-light"); b = pi(p); false(p)
with p.loop("while") as l:
    b1, d, _ = p.o("pi_i2c_read", l.into(b), 35, 16, 2, label="BH1750: measure all the time"); lux = p.o("div", p.o("add", p.o("array_index", d, 0) * 256, p.o("array_index", d, 1)), 1.2, label="In lux"); dark = p.ask("dark", "On below (lux)", (20, 20, 170, 74), num("stepper", 0, 1000, 250)); on = hysteresis(p, l, lux, dark, dark + 100.0, "On in the dark, off 100 lux above", True); b2 = p.o("pi_digital_write", b1, 17, on)[0]
    p.show(lux, "lux", "Light (lux)", (20, 104, 190, 170), num("meter", 0, 1000, format="fixed", digits=0)); p.lamp(on, "lamp", "Lamp, GPIO 17", (210, 10, 120, 94), "bulb"); p.live(p.pair(lux, dark), "c", "Light (lux)", (350, 20, 440, 254), 300, auto=False, min=0, max=1000, names="Now, On below"); p.stop(l, (215, 210, 120, 64), 150); end = l.out(b2)
off(p, end); p.save()

p = B("Raspberry Pi: tilt with an accelerometer (MPU-6050)", "pi-tilt"); b = pi(p); b0 = p.o("pi_i2c_write", b, 104, 107, p.o("array_const", props=dict(type="[i32]", value=[0])), label="Wakes it up")[0]
with p.loop("while") as l:
    b1, d, _ = p.o("pi_i2c_read", l.into(b0), 104, 59, 6, label="Three pairs of bytes")
    def axis(k): w = p.o("array_index", d, 2 * k) * 256 + p.o("array_index", d, 2 * k + 1); return p.pick(w - 65536, w > 32767, w) / 16384.0
    x, y, z = (axis(k) for k in range(3)); deg = 180 / math.pi; roll = p.o("atan2", y, z, label="From y and z") * deg; pitch = p.o("atan2", -x, p.fn("sqrt", y * y + z * z), label="From x and the rest") * deg
    p.show(roll, "roll", "Left and right (°)", (20, 20, 200, 170), num("meter", -45, 45, format="fixed", digits=0)); p.show(pitch, "pitch", "Up and down (°)", (230, 20, 200, 170), num("meter", -45, 45, format="fixed", digits=0)); p.live(p.pair(roll, pitch), "c", "Tilt (°)", (20, 200, 410, 220), 300, auto=False, min=-45, max=45, names="Left and right, Up and down")
    for k, (v, t) in enumerate(((x, "x (g)"), (y, "y (g)"), (z, "z (g)"))): p.show(v, t[0], t, (450, 20 + 84 * k, 130, 74), big(2))
    p.stop(l, (450, 356, 130, 64), 40); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: thermometers on one wire (DS18B20)", "pi-one-wire"); b = pi(p)
with p.loop("while") as l:
    b1, ts, _ = p.o("pi_thermometers", l.into(b), label="Data on GPIO 4"); a, c = p.o("array_index", ts, 0), p.o("array_index", ts, 1); p.show(a, "a", "Room (°C)", (20, 20, 110, 250), num("thermometer", 0, 40, format="fixed", digits=1)); p.show(c, "b", "Fridge (°C)", (140, 20, 110, 250), num("thermometer", 0, 40, format="fixed", digits=1)); warm = p.o("gt", c, 4.3, label="The fridge is warm"); p.lamp(warm, "warm", "Fridge too warm", (270, 280, 150, 70)); p.live(p.pair(a, c), "c", "Both (°C)", (270, 20, 440, 250), 300, auto=False, min=0, max=30, names="Room, Fridge"); p.stop(l, (580, 284, 130, 64), 200); end = l.out(b1)
off(p, end); p.save()

p = B("Raspberry Pi: water a plant", "pi-plant"); b = pi(p); false(p)
with p.loop("while") as l:
    b1, v, _ = p.o("pi_analog_read", l.into(b), 2, label="Soil probe, MCP3008 channel 2"); wet = p.o("mul", v - 0.4, 100 / 2.4, label="0.4 V is dry, 2.8 V is wet"); dry = p.ask("dry", "Water below (%)", (20, 20, 180, 74), num("stepper", 0, 100, 35)); enough = p.ask("enough", "Enough at (%)", (20, 104, 180, 74), num("stepper", 0, 100, 70)); on = hysteresis(p, l, wet, dry, enough, "Until there is enough", True); b2 = p.o("pi_digital_write", b1, 5, on, label="Relay of the pump")[0]
    p.show(wet, "wet", "Soil (%)", (220, 20, 110, 240), num("tank", 0, 100, format="fixed", digits=0)); p.lamp(on, "pump", "Pump, GPIO 5", (20, 190, 150, 74)); p.live(p.pair(wet, dry, enough), "c", "Soil (%)", (350, 20, 440, 240), 600, auto=False, min=0, max=100, names="Now, Water below, Enough at"); p.stop(l, (660, 274, 130, 64), 50); end = l.out(p.o("pi_digital_write", b2, 5, p.o("and", on, p.fn("not", "stop.value")), label="Off at the end")[0])
off(p, end); p.save()

p = B("Raspberry Pi: level meter on five LEDs", "pi-level"); b = pi(p); pins = p.o("array_const", props=dict(type="[i32]", value=[17, 22, 23, 24, 25]))
with p.loop("while") as l:
    b1, v, _ = p.o("pi_analog_read", l.keep(b), 0, label="Knob, MCP3008 channel 0"); held = f"{l.id}.t0:get"; lit = v / 3.3 * 5.0; into = l.into(pins)
    with p.loop("for") as m:
        q = m.into(into, True); h = m.keep(b1); on = m.into(lit) > m.i + 0.5; b2 = p.o("pi_digital_write", h, q, on)[0]; leds = m.out(on, True); done = m.then(h, b2)
    end = l.then(held, done); p.show(v, "v", "Knob (V)", (20, 20, 190, 170), num("gauge", 0, 3.3, format="fixed", digits=1)); p.show(lit, "bar", "Level", (230, 20, 190, 74), num("hleds", 0, 5)); p.show(leds, "leds", "GPIO 17, 22 to 25", (440, 20, 160, 170), {}, "array_indicator"); p.stop(l, (260, 120, 130, 64), 40)
off(p, end); p.save()

p = B("Raspberry Pi: weather station", "pi-station"); b = pi(p)
with p.loop("while") as l:
    b1, d, _ = p.o("pi_i2c_read", l.into(b), 72, 0, 2, label="TMP102"); t = (p.o("array_index", d, 0) * 256 + p.o("array_index", d, 1)) / 256.0; b2, q, _ = p.o("pi_i2c_read", b1, 35, 16, 2, label="BH1750"); lux = (p.o("array_index", q, 0) * 256 + p.o("array_index", q, 1)) / 1.2; b3, out, _ = p.o("pi_thermometers", b2, label="DS18B20 outside"); cold = p.o("array_index", out, 1)
    p.show(t, "in", "Inside (°C)", (20, 20, 110, 230), num("thermometer", -10, 40, format="fixed", digits=1)); p.show(cold, "out", "Outside (°C)", (140, 20, 110, 230), num("thermometer", -10, 40, format="fixed", digits=1)); p.show(lux, "lux", "Light (lux)", (270, 20, 200, 160), num("gauge", 0, 1000, format="fixed", digits=0)); p.lamp(p.o("lt", cold, 3.8, label="Near freezing"), "ice", "Frost warning", (270, 190, 200, 60)); p.live(p.pair(t, cold), "c", "Temperatures (°C)", (20, 264, 450, 220), 400, auto=False, min=0, max=30, names="Inside, Outside"); p.live(lux, "sun", "Light (lux)", (490, 20, 400, 230), 400, auto=False, min=0, max=1000); p.stop(l, (760, 420, 130, 64), 200); end = l.out(b3)
off(p, end); p.save()

p = B("Raspberry Pi: keep a diary of the temperature", "pi-diary"); file = p.typed("file", "Save to", (20, 20, 420, 58), "~/VIcraft-pi.csv", "path"); b = pi(p)
with p.loop("while") as l:
    b1, ts, _ = p.o("pi_thermometers", l.into(b)); b2, heat, _, _, _ = p.o("pi_health", b1); t = p.fn("time"); row = p.many(t, p.o("array_index", ts, 0), heat); p.o("file_row", l.into(file), row, label="One line each time"); p.live(p.pair(p.o("array_index", ts, 0), heat), "c", "Written to the file (°C)", (20, 90, 560, 260), 400, auto=False, min=0, max=80, names="Room, Processor"); p.stop(l, (450, 16, 130, 64), 1000); end = l.out(b2)
off(p, end); p.save()
