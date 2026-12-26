"""The examples about data that lay themselves out. Called by examples.py.
A block is made by naming it and what goes in; it gives back its outputs."""
import json, math, os, random, subprocess
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.path.join(HERE, "..", "examples")
_c = json.load(open(os.path.join(HERE, "..", "engine", "catalogue.json"))); CAT = {s["kind"]: s for s in (_c if isinstance(_c, list) else _c["nodes"])}
made = []
num = lambda style="numeric", lo=0, hi=10, value=0, rep="dbl", **k: dict(style=style, rep=rep, value=value, min=lo, max=hi, **k)
xy = lambda **k: dict(dict(auto=True, min=0, max=10), **k)

class Loop:
    def __init__(s, p, id): s.p, s.id = p, id
    def __enter__(s): s.before, s.p.at = s.p.at, s.id; return s
    def __exit__(s, *_): s.p.at = s.before
    def _t(s, kind, index):
        t = s.p.node(s.id)["tunnels"]; k = f"t{len(t)}"; t.append(dict(id=k, kind=kind, y=40 + 30 * len(t), index=index)); return k
    def into(s, ref, each=False): k = s._t("in", each); s.p.wire(ref, f"{s.id}.{k}:a", s.before); return f"{s.id}.{k}:b"
    def out(s, ref, each=False, join=False, when=None):
        k = s._t("out", each); s.p.wire(ref, f"{s.id}.{k}:a", s.id)
        if join: s.p.node(s.id)["tunnels"][-1]["join"] = True
        if when: s.p.node(s.id)["tunnels"][-1]["when"] = True; s.p.wire(when, f"{s.id}.{k}:when", s.id)
        return f"{s.id}.{k}:b"
    @property
    def i(s): return f"{s.id}.i"

class A:
    def __init__(s, name, file, skin=None): s.name, s.file, s.skin, s.N, s.W, s.at = name, file, skin, [], [], None
    def node(s, id): return next(n for n in s.N if n["id"] == id)
    def wire(s, a, b, parent):
        (f, fp), (t, tp) = a.split(".", 1), b.split(".", 1)
        s.W.append({"id": f"w{len(s.W)+1}", "parent": parent, "frame": 0, "from": dict(node=f, port=fp), "to": dict(node=t, port=tp)})
    def add(s, kind, id=None, label="", props=None, panel=None, **k):
        id = id or f"n{len(s.N)+1}"; c = sum(n["parent"] == s.at for n in s.N)
        n = dict(id=id, kind=kind, x=40 + 110 * (c % 9), y=60 + 90 * (c // 9), parent=s.at, frame=0, label=label, props=props or {}, inputs={}, **k)
        if panel: n["panel"] = dict(zip("xywh", panel)); s.skin and n["props"].update(skin=s.skin)
        s.N.append(n); return n
    def o(s, kind, *ins, **k):
        """One block. A text goes in as a wire, a number as its own setting."""
        n = s.add(kind, **k)
        for q, v in enumerate(ins):
            if v is None: continue
            p = CAT[kind]["in"][q] if q < len(CAT[kind]["in"]) else dict(name=f"{CAT[kind].get('grow', 'element')} {q - len(CAT[kind]['in'])}")
            if not isinstance(v, str):
                if "default" in p: n["inputs"][p["name"]] = v; continue
                v = s.o("num_const", props=dict(value=v, rep="i32" if isinstance(v, int) else "dbl"))
            s.wire(v, f"{n['id']}.{p['name']}", s.at)
        outs = [f"{n['id']}.{p['name']}" for p in CAT[kind]["out"]] or [f"{n['id']}.{dict(bundle='cluster', array_build='array', str_concat='string').get(kind)}"]
        return outs[0] if len(outs) == 1 else outs
    def pair(s, *v): return s.o("bundle", *v, props=dict(n=len(v)))
    def many(s, *v): return s.o("array_build", *v, props=dict(n=len(v)))
    def text(s, v): return s.o("str_const", props=dict(value=v))
    def join(s, *v): return s.o("str_concat", *v, props=dict(n=len(v)))
    def show(s, v, id, label, panel, props=None, kind="num_indicator"): s.o(kind, v, id=id, label=label, props=num() if props is None else props, panel=panel)
    def words(s, v, id, label, panel, style): s.show(v, id, label, panel, dict(style=style), "str_indicator")
    def ask(s, id, label, panel, props, kind="num_control"): return s.o(kind, id=id, label=label, props=props, panel=panel)
    def file_(s, name, panel=(20, 20, 420, 58)): return s.o("file_table", s.ask("file", "Data file", panel, dict(style="path", value="example:" + name), "str_control"))[0]
    def col(s, t, k): return s.o("table_column", t, k)
    def loop(s, kind, N=None):
        n = s.add(kind, id=f"loop{len(s.N)+1}", w=300, h=200, tunnels=[]); 
        if N: s.wire(N, f"{n['id']}.N", s.at)
        return Loop(s, n["id"])
    def stop(s, loop, panel, ms=50):
        s.o("wait", ms); s.wire(s.ask("stop", "Stop", panel, dict(style="stop", action="latch", value=False), "bool_control"), f"{loop.id}.stop", loop.id)
    def save(s):
        f = os.path.join(OUT, s.file + ".vicraft"); made.append(f)
        for n in s.N:
            if n["kind"] in ("while", "for"):
                c = sum(q["parent"] == n["id"] for q in s.N); n["w"], n["h"] = 80 + 110 * min(c, 9), max(140 + 90 * (c // 9), 80 + 30 * len(n["tunnels"]))
        json.dump(dict(format="vicraft", version=1, name=s.name, nodes=s.N, wires=s.W), open(f, "w"), indent=1, ensure_ascii=False)

# --- made-up measurements, the same each time
R = random.Random(11); g = R.gauss
def table(name, head, rows): open(os.path.join(OUT, "data", name), "w").write("\n".join([head] + [",".join(f"{v:g}" for v in r) for r in rows]) + "\n")
bump = lambda x, c, w: math.exp(-((x - c) / w) ** 2 / 2)
temp = [11 - 8 * math.cos((d - 15) / 180 * math.pi) + g(0, 2) for d in range(360)]
table("weather.csv", "day,temperature C,rain mm,wind km/h,humidity % (made-up data)", [(d + 1, round(t, 1), round(max(0, g(0.5, 4)), 1), round(abs(g(14, 6)), 1), round(min(100, 75 - 1.2 * (t - 11) + g(0, 5)))) for d, t in enumerate(temp)])
table("decay.csv", "minute,counts (made-up data)", [(t, max(1, round(g(m := 3000 * 0.5 ** (t / 12.5), m ** 0.5)))) for t in range(61)])
table("samples.csv", "A,B,C,D strength MPa (made-up data)", [[round(g(m, w), 2) for m, w in ((10.2, 0.5), (11.1, 0.6), (10.9, 0.9), (13, 0.7))] for _ in range(40)])
beat = lambda x: 1.1 * bump(x, 0.3, 0.012) - 0.2 * bump(x, 0.33, 0.012) + 0.12 * bump(x, 0.14, 0.025) + 0.28 * bump(x, 0.56, 0.045)
table("ecg.csv", "second,millivolt (made-up data)", [(k / 250, round(beat((k / 250) % (60 / 72)) + g(0, 0.02), 3)) for k in range(2500)])
odd = dict(zip((22, 61, 104, 139, 180, 217, 255, 281), (57, 43.5, 58.5, 56.8, 42, 59, 44, 57.5)))
table("sensor.csv", "reading,value (made-up data)", [(k, odd.get(k, round(max(47.5, min(52.5, g(50, 1.1))), 2))) for k in range(300)])
table("thermal.csv", "temperatures C, 48 rows of 64 (made-up data)", [[round(22 + 60 * bump(x, 41, 6) * bump(y, 18, 5) + 25 * bump(x, 15, 9) * bump(y, 34, 7) + g(0, 0.4), 1) for x in range(64)] for y in range(48)])
table("chromatogram.csv", "minute,signal (made-up data)", [(k / 100, round(sum(a / w * bump(k / 100, c, w) for c, w, a in ((2.1, 0.09, 20), (3.4, 0.11, 35), (5.2, 0.14, 30), (7.6, 0.17, 15))) + g(0, 1), 2)) for k in range(1000)])
table("pairs.csv", "thickness mm,force N (made-up data)", [(round(x := R.uniform(1, 9), 2), round(5 + 2.1 * x + g(0, 1.3), 2)) for _ in range(80)])
table("vibration.csv", "second,acceleration g (made-up data)", [(k / 1000, round(sum(a * math.sin(2 * math.pi * f * k / 1000 + f) for f, a in ((49, 1), (98, 0.4), (147, 0.2))) + g(0, 0.3), 3)) for k in range(2048)])
table("power.csv", "hour,power kW (made-up data)", [(h, round(max(0.1, 0.35 + 1.5 * bump(h % 24, 7.5, 1.2) + (2.4 if h // 24 < 5 else 3) * bump(h % 24, 19, 2.2) + (1.1 * bump(h % 24, 13, 3) if h // 24 > 4 else 0) + g(0, 0.12)), 2)) for h in range(168)])

p = A("Data: a year of weather", "data-weather"); t = p.file_("weather.csv"); day, tc, rain, wind = (p.col(t, k) for k in range(4))
p.o("xy_graph", p.many(p.pair(day, tc), p.pair(day, p.o("sig_smooth", tc, 31))), id="g", label="Temperature", props=xy(names="Each day, Month mean", looks="points, line", xlabel="Day", ylabel="°C"), panel=(20, 90, 520, 250))
p.o("xy_graph", p.pair(day, rain), id="r", label="Rain", props=xy(look="bars", xlabel="Day", ylabel="mm"), panel=(550, 90, 460, 250))
n = p.o("num_const", props=dict(value=12, rep="i32"))
with p.loop("for", n) as l: m = l.out(p.o("array_subset", l.into(tc), p.o("mul", l.i, 30), 30), True)
p.o("stat_graph", m, id="b", label="Temperature by month", props=xy(view="box", names="Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec", ylabel="°C"), panel=(20, 350, 520, 250))
p.o("stat_graph", wind, id="w", label="Wind", props=xy(view="histogram", bins=20, xlabel="km/h", ylabel="Days"), panel=(550, 350, 460, 250))
hi = p.o("array_maxmin", tc); p.show(hi[0], "hot", "Hottest (°C)", (1020, 90, 130, 235), num("thermometer", -10, 40)); p.show(hi[2], "cold", "Coldest (°C)", (1020, 330, 130, 235), num("thermometer", -10, 40, tone="#2f8fd8")); p.show(p.o("array_sum", rain), "wet", "Rain in the year (mm)", (460, 14, 170, 64)); p.save()

p = A("Data: half-life of a radioactive source", "data-half-life"); t = p.file_("decay.csv"); m, c = p.col(t, 0), p.col(t, 1); lnc = p.o("ln", c); s, i, f = p.o("sig_fit", m, lnc)
p.o("xy_graph", p.many(p.pair(m, c), p.pair(m, p.o("exp", f))), id="g", label="Counts", props=xy(names="Measured, Fit", looks="points, line", xlabel="Minute", ylabel="Counts"), panel=(20, 90, 480, 300))
p.o("xy_graph", p.many(p.pair(m, lnc), p.pair(m, f)), id="lg", label="Logarithm: a straight line", props=xy(names="ln counts, Fit", looks="points, line", xlabel="Minute"), panel=(510, 90, 480, 300))
p.show(p.o("div", -math.log(2), s), "half", "Half-life (minutes)", (20, 400, 230, 80), num("digital", format="fixed", digits=2)); p.show(p.o("exp", i), "start", "Counts at the start", (270, 400, 230, 80), num("digital", format="fixed", digits=0, tone="#ffb84d")); p.save()

p = A("Data: compare four samples", "data-compare"); t = p.file_("samples.csv"); cols = p.o("table_transpose", t)
with p.loop("for") as l:
    st = p.o("sig_stats", l.into(cols, True)); mean, sd = l.out(st[0], True), l.out(st[1], True)
who = dict(names="A, B, C, D", ylabel="Strength (MPa)")
for k, (v, title) in enumerate((("box", "Box plot"), ("violin", "Violin plot"))): p.o("stat_graph", cols, id=f"g{k}", label=title, props=xy(view=v, **who), panel=(20 + 400 * k, 90, 390, 270))
p.o("stat_graph", mean, id="m", label="Mean strength", props=xy(view="columns", cats="A, B, C, D", numbers=True, ylabel="MPa"), panel=(20, 370, 390, 230)); p.o("stat_graph", sd, id="s", label="Spread (standard deviation)", props=xy(view="columns", cats="A, B, C, D", numbers=True, ylabel="MPa"), panel=(420, 370, 390, 230))
best = p.o("array_maxmin", mean); p.words(p.join(p.text("Best: sample "), p.o("str_subset", p.text("ABCD"), best[1], 1)), "best", "", (460, 20, 340, 60), "headline"); p.save()

p = A("Data: heart rate from an ECG", "data-heart-rate"); t = p.file_("ecg.csv"); x, y = p.col(t, 0), p.col(t, 1); th = p.ask("th", "Threshold (mV)", (460, 2, 220, 86), num("round", 0.2, 1, 0.6))
k, h = p.o("sig_peaks", y, th, 25)
with p.loop("for") as l: at = l.out(p.o("array_index", l.into(x), l.into(k, True)), True)
p.o("xy_graph", p.many(p.pair(x, y), p.pair(at, h)), id="g", label="ECG", props=xy(names="Signal, Beats", looks="line, points", xlabel="Second", ylabel="mV"), panel=(20, 90, 780, 320))
last = p.o("dec", p.o("array_size", k)); span = p.o("sub", p.o("array_index", at, last), p.o("array_index", at, 0))
p.show(p.o("div", p.o("mul", last, 60.0), span), "bpm", "Heart rate (beats per minute)", (20, 420, 260, 90), num("digital", format="fixed", digits=0, tone="#ff6b6b")); p.show(p.o("array_size", k), "n", "Beats found", (300, 420, 130, 64), num(rep="i32")); p.save()

p = A("Data: find readings that are wrong", "data-outliers"); t = p.file_("sensor.csv"); x, y = p.col(t, 0), p.col(t, 1); lim = p.ask("k", "Allowed distance", (460, 2, 250, 86), num("pointer", 1, 10, 4))
mid = p.o("sig_stats", y)[2]; up, low = p.o("add", mid, lim), p.o("sub", mid, lim)
with p.loop("for") as l:
    v = l.into(y, True); ok = p.o("in_range", l.into(up), v, l.into(low))[1]; nan = p.o("sqrt", -1.0)
    good, bad, cnt = l.out(p.o("select", v, ok, nan), True), l.out(p.o("select", nan, ok, v), True), l.out(p.o("bool_to_num", p.o("not", ok)), True)
p.o("xy_graph", p.many(p.pair(x, good), p.pair(x, bad)), id="g", label="Readings", props=xy(names="Good, Wrong", looks="points, points", xlabel="Reading", ylabel="Value"), panel=(20, 90, 700, 330))
wrong = p.o("array_sum", cnt); p.show(wrong, "n", "Wrong readings", (20, 430, 160, 64)); p.show(mid, "mid", "Median", (200, 430, 160, 64)); p.show(p.o("gt0", wrong), "bad", "Look at the sensor", (380, 430, 150, 74), dict(style="square", tone="#e5484d"), "bool_indicator"); p.save()

p = A("Data: heat picture and a line through it", "data-heat-picture", "silver"); t = p.file_("thermal.csv")
with p.loop("while") as l:
    a = l.into(t); row = p.ask("row", "Row", (580, 90, 80, 320), num("vpointer", 0, 47, 18, "i32")); line = p.o("array_index", a, row)
    p.o("intensity_graph", a, id="g", label="Temperature (°C)", props=xy(map="heat", xlabel="Column", ylabel="Row"), panel=(20, 90, 550, 320)); p.o("graph", line, id="p", label="Along the row", props=xy(auto=False, min=15, max=90, look="area", xlabel="Column", ylabel="°C"), panel=(20, 420, 550, 210))
    p.show(p.o("array_maxmin", line)[0], "hot", "Hottest in the row (°C)", (580, 420, 170, 180), num("gauge", 0, 100)); p.stop(l, (580, 10, 130, 74))
p.save()

p = A("Data: chromatogram, how much of each", "data-chromatogram"); t = p.file_("chromatogram.csv"); x, y = p.col(t, 0), p.col(t, 1); f = p.o("peak_fit", x, y, 4, 0, 1); area = f[4]; part = p.o("mul", p.o("div", area, p.o("array_sum", area)), 100.0)
p.o("xy_graph", p.many(p.pair(x, y), p.pair(x, f[6])), id="g", label="Chromatogram", props=xy(names="Measured, Fit", looks="points, line", xlabel="Minute", ylabel="Signal"), panel=(20, 90, 620, 300))
p.o("stat_graph", part, id="pie", label="Share of each (%)", props=xy(view="pie", cats="Caffeine, Theobromine, Vanillin, Catechin"), panel=(650, 90, 380, 300))
p.o("array_indicator", f[0], id="at", label="Minutes", panel=(20, 400, 180, 130)); p.o("array_indicator", part, id="part", label="Share (%)", panel=(220, 400, 180, 130)); p.show(f[7], "r2", "R² of the fit", (420, 400, 160, 64), num(format="fixed", digits=5)); p.save()

p = A("Data: do two things go together?", "data-correlation"); t = p.file_("pairs.csv"); x, y = p.col(t, 0), p.col(t, 1); s, i, f = p.o("sig_fit", x, y); r = p.o("mul", s, p.o("div", p.o("std", x), p.o("std", y)))
p.o("xy_graph", p.many(p.pair(x, y), p.pair(x, f)), id="g", label="Force and thickness", props=xy(names="Measured, Line", looks="points, line", xlabel="Thickness (mm)", ylabel="Force (N)"), panel=(20, 90, 480, 330))
p.o("stat_graph", p.o("sub", y, f), id="h", label="What the line leaves over", props=xy(view="histogram", bins=14, normal=True, xlabel="N", ylabel="Pieces"), panel=(510, 90, 400, 330))
p.show(r, "r", "Correlation: 1 is a perfect line", (20, 430, 260, 150), num("meter", 0, 1)); p.show(s, "s", "Slope (N per mm)", (300, 430, 160, 64)); p.save()

p = A("Data: speed of a motor from its vibration", "data-vibration"); t = p.file_("vibration.csv"); x, y = p.col(t, 0), p.col(t, 1); fr, am = p.o("sig_fft", y, 1000); k = p.o("array_maxmin", am)[1]; hz = p.o("array_index", fr, k)
p.o("xy_graph", p.pair(x, y), id="g", label="Vibration", props=xy(xlabel="Second", ylabel="g"), panel=(20, 90, 700, 220)); p.o("xy_graph", p.pair(fr, am), id="s", label="Its frequencies", props=xy(xlabel="Hz", ylabel="g"), panel=(20, 320, 700, 240))
p.show(hz, "hz", "Strongest (Hz)", (730, 90, 170, 64)); p.show(p.o("mul", hz, 60.0), "rpm", "Speed (turns per minute)", (730, 170, 190, 190), num("gauge", 0, 6000)); p.show(p.o("sig_rms", y), "rms", "Strength (g rms)", (730, 370, 190, 92), num("grad", 0, 2)); p.save()

p = A("Data: take away a drift", "data-drift"); n = 600; T = p.o("sig_ramp", n, 0, 60); drift = p.ask("d", "Drift", (20, 20, 150, 160), num("knob", 0, 10, 5)); noise = p.ask("z", "Noise", (180, 20, 150, 160), num("knob", 0, 1, 0.2))
y = p.o("add", p.o("add", p.o("sig_sine", n, 1, 2, 100), p.o("sig_noise", n, noise)), p.o("sig_ramp", n, 0, drift)); s, i, f = p.o("sig_fit", T, y); flat = p.o("sub", y, f)
p.o("xy_graph", p.many(p.pair(T, y), p.pair(T, f)), id="g", label="As measured, and its drift", props=xy(names="Signal, Drift", xlabel="Second", ylabel="V"), panel=(340, 20, 560, 250)); p.o("xy_graph", p.pair(T, flat), id="h", label="Without the drift", props=xy(xlabel="Second", ylabel="V"), panel=(340, 280, 560, 250))
p.show(p.o("mul", s, 60.0), "s", "Drift (V per minute)", (20, 190, 160, 64)); p.show(p.o("std", flat), "sd", "Spread that is left (V)", (20, 265, 190, 64)); p.save()

p = A("Data: a week of electricity", "data-electricity"); t = p.file_("power.csv"); kw = p.col(t, 1); price = p.ask("price", "Price per kWh", (460, 10, 170, 74), num("stepper", 0, 2, 0.25, step=0.01)); seven = p.o("num_const", props=dict(value=7, rep="i32"))
with p.loop("for", seven) as l: one = p.o("array_subset", l.into(kw), p.o("mul", l.i, 24), 24); days, sums = l.out(one, True), l.out(p.o("array_sum", one), True)
week = "Mon, Tue, Wed, Thu, Fri, Sat, Sun"
p.o("intensity_graph", days, id="g", label="Power by hour and day (kW)", props=xy(map="heat", xlabel="Hour", ylabel="Day"), panel=(20, 90, 480, 260)); p.o("stat_graph", sums, id="d", label="Energy each day (kWh)", props=xy(view="columns", cats=week, numbers=True, ylabel="kWh"), panel=(510, 90, 440, 260))
p.o("graph", kw, id="l", label="Hour by hour", props=xy(look="area", xlabel="Hour", ylabel="kW"), panel=(20, 360, 660, 220)); tot = p.o("array_sum", kw); p.show(tot, "kwh", "Week (kWh)", (690, 360, 200, 80), num("digital", format="fixed", digits=1)); p.show(p.o("mul", tot, price), "cost", "Cost of the week", (690, 450, 200, 80), num("digital", format="fixed", digits=2, tone="#ffb84d")); p.save()

p = A("Data: weather station, played back live", "data-dashboard", "modern"); t = p.file_("weather.csv")
with p.loop("while") as l:
    a = l.into(t); d = p.o("quotient", l.i, p.o("array_size", a))[0]; row = p.o("array_index", a, d); v = [p.o("array_index", row, k) for k in range(5)]
    p.show(v[1], "t", "Temperature (°C)", (20, 90, 120, 240), num("thermometer", -10, 40)); p.show(v[2], "r", "Rain (mm)", (150, 90, 120, 240), num("tank", 0, 15)); p.show(v[3], "w", "Wind (km/h)", (280, 90, 180, 180), num("gauge", 0, 40)); p.show(v[4], "h", "Humidity (%)", (470, 90, 200, 150), num("meter", 0, 100))
    p.show(v[0], "d", "Day", (470, 250, 200, 80), num("digital", format="fixed", digits=0)); p.o("chart", v[1], id="c", label="Temperature", props=dict(history=360, auto=False, min=-10, max=30, xlabel="Day", ylabel="°C"), panel=(20, 340, 650, 230))
    p.show(p.o("lt", v[1], 4.0), "ice", "Ice", (280, 275, 85, 60), dict(style="led", tone="#4aa8ff"), "bool_indicator"); p.show(p.o("gt", v[3], 25.0), "gale", "Strong wind", (370, 275, 95, 60), dict(style="led", tone="#ff9f1a"), "bool_indicator")
    ms = p.ask("ms", "Milliseconds a day", (460, 2, 230, 86), num("slider", 10, 500, 60, "i32")); p.o("wait", ms); s = p.ask("stop", "Stop", (700, 10, 130, 74), dict(style="stop", action="latch", value=False), "bool_control"); p.wire(s, f"{l.id}.stop", l.id)
p.save()

p = A("Data: choose what to look at", "data-explore"); t = p.file_("weather.csv")
with p.loop("while") as l:
    a = l.into(t); c = p.ask("c", "Show", (460, 14, 180, 60), num("ring", 0, 3, 0, "i32", items="Temperature, Rain, Wind, Humidity")); y = p.o("table_column", a, p.o("inc", c)); wd = p.ask("wd", "Smoothing (days)", (20, 90, 200, 86), num("slider", 1, 61, 15, "i32")); bins = p.ask("b", "Bars", (240, 90, 200, 86), num("round", 5, 60, 24, "i32"))
    p.o("graph", p.many(y, p.o("sig_smooth", y, wd)), id="g", label="Through the year", props=xy(names="Each day, Smoothed", xlabel="Day"), panel=(20, 180, 620, 250)); h = p.o("sig_hist", y, bins); p.o("xy_graph", p.pair(h[0], h[1]), id="h", label="How often", props=xy(look="bars", ylabel="Days"), panel=(20, 440, 620, 210))
    for k, (v, title) in enumerate(zip(p.o("sig_stats", y), ("Mean", "Standard deviation", "Median"))): p.show(v, f"s{k}", title, (650, 180 + 75 * k, 160, 64))
    p.stop(l, (650, 10, 130, 74))
p.save()

p = A("Data: a report in words", "data-report"); t = p.file_("samples.csv"); y = p.col(t, 0); mean, sd, med = p.o("sig_stats", y); say = lambda v, q=2: p.o("num_to_str", v, q); hi = p.o("array_maxmin", y); nl = "\n"
top = p.join(p.text("Sample A"), p.text(nl + "Pieces: "), say(p.o("array_size", y), 0), p.text(nl + "Mean: "), say(mean), p.text(" ± "), say(sd), p.text(" MPa")); low = p.join(p.text(nl + "Median: "), say(med), p.text(nl + "From "), say(hi[2]), p.text(" to "), say(hi[0]))
p.words(p.join(top, low), "say", "Report", (20, 90, 420, 170), "terminal"); need = p.ask("need", "Needed mean (MPa)", (460, 90, 220, 86), num("slider", 5, 15, 10)); ok = p.o("ge", mean, need); p.show(ok, "ok", "Good enough", (460, 186, 150, 70), dict(style="plate"), "bool_indicator")
p.o("stat_graph", y, id="g", label="All pieces", props=xy(view="histogram", bins=12, normal=True, xlabel="MPa", ylabel="Pieces"), panel=(20, 270, 660, 250)); p.save()
p = A("Loop tunnels: last value, indexing, concatenating, conditional", "loop-tunnels"); n = p.ask("n", "Turns", (20, 20, 170, 74), num("stepper", 0, 50, 6, "i32"))
with p.loop("for", n) as l:
    odd = p.o("eq", p.o("quotient", l.i, 2)[0], 1); sq = p.o("square", l.i); two = p.many(l.i, sq)
    last, each, some, joined, final = l.out(sq), l.out(sq, True), l.out(sq, True, when=odd), l.out(two, join=True), l.out(sq, when=odd)
p.show(last, "last", "Last value", (20, 110, 170, 64), num(rep="i32")); p.show(final, "final", "Last value, conditional: odd turns", (20, 190, 230, 64), num(rep="i32"))
for k, (v, id, title) in enumerate(((each, "each", "Indexing: every turn"), (some, "some", "Conditional: odd turns only"), (joined, "joined", "Concatenating: turn, square, turn…"))): p.o("array_indicator", v, id=id, label=title, panel=(270 + 230 * k, 20, 220, 330))
p.save()
# --- galleries: every shape at work. (style, label, w, h, range...) in rows as wide as the panel.
def rows(items, y=20, wide=980, gap=14):
    x, high = 20, 0
    for q in items:
        w, h = q[2], q[3]
        if x + w > wide: x, y, high = 20, y + high + gap, 0
        yield q, (x, y, w, h); x += w + gap; high = max(high, h)
STOPS = [("stop", "Stop button", 120, 64), ("stop_round", "Round", 90, 110), ("stop_sign", "Stop sign", 90, 110), ("stop_emergency", "Emergency", 120, 140), ("stop_mushroom", "Mushroom", 110, 120), ("stop_lighted", "Lighted", 110, 104), ("stop_key", "Key", 80, 90),
         ("stop_pill", "Rounded", 130, 70), ("stop_line", "Outlined", 130, 74), ("stop_hazard", "Striped", 150, 96), ("stop_cross", "Cancel", 80, 100), ("stop_hand", "Hand", 90, 110), ("stop_start", "Start/Stop", 140, 80)]
p = A("Gallery: stop buttons (any of them stops it)", "gallery-stops")
with p.loop("while") as l:
    b = [p.ask(s, t, at, dict(style=s, action="latch", value=False), "bool_control") for (s, t, *_), at in rows(STOPS, wide=760)]
    p.o("wait", 50); p.wire(p.o("any", p.many(*b)), f"{l.id}.stop", l.id); p.show(l.i, "turns", "Turns so far", (20, 400, 190, 90), num("seven", rep="i32"))
p.save()
SW = [("switch", "Switch", 120, 64), ("vswitch", "Vertical", 80, 100), ("slide", "Slide", 120, 64), ("rocker", "Rocker", 80, 110), ("toggle", "Toggle", 80, 110), ("check", "Checkbox", 120, 64), ("lamp", "Lighted", 120, 74), ("power", "Power", 90, 110), ("touch", "Touch key", 100, 104), ("segment", "Selector", 140, 74),
      ("key", "Key", 100, 124), ("rotary", "Rotary", 100, 124), ("breaker", "Breaker", 80, 130), ("dip", "DIP", 110, 90), ("wall", "Wall", 90, 130), ("lever", "Lever", 100, 130), ("start", "Start", 90, 110)]
LED = [("led", "Round", 90, 80), ("square", "Square", 90, 80), ("diamond", "Diamond", 80, 90), ("bar_led", "Long", 130, 64), ("arrow_led", "Arrow", 90, 90), ("plate", "On/Off", 110, 64), ("jewel", "Panel lamp", 80, 96), ("bulb", "Bulb", 90, 124), ("beacon", "Beacon", 100, 114),
       ("tick", "Tick or cross", 100, 96), ("verdict", "Pass/Fail", 120, 74), ("warning", "Warning", 100, 106), ("traffic", "Traffic", 80, 140), ("valve", "Valve", 110, 110), ("pump", "Pump", 100, 116), ("fan", "Fan", 100, 116), ("heater", "Heater", 110, 110)]
p = A("Gallery: each switch and its lamp", "gallery-switches")
with p.loop("while") as l:
    top = list(rows(SW)); low = list(rows(LED, y=440))
    for k, (((s, t, *_), at), ((d, u, *_), to)) in enumerate(zip(top, low)):
        p.show(p.ask(f"c{k}", t, at, dict(style=s, action="switch", value=k % 2 == 0), "bool_control"), f"d{k}", t, to, dict(style=d), "bool_indicator")
    p.stop(l, (870, 755, 110, 64))
p.save()
GA = [("digital", "Digital", 160, 74), ("seven", "Seven segments", 190, 90), ("gauge", "Gauge", 130, 150), ("meter", "Meter", 160, 140), ("zones", "Zones", 160, 150), ("ringgauge", "Ring", 130, 140), ("pie", "Pie", 120, 140), ("compass", "Compass", 130, 170), ("battery", "Battery", 140, 100), ("signal", "Signal", 120, 130),
      ("hprogress", "Progress", 190, 80), ("hgrad", "Graduated", 190, 94), ("hleds", "LED bar", 210, 110), ("vleds", "LED bar, upright", 110, 220), ("vprogress", "Upright", 90, 190), ("vgrad", "Upright steps", 100, 190), ("tank", "Tank", 90, 190), ("silo", "Silo", 110, 190), ("flask", "Flask", 110, 190), ("thermometer", "Thermometer", 100, 190)]
p = A("Gallery: one knob moves every gauge", "gallery-gauges", skin="silver")
with p.loop("while") as l:
    v = p.ask("knob", "Turn me", (20, 20, 170, 190), num("bigdial", 0, 100, 60)); p.stop(l, (20, 230, 110, 64))
    for k, ((s, t, *_), (x, y, w, h)) in enumerate(rows(GA, wide=900)): p.show(v, f"g{k}", t, (x + 190, y, w, h), num(s, 0, 360 if s == "compass" else 100, format="fixed", digits=1))
p.save()
KN = [("knob", "Knob", 130, 150), ("dial", "Dial", 130, 150), ("pot", "Pointer knob", 130, 150), ("ringknob", "Ring of lights", 130, 150), ("bigdial", "Ring slider", 130, 150), ("wheel", "Thumbwheel", 100, 180), ("fader", "Fader", 90, 210), ("vslider", "Slider", 90, 190), ("vpointer", "Pointer", 90, 190), ("vround", "Round", 90, 190),
      ("slider", "Slider", 170, 84), ("hpointer", "Pointer", 170, 84), ("hround", "Round", 170, 84), ("hscroll", "Scrollbar", 190, 74), ("wedge", "Volume", 180, 120), ("blocks", "Blocks", 200, 100), ("stars", "Stars", 180, 90), ("stepper", "Stepper", 150, 70), ("numeric", "Number", 120, 64)]
p = A("Gallery: mixing desk, every knob and slider in one chart", "gallery-knobs")
with p.loop("while") as l:
    refs = [p.ask(f"k{k}", t, at, num(s, 0, 5 if s == "stars" else 10, (k * 3) % 10 if s != "stars" else 3, "i32" if s == "stars" else "dbl"), "num_control") for k, ((s, t, *_), at) in enumerate(rows(KN))]
    p.o("graph", p.many(*refs), id="all", label="All of them, from left to right", props=dict(auto=False, min=0, max=10, look="stairs"), panel=(20, 660, 800, 180)); p.stop(l, (840, 660, 120, 64))
p.save()
p = A("Gallery: choices and texts", "gallery-choices"); it = "Slow, Normal, Fast"
with p.loop("while") as l:
    c = [p.ask(f"c{k}", t, at, num(s, 0, 2, 1, "i32", items=it), "num_control") for k, ((s, t, *_), at) in enumerate(rows([("ring", "Text ring", 140, 64), ("tabs", "Tabs", 220, 64), ("radio", "Radio buttons", 130, 110), ("listbox", "List box", 150, 120), ("selector", "Rotary selector", 170, 150)]))]
    p.show(p.many(*c), "nr", "The numbers they give", (20, 180, 190, 160), {}, "array_indicator")
    a = [p.ask(f"t{k}", t, (x, y, w, h), dict(style=s, value=v), "str_control") for k, ((s, t, w, h, v), (x, y, w, h)) in enumerate(rows([("line", "Single line", 200, 58, "12.4 mV"), ("search", "Search", 200, 58, "peak"), ("note", "Note", 170, 140, "Change the filter on Monday"), ("code", "Code", 260, 130, "x = 1\ny = x + 2")], y=360))]
    for k, ((s, t, w, h, src), at) in enumerate(rows([("lcd", "LCD", 200, 84, 0), ("badge", "Badge", 120, 58, 1), ("bubble", "Bubble", 220, 100, 2), ("paper", "Paper", 220, 150, 3), ("banner", "Banner", 280, 66, 0), ("terminal", "Terminal", 280, 120, 3), ("headline", "Headline", 240, 70, 0)], y=530)): p.words(a[src], f"s{k}", t, at, s)
    p.stop(l, (900, 20, 110, 64))
p.save()
# --- spectra from VAMAS files, and any table; File > Open puts a data file into these two
p = A("Data: XPS spectra from a VAMAS file", "data-vamas")
spectra, names, about, _ = p.o("file_vamas", p.ask("file", "VAMAS file (.vms)", (20, 20, 420, 58), dict(style="path", value="example:xps.vms"), "str_control"))
p.show(names, "names", "Spectra in the file", (20, 90, 170, 200), {}, "array_indicator")
with p.loop("while") as l:
    s, n, d = (l.into(v) for v in (spectra, names, about))
    k = p.ask("k", "Spectrum number", (450, 20, 150, 64), num("stepper", 0, 999, 1, "i32"))
    p.show(p.o("array_index", s, k), "g", "Spectrum", (200, 90, 560, 380), xy(xrev=True, xlabel="Binding energy (eV)", ylabel="Counts"), "xy_graph")
    p.words(p.o("array_index", n, k), "name", "Name", (610, 6, 200, 78), "headline"); p.words(p.o("array_index", d, k), "about", "What the file says of it", (770, 90, 290, 250), "paper")
    p.stop(l, (770, 360, 110, 64))
p.save()
p = A("Data: look at any CSV file", "data-table")
rows = p.file_("weather.csv")
with p.loop("while") as l:
    t = l.into(rows); a = p.ask("a", "X column", (450, 20, 110, 64), num("stepper", 0, 999, 0, "i32")); b = p.ask("b", "Y column", (570, 20, 110, 64), num("stepper", 0, 999, 1, "i32"))
    p.show(p.pair(p.col(t, a), p.col(t, b)), "g", "Y against X", (20, 90, 660, 380), xy(xlabel="X", ylabel="Y"), "xy_graph"); p.stop(l, (690, 20, 110, 64))
p.save()
def neat(): subprocess.run(["node", os.path.join(HERE, "neat.mjs"), *made], cwd=os.path.join(HERE, ".."), check=True)
