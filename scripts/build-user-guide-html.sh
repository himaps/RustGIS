#!/bin/sh
# Build the offline user guide: one self-contained page per chapter, plus index.html and one
# stylesheet, into share/user-guide/ — the folder the installers ship and Help › Learning
# Resources opens locally. The markdown in docs/user-guide stays the source of truth; run this
# when it changes. Needs pandoc (3.x) and Python 3 on the PATH.
#
# The markdown is written for the site's static generator (zensical/mkdocs): headings carry
# attr_list ids ("### Title { #id }"), keys are written "++ctrl+t++", callouts use "!!! note",
# and pictures sit in "<figure markdown="span">" blocks. pandoc's gfm reader knows none of
# these, so the pages are prepared first (keys to <kbd>, callouts to blockquotes, figures to
# captions, ids to pandoc's heading attributes) and the links are rewritten afterwards.
set -e
cd "$(dirname "$0")/.."

PYTHON=""
for candidate in python3 python "py -3"; do
  if $candidate -V >/dev/null 2>&1; then
    PYTHON=$candidate
    break
  fi
done
[ -n "$PYTHON" ] || { echo "this script needs a Python 3 (for the link rewriting) and pandoc"; exit 1; }

rm -rf share/user-guide
mkdir -p share/user-guide
OUT=share/user-guide
SRC=docs/user-guide
# Prepared markdown lives in the tree (relative paths keep Windows Python and the shell in step)
# and is removed on exit.
TMP=.build-user-guide.$$
mkdir -p "$TMP"
trap 'rm -rf "$TMP"' EXIT INT TERM

# The pages' stylesheet: quiet, readable, and enough structure for tables, keys and callouts.
cat > "$OUT/style.css" <<'EOF'
body {
  font-family: "Segoe UI", "Microsoft YaHei", sans-serif;
  max-width: 46rem;
  margin: 2rem auto;
  padding: 0 1rem;
  line-height: 1.55;
  color: #1c232c;
}
h1, h2, h3 { line-height: 1.25; }
h1 { font-size: 1.9rem; }
h2 { font-size: 1.4rem; border-bottom: 1px solid #d6dbe2; padding-bottom: 0.2rem; margin-top: 2rem; }
h3 { font-size: 1.15rem; }
a { color: #0b5aa0; text-decoration: none; }
a:hover { text-decoration: underline; }
table { border-collapse: collapse; margin: 1rem 0; display: block; max-width: 100%; overflow-x: auto; }
th, td { border: 1px solid #c7cdd4; padding: 0.3rem 0.6rem; text-align: left; }
th { background: #eef1f4; }
code { background: #f0f2f5; padding: 0.05rem 0.3rem; border-radius: 3px; }
pre { background: #f6f7f9; padding: 0.7rem 0.9rem; overflow-x: auto; }
pre code { background: none; padding: 0; }
img { max-width: 100%; }
kbd {
  background: #eef1f4;
  border: 1px solid #c7cdd4;
  border-bottom-width: 2px;
  border-radius: 3px;
  padding: 0 0.3rem;
  font-family: inherit;
  font-size: 0.9em;
}
blockquote { background: #f4f6f8; border-left: 4px solid #0b5aa0; margin: 1rem 0; padding: 0.4rem 1rem; }
blockquote p { margin: 0.4rem 0; }
figure { margin: 1.2rem 0; }
figcaption { color: #55606c; font-size: 0.9rem; margin-top: 0.3rem; }
nav#TOC { background: #f4f6f8; border: 1px solid #d6dbe2; border-radius: 6px; padding: 0.8rem 1.2rem; margin: 1.2rem 0; }
nav#TOC a { color: #1c232c; }
footer { margin-top: 3rem; color: #667; font-size: 0.85rem; }
EOF

# Prepare the site's markdown dialect for pandoc.
$PYTHON - "$SRC" "$TMP" <<'PYEOF'
import pathlib, re, sys

src, dst = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])

KEY_NAMES = {
    "ctrl": "Ctrl", "cmd": "Cmd", "alt": "Alt", "shift": "Shift",
    "esc": "Esc", "escape": "Esc", "enter": "Enter", "space": "Space",
    "tab": "Tab", "backspace": "Backspace", "delete": "Delete", "home": "Home",
    "end": "End", "down": "Down", "up": "Up", "left": "Left", "right": "Right",
    "arrow-left": "←", "arrow-right": "→", "arrow-up": "↑", "arrow-down": "↓",
}


def key_name(k):
    low = k.strip().lower()
    if low in KEY_NAMES:
        return KEY_NAMES[low]
    if re.fullmatch(r"f\d+", low):
        return low.upper()
    return low[:1].upper() + low[1:]


def keys_to_kbd(m):
    return "<kbd>" + "</kbd>+<kbd>".join(key_name(p) for p in m.group(1).split("+")) + "</kbd>"


def convert_keys(line):
    # Inline code keeps its text; only the prose between backticks is converted.
    parts = line.split("`")
    for i in range(0, len(parts), 2):
        parts[i] = re.sub(r"\+\+([A-Za-z0-9][A-Za-z0-9+-]*)\+\+", keys_to_kbd, parts[i])
    return "`".join(parts)


for path in sorted(src.glob("*.md")):
    lines = path.read_text(encoding="utf-8").replace("\r\n", "\n").split("\n")
    out, i, fenced = [], 0, False
    while i < len(lines):
        line = lines[i]
        stripped = line.lstrip()
        if fenced:
            out.append(line)
            if stripped.startswith("```") and not stripped.strip("`").strip():
                fenced = False
            i += 1
            continue
        if stripped.startswith("```"):
            fenced = True
            out.append(line)
            i += 1
            continue

        # "!!! note "Title"" with a four-space indented body -> a titled blockquote.
        m = re.match(r'^(\s*)!!!\s+(\w+)(?:\s+"([^"]*)")?\s*$', line)
        if m:
            indent, kind, title = m.group(1), m.group(2), m.group(3)
            heading = kind.capitalize() if not title else (
                title if title.lower() == kind.lower() else f"{kind.capitalize()}: {title}")
            body = []
            i += 1
            while i < len(lines):
                body_line = lines[i]
                if not body_line.strip():
                    j = i + 1
                    while j < len(lines) and not lines[j].strip():
                        j += 1
                    if j < len(lines) and lines[j].startswith(indent + "    "):
                        body.append("")
                        i += 1
                        continue
                    break
                if body_line.startswith(indent + "    "):
                    body.append(body_line[len(indent) + 4:])
                    i += 1
                    continue
                break
            out.append(f"{indent}> **{heading}**")
            out.append(f"{indent}>")
            out.extend(f"{indent}> {b}" if b else f"{indent}>" for b in body)
            continue

        # "<figure markdown="span">" -> a plain image whose alt text is the caption, which
        # pandoc's implicit_figures turns back into a figure with that caption.
        m = re.match(r'^(\s*)<figure\b[^>]*>\s*$', line)
        if m:
            indent = m.group(1)
            block = []
            i += 1
            while i < len(lines) and not re.match(r'^\s*</figure>\s*$', lines[i]):
                block.append(lines[i])
                i += 1
            i += 1  # </figure>
            inner = "\n".join(block)
            cap = re.search(r"<figcaption[^>]*>(.*?)</figcaption>", inner, re.S)
            caption = " ".join(cap.group(1).split()) if cap else ""
            img = re.search(r'!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)', inner)
            if img:
                label = caption or img.group(1)
                out.append(f"{indent}![{label}]({img.group(2)})")
            elif caption:
                out.append(f"{indent}{caption}")
            continue

        # "### Title { #id }" -> "### Title {#id}", which pandoc's attributes extension reads.
        line = re.sub(r'^(\s*#{1,6} .+?)\s+\{\s*(#[\w.-]+)\s*\}\s*$', r'\1 {\2}', line)
        out.append(convert_keys(line))
        i += 1
    (dst / (path.stem + ".md")).write_text("\n".join(out), encoding="utf-8")

print("prepared", len(list(dst.glob("*.md"))), "pages")
PYEOF

# Each chapter is one page: the prepared markdown, pandoc's table of contents, and the local
# stylesheet. implicit_figures turns a lone image into <figure><figcaption>; attributes keeps
# the explicit heading ids.
for f in "$TMP"/*.md; do
  base=$(basename "$f" .md)
  # Each page's title is the chapter's own heading.
  title=$(head -n 1 "$f" | sed 's/^# *//')
  pandoc -f gfm+attributes+implicit_figures -t html5 -s --toc -V toc-title="Contents" \
    --metadata title="$title" \
    -c style.css \
    "$f" -o "$OUT/$base.html"
done

# Cross links: a chapter's page to another's ("a.md" → "a.html"), and the guide's own
# links out to the rest of the site (with their anchor, where one is given).
$PYTHON - "$OUT" <<'PYEOF'
import pathlib, re, sys

out = pathlib.Path(sys.argv[1])
pages = {p.name for p in out.glob("*.html")}
html = {p.name: p.read_text(encoding="utf-8") for p in sorted(out.glob("*.html"))}
for name, text in html.items():
    # The page's own first heading is the title; pandoc's metadata title would repeat it.
    text = re.sub(r'<header id="title-block-header">.*?</header>\n', "", text, flags=re.S)
    text = re.sub(r'href="([\w.-]+)\.md(#[^"]*)?"',
                  lambda m: 'href="%s.html%s"' % (m.group(1), m.group(2) or ""), text)
    text = re.sub(r'href="\.\./([\w.-]+)\.md(#[^"]*)?"',
                  lambda m: 'href="https://rustgis.app/%s/%s"' % (m.group(1), m.group(2) or ""), text)
    footer = (
        "RustGIS user guide, built from <code>docs/user-guide</code> for offline reading. "
        "Pictures load from the website, so without a connection they show their captions. "
        "The newest version is on the site.")
    if name != "index.html":
        footer += ' <a href="index.html">All chapters</a>.'
    if "</footer>" in text:
        text = text.replace("</footer>", footer + "</footer>", 1)
    else:
        text = text.replace("</body>", f"<footer>{footer}</footer>\n</body>", 1)
    (out / name).write_text(text, encoding="utf-8")
    html[name] = text

# Check what the guide can't resolve: missing pages, missing anchors, and site syntax that
# pandoc left as text.
ids = {}
for name, text in html.items():
    ids[name] = set(re.findall(r'id="([^"]+)"', text))
problems = []
for name, text in html.items():
    for m in re.finditer(r'href="([^"#]+)(#[^"]*)?"', text):
        target, anchor = m.group(1), m.group(2)
        if target.startswith(("http://", "https://", "mailto:")):
            continue
        if target.endswith(".html"):
            if target not in pages:
                problems.append(f"{name}: link to missing page {target}")
            elif anchor and anchor[1:] not in ids[target]:
                problems.append(f"{name}: link to missing anchor {target}{anchor}")
        elif target == "" and anchor and anchor[1:] not in ids[name]:
            problems.append(f"{name}: link to missing anchor {anchor}")
    for leftover in ("++", "!!!", "<figure markdown", "{ #"):
        if leftover in text:
            problems.append(f"{name}: site syntax left as text: {leftover!r}")
for problem in problems[:20]:
    print("warning:", problem)
print("rewrote links in", len(html), "pages;", len(problems), "warnings")
PYEOF

echo "share/user-guide: $(ls "$OUT" | wc -l) files"
