"""Examples of the blocks one writes in, and of other programs. Called by examples.py."""
from more_examples import B, V, big, num

def code(p, kind, text, ins, outs, w=360, h=180, types=None):
    """`ins`: what is wired to each name. Gives the outputs."""
    text = text.strip("\n")
    n = p.add(kind, props=dict(code=text, ins=list(ins), outs=outs.split(), **(dict(types=types or ["dbl"] * len(outs.split())) if kind == "python_node" else {})), w=w, h=h)
    for k, v in enumerate(ins.values()): p.wire(v, f"{n['id']}.in {k}", p.at)
    return [V(p, f"{n['id']}.out {k}") for k in range(len(outs.split()))] + [V(p, f"{n['id']}.printed")] * (kind == "python_node")

p = B("Code: a damped wave in a Formula Node", "code-wave")
with p.loop("while") as l:
    f = p.ask("f", "Frequency (Hz)", (20, 20, 150, 150), num("knob", 0.5, 10, 3)); d = p.ask("d", "Damping", (20, 184, 150, 150), num("knob", 0, 3, 0.6))
    t, y, top = code(p, "formula_node", """
// The wave, its envelope and its peak
int32 i, n = 1000;
float64 t[1000], y[1000];
for (i = 0; i < n; i++) {
  t[i] = i * 5.0 / n;
  y[i] = exp(-damp * t[i]) * sin(2*pi*f*t[i]);
  if (y[i] > top) top = y[i];
}
""", dict(f=f, damp=d), "t y top", 460, 200)
    p.plot(p.pair(t, y), "g", "Damped wave", (190, 20, 560, 314), auto=False, min=-1, max=1, xlabel="Seconds"); p.show(top, "top", "Highest value", (190, 348, 180, 74), big(3))
    p.stop(l, (20, 348, 130, 74))
p.save()

p = B("Code: heat in a plate, worked out in a Formula Node", "code-heat")
rows = p.fn("array_init", p.fn("array_init", 0.0, 60), 60)
with p.loop("while") as l:
    held = l.keep(rows)
    hot = p.ask("hot", "Heater (°C)", (20, 20, 150, 150), num("knob", 0, 100, 80)); steps = p.ask("steps", "Steps each turn", (20, 184, 150, 90), num("slider", 1, 60, 20, "i32"))
    T, mean = code(p, "formula_node", """
/* Every point goes towards the mean of
   its four neighbours; the edge is cold. */
int32 n = sizeOfDim(T, 0), m = sizeOfDim(T, 1);
int32 s, i, j;
for (s = 0; s < steps; s++) {
  for (i = 20; i < 26; i++)
    for (j = 12; j < 48; j++) T[i][j] = hot;
  for (i = 1; i < n-1; i++)
    for (j = 1; j < m-1; j++)
      T[i][j] += 0.2 * (T[i-1][j] + T[i+1][j]
        + T[i][j-1] + T[i][j+1] - 4*T[i][j]);
}
mean = 0;
for (i = 0; i < n; i++)
  for (j = 0; j < m; j++) mean += T[i][j] / (n*m);
""", dict(T=held, hot=hot, steps=steps), "T mean", 470, 330)
    l.then(held, T); p.o("intensity_graph", T, id="map", label="Temperature of the plate", props=dict(view="map", auto=False, min=0, max=100), panel=(190, 20, 460, 400)); p.show(mean, "mean", "Mean (°C)", (20, 288, 150, 74), big(2))
    p.stop(l, (20, 376, 130, 74), 30)
p.save()

p = B("Code: how often each letter comes, in Python", "code-python")
text = p.typed("text", "Text", (20, 20, 420, 130), "Pack my box with five dozen liquor jugs.\\nThe quick brown fox jumps over the lazy dog.".replace("\\n", "\n"), "text")
counts, common, words, printed = code(p, "python_node", """
from collections import Counter
from string import ascii_lowercase as abc

letters = Counter(text.lower())
counts = [letters[c] for c in abc]
letters = Counter(dict(zip(abc, counts)))
common, n = letters.most_common(1)[0]
words = len(text.split())
for c, n in letters.most_common(5):
    print(c, "*" * n)
""", dict(text=text), "counts common words", 470, 230, ["[dbl]", "str", "i32"])
p.plot(counts, "g", "a to z", (20, 164, 420, 250), "graph", look="bars", xlabel="Letter (0 is a, 25 is z)"); p.words(common, "common", "Most frequent", (460, 20, 150, 74), "lcd"); p.show(words, "words", "Words", (460, 108, 150, 74), big(0, rep="i32")); p.words(printed, "printed", "What print() wrote", (460, 196, 250, 218), "terminal")
p.save()

p = B("Code: run a command of this computer", "code-command")
c = p.typed("c", "Command", (20, 20, 420, 64), "echo Hello from the command line")
out = p.o("sys_exec", c); p.words(out[0], "out", "Its output", (20, 98, 560, 190), "terminal"); p.show(out[2], "code", "Return code", (460, 20, 120, 64), big(0, rep="i32"))
p.save()
