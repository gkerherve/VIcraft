"""Writes examples/*.klab. python3 scripts/examples.py"""
import json, os
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "examples")

class P:
    def __init__(s, name, file): s.name, s.file, s.N, s.W = name, file, [], []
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
    def save(s): json.dump(dict(format="klab", version=1, name=s.name, nodes=s.N, wires=s.W), open(os.path.join(HERE, s.file + ".klab"), "w"), indent=1, ensure_ascii=False)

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
