#!/usr/bin/env python3
"""Writes views-inputs.jsonl: varied data for comparing every template."""
import json, pathlib, random

r = random.Random(11)
words = ["Soup", "Crème brûlée", "<b>bold</b>", "Tom's \"best\"", "R&J", "🍲 stew", "a b+c?d=e#f%20", "line sep", "tab\there", "back\\slash", "nbsp x", "", "{{x}}"]
lines = ["1 onion, diced", "2 cups flour", "1/2 cup milk", "4 cloves garlic", "Salt and pepper", "2 (14 oz) cans tomatoes", "1 <weird> 'item' & \"more\"", "6 chicken thighs"]
steps = ["Dice the onion.", "Add flour, milk and garlic.", "Season with salt and pepper <now> & 'then'.", "Wait.", "Sear the chicken thighs with <weird> items."]
days = ["", "2026-12-07", "2026-12-09", "2026-12-13", "2026-12-14", "2026-12-20", "2026-11-30", "2027-01-01", "Mon", "junk"]
weeks = ["2026-12-07", "2026-12-14", "2026-11-30", "2026-12-28", "2026-10-05", "2027-03-01"]

def recipe(i):
    return {"Name": r.choice(words), "Time": r.choice(["20 min", "1 hour", "", "<1h & more>"]),
            "Id": f"id{i}" if r.random() < 0.8 else r.choice(words) + str(i),
            "Ingredients": r.choice([None, [], r.sample(lines, r.randrange(1, 5))]),
            "Steps": r.choice([None, r.sample(steps, r.randrange(1, 4))]),
            "Favorite": r.random() < 0.5, "SkipGroceries": r.random() < 0.3,
            "Day": r.choice(days), "InWeek": r.random() < 0.7}

def recipes():
    return [recipe(i) for i in range(r.choice([0, 1, 2, 4]))]

def shell():
    return {"User": {"DisplayName": r.choice(words), "Email": "a@b.c", "Uid": "u"},
            "Active": r.choice(["plan", "recipes", "groceries", ""]), "GroceryCount": r.choice([0, 1, 12]),
            "IsAdmin": r.random() < 0.5, "Toast": r.choice(["", "Cleared this week", "No recipes match “<x>” & 'y'"])}

out = []
def view(**data):
    out.append({"fn": "RenderView", "args": [json.dumps(data, ensure_ascii=False)]})

for i in range(120):
    view(View="plan", Shell=shell(), Week=r.choice(weeks), Today="2026-12-09", Recipes=recipes(), Full=i < 3)
for i in range(300):
    view(View="recipes", Shell=shell(), Week=r.choice(weeks), Today="2026-12-09", Recipes=recipes(), Favorites=recipes(),
         List=r.choice(["week", "fav"]), Selected=r.choice([-1, 0, 0, 1, 3]), Detail=r.random() < 0.6, Full=i < 3)
for i in range(60):
    v = r.choice(["groceries", "drawer"])
    view(View=v, Shell=shell(), Lines=r.sample(lines, r.randrange(0, 6)), Meals=r.choice([0, 1, 5]), Full=i < 2)
for i in range(8):
    view(View="admin", Shell=shell(), Full=i < 2)
view(View="adminPanel")
for i in range(40):
    view(View="recipeForm", Recipe=recipe(i))
    view(View="typeahead", Recipes=recipes())
for size in ["5", "<'>", ""]:
    view(View="spinner", List=size)
for w in ["", "2026-12-07", "a b&c=d/e?f", "é~_-."]:
    out.append({"fn": "PlanURL", "args": [w]})
    out.append({"fn": "DayLong", "args": [w]})
    for l in ["week", "fav", ""]:
        out.append({"fn": "RecipesURL", "args": [l, w, w[::-1]]})
for d in days:
    out.append({"fn": "DayLong", "args": [d]})
path = pathlib.Path(__file__).with_name("views-inputs.jsonl")
path.write_text("".join(json.dumps(x, ensure_ascii=False) + "\n" for x in out))
print(len(out))
