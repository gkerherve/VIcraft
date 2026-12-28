"""Writes examples/*.vicraft. python3 scripts/examples.py"""
import json, os
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "examples")

class P:
    def __init__(s, name, file): s.name, s.file, s.N, s.W, s.subs = name, file, [], [], {}
    def n(s, id, kind, x, y, parent=None, label="", props=None, inputs=None, panel=None, tunnels=None, frame=0, **k):
        d = dict(id=id, kind=kind, x=x, y=y, parent=parent, frame=frame, label=label, props=props or {}, inputs=inputs or {}, **k)
        if panel: d["panel"] = dict(zip("xywh", panel))
        if tunnels is not None: d["tunnels"] = [dict(id=t[0], kind=t[1], y=t[2], index=len(t) > 3) for t in tunnels]
        s.N.append(d)
    def w(s, parent, *wires, frame=0):
        for q in wires:
            a, b = q.split(">", 1)
            (f, fp), (t, tp) = a.strip().split(".", 1), b.strip().split(".", 1)
            s.W.append({"id": f"w{len(s.W)+1}", "parent": parent, "frame": frame, "from": dict(node=f, port=fp), "to": dict(node=t, port=tp)})
    def stop(s, loop, x, y, panel): s.n("stop", "bool_control", x, y, loop, "Stop", dict(style="stop", action="latch", value=False), panel=panel); s.w(loop, f"stop.value>{loop}.stop")
    def part(s): return dict(name=s.name, nodes=s.N, wires=s.W)
    def save(s): json.dump(dict(format="vicraft", version=1, **s.part(), **(dict(subs=s.subs) if s.subs else {})), open(os.path.join(HERE, s.file + ".vicraft"), "w"), indent=1, ensure_ascii=False)

num = lambda style="numeric", lo=0, hi=10, value=0, rep="dbl": dict(style=style, rep=rep, value=value, min=lo, max=hi)
i32 = lambda v: dict(value=v, rep="i32")
dbl = lambda v: dict(value=v, rep="dbl")

p = P("For loop and graph", "for-loop-graph")
p.n("n", "num_control", 40, 57, label="Points", props=num("slider", 10, 1000, 200, "i32"), panel=(20, 20, 190, 80))
p.n("cyc", "num_control", 40, 157, label="Step", props=num("knob", 0, 1, 0.1), panel=(20, 110, 150, 160))
p.n("f", "for", 180, 50, w=340, h=200, tunnels=[("s", "in", 120), ("o", "out", 100, 1)])
p.n("m", "mul", 280, 130, "f"); p.n("sin", "sin", 390, 134, "f")
p.n("g", "graph", 610, 137, label="Sine", props=dict(auto=True, min=0, max=10), panel=(230, 20, 520, 280))
p.w(None, "n.value>f.N", "cyc.value>f.s:a", "f.o:b>g.value"); p.w("f", "f.i>m.x", "f.s:b>m.y", "m.x×y>sin.x", "sin.sin x>f.o:a"); p.save()

p = P("Shift register: running average", "running-average")
p.n("zero", "num_const", 40, 110, props=dbl(0))
p.n("l", "while", 140, 40, w=620, h=360, tunnels=[("s", "shift", 80)])
p.n("rnd", "random", 190, 180, "l"); p.n("add", "add", 300, 104, "l"); p.n("inc", "inc", 230, 300, "l"); p.n("div", "div", 420, 190, "l")
p.n("b", "bundle", 520, 170, "l", props=dict(n=2))
p.n("c", "chart", 640, 173, "l", "Samples and their average", dict(history=500, auto=False, min=0, max=1), panel=(20, 20, 640, 280))
p.n("t", "wait", 330, 330, "l", inputs=dict(milliseconds=20)); p.stop("l", 580, 320, (20, 320, 130, 80))
p.w(None, "zero.value>l.s:init")
p.w("l", "l.s:get>add.x", "rnd.number>add.y", "add.x+y>l.s:put", "l.i>inc.x", "add.x+y>div.x", "inc.x+1>div.y", "rnd.number>b.element 0", "div.x÷y>b.element 1", "b.cluster>c.value"); p.save()

# Two shift registers that feed each other: each row is one animal, and the two rows are alike.
p = P("Shift register: rabbits and foxes", "shift-rabbits-foxes")
# Every block stands where its wire comes in level: a chain climbs 9 for each lower input it uses.
p.n("r0", "num_const", 40, 109, label="Rabbits at first", props=dbl(10)); p.n("f0", "num_const", 40, 289, label="Foxes at first", props=dbl(5))
p.n("l", "while", 180, 40, w=860, h=440, tunnels=[("r", "shift", 80), ("f", "shift", 260)])
p.n("ke", "num_const", 235, 177, "l", "Hunting", dbl(0.1)); p.n("eat", "mul", 330, 179, "l")
p.n("kb", "num_const", 370, 168, "l", "Births", dbl(1.0)); p.n("grow", "sub", 430, 170, "l")
p.n("rr", "mul", 530, 161, "l"); p.n("kr", "num_const", 570, 150, "l", "dt", dbl(0.02)); p.n("rdt", "mul", 630, 152, "l"); p.n("rn", "add", 730, 143, "l")
p.n("kf", "num_const", 235, 357, "l", "Feeding", dbl(0.075)); p.n("feed", "mul", 330, 342, "l")
p.n("kd", "num_const", 370, 390, "l", "Deaths", dbl(1.5)); p.n("live", "sub", 430, 350, "l")
p.n("ff", "mul", 530, 341, "l"); p.n("kt", "num_const", 570, 330, "l", "dt", dbl(0.02)); p.n("fdt", "mul", 630, 332, "l"); p.n("fn", "add", 730, 323, "l")
p.n("b", "bundle", 850, 233, "l", props=dict(n=2))
p.n("c", "chart", 910, 240, "l", "Rabbits and foxes", dict(history=1500, auto=False, min=0, max=50, names="Rabbits, Foxes"), panel=(20, 20, 640, 300))
p.n("t", "wait", 260, 425, "l", inputs=dict(milliseconds=5)); p.stop("l", 900, 447, (20, 340, 130, 80))
p.w(None, "r0.value>l.r:init", "f0.value>l.f:init")
p.w("l", "ke.value>eat.x", "kb.value>grow.x", "kr.value>rdt.x", "kf.value>feed.y", "kd.value>live.y", "kt.value>fdt.x",
    "l.f:get>eat.y", "eat.x×y>grow.y", "l.r:get>rr.x", "grow.x−y>rr.y", "rr.x×y>rdt.y", "l.r:get>rn.x", "rdt.x×y>rn.y", "rn.x+y>l.r:put",
    "rn.x+y>feed.x", "feed.x×y>live.x", "l.f:get>ff.x", "live.x−y>ff.y", "ff.x×y>fdt.y", "l.f:get>fn.x", "fdt.x×y>fn.y", "fn.x+y>l.f:put",
    "rn.x+y>b.element 0", "fn.x+y>b.element 1", "b.cluster>c.value")
# Where the wires turn: the two registers run level along the top of their rows and drop into the blocks.
turns = {"l.f:get>eat.y": [300], "l.r:get>rr.x": [515], "l.r:get>rn.x": [715], "l.f:get>ff.x": [515], "l.f:get>fn.x": [715], "rn.x+y>l.r:put": [790], "rn.x+y>b.element 0": [790],
         "rn.x+y>feed.x": [790, 250, 312], "fn.x+y>l.f:put": [810], "fn.x+y>b.element 1": [810], "kd.value>live.y": [418]}
for w in p.W:
    k = f"{w['from']['node']}.{w['from']['port']}>{w['to']['node']}.{w['to']['port']}"
    if k in turns: w["bend"] = turns[k]
p.save()

p = P("Case structure: thermostat", "case-thermostat")
p.n("start", "num_const", 40, 100, props=dbl(18))
p.n("l", "while", 130, 40, w=780, h=440, tunnels=[("s", "shift", 70)])
p.n("set", "num_control", 170, 250, "l", "Set point (°C)", num("knob", 5, 35, 22), panel=(20, 20, 150, 170))
p.n("lt", "lt", 290, 230, "l")
p.n("c", "case", 390, 140, "l", w=250, h=180, props=dict(frames=["True", "False"]), show=0, tunnels=[("t", "in", 50), ("o", "out", 50)])
for f, op, v in ((0, "add", 0.08), (1, "sub", 0.05)):
    p.n(f"k{f}", "num_const", 420, 240, "c", props=dbl(v), frame=f); p.n(f"o{f}", op, 520, 180, "c", frame=f)
    p.w("c", f"c.t:b>o{f}.x", f"k{f}.value>o{f}.y", f"o{f}.{'x+y' if op == 'add' else 'x−y'}>c.o:a", frame=f)
p.n("heat", "bool_indicator", 420, 380, "l", "Heating", dict(style="led"), panel=(20, 210, 110, 90))
p.n("temp", "num_indicator", 740, 230, "l", "Temperature", num("thermometer", 0, 40), panel=(190, 20, 110, 280))
p.n("ch", "chart", 740, 290, "l", "History", dict(history=600, auto=False, min=10, max=35), panel=(320, 20, 480, 280))
p.n("t", "metronome", 200, 400, "l", inputs={"millisecond multiple": 20}); p.stop("l", 740, 400, (20, 310, 130, 80))
p.w(None, "start.value>l.s:init")
p.w("l", "l.s:get>c.t:a", "l.s:get>lt.x", "set.value>lt.y", "lt.result>c.?", "lt.result>heat.value", "c.o:b>l.s:put", "c.o:b>temp.value", "c.o:b>ch.value"); p.save()

p = P("Arduino fast sampling and spectrum", "arduino-spectrum")
p.n("o", "arduino_open", 30, 100, label="", props=dict(port="Simulated"))
p.n("st", "arduino_stream_start", 130, 90, inputs={"pin": 2, "rate Hz": 1000})
p.n("l", "while", 260, 40, w=640, h=420, tunnels=[("b", "in", 62), ("e", "in", 100), ("r", "in", 190), ("bo", "out", 62), ("eo", "out", 100)])
p.n("rd", "arduino_stream_read", 330, 90, "l", inputs=dict(samples=2000))
p.n("fft", "sig_fft", 500, 200, "l"); p.n("xy", "bundle", 610, 200, "l", props=dict(n=2))
p.n("g", "graph", 740, 150, "l", "Signal, 2000 samples (V)", dict(auto=False, min=-0.5, max=5.5), panel=(20, 20, 560, 210))
p.n("sp", "xy_graph", 740, 205, "l", "Amplitude spectrum (V against Hz)", dict(auto=True, min=0, max=3), panel=(20, 240, 560, 230))
p.stop("l", 740, 380, (600, 20, 130, 80))
p.n("end", "arduino_stream_stop", 960, 90); p.n("cl", "arduino_close", 1070, 90)
p.w(None, "o.board>st.board", "o.error out>st.error in", "st.board>l.b:a", "st.error out>l.e:a", "st.actual Hz>l.r:a", "l.bo:b>end.board", "l.eo:b>end.error in", "end.board>cl.board", "end.error out>cl.error in")
p.w("l", "l.b:b>rd.board", "l.e:b>rd.error in", "rd.board>l.bo:a", "rd.error out>l.eo:a", "rd.volts>fft.X", "l.r:b>fft.rate Hz", "rd.volts>g.value", "fft.frequency>xy.element 0", "fft.amplitude>xy.element 1", "xy.cluster>sp.value"); p.save()

p = P("Arduino PWM and servo", "arduino-pwm-servo")
p.n("o", "arduino_open", 30, 100, props=dict(port="Simulated"))
p.n("l", "while", 150, 40, w=700, h=380, tunnels=[("b", "in", 60), ("e", "in", 110), ("bo", "out", 60), ("eo", "out", 110)])
p.n("bright", "num_control", 190, 220, "l", "LED brightness (%)", num("knob", 0, 100, 50), panel=(20, 20, 150, 170))
p.n("angle", "num_control", 340, 260, "l", "Servo angle (°)", num("slider", 0, 180, 90), panel=(190, 20, 240, 90))
p.n("pwm", "arduino_pwm", 300, 90, "l", inputs=dict(pin=9)); p.n("servo", "arduino_servo", 450, 90, "l", inputs=dict(pin=6)); p.n("a5", "arduino_analog_read", 600, 90, "l", inputs=dict(pin=5))
p.n("v", "num_indicator", 730, 230, "l", "Volts at A5", num("gauge", 0, 5), panel=(450, 20, 160, 170))
p.n("t", "wait", 480, 340, "l", inputs=dict(milliseconds=20)); p.stop("l", 690, 340, (190, 120, 130, 80))
p.n("cl", "arduino_close", 910, 100)
p.w(None, "o.board>l.b:a", "o.error out>l.e:a", "l.bo:b>cl.board", "l.eo:b>cl.error in")
p.w("l", "l.b:b>pwm.board", "l.e:b>pwm.error in", "bright.value>pwm.duty %", "pwm.board>servo.board", "pwm.error out>servo.error in", "angle.value>servo.angle °", "servo.board>a5.board", "servo.error out>a5.error in", "a5.volts>v.value", "a5.board>l.bo:a", "a5.error out>l.eo:a"); p.save()

p = P("Serial: send and read a line", "serial-line")
p.n("o", "serial_open", 40, 90, props=dict(port="Loopback", data=8, parity="none", stop=1, flow="none"), inputs={"baud rate": 9600})
p.n("cmd", "str_control", 40, 230, label="Command", props=dict(value="*IDN?"), panel=(20, 20, 260, 70)); p.n("nl", "str_const", 60, 290, props=dict(value="\n"))
p.n("cat", "str_concat", 160, 230, props=dict(n=2)); p.n("wr", "serial_write", 230, 90); p.n("rd", "serial_read_line", 380, 90); p.n("cl", "serial_close", 540, 90)
p.n("ans", "str_indicator", 540, 200, label="Answer", panel=(20, 100, 260, 70))
p.w(None, "o.port>wr.port", "o.error out>wr.error in", "cmd.value>cat.string 0", "nl.value>cat.string 1", "cat.string>wr.text", "wr.port>rd.port", "wr.error out>rd.error in", "rd.line>ans.value", "rd.port>cl.port", "rd.error out>cl.error in"); p.save()

# --- made-up measurements, the same each time
import math, random
R = random.Random(4)
def table(name, head, rows):
    os.makedirs(os.path.join(HERE, "data"), exist_ok=True)
    open(os.path.join(HERE, "data", name), "w").write(head + "\n" + "\n".join(",".join(f"{v:g}" for v in r) for r in rows) + "\n")
peak = lambda x, c, w, a: a * math.exp(-((x - c) / w) ** 2)
table("spectrum.csv", "position,counts (made-up data)", [(x / 10, round(R.gauss(m := 300 + x / 5 + peak(x / 10, 22, 2.2, 1400) + peak(x / 10, 41, 3, 2600) + peak(x / 10, 47.5, 2.4, 1500) + peak(x / 10, 78, 4, 900), m ** 0.5 * 2))) for x in range(1000)])
table("calibration.csv", "concentration mg/L,signal V (made-up data)", [(c, round(0.12 + 0.385 * c + R.gauss(0, 0.05), 3)) for c in (0, 1, 2, 3, 4, 5, 6, 8, 10)])
table("temperature.csv", "minute,temperature C (made-up data)", [(m, round(21 + 1.8 * math.sin(m / 1440 * 2 * math.pi - 2) + R.gauss(0, 0.35), 2)) for m in range(0, 2880, 2)])
path = lambda file: dict(style="path", value=file)
xy = lambda **k: dict(dict(auto=True, min=0, max=10), **k)

p = P("Data: smooth a spectrum and find its peaks", "data-peaks")
p.n("file", "str_control", 30, 90, label="Data file", props=path("example:spectrum.csv"), panel=(20, 20, 420, 58))
p.n("rd", "file_table", 130, 80); p.n("cx", "table_column", 230, 60, inputs=dict(column=0)); p.n("cy", "table_column", 230, 130, inputs=dict(column=1))
p.n("l", "while", 340, 30, w=760, h=520, tunnels=[("x", "in", 45), ("y", "in", 115)])
p.n("wd", "num_control", 380, 210, "l", "Smoothing", num("slider", 1, 61, 21, "i32"), panel=(20, 90, 200, 80))
p.n("th", "num_control", 380, 310, "l", "Peak threshold", num("slider", 0, 3000, 900), panel=(240, 90, 200, 80))
p.n("sm", "sig_smooth", 480, 160, "l"); p.n("pk", "sig_peaks", 590, 280, "l", inputs=dict(width=25))
p.n("f", "for", 690, 340, "l", w=170, h=120, tunnels=[("k", "in", 80, 1), ("x", "in", 40), ("o", "out", 50, 1)])
p.n("ix", "array_index", 755, 380, "f")
p.n("b0", "bundle", 700, 60, "l", props=dict(n=2)); p.n("b1", "bundle", 700, 130, "l", props=dict(n=2)); p.n("b2", "bundle", 900, 280, "l", props=dict(n=2))
p.n("arr", "array_build", 910, 110, "l", props=dict(n=3))
p.n("g", "xy_graph", 1010, 110, "l", "Spectrum", xy(names="Measured, Smoothed, Peaks", looks="line, line, points", xlabel="Position", ylabel="Counts"), panel=(20, 180, 640, 360))
p.n("list", "array_indicator", 1010, 390, "l", "Peak positions", panel=(680, 180, 130, 200)); p.n("t", "wait", 420, 470, "l", inputs=dict(milliseconds=50)); p.stop("l", 960, 480, (460, 90, 130, 80))
p.w(None, "file.value>rd.path", "rd.rows>cx.table", "rd.rows>cy.table", "cx.values>l.x:a", "cy.values>l.y:a")
p.w("l", "l.y:b>sm.X", "wd.value>sm.width", "sm.smoothed>pk.X", "th.value>pk.threshold", "pk.indices>f.k:a", "l.x:b>f.x:a", "l.x:b>b0.element 0", "l.y:b>b0.element 1", "l.x:b>b1.element 0", "sm.smoothed>b1.element 1", "f.o:b>b2.element 0", "pk.heights>b2.element 1", "f.o:b>list.value", "b0.cluster>arr.element 0", "b1.cluster>arr.element 1", "b2.cluster>arr.element 2", "arr.array>g.value")
p.w("f", "f.x:b>ix.array", "f.k:b>ix.index", "ix.element>f.o:a"); p.save()

p = P("Data: calibration line", "data-calibration")
p.n("file", "str_control", 30, 110, label="Data file", props=path("example:calibration.csv"), panel=(20, 20, 420, 58))
p.n("rd", "file_table", 130, 100); p.n("cx", "table_column", 230, 70, inputs=dict(column=0)); p.n("cy", "table_column", 230, 150, inputs=dict(column=1))
p.n("fit", "sig_fit", 350, 200); p.n("b0", "bundle", 470, 60, props=dict(n=2)); p.n("b1", "bundle", 470, 130, props=dict(n=2)); p.n("arr", "array_build", 570, 90, props=dict(n=2))
p.n("g", "xy_graph", 680, 90, label="Calibration", props=xy(names="Measured, Fit", looks="points, line", xlabel="Concentration (mg/L)", ylabel="Signal (V)"), panel=(20, 90, 560, 340))
p.n("m", "num_indicator", 470, 220, label="Slope (V per mg/L)", props=num(), panel=(600, 90, 160, 64)); p.n("c", "num_indicator", 470, 280, label="Intercept (V)", props=num(), panel=(600, 165, 160, 64))
p.n("u", "num_control", 350, 340, label="Unknown sample (V)", props=num(value=2.5), panel=(600, 260, 160, 64)); p.n("sub", "sub", 470, 330); p.n("div", "div", 570, 330)
p.n("res", "num_indicator", 680, 330, label="Its concentration (mg/L)", props=num(), panel=(600, 335, 160, 64))
p.w(None, "file.value>rd.path", "rd.rows>cx.table", "rd.rows>cy.table", "cx.values>fit.X", "cy.values>fit.Y", "cx.values>b0.element 0", "cy.values>b0.element 1", "cx.values>b1.element 0", "fit.fit>b1.element 1", "b0.cluster>arr.element 0", "b1.cluster>arr.element 1", "arr.array>g.value", "fit.slope>m.value", "fit.intercept>c.value", "u.value>sub.x", "fit.intercept>sub.y", "sub.x−y>div.x", "fit.slope>div.y", "div.x÷y>res.value"); p.save()

p = P("Data: statistics and histogram", "data-statistics")
p.n("file", "str_control", 30, 110, label="Data file", props=path("example:temperature.csv"), panel=(20, 20, 420, 58))
p.n("rd", "file_table", 130, 100); p.n("cx", "table_column", 230, 60, inputs=dict(column=0)); p.n("cy", "table_column", 230, 150, inputs=dict(column=1))
p.n("sm", "sig_smooth", 350, 130, inputs=dict(width=61)); p.n("b0", "bundle", 460, 40, props=dict(n=2)); p.n("b1", "bundle", 460, 110, props=dict(n=2)); p.n("arr", "array_build", 560, 70, props=dict(n=2))
p.n("g", "xy_graph", 670, 70, label="Temperature", props=xy(names="Measured, Two-hour mean", xlabel="Minute", ylabel="°C"), panel=(20, 90, 620, 240))
p.n("bins", "num_control", 230, 330, label="Bins", props=num("slider", 5, 80, 30, "i32"), panel=(460, 10, 180, 74)); p.n("h", "sig_hist", 350, 310); p.n("b2", "bundle", 460, 310, props=dict(n=2))
p.n("hg", "xy_graph", 670, 310, label="Histogram", props=xy(looks="bars", xlabel="°C", ylabel="Readings"), panel=(20, 340, 620, 220)); p.n("st", "sig_stats", 460, 200)
for k, (o, t) in enumerate((("mean", "Mean (°C)"), ("std dev", "Standard deviation"), ("median", "Median (°C)"))): p.n(f"s{k}", "num_indicator", 670, 150 + 48 * k, label=t, props=num(), panel=(660, 90 + 75 * k, 150, 64)); p.w(None, f"st.{o}>s{k}.value")
p.w(None, "file.value>rd.path", "rd.rows>cx.table", "rd.rows>cy.table", "cy.values>sm.X", "cx.values>b0.element 0", "cy.values>b0.element 1", "cx.values>b1.element 0", "sm.smoothed>b1.element 1", "b0.cluster>arr.element 0", "b1.cluster>arr.element 1", "arr.array>g.value", "cy.values>h.X", "bins.value>h.bins", "h.centres>b2.element 0", "h.counts>b2.element 1", "b2.cluster>hg.value", "cy.values>st.X"); p.save()

p = P("Data: filter a noisy signal, live", "data-filter")
p.n("l", "while", 30, 30, w=860, h=480)
p.n("f1", "num_control", 60, 80, "l", "Signal (Hz)", num("knob", 1, 100, 12), panel=(20, 20, 150, 160)); p.n("na", "num_control", 60, 170, "l", "Noise", num("knob", 0, 3, 1), panel=(20, 190, 150, 160)); p.n("fc", "num_control", 60, 330, "l", "Low-pass cutoff (Hz)", num("knob", 2, 400, 40), panel=(20, 360, 150, 160))
p.n("s", "sig_sine", 190, 70, "l", inputs=dict(samples=1000)); p.n("nz", "sig_noise", 190, 170, "l", inputs=dict(samples=1000)); p.n("add", "add", 320, 120, "l"); p.n("lp", "sig_low", 430, 200, "l")
p.n("arr", "array_build", 560, 110, "l", props=dict(n=2)); p.n("g", "graph", 740, 110, "l", "Signal over 1 s", xy(auto=False, min=-4, max=4, names="Noisy, Filtered", xlabel="Milliseconds"), panel=(190, 20, 600, 250))
p.n("fft", "sig_fft", 560, 280, "l"); p.n("b", "bundle", 650, 280, "l", props=dict(n=2)); p.n("sp", "xy_graph", 740, 280, "l", "Spectrum of the filtered signal", xy(auto=False, min=0, max=1.2, xlabel="Hz", ylabel="Amplitude"), panel=(190, 280, 600, 240))
p.n("t", "metronome", 200, 440, "l", inputs={"millisecond multiple": 40}); p.stop("l", 740, 440, (190, 530, 130, 80))
p.w("l", "f1.value>s.frequency Hz", "na.value>nz.amplitude", "s.signal>add.x", "nz.noise>add.y", "add.x+y>lp.X", "fc.value>lp.cutoff Hz", "add.x+y>arr.element 0", "lp.filtered>arr.element 1", "arr.array>g.value", "lp.filtered>fft.X", "fft.frequency>b.element 0", "fft.amplitude>b.element 1", "b.cluster>sp.value"); p.save()

p = P("Data: log Arduino readings to a CSV file", "data-log")
p.n("file", "str_control", 40, 260, label="Save to", props=path("~/VIcraft-log.csv"), panel=(20, 20, 420, 58)); p.n("o", "arduino_open", 40, 100, props=dict(port="Simulated"))
p.n("l", "while", 170, 40, w=600, h=380, tunnels=[("b", "in", 60), ("e", "in", 110), ("p", "in", 225), ("bo", "out", 60), ("eo", "out", 110)])
p.n("a", "arduino_analog_read", 240, 90, "l", inputs=dict(pin=0)); p.n("ms", "num_const", 240, 330, "l", props=dbl(0.2)); p.n("mul", "mul", 330, 280, "l"); p.n("row", "array_build", 420, 260, "l", props=dict(n=2))
p.n("w", "file_row", 520, 240, "l", inputs=dict(header="seconds,volts")); p.n("ch", "chart", 660, 60, "l", "Volts at A0", dict(history=300, auto=False, min=0, max=5, xlabel="Reading", ylabel="V"), panel=(20, 90, 620, 280)); p.n("m", "merge_errors", 640, 180, "l", props=dict(n=2))
p.n("t", "metronome", 400, 370, "l", inputs={"millisecond multiple": 200}); p.stop("l", 660, 350, (460, 10, 130, 74)); p.n("cl", "arduino_close", 830, 100)
p.w(None, "o.board>l.b:a", "o.error out>l.e:a", "file.value>l.p:a", "l.bo:b>cl.board", "l.eo:b>cl.error in")
p.w("l", "l.b:b>a.board", "l.e:b>a.error in", "a.board>l.bo:a", "a.volts>ch.value", "l.i>mul.x", "ms.value>mul.y", "mul.x×y>row.element 0", "a.volts>row.element 1", "row.array>w.row", "l.p:b>w.path", "a.error out>m.error 1", "w.error out>m.error 2", "m.error out>l.eo:a"); p.save()

p = P("Arduino: ultrasonic distance meter", "arduino-distance")
p.n("o", "arduino_open", 30, 100, props=dict(port="Simulated"))
p.n("l", "while", 150, 40, w=600, h=380, tunnels=[("b", "in", 60), ("e", "in", 110), ("bo", "out", 60), ("eo", "out", 110)])
p.n("d", "arduino_distance", 230, 90, "l", inputs={"trigger pin": 7, "echo pin": 8})
p.n("g", "num_indicator", 630, 170, "l", "Distance (cm)", num("gauge", 0, 60), panel=(20, 20, 170, 180)); p.n("ch", "chart", 630, 230, "l", "History", dict(history=300, auto=False, min=0, max=60, ylabel="cm"), panel=(210, 20, 480, 280))
p.n("near", "num_control", 230, 290, "l", "Alarm below (cm)", num("slider", 0, 60, 20), panel=(20, 220, 170, 80)); p.n("lt", "lt", 420, 270, "l"); p.n("al", "bool_indicator", 630, 290, "l", "Too close", dict(style="led"), panel=(20, 310, 110, 90))
p.n("t", "wait", 330, 360, "l", inputs=dict(milliseconds=60)); p.stop("l", 580, 360, (210, 320, 130, 80)); p.n("cl", "arduino_close", 810, 100)
p.w(None, "o.board>l.b:a", "o.error out>l.e:a", "l.bo:b>cl.board", "l.eo:b>cl.error in")
p.w("l", "l.b:b>d.board", "l.e:b>d.error in", "d.board>l.bo:a", "d.error out>l.eo:a", "d.cm (NaN: none)>g.value", "d.cm (NaN: none)>ch.value", "d.cm (NaN: none)>lt.x", "near.value>lt.y", "lt.result>al.value"); p.save()

p = P("Arduino: I²C temperature sensor (TMP102)", "arduino-i2c")
p.n("o", "arduino_open", 30, 100, props=dict(port="Simulated")); p.n("f", "arduino_i2c_scan", 130, 90); p.n("fa", "array_indicator", 130, 210, label="Devices found", panel=(20, 20, 130, 110))
p.n("l", "while", 250, 40, w=700, h=380, tunnels=[("b", "in", 60), ("e", "in", 110), ("bo", "out", 60), ("eo", "out", 110)])
p.n("r", "arduino_i2c_read", 330, 85, "l", inputs=dict(address=72, register=0, bytes=2)); p.n("i0", "array_index", 470, 180, "l", inputs=dict(index=0)); p.n("i1", "array_index", 470, 260, "l", inputs=dict(index=1))
p.n("k", "num_const", 470, 330, "l", props=dbl(256)); p.n("div", "div", 570, 280, "l"); p.n("add", "add", 660, 200, "l")
p.n("t", "num_indicator", 830, 180, "l", "Temperature (°C)", num("thermometer", 0, 40), panel=(20, 150, 130, 250)); p.n("ch", "chart", 830, 240, "l", "History", dict(history=300, auto=False, min=18, max=26, ylabel="°C"), panel=(170, 20, 520, 300))
p.n("w", "wait", 330, 360, "l", inputs=dict(milliseconds=100)); p.stop("l", 800, 360, (170, 330, 130, 74)); p.n("cl", "arduino_close", 1010, 100)
p.w(None, "o.board>f.board", "o.error out>f.error in", "f.addresses>fa.value", "f.board>l.b:a", "f.error out>l.e:a", "l.bo:b>cl.board", "l.eo:b>cl.error in")
p.w("l", "l.b:b>r.board", "l.e:b>r.error in", "r.board>l.bo:a", "r.error out>l.eo:a", "r.data>i0.array", "r.data>i1.array", "i1.element>div.x", "k.value>div.y", "i0.element>add.x", "div.x÷y>add.y", "add.x+y>t.value", "add.x+y>ch.value"); p.save()

p = P("Sequence: blink, wait, then report", "sequence-blink")
p.n("o", "arduino_open", 30, 130, props=dict(port="Simulated"))
p.n("s", "sequence", 150, 50, w=420, h=250, props=dict(frames=["0", "1", "2"]), show=0, tunnels=[("b", "shift", 80), ("e", "shift", 130), ("m", "out", 200)])
for f, (on, ms) in enumerate(((True, 500), (False, 500))):
    p.n(f"c{f}", "bool_const", 210, 230, "s", props=dict(value=on), frame=f); p.n(f"d{f}", "arduino_digital_write", 330, 120, "s", inputs=dict(pin=13), frame=f); p.n(f"t{f}", "wait", 470, 230, "s", inputs=dict(milliseconds=ms), frame=f)
    p.w("s", "s.b:get>d%d.board" % f, "s.e:get>d%d.error in" % f, f"c{f}.value>d{f}.level", f"d{f}.board>s.b:put", f"d{f}.error out>s.e:put", frame=f)
p.n("txt", "str_const", 330, 240, "s", props=dict(value="The LED on pin 13 went on and off."), frame=2); p.w("s", "txt.value>s.m:a", frame=2)
p.n("cl", "arduino_close", 640, 130); p.n("msg", "str_indicator", 640, 240, label="Report", panel=(20, 20, 300, 70))
p.w(None, "o.board>s.b:init", "o.error out>s.e:init", "s.b:out>cl.board", "s.e:out>cl.error in", "s.m:b>msg.value"); p.save()

# A block of one's own, used three times.
t = P("Volts to °C", "")
t.n("volts", "num_control", 40, 60, label="Volts", props=num(), panel=(20, 20, 130, 64)); t.n("off", "num_control", 40, 130, label="Offset (V)", props=num(value=0.5), panel=(20, 100, 130, 64)); t.n("per", "num_control", 40, 200, label="V per °C", props=num(value=0.05), panel=(20, 180, 130, 64))
t.n("sub", "sub", 160, 80); t.n("div", "div", 260, 110); t.n("c", "num_indicator", 370, 114, label="°C", props=num(), panel=(190, 20, 130, 64))
t.w(None, "volts.value>sub.x", "off.value>sub.y", "sub.x−y>div.x", "per.value>div.y", "div.x÷y>c.value")
m = P("Mean and spread", "")
m.n("in", "wire_in", 40, 80, label="Readings", props=dict(type="[dbl]")); m.n("st", "sig_stats", 160, 70)
m.n("mean", "num_indicator", 290, 60, label="Mean", props=num(), panel=(20, 20, 130, 64)); m.n("sd", "num_indicator", 290, 120, label="Spread", props=num(), panel=(20, 100, 130, 64))
m.w(None, "in.value>st.X", "st.mean>mean.value", "st.std dev>sd.value")
p = P("Basics: sub-VIs, blocks of your own", "sub-vis")
p.subs = dict(temp=t.part(), mean=m.part())
for k, (v, name) in enumerate(((1.5, "Sensor A (V)"), (1.7, "Sensor B (V)"), (2.1, "Sensor C (V)"))):
    p.n(f"v{k}", "num_control", 40, 60 + 90 * k, label=name, props=num("slider", 0, 5, v), panel=(20, 20 + 90 * k, 190, 80)); p.n(f"t{k}", "subvi", 190, 45 + 90 * k, props=dict(sub="temp"))
    p.n(f"o{k}", "num_indicator", 470, 60 + 90 * k, label=f"{name[:8]} (°C)", props=num(), panel=(240, 20 + 90 * k, 150, 64)); p.w(None, f"v{k}.value>t{k}.volts", f"t{k}.c>o{k}.value", f"t{k}.c>a.element {k}")
p.n("a", "array_build", 330, 320, props=dict(n=3)); p.n("s", "subvi", 430, 320, props=dict(sub="mean"))
p.n("m", "num_indicator", 620, 315, label="Mean (°C)", props=num(), panel=(420, 20, 150, 64)); p.n("d", "num_indicator", 620, 365, label="Spread (°C)", props=num(), panel=(420, 110, 150, 64))
p.w(None, "a.array>s.in", "s.mean>m.value", "s.sd>d.value"); p.save()

p = P("Data: type in points and fit a line", "data-typed")
arr = lambda *v: dict(type="[dbl]", value=list(v))
p.n("x", "array_control", 40, 60, label="X", props=arr(0, 1, 2, 3, 4, 5), panel=(20, 20, 120, 300)); p.n("y", "array_control", 40, 150, label="Y", props=arr(0.4, 2.3, 4.1, 5.7, 8.4, 9.9), panel=(150, 20, 120, 300))
p.n("fit", "sig_fit", 170, 180); p.n("b0", "bundle", 300, 60, props=dict(n=2)); p.n("b1", "bundle", 300, 130, props=dict(n=2)); p.n("arr", "array_build", 400, 90, props=dict(n=2))
p.n("g", "xy_graph", 510, 96, label="Points and line", props=dict(history=1024, auto=True, min=0, max=10, names="Points, Fit", looks="points, line", xlabel="X", ylabel="Y"), panel=(290, 20, 460, 300))
p.n("s", "num_indicator", 400, 190, label="Slope", props=num(), panel=(20, 330, 120, 64)); p.n("i", "num_indicator", 400, 240, label="Intercept", props=num(), panel=(150, 330, 120, 64))
p.w(None, "x.value>fit.X", "y.value>fit.Y", "x.value>b0.element 0", "y.value>b0.element 1", "x.value>b1.element 0", "fit.fit>b1.element 1", "b0.cluster>arr.element 0", "b1.cluster>arr.element 1", "arr.array>g.value", "fit.slope>s.value", "fit.intercept>i.value"); p.save()

p = P("Basics: event structure, controls that do things", "event-structure")
p.n("zero", "num_const", 40, 98, props=i32(0))
p.n("l", "while", 130, 40, w=760, h=480, tunnels=[("s", "shift", 70)])
p.n("e", "event", 210, 90, "l", w=520, h=300, props=dict(frames=["change:amp,change:freq", "change:add", "timeout", "change:stop"]), inputs=dict(timeout=1000), show=0, tunnels=[("c", "in", 60), ("n", "out", 60), ("q", "out", 250)])
p.N[-1]["tunnels"][2]["default"] = True
sl = lambda lo, hi, v, style: num(style, lo, hi, v)
p.n("amp", "num_control", 310, 190, "e", "Amplitude", sl(0, 5, 2, "knob"), panel=(20, 20, 140, 160)); p.n("freq", "num_control", 310, 240, "e", "Frequency (Hz)", sl(1, 20, 3, "slider"), panel=(170, 20, 210, 80))
p.n("sin", "sig_sine", 430, 190, "e", inputs={"samples": 500, "rate Hz": 500}); p.n("g", "graph", 560, 210, "e", "Drawn only when a control changes", dict(auto=False, min=-5, max=5), panel=(20, 200, 620, 260))
p.n("i0", "inc", 430, 130, "e")
p.w("e", "e.c:b>i0.x", "i0.x+1>e.n:a", "amp.value>sin.amplitude", "freq.value>sin.frequency Hz", "sin.signal>g.value")
p.n("add", "bool_control", 330, 200, "e", "Add ten", dict(style="button", action="latch", value=False, text="+10"), panel=(400, 20, 110, 70), frame=1); p.n("ten", "num_const", 380, 260, "e", props=i32(10), frame=1); p.n("a1", "add", 480, 140, "e", frame=1); p.n("led", "bool_indicator", 480, 200, "e", "Button pressed", dict(style="led"), panel=(400, 100, 110, 90), frame=1)
p.w("e", "e.c:b>a1.x", "ten.value>a1.y", "a1.x+y>e.n:a", "add.value>led.value", frame=1)
p.n("time", "num_indicator", 480, 200, "e", "Quiet since (s)", num(), panel=(170, 110, 130, 64), frame=2)
p.w("e", "e.c:b>e.n:a", "e.time>time.value", frame=2)
p.n("stop", "bool_control", 480, 330, "e", "Stop", dict(style="stop", action="latch", value=False), panel=(530, 20, 110, 70), frame=3); p.w("e", "e.c:b>e.n:a", "stop.value>e.q:a", frame=3)
p.n("count", "num_indicator", 790, 200, "l", "Events", num(), panel=(530, 110, 110, 64))
p.w(None, "zero.value>l.s:init"); p.w("l", "l.s:get>e.c:a", "e.n:b>l.s:put", "e.n:b>count.value", "e.q:b>l.stop"); p.save()

# Every kind of event.
def loop(name, file, frames, shifts, w=700, h=420, timeout=-1):
    """A While Loop round an event structure; each shift register goes through it."""
    p = P(name, file)
    p.n("l", "while", 150, 40, w=w, h=h, tunnels=[(s, "shift", 60 + 40 * k) for k, s in enumerate(shifts)])
    p.n("e", "event", 230, 80, "l", w=w - 200, h=h - 110, props=dict(frames=frames), inputs=dict(timeout=timeout), show=0, tunnels=[(s + "i", "in", 60 + 40 * k) for k, s in enumerate(shifts)] + [(s + "o", "out", 60 + 40 * k) for k, s in enumerate(shifts)] + [("q", "out", h - 150)])
    p.N[-1]["tunnels"][-1]["default"] = True
    p.w("l", *(f"l.{s}:get>e.{s}i:a" for s in shifts), *(f"e.{s}o:b>l.{s}:put" for s in shifts), "e.q:b>l.stop")
    return p
def through(p, frame, *shifts): p.w("e", *(f"e.{s}i:b>e.{s}o:a" for s in shifts), frame=frame)
def stopping(p, frame, panel, *shifts):
    p.n("stop", "bool_control", 380, 300, "e", "Stop", dict(style="stop", action="latch", value=False), panel=panel, frame=frame); p.w("e", "stop.value>e.q:a", frame=frame); through(p, frame, *shifts)

p = loop("Events: draw with the mouse", "events-draw", ["mouse_move:*", "mouse_down:*", "mouse_up:*", "change:clear", "change:stop"], ["d", "x", "y"], 760, 440)
p.n("nx", "array_const", 40, 90, props=dict(type="[dbl]", value=[])); p.n("ny", "array_const", 40, 135, props=dict(type="[dbl]", value=[])); p.n("no", "bool_const", 40, 180, props=dict(value=False)); p.w(None, "nx.value>l.x:init", "ny.value>l.y:init", "no.value>l.d:init")
p.n("c", "case", 330, 110, "e", w=240, h=190, props=dict(frames=["True", "False"]), show=0, tunnels=[("x", "in", 30), ("y", "in", 60), ("mx", "in", 130), ("my", "in", 160), ("xo", "out", 40), ("yo", "out", 80)])
p.n("ax", "array_append", 440, 130, "c"); p.n("neg", "neg", 380, 250, "c"); p.n("ay", "array_append", 440, 210, "c")
p.w("e", "e.di:b>c.?", "e.xi:b>c.x:a", "e.yi:b>c.y:a", "e.x:0>c.mx:a", "e.y:0>c.my:a", "c.xo:b>e.xo:a", "c.yo:b>e.yo:a", "e.di:b>e.do:a")
p.w("c", "c.x:b>ax.array", "c.mx:b>ax.element", "c.y:b>ay.array", "c.my:b>neg.x", "neg.−x>ay.element", "ax.array>c.xo:a", "ay.array>c.yo:a"); p.w("c", "c.x:b>c.xo:a", "c.y:b>c.yo:a", frame=1)
p.n("m1", "num_const", 310, 260, "e", props=dbl(-1), frame=1); p.n("gap", "sqrt", 390, 252, "e", frame=1); p.n("bx", "array_append", 500, 120, "e", frame=1); p.n("by", "array_append", 500, 200, "e", frame=1); p.n("yes", "bool_const", 500, 280, "e", props=dict(value=True), frame=1)
p.w("e", "m1.value>gap.x", "e.xi:b>bx.array", "gap.√x>bx.element", "e.yi:b>by.array", "gap.√x>by.element", "bx.array>e.xo:a", "by.array>e.yo:a", "yes.value>e.do:a", frame=1)
p.n("up", "bool_const", 500, 280, "e", props=dict(value=False), frame=2); p.w("e", "up.value>e.do:a", frame=2); through(p, 2, "x", "y")
p.n("clear", "bool_control", 330, 280, "e", "Clear", dict(style="button", action="latch", value=False, text="Clear"), panel=(20, 20, 110, 70), frame=3); p.n("nil", "array_const", 450, 140, "e", props=dict(type="[dbl]", value=[]), frame=3); p.w("e", "nil.value>e.xo:a", "nil.value>e.yo:a", frame=3); through(p, 3, "d")
stopping(p, 4, (140, 20, 110, 70), "x", "y", "d")
p.n("b", "bundle", 800, 200, "l", props=dict(n=2)); p.n("g", "xy_graph", 860, 200, "l", "Hold the button down and draw anywhere on this panel", dict(auto=False, min=-500, max=0, xauto=False, xmin=0, xmax=660), panel=(20, 110, 640, 420))
p.N[0]["w"] = 960; p.w("l", "e.xo:b>b.element 0", "e.yo:b>b.element 1", "b.cluster>g.value"); p.save()

p = loop("Events: arrow keys move a point", "events-keys", ["key_down:*,key_repeat:*", "key_up:*", "change:stop"], ["x", "y"], 900, 440)
p.n("zero", "num_const", 40, 110, props=dbl(0)); p.w(None, "zero.value>l.x:init", "zero.value>l.y:init")
for q, a, b, y in (("x", "ArrowRight", "ArrowLeft", 100), ("y", "ArrowUp", "ArrowDown", 230)):
    for k, name in enumerate((a, b)):
        p.n(f"{q}{k}", "str_const", 330, y + 46 * k, "e", props=dict(value=name)); p.n(f"{q}q{k}", "eq", 460, y + 40 * k, "e"); p.n(f"{q}n{k}", "bool_to_num", 530, y + 40 * k, "e"); p.w("e", f"{q}{k}.value>{q}q{k}.x", f"e.key:0>{q}q{k}.y", f"{q}q{k}.result>{q}n{k}.x")
    p.n(f"{q}d", "sub", 610, y + 20, "e"); p.n(f"{q}a", "add", 690, y, "e"); p.w("e", f"{q}n0.0, 1>{q}d.x", f"{q}n1.0, 1>{q}d.y", f"e.{q}i:b>{q}a.x", f"{q}d.x−y>{q}a.y", f"{q}a.x+y>e.{q}o:a")
p.n("key", "str_indicator", 780, 330, "e", "Key", dict(style="line"), panel=(20, 20, 170, 58)); p.n("code", "num_indicator", 780, 290, "e", "Its number", dict(num(), rep="i32"), panel=(200, 20, 120, 64)); p.w("e", "e.key:0>key.value", "e.code:0>code.value")
p.n("last", "str_indicator", 450, 200, "e", "Let go of", dict(style="line"), panel=(330, 20, 150, 58), frame=1); p.w("e", "e.key:1>last.value", frame=1); through(p, 1, "x", "y")
stopping(p, 2, (490, 14, 110, 70), "x", "y")
p.n("bx", "array_build", 960, 120, "l", props=dict(n=1)); p.n("by", "array_build", 960, 190, "l", props=dict(n=1)); p.n("b", "bundle", 1010, 150, "l", props=dict(n=2)); p.n("g", "xy_graph", 1060, 160, "l", "Press the arrow keys", dict(auto=False, min=-10, max=10, xauto=False, xmin=-10, xmax=10, look="points", marker=9), panel=(20, 100, 580, 380))
p.N[0]["w"] = 1020; p.w("l", "e.xo:b>bx.element 0", "e.yo:b>by.element 0", "bx.array>b.element 0", "by.array>b.element 1", "b.cluster>g.value"); p.save()

p = loop("Events: hover, wheel and double click", "events-hover", ["mouse_enter:lamp", "mouse_leave:lamp", "mouse_wheel:tank", "double_click:tank", "resize:*", "change:stop"], ["v"], 700, 420)
p.n("five", "num_const", 40, 90, props=dbl(5)); p.w(None, "five.value>l.v:init")
p.n("t", "bool_const", 400, 160, "e", props=dict(value=True)); p.n("lamp", "bool_indicator", 850, 400, "l", "Point at me", dict(style="led"), panel=(20, 20, 130, 110))
p.w("e", "t.value>e.h:a"); through(p, 0, "v")
p.n("f", "bool_const", 400, 160, "e", props=dict(value=False), frame=1); p.w("e", "f.value>e.h:a", frame=1); through(p, 1, "v")
p.n("k", "num_const", 330, 250, "e", props=dbl(-0.01), frame=2); p.n("m", "mul", 420, 230, "e", frame=2); p.n("a", "add", 500, 150, "e", frame=2); p.n("ten", "num_const", 480, 100, "e", props=dbl(10), frame=2); p.n("nul", "num_const", 480, 270, "e", props=dbl(0), frame=2); p.n("r", "in_range", 590, 140, "e", frame=2)
p.w("e", "e.wheel:2>m.x", "k.value>m.y", "e.vi:b>a.x", "m.x×y>a.y", "a.x+y>r.x", "ten.value>r.upper", "nul.value>r.lower", "r.coerced>e.vo:a", frame=2)
p.n("back", "num_const", 450, 150, "e", props=dbl(5), frame=3); p.w("e", "back.value>e.vo:a", frame=3)
p.n("wd", "num_indicator", 450, 200, "e", "Panel width", dict(num(), rep="i32"), panel=(320, 60, 140, 64), frame=4); p.n("ht", "num_indicator", 450, 260, "e", "Panel height", dict(num(), rep="i32"), panel=(320, 134, 140, 64), frame=4); p.w("e", "e.width:4>wd.value", "e.height:4>ht.value", frame=4); through(p, 4, "v")
stopping(p, 5, (330, 220, 110, 70), "v")
p.N[1]["tunnels"].append(dict(id="h", kind="out", y=150, index=False, default=True))
p.n("tank", "num_indicator", 850, 110, "l", "Wheel, double-click", num("tank", 0, 10), panel=(170, 20, 130, 300)); p.N[0]["w"] = 820; p.w("l", "e.vo:b>tank.value", "e.h:b>lamp.value"); p.save()

p = loop("Events: one loop tells another", "events-user", ["user:New value", "change:stop"], ["n"], 760, 330)
p.n("zero", "num_const", 40, 90, props=i32(0)); p.w(None, "zero.value>l.n:init")
p.n("inc", "inc", 420, 130, "e"); p.n("ch", "chart", 600, 200, "e", "What came", dict(auto=False, min=0, max=1, history=100), panel=(20, 90, 520, 260)); p.n("who", "str_indicator", 600, 270, "e", "Text sent along", dict(style="line"), panel=(20, 14, 200, 58)); p.w("e", "e.ni:b>inc.x", "inc.x+1>e.no:a", "e.value:0>ch.value", "e.text:0>who.value")
stopping(p, 1, (430, 10, 110, 70), "n"); p.n("cnt", "num_indicator", 820, 100, "l", "Events", dict(num(), rep="i32"), panel=(240, 14, 120, 64)); p.w("l", "e.no:b>cnt.value")
p.n("l2", "while", 150, 420, w=560, h=230, tunnels=[]); p.n("rnd", "random", 230, 480, "l2"); p.n("tx", "str_const", 210, 540, "l2", props=dict(value="from the other loop")); p.n("snd", "event_send", 420, 490, "l2", inputs=dict(name="New value")); p.n("w", "wait", 420, 580, "l2", inputs=dict(milliseconds=300)); p.w("l2", "rnd.number>snd.value", "tx.value>snd.text")
p.n("off", "bool_control", 560, 580, "l2", "Stop sending", dict(style="stop", action="latch", value=False, text="Stop sending"), panel=(550, 10, 140, 70)); p.w("l2", "off.value>l2.stop"); p.save()

p = loop("Events: see every one of them", "events-all", ["mouse_down:*", "mouse_up:*", "double_click:*", "mouse_wheel:*", "key_down:*", "key_up:*", "focus:text", "blur:text", "activate:*", "deactivate:*", "change:text", "change:stop"], ["t"], 860, 420)
p.n("none", "str_const", 30, 90, props=dict(value="")); p.w(None, "none.value>l.t:init"); p.n("text", "str_control", 870, 330, "l", "Click here and type", dict(style="line", value=""), panel=(20, 14, 260, 58))
for k, name in enumerate(["Mouse Down", "Mouse Up", "Double Click", "Mouse Wheel", "Key Down", "Key Up", "Key Focus Enter", "Key Focus Leave", "Panel Activation", "Panel Deactivation", "Value Change"]):
    f = dict(frame=k); p.n(f"s{k}", "str_const", 330, 120, "e", props=dict(value=name + "  "), **f); more = []
    if k < 4:
        p.n(f"nx{k}", "num_to_str", 400, 170, "e", inputs=dict(precision=0), **f); p.n(f"ny{k}", "num_to_str", 400, 240, "e", inputs=dict(precision=0), **f); p.n(f"c{k}", "str_const", 330, 210, "e", props=dict(value=", "), **f); p.w("e", f"e.x:{k}>nx{k}.number", f"e.y:{k}>ny{k}.number", frame=k); more = [f"nx{k}.string", f"c{k}.value", f"ny{k}.string"]
    elif k < 6: more = [f"e.key:{k}"]
    elif k == 10: more = [f"e.new:{k}"]
    p.n(f"nl{k}", "str_const", 470, 300, "e", props=dict(value="\n"), **f); every = [f"s{k}.value", *more, f"nl{k}.value", "e.ti:b"]
    p.n(f"j{k}", "str_concat", 580, 150, "e", props=dict(n=len(every)), **f); p.w("e", *(f"{a}>j{k}.string {m}" for m, a in enumerate(every)), f"j{k}.string>e.to:a", frame=k)
stopping(p, 11, (300, 10, 110, 70), "t"); p.n("cut", "str_subset", 860, 110, "l", inputs=dict(length=3000)); p.n("log", "str_indicator", 940, 110, "l", "Newest first", dict(style="code"), panel=(20, 90, 390, 380)); p.N[0]["w"] = 900; p.w("l", "e.to:b>cut.string", "cut.substring>log.value"); p.save()

nums = lambda *v: dict(type="[dbl]", value=list(v))
def pair(p, id, x, y, *of):
    """Arrays bundled for an XY graph."""
    p.n(id, "bundle", x, y, props=dict(n=len(of))); p.w(None, *(f"{a}>{id}.element {k}" for k, a in enumerate(of)))
p = P("Plots: lines, areas, bars, error bars, polar", "plots-curves")
p.n("sin", "sig_sine", 40, 60, inputs={"samples": 80, "frequency Hz": 30}); p.n("sin2", "sig_sine", 40, 190, inputs={"samples": 80, "frequency Hz": 30, "amplitude": 0.5, "phase °": 60})
p.n("two", "array_build", 230, 100, props=dict(n=2)); p.w(None, "sin.signal>two.element 0", "sin2.signal>two.element 1")
for k, (look, name) in enumerate((("area", "Area"), ("stairs", "Stairs"), ("stem", "Stems"))):
    p.n(f"g{k}", "graph", 340, 60 + 60 * k, label=name, props=dict(auto=True, look=look, names="First, Second"), panel=(20 + 340 * k, 20, 330, 220))
    p.w(None, ("two.array" if k < 2 else "sin.signal") + f">g{k}.value")
p.n("x", "array_const", 40, 330, props=nums(1, 2, 3, 4, 5, 6)); p.n("y", "array_const", 40, 385, props=nums(2.1, 3.9, 6.2, 7.8, 9.7, 12.4)); p.n("e", "array_const", 40, 440, props=nums(0.4, 0.6, 0.5, 0.9, 0.7, 1.1)); p.n("y2", "array_const", 40, 495, props=nums(3, 3.4, 5.1, 6, 8.2, 9))
pair(p, "err", 330, 340, "x.value", "y.value", "e.value"); pair(p, "b1", 330, 430, "x.value", "y.value"); pair(p, "b2", 330, 510, "x.value", "y2.value")
p.n("both", "array_build", 440, 460, props=dict(n=2)); p.w(None, "b1.cluster>both.element 0", "b2.cluster>both.element 1")
p.n("ge", "xy_graph", 560, 350, label="Error bars", props=dict(auto=True, look="both", xlabel="Dose", ylabel="Response"), panel=(20, 250, 330, 240)); p.w(None, "err.cluster>ge.value")
p.n("gb", "xy_graph", 560, 465, label="Bars", props=dict(auto=True, look="bars", names="Before, After", xlabel="Sample"), panel=(360, 250, 330, 240)); p.w(None, "both.array>gb.value")
p.n("deg", "sig_ramp", 40, 590, inputs={"samples": 361, "start": 0, "end": 360}); p.n("r", "sig_sine", 40, 690, inputs={"samples": 361, "frequency Hz": 2, "rate Hz": 360}); p.n("ab", "abs", 180, 720); p.w(None, "r.signal>ab.x")
pair(p, "pol", 330, 620, "deg.ramp", "ab.|x|"); p.n("gp", "xy_graph", 560, 620, label="Polar", props=dict(auto=True, view="polar", look="area"), panel=(700, 250, 330, 240)); p.w(None, "pol.cluster>gp.value"); p.save()

p = P("Plots: intensity map, contours, 3D surface", "plots-maps")
p.n("n", "num_const", 40, 60, props=i32(60)); p.n("wave", "num_control", 40, 330, label="Waves", props=num("slider", 0.02, 0.3, 0.12), panel=(20, 20, 210, 80))
p.n("o", "for", 170, 40, w=560, h=360, tunnels=[("w", "in", 290), ("z", "out", 120, 1)]); p.n("f", "for", 250, 80, "o", w=400, h=280, tunnels=[("r", "in", 60), ("w", "in", 225), ("z", "out", 80, 1)])
p.n("a", "mul", 320, 280, "f"); p.n("b", "mul", 320, 200, "f"); p.n("s", "sin", 400, 280, "f"); p.n("c", "cos", 400, 200, "f"); p.n("m", "mul", 500, 220, "f")
p.w(None, "n.value>o.N", "wave.value>o.w:a"); p.w("o", "o.i>f.r:a", "o.w:b>f.w:a", "f.z:b>o.z:a"); p.n("n2", "num_const", 195, 90, "o", props=i32(80)); p.w("o", "n2.value>f.N")
p.w("f", "f.w:b>a.x", "f.i>a.y", "f.r:b>b.x", "f.w:b>b.y", "a.x×y>s.x", "b.x×y>c.x", "s.sin x>m.x", "c.cos x>m.y", "m.x×y>f.z:a")
for k, (v, name, extra) in enumerate((("heat", "Intensity map", {}), ("contour", "Contour lines", {}), ("surface", "3D surface: drag to turn it", {}), ("waterfall", "Waterfall", dict(map="blue")))):
    p.n(f"g{k}", "intensity_graph", 800, 80 + 70 * k, label=name, props=dict(auto=True, view=v, xlabel="X", ylabel="Y", **extra), panel=(20 + 430 * (k % 2), 110 + 300 * (k // 2), 420, 290)); p.w(None, f"o.z:b>g{k}.value")
p.save()

p = P("Plots: histogram, box, violin, pie, radar", "plots-statistics")
p.n("n", "num_const", 40, 60, props=i32(4)); p.n("f", "for", 130, 40, w=470, h=330, tunnels=[("o", "out", 140, 1)])
for k in range(3): p.n(f"r{k}", "sig_noise", 170, 80 + 90 * k, "f", inputs=dict(samples=400))
p.n("a", "add", 310, 110, "f"); p.n("b", "add", 380, 160, "f"); p.n("c", "add", 500, 190, "f"); p.n("i", "mul", 400, 260, "f"); p.n("ki", "num_const", 330, 320, "f", props=dbl(0.7))
p.w(None, "n.value>f.N"); p.w("f", "r0.noise>a.x", "r1.noise>a.y", "a.x+y>b.x", "r2.noise>b.y", "b.x+y>c.x", "f.i>i.x", "ki.value>i.y", "i.x×y>c.y", "c.x+y>f.o:a")
for k, (v, name) in enumerate((("box", "Box plot"), ("violin", "Violin plot"))):
    p.n(f"g{k}", "stat_graph", 700, 120 + 70 * k, label=name, props=dict(auto=True, view=v, names="Mon, Tue, Wed, Thu", ylabel="mV"), panel=(20 + 340 * k, 20, 330, 240)); p.w(None, f"f.o:b>g{k}.value")
p.n("i0", "array_index", 700, 260, inputs=dict(index=0)); p.n("h", "stat_graph", 800, 270, label="Histogram and normal curve", props=dict(auto=True, view="histogram", bins=24, normal=True, xlabel="mV", ylabel="Readings"), panel=(700, 20, 380, 240)); p.w(None, "f.o:b>i0.array", "i0.element>h.value")
p.n("v", "array_const", 40, 430, props=nums(42, 27, 18, 13)); p.n("t0", "array_const", 40, 520, props=nums(4, 3, 5, 2, 4)); p.n("t1", "array_const", 40, 570, props=nums(2, 5, 3, 4, 3)); p.n("tb", "array_build", 220, 530, props=dict(n=2)); p.w(None, "t0.value>tb.element 0", "t1.value>tb.element 1")
p.n("pie", "stat_graph", 340, 420, label="Pie", props=dict(auto=True, view="pie", cats="C 1s, O 1s, Si 2p, N 1s"), panel=(20, 270, 330, 240)); p.n("ring", "stat_graph", 340, 470, label="Columns", props=dict(auto=True, view="columns", cats="C 1s, O 1s, Si 2p, N 1s", numbers=True), panel=(360, 270, 330, 240)); p.w(None, "v.value>pie.value", "v.value>ring.value")
p.n("rad", "stat_graph", 340, 530, label="Radar", props=dict(auto=True, view="radar", names="Sensor A, Sensor B", cats="Speed, Range, Noise, Cost, Size"), panel=(700, 270, 380, 240)); p.w(None, "tb.array>rad.value"); p.save()

p = P("Data: find the peaks and fit them", "data-peak-fit")
p.n("file", "str_control", 40, 60, label="Data file", props=path("example:spectrum.csv"), panel=(20, 20, 420, 58))
p.n("rd", "file_table", 150, 55); p.n("cx", "table_column", 260, 40, inputs=dict(column=0)); p.n("cy", "table_column", 260, 130, inputs=dict(column=1))
p.n("n", "num_control", 260, 230, label="Peaks (0 finds them)", props=num("numeric", 0, 24, 0, "i32"), panel=(460, 20, 170, 64)); p.n("fit", "peak_fit", 400, 90)
p.n("g", "xy_graph", 640, 170, label="Fit", props=dict(auto=True, xlabel="Position", ylabel="Counts", curves=[dict(name="Measured", look="points", size=4), dict(name="Fit", width=2.2), dict(name="Background", dash="dash")] + [dict(name=f"Peak {k}") for k in range(1, 7)]), panel=(20, 90, 640, 380))
for k, (o, t) in enumerate((("positions", "Position"), ("widths", "Width (FWHM)"), ("areas", "Area"))): p.n(f"o{k}", "array_indicator", 640, 40 + 50 * k if k < 2 else 230, label=t, panel=(680 + 130 * k, 90, 125, 220)); p.w(None, f"fit.{o}>o{k}.value")
p.n("r", "num_indicator", 640, 290, label="R²", props=dict(num(), format="fixed", digits=5), panel=(680, 330, 130, 64))
p.w(None, "file.value>rd.path", "rd.rows>cx.table", "rd.rows>cy.table", "cx.values>fit.X", "cy.values>fit.Y", "n.value>fit.peaks", "fit.curves>g.value", "fit.R²>r.value"); p.save()

# --- What is inside the Arduino blocks, to be opened and changed: src/insides.json.
# The engine runs the blocks themselves; engine/tests check that both do the same.
insides = {}
class Inside(P):
    """A block built from Send Command. Labels are the block's own terminals, in their order."""
    def __init__(s, kind, name, command, inputs, x=420):
        P.__init__(s, name, ""); s.kind, s.x = kind, x
        s.n("board", "wire_in", 40, 30, label="board", props=dict(type="board"))
        for k, (id, label, kind, props) in enumerate(inputs): s.n(id, kind, 40, 100 + 60 * k, label=label, props=props, panel=(20, 20 + 90 * k, 150, 70))
        low = s.low = 100 + 60 * max(2, len(inputs))
        s.n("err", "wire_in", 40, low, label="error in", props=dict(type="err"))
        s.n("no", "num_const", x - 60, 75, props=i32(command))
        s.n("cmd", "arduino_command", x, 40)
        s.w(None, "no.value>cmd.command")
        if s.kind != "arduino_analog_read": s.w(None, "board.value>cmd.board", "err.value>cmd.error in")
    def bytes(s, *from_, x=None):
        s.n("data", "array_build", x or s.x - 110, 120, props=dict(n=len(from_)))
        s.w(None, *[f"{f}>data.element {k}" for k, f in enumerate(from_)], "data.array>cmd.data")
    def word(s):
        """The first two bytes of the answer as one number, low byte first."""
        x = s.x + 100
        s.n("lo", "array_index", x, 100, inputs=dict(index=0)); s.n("hi", "array_index", x, 170, inputs=dict(index=1))
        s.n("k256", "num_const", x, 230, props=i32(256)); s.n("up", "mul", x + 80, 180); s.n("sum", "add", x + 150, 130)
        s.w(None, "cmd.answer>lo.array", "cmd.answer>hi.array", "hi.element>up.x", "k256.value>up.y", "lo.element>sum.x", "up.x×y>sum.y")
        return "sum.x+y"
    def end(s, x, value=None, label="", kind="num_indicator", props=None):
        s.n("board_out", "wire_out", x, 30, label="board"); s.w(None, "cmd.board>board_out.value")
        if value: s.n("out", kind, x, 130, label=label, props=props or num(), panel=(200, 20, 150, 70)); s.w(None, f"{value}>out.value")
        s.n("err_out", "wire_out", x, s.low, label="error out"); s.w(None, "cmd.error out>err_out.value")
        insides[s.kind] = s.part()
pin = lambda v, label="pin", id="pin": (id, label, "num_control", num(hi=20, value=v, rep="i32"))
flag = lambda label, v=False: ("flag", label, "bool_control", dict(style="switch", action="switch", value=v))

q = Inside("arduino_analog_read", "Analog Read", 2, [pin(0)])
q.n("info", "arduino_info", 170, 40); q.w(None, "board.value>info.board", "err.value>info.error in", "info.board>cmd.board", "info.error out>cmd.error in")
q.bytes("pin.value"); q.n("volts", "mul", 740, 130); q.w(None, f"{q.word()}>volts.x", "info.volts per step>volts.y"); q.end(850, "volts.x×y", "volts")
q = Inside("arduino_digital_read", "Digital Read", 3, [pin(2), flag("pull-up")])
q.n("bit", "bool_to_num", 180, 165); q.w(None, "flag.value>bit.x"); q.bytes("pin.value", "bit.0, 1")
q.n("lo", "array_index", 520, 130, inputs=dict(index=0)); q.n("on", "gt0", 600, 130); q.w(None, "cmd.answer>lo.array", "lo.element>on.x"); q.end(700, "on.result", "level", "bool_indicator", dict(style="led"))
q = Inside("arduino_digital_write", "Digital Write", 4, [pin(13), flag("level")])
q.n("bit", "bool_to_num", 180, 165); q.w(None, "flag.value>bit.x"); q.bytes("pin.value", "bit.0, 1"); q.end(560)
def limited(q, most):
    """The number, kept from 0 to `most` and whole."""
    q.n("top", "num_const", 130, 215, props=dbl(most)); q.n("fit", "in_range", 200, 170); q.w(None, "top.value>fit.upper", "x.value>fit.x", "zero.value>fit.lower"); q.n("zero", "num_const", 130, 245, props=dbl(0))
q = Inside("arduino_pwm", "PWM Write", 5, [pin(9), ("x", "duty %", "num_control", num(hi=100))], 640)
limited(q, 100); q.n("k", "num_const", 270, 225, props=dbl(2.55)); q.n("mul", "mul", 320, 170); q.n("rnd", "round", 380, 170); q.n("whole", "to_i32", 440, 170)
q.w(None, "fit.coerced>mul.x", "k.value>mul.y", "mul.x×y>rnd.x", "rnd.nearest>whole.x"); q.bytes("pin.value", "whole.i32"); q.end(780)
q = Inside("arduino_servo", "Servo Write", 6, [pin(9), ("x", "angle °", "num_control", num(hi=180))], 540)
limited(q, 180); q.n("rnd", "round", 280, 170); q.n("whole", "to_i32", 340, 170); q.w(None, "fit.coerced>rnd.x", "rnd.nearest>whole.x"); q.bytes("pin.value", "whole.i32"); q.end(680)
q = Inside("arduino_tone", "Tone", 7, [pin(8), ("x", "Hz (0: off)", "num_control", num(hi=2000))], 660)
limited(q, 65535); q.n("rnd", "round", 280, 170); q.n("whole", "to_i32", 340, 170); q.n("k256", "num_const", 340, 225, props=i32(256)); q.n("two", "quotient", 420, 170)
q.w(None, "fit.coerced>rnd.x", "rnd.nearest>whole.x", "whole.i32>two.x", "k256.value>two.y"); q.bytes("pin.value", "two.remainder", "two.quotient"); q.end(800)
q = Inside("arduino_pulse", "Pulse Width", 11, [pin(7), flag("high pulse", True)])
q.n("none", "num_const", 180, 100, props=i32(255)); q.n("bit", "bool_to_num", 180, 165); q.w(None, "flag.value>bit.x"); q.bytes("none.value", "pin.value", "bit.0, 1"); q.n("us", "to_dbl", 740, 130); q.w(None, f"{q.word()}>us.x"); q.end(850, "us.dbl", "µs (0: none)")
q = Inside("arduino_distance", "Ultrasonic Distance", 11, [pin(7, "trigger pin"), pin(8, "echo pin", "echo")])
q.n("one", "num_const", 180, 215, props=i32(1)); q.bytes("pin.value", "echo.value", "one.value")
q.n("k", "num_const", 740, 195, props=dbl(0.01715)); q.n("cm", "mul", 810, 130); q.w(None, f"{q.word()}>cm.x", "k.value>cm.y")
# No echo: 0 divided by 0, which is NaN.
q.n("any", "gt0", 740, 235); q.n("bit", "bool_to_num", 810, 235); q.n("div", "div", 890, 140); q.w(None, "sum.x+y>any.x", "any.result>bit.x", "cm.x×y>div.x", "bit.0, 1>div.y"); q.end(990, "div.x÷y", "cm (NaN: none)")
q = Inside("arduino_count", "Count Pulses", 12, [pin(2)])
q.bytes("pin.value"); q.n("rev", "array_reverse", 510, 110); q.n("zero", "num_const", 510, 175, props=i32(0))
q.n("f", "for", 580, 90, w=220, h=130, tunnels=[("b", "in", 40, 1), ("s", "shift", 95)]); q.n("k256", "num_const", 620, 195, "f", props=i32(256)); q.n("up", "mul", 680, 170, "f"); q.n("sum", "add", 740, 140, "f")
q.w(None, "cmd.answer>rev.array", "rev.reversed>f.b:a", "zero.value>f.s:init"); q.w("f", "f.s:get>up.x", "k256.value>up.y", "f.b:b>sum.x", "up.x×y>sum.y", "sum.x+y>f.s:put"); q.end(870, "f.s:out", "count", props=num(rep="i32"))
json.dump(insides, open(os.path.join(HERE, "..", "src", "insides.json"), "w"), indent=1, ensure_ascii=False)

p = P("One Stop button for two loops (local variable)", "local-stop")
out = lambda: [("v", "out", 170)]
p.n("one", "while", 60, 60, w=460, h=230, tunnels=out());
p.n("t1", "time", 120, 110, "one"); p.n("f1", "sin", 230, 105, "one"); p.n("c1", "chart", 380, 112, "one", "First loop: a sine", dict(auto=False, min=-1.2, max=1.2, history=200), panel=(20, 20, 420, 190))
p.n("w1", "wait", 230, 230, "one", inputs=dict(milliseconds=20)); p.n("stop", "bool_control", 300, 215, "one", "Stop", dict(style="stop", action="switch", value=False, text="STOP"), panel=(460, 20, 130, 80))
p.w("one", "t1.seconds>f1.x", "f1.sin x>c1.value", "stop.value>one.stop", "stop.value>one.v:a")
p.n("two", "while", 60, 360, w=460, h=230, tunnels=out()); p.n("r2", "random", 230, 405, "two"); p.n("c2", "chart", 380, 412, "two", "Second loop: chance", dict(auto=False, min=0, max=1, history=200), panel=(20, 230, 420, 190))
p.n("w2", "wait", 200, 530, "two", inputs=dict(milliseconds=50)); p.n("read", "local_read", 290, 515, "two", "Stop", dict(of="stop"))
p.w("two", "r2.number>c2.value", "read.value>two.stop", "read.value>two.v:a")
p.n("both", "and", 600, 300); p.n("up", "not", 690, 300); p.n("write", "local_write", 780, 309, None, "Stop", dict(of="stop"))
p.w(None, "one.v:b>both.x", "two.v:b>both.y", "both.result>up.x", "up.not x>write.value"); p.save()

p = P("Feedback Node: smooth a noisy signal for ten seconds", "feedback-smooth")
p.n("loop", "while", 60, 60, w=760, h=430)
p.n("t", "time", 90, 110, "loop"); p.n("sin", "sin", 170, 105, "loop"); p.n("chance", "random", 170, 170, "loop"); p.n("sum", "add", 260, 120, "loop")
# New = old + (signal - old) x share
p.n("diff", "sub", 340, 180, "loop"); p.n("share", "num_control", 330, 260, "loop", "Share of the new value", dict(style="slider", min=0.01, max=1, value=0.1), panel=(20, 290, 420, 70)); p.n("part", "mul", 440, 200, "loop"); p.n("new", "add", 520, 200, "loop")
p.n("old", "feedback", 440, 320, "loop", props=dict(delay=1)); p.n("both", "bundle", 610, 130, "loop", props=dict(n=2))
p.n("g", "chart", 700, 132, "loop", "Signal and smoothed", dict(auto=False, min=-1.5, max=2.5, history=400, plots=["Signal", "Smoothed"]), panel=(20, 20, 420, 250))
p.n("clock", "elapsed", 560, 400, "loop", inputs={"time target": 10}); p.n("stop", "bool_control", 560, 340, "loop", "Stop", dict(style="stop", action="switch", value=False, text="STOP"), panel=(460, 20, 130, 80)); p.n("or", "or", 680, 390, "loop")
p.n("sec", "num_indicator", 660, 455, "loop", "Seconds", dict(digits=1), panel=(460, 120, 130, 60)); p.n("w", "wait", 100, 420, "loop", inputs=dict(milliseconds=20))
p.w("loop", "t.seconds>sin.x", "sin.sin x>sum.x", "chance.number>sum.y", "sum.x+y>diff.x", "old.value>diff.y", "diff.x−y>part.x", "share.value>part.y", "part.x×y>new.x", "old.value>new.y", "new.x+y>old.new value", "sum.x+y>both.element 0", "new.x+y>both.element 1", "both.cluster>g.value", "clock.time has elapsed>or.y", "stop.value>or.x", "or.result>loop.stop", "clock.elapsed time>sec.value"); p.save()

import data_examples, more_examples, maths_examples, signal_examples, cluster_examples, file_examples, code_examples, materials_examples, image_examples  # noqa: they write theirs when read
import glob; data_examples.made.extend(sorted(glob.glob(os.path.join(HERE, "events-*.vicraft")))); data_examples.made.extend(os.path.join(HERE, f"{q}.vicraft") for q in ("local-stop", "feedback-smooth"))
data_examples.neat()
