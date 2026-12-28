//! What `#[once_per_request]` turns a function into.
//!
//! Laravel's own `once` keeps a value for the whole request. That includes the page that is
//! made again after an action, and cached content that is made again in the background,
//! and both would then get what was read before a change. So the values are kept here, in a
//! [`Store`] for each part: one for the request, which is emptied after an action, and
//! one for each cached function that is being made.
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::future::Future;
use std::panic::{resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::future::{BoxFuture, Shared};
use futures_util::FutureExt;
use serde::Serialize;

use crate::cache;
use crate::key::key_of;

type Kept = Arc<dyn Any + Send + Sync>;
/// `Err` is the message of a panic.
type Work = Shared<BoxFuture<'static, Result<Kept, String>>>;

#[derive(Clone, Default)]
pub(crate) struct Store(Arc<Mutex<HashMap<(TypeId, String), Work>>>);

impl Store {
    /// The one of the request. Laravel's context also reaches the tasks that slow parts run in.
    async fn of_the_request() -> Self {
        laravel::once(|| async { Self::default() }).await
    }

    fn clear(&self) {
        let work = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        drop(work); // Outside the lock: it is the app's code.
    }
}

/// Something has changed, or an action has run, so what was read before may be old.
pub(crate) async fn forget() {
    match cache::store() {
        Some(store) => store.clear(),
        None => Store::of_the_request().await.clear(),
    }
}

/// One call of the function.
#[doc(hidden)]
#[allow(missing_debug_implementations)]
pub struct OnceCall {
    arguments: Vec<String>,
    /// Of the cached function that makes the call. Found at the call, because the future may
    /// be given to a task of its own, which does not know that function.
    store: Option<Store>,
}

impl OnceCall {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            arguments: Vec::new(),
            store: cache::store(),
        }
    }

    /// # Panics
    ///
    /// Panics when the argument cannot be serialized.
    #[must_use]
    pub fn argument(mut self, value: &impl Serialize) -> Self {
        match key_of(value) {
            Ok(key) => self.arguments.push(key),
            Err(error) => panic!("{error}"),
        }
        self
    }

    /// `_function` tells functions apart, also those with the same name.
    pub async fn run<Function, F, Fut, T>(self, _function: Function, make: F) -> T
    where
        Function: 'static,
        F: FnOnce() -> Fut,
        Fut: Future<Output = T> + Send + 'static,
        T: Clone + Send + Sync + 'static,
    {
        let key = (TypeId::of::<Function>(), self.arguments.join(","));
        let store = match self.store {
            Some(store) => store,
            None => Store::of_the_request().await,
        };
        let work = {
            let mut works = store.0.lock().unwrap_or_else(PoisonError::into_inner);
            // Calling an `async fn` does not run any of it yet.
            let start = || {
                let work = AssertUnwindSafe(make()).catch_unwind();
                work.map(|made| match made {
                    Ok(value) => Ok(Arc::new(value) as Kept),
                    Err(panic) => Err(message(&*panic)),
                })
                .boxed()
                .shared()
            };
            works.entry(key).or_insert_with(start).clone()
        };
        match work.await {
            Ok(value) => value
                .downcast_ref::<T>()
                .expect("a function always returns the same type")
                .clone(),
            Err(message) => resume_unwind(Box::new(message)),
        }
    }
}

fn message(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<&str>().map(ToString::to_string);
    text.or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a `#[once_per_request]` function panicked".to_owned())
}
