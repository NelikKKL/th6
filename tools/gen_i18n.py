#!/usr/bin/env python3
"""Generate src/i18n.rs from the decompilation's src/i18n.tpl.

The original C++ build runs scripts/generate_i18n.py on i18n.tpl.
We keep the same list of strings, select the English block (TH_LANG = TH_EN),
and convert printf placeholders (%s, %d) into Rust format placeholders ({}).

Usage: python tools/gen_i18n.py <path/to/i18n.tpl> <out.rs>
"""
import re
import sys


def parse_tpl(text: str):
    lines = text.splitlines()
    joined = []
    i = 0
    while i < len(lines):
        line = lines[i]
        while line.rstrip().endswith("\\") and i + 1 < len(lines):
            line = line.rstrip()[:-1] + " " + lines[i + 1].strip()
            i += 1
        joined.append(line)
        i += 1

    strings = {}
    pat = re.compile(r'^\s*#define\s+TH_(EN|JP)_([A-Z0-9_]+)\s+"(.*)"\s*$')
    for line in joined:
        m = pat.match(line)
        if not m:
            continue
        lang, name, value = m.group(1), m.group(2), m.group(3)
        strings.setdefault(lang, {})[name] = value
    return strings


def c_to_rust(s: str) -> str:
    # decode the few C escapes used in i18n.tpl
    out = []
    i = 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            mapping = {"n": "\n", "t": "\t", '"': '"', "\\": "\\", "'": "'"}
            if n in mapping:
                out.append(mapping[n])
                i += 2
                continue
        out.append(c)
        i += 1
    s = "".join(out)
    # printf placeholders -> Rust format placeholders
    s = re.sub(r"%[-+0-9.#l]*[sdifux]", "{}", s)
    return s


def rust_escape(s: str) -> str:
    res = []
    for ch in s:
        if ch == "\\":
            res.append("\\\\")
        elif ch == '"':
            res.append('\\"')
        elif ch == "\n":
            res.append("\\n")
        elif ch == "\r":
            res.append("\\r")
        elif ch == "\t":
            res.append("\\t")
        elif ord(ch) < 0x20:
            res.append("\\u{%x}" % ord(ch))
        else:
            res.append(ch)
    return "".join(res)


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else r"..\th6\th06-master\src\i18n.tpl"
    dst = sys.argv[2] if len(sys.argv) > 2 else r"..\src\i18n.rs"
    with open(src, "r", encoding="utf-8") as f:
        strings = parse_tpl(f.read())
    en = strings["EN"]
    out = [
        "//! Generated from `i18n.tpl` by `tools/gen_i18n.py`. Do not edit by hand.",
        "//!",
        "//! Language: English (`TH_LANG = TH_EN`). `%s`/`%d` placeholders were converted",
        "//! to Rust `{}` format placeholders for use with `format!`.",
        "",
        "#![allow(dead_code, non_upper_case_globals)]",
        "",
    ]
    for name in sorted(en.keys()):
        out.append(f'pub const TH_{name}: &str = "{rust_escape(c_to_rust(en[name]))}";')
    out.append('pub const TH_FONT_NAME: &str = "MS Gothic";')
    out.append("")
    with open(dst, "w", encoding="utf-8") as f:
        f.write("\n".join(out))
    print(f"wrote {dst} ({len(en)} strings)")


if __name__ == "__main__":
    main()
