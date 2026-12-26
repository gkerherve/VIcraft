"""Examples of clusters. Called by examples.py."""
from more_examples import B, big, num, whole

take = lambda p, c, *names: (lambda r: r if len(names) > 1 else r[0])([type(c)(p, f"{n}.element {k}") for n in [p.o("unbundle_name", c, props=dict(names=list(names))).rsplit(".", 1)[0]] for k in range(len(names))])
put = lambda p, c, **new: p.o("bundle_name", c, *new.values(), props=dict(names=[n.replace("_", " ") for n in new]))

p = B("Clusters: one wire for a whole sample", "cluster-sample")
with p.loop("while") as l:
    c = p.ask("sample", "Sample", (20, 20, 250, 190), dict(type="{Name:str,Mass (g):dbl,Volume (cm³):dbl,Wet:bool}", value=["Gold ring", 5.8, 0.31, False]), "cluster_control")
    m, v, wet, name = take(p, c, "Mass (g)", "Volume (cm³)", "Wet", "Name"); m = p.pick(m * 0.98, wet, m); d = m / v
    p.show(d, "density", "Density (g/cm³)", (290, 20, 240, 74), big(2)); p.words(p.join(name, p.text(": "), p.pick(p.text("heavier than lead"), d > 11.3, p.text("lighter than lead"))), "says", "What it is", (290, 104, 240, 60), "line")
    p.show(put(p, c, **{"Mass (g)": m}), "dry", "The sample, dried", (20, 226, 250, 190), {}, "cluster_indicator"); p.stop(l, (290, 340, 130, 70), 60)
p.save()

p = B("Clusters: a table of planets, sorted", "cluster-planets"); by = p.ask("by", "Sort by", (20, 20, 180, 64), num("ring", 0, 3, 1, "i32", items="Planet, Distance, Radius, Moons")); down = p.flip("down", "Largest first", (220, 20, 120, 64), "check")
of = lambda id, label, t, v: p.o("array_const", id=id, label=label, props=dict(type=t, value=v))
names = of("names", "Planet", "[str]", ["Mercury", "Venus", "Earth", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune"]); far = of("far", "Distance", "[dbl]", [0.39, 0.72, 1, 1.52, 5.2, 9.58, 19.2, 30.1]); r = of("r", "Radius", "[dbl]", [2440, 6052, 6371, 3390, 69911, 58232, 25362, 24622]); moons = of("moons", "Moons", "[i32]", [0, 0, 1, 2, 95, 146, 28, 16])
s = p.fn("sort_clusters", p.o("index_bundle", names, far, r, moons, props=dict(n=4)), by, down)[0]
p.show(s, "table", "Planet, distance (Earth = 1), radius (km), moons", (20, 94, 430, 250), dict(style="shown"), "array_indicator"); p.show(p.fn("array_index", s, 0), "first", "The first of them", (470, 94, 220, 190), {}, "cluster_indicator"); p.save()

p = B("Clusters: a bouncing ball kept in a shift register", "cluster-ball")
with p.loop("while") as l:
    g, keep = p.ask("g", "Gravity (m/s²)", (20, 20, 200, 86), num("slider", 0, 25, 9.81)), p.ask("keep", "Kept at a bounce", (240, 20, 200, 86), num("slider", 0, 1, 0.85)); again = p.press("again", "Throw it", (460, 20, 120, 64), text="Again")
    at, p.at = p.at, l.before; start = p.o("cluster_const", props=dict(type="{Height:dbl,Speed:dbl,Bounces:i32}", value=[3, 0, 0])); p.at = at
    first = l.into(start); ball = l.keep(start); h, v, n = take(p, ball, "Height", "Speed", "Bounces"); v = v - g * 0.02; h2 = h + v * 0.02; hit = h2 < 0.0
    new = p.o("bundle_name", ball, p.pick(-h2, hit, h2), p.pick(-(v * keep), hit, v), p.pick(p.fn("inc", n), hit, n), props=dict(names=["Height", "Speed", "Bounces"])); l.then(ball, p.pick(first, again, new))
    p.show(new, "ball", "The ball", (460, 116, 230, 150), {}, "cluster_indicator"); p.live(p.pick(-h2, hit, h2), "g1", "Height (m)", (20, 116, 420, 260), 400, auto=False, min=0, max=3.5); p.stop(l, (460, 290, 130, 70), 20)
p.save()

p = B("Clusters: settings as JSON text", "cluster-json")
with p.loop("while") as l:
    c = p.ask("set", "Settings", (20, 20, 260, 190), dict(type="{Port:str,Baud:i32,Log:bool,Channels:[i32]}", value=["COM3", 115200, True, [0, 1, 5]]), "cluster_control"); j = p.fn("json_write", c, True); p.words(j, "json", "As JSON", (300, 20, 280, 190), "terminal")
    t = p.ask("text", "Type JSON here", (20, 230, 260, 150), dict(style="code", value='{\n  "Port": "COM7",\n  "Channels": [2, 3]\n}'), "str_control"); p.show(p.fn("json_read", t, c), "read", "Read into the same type; the rest comes from Settings", (300, 230, 280, 190), {}, "cluster_indicator"); p.stop(l, (20, 396, 130, 60), 100)
p.save()
