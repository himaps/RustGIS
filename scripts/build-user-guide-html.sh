#!/bin/sh
# Build the offline user guide: one self-contained page per chapter, plus index.html and one
# stylesheet, into share/user-guide/ — the folder the installers ship and Help › Learning
# Resources opens locally. The markdown in docs/user-guide stays the source of truth; run this
# when it changes. Needs pandoc (3.x) on the PATH.
set -e
cd "$(dirname "$0")/.."

rm -rf share/user-guide
mkdir -p share/user-guide
OUT=share/user-guide

# The pages' stylesheet: quiet, readable, and enough structure for tables and code.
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
table { border-collapse: collapse; margin: 1rem 0; }
th, td { border: 1px solid #c7cdd4; padding: 0.3rem 0.6rem; text-align: left; }
th { background: #eef1f4; }
code { background: #f0f2f5; padding: 0.05rem 0.3rem; border-radius: 3px; }
pre { background: #f6f7f9; padding: 0.7rem 0.9rem; overflow-x: auto; }
pre code { background: none; padding: 0; }
img { max-width: 100%; }
nav#TOC { background: #f4f6f8; border: 1px solid #d6dbe2; border-radius: 6px; padding: 0.8rem 1.2rem; margin: 1.2rem 0; }
nav#TOC a { color: #1c232c; }
footer { margin-top: 3rem; color: #667; font-size: 0.85rem; }
EOF

# Each chapter is one page: the markdown, pandoc's table of contents, and the local stylesheet.
for f in docs/user-guide/*.md; do
  base=$(basename "$f" .md)
  # Each page's title is the chapter's own heading.
  title=$(head -n 1 "$f" | sed 's/^# *//')
  pandoc -f gfm -t html5 -s --toc -V toc-title="Contents" \
    --metadata title="$title" \
    -c style.css \
    "$f" -o "$OUT/$base.html"
done

# Cross links: a chapter's page to another's ("a.md" → "a.html"), and the guide's own
# links out to the rest of the site (offline, they just won't resolve).
PYTHON=""
for candidate in python3 python "py -3"; do
  if $candidate -V >/dev/null 2>&1; then
    PYTHON=$candidate
    break
  fi
done
[ -n "$PYTHON" ] || { echo "this script needs a Python 3 (for the link rewriting) and pandoc"; exit 1; }
$PYTHON - "$OUT" <<'PYEOF'
import pathlib, re, sys
out = pathlib.Path(sys.argv[1])
pages = {p.stem for p in out.glob("*.html")}
for p in sorted(out.glob("*.html")):
    text = p.read_text(encoding="utf-8")
    text = re.sub(r'href="([\w-]+)\.md(#[\w-]+)?"', lambda m: 'href="%s.html%s"' % (m.group(1), m.group(2) or ""), text)
    text = re.sub(r'href="\.\./(\w[\w-]*)\.md(#[\w-]+)?"', lambda m: 'href="https://rustgis.app/%s/"' % m.group(1), text)
    text = text.replace('<footer>', '<footer>RustGIS user guide, built from <code>docs/user-guide</code> for offline reading. The newest version is on the site.<br>', 1)
    p.write_text(text, encoding="utf-8")
print("rewrote links in", len(list(out.glob('*.html'))), "pages")
PYEOF

echo "share/user-guide: $(ls "$OUT" | wc -l) files"
