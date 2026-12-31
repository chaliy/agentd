"""Fail a static build on missing destinations, anchors or canonical URLs."""
import json
import re
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit

ORIGIN = "https://everruns.com/agentd"
ROOT = Path(__file__).resolve().parent / "dist"


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.urls = set()
        self.canonical = None
        self.feed(path.read_text())
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if tag == "link" and attrs.get("rel") == "canonical":
            self.canonical = attrs.get("href")
        for key in ("href", "src"):
            if attrs.get(key):
                self.urls.add(attrs[key])


pages = {"/" + str(p.relative_to(ROOT)).removesuffix("index.html"): Page(p)
         for p in ROOT.rglob("index.html")}
# Only the published Everruns navigation may link to arbitrary sibling products.
chrome = ROOT.parent / "src/site-chrome"
shared = Page(chrome / "header.html").urls | Page(chrome / "footer.html").urls
errors = []
repo = ROOT.parents[1]
skill = repo / "skills/agentd"
skill_files = [skill / "SKILL.md", *skill.glob("references/*.md"), *skill.glob("scripts/*.py")]
skill_text = (skill / "SKILL.md").read_text()
for source in skill_files:
    name = source.relative_to(skill)
    published = ROOT / ("skill.md" if name.name == "SKILL.md" else name)
    if not published.is_file() or published.read_bytes() != source.read_bytes():
        errors.append(f"missing or outdated skill file {name}")
    if name.parts[0] == "references" and f"({name})" not in skill_text:
        errors.append(f"SKILL.md does not link to {name}")
    if source.suffix != ".md":
        continue
    for link in re.findall(r"\]\(([^)\s]+)\)", source.read_text()):
        path, _, fragment = link.partition("#")
        if path.startswith(ORIGIN):
            route = path.removeprefix(ORIGIN)
            if route in pages:
                if fragment and fragment not in pages[route].ids:
                    errors.append(f"skill file {name} links to missing anchor {link}")
            elif not (ROOT / route.lstrip("/")).is_file():
                errors.append(f"skill file {name} links to missing {link}")
        elif not urlsplit(link).scheme:
            target = (source.parent / path) if path else source
            if not target.is_file():
                errors.append(f"skill file {name} links to missing {link}")
            elif fragment and fragment not in {
                re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
                for title in re.findall(r"^#+ (.+)$", target.read_text(), re.M)
            }:
                errors.append(f"skill file {name} links to missing anchor {link}")
guide = (repo / "docs/install.md").read_text()
prompt = guide.split("## Coding agent\n", 1)[1].split("```text\n", 1)[1].split("\n```", 1)[0]
if not prompt or "skills/agentd/SKILL.md" not in prompt or prompt not in (repo / "README.md").read_text():
    errors.append("README and install guide must share the agent setup prompt")
if prompt not in (ROOT / "index.html").read_text() or "/agentd/skill.md" not in pages["/"].urls:
    errors.append("homepage is missing the setup prompt or skill link")
for asset in [repo / "openapi.json", repo / "favicon.ico", *repo.glob("logo*.svg"), *repo.glob("logo*.png")]:
    published = ROOT / asset.name
    if not published.is_file() or published.read_bytes() != asset.read_bytes():
        errors.append(f"missing or outdated asset {asset.name}")
docs = ROOT.parents[1] / "docs"
sources = {str(p.relative_to(docs).with_suffix("")) for p in docs.rglob("*.md")}
catalog = [item["slug"] for item in json.loads((ROOT.parent / "src/pages.json").read_text())]
if sources != set(catalog) or len(sources) != len(catalog):
    errors.append(f"Check duplicate or missing catalog entries: {sources ^ set(catalog)}")
for artifact in ("llms.txt", "llms-full.txt", "sitemap.xml"):
    if not (ROOT / artifact).is_file():
        errors.append(f"missing {artifact}")
for route in ["/"] + [f"/{slug}/" for slug in catalog]:
    if not (ROOT / route.lstrip("/") / "index.md").is_file():
        errors.append(f"missing Markdown for {route}")
    if route not in pages:
        errors.append("missing page " + route)
for route, page in pages.items():
    if route.startswith("/examples/") and route != "/examples/":
        prefix = "https://github.com/everruns/agentd/"
        example_paths = [url.split("/main/", 1)[1] for url in page.urls
                   if url.startswith((prefix + "blob/main/examples/", prefix + "tree/main/examples/"))]
        if not example_paths or not all((repo / path).exists() for path in example_paths):
            errors.append(f"{route} has missing example sources: {example_paths}")
    if page.canonical != ORIGIN + route:
        errors.append(f"{route} has unexpected canonical URL {page.canonical}")
    if missing := shared - page.urls:
        errors.append(f"{route} missing Everruns navigation links: {missing}")
    for link in sorted(page.urls - shared):
        target = urlsplit(urljoin(ORIGIN + route, link))
        if target.hostname != urlsplit(ORIGIN).hostname:
            continue
        if link == "https://everruns.com" or link.startswith("https://everruns.com/docs/"):
            continue
        if not target.path.startswith("/agentd/"):
            errors.append(f"{route} escapes the site mount: {link}")
            continue
        path = unquote(target.path.removeprefix("/agentd"))
        if path not in pages:
            if not (ROOT / path.lstrip("/")).is_file():
                errors.append(f"{route} links to missing {link}")
        elif target.fragment and unquote(target.fragment) not in pages[path].ids:
            errors.append(f"{route} links to missing anchor {link}")
if errors:
    raise SystemExit("\n".join(errors))
print(f"PASS links, assets, anchors and canonical URLs on {len(pages)} pages")
