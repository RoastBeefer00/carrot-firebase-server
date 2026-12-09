"""Drives the app in a headless browser: the meals page working in place, answering
a click before the server has, placeholders, swap, remove, refresh on return.

Start the app against an emulator first (`just dev`, or rust/port/emulator.sh with
`APP_ENV=development PORT=8090`), then run rust/port/ui-test.sh. Only the sandbox
sign-in is used, and the data is the emulator's sample data, which the test changes."""
import os
import sys
from playwright.sync_api import sync_playwright

BASE = os.environ.get("APP_URL", "http://127.0.0.1:8090")
results = []


def check(name, ok, detail=""):
    results.append((name, ok, detail))
    print(("PASS " if ok else "FAIL ") + name + (f"  [{detail}]" if detail else ""))


with sync_playwright() as p:
    b = p.chromium.launch()
    ctx = b.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
    cdp = ctx.new_cdp_session(page)
    cdp.send("Network.enable")

    def slow(ms):
        cdp.send("Network.emulateNetworkConditions", {"offline": False, "latency": ms, "downloadThroughput": -1, "uploadThroughput": -1})

    rows = lambda: page.locator(".reader-list .reader-item:not(.is-pending)")
    not_planned = lambda: page.locator(".reader-list [data-drop=''] .reader-item:not(.is-pending)")

    page.goto(BASE + "/login")
    page.wait_for_load_state("networkidle")
    check("one page: the meals and the recipe side by side", page.locator(".reader-list").count() == 1 and page.locator(".reader-pane").count() == 1, page.url)
    check("Random and search are on it", page.locator("form[hx-post='/api/recipes/random']").count() == 1 and page.locator("#search-input").count() == 1)
    check("morph plugin and Alpine loaded", page.evaluate("!!(window.Alpine && Alpine.morph && window.htmx)"))
    page.evaluate("window.__marker = 1")

    # --- random adds, with placeholders
    page.select_option("select[name=amount]", "3")
    slow(800)
    page.locator("form[hx-post='/api/recipes/random'] button[type=submit]").click()
    page.wait_for_timeout(100)
    pending = page.locator(".reader-item.is-pending").count()
    check("Random shows 3 placeholder rows at once", pending == 3, f"{pending}")
    page.wait_for_function("document.querySelectorAll('.reader-item.is-pending').length === 0 && document.querySelectorAll('.reader-list [data-drop=\"\"] .reader-item').length >= 3", timeout=6000)
    slow(0)
    check("placeholders become 3 real rows, in Not planned", not_planned().count() == 3, f"{not_planned().count()}")
    check("a toast shows", page.locator(".toast").count() == 1 and page.locator(".toast").inner_text().startswith("Added"), page.locator(".toast").inner_text() if page.locator(".toast").count() else "none")

    # --- a second Random: its placeholder waits at the end, where the new row will be
    page.select_option("select[name=amount]", "1")
    slow(800)
    page.locator("form[hx-post='/api/recipes/random'] button[type=submit]").click()
    page.wait_for_timeout(100)
    order = page.evaluate("""() => [...document.querySelectorAll('.reader-list [data-drop=""] [data-items] > li')].map(li => li.querySelector('.is-pending') ? 'wait' : 'row')""")
    check("the placeholder is at the end of the list", order == ["row", "row", "row", "wait"], str(order))
    page.wait_for_function("document.querySelectorAll('.reader-item.is-pending').length === 0 && document.querySelectorAll('.reader-list [data-drop=\"\"] .reader-item').length >= 4", timeout=6000)
    slow(0)
    check("and the new recipe lands there", not_planned().count() == 4, f"{not_planned().count()}")

    # --- open one without leaving
    first = not_planned().first
    name = first.locator(".reader-item-name").inner_text()
    first.locator(".reader-item-main").click()
    page.wait_for_function("n => document.querySelector('.reader-article h1')?.innerText === n", arg=name, timeout=5000)
    check("a row opens its recipe in place", page.evaluate("window.__marker") == 1 and page.locator(".reader-article h1").inner_text() == name)

    # --- heart flips before the answer
    slow(1000)
    heart = page.locator(".reader-article button", has_text="Favorite")
    was = heart.get_attribute("aria-pressed")
    heart.click()
    page.wait_for_timeout(80)
    now = heart.get_attribute("aria-pressed")
    check("heart flips before the server answers", now != was, f"{was} -> {now}")
    page.wait_for_timeout(2300)
    slow(0)
    check("and the answer keeps it", page.locator(".reader-article button", has_text="Favorite").get_attribute("aria-pressed") == now)

    # --- three quick taps on the grocery pill
    slow(400)
    pill = page.locator(".reader-article button.pill")
    start = pill.get_attribute("aria-pressed")
    pill.click(); pill.click(); pill.click()
    seen = set()
    for _ in range(25):
        seen.add(page.locator(".reader-article button.pill").get_attribute("aria-pressed"))
        page.wait_for_timeout(60)
    flipped = "true" if start == "false" else "false"
    check("three quick taps end flipped once, never flickering", seen == {flipped}, f"start={start} seen={sorted(seen)}")
    page.wait_for_timeout(1500)
    slow(0)

    # --- a day chip moves the row at once
    slow(800)
    chip = page.locator(".day-chip").nth(3)
    day = chip.get_attribute("data-day")
    chip.click()
    page.wait_for_timeout(100)
    moved = page.locator(f".reader-list [data-drop='{day}'] .reader-item", has_text=name).count()
    chips = [c.get_attribute("aria-pressed") for c in page.locator(".day-chip").all()]
    check("choosing a day moves the row there at once", moved == 1, f"{moved}")
    check("and only that chip is on", chips.count("true") == 1 and chips[3] == "true", str(chips))
    page.wait_for_timeout(2000)
    slow(0)
    check("it stays there after the answer", page.locator(f".reader-list [data-drop='{day}'] .reader-item", has_text=name).count() == 1)

    # --- swap and remove from the row, without opening anything
    row = not_planned().first
    other = row.locator(".reader-item-name").inner_text()
    slow(800)
    row.hover()
    row.locator("button[aria-label='Swap for another recipe']").click()
    page.wait_for_timeout(100)
    check("swapping dims the row at once", page.locator(".reader-list .is-busy").count() >= 1)
    page.wait_for_timeout(2300)
    slow(0)
    names = [n.inner_text() for n in page.locator(".reader-list .reader-item-name").all()]
    check("and swaps in another recipe", other not in names and page.locator(".reader-list .is-busy").count() == 0, f"{other} gone from {len(names)} rows")

    count = rows().count()
    victim = not_planned().first
    vname = victim.locator(".reader-item-name").inner_text()
    slow(800)
    victim.hover()
    victim.locator("button[aria-label=Remove]").click()
    page.wait_for_timeout(300)
    check("removing hides the row at once", page.locator(".reader-list .is-leaving").count() == 1)
    page.wait_for_timeout(2200)
    slow(0)
    check("and it is gone after the answer", rows().count() == count - 1 and page.locator(".reader-list .reader-item-name", has_text=vname).count() == 0)

    # --- moving to a list is a plain address, answered with the part htmx swaps in
    asked = []
    page.on("request", lambda r: asked.append((r.url, r.headers.get("hx-request", ""))) if "list=fav" in r.url else None)
    page.locator(".seg-full button").last.click()
    page.wait_for_function("location.search.includes('list=fav')")
    page.wait_for_timeout(300)
    check("the Favorites tab asks for its address with HX-Request", len(asked) == 1 and asked[0][1] == "true", str(asked))
    check("and that address has nothing added to it", asked and "view=" not in asked[0][0] and "sel=" not in asked[0][0], asked[0][0] if asked else "")
    check("and the browser's address follows", page.evaluate("window.__marker") == 1 and page.url.endswith("/?list=fav"), page.url)
    whole = page.request.get(BASE + "/?list=fav").text()
    part = page.request.get(BASE + "/?list=fav", headers={"HX-Request": "true"}).text()
    check("the same address gives a browser the whole document", whole.lstrip().lower().startswith("<!doctype html>"))
    check("and htmx only the part", not part.lstrip().lower().startswith("<!doctype") and 'id="view-ctx"' in part)
    page.locator(".seg-full button").first.click()
    page.wait_for_function("!location.search.includes('list=fav')")

    # --- an open cooking view survives an update to the page
    page.locator(".reader-list .reader-item-main").first.click()
    page.wait_for_selector(".reader-article")
    page.locator(".reader-article button", has_text="Make this recipe").click()
    page.wait_for_function("Alpine.$data(document.querySelector('[x-data^=cookMode]')).cooking === true")
    page.evaluate("Alpine.$data(document.querySelector('[x-data^=cookMode]')).step = 2")
    page.locator(".reader-article button", has_text="Favorite").dispatch_event("click")
    page.wait_for_timeout(1000)
    state = page.evaluate("(() => { const d = Alpine.$data(document.querySelector('[x-data^=cookMode]')); return [d.cooking, d.step]; })()")
    check("the cooking view stays open, on its step, after the page updates", state == [True, 2], str(state))
    page.evaluate("Alpine.$data(document.querySelector('[x-data^=cookMode]')).hide()")
    page.wait_for_timeout(200)

    # --- refresh on return, without a reload
    page.evaluate("window.__marker = 2")
    page.evaluate("""() => { let off = 0; const real = Date.now; Date.now = () => real() + off;
      Object.defineProperty(document, 'visibilityState', {configurable: true, get: () => window.__hidden ? 'hidden' : 'visible'});
      window.__hidden = true; document.dispatchEvent(new Event('visibilitychange')); off = 60000; window.__hidden = false; document.dispatchEvent(new Event('visibilitychange')); }""")
    page.wait_for_timeout(1200)
    check("returning to the tab refreshes in place", page.evaluate("window.__marker") == 2)

    # --- the grocery drawer slides in and out, and is gone afterwards
    page.locator("header button", has_text="Groceries").click()
    page.wait_for_selector("#drawer [role=dialog]")
    page.wait_for_timeout(50)
    check("the drawer slides in", page.evaluate("document.getAnimations({subtree: true}).some(a => a.animationName === 'drawer-slide')"))
    page.wait_for_timeout(400)
    page.keyboard.press("Escape")
    page.wait_for_timeout(60)
    check("closing plays first", page.locator("#drawer [data-closing]").count() == 1)
    page.wait_for_timeout(400)
    check("and then the drawer is gone", page.locator("#drawer [role=dialog]").count() == 0)

    check("no console errors", not errors, "; ".join(errors)[:300])

    # --- an ended session: the page's request is redirected somewhere a script can't follow
    page.route(lambda url: "list=fav" in url, lambda r: r.abort("failed"))
    page.locator(".seg-full button").last.click()
    page.wait_for_timeout(1500)
    page.unroute(lambda url: "list=fav" in url)
    check("a request that can't complete reloads the page the usual way", page.evaluate("window.__marker") != 2 or "login" in page.url, page.url)
    b.close()

bad = [r for r in results if not r[1]]
print(f"\n{len(results) - len(bad)}/{len(results)} passed")
sys.exit(1 if bad else 0)
