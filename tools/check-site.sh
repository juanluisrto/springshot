#!/usr/bin/env bash
# Checks the index pages of the site (every web/**/index.html) without a
# browser. Writes nothing; exit 1 when something is wrong.
#
#   tools/check-site.sh
#
# The host of the site serves an index page at a URL without the trailing
# slash (web/README.md, "Deploy"), so:
#
#   * the first two elements of every <head> are the script that puts the
#     slash back and the CSP <meta> that holds the preload scanner back; both
#     are the same text in every page, and the script is run here against a
#     table of paths;
#   * no page has a <base>;
#   * the canonical, og:url and JSON-LD URLs are the page's address, without
#     a trailing slash;
#   * no link meant for agents is relative: the <link rel="alternate"> and
#     rel="describedby" hints of every page, every link of the section with
#     id="agents", and every other <a> to a .json, .md or .txt file are
#     absolute, and the ones into the site lead to a file under web/;
#   * every relative link (href, src, srcset) leads to a file under web/, or
#     to a directory with an index.html; so does every url() of a stylesheet
#     and every relative import of a script;
#   * no file under web/ is empty, and no picture, font, .wasm, stylesheet
#     or script is cut off (a commit made while a generator was writing
#     leaves one like that);
#   * the site is named by its one address everywhere under web/: not with
#     http://, not without or with another host prefix, and not by the
#     address of its origin;
#   * llms.txt, robots.txt and sitemap.xml name the same site, and the
#     sitemap lists every index page, without a trailing slash.
#
# It ends with the list of index pages: each needs a rule of its own in the
# host that forwards to the site.
#
# The site's address is read from the "$id" of web/schema/scene.schema.json,
# which tools/build-site-data.sh writes from SITE_URL; with SITE_URL set, the
# two must agree. Needs python3 (standard library only) and node (to run the
# script of the pages).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

for arg in "$@"; do
  case "$arg" in
    -h|--help) sed -n '2,39p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument $arg (see --help)" >&2; exit 2 ;;
  esac
done

command -v node >/dev/null 2>&1 || { echo "error: node not found (it runs the trailing-slash script of the pages)" >&2; exit 1; }

REPO_URL="${REPO_URL:-https://github.com/juanluisrto/springshot}"
SITE_URL="${SITE_URL:-}" REPO_URL="${REPO_URL%/}" python3 - <<'PY'
import json, os, posixpath, re, subprocess, sys
from html.parser import HTMLParser

WEB = "web"
REPO = os.environ["REPO_URL"]
problems = []


def bad(page, message):
    problems.append(f"web/{page}: {message}")


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


schema_id = json.loads(read(os.path.join(WEB, "schema", "scene.schema.json"))).get("$id", "")
TAIL = "/schema/scene.schema.json"
if not schema_id.endswith(TAIL):
    sys.exit(f"error: the $id of web/schema/scene.schema.json is {schema_id!r}, not <site>{TAIL}")
SITE = schema_id[: -len(TAIL)]
wanted = os.environ.get("SITE_URL", "").rstrip("/")
if wanted and wanted != SITE:
    sys.exit(f"error: SITE_URL is {wanted} but web/ was generated for {SITE}: run tools/build-site-data.sh")
if SITE.endswith("/") or not re.match(r"^https://[^/\s]+(/[^\s]*)?$", SITE):
    sys.exit(f"error: the site address {SITE!r} is not an https URL without a trailing slash")

pages = []  # "" for web/index.html, "playground" for web/playground/index.html
for dirpath, dirnames, files in os.walk(WEB):
    dirnames[:] = sorted(d for d in dirnames if d not in ("test", "pkg", "node_modules"))
    if "index.html" in files:
        rel = posixpath.relpath(dirpath.replace(os.sep, "/"), WEB)
        pages.append("" if rel == "." else rel)
if "" not in pages:
    sys.exit("error: web/index.html not found")


def site_url(rel):
    return f"{SITE}/{rel}" if rel else SITE


def target_exists(rel):
    """A path under web/ that a link may point at: a file, or a directory with an index page."""
    if rel in ("", "."):
        return True
    full = os.path.join(WEB, rel)
    return os.path.isfile(full) or os.path.isfile(os.path.join(full, "index.html"))


class Page(HTMLParser):
    """The start tags of a page in order, with where they are."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.tags = []      # (tag, attrs dict, inside <head>, inside the section with id="agents")
        self.in_head = False
        self.agents_depth = 0
        self.depth = 0
        self.script_text = None
        self.ld_json = []
        self._collect = None

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "head":
            self.in_head = True
            return
        if tag == "section":
            self.depth += 1
            if a.get("id") == "agents":
                self.agents_depth = self.depth
        self.tags.append((tag, a, self.in_head, self.agents_depth > 0))
        if tag == "script":
            self._collect = []

    def handle_endtag(self, tag):
        if tag == "head":
            self.in_head = False
        if tag == "section":
            if self.agents_depth == self.depth:
                self.agents_depth = 0
            self.depth -= 1
        if tag == "script" and self._collect is not None:
            text = "".join(self._collect)
            script = next(t for t in reversed(self.tags) if t[0] == "script")
            if script[1].get("type") == "application/ld+json":
                self.ld_json.append(text)
            elif self.script_text is None and "src" not in script[1]:
                self.script_text = text
            self._collect = None

    def handle_data(self, data):
        if self._collect is not None:
            self._collect.append(data)


ABSOLUTE = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*:")
TEXT_FILE = re.compile(r"\.(?:json|md|txt)(?:[?#]|$)")
first_lines = {}
scripts = {}
agent_links = 0
for rel_dir in pages:
    name = posixpath.join(rel_dir, "index.html")
    doc = read(os.path.join(WEB, name))
    page = Page()
    page.feed(doc)
    page_url = site_url(rel_dir)

    # ---- the first two elements of <head>
    head = [t for t in page.tags if t[2]]
    ok_script = len(head) > 0 and head[0][0] == "script" and not head[0][1] and "replaceState" in (page.script_text or "")
    if not ok_script:
        bad(name, "the first element of <head> is not the inline script that puts the trailing slash back "
                  "(run tools/build-site-data.sh)")
    else:
        scripts[name] = page.script_text
    ok_csp = len(head) > 1 and head[1][0] == "meta" and (head[1][1].get("http-equiv") or "").lower() == "content-security-policy"
    if not ok_csp:
        bad(name, "the second element of <head> is not the Content-Security-Policy <meta> (run tools/build-site-data.sh)")
    m = re.search(r"<head[^>]*>\n(.*\n.*\n)", doc)
    first_lines[name] = m.group(1) if m else ""
    if any(t[0] == "base" for t in page.tags):
        bad(name, "has a <base>: it turns #anchors into navigations that the host redirects")

    # ---- the page's own address
    def one(tag, key, value, attr):
        found = [t[1].get(attr) for t in page.tags if t[0] == tag and t[1].get(key) == value]
        return found

    canonical = one("link", "rel", "canonical", "href")
    if canonical != [page_url]:
        bad(name, f'<link rel="canonical"> is {canonical}, expected exactly one, {page_url}')
    for got in one("meta", "property", "og:url", "content"):
        if got != page_url:
            bad(name, f"og:url is {got}, expected {page_url}")
    for prop, key in (("og:image", "property"), ("twitter:image", "name")):
        for got in one("meta", key, prop, "content"):
            rel = got[len(SITE) + 1:] if got.startswith(SITE + "/") else None
            if rel is None or not os.path.isfile(os.path.join(WEB, rel)):
                bad(name, f"{prop} is {got}, which is not a file of {SITE}")
    for text in page.ld_json:
        try:
            data = json.loads(text)
        except ValueError as e:
            bad(name, f"the JSON-LD block is not JSON: {e}")
            continue
        if "url" in data and data["url"] != page_url:
            bad(name, f"JSON-LD url is {data['url']}, expected {page_url}")
        if "image" in data and not data["image"].startswith(SITE + "/"):
            bad(name, f"JSON-LD image is {data['image']}, not under {SITE}")

    # ---- links
    for tag, a, in_head, in_agents in page.tags:
        for attr in ("href", "src", "srcset"):
            value = a.get(attr)
            if value is None:
                continue
            urls = [part.strip().split()[0] for part in value.split(",") if part.strip()] if attr == "srcset" else [value]
            for url in urls:
                for_agents = ((tag == "link" and a.get("rel") in ("alternate", "describedby")) or (in_agents and attr == "href")
                              or (tag == "a" and attr == "href" and TEXT_FILE.search(url) is not None))
                if url.startswith("#") or url.startswith("data:"):
                    continue
                if for_agents:
                    agent_links += 1
                    if not ABSOLUTE.match(url):
                        bad(name, f"the link {url!r} is meant for agents and is relative: it does not resolve at {page_url} "
                                  "without JavaScript (run tools/build-site-data.sh)")
                        continue
                if ABSOLUTE.match(url):
                    if url == SITE or url.startswith(SITE + "/"):
                        rel = url[len(SITE) + 1:].split("#")[0].split("?")[0]
                        if rel.endswith("/"):
                            bad(name, f"{url} ends in a slash: the host redirects it")
                        elif not target_exists(rel):
                            bad(name, f"{url} is not a file under web/")
                    elif "github.io" not in SITE and re.match(r"^https?://[^/]*github\.io(/|$)", url):
                        bad(name, f"{url}: the site is linked as {SITE}, not by the address of its origin")
                    continue
                path = url.split("#")[0].split("?")[0]
                rel = posixpath.normpath(posixpath.join(rel_dir, path))
                if rel.startswith("..") or not target_exists(rel):
                    bad(name, f"the relative link {url!r} leads to nothing under web/")

if len(set(first_lines.values())) > 1:
    problems.append("the first two lines of <head> differ between the index pages: " + ", ".join("web/" + n for n in first_lines)
                    + " (run tools/build-site-data.sh)")
if agent_links < 12:
    problems.append(f"only {agent_links} links meant for agents were found in the index pages: the <link rel=\"alternate\"> hints "
                    "or the section with id=\"agents\" are gone")

# ---- the script, run against a table of paths
for code in sorted(set(scripts.values())):
    cases = [
        ("/springshot", "", "", "/springshot/"),
        ("/springshot/playground", "?example=home-dark", "#x", "/springshot/playground/?example=home-dark#x"),
        ("/springshot/", "", "", None),
        ("/springshot/playground/", "?example=a", "", None),
        ("/", "", "", None),
        ("/springshot/index.html", "", "#gallery", None),
        ("/web/playground/index.html", "", "", None),
        ("/a.b/springshot", "", "", "/a.b/springshot/"),
    ]
    harness = """
const [code, cases] = JSON.parse(require("fs").readFileSync(0, "utf8"));
const out = [];
for (const [pathname, search, hash] of cases) {
  let replaced = null;
  const location = { pathname, search, hash };
  const history = { replaceState(state, title, url) { replaced = url; } };
  new Function("location", "history", code)(location, history);
  out.push(replaced);
}
// With no history (a sandboxed frame) the script must not throw.
new Function("location", "history", code)({ pathname: "/x", search: "", hash: "" }, { replaceState() { throw new Error("denied"); } });
console.log(JSON.stringify(out));
"""
    r = subprocess.run(["node", "-e", harness], input=json.dumps([code, [c[:3] for c in cases]]), capture_output=True, text=True)
    if r.returncode != 0:
        problems.append("the trailing-slash script does not run: " + r.stderr.strip().split("\n")[-1])
    else:
        for (pathname, search, hash_, want), got in zip(cases, json.loads(r.stdout)):
            if got != want:
                problems.append(f"the trailing-slash script, at {pathname}{search}{hash_}: replaced the URL with {got!r}, expected {want!r}")

# ---- no empty or cut-off file: what a commit made while a generator was
# still writing looks like
def wasm_length(b):
    """The length the sections of a WebAssembly module add up to; 0 when it is
    not one or when the code or the data that its header announces is missing."""
    if b[:8] != b"\0asm\x01\0\0\0":
        return 0
    seen = set()
    i = 8
    while i < len(b):
        seen.add(b[i])
        i += 1
        size = shift = 0
        while True:
            if i >= len(b):
                return len(b) + 1  # cut inside a section header
            byte = b[i]
            i += 1
            size |= (byte & 0x7F) << shift
            shift += 7
            if not byte & 0x80:
                break
        i += size
    # function section without code, data count without data: cut between two sections
    if (3 in seen and 10 not in seen) or (12 in seen and 11 not in seen):
        return 0
    return i


SIGNATURES = {
    ".webp": lambda b: b[:4] == b"RIFF" and b[8:12] == b"WEBP" and int.from_bytes(b[4:8], "little") + 8,
    ".png": lambda b: b[:8] == b"\x89PNG\r\n\x1a\n" and b[-8:] == b"IEND\xaeB`\x82" and len(b),
    ".woff2": lambda b: b[:4] == b"wOF2" and int.from_bytes(b[8:12], "big"),
    ".wasm": wasm_length,
}
scripts_to_parse = []
for dirpath, dirnames, files in os.walk(WEB):
    dirnames[:] = sorted(d for d in dirnames if d != "node_modules")
    for fname in sorted(files):
        if fname.startswith("."):  # .nojekyll is empty on purpose
            continue
        full = os.path.join(dirpath, fname)
        with open(full, "rb") as f:
            data = f.read()
        if not data:
            problems.append(f"{full} is empty")
            continue
        ext = os.path.splitext(fname)[1].lower()
        check = SIGNATURES.get(ext)
        if check:
            length = check(data)
            if not length:
                problems.append(f"{full} is not a {ext[1:]} file, or it is cut off")
            elif length != len(data):
                problems.append(f"{full} is {len(data)} bytes but says it is {length}: it is cut off")
        here = posixpath.relpath(dirpath.replace(os.sep, "/"), WEB)

        def leads_somewhere(url, what):
            if ABSOLUTE.match(url) or url.startswith("#") or url.startswith("//"):
                return
            rel = posixpath.normpath(posixpath.join(here, url.split("#")[0].split("?")[0]))
            if rel.startswith("..") or not os.path.isfile(os.path.join(WEB, rel)):
                problems.append(f"{full}: {what} {url!r} leads to no file under web/")

        if ext == ".css":
            text = re.sub(r"/\*.*?\*/", "", data.decode("utf-8", "replace"), flags=re.S)
            if text.count("{") != text.count("}") or not text.rstrip().endswith("}"):
                problems.append(f"{full} does not end where a stylesheet ends: it is cut off")
            for url in re.findall(r"url\(\s*['\"]?([^'\")]+)['\"]?\s*\)", text):
                leads_somewhere(url, "url()")
        elif ext in (".js", ".mjs") and "test" not in dirpath.replace(os.sep, "/").split("/"):
            text = data.decode("utf-8", "replace")
            scripts_to_parse.append(full)
            for url in re.findall(r"""(?:\bfrom\s*|\bimport\s*\(?\s*|new (?:URL|Worker)\(\s*)["'](\.{1,2}/[^"']+)["']""", text):
                leads_somewhere(url, "the import")

# A script that is cut off does not parse. Each is read as a module, which is
# how the pages load them (a classic script in strict mode parses the same).
parser = """
const fs = require("fs"), vm = require("vm");
const bad = [];
for (const file of JSON.parse(fs.readFileSync(0, "utf8"))) {
  try { new vm.SourceTextModule(fs.readFileSync(file, "utf8"), { identifier: file }); }
  catch (e) { bad.push([file, String(e.message).split("\\n")[0]]); }
}
console.log(JSON.stringify(bad));
"""
r = subprocess.run(["node", "--experimental-vm-modules", "--no-warnings", "-e", parser], input=json.dumps(scripts_to_parse), capture_output=True, text=True)
if r.returncode != 0:
    problems.append("the scripts under web/ could not be parsed: " + (r.stderr.strip().split("\n") or [""])[-1])
else:
    for file, why in json.loads(r.stdout):
        problems.append(f"{file} does not parse ({why}): it is cut off or broken")

# ---- one address for the site. Any other spelling of it (http://, without
# "www." or with another prefix) is a redirect at best.
host, _, site_path_ = SITE[len("https://"):].partition("/")
bare = host[4:] if host.startswith("www.") else host
other_spelling = re.compile(r"https?://(?:[\w-]+\.)*" + re.escape(bare) + r"(?::\d+)?" + (re.escape("/" + site_path_) if site_path_ else "")
                            + r"(?![\w.-])[^\s)\"'`<>]*")
for dirpath, dirnames, files in os.walk(WEB):
    dirnames[:] = sorted(d for d in dirnames if d not in ("node_modules", "test"))
    for fname in sorted(files):
        if os.path.splitext(fname)[1].lower() not in (".html", ".txt", ".md", ".json", ".xml", ".js", ".css", ".sh", ".ps1", ".svg"):
            continue
        full = os.path.join(dirpath, fname)
        with open(full, encoding="utf-8", errors="replace") as f:
            text = f.read()
        for u in sorted(set(other_spelling.findall(text))):
            if not (u == SITE or u.startswith(SITE + "/") or u.startswith(SITE + "#") or u.startswith(SITE + "?")):
                problems.append(f"{full}: {u.rstrip('.,;:')} is not how the site is named: its address is {SITE}")

# ---- llms.txt, robots.txt, sitemap.xml
site_link = re.compile(re.escape(SITE) + r"(?![\w.-])(?:/[^\s)\"'`<>]*)?")
for fname in ("llms.txt", "llms-full.txt", "robots.txt", "sitemap.xml"):
    path = os.path.join(WEB, fname)
    if not os.path.isfile(path):
        problems.append(f"web/{fname} is missing (run tools/build-site-data.sh)")
        continue
    text = read(path)
    urls = sorted(set(u.rstrip(".,;:") for u in site_link.findall(text)))
    if not urls:
        problems.append(f"web/{fname} does not name {SITE} (run tools/build-site-data.sh)")
    for u in urls:
        rel = u[len(SITE) + 1:].split("#")[0]
        if rel.endswith("/"):
            problems.append(f"web/{fname}: {u} ends in a slash: the host redirects it")
        elif not target_exists(rel):
            problems.append(f"web/{fname}: {u} is not a file under web/")
    if "github.io" not in SITE and re.search(r"https?://[^/\s]*github\.io/", text):
        problems.append(f"web/{fname} names a github.io address: the site is linked as {SITE}")
sitemap = read(os.path.join(WEB, "sitemap.xml")) if os.path.isfile(os.path.join(WEB, "sitemap.xml")) else ""
locs = re.findall(r"<loc>([^<]*)</loc>", sitemap)
for rel_dir in pages:
    if site_url(rel_dir) not in locs:
        problems.append(f"web/sitemap.xml does not list {site_url(rel_dir)} (run tools/build-site-data.sh)")
for loc in locs:
    if not (loc == SITE or loc.startswith(SITE + "/")):
        problems.append(f"web/sitemap.xml lists {loc}, which is not under {SITE}")

if problems:
    for p in problems:
        print(f"  FAIL  {p}", file=sys.stderr)
    print(f"{len(problems)} problem(s) in the index pages", file=sys.stderr)
    sys.exit(1)

print(f"index pages are in order: site {SITE}, {agent_links} links for agents, all absolute")
print("index pages, and the rule each needs in a host that forwards to the site without trailing slashes:")
for rel_dir in pages:
    print(f"  web/{posixpath.join(rel_dir, 'index.html'):<28} {site_url(rel_dir)}  ->  <origin>/{posixpath.join(rel_dir, 'index.html')}")
print(f"  everything else              {SITE}/:path*  ->  <origin>/:path*")
PY
