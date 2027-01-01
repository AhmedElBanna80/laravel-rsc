//! While you develop, a text in an `.rsx` file is on the page before the app is built again: Vite writes the new ones into a
//! file, see quick-texts.ts. In a release build the texts are in the program, and no file is read.
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime};

use crate::rust_rsc::{known, text, Node};

/// Vite sets it for the app that it starts.
static FILE: LazyLock<Option<String>> = LazyLock::new(|| {
    let file = std::env::var("INERTIA_RSC_TEXTS").ok();
    file.filter(|_| cfg!(debug_assertions))
});

/// A page can have thousands of texts. Vite waits longer than this before it tells the browser.
const LOOK_AGAIN: Duration = Duration::from_millis(10);

#[derive(Default)]
struct Texts {
    looked: Option<Instant>,
    written: Option<SystemTime>,
    /// By module and number.
    new: HashMap<String, HashMap<usize, String>>,
    version: u64,
}
static TEXTS: LazyLock<RwLock<Texts>> = LazyLock::new(RwLock::default);

fn with<T>(file: &str, read: impl FnOnce(&Texts) -> T) -> T {
    let texts = TEXTS.read().unwrap_or_else(PoisonError::into_inner);
    if texts.looked.is_some_and(|at| at.elapsed() < LOOK_AGAIN) {
        return read(&texts);
    }
    drop(texts);
    let mut texts = TEXTS.write().unwrap_or_else(PoisonError::into_inner);
    texts.looked = Some(Instant::now());
    let written = std::fs::metadata(file).and_then(|file| file.modified());
    if written.as_ref().ok() != texts.written.as_ref() {
        let content = std::fs::read_to_string(file).unwrap_or_default();
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        texts.version = hasher.finish();
        texts.new = serde_json::from_str(&content).unwrap_or_default();
        texts.written = written.ok();
    }
    read(&texts)
}

/// `module`: also what its code was without the texts, so that the numbers mean the same.
#[must_use]
pub fn quick(module: &str, number: usize, value: &'static str) -> Cow<'static, str> {
    let new = FILE.as_ref().and_then(|file| {
        with(file, |texts| {
            texts
                .new
                .get(module)
                .and_then(|new| new.get(&number))
                .cloned()
        })
    });
    new.map_or(Cow::Borrowed(value), Cow::Owned)
}

#[must_use]
pub fn quick_text(module: &str, number: usize, value: &'static str) -> Node {
    match quick(module, number, value) {
        Cow::Borrowed(value) => known::text(value),
        Cow::Owned(value) => text(value),
    }
}

/// Another one when texts have changed. What is cached has the old ones.
pub(crate) fn version() -> u64 {
    let file = FILE.as_ref();
    file.map_or(0, |file| with(file, |texts| texts.version))
}
