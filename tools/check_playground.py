#!/usr/bin/env python3
"""Bundle the `th06_web` crate into one Rust source file and compile-check it
through the Rust Playground API (no local Rust toolchain needed).

Usage:
    python tools/check_playground.py                     # bundle + compile-check
    python tools/check_playground.py --out bundle.rs     # also save bundle
    python tools/check_playground.py --filter Stage.rs   # only show errors mapped to Stage.rs
    python tools/check_playground.py --tests             # run `cargo test` on Playground
    python tools/check_playground.py --max-errors 80

Error messages are rewritten to point at the original source file and line:
  `--> src/lib.rs:4123:9` becomes `--> src/Stage.rs:187:9` (file: original line).

Bundling rules:
  * `#[path = "Foo.rs"] [pub] mod Foo;` -> `mod Foo { <contents> }` (path relative
    to the declaring file's directory).
  * plain `[pub] mod foo;` -> `foo.rs` or `foo/mod.rs`.
  * inner attributes/doc comments (`#![...]`, `//!`, `/*! */`) of nested files are
    replaced with blank lines so line numbers stay intact.
  * crate-wide `#![allow(...)]` is injected into every inlined module.
"""
import json
import os
import re
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "src")
API = "https://play.rust-lang.org/execute"

ALLOW = ("#[allow(non_snake_case, non_upper_case_globals, non_camel_case_types, static_mut_refs, "
         "unused_variables, unused_mut, unused_assignments, dead_code, unused_imports, unused_parens, "
         "unused_must_use, unreachable_patterns, unused_unsafe, unused_braces, unused_comparisons, "
         "unused_labels, unused_macros, unused_doc_comments, clippy::all)]")

# one mod declaration: preceding attributes, then `mod Name;`
MOD_RE = re.compile(
    r'(?P<attrs>(?:^[ \t]*#\[[^\]]*\][ \t]*\n)*)'
    r'^(?P<indent>[ \t]*)(?P<vis>pub(?:\([^)]*\))?[ \t]+)?mod[ \t]+(?P<name>[A-Za-z_][A-Za-z0-9_]*)[ \t]*;[ \t]*\n?',
    re.M,
)
PATH_ATTR_RE = re.compile(r'#\[\s*path\s*=\s*"([^"]+)"\s*\]')
INNER_ATTR_LINE_RE = re.compile(r'^\s*#!\[[^\]]*\]\s*;?\s*$')


def sanitize_nested(text: str) -> str:
    """Blank out inner attributes / inner doc comments, keeping line count."""
    # block inner doc comments /*! ... */ -> keep newlines
    text = re.sub(r'/\*!.*?\*/', lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)
    lines = text.split("\n")
    for i, ln in enumerate(lines):
        if INNER_ATTR_LINE_RE.match(ln) or ln.lstrip().startswith("//!"):
            lines[i] = ""
    return "\n".join(lines)


class Bundler:
    def __init__(self):
        self.lines = []   # output lines
        self.map = []     # (relpath, orig_line) or None, parallel to self.lines
        self.files = []

    def emit(self, line, loc=None):
        self.lines.append(line)
        self.map.append(loc)

    def emit_text(self, text, rel, first_line=1, map_lines=True):
        parts = text.split("\n")
        # a trailing newline at end of file yields a final empty part: fine
        for i, p in enumerate(parts):
            self.emit(p, (rel, first_line + i) if map_lines else None)

    def bundle_file(self, path, is_root=False):
        rel = os.path.relpath(path, ROOT).replace("\\", "/")
        self.files.append(rel)
        with open(path, "r", encoding="utf-8-sig") as f:
            text = f.read()
        if not is_root:
            text = sanitize_nested(text)
        base_dir = os.path.dirname(path)
        pos = 0  # char offset in text
        line_at_pos = 1
        for m in MOD_RE.finditer(text):
            if m.start() < pos:
                continue
            attrs = m.group("attrs") or ""
            pm = PATH_ATTR_RE.search(attrs)
            name = m.group("name")
            if pm:
                child = os.path.normpath(os.path.join(base_dir, pm.group(1)))
            else:
                c1 = os.path.join(base_dir, name + ".rs")
                c2 = os.path.join(base_dir, name, "mod.rs")
                if os.path.exists(c1):
                    child = c1
                elif os.path.exists(c2):
                    child = c2
                else:
                    continue
            # emit the text before the match, line-mapped
            before = text[pos:m.start()]
            self._emit_segment(text, pos, m.start(), rel)
            start_line = text.count("\n", 0, m.start()) + 1
            other_attrs = PATH_ATTR_RE.sub("", attrs).strip()
            # Mod header lines (unmapped but aligned to the original decl line)
            header = f"{m.group('indent')}{other_attrs + ' ' if other_attrs else ''}{m.group('vis') or ''}mod {name} {{"
            self.emit(header, None)
            self.emit(ALLOW, None)
            self.emit("#[allow(dead_code)] const _: () = ();", None)
            self.bundle_file(child, is_root=False)
            self.emit("}", None)
            pos = m.end()
        self._emit_segment(text, pos, len(text), rel)

    def _emit_segment(self, text, a, b, rel):
        if b <= a:
            return
        seg = text[a:b]
        start_line = text.count("\n", 0, a) + 1
        parts = seg.split("\n")
        for i, p in enumerate(parts):
            self.emit(p, (rel, start_line + i))


def build():
    b = Bundler()
    b.bundle_file(os.path.join(SRC, "lib.rs"), is_root=True)
    return "\n".join(b.lines) + "\n", b


def run_playground(code, mode="debug", crate_type="lib", tests=False, edition="2021"):
    payload = {
        "channel": "stable",
        "mode": mode,
        "edition": edition,
        "crateType": crate_type,
        "tests": tests,
        "code": code,
        "backtrace": False,
    }
    req = urllib.request.Request(
        API,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=240) as r:
        return json.loads(r.read().decode("utf-8"))


LOC_RE = re.compile(r'(?:-->|:::|panicked at|at )\s*(?:src/)?(?:lib|main)\.rs:(\d+)(?::(\d+))?')
LOC_RE2 = re.compile(r'src/(?:lib|main)\.rs:(\d+)(?::(\d+))?')


def rewrite_locations(stderr, bundler):
    mapping = bundler if isinstance(bundler, list) else bundler.map
    def repl2(m):
        ln = int(m.group(1))
        col = m.group(2)
        loc = mapping[ln - 1] if 0 < ln <= len(mapping) else None
        if loc is None:
            return m.group(0)
        f, ol = loc
        return f"{f}:{ol}" + (f":{col}" if col else "")
    return LOC_RE2.sub(repl2, stderr)


def strip_comment(line):
    """Remove a trailing `//` comment that is outside string/char literals."""
    in_str = False
    in_char = False
    esc = False
    i = 0
    n = len(line)
    while i < n:
        c = line[i]
        if in_str:
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = False
        elif in_char:
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == "'":
                in_char = False
        else:
            if c == '"':
                in_str = True
            elif c == "'":
                in_char = True
            elif c == "/" and i + 1 < n and line[i + 1] == "/":
                return line[:i]
        i += 1
    return line


def is_ident_char(c):
    return c.isalnum() or c == "_"


def minify_line(line):
    """Remove whitespace outside string/char literals, keeping one space
    between adjacent identifier characters."""
    out = []
    in_str = False
    in_char = False
    esc = False
    prev = None
    pending_space = False
    for c in line:
        if in_str or in_char:
            out.append(c)
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif in_str and c == '"':
                in_str = False
            elif in_char and c == "'":
                in_char = False
            continue
        if c == '"':
            if pending_space and prev is not None and is_ident_char(prev):
                out.append(" ")
            in_str = True
            out.append(c)
            prev = c
            pending_space = False
        elif c == "'":
            if pending_space and prev is not None and is_ident_char(prev):
                out.append(" ")
            in_char = True
            out.append(c)
            prev = c
            pending_space = False
        elif c.isspace():
            pending_space = True
        else:
            left_tok = prev is not None and (is_ident_char(prev) or prev == '"' or prev == "'")
            right_tok = is_ident_char(c) or c == '"' or c == "'"
            if pending_space and left_tok and right_tok:
                out.append(" ")
            if pending_space and prev in ("/", "&", "|") and c == prev:
                out.append(" ")
            if pending_space and prev == "/" and c == "*":
                out.append(" ")
            if pending_space and prev in ("<", ">") and c == "-":
                out.append(" ")
            out.append(c)
            prev = c
            pending_space = False
    return "".join(out)


def squeeze(code, bundler):
    """Drop blank lines, comments and redundant per-module allow attributes so
    the payload fits the Playground request size limit. Returns (code, mapping)."""
    out = []
    mp = []
    skip = 0
    for i, line in enumerate(code.split("\n")):
        stripped = line.strip()
        if skip > 0:
            skip += line.count("(") - line.count(")")
            continue
        if not stripped:
            continue
        if stripped.startswith("//"):
            continue
        if stripped.startswith("#[allow("):
            skip = line.count("(") - line.count(")")
            continue
        line = strip_comment(line)
        stripped = line.strip()
        if not stripped:
            continue
        out.append(minify_line(stripped))
        mp.append(bundler.map[i] if i < len(bundler.map) else None)
    return "\n".join(out) + "\n", mp


def filter_errors(stderr, flt, max_errors):
    err = rewrite_locations(stderr, MAP if MAP is not None else BUNDLER.map)
    blocks = re.split(r'\n(?=(?:error|warning)(?:\[|\:))', err)
    out = []
    other = 0
    for blk in blocks:
        if not re.match(r'error', blk):
            continue
        if flt and flt.lower() not in blk.lower():
            # still show errors that are not mapped anywhere (e.g. crate-level)
            if "-->" in blk:
                other += 1
                continue
        out.append(blk)
    res = "\n".join(out[:max_errors])
    if other:
        res += f"\n... ({other} error block(s) in other files hidden by --filter {flt})"
    return res


BUNDLER = None
MAP = None


def main():
    global BUNDLER, MAP
    args = sys.argv[1:]
    tests = "--tests" in args
    out_path = args[args.index("--out") + 1] if "--out" in args else None
    flt = args[args.index("--filter") + 1] if "--filter" in args else None
    max_errors = int(args[args.index("--max-errors") + 1]) if "--max-errors" in args else 40
    mode = args[args.index("--mode") + 1] if "--mode" in args else "debug"
    code, BUNDLER = build()
    MAP = BUNDLER.map
    if "--no-squeeze" not in args and len(code) > 700_000:
        code, MAP = squeeze(code, BUNDLER)
    if out_path:
        with open(out_path, "w", encoding="utf-8") as f:
            f.write(code)
        print(f"bundled {len(code)} bytes, {len(code.splitlines())} lines, {len(BUNDLER.files)} files -> {out_path}")
    res = run_playground(code, mode=mode, crate_type="lib", tests=tests)
    ok = res.get("success")
    print("SUCCESS" if ok else "FAILED")
    stdout = res.get("stdout") or ""
    stderr = res.get("stderr") or ""
    if tests:
        # show test summary lines
        for ln in stdout.splitlines():
            if ln.startswith("test ") or ln.startswith("running ") or ln.startswith("test result"):
                print(ln)
        if ok and "test result" not in stdout:
            print(stdout[:4000])
    if stderr:
        shown = filter_errors(stderr, flt, max_errors)
        if not ok and not shown.strip():
            shown = rewrite_locations(stderr, MAP)[:6000]
        if shown.strip():
            print("--- stderr ---")
            print(shown[:30000])
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
