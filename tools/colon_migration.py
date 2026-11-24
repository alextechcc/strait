#!/usr/bin/env python3
"""Rewrites `&` (narrowing) as `:` in the language's text (OPEN_QUESTIONS 76).

`:` is looser than `|`, where `&` was tighter, so an `&` beside a `|` is put in parentheses:
`Leaf | Node & { … }` becomes `Leaf | (Node: { … })`. A narrowed thing written before a `:`
that separates (a `for`'s `k & P: v`) is put in parentheses too. Spacing follows the style:
no space before `:`, one after.

Where the language is written:
- `.graph` files: everything; in comments, the code in backticks and in ``` blocks;
- Markdown: ```graph, ``` and ```text blocks, and code in backticks;
- Rust: the bodies of `graph!`, and string literals (whole in tests and examples, the code in
  backticks elsewhere), and the code in backticks of comments.

    tools/colon_migration.py FILE...      rewrites the files in place, printing counts
"""
import re, sys

class Tok:
    __slots__ = ("kind", "text", "start", "end", "children", "close")
    def __init__(s, kind, text, start, end):
        s.kind, s.text, s.start, s.end = kind, text, start, end
        s.children, s.close = None, None

OPEN = {"(": ")", "[": "]", "{": "}"}
WORD = re.compile(r"\^*[A-Za-z_][A-Za-z0-9_]*")

def tokenize(src, esc, fmt):
    """Tokens of language text. `esc`: inside a Rust string, where a quote is `\\"`.
    `fmt`: a Rust format string, where `{{` and `}}` are braces and `{x}` is a hole of Rust's."""
    toks = []
    i, n = 0, len(src)
    q = '\\"' if esc else '"'
    while i < n:
        c = src[i]
        if c.isspace():
            i += 1; continue
        if src.startswith("//", i) and not esc:
            j = src.find("\n", i); j = n if j < 0 else j
            toks.append(Tok("comment", src[i:j], i, j)); i = j; continue
        # texts and regexes, with their prefix
        m = re.match(r"[frt]?", src[i:])
        pre = m.group(0) if src.startswith(q, i + len(m.group(0))) and (i == 0 or not re.match(r"[A-Za-z0-9_]", src[i-1])) else ""
        if src.startswith(q, i + len(pre)):
            j = i + len(pre) + len(q)
            while j < n and not src.startswith(q, j):
                if esc and src.startswith("\\\\", j): j += 2; continue
                if not esc and src[j] == "\\": j += 2; continue
                j += 1
            j = min(n, j + len(q))
            toks.append(Tok("str", src[i:j], i, j)); i = j; continue
        if fmt and src.startswith("{{", i):
            toks.append(Tok("open", "{", i, i + 2)); i += 2; continue
        if fmt and src.startswith("}}", i):
            toks.append(Tok("close", "}", i, i + 2)); i += 2; continue
        if fmt and c == "{":
            j = src.find("}", i); j = n if j < 0 else j + 1
            toks.append(Tok("atom", src[i:j], i, j)); i = j; continue
        if c in OPEN:
            toks.append(Tok("open", c, i, i + 1)); i += 1; continue
        if c in ")]}":
            toks.append(Tok("close", c, i, i + 1)); i += 1; continue
        m = WORD.match(src, i)
        if m:
            toks.append(Tok("word", m.group(0), i, m.end())); i = m.end(); continue
        for op in ("&&", "||", "=>", "->", "::", "..=", ".."):
            if src.startswith(op, i):
                toks.append(Tok("op", op, i, i + len(op))); i += len(op); break
        else:
            toks.append(Tok("op", c, i, i + 1)); i += 1
    return toks

def tree(toks):
    root, stack = [], []
    cur = root
    for t in toks:
        if t.kind == "open":
            t.children = []
            cur.append(t); stack.append((cur, t)); cur = t.children
        elif t.kind == "close" and stack:
            cur, g = stack.pop(); g.close = t
        else:
            cur.append(t)
    return root

SEP_OPS = {",", ";", "=>", ":", "->"}
SEP_WORDS = {"for", "in", "match"}

def last_pos(item):
    return item.close.end if item.kind == "open" and item.close else item.end

def process(items, src, edits, stats):
    for it in items:
        if it.kind == "open" and it.children is not None:
            process(it.children, src, edits, stats)
    # segments between separators
    segs, cur = [], []
    for it in items:
        if it.kind == "comment":
            continue
        if (it.kind == "op" and it.text in SEP_OPS) or (it.kind == "word" and it.text in SEP_WORDS):
            segs.append((cur, it)); cur = []
        else:
            cur.append(it)
    segs.append((cur, None))
    for seg, after in segs:
        amps = [k for k, it in enumerate(seg) if it.kind == "op" and it.text == "&"
                and it.start > 0 and src[it.start-1].isspace() and it.end < len(src) and src[it.end].isspace()]
        if not amps:
            continue
        bars = [k for k, it in enumerate(seg) if it.kind == "op" and it.text == "|"]
        if bars:
            bounds = [-1] + bars + [len(seg)]
            for a, b in zip(bounds, bounds[1:]):
                part = seg[a+1:b]
                if any(k in amps for k in range(a+1, b)) and part:
                    edits.append((part[0].start, part[0].start, "("))
                    edits.append((last_pos(part[-1]), last_pos(part[-1]), ")"))
                    stats["parens"] += 1
        elif after is not None and after.kind == "op" and after.text == ":" and seg:
            edits.append((seg[0].start, seg[0].start, "("))
            edits.append((last_pos(seg[-1]), last_pos(seg[-1]), ")"))
            stats["parens"] += 1
        for k in amps:
            amp = seg[k]
            prev_end = last_pos(seg[k-1]) if k > 0 else amp.start
            nxt = seg[k+1].start if k + 1 < len(seg) else amp.end
            gap_before, gap_after = src[prev_end:amp.start], src[amp.end:nxt]
            # a chain written over lines keeps its lines, the `:` at the end of each
            gap = gap_after if "\n" in gap_after else gap_before if "\n" in gap_before else " "
            edits.append((prev_end, nxt, ":" + gap))
            stats["amps"] += 1

def holes_with_amp(src):
    """f"…"/t"…" holes that hold an `&`: reported, rewritten by hand."""
    return [m.group(0) for m in re.finditer(r'[ft]"[^"\n]*\{[^}"\n]* & [^}"\n]*\}', src)]

def convert(src, esc=False, fmt=False, stats=None):
    stats = stats if stats is not None else {"amps": 0, "parens": 0}
    toks = tokenize(src, esc, fmt)
    edits = []
    process(tree(toks), src, edits, stats)
    for t in toks:
        if t.kind == "comment":
            new = convert_comment(t.text, stats)
            if new != t.text:
                edits.append((t.start, t.end, new))
    out, pos = [], 0
    for a, b, r in sorted(edits, key=lambda e: (e[0], e[1])):
        if a < pos:
            continue
        out.append(src[pos:a]); out.append(r); pos = b
    out.append(src[pos:])
    return "".join(out)

def convert_ticks(text, stats, esc=False):
    """The code in backticks of prose."""
    def one(m):
        code = m.group(1)
        if " & " not in code:
            return m.group(0)
        return "`" + convert(code, esc=esc, stats=stats) + "`"
    return re.sub(r"`([^`\n]+(?:\n[^`\n]+)?)`", one, text)

def convert_comment(text, stats):
    return convert_ticks(text, stats)

def convert_graph(src, stats):
    # comments: their backticks, and the lines of ``` blocks written in doc comments
    lines = src.split("\n")
    out, fence = [], False
    code_lines = []
    for ln in lines:
        m = re.match(r"(\s*///?!?\s?)(.*)$", ln)
        if m and ln.lstrip().startswith("//"):
            body = m.group(2)
            if body.strip().startswith("```"):
                fence = not fence; out.append(ln); continue
            if fence:
                out.append(m.group(1) + convert(body, stats=stats)); continue
            # code set in by four spaces, as Markdown writes it
            c = re.match(r"(\s*//[/!]?)(\s{4,})(.*)$", ln)
            if c and " & " in c.group(3):
                out.append(c.group(1) + c.group(2) + convert(c.group(3), stats=stats)); continue
        out.append(ln)
    return convert("\n".join(out), stats=stats)

def convert_md(src, stats):
    out = []
    fence = re.compile(r"(^[ \t]*(```|~~~)[^\n]*\n.*?^[ \t]*\2[ \t]*$)", re.S | re.M)
    pos = 0
    for m in fence.finditer(src):
        out.append(convert_ticks(src[pos:m.start()], stats))
        block = m.group(1)
        head = re.match(r"[ \t]*(```|~~~)([^\n]*)\n", block)
        lang = head.group(2).strip()
        body = block[head.end():]
        close = body.rfind(head.group(1))
        if lang in ("", "graph", "text"):
            out.append(block[:head.end()] + convert_graph(body[:close], stats) + body[close:])
        else:
            out.append(block)
        pos = m.end()
    out.append(convert_ticks(src[pos:], stats))
    return "".join(out)

def rust_strings(src):
    """(start, end, raw, hashes) of each string literal of Rust source, comments skipped."""
    i, n = 0, len(src)
    while i < n:
        if src.startswith("//", i):
            j = src.find("\n", i); j = n if j < 0 else j
            yield ("comment", i, j); i = j; continue
        if src.startswith("/*", i):
            j = src.find("*/", i); j = n if j < 0 else j + 2
            i = j; continue
        m = re.match(r'(b?r)(#*)"', src[i:])
        if m and (i == 0 or not re.match(r"[A-Za-z0-9_]", src[i-1])):
            end = '"' + m.group(2)
            j = src.find(end, i + len(m.group(0)))
            j = n if j < 0 else j + len(end)
            yield ("raw", i + len(m.group(0)), j - len(end)); i = j; continue
        if src[i] == "'" and re.match(r"'(\\.|[^\\'])'", src[i:]):
            i += len(re.match(r"'(\\.|[^\\'])'", src[i:]).group(0)); continue
        if src[i] == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            yield ("str", i + 1, j); i = j + 1; continue
        i += 1

def graph_macros(src):
    for m in re.finditer(r"graph!\s*\{", src):
        start = m.end(); depth = 1; j = start
        while j < len(src) and depth:
            if src[j] == "{": depth += 1
            elif src[j] == "}": depth -= 1
            elif src[j] == '"':
                j += 1
                while j < len(src) and src[j] != '"':
                    j += 2 if src[j] == "\\" else 1
            j += 1
        yield (start, j - 1)

def convert_rust(src, whole_strings, stats):
    edits = []
    macros = list(graph_macros(src))
    for a, b in macros:
        edits.append((a, b, convert_graph(src[a:b], stats)))
    inside = lambda k: any(a <= k < b for a, b in macros)
    for kind, a, b in rust_strings(src):
        if inside(a):
            continue
        text = src[a:b]
        if kind == "comment":
            new = convert_ticks(text, stats)
        elif whole_strings:
            fmt = "{{" in text or "}}" in text
            new = convert(text, esc=(kind == "str"), fmt=fmt, stats=stats)
        else:
            new = convert_ticks(text, stats, esc=(kind == "str"))
        if new != text:
            edits.append((a, b, new))
    out, pos = [], 0
    for a, b, r in sorted(edits):
        if a < pos:
            continue
        out.append(src[pos:a]); out.append(r); pos = b
    out.append(src[pos:])
    return "".join(out)

def main(files):
    total = {"amps": 0, "parens": 0}
    holes = []
    for f in files:
        src = open(f).read()
        stats = {"amps": 0, "parens": 0}
        if f.endswith(".graph"):
            new = convert_graph(src, stats)
        elif f.endswith(".md"):
            new = convert_md(src, stats)
        elif f.endswith(".rs"):
            whole = "/tests/" in f or "/examples/" in f or "/benches/" in f or f.endswith("_tests.rs") or f.endswith("/tests.rs")
            new = convert_rust(src, whole, stats)
        else:
            continue
        holes += [(f, h) for h in holes_with_amp(new)]
        if new != src:
            open(f, "w").write(new)
            print(f"{f}: {stats['amps']} `&`, {stats['parens']} parentheses")
        for k in total: total[k] += stats[k]
    print(f"total: {total['amps']} `&` rewritten, {total['parens']} groups put in parentheses")
    for f, h in holes:
        print(f"by hand (an `&` in a hole of f\"…\"): {f}: {h}")

if __name__ == "__main__":
    main(sys.argv[1:])
