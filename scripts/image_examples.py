"""Examples of pictures: following, finding, counting, measuring. Called by examples.py."""
from more_examples import B, big, num, whole

def pic(name, file): return B("Images: " + name, "image-" + file)
def view(p, v, id, label, panel, region=None): p.o("img_view", v, id=id, label=label, props=dict(region=region or []), panel=panel)
def box(p, id): return p.o("prop_get", props=dict(of=id, prop="region"))
def ring(p, id, label, panel, items, value=0): return p.ask(id, label, panel, whole("ring", 0, len(items.split(", ")) - 1, value, items=items))
slide = lambda lo, hi, v, **k: num("slider", lo, hi, v, **k)
one = lambda p, v: p.many(v)
ORANGE = 0xff7a00

p = pic("follow letters, and tell where they are", "follow-letters")
first = p.o("img_camera", 0.0, 0)[0]; start = p.o("img_crop", first, p.o("array_const", props=dict(type="[dbl]", value=[122, 165, 77, 35])))
with p.loop("while") as l:
    noise = p.ask("noise", "Noise", (460, 384, 170, 86), slide(0, 40, 5)); now, tx, ty, ta = p.o("img_camera", l.i * 0.04, 0, noise)
    pat, x0, y0 = l.keep(start), l.keep(160.0), l.keep(182.0)
    b = box(p, "view"); learn = p.press("learn", "", (460, 20, 330, 50), text="Learn what is in the yellow box")
    new = p.pick(p.o("img_crop", now, b), learn, pat); l.then(pat, new)
    mid = lambda k: p.fn("array_index", b, k) + p.fn("array_index", b, k + 2) / 2.0
    ok, x, y, score, angle = p.o("img_follow", now, new, p.pick(mid(0), learn, x0), p.pick(mid(1), learn, y0), 40.0, 600.0, 30.0); l.then(x0, x); l.then(y0, y)
    w, h = p.o("img_info", new)[:2]; marked = p.pick(p.o("img_mark", now, one(p, x), one(p, y), p.o("to_dbl", w), p.o("to_dbl", h), 0x00c853, False), ok, now)
    view(p, marked, "view", "Camera: drag a box round something to follow", (20, 20, 420, 340), [122, 165, 77, 35]); view(p, new, "pat", "What it looks for", (460, 84, 160, 110))
    p.show(x, "x", "x (pixels)", (640, 84, 150, 60), big(1)); p.show(y, "y", "y (pixels)", (640, 154, 150, 60), big(1)); p.show(angle, "a", "Turned (°)", (640, 224, 150, 60), big(1)); p.show(score, "s", "Score of 1000", (460, 224, 160, 60), big(0)); p.lamp(ok, "ok", "Found", (460, 294, 160, 76), "square")
    p.live(p.pair(x, y), "c", "Its way", (20, 374, 420, 210), 400, names="x, y", ylabel="Pixels"); p.show(p.fn("hypot", x - tx, y - ty), "err", "Off the true place by (pixels)", (460, 484, 170, 60), big(2)); p.stop(l, (650, 484, 140, 70), 40)
p.save()

p = pic("follow a ball, and its speed", "follow-ball")
f0 = p.o("img_camera", 0.0, 1)[0]; ball = p.o("img_crop", f0, p.o("array_const", props=dict(type="[dbl]", value=[42, 72, 37, 37])))
with p.loop("while") as l:
    now = p.o("img_camera", l.i / 30.0, 1, 4)[0]; x0, y0 = l.keep(60.0), l.keep(90.0)
    ok, x, y, score, _ = p.o("img_follow", now, l.into(ball), x0, y0, 30.0, 600.0); l.then(x0, x); l.then(y0, y); v = p.fn("hypot", x - x0, y - y0) * 30.0
    view(p, p.pick(p.o("img_mark", now, one(p, x), one(p, y), 34.0, 34.0, 0xff2d2d, False, True), ok, now), "view", "Camera", (20, 20, 420, 330)); p.show(v, "v", "Speed (pixels a second)", (460, 120, 200, 170), num("gauge", 0, 200, format="fixed", digits=0)); p.lamp(ok, "ok", "In sight", (460, 300, 200, 60), "square")
    p.live(p.pair(x, y), "c", "Place", (20, 364, 420, 200), 300, names="x, y", ylabel="Pixels"); p.stop(l, (520, 480, 140, 70), 33)
p.save()

p = pic("find a pattern everywhere", "find-all"); m = p.o("img_blur", p.o("img_sample", 1, 3), 1.0)
with p.loop("while") as l:
    least = p.ask("least", "Least score", (460, 20, 200, 86), slide(300, 950, 650)); img = l.into(m); pat = p.o("img_crop", img, box(p, "view"))
    f = p.o("img_match", img, pat, least, 60); w, h = p.o("img_info", pat)[:2]
    view(p, p.o("img_mark", img, f[6], f[7], p.o("to_dbl", w), p.o("to_dbl", h)), "view", "Drag a box round what to look for", (20, 20, 420, 330), [180, 100, 50, 50]); view(p, pat, "pat", "Pattern", (460, 120, 200, 130))
    p.show(f[5], "n", "How many", (460, 264, 200, 60), num(rep="i32")); p.show(p.o("table_transpose", p.many(f[6], f[7], f[8])), "t", "x, y, score", (20, 364, 420, 190), dict(style="table"), "array_indicator"); p.stop(l, (520, 480, 140, 70), 150)
p.save()

p = pic("find a pattern that is turned", "find-turned"); word = p.typed("w", "Letters", (460, 20, 200, 60), "R2D2"); blank = p.o("img_new", 320, 240, 0xd8d8d8)
with p.loop("while") as l:
    turn = p.ask("turn", "Turn it (°)", (460, 94, 200, 190), num("dial", -180, 180, 35)); x = p.ask("x", "Move it, x", (460, 294, 200, 86), slide(80, 240, 160)); img = l.into(blank); t = l.into(word)
    pat = p.o("img_crop", p.o("img_text", img, t, 160.0, 120.0, 30.0, 0.0, 0x202020), p.o("array_const", props=dict(type="[dbl]", value=[110, 95, 101, 51]))); now = p.o("img_noise", p.o("img_text", img, t, x, 110.0, 30.0, turn, 0x202020), 14.0, l.i)
    f = p.o("img_match", now, pat, 600.0, 1, 180.0); view(p, p.o("img_mark", now, f[6], f[7], 110.0, 110.0, 0x00c853, False, True), "view", "Picture", (20, 20, 420, 330))
    for k, (v, name, q) in enumerate(((f[1], "x", 2), (f[2], "y", 2), (f[4], "Turned (°)", 1), (f[3], "Score", 0))): p.show(v, f"o{k}", name, (20 + 107 * k, 364, 98, 60), big(q))
    p.stop(l, (520, 394, 140, 70), 60)
p.save()

p = pic("count particles and measure them", "particles"); m = p.o("img_sample", 3, p.ask("seed", "Another picture", (460, 20, 180, 74), whole("stepper", 1, 99, 1)))
dif, least = p.ask("d", "Darker than around by", (460, 104, 180, 86), slide(2, 60, 20)), p.ask("least", "Smallest (pixels)", (460, 200, 180, 86), whole("slider", 1, 200, 20)); nm = p.ask("nm", "Size of a pixel (nm)", (460, 296, 180, 60), num("numeric", 0.01, 100, 0.8, format="fixed", digits=2))
bw = p.o("img_local_threshold", p.o("img_blur", m, 1.0), 61, dif, True); a = p.o("img_particles", p.o("img_split", bw), least); d = a[4] * nm
view(p, p.o("img_mark", m, a[1], a[2], 18.0, 18.0, 0xe02020, False, True), "view", "What was counted", (20, 20, 420, 330)); p.show(a[0], "n", "Particles", (460, 370, 180, 74), num("seven", rep="i32", digits=0)); p.plot(d, "h", "Diameters", (20, 364, 420, 220), "stat_graph", view="histogram", bins=18, normal=True, xlabel="nm")
p.show(p.fn("mean", d), "mean", "Mean diameter (nm)", (460, 458, 180, 60), big(2)); p.show(p.fn("std", d), "sd", "Spread (nm)", (460, 528, 180, 60), big(2)); p.save()

p = pic("coins that touch each other", "coins"); m = p.o("img_blur", p.o("img_sample", 1, p.ask("seed", "Another picture", (860, 20, 150, 74), whole("stepper", 1, 99, 1))), 1.5); bw, lev = p.o("img_auto_threshold", m); cut = p.o("img_split", bw); a = p.o("img_particles", cut, 100)
view(p, m, "v1", "1. The picture", (20, 20, 400, 300)); view(p, bw, "v2", "2. Bright or dark: the best level by itself", (440, 20, 400, 300)); view(p, cut, "v3", "3. Cut where they touch", (20, 340, 400, 300)); view(p, p.o("img_mark", m, a[1], a[2], 12.0, 12.0), "v4", "4. Counted", (440, 340, 400, 300))
p.show(a[0], "n", "Coins", (860, 104, 150, 60), num(rep="i32")); p.show(lev, "lev", "Level", (860, 174, 150, 60), big(0)); p.plot(a[4], "h", "Diameters (pixels)", (860, 340, 300, 300), "stat_graph", view="histogram", bins=15); p.save()

p = pic("grain size of a metal", "grains"); um = p.ask("um", "Size of a pixel (µm)", (460, 20, 190, 60), num("numeric", 0.01, 100, 0.5, format="fixed", digits=2)); m = p.o("img_sample", 2, p.ask("seed", "Another picture", (460, 94, 190, 74), whole("stepper", 1, 99, 1)))
g = p.o("img_morph", p.o("img_threshold", p.o("img_blur", m, 0.8), 95.0, 255.0), 0, 1.0); a = p.o("img_particles", g, 60, 0, True); d = a[4] * um
view(p, p.o("img_scale_bar", p.o("img_mark", m, a[1], a[2], 8.0, 8.0), um, 50.0, p.text("µm")), "view", "Whole grains, numbered", (20, 20, 420, 330)); p.show(a[0], "n", "Whole grains", (460, 182, 190, 60), num(rep="i32")); p.show(p.fn("mean", d), "mean", "Mean grain size (µm)", (460, 252, 190, 74), big(1))
p.plot(d, "h", "Sizes", (20, 364, 420, 210), "stat_graph", view="histogram", bins=14, xlabel="µm"); sk, long = p.o("img_skeleton", p.o("img_invert", g)); view(p, sk, "sk", "Grain boundaries", (460, 364, 280, 210)); p.show(long * um, "len", "Their length (µm)", (660, 182, 150, 60), big(0)); p.save()

p = pic("threshold, by hand or by itself", "threshold"); which = ring(p, "which", "Picture", (460, 20, 200, 64), "Letters, Coins, Grains, Particles", 1); m = p.o("img_sample", which)
with p.loop("while") as l:
    img = l.into(m); lo, hi = p.ask("lo", "From", (460, 98, 200, 86), slide(0, 255, 110)), p.ask("hi", "To", (460, 194, 200, 86), slide(0, 255, 255)); auto = p.flip("auto", "By itself", (460, 290, 200, 60)); own, lev = p.o("img_auto_threshold", img)
    bw = p.pick(own, auto, p.o("img_threshold", img, lo, hi)); view(p, p.o("img_overlay", img, bw, ORANGE, 0.55), "view", "What lies between", (20, 20, 420, 330)); s, c = p.o("img_histogram", img); p.plot(p.pair(s, c), "h", "Shades of the picture", (20, 364, 420, 200), xlabel="Shade", ylabel="Pixels", look="area")
    p.show(lev, "lev", "Best level", (460, 364, 200, 60), big(0)); p.show(p.o("img_stats", bw)[0] / 2.55, "part", "Share of the picture (%)", (460, 434, 200, 60), big(1)); p.stop(l, (520, 504, 140, 60), 80)
p.save()

p = pic("filters against noise", "filters"); m = p.o("img_sample", ring(p, "which", "Picture", (20, 20, 200, 64), "Letters, Coins, Grains, Particles", 0))
with p.loop("while") as l:
    img = l.into(m); n = p.ask("n", "Noise", (240, 20, 200, 86), slide(0, 80, 30)); size = p.ask("s", "How strong", (460, 20, 200, 86), slide(1, 6, 2)); bad = p.o("img_noise", img, n, 7)
    for k, (v, name) in enumerate(((bad, "With noise"), (p.o("img_blur", bad, size), "Blur"), (p.o("img_median", bad, p.o("to_i32", size * 2.0 + 1.0)), "Median"), (p.o("img_bilateral", bad, size, p.fn("inc", n) * 2.0), "Smooth but keep edges"))):
        at = (20 + 420 * (k % 2), 120 + 360 * (k // 2)); view(p, v, f"v{k}", name, (*at, 400, 290)); p.show(p.o("img_compare", v, img)[0], f"d{k}", "Off the clean picture by", (at[0], at[1] + 294, 200, 56), big(1))
    p.stop(l, (700, 24, 140, 70), 150)
p.save()

p = pic("find edges", "edges"); m = p.o("img_sample", ring(p, "which", "Picture", (460, 20, 200, 64), "Letters, Coins, Grains, Particles", 1))
with p.loop("while") as l:
    img = l.into(m); s, t = p.ask("s", "Smooth first by", (460, 98, 200, 86), slide(0, 5, 1.5)), p.ask("t", "Least step", (460, 194, 200, 86), slide(1, 40, 6)); slope, e = p.o("img_edges", img, s, t); view(p, p.o("img_overlay", img, e, 0xff2020, 1.0), "view", "Edges on the picture", (20, 20, 420, 330)); view(p, slope, "sl", "How steep", (20, 364, 420, 330)); p.stop(l, (520, 294, 140, 60), 80)
p.save()

p = pic("a line profile", "profile"); m = p.o("img_sample", ring(p, "which", "Picture", (460, 20, 200, 64), "Letters, Coins, Grains, Particles, Atoms", 2))
with p.loop("while") as l:
    img = l.into(m); y, turn, wide = p.ask("y", "Height of the line", (460, 98, 200, 86), slide(0, 255, 130)), p.ask("t", "Slant", (460, 194, 200, 86), slide(-100, 100, 20)), p.ask("w", "Thickness", (460, 290, 200, 86), whole("slider", 1, 30, 3)); w = p.o("to_dbl", p.o("img_info", img)[0]) - 1.0
    s = p.o("img_profile", img, 0.0, y - turn, w, y + turn, p.o("to_dbl", wide)); view(p, p.o("img_draw", img, 0, 0.0, y - turn, w, y + turn, p.o("to_dbl", wide)), "view", "Picture", (20, 20, 420, 330)); p.plot(s, "g", "Shades along the line", (20, 364, 420, 200), "graph", xlabel="Pixel"); p.show(p.fn("mean", s), "mean", "Mean", (460, 390, 200, 60), big(1)); p.stop(l, (520, 494, 140, 70), 60)
p.save()

p = pic("measure a width, as with a caliper", "caliper"); blank = p.o("img_new", 320, 200, 0xc0c0c0); mm = p.ask("mm", "Size of a pixel (mm)", (460, 20, 200, 60), num("numeric", 0.001, 10, 0.05, format="fixed", digits=3))
with p.loop("while") as l:
    wide = p.ask("wide", "Width of the part", (460, 94, 200, 86), slide(20, 200, 121.4)); y = p.ask("y", "Measure at", (460, 190, 200, 86), slide(20, 180, 100)); half = wide / 2.0; part = p.o("img_draw", l.into(blank), 0, 160.0 - half + 40.0, 100.0, 160.0 + half - 40.0, 100.0, 80.0, 0x303030)
    part = p.o("img_noise", p.o("img_blur", part, 1.0), 6.0, l.i); n, at, up, w, s = p.o("img_line_edges", part, 5.0, y, 315.0, y, 9.0, 20.0); view(p, p.o("img_mark", p.o("img_draw", part, 0, 5.0, y, 315.0, y, 1.0, ORANGE), at + 5.0, p.fn("array_init", y, n), 6.0, 24.0, 0x00c853, False), "view", "Part", (20, 20, 420, 280))
    p.plot(s, "g", "Shades along the line", (20, 314, 420, 180), "graph", xlabel="Pixel"); p.show(w, "w", "Width (pixels)", (460, 290, 200, 60), big(2)); p.show(w * l.into(mm), "wm", "Width (mm)", (460, 360, 200, 60), big(3)); p.stop(l, (520, 434, 140, 60), 80)
p.save()

p = pic("a drifting sample, held still", "drift"); first = p.o("img_camera", 0.0, 3)[0]
with p.loop("while") as l:
    f = l.into(first); now, tx, ty, _ = p.o("img_camera", l.i * 0.1, 3, 6.0); dx, dy = p.o("img_drift", f, now)
    view(p, now, "v1", "What the microscope sees", (20, 20, 400, 300)); view(p, p.o("img_move", now, -dx, -dy), "v2", "Moved back by the drift", (440, 20, 400, 300)); p.live(p.pair(dx, dy), "c", "Drift", (20, 334, 540, 230), 400, names="x, y", ylabel="Pixels")
    p.show(dx, "x", "Drift x (pixels)", (580, 334, 120, 60), big(2)); p.show(dy, "y", "Drift y (pixels)", (720, 334, 120, 60), big(2)); p.stop(l, (700, 494, 140, 70), 60)
p.save()

p = pic("focus by a number", "focus"); m = p.o("img_sample", 2, 4)
with p.loop("while") as l:
    z = p.ask("z", "Focus", (460, 20, 200, 200), num("dial", 0, 100, 25)); away = p.fn("abs", z - 62.0) / 8.0; now = p.o("img_noise", p.o("img_blur", l.into(m), away + 0.3), 3.0, l.i); q = p.o("img_focus", now); view(p, now, "view", "Turn the knob until it is sharp", (20, 20, 420, 330)); best = l.keep(1.0); top = p.o("maxmin", best, q)[0]; l.then(best, top)
    p.live(q, "c", "Sharpness", (20, 364, 420, 190), 300); p.show(q / top * 100.0, "bar", "Of the best so far (%)", (460, 234, 200, 116), num("hprogress", 0, 100, format="fixed", digits=0)); p.stop(l, (520, 484, 140, 70), 60)
p.save()

p = pic("red, green and blue", "planes"); m = p.o("img_sample", 5, p.ask("seed", "Another picture", (860, 20, 150, 74), whole("stepper", 1, 99, 1)))
view(p, m, "v0", "Picture", (20, 20, 270, 210))
for k, name in enumerate(("Grey", "Red", "Green", "Blue", "Hue", "Saturation", "Brightness")): view(p, p.o("img_plane", m, k), f"v{k+1}", name, (20 + 280 * ((k + 1) % 3), 20 + 230 * ((k + 1) // 3), 270, 210))
p.save()

p = pic("find things by their colour", "colour"); m = p.o("img_sample", 5, 2)
with p.loop("while") as l:
    img = l.into(m); c = p.ask("c", "Colour to look for", (460, 20, 200, 80), num("colour", 0, 0xffffff, 0x205cc8, "i32")); tol = p.ask("tol", "Tolerance", (460, 114, 200, 86), slide(5, 200, 70)); bw, x, y, part = p.o("img_find_colour", img, c, tol); a = p.o("img_particles", p.o("img_morph", bw, 2, 2.0), 50)
    view(p, p.o("img_mark", img, a[1], a[2], 48.0, 48.0, 0x101010, True, True), "view", "Picture", (20, 20, 420, 330)); view(p, bw, "bw", "Where that colour is", (460, 214, 200, 136)); p.show(a[0], "n", "How many", (20, 364, 130, 60), num(rep="i32")); p.show(part, "part", "Share (%)", (170, 364, 130, 60), big(1)); p.stop(l, (520, 364, 140, 70), 80)
p.save()

p = pic("rows of atoms and their spectrum", "atoms"); m = p.o("img_sample", 4, p.ask("seed", "Turned another way", (580, 20, 180, 74), whole("stepper", 1, 99, 1))); nm = p.ask("nm", "Size of a pixel (nm)", (580, 104, 180, 60), num("numeric", 0.001, 1, 0.021, format="fixed", digits=3)); sp = p.o("img_fft", m); r = p.o("img_radial", sp)
view(p, m, "v1", "Atoms", (20, 20, 260, 260)); view(p, p.o("img_paint", sp, 1), "v2", "Spectrum: a spot for each set of rows", (300, 20, 260, 260)); cut = p.o("array_subset", r, 5, 70); p.plot(cut, "g", "Mean over rings, from the fifth pixel", (20, 294, 540, 220), "graph", xlabel="Pixels from the middle − 5")
k = p.o("to_dbl", p.o("array_maxmin", cut)[1]) + 5.0; p.show(nm * 256.0 / k, "d", "Distance between rows (nm)", (580, 178, 180, 74), big(3)); a = p.o("img_spots", m, 10.0, 6.0); p.show(a[0], "n", "Atoms counted", (580, 266, 180, 60), num(rep="i32")); view(p, p.o("img_mark", m, a[1], a[2], 7.0, 7.0, 0xff3030, False, True), "v3", "Each atom", (580, 340, 240, 240)); p.save()

p = pic("find circles", "circles"); m = p.o("img_sample", 1, p.ask("seed", "Another picture", (460, 20, 200, 74), whole("stepper", 1, 99, 1)))
with p.loop("while") as l:
    img = l.into(m); lo, hi = p.ask("lo", "Smallest radius", (460, 104, 200, 86), slide(5, 40, 14)), p.ask("hi", "Largest radius", (460, 200, 200, 86), slide(5, 60, 32)); n, x, y, r, s = p.o("img_circles", img, lo, p.o("maxmin", lo, hi)[0])
    view(p, p.o("img_mark", img, x, y, 14.0, 14.0, 0x00c853, True, True), "view", "Circles", (20, 20, 420, 330)); p.show(n, "n", "How many", (460, 296, 200, 60), num(rep="i32")); p.plot(r, "h", "Radii", (20, 364, 420, 200), "stat_graph", view="histogram", bins=20, xlabel="Pixels"); p.stop(l, (520, 494, 140, 70), 200)
p.save()

p = pic("see what moves", "motion"); f = p.o("img_camera", 0.0, 1, 3)[0]
with p.loop("while") as l:
    old = l.keep(f); now = p.o("img_camera", l.i * 0.05, 1, 3)[0]; l.then(old, now); t = p.ask("t", "How different", (460, 20, 200, 86), slide(5, 100, 30)); bw = p.o("img_morph", p.o("img_threshold", p.o("img_blur", p.o("img_math", now, old, 2), 1.0), t, 255.0), 1, 2.0); part = p.o("img_stats", bw)[0] / 2.55
    view(p, p.o("img_overlay", now, bw, 0xff2d2d, 0.6), "view", "What has changed since the last picture", (20, 20, 420, 330)); p.live(part, "c", "Changed (%)", (20, 364, 420, 190), 300); p.lamp(part > 0.5, "m", "Something moves", (460, 120, 200, 110), "jewel", tone="#ff3b30"); p.stop(l, (520, 484, 140, 70), 50)
p.save()

p = pic("open a picture and look into it", "open"); path = p.ask("file", "Picture (PNG, JPEG, TIFF, BMP …)", (20, 20, 420, 58), dict(style="path", value="example:colours"), "str_control"); m, w, h, e = p.o("img_read", path); view(p, m, "view", "Picture", (20, 92, 420, 330)); p.show(w, "w", "Width", (460, 20, 95, 60), num(rep="i32")); p.show(h, "h", "Height", (565, 20, 95, 60), num(rep="i32"))
for k, (q, name) in enumerate(((1, "Red"), (2, "Green"), (3, "Blue"))): p.plot(p.pair(*p.o("img_histogram", p.o("img_plane", m, q), 128)), f"g{k}", name, (460, 92 + 112 * k, 300, 106), look="area")
p.words(p.fn("error_status", e)[1], "err", "Error, if any", (20, 436, 740, 58), "line"); p.save()

p = pic("brightness, contrast and gamma", "adjust"); m = p.o("img_sample", ring(p, "which", "Picture", (460, 20, 200, 64), "Letters, Coins, Grains, Particles, Atoms, Colours, Greys and lines", 6))
with p.loop("while") as l:
    img = l.into(m); a, b, c = p.ask("a", "Brightness", (460, 98, 200, 86), slide(-255, 255, 0)), p.ask("b", "Contrast", (460, 194, 200, 86), slide(0, 5, 1)), p.ask("c", "Gamma", (460, 290, 200, 86), slide(0.2, 4, 1)); r = p.o("img_adjust", img, a, b, c); view(p, r, "view", "Picture", (20, 20, 420, 330)); s, n = p.o("img_histogram", r, 128); p.plot(p.pair(s, n), "h", "Its shades", (20, 364, 420, 190), look="area"); p.stop(l, (520, 484, 140, 70), 60)
p.save()

p = pic("read a number off a display", "read-text"); blank = p.o("img_new", 320, 120, 0xe4e4e4)
with p.loop("while") as l:
    v = p.ask("v", "What the meter shows", (460, 20, 200, 190), num("dial", 0, 400, 284.8)); now = p.o("img_noise", p.o("img_text", l.into(blank), p.join(p.fn("num_to_str", v, 1), p.text(" eV")), 160.0, 60.0, 34.0, 0.0, 0x202020), 10.0, l.i); t, n, least, x, y, s = p.o("img_read_text", now, True, p.text("0123456789.eV-"))
    view(p, p.o("img_mark", now, x, y, 26.0, 42.0, 0x00a040, False), "view", "Camera", (20, 20, 420, 200)); p.words(t, "t", "What it reads", (20, 234, 200, 60), "line"); p.show(p.fn("str_to_num", t), "n", "As a number", (240, 234, 200, 60), big(1)); p.show(least, "s", "Least score of 1000", (460, 224, 200, 60), big(0)); p.stop(l, (520, 300, 140, 70), 100)
p.save()

p = pic("make and read a barcode", "barcode"); code = p.typed("t", "Text", (20, 20, 420, 60), "SAMPLE-0042")
with p.loop("while") as l:
    turn = p.ask("turn", "Turn it (°)", (460, 20, 180, 190), num("dial", -180, 180, 12)); n = p.ask("n", "Noise", (460, 224, 180, 86), slide(0, 60, 12)); now = p.o("img_noise", p.o("img_rotate", p.o("img_barcode", l.into(code), 2, 90), turn, True, 255.0), n, l.i); ok, t, kind = p.o("img_read_barcode", now)
    view(p, now, "view", "Barcode", (20, 94, 420, 300)); p.words(t, "o", "Read", (20, 408, 200, 60), "line"); p.words(kind, "k", "Kind", (240, 408, 110, 60), "line"); p.lamp(ok, "ok", "Found", (360, 408, 80, 70), "square"); p.stop(l, (500, 404, 140, 70), 120)
p.save()

p = pic("follow many particles", "follow-many"); find = lambda m: p.o("img_spots", m, 9.0, 15.0); _, xs, ys, _ = find(p.o("img_camera", 0.0, 2, 4)[0])
with p.loop("while") as l:
    x0, y0 = l.keep(xs), l.keep(ys); now = p.o("img_camera", l.i * 0.03, 2, 4)[0]; n, x, y, s = find(now); l.then(x0, x); l.then(y0, y); dx, dy, which, linked = p.o("img_link", x0, y0, x, y, 10.0); view(p, p.o("img_arrows", p.o("img_mark", now, x, y, 13.0, 13.0, 0x00c853, False, True), x, y, dx, dy, 6.0, ORANGE), "view", "Each particle and where it goes", (20, 20, 420, 330))
    p.show(n, "n", "Particles", (460, 20, 180, 60), num(rep="i32")); p.show(linked, "m", "Known from before", (460, 90, 180, 60), num(rep="i32")); p.plot(p.pair(dx, dy), "g", "Steps since the last picture", (460, 164, 300, 280), looks="points", look="points", auto=False, min=-4, max=4, xauto=False, xmin=-4, xmax=4, xlabel="Pixels", ylabel="Pixels"); p.stop(l, (20, 374, 140, 70), 50)
p.save()

p = pic("a photograph at a slant, made straight", "straighten"); page = p.o("img_sample", 0, 2); n4 = lambda v: p.o("array_const", props=dict(type="[dbl]", value=v)); back = p.o("img_straighten", page, n4([-40, 470, 390, 20]), n4([-30, -60, 370, 330]), 400, 300)
with p.loop("while") as l:
    img = l.into(back); c = [(p.ask(f"x{k}", f"{name}, x", (440, 20 + 84 * k, 170, 78), slide(0, 399, x)), p.ask(f"y{k}", f"{name}, y", (620, 20 + 84 * k, 170, 78), slide(0, 299, y))) for k, (name, x, y) in enumerate((("Upper left", 35, 30), ("Upper right", 352, 42), ("Lower right", 392, 238), ("Lower left", 5, 246)))]
    xs, ys = p.many(*[q[0] for q in c]), p.many(*[q[1] for q in c]); view(p, p.o("img_mark", img, xs, ys, 14.0, 14.0, 0xff2d2d, True, True), "v1", "Put the four marks on the corners", (20, 20, 400, 300)); view(p, p.o("img_straighten", img, xs, ys, 400, 300), "v2", "Straight", (20, 340, 400, 300)); p.stop(l, (650, 380, 140, 70), 80)
p.save()

p = pic("flow, from two pictures", "flow"); m = p.o("img_sample", 3, 6)
with p.loop("while") as l:
    img = l.into(m); a, dx = p.ask("a", "Turned by (°)", (460, 20, 200, 86), slide(-4, 4, 2)), p.ask("dx", "Moved by", (460, 116, 200, 86), slide(-10, 10, 3)); now = p.o("img_noise", p.o("img_move", p.o("img_rotate", img, a, False, 170.0), dx, 0.0), 5.0, l.i); x, y, u, v, d, mean = p.o("img_flow", img, now, 32, 18.0); view(p, p.o("img_arrows", now, x, y, u, v, 2.0, 0xff2020), "view", "Arrows twice as long as the way", (20, 20, 420, 330))
    p.show(mean, "mean", "Mean way (pixels)", (460, 212, 200, 60), big(2)); p.stop(l, (520, 284, 140, 66), 150)
p.save()

p = pic("level an AFM scan", "afm")
with p.loop("for", p.o("num_const", props=dict(value=160, rep="i32"))) as r:
    off = p.fn("random") * 30.0 + r.i * 0.35
    with p.loop("for", p.o("num_const", props=dict(value=200, rep="i32"))) as c: a, b = c.i - 90.0, c.into(r.i) - 80.0; z = c.out(p.fn("exp", (a * a + b * b) / -500.0) * 25.0 + p.fn("sin", c.i * 0.35) * 2.0 + c.i * 0.4 + c.into(off) + p.fn("random") * 2.0, True)
    raw = r.out(z, True)
m = p.o("img_from_array", raw, False)
for k, (v, name) in enumerate(((m, "As scanned: tilted, a step at each line"), (p.o("img_level", m, 0), "Tilt taken out"), (p.o("img_level", m, 2), "Middle of each line"), (p.o("img_level", p.o("img_level", m, 2), 0), "Both"))): view(p, p.o("img_paint", p.o("img_stretch", v), 0), f"v{k}", name, (20 + 340 * (k % 2), 20 + 290 * (k // 2), 330, 270))
p.save()

p = pic("a clear picture out of many noisy ones", "average"); m = p.o("img_sample", 0); dark = p.o("img_noise", m, 90.0, 0)
with p.loop("while") as l:
    held = l.keep(dark); part = p.ask("part", "Share of the new one", (860, 20, 200, 86), slide(0.01, 1, 0.05)); now = p.o("img_noise", l.into(m), 90.0, l.i); mean = p.o("img_blend", held, now, part); l.then(held, mean); view(p, now, "v1", "Each picture", (20, 20, 400, 300)); view(p, mean, "v2", "Running mean", (440, 20, 400, 300)); p.live(p.o("img_compare", mean, l.into(m))[0], "c", "Off the clean picture by", (20, 334, 820, 180), 300); p.stop(l, (920, 444, 140, 70), 60)
p.save()

p = pic("find what is wrong with a part", "faults"); good = p.o("img_text", p.o("img_draw", p.o("img_draw", p.o("img_new", 320, 200, 0x2a6b3a), 3, 60.0, 50.0, 120.0, 150.0, 2.0, 0x181818), 3, 190.0, 60.0, 270.0, 100.0, 2.0, 0x181818), p.text("U7 R12"), 230.0, 135.0, 16.0, 0.0, 0xffffff)
with p.loop("while") as l:
    g = l.into(good); a, b = p.flip("a", "A scratch", (460, 20, 95, 80)), p.flip("b", "A missing part", (565, 20, 95, 80), value=True); bad = p.pick(p.o("img_draw", g, 0, 130.0, 30.0, 180.0, 80.0, 2.0, 0xc0c0c0), a, g); bad = p.pick(p.o("img_draw", bad, 3, 190.0, 60.0, 270.0, 100.0, 1.0, 0x2a6b3a), b, bad); now = p.o("img_noise", bad, 5.0, l.i)
    ok, n, x, y, w = p.o("img_faults", now, g, 35.0, 8.0); view(p, p.o("img_mark", p.o("img_overlay", now, w, 0xff2020, 0.6), x, y, 40.0, 40.0, 0xffd60a), "view", "Camera", (20, 20, 420, 280)); p.lamp(ok, "ok", "Good", (460, 114, 200, 110), "jewel", tone="#35c45f"); p.show(n, "n", "Faults", (460, 234, 200, 60), num(rep="i32")); p.stop(l, (520, 304, 140, 66), 80)
p.save()

p = pic("two stains in one picture", "stains"); m = p.o("img_camera", 1.0, 2, 3)[0]
with p.loop("while") as l:
    img = l.into(m); far = p.ask("far", "Green lies off by", (460, 20, 200, 86), slide(0, 20, 3)); g = p.o("img_move", img, far, 0.0); k = p.o("img_new", 320, 240); view(p, p.o("img_colours", img, g, k), "view", "Red and green: yellow where both are", (20, 20, 420, 330)); c, a, b, o = p.o("img_colocalize", img, g, 80.0, 80.0)
    for q, (v, name) in enumerate(((c, "Correlation (Pearson)"), (a, "Red with green (Manders)"), (o, "Overlap"))): p.show(v, f"o{q}", name, (460, 116 + 70 * q, 200, 60), big(3))
    p.stop(l, (520, 330, 140, 66), 80)
p.save()

p = pic("two pictures joined into one", "stitch"); m = p.o("img_sample", 0, 5); at = lambda *v: p.o("array_const", props=dict(type="[dbl]", value=list(v))); a, b = p.o("img_crop", m, at(0, 0, 250, 290)), p.o("img_crop", m, at(163, 9, 237, 291)); part = p.o("img_crop", b, at(5, 80, 70, 130)); f = p.o("img_match", a, part, 500.0, 1)
view(p, a, "v1", "Left picture", (20, 20, 260, 300)); view(p, b, "v2", "Right picture", (300, 20, 260, 300)); dx, dy = f[1] - 39.5, f[2] - 144.5; view(p, p.o("img_stitch", a, b, dx, dy), "v3", "Joined where they are alike", (20, 340, 540, 400)); p.show(dx, "x", "The right one lies at x", (580, 20, 180, 60), big(2)); p.show(dy, "y", "and y", (580, 90, 180, 60), big(2)); p.show(f[3], "s", "Score", (580, 160, 180, 60), big(0)); p.save()

p = pic("which way fibres run", "direction")
with p.loop("while") as l:
    t, n = p.ask("t", "Direction (°)", (460, 20, 200, 190), num("dial", -90, 90, 30)), p.ask("n", "Noise", (460, 224, 200, 86), slide(0, 100, 30)); g = p.o("img_band", p.o("img_noise", p.o("img_new", 460, 460, 0x808080), 60.0, 3), 1.0, 9.0); long = p.o("img_kernel", g, p.o("array_const", props=dict(type="[[dbl]]", value=[[1] * 25]))); now = p.o("img_noise", p.o("img_stretch", p.o("img_crop", p.o("img_rotate", long, t, False, 128.0), p.o("array_const", props=dict(type="[dbl]", value=[90, 110, 280, 240])))), n, l.i)
    a, order = p.o("img_direction", now); view(p, now, "view", "Fibres", (20, 20, 420, 360)); p.show(a, "a", "Main direction (°)", (460, 324, 200, 60), big(1)); p.show(order, "o", "Order, 0 to 1", (460, 394, 200, 60), big(2)); p.stop(l, (300, 394, 140, 60), 150)
p.save()

# --- the real camera
def cam(p, w=640, h=480, at=(460, 20, 260, 60), mirrored=False):
    """The camera in a loop, by the name on the panel; empty: the first one."""
    return p.o("img_live", p.ask("cam", "Camera (empty: the first)", at, dict(style="line", value=""), "str_control"), w, h, mirrored)

p = pic("live camera", "live")
with p.loop("while") as l:
    m, n, age, names, _ = cam(p, 320, 240); how = ring(p, "how", "Show", (460, 94, 260, 64), "As it is, Grey, Edges, Black and white, Cartoon, Upside down"); grey = p.o("img_plane", m, 0)
    is_ = lambda k: p.o("eq", how, k)
    v = p.pick(grey, is_(1), m); v = p.pick(p.o("img_edges", grey, 1.5, 6.0)[0], is_(2), v); v = p.pick(p.o("img_auto_threshold", grey)[0], is_(3), v); v = p.pick(p.o("img_rotate", m, 180.0), is_(5), v)
    v = p.pick(p.o("img_overlay", p.o("img_blur", m, 2.5), p.o("img_edges", grey, 1.5, 6.0)[1], 0x101010, 1.0), is_(4), v)
    view(p, v, "view", "Camera", (20, 20, 420, 330)); p.show(names, "names", "Cameras of this computer", (460, 172, 260, 110), {}, "array_indicator"); p.show(n, "n", "Picture", (460, 296, 120, 60), num(rep="i32")); s, c = p.o("img_histogram", grey); p.plot(p.pair(s, c), "h", "Its shades", (20, 364, 420, 180), look="area"); p.stop(l, (580, 390, 140, 70), 1)
p.save()

p = pic("live camera, follow what you box", "live-follow"); none = p.o("img_noise", p.o("img_new", 40, 40, 0x808080), 40.0, 1)
with p.loop("while") as l:
    now = p.o("img_plane", cam(p, 320, 240)[0], 0); pat, x0, y0, on = l.keep(none), l.keep(160.0), l.keep(120.0), l.keep(p.o("bool_const", props=dict(value=False)))
    b = box(p, "view"); learn = p.press("learn", "", (460, 94, 260, 50), text="Follow what is in the box"); new = p.pick(p.o("img_crop", now, b), learn, pat); l.then(pat, new); has = p.o("or", learn, on); l.then(on, has)
    mid = lambda k: p.fn("array_index", b, k) + p.fn("array_index", b, k + 2) / 2.0
    ok, x, y, score, angle = p.o("img_follow", now, new, p.pick(mid(0), learn, x0), p.pick(mid(1), learn, y0), 45.0, 600.0, p.pick(25.0, has, 0.0)); l.then(x0, x); l.then(y0, y); ok = p.o("and", ok, has); w, h = p.o("img_info", new)[:2]
    view(p, p.pick(p.o("img_mark", now, one(p, x), one(p, y), p.o("to_dbl", w), p.o("to_dbl", h), 0x00c853, False), ok, now), "view", "Camera: drag a box round something", (20, 20, 420, 340), [130, 90, 60, 60]); view(p, new, "pat", "What it looks for", (460, 158, 120, 110)); p.lamp(ok, "ok", "In sight", (600, 158, 120, 110), "square")
    p.show(x, "x", "x (pixels)", (460, 282, 125, 60), big(1)); p.show(y, "y", "y (pixels)", (595, 282, 125, 60), big(1)); p.live(p.pair(x, y), "c", "Its way", (20, 374, 420, 190), 300, names="x, y", ylabel="Pixels"); p.show(score, "s", "Score of 1000", (460, 356, 260, 60), big(0)); p.stop(l, (580, 480, 140, 70), 1)
p.save()

p = pic("live camera, find a colour", "live-colour")
with p.loop("while") as l:
    m = cam(p, 320, 240)[0]; c = p.ask("c", "Colour to look for", (460, 94, 260, 70), num("colour", 0, 0xffffff, 0xd23b30, "i32")); tol = p.ask("tol", "Tolerance", (460, 178, 260, 86), slide(5, 200, 60)); bw, x, y, part = p.o("img_find_colour", m, c, tol); a = p.o("img_particles", p.o("img_largest" , p.o("img_morph", bw, 2, 2.0)), 40)
    view(p, p.o("img_mark", m, a[1], a[2], 40.0, 40.0, 0x101010, False, True), "view", "Camera", (20, 20, 420, 330)); view(p, bw, "bw", "Where that colour is", (460, 278, 160, 130)); p.show(part, "part", "Share (%)", (635, 278, 85, 60), big(1)); p.live(part, "g", "Share of the picture (%)", (20, 364, 420, 180), 300); p.stop(l, (580, 460, 140, 70), 1)
p.save()

p = pic("live camera, tell when something moves", "live-motion"); black = p.o("img_new", 320, 240, 0)
with p.loop("while") as l:
    now = p.o("img_plane", cam(p, 320, 240)[0], 0); old = l.keep(black); l.then(old, now); t = p.ask("t", "How different", (460, 94, 260, 86), slide(5, 100, 25)); bw = p.o("img_threshold", p.o("img_blur", p.o("img_math", now, old, 2), 1.0), t, 255.0); part = p.o("img_stats", bw)[0] / 2.55
    view(p, p.o("img_overlay", now, bw, 0xff2d2d, 0.6), "view", "Camera", (20, 20, 420, 330)); p.lamp(part > 0.5, "m", "Something moves", (460, 194, 260, 120), "jewel", tone="#ff3b30"); p.live(part, "c", "Changed (%)", (20, 364, 420, 180), 300); p.stop(l, (580, 460, 140, 70), 1)
p.save()

p = pic("live camera, colour of a place over time", "live-shades")
with p.loop("while") as l:
    m = cam(p, 320, 240)[0]; q = p.o("img_crop", m, box(p, "view")); mean = [p.o("img_stats", p.o("img_plane", q, k))[0] for k in (1, 2, 3)]
    view(p, m, "view", "Camera: drag a box on the place to measure", (20, 20, 420, 340), [130, 90, 60, 60])
    for k, name in enumerate(("Red", "Green", "Blue")): p.show(mean[k], f"o{k}", name, (460 + 90 * k, 94, 80, 60), big(0))
    p.live(p.pair(*mean), "c", "Mean of the box", (20, 374, 700, 190), 600, names="Red, Green, Blue", ylabel="Shade", curves=[dict(colour=c) for c in ("#e0483e", "#2f9e4f", "#2f6fd6")]); view(p, q, "q", "The place", (460, 168, 260, 100)); p.stop(l, (580, 284, 140, 70), 1)
p.save()

p = pic("live camera, read a barcode", "live-barcode"); empty = p.text("")
with p.loop("while") as l:
    m = p.o("img_plane", cam(p)[0], 0); ok, t, kind = p.o("img_read_barcode", m); last = l.keep(empty); now = p.pick(t, ok, last); l.then(last, now)
    view(p, m, "view", "Hold a barcode before the camera", (20, 20, 420, 330)); p.words(now, "o", "Last one read", (460, 94, 260, 60), "line"); p.lamp(ok, "ok", "In sight", (460, 168, 260, 110), "square"); p.stop(l, (580, 294, 140, 70), 1)
p.save()
