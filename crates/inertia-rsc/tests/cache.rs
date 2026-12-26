//! Tagged data in Laravel's cache.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use inertia_rsc::{cached, revalidate_tag, update_tag};
use laravel::cache;
use laravel::testing::prelude::*;

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("CACHE_STORE", "memory")])
        .create()
}

/// Data that is different each time it is made.
#[derive(Clone, Default)]
struct Source(Arc<AtomicU32>);
impl Source {
    async fn read(&self, key: &str, tags: &[&str]) -> laravel::Result<u32> {
        let made = self.0.clone();
        cached(key, tags, 10.minutes(), async move || {
            Ok(made.fetch_add(1, Ordering::SeqCst) + 1)
        })
        .await
    }
    fn made(&self) -> u32 {
        self.0.load(Ordering::SeqCst)
    }
    /// Work in the background has no handle to wait for.
    async fn until_made(&self, times: u32) {
        for _ in 0..200 {
            if self.made() >= times {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert_eq!(self.made(), times);
        tokio::time::sleep(std::time::Duration::from_millis(20)).await; // It is stored after that.
    }
}

#[laravel::test(app = app)]
async fn data_is_made_once(_app: Application) {
    let source = Source::default();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 1);
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 1);
    assert_eq!(source.read("untagged", &[]).await.unwrap(), 2);
    assert_eq!(source.read("untagged", &[]).await.unwrap(), 2);
}

#[laravel::test(app = app)]
async fn data_is_made_again_after_its_time(app: Application) {
    let source = Source::default();
    source.read("films", &["films"]).await.unwrap();
    app.travel(11.minutes());
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 2);
}

#[laravel::test(app = app)]
async fn update_tag_expires_everything_with_the_tag(_app: Application) {
    let source = Source::default();
    source.read("page:1", &["films"]).await.unwrap();
    source.read("page:2", &["genres", "films"]).await.unwrap();
    source.read("other", &["genres"]).await.unwrap();
    update_tag("films").await.unwrap();
    assert_eq!(source.read("page:1", &["films"]).await.unwrap(), 4);
    assert_eq!(
        source.read("page:2", &["genres", "films"]).await.unwrap(),
        5
    );
    assert_eq!(source.read("other", &["genres"]).await.unwrap(), 3);
    assert_eq!(source.read("page:1", &["films"]).await.unwrap(), 4);
}

#[laravel::test(app = app)]
async fn revalidate_tag_gives_the_old_data_once_more(_app: Application) {
    let source = Source::default();
    source.read("films", &["films"]).await.unwrap();
    revalidate_tag("films").await.unwrap();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 1);
    source.until_made(2).await;
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 2);
    assert_eq!(source.made(), 2);
}

#[laravel::test(app = app)]
async fn many_visitors_cause_one_revalidation(_app: Application) {
    let made = Arc::new(AtomicU32::new(0));
    let read = || {
        let made = made.clone();
        cached("films", ["films"], 10.minutes(), async move || {
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            Ok(made.fetch_add(1, Ordering::SeqCst) + 1)
        })
    };
    read().await.unwrap();
    revalidate_tag("films").await.unwrap();
    for _ in 0..5 {
        assert_eq!(read().await.unwrap(), 1);
    }
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(read().await.unwrap(), 2);
    assert_eq!(made.load(Ordering::SeqCst), 2);
}

#[laravel::test(app = app)]
async fn update_wins_over_revalidate(_app: Application) {
    let source = Source::default();
    source.read("films", &["films"]).await.unwrap();
    update_tag("films").await.unwrap();
    revalidate_tag("films").await.unwrap();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 2);
}

/// Someone reads, the data changes, and only then the old data is stored.
#[laravel::test(app = app)]
async fn an_update_while_data_is_being_made_is_not_lost(_app: Application) {
    let old = cached("films", ["films"], 10.minutes(), async || {
        update_tag("films").await?;
        Ok("old".to_owned())
    });
    assert_eq!(old.await.unwrap(), "old");
    let next = cached("films", ["films"], 10.minutes(), async || {
        Ok("new".to_owned())
    });
    assert_eq!(next.await.unwrap(), "new");
}

/// A store may drop what it likes, for example Redis when it is full.
#[laravel::test(app = app)]
async fn a_lost_tag_expires_the_data(_app: Application) {
    let source = Source::default();
    source.read("films", &["films"]).await.unwrap();
    cache::forget("inertia-rsc:tag:films:updated")
        .await
        .unwrap();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 2);
}

/// After a deploy the same key may hold data of another type, or with other tags.
#[laravel::test(app = app)]
async fn data_that_does_not_fit_is_made_again(_app: Application) {
    let source = Source::default();
    cache::put("films", &"from `cache::put`", 10.minutes())
        .await
        .unwrap();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 1);
    let text = cached("films", ["films"], 10.minutes(), async || {
        Ok("text".to_owned())
    });
    assert_eq!(text.await.unwrap(), "text");
    source.read("films", &["films"]).await.unwrap();
    assert_eq!(source.read("films", &["films", "genres"]).await.unwrap(), 3);
}

#[laravel::test(app = app)]
async fn a_failure_is_not_kept(_app: Application) {
    let failing = cached("films", ["films"], 10.minutes(), async || {
        Err::<u32, _>(laravel::abort(503))
    });
    assert!(failing.await.is_err());
    // Nor its tags: visitors could fill the cache by asking for what does not exist.
    for kind in ["updated", "revalidated"] {
        assert!(!cache::has(&format!("inertia-rsc:tag:films:{kind}"))
            .await
            .unwrap());
    }
    assert_eq!(
        Source::default().read("films", &["films"]).await.unwrap(),
        1
    );
}

#[laravel::test(app = app)]
async fn forget_removes_one_key(_app: Application) {
    let source = Source::default();
    source.read("films", &["films"]).await.unwrap();
    cache::forget("films").await.unwrap();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 2);
}

/// The new data that is being made in the background is old by the time it is stored.
#[laravel::test(app = app)]
async fn an_update_during_a_revalidation_is_not_lost(_app: Application) {
    let made = Arc::new(AtomicU32::new(0));
    let read = || {
        let made = made.clone();
        cached("films", ["films"], 10.minutes(), async move || {
            let this = made.fetch_add(1, Ordering::SeqCst) + 1;
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            Ok(this)
        })
    };
    read().await.unwrap();
    revalidate_tag("films").await.unwrap();
    assert_eq!(read().await.unwrap(), 1);
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    update_tag("films").await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    assert_eq!(read().await.unwrap(), 3);
}

/// A database has no room for long keys, and the names for tags and locks are longer.
#[laravel::test(app = app)]
async fn long_names_get_short_keys(_app: Application) {
    let (tag, other) = ("é".repeat(200), "è".repeat(200));
    let source = Source::default();
    source.read("one", &[&tag]).await.unwrap();
    source.read("two", &[&other]).await.unwrap();
    assert!(!cache::has(&format!("inertia-rsc:tag:{tag}:updated"))
        .await
        .unwrap());
    update_tag(&tag).await.unwrap();
    assert_eq!(source.read("one", &[&tag]).await.unwrap(), 3);
    assert_eq!(source.read("two", &[&other]).await.unwrap(), 2);
}

fn app_without_cache() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("CACHE_STORE", "discard")])
        .create()
}

#[laravel::test(app = app_without_cache)]
async fn a_store_that_keeps_nothing_works(_app: Application) {
    let source = Source::default();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 1);
    update_tag("films").await.unwrap();
    assert_eq!(source.read("films", &["films"]).await.unwrap(), 2);
}
