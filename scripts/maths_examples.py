"""Examples of the mathematics blocks. Called by examples.py."""
from more_examples import B, big, num

p = B("Maths: plot any formula", "maths-formula")
with p.loop("while") as l:
    f = p.typed("f", "Formula of x, a, b and c (type, then Enter)", (20, 20, 420, 64), "a*sin(b*x) + c*exp(-x^2)")
    a, b, c = (p.ask(q, q, (460 + 130 * k, 10, 120, 130), num("knob", -5, 5, v)) for k, (q, v) in enumerate(zip("abc", (1, 2, 3))))
    x = p.fn("range", -10.0, 10.0, 0.02); y = p.fn("formula", f, x, a, b, c)
    p.plot(p.pair(x, y), "g", "y", (20, 150, 560, 330), xlabel="x")
    q = p.fn("spread", y); p.show(q[1], "lo", "Lowest", (600, 150, 180, 74), big(3)); p.show(q[2], "hi", "Highest", (600, 234, 180, 74), big(3)); p.show(p.fn("area_xy", x, y), "area", "Area", (600, 318, 180, 74), big(3))
    p.stop(l, (600, 410, 130, 70))
p.save()

p = B("Maths: fit your own formula to data", "maths-fit"); noise = p.ask("noise", "Noise", (20, 20, 220, 86), num("slider", 0, 2, 0.4))
x = p.fn("range", 0.0, 10.0, 0.1); y = p.fn("rand_normal", 101, 0.0, noise) + p.fn("formula", p.text("8*exp(-x/2) + 3 + 2*sin(3*x)*exp(-x/4)"), x)
f = p.typed("f", "Formula with the unknowns a, b, c, d, f (g, h, k)", (260, 20, 420, 64), "a*exp(-x/b) + c + d*sin(f*x)*exp(-x/4)")
guess = p.ask("guess", "First guess", (600, 116, 100, 190), dict(type="[dbl]", value=[5, 1, 1, 1, 2.9]), "array_control")
v, e, fit, r = p.fn("fit_formula", x, y, f, guess); rest = y - fit
p.plot(p.many(p.pair(x, y), p.pair(x, fit)), "g", "Data and fit", (20, 116, 560, 300), names="Data, Fit", looks="points, line", xlabel="x"); p.plot(p.pair(x, rest), "rest", "What is left", (20, 426, 560, 150), look="bars", xlabel="x")
p.show(v, "v", "a, b, c, d, f", (710, 116, 120, 190), {}, "array_indicator"); p.show(e, "e", "Errors", (840, 116, 120, 190), {}, "array_indicator"); p.show(r, "r", "R²", (600, 320, 200, 74), big(5)); p.save()

p = B("Maths: a swinging pendulum", "maths-pendulum")
with p.loop("while") as l:
    start, drag, length = p.ask("start", "First angle (°)", (20, 10, 140, 140), num("knob", 0, 179, 120)), p.ask("drag", "Friction", (170, 10, 140, 140), num("knob", 0, 2, 0.2)), p.ask("length", "Length (m)", (320, 10, 140, 140), num("knob", 0.2, 5, 1))
    slope = p.join(p.text("-9.81/"), p.fn("num_to_str", length, 4), p.text("*sin(y0) - "), p.fn("num_to_str", drag, 4), p.text("*y1"))
    t, y = p.fn("ode", p.many(p.text("y1"), slope), p.many(p.fn("deg2rad", start), 0.0), 0.0, 20.0, 1000)
    angle, speed = p.fn("rad2deg", p.fn("array_index", y, 0)), p.fn("array_index", y, 1)
    p.plot(p.pair(t, angle), "g", "Angle", (20, 160, 480, 320), xlabel="Seconds", ylabel="°"); p.plot(p.pair(angle, speed), "s", "Speed against angle", (510, 160, 380, 320), xlabel="°", ylabel="rad/s")
    p.words(slope, "eq", "How the speed y1 changes", (480, 60, 410, 60), "line"); p.stop(l, (20, 495, 130, 70))
p.save()

p = B("Maths: linear equations and matrices", "maths-linear")
A = p.o("array_const", props=dict(type="[[dbl]]", value=[[4, 1, 2], [1, 3, 0], [2, 0, 5]]), id="A", label="A")
b = p.ask("b", "b", (20, 20, 150, 150), dict(type="[dbl]", value=[7, 4, 7]), "array_control"); x = p.fn("solve", A, b); v = p.fn("eigen", A)
p.show(x, "x", "x, so that A·x = b", (190, 20, 170, 150), {}, "array_indicator"); p.show(p.fn("mat_vec", A, x), "check", "A·x, to check", (380, 20, 170, 150), {}, "array_indicator"); p.show(v[0], "l", "Eigenvalues", (570, 20, 170, 150), {}, "array_indicator")
p.show(p.fn("det", A), "d", "Determinant", (20, 190, 170, 74), big(3)); p.show(p.fn("mat_cond", A), "c", "Condition number", (210, 190, 170, 74), big(3)); p.show(p.fn("mat_rank", A), "r", "Rank", (400, 190, 170, 74), num(rep="i32"))
grid = dict(auto=True, view="heat", min=0, max=10); p.show(A, "ga", "A", (20, 285, 350, 260), grid, "intensity_graph"); p.show(p.fn("inverse", A), "gi", "Inverse of A", (390, 285, 350, 260), grid, "intensity_graph"); p.save()

p = B("Maths: do two samples differ?", "maths-statistics")
with p.loop("while") as l:
    n = p.ask("n", "Numbers in each", (20, 20, 220, 86), num("slider", 5, 500, 30, "i32")); d = p.ask("d", "True difference", (260, 20, 220, 86), num("slider", 0, 3, 1))
    a, b = p.fn("rand_normal", n, 10.0, 1.5), p.fn("rand_normal", n, d + 10.0, 1.5); t = p.fn("t_test_two", a, b); ca, cb = p.fn("confidence", a), p.fn("confidence", b)
    p.plot(p.many(a, b), "g", "The two samples", (20, 116, 460, 330), "stat_graph", view="box", names="A, B")
    p.show(t[1], "p", "p: chance of this without a difference", (500, 116, 270, 74), num("digital", format="auto", digits=4)); p.lamp(t[1] < 0.05, "yes", "They differ (p below 5 %)", (500, 204, 270, 80))
    p.show(p.many(ca[0], ca[1], ca[2]), "ca", "A: 95 % range, mean", (500, 296, 130, 150), {}, "array_indicator"); p.show(p.many(cb[0], cb[1], cb[2]), "cb", "B: 95 % range, mean", (640, 296, 130, 150), {}, "array_indicator")
    p.stop(l, (500, 20, 130, 70), 700)
p.save()
