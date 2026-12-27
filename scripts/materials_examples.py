"""Simulations of materials, each with its physics in one Formula Node, to be
changed as one likes. Checked against known results by engine/tests/materials.rs.
Called by examples.py."""
from more_examples import B, big, num, whole
from code_examples import code

def field(p, rows, cols=None): return p.fn("array_init", p.fn("array_init", 0.0, cols), rows) if cols else p.fn("array_init", 0.0, rows)
def again(p, x=20, y=20, text="Start again"): return p.fn("bool_to_num", p.press("again", "", (x, y, 150, 44), text=text))
def sim(name, file): return B("Materials: " + name, "mat-" + file)
knob = lambda lo, hi, v, **k: num("knob", lo, hi, v, **k)
slide = lambda lo, hi, v, **k: num("slider", lo, hi, v, **k)

p = sim("a magnet and its temperature (Ising, Monte Carlo)", "ising"); s0 = field(p, 80, 80)
with p.loop("while") as l:
    held = l.keep(s0); new = again(p); T = p.ask("T", "Temperature (J/k)", (20, 76, 150, 150), knob(0.5, 5, 1.8)); H = p.ask("H", "Field", (20, 236, 150, 86), slide(-1, 1, 0)); sweeps = p.ask("sweeps", "Sweeps each turn", (20, 330, 150, 86), whole("slider", 1, 20, 3))
    s, m, e = code(p, "formula_node", """
// Metropolis: a spin turns over if that lowers the energy,
// or else with the chance exp(-dE/T). It orders below T = 2.269.
int32 n = sizeOfDim(s, 0), k, a, b;
float64 dE;
if (turn == 0 || again)
  for (a = 0; a < n; a++) for (b = 0; b < n; b++) s[a][b] = rand() < 0.5 ? -1 : 1;
for (k = 0; k < sweeps * n * n; k++) {
  a = floor(rand() * n);  b = floor(rand() * n);
  dE = 2 * s[a][b] * (H + s[(a+1)%n][b] + s[(a+n-1)%n][b]
                        + s[a][(b+1)%n] + s[a][(b+n-1)%n]);
  if (dE <= 0 || rand() < exp(-dE / T)) s[a][b] = -s[a][b];
}
m = 0;  e = 0;
for (a = 0; a < n; a++) for (b = 0; b < n; b++) {
  m += s[a][b] / (n * n);
  e -= s[a][b] * (s[(a+1)%n][b] + s[a][(b+1)%n] + H) / (n * n);
}
""", dict(s=held, T=T, H=H, sweeps=sweeps, turn=l.i, again=new), "s m e", 560, 370)
    l.then(held, s); p.plot(s, "map", "Spins", (190, 20, 440, 400), "intensity_graph", auto=False, min=-1, max=1, map="blue", scale=False); p.live(m, "m", "Magnetisation", (650, 20, 380, 190), auto=False, min=-1, max=1); p.live(e, "e", "Energy of each spin (J)", (650, 230, 380, 190)); p.stop(l, (20, 424, 150, 60), 20)
p.save()

p = sim("atoms that wander (diffusion, Monte Carlo)", "walk"); at0 = field(p, 20000)
with p.loop("while") as l:
    held = l.keep(at0); time0 = l.keep(0.0); new = again(p); jumps = p.ask("jumps", "Jumps each turn", (20, 76, 150, 86), whole("slider", 1, 50, 5)); drift = p.ask("drift", "Drift (field)", (20, 176, 150, 86), slide(-0.2, 0.2, 0))
    pos, t, x, count, theory, ms = code(p, "formula_node", """
// 20 000 atoms jump one place left or right. Einstein: the mean
// square of the distance grows as the number of jumps (2Dt).
int32 n = sizeOfDim(pos, 0), k, j, b;
float64 x[201], count[201], theory[201], mean, var;
if (turn == 0 || again) { t = 0;  for (k = 0; k < n; k++) pos[k] = 0; }
for (k = 0; k < n; k++)
  for (j = 0; j < jumps; j++) pos[k] += rand() < 0.5 + drift/2 ? 1 : -1;
t += jumps;
for (k = 0; k < n; k++) {
  ms += pos[k]**2 / n;
  b = floor((pos[k] + 201) / 2);
  if (b >= 0 && b < 201) count[b] += 1.0 / n / 2;
}
mean = drift * t;  var = t * (1 - drift**2);
for (b = 0; b < 201; b++) {
  x[b] = 2*b - 200;
  theory[b] = exp(-(x[b] - mean)**2 / (2*var)) / sqrt(2*pi*var);
}
""", dict(pos=held, t=time0, jumps=jumps, drift=drift, turn=l.i, again=new), "pos t x count theory ms", 560, 390)
    l.then(held, pos); l.then(time0, t)
    p.plot(p.many(p.pair(x, count), p.pair(x, theory)), "g", "Where the atoms are", (190, 20, 620, 330), names="Atoms, Theory", xlabel="Distance (jumps)", ylabel="Share"); p.show(t, "t", "Jumps so far", (190, 366, 190, 74), big(0)); p.show(ms, "ms", "Mean square distance", (396, 366, 200, 74), big(0)); p.stop(l, (20, 366, 150, 74), 60)
p.save()

p = sim("carbon into steel (carburising, Fick)", "carbon"); c0 = field(p, 151)
with p.loop("while") as l:
    held = l.keep(c0); time0 = l.keep(0.0); new = again(p); T = p.ask("T", "Furnace (°C)", (20, 76, 150, 150), knob(850, 1100, 930)); cs = p.ask("cs", "Carbon at the surface (%)", (20, 236, 170, 86), slide(0.4, 1.4, 1.0)); core = p.ask("core", "Carbon in the steel (%)", (20, 330, 170, 86), slide(0, 0.4, 0.2))
    c, h, z, theory, depth, D = code(p, "formula_node", """
// Fick's second law in steps, 3 mm deep. For carbon in austenite
// D0 = 2.3e-5 m2/s and Q = 148 kJ/mol. Each turn is 6 minutes.
int32 n = sizeOfDim(c, 0), k, j, m;
float64 z[151], theory[151], old[151], dx = 2e-5, dt, u, q;
D = 2.3e-5 * exp(-148000 / (8.314 * (T + 273.15)));
if (turn == 0 || again) { h = 0;  for (k = 0; k < n; k++) c[k] = core; }
m = ceil(360 * D / (0.4 * dx**2));  dt = 360.0 / m;
for (j = 0; j < m; j++) {
  c[0] = cs;
  for (k = 0; k < n; k++) old[k] = c[k];
  for (k = 1; k < n-1; k++) c[k] += D*dt/dx**2 * (old[k-1] - 2*old[k] + old[k+1]);
  c[n-1] = c[n-2];
}
h += 0.1;
for (k = 0; k < n; k++) {
  z[k] = k * dx * 1000;
  u = z[k] / 1000 / (2 * sqrt(D * h * 3600));  q = 1 / (1 + 0.3275911*u);
  theory[k] = cs - (cs - core) * (1 - exp(-u*u) * q*(0.254829592 + q*(-0.284496736
     + q*(1.421413741 + q*(-1.453152027 + q*1.061405429)))));
  if (c[k] > 0.4) depth = z[k];
}
""", dict(c=held, h=time0, T=T, cs=cs, core=core, turn=l.i, again=new), "c h z theory depth D", 620, 430)
    l.then(held, c); l.then(time0, h)
    p.plot(p.many(p.pair(z, c), p.pair(z, theory)), "g", "Carbon in the steel", (210, 20, 600, 330), auto=False, min=0, max=1.5, names="Worked out in steps, Theory at one temperature", xlabel="Depth (mm)", ylabel="Carbon (%)"); p.show(h, "h", "Hours", (210, 366, 150, 74), big(1)); p.show(depth, "depth", "Above 0.4 % down to (mm)", (376, 366, 200, 74), big(2)); p.show(D, "D", "D (m²/s)", (592, 366, 218, 74), num("digital", format="sci", digits=2)); p.stop(l, (20, 424, 150, 60), 60)
p.save()

p = sim("grains that grow (Potts, Monte Carlo)", "grains"); g0 = field(p, 120, 120)
with p.loop("while") as l:
    held = l.keep(g0); time0 = l.keep(0.0); new = again(p); T = p.ask("T", "Temperature (J/k)", (20, 76, 150, 150), knob(0, 1, 0.2)); pins = p.ask("pins", "Particles that pin (%)", (20, 236, 150, 86), slide(0, 5, 0))
    g, t, size_ = code(p, "formula_node", """
// Each point has the orientation of its grain, 1 to 60. It takes that
// of a neighbour if that makes no more boundary. 0: a particle.
int32 n = sizeOfDim(g, 0), k, a, b, d, dE, edge;
float64 old, q;
if (turn == 0 || again) {
  t = 0;
  for (a = 0; a < n; a++) for (b = 0; b < n; b++)
    g[a][b] = rand() < pins/100 ? 0 : 1 + floor(rand() * 60);
}
for (k = 0; k < 2*n*n; k++) {
  a = floor(rand() * n);  b = floor(rand() * n);  old = g[a][b];
  d = floor(rand() * 4);
  q = d == 0 ? g[(a+1)%n][b] : d == 1 ? g[(a+n-1)%n][b] : d == 2 ? g[a][(b+1)%n] : g[a][(b+n-1)%n];
  if (old == 0 || q == 0 || q == old) continue;
  dE = 0;
  for (d = 0; d < 9; d++) if (d != 4) {
    float64 v = g[(a + n + d/3 - 1 - (d%3)/3.0) % n][(b + n + d%3 - 1) % n];
    dE += (v != q) - (v != old);
  }
  if (dE <= 0 || (T > 0 && rand() < exp(-dE / T))) g[a][b] = q;
}
t += 2;
for (a = 0; a < n; a++) for (b = 0; b < n; b++)
  edge += (g[a][b] != g[(a+1)%n][b]) + (g[a][b] != g[a][(b+1)%n]);
size = 2.0*n*n / max(edge, 1);
""", dict(g=held, t=time0, T=T, pins=pins, turn=l.i, again=new), "g t size", 620, 470)
    l.then(held, g); l.then(time0, t)
    p.plot(g, "map", "Grains", (190, 20, 440, 400), "intensity_graph", auto=False, min=0, max=60, scale=False); p.live(size_, "size", "Mean size of the grains (points)", (650, 20, 380, 300)); p.show(t, "t", "Sweeps", (650, 340, 180, 74), big(0)); p.stop(l, (20, 340, 150, 74), 20)
p.save()

p = sim("an alloy that comes apart (Cahn–Hilliard)", "spinodal"); c0 = field(p, 96, 96)
with p.loop("while") as l:
    held = l.keep(c0); time0 = l.keep(0.0); new = again(p, text="Quench again"); mean = p.ask("mean", "Composition", (20, 76, 150, 86), slide(-0.6, 0.6, 0)); view = p.ask("k", "Width of the boundary", (20, 176, 150, 86), slide(0.5, 1, 1))
    c, t, kept = code(p, "formula_node", """
// The free energy (c^2-1)^2/4 has two hollows: rich (1) and poor (-1).
// dc/dt is the Laplacian of (c^3 - c - k * Laplacian of c).
int32 n = sizeOfDim(c, 0), a, b, s;
float64 mu[96][96];
if (turn == 0 || again) {
  t = 0;
  for (a = 0; a < n; a++) for (b = 0; b < n; b++) c[a][b] = mean + 0.1*(rand() - 0.5);
}
for (s = 0; s < 20; s++) {
  for (a = 0; a < n; a++) for (b = 0; b < n; b++)
    mu[a][b] = c[a][b]**3 - c[a][b] - k*(c[(a+1)%n][b] + c[(a+n-1)%n][b]
             + c[a][(b+1)%n] + c[a][(b+n-1)%n] - 4*c[a][b]);
  for (a = 0; a < n; a++) for (b = 0; b < n; b++)
    c[a][b] += 0.02*(mu[(a+1)%n][b] + mu[(a+n-1)%n][b]
             + mu[a][(b+1)%n] + mu[a][(b+n-1)%n] - 4*mu[a][b]);
}
t += 0.4;
for (a = 0; a < n; a++) for (b = 0; b < n; b++) kept += c[a][b] / (n*n);
""", dict(c=held, t=time0, mean=mean, k=view, turn=l.i, again=new), "c t kept", 580, 400)
    l.then(held, c); l.then(time0, t)
    p.plot(c, "map", "Composition: rich and poor", (190, 20, 440, 400), "intensity_graph", auto=False, min=-1, max=1, map="split"); p.plot(c, "solid", "The same, as a surface: drag to turn it", (650, 20, 440, 400), "intensity_graph", view="surface", auto=False, min=-1.2, max=1.2, map="split"); p.show(t, "t", "Time", (20, 276, 150, 64), big(1)); p.show(kept, "kept", "Mean (must stay)", (20, 354, 150, 64), big(4)); p.stop(l, (20, 432, 150, 60), 20)
p.save()

p = sim("electrons shot into a solid (Monte Carlo, SEM)", "electrons")
with p.loop("while") as l:
    n0 = l.keep(0.0); b0 = l.keep(0.0); new = again(p)
    pick = p.ask("what", "Material", (20, 76, 150, 86), num("ring", 0, 5, 2, "i32", items="Carbon, Aluminium, Silicon, Copper, Silver, Gold")); E0 = p.ask("E0", "Beam (keV)", (20, 176, 150, 150), knob(2, 30, 20))
    x, z, n, back, eta, KO = code(p, "formula_node", """
// Joy's way: Rutherford scattering with screening, and Bethe's law
// (as Joy and Luo changed it) for the energy lost between two hits.
// Good for light elements; gold gives 0.54 back, where 0.48 is measured
// (Mott's scattering would be better there).
float64 x[6000], z[6000];
float64 Z, A, rho, J, E, al, s, L, R, cp, sp, psi, u, v, w, X, Y, D, u2, v2, w2, q;
int32 k, e, i;
switch (what) {
  case 0: Z = 6;  A = 12.011; rho = 2.26; break;    // C
  case 1: Z = 13; A = 26.982; rho = 2.70; break;    // Al
  case 2: Z = 14; A = 28.086; rho = 2.33; break;    // Si
  case 3: Z = 29; A = 63.546; rho = 8.96; break;    // Cu
  case 4: Z = 47; A = 107.87; rho = 10.49; break;   // Ag
  default: Z = 79; A = 196.97; rho = 19.3;          // Au
}
if (turn == 0 || again) { n = 0;  back = 0; }
J = (9.76*Z + 58.5 / Z**0.19) / 1000;               // keV
for (i = 0; i < 6000; i++) { x[i] = 0; z[i] = 0; }
for (e = 0; e < 200; e++) {
  E = E0;  X = 0;  Y = 0;  D = 0;  u = 0;  v = 0;  w = 1;  n++;
  while (E > 0.5) {
    al = 0.0034 * Z**0.67 / E;
    s = 5.21e-21 * (Z/E)**2 * 4*pi / (al*(1 + al)) * ((E + 511)/(E + 1024))**2;
    L = -A / (6.022e23 * rho * s) * ln(1 - rand());  // cm
    X += L*u;  Y += L*v;  D += L*w;
    if (k < 5998) { x[k] = X*1e4;  z[k] = D < 0 ? 0.0 : -D*1e4;  k++; }
    if (D < 0) { back++;  break; }
    E -= L * 78500 * rho * Z / (A*E) * ln(1.166*(E + 0.85*J) / J);
    R = rand();  cp = 1 - 2*al*R / (1 + al - R);  sp = sqrt(max(0, 1 - cp*cp));
    psi = 2*pi*rand();
    if (abs(w) > 0.99999) { u2 = sp*cos(psi);  v2 = sp*sin(psi);  w2 = cp*sign(w); }
    else {
      q = sqrt(1 - w*w);
      u2 = u*cp + sp*(u*w*cos(psi) - v*sin(psi)) / q;
      v2 = v*cp + sp*(v*w*cos(psi) + u*sin(psi)) / q;
      w2 = w*cp - sp*q*cos(psi);
    }
    u = u2;  v = v2;  w = w2;
  }
  if (k < 5999) { x[k] = 0.0/0.0;  z[k] = 0.0/0.0;  k++;  x[k] = 0;  z[k] = 0;  k++; }
}
eta = back / n;
KO = 0.0276 * A * E0**1.67 / (Z**0.889 * rho);       // Kanaya and Okayama, um
""", dict(what=pick, E0=E0, n=n0, back=b0, turn=l.i, again=new), "x z n back eta KO", 660, 560)
    l.then(n0, n); l.then(b0, back)
    p.plot(p.pair(x, z), "g", "Paths of some of the electrons", (190, 20, 560, 420), xlabel="µm", ylabel="Depth (µm)"); p.show(eta, "eta", "Share that comes back", (770, 20, 200, 74), big(3)); p.show(KO, "KO", "Reach, Kanaya–Okayama (µm)", (770, 110, 200, 74), big(2)); p.show(n, "n", "Electrons", (770, 200, 200, 74), big(0)); p.stop(l, (20, 366, 150, 74), 300)
p.save()

p = sim("where the electrons of XPS come from (Monte Carlo)", "xps")
with p.loop("while") as l:
    lam = p.ask("lam", "Attenuation length (nm)", (20, 20, 170, 86), slide(0.5, 5, 3)); ang = p.ask("ang", "Emission angle (°)", (20, 120, 170, 86), slide(0, 80, 0)); d = p.ask("d", "Oxide thickness (nm)", (20, 220, 170, 86), slide(0, 10, 2))
    z, count, theory, share, want, found = code(p, "formula_node", """
// 50 000 electrons start at any depth down to 10 lengths. One gets out
// if it meets no loss on its way, whose length is depth / cos(angle).
int32 k, b, m = 50000;
float64 z[60], count[60], theory[60], D, reach, out, top;
reach = lam * cos(ang * pi / 180);
for (k = 0; k < m; k++) {
  D = rand() * 10 * lam;
  if (-lam * ln(1 - rand()) < D / cos(ang * pi / 180)) continue;
  out++;
  if (D < d) top++;
  b = floor(D / (10*lam) * 100);
  if (b < 60) count[b]++;
}
for (b = 0; b < 60; b++) {
  z[b] = (b + 0.5) * lam / 10;
  count[b] = count[b] / max(out, 1);
  theory[b] = exp(-b*lam/10/reach) - exp(-(b+1)*lam/10/reach);
}
share = 100 * top / max(out, 1);           // of the signal, from the oxide
want = 100 * (1 - exp(-d / reach));        // the same, by Beer and Lambert
found = -reach * ln(1 - min(share, 99.999)/100);
""", dict(lam=lam, ang=ang, d=d), "z count theory share want found", 580, 460)
    p.plot(p.many(p.pair(z, count), p.pair(z, theory)), "g", "Depth that the signal comes from", (210, 20, 560, 330), names="Electrons, Theory", xlabel="Depth (nm)", ylabel="Share"); p.show(share, "share", "From the oxide (%)", (210, 366, 176, 74), big(1)); p.show(want, "want", "By the formula (%)", (402, 366, 176, 74), big(1)); p.show(found, "found", "Thickness it gives (nm)", (594, 366, 176, 74), big(2)); p.stop(l, (20, 366, 150, 74), 300)
p.save()

p = sim("atoms that melt (molecular dynamics)", "atoms"); a0 = field(p, 4, 144)
with p.loop("while") as l:
    held = l.keep(a0); new = again(p); T = p.ask("T", "Temperature (ε/k)", (20, 76, 150, 150), knob(0.05, 1.5, 0.2)); bath = p.fn("bool_to_num", p.flip("bath", "Hold temperature", (20, 236, 150, 74), value=True))
    s, x, y, temp, E = code(p, "formula_node", """
// 144 atoms with Lennard-Jones forces in a box without walls (velocity
// Verlet). Rows of s: x, y, and the speeds along them.
int32 n = sizeOfDim(s, 1), i, j, k;
float64 fx[144], fy[144], x[144], y[144], box = 15, dt = 0.005, dx, dy, r2, w, f, pot, kin, mx, my;
if (turn == 0 || again) {
  for (i = 0; i < n; i++) {
    s[0][i] = (i % 12 + 0.5*(floor(i/12) % 2)) * 1.12 + 0.5;
    s[1][i] = floor(i/12) * 0.97 + 1.5;
    s[2][i] = sqrt(-2*T*ln(1 - rand())) * cos(2*pi*rand());
    s[3][i] = sqrt(-2*T*ln(1 - rand())) * cos(2*pi*rand());
    mx += s[2][i] / n;  my += s[3][i] / n;
  }
  for (i = 0; i < n; i++) { s[2][i] -= mx;  s[3][i] -= my; }
}
for (k = 0; k <= 20; k++) {
  if (k > 0) for (i = 0; i < n; i++) { s[0][i] += dt*s[2][i];  s[1][i] += dt*s[3][i]; }
  pot = 0;
  for (i = 0; i < n; i++) { fx[i] = 0;  fy[i] = 0; }
  for (i = 0; i < n; i++) for (j = i+1; j < n; j++) {
    dx = s[0][i] - s[0][j];  dx -= box * floor(dx/box + 0.5);
    dy = s[1][i] - s[1][j];  dy -= box * floor(dy/box + 0.5);
    r2 = dx*dx + dy*dy;
    if (r2 > 9) continue;
    w = 1 / (r2*r2*r2);  f = 24*w*(2*w - 1) / r2;
    fx[i] += f*dx;  fx[j] -= f*dx;  fy[i] += f*dy;  fy[j] -= f*dy;
    pot += 4*w*(w - 1) + 0.005479;                  // 0 where it is cut off
  }
  // Half a push at the first and the last step, whole ones between.
  f = k == 0 || k == 20 ? dt/2 : dt;  kin = 0;
  for (i = 0; i < n; i++) {
    s[2][i] += f*fx[i];  s[3][i] += f*fy[i];
    kin += (s[2][i]**2 + s[3][i]**2) / 2;
  }
}
temp = kin / n;  E = (kin + pot) / n;
for (i = 0; i < n; i++) {
  if (bath) { f = sqrt(1 + 0.1*(T/temp - 1));  s[2][i] *= f;  s[3][i] *= f; }
  x[i] = mod(s[0][i], box);  y[i] = mod(s[1][i], box);
}
""", dict(s=held, T=T, bath=bath, turn=l.i, again=new), "s x y temp E", 660, 560)
    l.then(held, s)
    p.plot(p.pair(x, y), "g", "The atoms", (190, 20, 430, 420), curves=[dict(look="points", size=17)], auto=False, min=0, max=15, xauto=False, xmin=0, xmax=15); p.live(temp, "temp", "Temperature", (640, 20, 380, 200)); p.live(E, "E", "Energy of each atom (ε)", (640, 240, 380, 200)); p.stop(l, (20, 366, 150, 74), 20)
p.save()

p = sim("when does a filled plastic conduct? (percolation)", "percolation")
with p.loop("while") as l:
    runs0 = l.keep(0.0); yes0 = l.keep(0.0); new = again(p); fill = p.ask("fill", "Filler (%)", (20, 76, 150, 150), knob(30, 80, 58))
    g, runs, yes, through, chance = code(p, "formula_node", """
// Each place holds filler (1) by chance. What touches the left side is
// followed from neighbour to neighbour (2). It conducts if it arrives
// at the right. For large sheets that begins at 59.27 %.
int32 n = 100, a, b, k, last, d, i, j, qa[10000], qb[10000];
float64 g[100][100];
if (turn == 0 || again) { runs = 0;  yes = 0; }
for (a = 0; a < n; a++) for (b = 0; b < n; b++) g[a][b] = rand() < fill/100;
for (a = 0; a < n; a++) if (g[a][0] == 1) { g[a][0] = 2;  qa[last] = a;  qb[last] = 0;  last++; }
for (k = 0; k < last; k++) {
  if (qb[k] == n-1) through = 1;
  for (d = 0; d < 4; d++) {
    i = qa[k] + (d == 0) - (d == 1);  j = qb[k] + (d == 2) - (d == 3);
    if (i < 0 || j < 0 || i >= n || j >= n) continue;
    if (g[i][j] == 1) { g[i][j] = 2;  qa[last] = i;  qb[last] = j;  last++; }
  }
}
runs++;  yes += through;  chance = 100 * yes / runs;
""", dict(fill=fill, runs=runs0, yes=yes0, turn=l.i, again=new), "g runs yes through chance", 580, 400)
    l.then(runs0, runs); l.then(yes0, yes)
    p.plot(g, "map", "Filler, and what is joined to the left side (bright)", (190, 20, 440, 400), "intensity_graph", auto=False, min=0, max=2, scale=False); p.lamp(through > 0.5, "on", "It conducts", (650, 20, 200, 80)); p.show(chance, "chance", "Samples that conduct (%)", (650, 116, 200, 74), big(1)); p.show(runs, "runs", "Samples", (650, 206, 200, 74), big(0)); p.stop(l, (20, 346, 150, 74), 200)
p.save()

p = sim("new grains in a cold-worked metal (Avrami)", "avrami"); g0 = field(p, 120, 120); n0 = field(p, 3, 2000)
with p.loop("while") as l:
    held = l.keep(g0); seeds = l.keep(n0); time0 = l.keep(0.0); new = again(p); rate = p.ask("rate", "New grains each step", (20, 76, 150, 86), slide(0.2, 5, 1)); speed = p.ask("speed", "Speed of growth", (20, 176, 150, 86), slide(0.1, 1, 0.4))
    g, seed, t, X, th = code(p, "formula_node", """
// Grains are born anywhere at any time, and grow at one speed until
// they meet. Avrami: X = 1 - exp(-pi/3 * rate * speed^2 * t^3).
int32 n = sizeOfDim(g, 0), most = sizeOfDim(seed, 1), a, b, k, r, i, j;
float64 R, area = n*n;
if (turn == 0 || again || t >= 200) {
  t = 0;
  for (a = 0; a < n; a++) for (b = 0; b < n; b++) g[a][b] = 0;
  // Row 0: when each is born; rows 1 and 2: where.
  R = 0;
  for (k = 0; k < most; k++) {
    R -= ln(1 - rand()) / rate;  seed[0][k] = R;
    seed[1][k] = rand() * n;  seed[2][k] = rand() * n;
  }
}
t += 1;
for (k = 0; k < most && seed[0][k] < t; k++) {
  R = speed * (t - seed[0][k]);  r = ceil(min(R, n/2));
  for (a = -r; a <= r; a++) for (b = -r; b <= r; b++) {
    i = mod(floor(seed[1][k]) + a, n);  j = mod(floor(seed[2][k]) + b, n);
    if (g[i][j] == 0 && a*a + b*b <= R*R) g[i][j] = 10 + mod(k*37, 50);
  }
}
for (a = 0; a < n; a++) for (b = 0; b < n; b++) X += 100 * (g[a][b] > 0) / area;
theory = 100 * (1 - exp(-pi/3 * rate/area * speed**2 * t**3));
""", dict(g=held, seed=seeds, t=time0, rate=rate, speed=speed, turn=l.i, again=new), "g seed t X theory", 600, 490)
    l.then(held, g); l.then(seeds, seed); l.then(time0, t)
    p.plot(g, "map", "New grains (dark: still cold-worked)", (190, 20, 440, 400), "intensity_graph", auto=False, min=0, max=60, scale=False); p.live(p.pair(X, th), "X", "Done (%), and Avrami’s law", (650, 20, 400, 300), history=200, auto=False, min=0, max=100, names="Simulation, Avrami"); p.show(t, "t", "Steps", (650, 340, 180, 74), big(0)); p.stop(l, (20, 340, 150, 74), 60)
p.save()

p = sim("a thin film, atom by atom (deposition, Monte Carlo)", "film"); h0 = field(p, 60, 60)
with p.loop("while") as l:
    held = l.keep(h0); new = again(p); flux = p.ask("flux", "Layers each turn", (20, 76, 150, 86), slide(0.05, 1, 0.2)); hops = p.ask("hops", "Reach of the atoms", (20, 176, 150, 86), whole("slider", 0, 3, 0))
    h, thick, rough, theory = code(p, "formula_node", """
// Atoms land anywhere, then go to the lowest place within reach.
// If they cannot move, the roughness is the square root of the thickness.
int32 n = sizeOfDim(h, 0), k, a, b, i, j, a2, b2, ba, bb;
if (turn == 0 || again) for (a = 0; a < n; a++) for (b = 0; b < n; b++) h[a][b] = 0;
for (k = 0; k < flux * n * n; k++) {
  a = floor(rand() * n);  b = floor(rand() * n);  ba = a;  bb = b;
  for (i = -hops; i <= hops; i++) for (j = -hops; j <= hops; j++) {
    a2 = mod(a + i, n);  b2 = mod(b + j, n);
    if (h[a2][b2] < h[ba][bb]) { ba = a2;  bb = b2; }
  }
  h[ba][bb]++;
}
for (a = 0; a < n; a++) for (b = 0; b < n; b++) thick += h[a][b] / (n*n);
for (a = 0; a < n; a++) for (b = 0; b < n; b++) rough += (h[a][b] - thick)**2 / (n*n);
rough = sqrt(rough);  theory = sqrt(thick);
""", dict(h=held, flux=flux, hops=hops, turn=l.i, again=new), "h thick rough theory", 560, 360)
    l.then(held, h)
    p.plot(h, "solid", "The film: drag to turn it", (190, 20, 520, 420), "intensity_graph", view="surface"); p.live(p.pair(rough, theory), "r", "Roughness (layers)", (730, 20, 360, 300), names="Film, If atoms cannot move"); p.show(thick, "thick", "Thickness (layers)", (730, 340, 200, 74), big(1)); p.stop(l, (20, 366, 150, 74), 60)
p.save()

p = sim("how sure is my result? (Monte Carlo errors)", "errors")
with p.loop("while") as l:
    ask = lambda k, id, label, v: p.ask(id, label, (20 + 170 * (k % 2), 20 + 80 * (k // 2), 155, 64), num("numeric", 0, 1e6, v))
    F, dF, L, dL, w, dw, th, dth, ext, dext = (ask(k, *q) for k, q in enumerate((("F", "Force (N)", 1200), ("dF", "± force", 12), ("L", "Length (mm)", 50), ("dL", "± length", 0.1), ("w", "Width (mm)", 10), ("dw", "± width", 0.05), ("th", "Thickness (mm)", 2), ("dth", "± thickness", 0.05), ("ext", "Stretch (mm)", 0.0143), ("dext", "± stretch", 0.0005))))
    x, count, bell, mean, sd, law = code(p, "formula_node", """
// Measure 100 000 times, each value off by its own chance error, and see
// how the result spreads. Put your own formula in the line "y =".
int32 k, j, b, m = 100000;
float64 v[5], q[5], e[5], x[80], count[80], bell[80], y, sum, sq, best, lo, step;
v[0] = F;   v[1] = L;   v[2] = w;   v[3] = th;   v[4] = ext;
e[0] = dF;  e[1] = dL;  e[2] = dw;  e[3] = dth;  e[4] = dext;
// The usual law of errors, for a product and quotient, in GPa
best = F*L / (w*th*ext) / 1000;
for (j = 0; j < 5; j++) law += (e[j] / v[j])**2;
law = best * sqrt(law);
lo = best - 5*law;  step = 10*law / 80;
for (k = 0; k < m; k++) {
  for (j = 0; j < 5; j++) q[j] = v[j] + e[j] * sqrt(-2*ln(1 - rand())) * cos(2*pi*rand());
  y = q[0]*q[1] / (q[2]*q[3]*q[4]) / 1000;    // Young's modulus
  sum += y;  sq += (y - best)**2;
  b = floor((y - lo) / step);
  if (b >= 0 && b < 80) count[b] += 1 / (m*step);
}
mean = sum / m;  sd = sqrt(sq/m - (mean - best)**2);
for (b = 0; b < 80; b++) {
  x[b] = lo + (b + 0.5)*step;
  bell[b] = exp(-(x[b] - best)**2 / (2*law**2)) / (law * sqrt(2*pi));
}
""", dict(F=F, dF=dF, L=L, dL=dL, w=w, dw=dw, th=th, dth=dth, ext=ext, dext=dext), "x count bell mean sd law", 640, 480)
    p.plot(p.many(p.pair(x, count), p.pair(x, bell)), "g", "Young’s modulus", (370, 20, 560, 330), names="Simulation, Usual law of errors", xlabel="GPa"); p.show(mean, "mean", "Mean (GPa)", (370, 366, 176, 74), big(2)); p.show(sd, "sd", "± simulated", (562, 366, 176, 74), big(2)); p.show(law, "law", "± by the usual law", (754, 366, 176, 74), big(2)); p.stop(l, (20, 430, 150, 60), 400)
p.save()
