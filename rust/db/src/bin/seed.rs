//! Port of `cmd/seed`: loads sample recipes into the local emulator. It refuses
//! to run anywhere else, and the production image never builds it.

use carrot_core::state::Recipe;
use carrot_core::text::normalize_ingredient;
use carrot_db::{Db, Error};

struct SampleRecipe {
    id: &'static str,
    name: &'static str,
    time: &'static str,
    ingredients: &'static [&'static str],
    steps: &'static [&'static str],
}

const RECIPES: &[SampleRecipe] = &[
    SampleRecipe {
        id: "seed-short-ribs",
        name: "Red Wine Braised Short Ribs",
        time: "3 hours",
        ingredients: &[
            "4 lb bone-in short ribs",
            "2 tbsp olive oil",
            "1 onion, diced",
            "3 carrots, chopped",
            "4 cloves garlic",
            "2 cups dry red wine",
            "2 cups beef stock",
            "2 sprigs rosemary",
            "1 lemon, zested",
            "1/4 cup chopped parsley",
            "Salt",
            "Pepper",
        ],
        steps: &[
            "Preheat the oven to 325°F.",
            "Pat the short ribs dry and season generously on all sides with salt and pepper. Heat the oil in a large Dutch oven over medium-high heat until shimmering, then sear the ribs in batches, about 3 minutes per side, until deeply browned. Don't crowd the pot or the meat will steam instead of browning. Transfer the ribs to a plate and pour off all but two tablespoons of fat. Add the onion and carrots with a pinch of salt and cook, stirring often and scraping up the browned bits, until softened and starting to color, about 8 minutes. Add the garlic and cook until fragrant. Pour in the wine, bring to a boil, and reduce by half, about 10 minutes.",
            "Return the ribs to the pot, add the stock and rosemary, cover, and braise in the oven for 2½ hours.",
            "Mix the lemon zest and parsley, then scatter over the ribs and serve.",
        ],
    },
    SampleRecipe {
        id: "seed-lemon-chicken",
        name: "Lemon Garlic Chicken Thighs",
        time: "40 min",
        ingredients: &[
            "6 chicken thighs",
            "2 tbsp butter",
            "4 cloves garlic",
            "1 lemon, sliced",
            "1/2 cup chicken stock",
            "1 tsp dried thyme",
            "Salt",
        ],
        steps: &[
            "Season the chicken with salt and thyme.",
            "Melt the butter in a skillet over medium-high heat and brown the chicken skin side down for 7 minutes.",
            "Flip the chicken, add the garlic, lemon, and stock, then simmer for 20 minutes until cooked through.",
        ],
    },
    SampleRecipe {
        id: "seed-black-bean-tacos",
        name: "Black Bean Tacos",
        time: "20 min",
        ingredients: &[
            "2 cans black beans",
            "1 tbsp olive oil",
            "1 tsp cumin",
            "8 corn tortillas",
            "1 avocado, sliced",
            "1 lime",
            "1/2 cup crumbled cotija",
        ],
        steps: &[
            "Warm the oil in a saucepan, add the cumin and beans, and simmer for 10 minutes, mashing some of the beans.",
            "Char the tortillas directly over a burner or in a dry skillet.",
            "Fill the tortillas with beans, avocado, and cotija, then finish with lime juice.",
        ],
    },
    SampleRecipe {
        id: "seed-tomato-soup",
        name: "Roasted Tomato Soup",
        time: "1 hour",
        ingredients: &[
            "3 lb roma tomatoes",
            "1 onion, quartered",
            "6 cloves garlic",
            "3 tbsp olive oil",
            "3 cups vegetable stock",
            "1/2 cup heavy cream",
            "1 cup basil leaves",
        ],
        steps: &[
            "Heat the oven to 425°F and roast the tomatoes, onion, and garlic with the oil for 40 minutes.",
            "Transfer to a pot, add the stock and basil, and simmer for 10 minutes.",
            "Blend until smooth and stir in the cream.",
        ],
    },
    SampleRecipe {
        id: "seed-banana-pancakes",
        name: "Banana Pancakes",
        time: "25 min",
        ingredients: &[
            "2 ripe bananas",
            "2 eggs",
            "1 1/2 cups flour",
            "1 cup milk",
            "2 tsp baking powder",
            "1 tbsp butter",
        ],
        steps: &[
            "Mash the bananas, then whisk in the eggs and milk.",
            "Fold in the flour and baking powder until just combined.",
            "Cook in a buttered skillet over medium heat, about 2 minutes per side.",
        ],
    },
];

impl From<&SampleRecipe> for Recipe {
    fn from(r: &SampleRecipe) -> Self {
        Recipe {
            id: r.id.into(),
            name: r.name.into(),
            time: r.time.into(),
            ingredients: r
                .ingredients
                .iter()
                // INFALLIBLE: the port of `NormalizeIngredient` has no error to return.
                .map(|i| normalize_ingredient((*i).into()).unwrap_or_default())
                .collect(),
            steps: r.steps.iter().map(|s| (*s).into()).collect(),
            ..Recipe::default()
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Checked before connecting, so nothing real is ever opened.
    if !carrot_db::dev_sandbox() {
        eprintln!(
            "refusing to seed: needs APP_ENV=development, FIRESTORE_EMULATOR_HOST, and a demo- FIRESTORE_PROJECT_ID"
        );
        std::process::exit(1);
    }
    let recipes: Vec<Recipe> = RECIPES.iter().map(Into::into).collect();
    Db::connect().await?.seed(&recipes).await?;
    println!("Seeded {} recipes", recipes.len());
    Ok(())
}
