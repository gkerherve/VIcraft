# VIcraft's side of the Python Node: runs the node's text each time it is
# asked to. Requests and answers are framed: two lengths, JSON, raw numbers.
import sys, os, io, json, struct, array, traceback
inp, out = sys.stdin.buffer, os.fdopen(os.dup(1), "wb")
os.dup2(2, 1)
sys.stdin = io.StringIO()

def send(head, blob=b""):
    text = json.dumps(head).encode()
    out.write(struct.pack("<II", len(text), len(blob)) + text + blob)
    out.flush()

def exactly(n):
    b = inp.read(n)
    if len(b) < n:
        sys.exit()
    return b

def decode(v, blob):
    if isinstance(v, dict):
        if "group" in v:
            return tuple(decode(q, blob) for q in v["group"])
        if "num" in v:
            return float(v["num"])
        a = array.array("d" if v["of"] == "dbl" else "i")
        size = a.itemsize * v["n"]
        a.frombytes(blob[v["at"]:v["at"] + size])
        return a.tolist()
    return [decode(q, blob) for q in v] if isinstance(v, list) else v

def encode(v, t, name, blob):
    def wrong(what):
        raise TypeError("“%s” should be %s, not %s." % (name, what, type(v).__name__))
    if hasattr(v, "tolist"):
        v = v.tolist()
    if t[0] == "[":
        if not hasattr(v, "__iter__") or isinstance(v, (str, dict)):
            wrong("a list")
        v = list(v)
        if t in ("[dbl]", "[i32]"):
            try:
                a = array.array("d", map(float, v)) if t == "[dbl]" else array.array("i", (round(q) for q in v))
            except (TypeError, ValueError):
                raise TypeError("“%s” should be a list of numbers." % name) from None
            at = len(blob)
            blob.extend(a.tobytes())
            return {"at": at, "n": len(a)}
        return [encode(q, t[1:-1], name, blob) for q in v]
    if t == "str":
        return str(v)
    if t == "bool":
        return bool(v)
    if isinstance(v, (str, list, tuple, dict)) or v is None:
        wrong("a number")
    v = float(v)
    return repr(v) if t == "dbl" else max(-2**31, min(2**31 - 1, round(v)))

send({"hello": "%d.%d.%d" % sys.version_info[:3]})
space = {"__name__": "__vicraft__"}
code = text = None
while True:
    a, b = struct.unpack("<II", exactly(8))
    ask = json.loads(exactly(a))
    blob = exactly(b)
    said = io.StringIO()
    sys.stdout = sys.stderr = said
    try:
        if ask.get("folder") and ask["folder"] not in sys.path:
            sys.path.insert(0, ask["folder"])
        if ask["code"] != text:
            code, text = compile(ask["code"], "node", "exec"), ask["code"]
        for name, v in ask["ins"]:
            space[name] = decode(v, blob)
        exec(code, space)
        back, more = [], bytearray()
        for name, t in ask["outs"]:
            if name not in space:
                raise NameError("the text gives “%s” no value." % name)
            back.append(encode(space[name], t, name, more))
        answer = ({"outs": back, "printed": said.getvalue()}, bytes(more))
    except SystemExit:
        answer = ({"error": "The text called exit().", "line": None}, b"")
    except BaseException as e:
        line = getattr(e, "lineno", None) if isinstance(e, SyntaxError) and e.filename == "node" else None
        for f in traceback.extract_tb(e.__traceback__):
            if f.filename == "node":
                line = f.lineno
        words = e.msg if isinstance(e, SyntaxError) else str(e)
        answer = ({"error": "%s: %s" % (type(e).__name__, words) if words else type(e).__name__, "line": line}, b"")
    send(*answer)
