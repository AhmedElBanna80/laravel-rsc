//! `#[once_per_request]`: React's `cache`, as Next.js uses it.
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use inertia_rsc::{
    cache_life, cache_tag, once_per_request, revalidate_tag, update_tag, use_cache, CacheLife,
};
use laravel::testing::prelude::*;
use laravel::Result;

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("CACHE_STORE", "memory")])
        .create()
}

/// Tests run at the same time, so each has its own.
macro_rules! counter {
    ($name:ident) => {
        static $name: AtomicU32 = AtomicU32::new(0);
    };
}
fn next(counter: &AtomicU32) -> u32 {
    counter.fetch_add(1, Ordering::SeqCst) + 1
}
fn count(counter: &AtomicU32) -> u32 {
    counter.load(Ordering::SeqCst)
}

#[laravel::test(app = app)]
async fn calls_with_the_same_arguments_share_one_result(_app: Application) {
    counter!(MADE);
    #[once_per_request]
    async fn film(id: u32, language: String) -> Result<String> {
        next(&MADE);
        Ok(format!("{id} {language}"))
    }
    assert_eq!(film(1, "nl".into()).await.unwrap(), "1 nl");
    assert_eq!(film(1, "nl".into()).await.unwrap(), "1 nl");
    assert_eq!(count(&MADE), 1);
    assert_eq!(film(2, "nl".into()).await.unwrap(), "2 nl");
    assert_eq!(film(1, "en".into()).await.unwrap(), "1 en");
    assert_eq!(count(&MADE), 3);
}

#[laravel::test(app = app)]
async fn calls_at_the_same_time_share_the_work(_app: Application) {
    counter!(MADE);
    #[once_per_request]
    async fn slow() -> u32 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        next(&MADE)
    }
    // Slow parts run in a task of their own.
    let task = laravel::task::spawn(slow());
    assert_eq!(tokio::join!(slow(), slow()), (1, 1));
    assert_eq!(task.await.unwrap(), 1);
}

#[laravel::test(app = app)]
async fn one_that_stops_waiting_does_not_stop_the_others(_app: Application) {
    #[once_per_request]
    async fn slow() -> u32 {
        tokio::time::sleep(Duration::from_millis(30)).await;
        7
    }
    let gives_up = tokio::time::timeout(Duration::from_millis(5), slow());
    let (gave_up, value) = tokio::join!(gives_up, slow());
    assert!(gave_up.is_err());
    assert_eq!(value, 7);
}

#[laravel::test(app = app)]
async fn a_failure_is_shared_too(_app: Application) {
    counter!(MADE);
    #[once_per_request]
    async fn film() -> Result<u32> {
        next(&MADE);
        Err(laravel::abort(404))
    }
    assert_eq!(film().await.unwrap_err().status(), 404);
    assert_eq!(film().await.unwrap_err().status(), 404);
    assert_eq!(count(&MADE), 1);
}

#[laravel::test(app = app)]
async fn a_panic_reaches_every_caller_with_its_message(_app: Application) {
    #[once_per_request]
    async fn broken() -> u32 {
        tokio::task::yield_now().await;
        panic!("no database")
    }
    for _ in 0..2 {
        let failure = laravel::task::spawn(broken()).await.unwrap_err();
        let panic = failure.into_panic();
        assert_eq!(panic.downcast_ref::<String>().unwrap(), "no database");
    }
}

#[laravel::test(app = app)]
async fn functions_with_one_name_do_not_share(_app: Application) {
    #[once_per_request]
    async fn one() -> u32 {
        1
    }
    mod other {
        #[super::once_per_request]
        pub async fn one() -> u32 {
            2
        }
    }
    assert_eq!((one().await, other::one().await), (1, 2));
}

#[laravel::test(app = app)]
async fn another_request_starts_again(app: Application) {
    counter!(MADE);
    #[once_per_request]
    async fn number() -> u32 {
        next(&MADE)
    }
    assert_eq!((number().await, number().await), (1, 1));
    assert_eq!(app.scope(async || number().await).await, 2);
}

/// In Next.js too, `'use cache'` has a scope of its own for `cache`.
#[laravel::test(app = app)]
async fn a_cached_function_does_not_see_what_was_read_around_it(_app: Application) {
    counter!(READ);
    counter!(MADE);
    #[once_per_request]
    async fn read() -> u32 {
        next(&READ)
    }
    #[use_cache]
    async fn total() -> Result<u32> {
        next(&MADE);
        cache_tag("isolated");
        Ok(read().await * 10 + read().await)
    }
    assert_eq!(read().await, 1);
    assert_eq!(
        total().await.unwrap(),
        22,
        "old data would stay in the cache"
    );
    assert_eq!(read().await, 1);
}

/// A task of its own does not know which cached function it is for, but the call does.
#[laravel::test(app = app)]
async fn a_call_given_to_a_task_belongs_to_the_cached_function(_app: Application) {
    counter!(READ);
    #[once_per_request]
    async fn read() -> u32 {
        next(&READ)
    }
    #[use_cache]
    async fn total() -> Result<u32> {
        Ok(laravel::task::spawn(read()).await?)
    }
    assert_eq!(read().await, 1);
    assert_eq!(total().await.unwrap(), 2);
}

/// As with `updateTag`: whoever changes something sees the change.
#[laravel::test(app = app)]
async fn after_update_tag_it_reads_again(_app: Application) {
    counter!(READ);
    #[once_per_request]
    async fn read() -> u32 {
        next(&READ)
    }
    assert_eq!((read().await, read().await), (1, 1));
    update_tag("changed").await.unwrap();
    assert_eq!((read().await, read().await), (2, 2));
}

/// It is made again in the context of the request that found it old.
#[laravel::test(app = app)]
async fn what_is_made_again_in_the_background_reads_again(_app: Application) {
    counter!(READ);
    #[once_per_request]
    async fn read() -> u32 {
        next(&READ)
    }
    #[use_cache]
    async fn shown() -> Result<u32> {
        cache_tag("again");
        cache_life(CacheLife::DAYS);
        read().await;
        Ok(read().await)
    }
    assert_eq!(shown().await.unwrap(), 1);
    revalidate_tag("again").await.unwrap();
    assert_eq!(shown().await.unwrap(), 1);
    for _ in 0..200 {
        if shown().await.unwrap() == 2 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the background still has what the request had read");
}

/// The first caller is outside the component, so the component would not get the tag.
#[laravel::test(app = app)]
async fn tags_of_what_is_read_once_reach_the_cached_function(_app: Application) {
    counter!(MADE);
    #[use_cache]
    async fn films() -> Result<u32> {
        cache_tag("through");
        Ok(next(&MADE))
    }
    #[once_per_request]
    async fn films_once() -> Result<u32> {
        films().await
    }
    #[use_cache]
    async fn shown() -> Result<u32> {
        films_once().await?;
        films_once().await
    }
    films_once().await.unwrap();
    assert_eq!(shown().await.unwrap(), 1);
    update_tag("through").await.unwrap();
    assert_eq!(shown().await.unwrap(), 2);
}

/// Why this is not Laravel's own `once`. If this fails, Laravel has changed, and
/// `#[once_per_request]` may no longer be needed.
#[laravel::test(app = app)]
async fn laravels_once_would_keep_old_data_in_the_cache(_app: Application) {
    counter!(READ);
    async fn read() -> u32 {
        laravel::once(|| async { next(&READ) }).await
    }
    #[use_cache]
    async fn shown() -> Result<u32> {
        cache_tag("laravel");
        Ok(read().await)
    }
    assert_eq!(read().await, 1);
    update_tag("laravel").await.unwrap();
    assert_eq!(shown().await.unwrap(), 1);
}
