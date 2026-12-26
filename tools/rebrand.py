"""Puts the GeminiBar name on a fresh copy of Smooth. Safe to run again.

After merging a new version of Smooth: python tools/rebrand.py
Credits to the original project are left alone.
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEEP = re.compile(r"Based on Smooth by|based on Smooth by|Smooth contributors")


def name(text):
    """The product name, but not where the original is credited."""
    kept = []

    def hide(m):
        kept.append(m.group(0))
        return f"\0{len(kept) - 1}\0"

    text = re.sub(r"\bSmooth(?=\b|Shell)", "GeminiBar", KEEP.sub(hide, text))
    return re.sub("\0(\\d+)\0", lambda m: kept[int(m.group(1))], text)


def edit(path, change):
    old = path.read_bytes().decode("utf-8")
    new = change(old)
    if new != old:
        path.write_bytes(new.encode("utf-8"))
        print("changed", path.relative_to(ROOT))


STRING = re.compile(r'"(?:[^"\\\n]|\\.)*"')


def rust(text):
    """Only what is between quotes; comments and code keep their names."""
    out = []
    for line in text.split("\n"):
        out.append(line if line.lstrip().startswith("//") else STRING.sub(lambda m: name(m.group(0)), line))
    return "\n".join(out)


for f in sorted((ROOT / "crates").rglob("*.rs")):
    edit(f, rust)
for f in sorted((ROOT / "crates/core/src/lang").glob("*.txt")):
    edit(f, name)
edit(ROOT / "crates/shell/src/install.rs", lambda t: t.replace('join("smooth.exe")', 'join("geminibar.exe")'))
edit(ROOT / "crates/core/src/release.rs", lambda t: t.replace("fursonek/smooth", "TyGlizz/geminibar").replace('smooth.exe', 'geminibar.exe'))
edit(ROOT / "crates/core/tests/garbage.rs", lambda t: t.replace("fursonek/smooth", "TyGlizz/geminibar"))
for f in ("ci.yml", "release.yml"):
    edit(ROOT / ".github/workflows" / f, lambda t: name(t).replace("smooth.exe", "geminibar.exe"))
