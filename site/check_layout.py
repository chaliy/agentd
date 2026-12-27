"""Check rendered code widths and clipboard contents on the built docs."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import shutil
from threading import Thread

from playwright.sync_api import sync_playwright


class StaticFiles(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


site = Path(__file__).resolve().parent
root = site / "dist"
pages = sorted(root.rglob("index.html"))
guide = (site.parent / "docs/install.md").read_text()
compose = guide.split("### Docker Compose\n")[1].split("```sh\n")[1].split("\n```")[0]
chrome = shutil.which("chromium") or shutil.which("google-chrome")
with ThreadingHTTPServer(("127.0.0.1", 0), partial(StaticFiles, directory=str(root))) as server:
    Thread(target=server.serve_forever, daemon=True).start()
    origin = f"http://127.0.0.1:{server.server_port}"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=chrome)
        page = browser.new_page(permissions=["clipboard-read", "clipboard-write"])
        page.route("**/*", lambda r: r.continue_() if r.request.url.startswith(origin + "/") else r.abort())
        for width in (320, 375, 1280):
            page.set_viewport_size({"width": width, "height": 820})
            for path in pages:
                route = "/" + path.relative_to(root).as_posix().removesuffix("index.html")
                page.goto(origin + route)
                page.evaluate("document.fonts.ready")
                title = page.locator("h1")
                assert title.count() == 1 and title.is_visible() and title.inner_text().strip(), route
                overflow = page.evaluate("""() => [
                    document.documentElement, ...document.querySelectorAll('pre, pre code, pre .line, .nb-table-scroll')
                ].filter(el => el.clientWidth && el.scrollWidth > el.clientWidth + 1)
                  .map(el => [el.tagName, el.clientWidth, el.scrollWidth, el.innerText.slice(0, 60)])""")
                if overflow:
                    raise SystemExit(f"{route} overflows at {width}px: {overflow}")
                if route == "/quickstart/":
                    article = page.locator("article.docs-content")
                    for label, provider, key in [
                        ("Muse Ember", "openrouter", "OPENROUTER_API_KEY"),
                        ("OpenAI", "openai", "OPENAI_API_KEY"),
                        ("Claude", "anthropic", "ANTHROPIC_API_KEY"),
                    ]:
                        article.get_by_role("button", name=label, exact=True).first.click()
                        shown = article.inner_text()
                        assert key in shown and f"agentd push {provider}" in shown
                        assert f"--model {provider}/" in shown and "curl " not in shown
                    command = article.locator("figure").filter(has_text="agentd push anthropic")
                    output = command.locator("xpath=following-sibling::*[1]")
                    assert "revision 1" in output.inner_text()
                    assert abs(command.bounding_box()["y"] + command.bounding_box()["height"]
                               - output.bounding_box()["y"]) < 1
                    command.locator(".nb-code-copy").click()
                    page.wait_for_function("async () => (await navigator.clipboard.readText()).trim() === 'agentd push anthropic'")
                if route == "/quickstart-http/":
                    shown = page.locator("article.docs-content").inner_text()
                    assert "messages?wait=true" in shown and "agentd push" not in shown
                if route == "/install/":
                    block = page.locator("figure").filter(has_text="docker compose up -d")
                    page.evaluate("navigator.clipboard.writeText('')")
                    block.locator(".nb-code-copy").click()
                    page.wait_for_function("async s => (await navigator.clipboard.readText()).trim() === s",
                                           arg=compose, timeout=5000)
            print(f"PASS {len(pages)} pages and Compose copy at {width}px")
        browser.close()
    server.shutdown()
