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
root = site / "dist-worker" / "agentd"
pages = sorted(root.rglob("index.html"))
guide = (site.parent / "docs/production.md").read_text()
compose = guide.split("## Docker Compose\n")[1].split("```sh\n")[1].split("\n```")[0]
chrome = shutil.which("chromium") or shutil.which("google-chrome")
with ThreadingHTTPServer(("127.0.0.1", 0), partial(StaticFiles, directory=str(root.parent))) as server:
    Thread(target=server.serve_forever, daemon=True).start()
    origin = f"http://127.0.0.1:{server.server_port}"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=chrome)
        page = browser.new_page(permissions=["clipboard-read", "clipboard-write"])
        page.route("**/*", lambda r: r.continue_() if r.request.url.startswith(origin + "/") else r.abort())
        for width in (320, 375, 1280):
            page.emulate_media(color_scheme="dark" if width == 375 else "light")
            page.set_viewport_size({"width": width, "height": 820})
            for path in pages:
                route = "/" + path.relative_to(root).as_posix().removesuffix("index.html")
                page.goto(origin + "/agentd" + route)
                page.evaluate("document.fonts.ready")
                title = page.locator("h1")
                assert title.count() == 1 and title.is_visible() and title.inner_text().strip(), route
                if route == "/quickstart/":
                    header = page.locator(".er-header")
                    toolbar = page.locator('nav[aria-label="agentd"]')
                    assert header.is_visible() and toolbar.is_visible()
                    assert page.locator(".er-footer").is_visible()
                    assert header.locator(".er-h-logo-link").get_attribute("href") == "https://everruns.com/"
                    current = header.locator('a[aria-current="location"]')
                    assert current.get_attribute("href") == "https://everruns.com/agentd/"
                    if width < 768:
                        toggle = header.locator(".er-h-menu-toggle")
                        toggle.click()
                        assert current.is_visible()
                        page.keyboard.press("Escape")
                        assert not current.is_visible()
                        toolbar.locator("[data-menu-btn]").click()
                        dialog = page.locator("[data-mobile-sidebar]")
                        dialog.wait_for(state="visible")
                        page.keyboard.press("Escape")
                        dialog.wait_for(state="hidden")
                    else:
                        header.locator(".er-h-nav-dropdown-toggle").hover()
                        assert current.is_visible()
                        page.mouse.move(0, 0)
                    page.evaluate("window.scrollTo({top: 250, behavior: 'instant'})")
                    assert header.bounding_box()["y"] < 0
                    assert abs(toolbar.bounding_box()["y"]) < 1
                    page.evaluate("window.scrollTo({top: 0, behavior: 'instant'})")
                if route == "/physical/":
                    diagrams = page.locator("[data-mermaid-diagram]")
                    assert diagrams.count() == 1
                    for name in ("local", "cluster", "zones"):
                        asset = f"/agentd/docs-assets/physical-{name}.svg"
                        img = page.locator(f'a[href="{asset}"] img[src="{asset}"]')
                        img.scroll_into_view_if_needed()
                        img.evaluate("img => img.decode()")
                        assert img.get_attribute("alt") and img.is_visible()
                        assert img.bounding_box()["width"] <= width
                    for diagram in diagrams.all():
                        svg = diagram.locator("[data-mermaid-canvas] svg")
                        svg.wait_for(state="visible")
                        assert svg.locator("title").first.text_content()
                        assert diagram.locator("pre").is_hidden()
                overflow = page.evaluate("""() => [
                    document.documentElement, ...document.querySelectorAll('pre, pre code, pre .line, .nb-table-scroll, .nb-mermaid-canvas')
                ].filter(el => el.clientWidth && el.scrollWidth > el.clientWidth + 1)
                  .map(el => [el.tagName, el.clientWidth, el.scrollWidth, el.innerText.slice(0, 60)])""")
                if overflow:
                    raise SystemExit(f"{route} overflows at {width}px: {overflow}")
                blocks = page.locator("article .nb-code-figure:not([data-mermaid-diagram])")
                assert blocks.evaluate_all("""els => els.every(el =>
                    getComputedStyle(el).backgroundColor === 'rgb(11, 22, 41)' &&
                    getComputedStyle(el.querySelector('pre')).backgroundColor === 'rgba(0, 0, 0, 0)'
                )"""), route
                if route == "/install/":
                    for snippet in ("docker run -d", "Set up agentd locally"):
                        block = blocks.filter(has_text=snippet)
                        expected = block.locator("pre code").text_content().strip()
                        await_copy = "async s => (await navigator.clipboard.readText()).trim() === s"
                        block.locator(".nb-code-copy").click()
                        page.wait_for_function(await_copy, arg=expected, timeout=5000)
                if route == "/quickstart/":
                    article = page.locator("article.docs-content")
                    command = article.locator("figure").filter(has_text='agentd run bike-shop "Can I bring my bike on Monday?"')
                    output = command.locator("xpath=following-sibling::*[1]")
                    assert "Session session_" in output.inner_text()
                    assert output.locator(".nb-code-copy").is_hidden()
                    assert abs(command.bounding_box()["y"] + command.bounding_box()["height"]
                               - output.bounding_box()["y"]) < 1
                    command.locator(".nb-code-copy").click()
                    page.wait_for_function("async s => (await navigator.clipboard.readText()).trim() === s",
                                           arg='agentd run bike-shop "Can I bring my bike on Monday?"')
                if route == "/production/":
                    block = page.locator("figure").filter(has_text="docker compose up -d")
                    page.evaluate("navigator.clipboard.writeText('')")
                    block.locator(".nb-code-copy").click()
                    page.wait_for_function("async s => (await navigator.clipboard.readText()).trim() === s",
                                           arg=compose, timeout=5000)
            print(f"PASS {len(pages)} pages and Compose copy at {width}px")
        browser.close()
    server.shutdown()
