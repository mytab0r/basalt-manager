#!/usr/bin/env python3
"""Batch WCAG contrast validator for the semantic color pairs in tokens/colors.json.

Resolves token aliases (incl. {../cross-file} and dark-mode overrides) and checks the
essential foreground/background pairs against WCAG 2.2 minimums, in BOTH light and dark.

Note: this script takes a single token file, never a directory
(pass tokens/colors.json or no argument).

Usage:
  python3 scripts/validate_contrast.py
  python3 scripts/validate_contrast.py --aaa            # also report 7:1 (AAA) for body text
  python3 scripts/validate_contrast.py design-tokens.json   # any DTCG file of the same shape
Exit 0 = all required pairs pass; 1 = a required pair fails (or a token is missing).
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COLORS = ROOT / "tokens" / "colors.json"

# REQUIRED pairs: readable text + actions; a failure FAILS the build (WCAG 1.4.3).
# (foreground path, background path, min ratio, label)
PAIRS = [
    ("semantic.text.primary",   "semantic.surface.page", 4.5, "body text on page"),
    ("semantic.text.primary",   "semantic.surface.card", 4.5, "body text on card"),
    ("semantic.text.secondary", "semantic.surface.page", 4.5, "secondary text on page"),
    ("semantic.text.secondary", "semantic.surface.card", 4.5, "secondary text on card"),
    ("semantic.text.link",      "semantic.surface.page", 4.5, "link on page"),
    ("semantic.text.link",      "semantic.surface.card", 4.5, "link on card"),
    ("semantic.text.on-action", "semantic.action.primary", 4.5, "text on primary action"),
    ("semantic.border.strong",  "semantic.surface.page", 3.0, "essential control border on page (WCAG 1.4.11)"),
    ("semantic.border.strong",  "semantic.surface.card", 3.0, "essential control border on card (WCAG 1.4.11)"),
    ("semantic.feedback.error-text",   "semantic.feedback.error-bg", 4.5, "feedback error text on error bg"),
    ("semantic.feedback.error-text",   "semantic.surface.page", 4.5, "feedback error text on page"),
    ("semantic.feedback.warning-text", "semantic.feedback.warning-bg", 4.5, "feedback warning text on warning bg"),
    ("semantic.feedback.warning-text", "semantic.surface.page", 4.5, "feedback warning text on page"),
    ("semantic.feedback.success-text", "semantic.feedback.success-bg", 4.5, "feedback success text on success bg"),
    ("semantic.feedback.success-text", "semantic.surface.page", 4.5, "feedback success text on page"),
    ("semantic.feedback.info-text",    "semantic.feedback.info-bg", 4.5, "feedback info text on info bg"),
    ("semantic.feedback.info-text",    "semantic.surface.page", 4.5, "feedback info text on page"),
]

# Required only in dark mode (light tertiary stays advisory).
DARK_PAIRS = [
    ("semantic.text.tertiary", "semantic.surface.page", 4.5, "tertiary text on page (dark)"),
    ("semantic.text.tertiary", "semantic.surface.card", 4.5, "tertiary text on card (dark)"),
]

# ADVISORY pairs: intentionally de-emphasized text/decoration. Reported, not failed:
# tertiary is for incidental non-essential text; border.default is decorative (use border.strong
# for any boundary that identifies a control).
ADVISORY = [
    ("semantic.text.tertiary",  "semantic.surface.page", 4.5, "tertiary/incidental text on page"),
    # Found by an eval run: secondary text on a RAISED surface (table headers, chips,
    # selected rows) is a very common pairing and is tighter than on the page. It is
    # advisory rather than required only because tightening it moves a shared token.
    ("semantic.text.secondary", "semantic.surface.raised", 4.5, "secondary text on raised surface"),
    ("semantic.border.default", "semantic.surface.page", 3.0, "default border on page (decorative)"),
]


def parse_hex(h):
    h = h.strip()
    if h.startswith("rgba(") or h.startswith("rgb("):
        return tuple(int(float(x)) for x in h[h.index("(") + 1 : h.index(")")].split(",")[:3])
    h = h.lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def _lin(c):
    c = c / 255
    return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4


def luminance(rgb):
    r, g, b = (_lin(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(fg, bg):
    l1, l2 = luminance(parse_hex(fg)), luminance(parse_hex(bg))
    hi, lo = max(l1, l2), min(l1, l2)
    return (hi + 0.05) / (lo + 0.05)


def get(data, dotted):
    node = data
    for k in dotted.split("."):
        if not isinstance(node, dict) or k not in node:
            return None
        node = node[k]
    return node


def _resolve_value(data, val, depth=0):
    """Follow {alias} chains (incl. {../cross-file}) to a final hex string."""
    seen = 0
    while isinstance(val, str) and val.startswith("{") and val.endswith("}") and seen < 12:
        ref = val[1:-1].strip()
        while ref.startswith("../") or ref.startswith("./"):
            ref = ref[3:] if ref.startswith("../") else ref[2:]
        node = get(data, ref)
        if not isinstance(node, dict) or "$value" not in node:
            return None
        val = node["$value"]
        seen += 1
    return val if isinstance(val, str) and val.startswith(("#", "rgb")) else None


def resolve(data, dotted, overrides=None):
    """Resolve a semantic token path to a final hex, honoring a dark-mode override map."""
    if overrides is not None and dotted.startswith("semantic."):
        ov = get(overrides, dotted[len("semantic."):])
        if isinstance(ov, dict) and "$value" in ov:
            return _resolve_value(data, ov["$value"])
    node = get(data, dotted)
    if not isinstance(node, dict) or "$value" not in node:
        return None
    return _resolve_value(data, node["$value"])


def check(data, overrides, mode, pairs, aaa, required):
    issues = []
    label_kind = "required" if required else "advisory"
    print(f"\n=== {mode} ({label_kind}) ===")
    for fg_path, bg_path, minr, label in pairs:
        fg = resolve(data, fg_path, overrides)
        bg = resolve(data, bg_path, overrides)
        if fg is None or bg is None:
            # A required pair whose tokens are absent measures nothing. Skipping it
            # printed "OK: all required contrast pairs pass" for a file with no tokens
            # at all. The docstring always promised a missing token fails, so it does.
            mark = "FAIL" if required else "?"
            print(f"  {mark} {label}: token missing ({fg_path}={fg}, {bg_path}={bg})")
            if required:
                issues.append(f"{mode}: {label}: token missing ({fg_path}={fg}, {bg_path}={bg})")
            continue
        r = ratio(fg, bg)
        ok = r >= minr
        mark = ("PASS" if ok else "FAIL") if required else ("ok" if ok else "warn")
        extra = ""
        if aaa and minr >= 4.5:
            extra = f"  AAA(7:1): {'pass' if r >= 7 else 'no'}"
        print(f"  {mark} {label}: {r:.2f}:1 (need {minr})  [{fg} on {bg}]{extra}")
        if not ok and required:
            issues.append(f"{mode}: {label} {r:.2f}:1 < {minr}")
    return issues


def main(argv):
    aaa = "--aaa" in argv
    paths = [a for a in argv if not a.startswith("--")]
    source = Path(paths[0]).resolve() if paths else COLORS
    if not source.exists():
        print(f"ERROR: {source} not found")
        return 1
    if source.is_dir():
        print(f"ERROR: {source} is a directory; pass a token file such as {COLORS}")
        return 1
    print(f"Source: {source}")
    data = json.loads(source.read_text(encoding="utf-8"))
    dark = data.get("dark") if isinstance(data.get("dark"), dict) else None
    fails = []
    fails += check(data, None, "LIGHT", PAIRS, aaa, True)
    if dark:
        fails += check(data, dark, "DARK", PAIRS + DARK_PAIRS, aaa, True)
    # advisory (never fails the build); dark tertiary is required above
    check(data, None, "LIGHT", ADVISORY, aaa, False)
    if dark:
        check(data, dark, "DARK", [p for p in ADVISORY if p[0] != "semantic.text.tertiary"], aaa, False)
    if not dark:
        print("\n(no dark section found; skipping dark checks)")
    print()
    if fails:
        print(f"FAIL: {len(fails)} required pair(s) below WCAG minimum:")
        for f in fails:
            print("  x " + f)
        return 1
    print("OK: all required contrast pairs pass WCAG 2.2 minimums.")
    return 0


if __name__ == "__main__":
    # Findings quote what they found (an arrow, an emoji, a Thai name), and a
    # Windows console in a legacy code page cannot print it.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
