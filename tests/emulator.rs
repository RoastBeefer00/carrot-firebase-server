//! Against the Firestore emulator, with the data Go seeds. Run through
//! `rust/port/db-test.sh`, which resets it and compares what is stored.

use std::time::Duration;

use carrot::db::{Db, Error, RecipeCache};
use carrot::model::state::{Recipe, State, User};

const USERS: [&str; 3] = ["test-user", "test-admin", "test-legacy"];

async fn db() -> Db {
    let project = std::env::var("FIRESTORE_PROJECT_ID").unwrap_or_default();
    assert!(project.starts_with("demo-"), "only ever a demo- project");
    assert!(std::env::var("FIRESTORE_EMULATOR_HOST").is_ok());
    Db::connect().await.expect("the emulator")
}

/// Reading and writing back must leave Go's documents exactly as they were.
#[tokio::test]
#[ignore = "needs the emulator; run rust/port/db-test.sh"]
async fn rewrites_go_documents_unchanged() {
    let db = db().await;
    for uid in USERS {
        let state = db.state(uid).await.expect(uid);
        assert_eq!(state.user.uid, uid);
        db.save_state(&state).await.expect(uid);
        assert_eq!(db.state(uid).await.expect(uid), state);
    }
}

#[tokio::test]
#[ignore = "needs the emulator; run rust/port/db-test.sh"]
async fn reads_adds_and_hears_about_recipes() {
    let db = db().await;
    assert!(matches!(db.state("nobody").await, Err(Error::NotFound(_))));
    assert!(matches!(
        db.recipe("nothing").await,
        Err(Error::NotFound(_))
    ));
    assert_eq!(db.recipe_ids().await.expect("ids").len(), 5);
    assert_eq!(
        db.recipe("seed-tomato-soup").await.expect("seeded").name,
        "Roasted Tomato Soup"
    );

    let (cache, _listener) = RecipeCache::start(&db).await.expect("a listener");
    assert!(cache.wait_ready(Duration::from_secs(20)).await);
    let ids: Vec<_> = cache.all().iter().map(|r| r.id.clone()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!((ids.len(), &ids), (5, &sorted));

    let id = db
        .add_recipe(Recipe {
            name: "Zebra Cake".into(),
            ..Recipe::default()
        })
        .await
        .expect("added");
    assert_eq!(db.recipe(&id).await.expect("stored").id, id);
    assert_eq!(db.recipe_ids().await.expect("ids").last(), Some(&id));
    for _ in 0..100 {
        if cache.get(&id).is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        cache
            .search_by_name("zebra", 6)
            .first()
            .map(|r| r.id.clone()),
        Some(id)
    );

    let new = State {
        user: User {
            email: "new@example.com".into(),
            uid: "new-user".into(),
            display_name: "New".into(),
        },
        ..State::default()
    };
    db.save_state(&new).await.expect("created");
    assert_eq!(db.state("new-user").await.expect("stored"), new);
}
