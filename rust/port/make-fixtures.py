#!/usr/bin/env python3
"""Writes the test users' documents and the recorded requests (inputs.jsonl)."""
import json, pathlib, urllib.parse

here = pathlib.Path(__file__).parent
cookies = json.loads((here / "fixtures/cookies.json").read_text())

def value(v):
    if v is None: return {"nullValue": None}
    if isinstance(v, bool): return {"booleanValue": v}
    if isinstance(v, str): return {"stringValue": v}
    if isinstance(v, list): return {"arrayValue": {"values": [value(x) for x in v]}}
    return {"mapValue": {"fields": {k: value(x) for k, x in v.items()}}}

def recipe(id, name, **extra):
    return {"Name": name, "Time": "20 min", "Id": id, "Ingredients": ["1 cup flour", "2 eggs"],
            "Steps": ["Mix the flour and eggs."], **extra}

def user(uid, email, name, recipes, favorites):
    doc = {"User": {"Email": email, "Uid": uid, "DisplayName": name}, "Recipes": recipes, "Favorites": favorites}
    path = here / "fixtures/users" / f"{uid}.json"
    path.parent.mkdir(exist_ok=True)
    path.write_text(json.dumps({"fields": {k: value(v) for k, v in doc.items()}}) + "\n")

user("test-user", "dev@example.com", "Dev User", [], None)
user("test-admin", "rjudes123@gmail.com", "Admin <&> 'Quote'", None, [])
# Old data: weekday names, a bad day, a repeated recipe, and unusual text.
user("test-legacy", "legacy@example.com", "Zoë 🍲",
     [recipe("seed-tomato-soup", "Roasted Tomato Soup", Day="Tue"),
      recipe("old-1", "Crème brûlée & \"friends\" <b>", Day="someday", SkipGroceries=True),
      recipe("seed-tomato-soup", "Roasted Tomato Soup", Day="Fri")],
     ["old-1", "gone", "seed-banana-pancakes"])

out = []
def req(method, path, who="user", form=None, headers=None, body=None):
    h = dict(headers or {})
    if who:
        h["Cookie"] = "userid=" + cookies.get(who, who) + h.pop("extra-cookie", "")
    if form is not None:
        h["Content-Type"] = "application/x-www-form-urlencoded"
        body = urllib.parse.urlencode(form)
    r = {"method": method, "path": path, "headers": h}
    if body is not None: r["body"] = body
    out.append(r)

q = urllib.parse.quote
ctx = lambda view="recipes", sel="", list="week", week="": [("view", view), ("sel", sel), ("list", list), ("week", week)]

# Signed out and bad sessions.
for p in ["/", "/recipes", "/groceries", "/admin", "/?list=fav", "/api/groceries"]:
    req("GET", p, who=None)
for bad in ["not-base64!", "YWJj", cookies["user"][:-4] + "AAA=", cookies["nobody"]]:
    req("GET", "/", who=bad)
req("GET", "/nothing-here", who=None)
req("PUT", "/recipes")
req("GET", "/recipes/")
req("GET", "/dist/app.js", who=None)
req("GET", "/dist/app.js?v=1", who=None)
req("GET", "/dist/missing.js", who=None)
req("OPTIONS", "/api/view", who=None, headers={"Origin": "http://example.com", "Access-Control-Request-Method": "POST"})

# Google sign-in: everything before the network call to Google.
req("GET", "/login", who=None)
req("GET", "/oauth2/callback", who=None)
req("GET", "/oauth2/callback?state=abc", who=None)
req("GET", "/oauth2/callback?state=abc", who=None, headers={"Cookie": "oauthstate=other"})
req("GET", "/oauth2/callback?state=abc", who=None, headers={"Cookie": "oauthstate=abc"})

# Empty week.
for p in ["/", "/recipes", "/groceries", "/api/groceries", "/admin", "/?week=2026-11-02", "/?week=nonsense",
          "/recipes?list=fav", "/recipes?id=missing&list=zzz&week=2027-01-04"]:
    req("GET", p)
req("GET", "/", headers={"extra-cookie": "; tz=Pacific/Auckland"})
# htmx asks for the part of a page that it swaps in.
req("GET", "/?list=other", headers={"HX-Request": "true"})
req("GET", "/recipes?id=seed-short-ribs&list=week", headers={"HX-Request": "true"})
req("GET", "/", who=None, headers={"HX-Request": "true"})
req("GET", "/api/recipes/all")

# Search and typeahead.
for term in ["", "  ", "s", "soup", "SOUP", "tk", "lc", "pancake", "zzzz", "é", "🍲", "<script>'\"&", "lemon "]:
    req("GET", "/api/recipes/typeahead?search=" + q(term))
    req("GET", "/api/recipes/typeahead?filter=ingredients&search=" + q(term))
for term in ["", "zzzz", "<b>'\"&“”"]:
    req("POST", "/api/recipes/search", form=ctx() + [("search", term), ("filter", "name")])

# Building a week. Four of the five recipes first, so "random" has one choice.
req("POST", "/api/recipes/search", form=ctx() + [("search", "soup"), ("filter", "name")])
req("POST", "/api/recipes/search", form=ctx() + [("search", "soup"), ("filter", "name")])
req("POST", "/api/recipes/pick/seed-short-ribs", form=ctx("recipes"))
req("POST", "/api/recipes/pick/seed-short-ribs", form=ctx("recipes"))
req("POST", "/api/recipes/pick/missing", form=ctx())
req("POST", "/api/recipes/pick/seed-lemon-chicken", form=ctx())
req("POST", "/api/recipes/week/seed-black-bean-tacos", form=ctx())
req("POST", "/api/recipes/random", form=ctx() + [("amount", "abc")])
req("POST", "/api/recipes/random", form=ctx() + [("amount", "3")])
# A body value wins over the query. Nothing is left to pick.
req("POST", "/api/recipes/random?amount=2", form=ctx() + [("amount", "-4")])
req("POST", "/api/recipes/replace/seed-short-ribs", form=ctx())

# Days.
req("POST", "/api/plan/day/seed-tomato-soup", form=ctx() + [("day", "2026-12-07")])
req("POST", "/api/plan/day/seed-short-ribs", form=ctx() + [("day", "2026-12-09")])
req("POST", "/api/plan/day/seed-lemon-chicken", form=ctx() + [("day", "2026-12-20")])
req("POST", "/api/plan/day/seed-lemon-chicken", form=ctx() + [("day", "tomorrow")])
req("POST", "/api/plan/day/seed-lemon-chicken", form=ctx() + [("day", "2026-02-30")])
req("POST", "/api/plan/day/missing", form=ctx() + [("day", "2026-12-07")])
req("POST", "/api/plan/swap/seed-tomato-soup", form=ctx() + [("with", "seed-short-ribs")])
req("POST", "/api/plan/swap/seed-tomato-soup", form=ctx() + [("with", "seed-tomato-soup")])
req("POST", "/api/plan/swap/seed-tomato-soup", form=ctx() + [("with", "missing")])
req("POST", "/api/plan/day/seed-tomato-soup", form=ctx() + [("day", "")])

# Favorites and groceries.
for id in ["seed-tomato-soup", "seed-banana-pancakes", "missing"]:
    req("POST", f"/api/recipes/favorites/{id}", form=ctx("recipes", id))
req("GET", "/api/recipes/favorites")
req("GET", "/recipes?list=fav&id=seed-banana-pancakes")
req("POST", "/api/recipes/favorites/seed-banana-pancakes", form=ctx("recipes", "seed-banana-pancakes", "fav"))
req("POST", "/api/recipes/groceries/seed-short-ribs", form=ctx())
req("POST", "/api/recipes/groceries/missing", form=ctx())
for p in ["/", "/recipes", "/recipes?id=seed-short-ribs", "/groceries", "/api/groceries", "/?week=2026-12-14"]:
    req("GET", p)
req("GET", "/groceries", headers={"HX-Request": "true"})
req("GET", "/?id=seed-banana-pancakes&list=fav&week=2026-12-14", headers={"HX-Request": "true"})

# Removing.
req("POST", "/api/recipes/week/seed-black-bean-tacos", form=ctx("recipes", "seed-black-bean-tacos"))
req("POST", "/api/recipes/week/missing", form=ctx())
req("DELETE", "/api/recipes/seed-short-ribs?" + urllib.parse.urlencode(ctx("recipes", "seed-short-ribs")))
req("DELETE", "/api/recipes/missing")
req("DELETE", "/api/recipes/all?" + urllib.parse.urlencode(ctx()))

# Old data.
for p in ["/", "/recipes", "/recipes?list=fav", "/groceries", "/api/groceries"]:
    req("GET", p, who="legacy")

# Admin.
upload = lambda mime, name: {"headers": {"Content-Type": "multipart/form-data; boundary=XX"},
    "body": f'--XX\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: {mime}\r\n\r\nfake bytes\r\n--XX--\r\n'}
req("POST", "/api/recipes/file", **upload("application/pdf", "a.pdf"))
req("POST", "/api/recipes/add?name=Nope")
req("GET", "/admin", who="admin")
req("GET", "/", who="admin")
req("POST", "/api/recipes/file", who="admin", form=[])
req("POST", "/api/recipes/file", who="admin", **upload("application/pdf", "a.pdf"))
req("POST", "/api/recipes/file", who="admin", **upload("image/png", "a.png"))
req("POST", "/api/recipes/add?" + urllib.parse.urlencode([
    ("name", "Zesty <Test> & Crème"), ("time", "5 min"), ("ingredient[]", "  "), ("ingredient[]", "1/2 c sugar"),
    ("ingredient[]", "2 tablespoons butter"), ("step[]", ""), ("step[]", "Stir the sugar into the butter.")]), who="admin")
req("GET", "/api/recipes/typeahead?search=zesty")

# How Echo answers around the edges of its routes.
for who in [None, "user"]:
    for method, path in [("GET", "/nope"), ("GET", "/api/nope"), ("GET", "/api"), ("POST", "/"), ("GET", "/api/recipes"),
                         ("GET", "/api/recipes/file"), ("PUT", "/api/view"), ("POST", "/login"), ("GET", "/oauth2/nope"),
                         ("GET", "/api/recipes/pick/x"), ("GET", "/login/"), ("GET", "//recipes"), ("HEAD", "/")]:
        req(method, path, who=who)
for path in ["/dist", "/dist/", "/dist/..%2FCargo.toml", "/dist/%2e%2e/Cargo.toml", "/dist/nope/", "/dist/favicon.ico?v=", "/distx"]:
    req("GET", path, who=None)
req("POST", "/dist/app.js", who=None)
req("GET", "/dist/app.js", who=None, headers={"If-Modified-Since": "Fri, 01 Jan 2100 00:00:00 GMT"})
req("GET", "/", headers={"Origin": "http://example.com"})
req("OPTIONS", "/", who=None)
req("OPTIONS", "/api/recipes/all", who=None, headers={"Origin": "http://example.com", "Access-Control-Request-Method": "DELETE", "Access-Control-Request-Headers": "hx-request"})
req("DELETE", "/api/recipes/all", form=ctx("recipes"))
req("POST", "/api/plan/day/seed-tomato-soup?day=2026-12-08")
req("POST", "/api/recipes/search", headers={"Content-Type": "multipart/form-data; boundary=XX"},
    body='--XX\r\nContent-Disposition: form-data; name="search"\r\n\r\nzzz\r\n--XX--\r\n')
req("POST", "/api/recipes/search", headers={"Content-Type": "application/x-www-form-urlencoded"}, body="search=%zz&view=recipes")
req("POST", "/api/recipes/file", who="admin", **upload("", "noext"))

# Appended last, so earlier cases keep their numbers: a document that can't be
# decoded must not sign anyone in.
user("test-broken", "broken@example.com", "Broken", "not a list", [])
req("GET", "/", who="broken")

(here / "inputs.jsonl").write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in out))
print(len(out), "requests")
