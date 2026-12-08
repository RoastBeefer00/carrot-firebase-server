//! Port of `services/cache.go`: every recipe in memory, kept current by a
//! Firestore listener.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use crate::model::state::Recipe;
use crate::text::rank;
use firestore::{
    FirestoreDb, FirestoreListenEvent, FirestoreListenerTarget, FirestoreMemListenStateStorage,
};
use tokio::sync::watch;

use crate::db::docs::RecipeDoc;
use crate::db::{Db, Result};

const TARGET: u32 = 1;

#[derive(Default)]
struct Contents {
    /// By document name, the order Firestore lists a collection in.
    by_name: BTreeMap<String, Recipe>,
    recipes: Arc<Vec<Recipe>>,
    /// The first full listing has arrived.
    current: bool,
}

#[derive(Clone)]
pub struct RecipeCache {
    contents: Arc<RwLock<Contents>>,
    ready: watch::Receiver<bool>,
}

impl RecipeCache {
    /// Starts listening. The listener reconnects by itself and runs for as long
    /// as the returned guard is kept.
    pub async fn start(db: &Db) -> Result<(Self, impl Drop + use<>)> {
        let contents = Arc::new(RwLock::new(Contents::default()));
        let (sender, ready) = watch::channel(false);
        let sender = Arc::new(sender);
        let mut listener =
            db.0.create_listener(FirestoreMemListenStateStorage::new())
                .await?;
        db.0.fluent()
            .select()
            .from("recipes")
            .listen()
            .add_target(FirestoreListenerTarget::new(TARGET), &mut listener)?;
        let shared = contents.clone();
        listener
            .start(move |event| {
                let (contents, sender) = (shared.clone(), sender.clone());
                async move {
                    let mut contents = contents.write().unwrap_or_else(PoisonError::into_inner);
                    if apply(&mut contents, event) {
                        contents.recipes = Arc::new(contents.by_name.values().cloned().collect());
                        tracing::info!(count = contents.recipes.len(), "recipe cache updated");
                        sender.send_replace(true);
                    }
                    Ok(())
                }
            })
            .await?;
        Ok((Self { contents, ready }, Guard(Some(listener))))
    }

    /// Whether the first listing arrived within `timeout`.
    pub async fn wait_ready(&self, timeout: Duration) -> bool {
        let mut ready = self.ready.clone();
        tokio::time::timeout(timeout, ready.wait_for(|r| *r))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    pub fn all(&self) -> Arc<Vec<Recipe>> {
        self.contents
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .recipes
            .clone()
    }

    pub fn get(&self, id: &str) -> Option<Recipe> {
        self.all().iter().find(|r| r.id == id).cloned()
    }

    #[tracing::instrument(name = "search", skip_all, fields(by = "name"))]
    pub fn search_by_name(&self, query: &str, limit: usize) -> Vec<Recipe> {
        by_name(&self.all(), query, limit)
    }

    #[tracing::instrument(name = "search", skip_all, fields(by = "ingredient"))]
    pub fn search_by_ingredient(&self, query: &str, limit: usize) -> Vec<Recipe> {
        by_ingredient(&self.all(), query, limit)
    }
}

/// Applies one event; true when readers should see a new list.
fn apply(contents: &mut Contents, event: FirestoreListenEvent) -> bool {
    match event {
        FirestoreListenEvent::DocumentChange(change) => {
            let Some(doc) = change.document else {
                return false;
            };
            // A change that no longer matches the query is a removal.
            if change.target_ids.is_empty() {
                contents.by_name.remove(&doc.name);
            } else {
                match FirestoreDb::deserialize_doc_to::<RecipeDoc>(&doc) {
                    Ok(recipe) => {
                        contents.by_name.insert(doc.name, recipe.into());
                    }
                    Err(error) => {
                        tracing::warn!(%error, name = doc.name, "recipe cache decode error");
                        contents.by_name.remove(&doc.name);
                    }
                }
            }
            contents.current
        }
        FirestoreListenEvent::DocumentDelete(delete) => {
            contents.by_name.remove(&delete.document);
            contents.current
        }
        FirestoreListenEvent::DocumentRemove(remove) => {
            contents.by_name.remove(&remove.document);
            contents.current
        }
        FirestoreListenEvent::TargetChange(change) => {
            // 3 is CURRENT, 4 is RESET (see Firestore's TargetChangeType).
            match change.target_change_type {
                3 => {
                    contents.current = true;
                    true
                }
                4 => {
                    contents.current = false;
                    contents.by_name.clear();
                    false
                }
                _ => false,
            }
        }
        FirestoreListenEvent::Filter(_) => false,
    }
}

fn by_name(recipes: &[Recipe], query: &str, limit: usize) -> Vec<Recipe> {
    rank(query, recipes.iter().map(|r| r.name.as_str()))
        .into_iter()
        .filter_map(|i| recipes.get(i))
        .take(limit)
        .cloned()
        .collect()
}

fn by_ingredient(recipes: &[Recipe], query: &str, limit: usize) -> Vec<Recipe> {
    let (owners, lines): (Vec<usize>, Vec<&str>) = recipes
        .iter()
        .enumerate()
        .flat_map(|(i, r)| r.ingredients.iter().map(move |line| (i, line.as_str())))
        .unzip();
    let mut seen = HashSet::new();
    rank(query, lines)
        .into_iter()
        .filter_map(|line| owners.get(line).copied())
        .filter(|owner| seen.insert(*owner))
        .filter_map(|owner| recipes.get(owner))
        .take(limit)
        .cloned()
        .collect()
}

/// Stops the listener when dropped.
struct Guard(Option<firestore::FirestoreListener<FirestoreDb, FirestoreMemListenStateStorage>>);

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(mut listener) = self.0.take()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(async move {
                if let Err(error) = listener.shutdown().await {
                    tracing::warn!(%error, "recipe cache listener shutdown");
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_is_found_once_however_many_lines_match() {
        let recipe = |id: &str, lines: &[&str]| Recipe {
            id: id.into(),
            name: id.into(),
            ingredients: lines.iter().map(|l| l.to_string()).collect(),
            ..Recipe::default()
        };
        let all = [recipe("a", &["egg", "eggs"]), recipe("b", &["milk"])];
        let ids: Vec<_> = by_ingredient(&all, "egg", 6)
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, ["a"]);
        assert!(by_name(&all, "", 6).is_empty());
    }
}
