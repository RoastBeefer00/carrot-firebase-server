//! Stored documents, with the field names and omissions Go's struct tags gave
//! them.

use crate::model::days::Day;
use crate::model::state::{Recipe, State, User};
use serde::{Deserialize, Serialize};

/// A list Go never filled is stored as null rather than as an empty array.
fn null_if_empty(list: &[String]) -> Option<Vec<String>> {
    (!list.is_empty()).then(|| list.to_vec())
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub(crate) struct RecipeDoc {
    #[serde(rename = "_firestore_id", skip_serializing)]
    pub document_id: Option<String>,
    name: String,
    time: String,
    #[serde(with = "firestore::serialize_as_null")]
    ingredients: Option<Vec<String>>,
    #[serde(with = "firestore::serialize_as_null")]
    steps: Option<Vec<String>>,
    id: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    skip_groceries: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    day: String,
}

impl From<RecipeDoc> for Recipe {
    fn from(d: RecipeDoc) -> Self {
        Recipe {
            name: d.name,
            time: d.time,
            ingredients: d.ingredients.unwrap_or_default(),
            steps: d.steps.unwrap_or_default(),
            id: d.id,
            skip_groceries: d.skip_groceries,
            day: Day::stored(&d.day),
            favorite: false,
            in_week: false,
        }
    }
}

impl From<&Recipe> for RecipeDoc {
    fn from(r: &Recipe) -> Self {
        RecipeDoc {
            document_id: None,
            name: r.name.clone(),
            time: r.time.clone(),
            ingredients: null_if_empty(&r.ingredients),
            steps: null_if_empty(&r.steps),
            id: r.id.clone(),
            skip_groceries: r.skip_groceries,
            day: r.day.to_stored(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct UserDoc {
    email: String,
    uid: String,
    display_name: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub(crate) struct StateDoc {
    user: UserDoc,
    recipes: Option<Vec<RecipeDoc>>,
    #[serde(with = "firestore::serialize_as_null")]
    favorites: Option<Vec<String>>,
}

impl From<StateDoc> for State {
    fn from(d: StateDoc) -> Self {
        State {
            user: User {
                email: d.user.email,
                uid: d.user.uid,
                display_name: d.user.display_name,
            },
            recipes: d
                .recipes
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            favorites: d.favorites,
        }
    }
}

impl From<&State> for StateDoc {
    fn from(s: &State) -> Self {
        StateDoc {
            user: UserDoc {
                email: s.user.email.clone(),
                uid: s.user.uid.clone(),
                display_name: s.user.display_name.clone(),
            },
            // Go always has a list here by the time it saves.
            recipes: Some(s.recipes.iter().map(Into::into).collect()),
            favorites: s.favorites.clone(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct IdsDoc {
    #[serde(rename = "IDs", default)]
    pub ids: Option<Vec<String>>,
}
