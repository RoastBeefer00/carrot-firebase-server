//! Port of Go's `db/`, and of the Firestore calls the handlers make: stored
//! documents, the recipe cache and the session cookie.

mod cache;
mod docs;
pub mod session;

use crate::model::state::{Recipe, State};
use firestore::{FirestoreDb, errors::FirestoreError};
use tracing::instrument;

pub use cache::RecipeCache;
use docs::{IdsDoc, RecipeDoc, StateDoc};

const PRODUCTION_PROJECT: &str = "r-j-magenta-carrot-42069";
/// The one document of the `ids` collection.
const IDS_DOC: &str = "hHjqXrWMhH7WDTPEwlkN";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Firestore(#[from] FirestoreError),
    #[error("{0} not found")]
    NotFound(String),
    #[error("no ids document found")]
    NoIds,
    #[error("ids document empty")]
    EmptyIds,
    #[error(
        "refusing to open Firestore: APP_ENV=development requires FIRESTORE_EMULATOR_HOST and a demo- FIRESTORE_PROJECT_ID (use devenv up)"
    )]
    NotSandboxed,
}

pub type Result<T> = std::result::Result<T, Error>;

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// Local development wired to the emulator with a demo project, which cannot
/// resolve to real data.
fn sandbox(app_env: &str, emulator: &str, project: &str) -> bool {
    app_env == "development" && !emulator.is_empty() && project.starts_with("demo-")
}

pub fn dev_sandbox() -> bool {
    sandbox(
        &var("APP_ENV"),
        &var("FIRESTORE_EMULATOR_HOST"),
        &var("FIRESTORE_PROJECT_ID"),
    )
}

/// The Google project holding the data.
pub fn project_id() -> String {
    Some(var("FIRESTORE_PROJECT_ID"))
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| PRODUCTION_PROJECT.to_string())
}

#[derive(Clone)]
pub struct Db(FirestoreDb);

impl Db {
    pub async fn connect() -> Result<Self> {
        if var("APP_ENV") == "development" && !dev_sandbox() {
            return Err(Error::NotSandboxed);
        }
        Ok(Self(FirestoreDb::new(project_id()).await?))
    }

    /// The saved state of a user, as stored.
    #[instrument(name = "db.state", skip_all)]
    pub async fn state(&self, uid: &str) -> Result<State> {
        let doc: Option<StateDoc> = self
            .0
            .fluent()
            .select()
            .by_id_in("users")
            .obj()
            .one(uid)
            .await?;
        doc.map(Into::into)
            .ok_or_else(|| Error::NotFound(format!("users/{uid}")))
    }

    /// Overwrites the user's whole document.
    #[instrument(name = "db.save_state", skip_all)]
    pub async fn save_state(&self, state: &State) -> Result<()> {
        let _: StateDoc = self
            .0
            .fluent()
            .update()
            .in_col("users")
            .document_id(&state.user.uid)
            .object(&StateDoc::from(state))
            .execute()
            .await?;
        Ok(())
    }

    #[instrument(name = "db.recipe", skip_all)]
    pub async fn recipe(&self, id: &str) -> Result<Recipe> {
        let doc: Option<RecipeDoc> = self
            .0
            .fluent()
            .select()
            .by_id_in("recipes")
            .obj()
            .one(id)
            .await?;
        doc.map(Into::into)
            .ok_or_else(|| Error::NotFound(format!("recipes/{id}")))
    }

    /// Loads sample data under fixed ids. Refuses anywhere but the sandbox.
    pub async fn seed(&self, recipes: &[Recipe]) -> Result<()> {
        if !dev_sandbox() {
            return Err(Error::NotSandboxed);
        }
        for recipe in recipes {
            let _: RecipeDoc = self
                .0
                .fluent()
                .update()
                .in_col("recipes")
                .document_id(&recipe.id)
                .object(&RecipeDoc::from(recipe))
                .execute()
                .await?;
        }
        let ids = IdsDoc {
            ids: Some(recipes.iter().map(|r| r.id.clone()).collect()),
        };
        let _: IdsDoc = self
            .0
            .fluent()
            .update()
            .in_col("ids")
            .document_id(IDS_DOC)
            .object(&ids)
            .execute()
            .await?;
        Ok(())
    }

    /// The ids of every recipe, from the first document of `ids`.
    #[instrument(name = "db.recipe_ids", skip_all)]
    pub async fn recipe_ids(&self) -> Result<Vec<String>> {
        let docs: Vec<IdsDoc> = self.0.fluent().select().from("ids").obj().query().await?;
        let ids = docs.into_iter().next().ok_or(Error::NoIds)?.ids;
        match ids {
            Some(ids) if !ids.is_empty() => Ok(ids),
            _ => Err(Error::EmptyIds),
        }
    }

    /// Stores a new recipe under an id of its own, and lists that id.
    #[instrument(name = "db.add_recipe", skip_all)]
    pub async fn add_recipe(&self, mut recipe: Recipe) -> Result<String> {
        let added: RecipeDoc = self
            .0
            .fluent()
            .insert()
            .into("recipes")
            .generate_document_id()
            .object(&RecipeDoc::from(&recipe))
            .execute()
            .await?;
        // The insert's answer holds what was sent; the new id is in the name.
        recipe.id = added
            .document_id
            .ok_or_else(|| Error::NotFound("new recipe id".into()))?;
        let _: RecipeDoc = self
            .0
            .fluent()
            .update()
            .in_col("recipes")
            .document_id(&recipe.id)
            .object(&RecipeDoc::from(&recipe))
            .execute()
            .await?;

        let list: Option<IdsDoc> = self
            .0
            .fluent()
            .select()
            .by_id_in("ids")
            .obj()
            .one(IDS_DOC)
            .await?;
        let mut list = list.ok_or_else(|| Error::NotFound(format!("ids/{IDS_DOC}")))?;
        list.ids.get_or_insert_default().push(recipe.id.clone());
        let _: IdsDoc = self
            .0
            .fluent()
            .update()
            .in_col("ids")
            .document_id(IDS_DOC)
            .object(&list)
            .execute()
            .await?;
        Ok(recipe.id)
    }
}

#[cfg(test)]
mod tests {
    use super::sandbox;

    #[test]
    fn only_an_emulator_and_a_demo_project_make_a_sandbox() {
        assert!(sandbox("development", "127.0.0.1:8200", "demo-carrot"));
        assert!(!sandbox("development", "", "demo-carrot"));
        assert!(!sandbox("development", "127.0.0.1:8200", "r-j-magenta"));
        assert!(!sandbox("", "127.0.0.1:8200", "demo-carrot"));
    }
}
