"""Examples of files and dialogs. All they write goes into the folder for
temporary files. Called by examples.py."""
import math
from data_examples import CAT
from more_examples import B, V, big, num, whole

def do(p, kind, err, *ins):
    """A block for files, after the one whose error is `err`. Gives its outputs, the error last."""
    k = len(CAT[kind]["in"]) - 1
    return p.o(kind, *ins, *[None] * (k - len(ins)), err)
folder = lambda p, name: p.fn("path_build", p.fn("path_known", 1), p.text(name))
said = lambda p, e, panel: p.words(p.fn("error_status", e)[1], "err", "Error, if any", panel, "line")

p = B("Files: log a measurement into numbered files", "file-log"); dir_ = folder(p, "VIcraft examples"); e = do(p, "file_folder_new", None, dir_); path, e = do(p, "file_next", e, dir_, p.text("run.csv"))
p.words(path, "path", "This run goes to", (20, 20, 560, 60), "path")
with p.loop("for", p.o("num_const", props=dict(value=40, rep="i32"))) as l:
    t = l.i * 0.05; v = p.fn("sin", t * 4.0) + p.fn("random") * 0.2; to, held = l.into(path), l.keep(e)
    done = do(p, "file_write_sheet", held, to, p.many(p.many(t, v)), p.text("Time (s), Voltage (V)"), None, None, 4, True); l.then(held, done); p.live(v, "live", "Measured now (V)", (20, 100, 270, 230), 40, auto=False, min=-1.5, max=1.5); p.o("wait", 5)
    end = held[:-3] + "out"
rows, cols, head, e = do(p, "file_read_sheet", V(p, end), path); p.plot(p.pair(p.fn("array_index", cols, 0), p.fn("array_index", cols, 1)), "g", "Read back from the file", (310, 100, 270, 230)); p.show(head, "head", "Its header", (20, 350, 270, 90), {}, "array_indicator"); p.show(p.fn("array_size", rows), "n", "Rows", (310, 350, 110, 60), num(rep="i32")); said(p, e, (430, 350, 150, 60)); p.save()

p = B("Files: what is in a folder", "file-folder"); of = p.fn("path_known", p.ask("of", "Folder", (20, 20, 180, 64), num("ring", 0, 6, 1, "i32", items="Home, Temporary files, Desktop, Documents, Downloads, Pictures, Music"))); pat = p.typed("pat", "Pattern", (220, 20, 180, 60), "*"); files, dirs, e = p.o("file_list", of, pat)
p.words(of, "where", "It is", (420, 20, 270, 60), "path"); p.show(p.fn("array_size", files), "n", "Files", (20, 100, 100, 60), num(rep="i32")); p.show(p.fn("array_size", dirs), "m", "Folders", (140, 100, 100, 60), num(rep="i32"))
with p.loop("for") as l:
    f = l.into(files, True); there, isdir, size, when, ro, _ = p.o("file_info", f); name = p.fn("path_strip", f)[1]
    row = l.out(p.many(name, p.join(p.fn("num_to_str", size / 1000.0, 1), p.text(" kB")), p.fn("date_text", p.text("%Y-%m-%d %H:%M"), when)), True)
p.show(row, "table", "Name, size, changed", (20, 180, 670, 280), dict(style="table"), "array_indicator"); said(p, e, (260, 100, 430, 60)); p.save()

p = B("Files: remember the settings", "file-settings"); ini = p.fn("path_build", p.fn("path_known", 1), p.text("vicraft-example.ini")); p.words(ini, "path", "Kept in", (20, 20, 480, 60), "path")
sec, k1, k2 = p.text("Last time"), p.text("name"), p.text("runs"); name, _, found, e = do(p, "file_config_read", None, ini, sec, k1, p.text("nobody yet")); _, runs, again, e = do(p, "file_config_read", e, ini, sec, k2, p.text("0"))
p.words(name, "last", "Who ran it last", (20, 100, 230, 60), "line"); p.lamp(found, "found", "There was a file", (270, 100, 130, 60)); new = runs + 1.0; p.show(new, "runs", "Times it ran", (20, 180, 230, 74), big(0))
me = p.typed("me", "Your name", (270, 180, 230, 60), "Ada"); sec = p.text("Last time"); e = do(p, "file_config_write", e, ini, sec, p.text("name"), me); e = do(p, "file_config_write", e, ini, p.text("Last time"), p.text("runs"), p.fn("num_to_str", new, 0)); all_, e = do(p, "file_read", e, ini); p.words(all_, "all", "The file", (20, 274, 480, 130), "terminal"); said(p, e, (20, 420, 480, 60)); p.save()

p = B("Files: make a sound file and look at it", "file-sound"); wav = p.fn("path_build", p.fn("path_known", 1), p.text("vicraft-chord.wav")); p.words(wav, "path", "Play this file", (20, 20, 560, 60), "path"); rate = 44100.0
f = p.ask("f", "Lowest tone (Hz)", (20, 100, 270, 86), num("slider", 110, 880, 220)); t = p.o("sig_ramp", 44100, 0.0, 1.0); w = t * (2 * math.pi); tone = lambda q: p.fn("sin", w * (f * q)); left = (tone(1.0) + tone(1.25) + tone(1.5)) * p.fn("exp", t * -3.0) * 0.3
e = do(p, "file_wav_write", None, wav, left, None, rate, 0); l_, r_, hz, sec, e = do(p, "file_wav_read", e, wav); p.show(sec, "sec", "Seconds", (310, 100, 120, 74), big(2)); p.show(hz, "hz", "Rate (Hz)", (450, 100, 130, 74), big(0))
p.plot(p.fn("array_subset", l_, 0, 2000), "wave", "Its first 45 ms", (20, 206, 270, 220), "graph"); freq, amp = p.fn("sig_fft", l_, rate)[:2]; p.plot(p.pair(p.fn("array_subset", freq, 0, 2000), p.fn("array_subset", amp, 0, 2000)), "spec", "Its tones (Hz)", (310, 206, 270, 220)); said(p, e, (20, 440, 560, 60)); p.save()

p = B("Files: LabVIEW's TDMS, two channels", "file-tdms"); path = p.fn("path_build", p.fn("path_known", 1), p.text("vicraft-example.tdms")); p.words(path, "path", "File", (20, 20, 560, 60), "path"); t = p.o("sig_ramp", 500, 0.0, 1.0); g = p.text("Engine")
e = do(p, "file_tdms_write", None, path, g, p.text("Speed"), p.fn("sin", t * 20.0) * 100.0 + 900.0, 500.0, False); e = do(p, "file_tdms_write", e, path, g, p.text("Heat"), 90.0 - p.fn("exp", t * -4.0) * 60.0, 500.0, True)
names, ch, rates, _, _, about, e = do(p, "file_tdms_read", e, path); k = p.ask("k", "Show channel", (20, 100, 160, 64), num("ring", 0, 1, 0, "i32", items="Speed, Heat")); p.plot(p.fn("array_index", ch, k), "g", "The channel", (200, 100, 380, 230), "graph")
p.show(names, "names", "Channels", (20, 184, 160, 146), {}, "array_indicator"); p.show(about, "about", "Properties", (20, 350, 400, 130), dict(style="lines"), "array_indicator"); said(p, e, (440, 350, 140, 60)); p.save()

p = B("Files: ask before you do it", "file-dialogs"); name, no, e = do(p, "dlg_text", None, p.text("What is your name?"), p.text("Ada")); like = p.o("cluster_const", props=dict(type="{Sample:str,Points:i32,Noisy:bool}", value=["Copper", 200, True])); v, no2, e = do(p, "dlg_values", e, p.join(p.text("Hello "), name, p.text(". What shall I measure?")), like)
yes, e = do(p, "dlg_choice", e, p.text("Shall I show the curve?"), p.text("Show it"), p.text("No")); s, n, z = (lambda r: [type(name)(p, f"{r}.element {k}") for k in range(3)])(p.o("unbundle_name", v, props=dict(names=["Sample", "Points", "Noisy"])).rsplit(".", 1)[0])
x = p.o("sig_ramp", n, 0.0, 10.0); y = p.fn("sin", x) + p.o("sig_noise", n) * p.pick(0.2, z, 0.0); none = p.o("array_init", 0.0, 0); p.words(s, "s", "Sample", (20, 20, 230, 60), "line"); p.show(v, "v", "Your answers", (20, 100, 230, 150), {}, "cluster_indicator"); p.plot(p.pick(y, yes, none), "g", "The curve", (270, 20, 400, 300), "graph"); e = do(p, "dlg_message", e, p.text("That was all.")); said(p, e, (20, 270, 230, 60)); p.save()
