//! The photos, in memory: the checks change them.
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Clone)]
pub struct Photo {
    pub id: u32,
    pub file: &'static str,
    pub title: String,
    pub likes: u32,
}

/// What visitors have written, in memory.
pub static STORIES: Mutex<Vec<String>> = Mutex::new(Vec::new());

static PHOTOS: LazyLock<Mutex<Vec<Photo>>> = LazyLock::new(|| {
    let titles = [
        ("dunes", "Dunes"),
        ("fjord", "Fjord"),
        ("meadow", "Meadow"),
        ("harbour", "Harbour"),
    ];
    let photo = |(at, (file, title)): (usize, (&'static str, &str))| Photo {
        id: at as u32 + 1,
        file,
        title: title.to_owned(),
        likes: 0,
    };
    Mutex::new(titles.into_iter().enumerate().map(photo).collect())
});

pub fn photos() -> MutexGuard<'static, Vec<Photo>> {
    PHOTOS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn photo(id: u32) -> laravel::Result<Photo> {
    let found = photos().iter().find(|photo| photo.id == id).cloned();
    found.ok_or_else(|| laravel::abort(404))
}
