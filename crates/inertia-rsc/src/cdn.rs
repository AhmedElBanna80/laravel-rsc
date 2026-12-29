//! What a CDN has to know about the pages that it keeps: `on_expire`.
use std::fmt::Write;
use std::future::Future;
use std::sync::{Arc, PoisonError, RwLock};

use futures_util::future::{BoxFuture, FutureExt};
use laravel::Result;

type Hook = Arc<dyn Fn(Vec<String>) -> BoxFuture<'static, Result<()>> + Send + Sync>;
static CDN: RwLock<Option<(&'static str, Hook)>> = RwLock::new(None);

/// Tell a CDN what has changed, so that it drops the pages of `#[stored_page(cdn)]` that show it:
///
/// ```ignore
/// .booted(async |_| {
///     inertia_rsc::on_expire("Cache-Tag", |tags| async move {
///         let body = json!({ "tags": tags });
///         http::client::post(PURGE).bearer(TOKEN).json(body).await?.error_for_status()?;
///         Ok(())
///     });
///     Ok(())
/// })
/// ```
///
/// `header` is where the CDN looks for the tags of a page: `Cache-Tag`, or `Surrogate-Key`, in which a
/// space separates them. Each page that a CDN may keep has it from then on, with the tags of all that is
/// in the page and of its address.
///
/// `tell` runs in [`update_tag`](crate::update_tag), [`revalidate_tag`](crate::revalidate_tag) and
/// [`revalidate_path`](crate::revalidate_path), once the data has expired here. The tags are written as in the
/// header: what a header cannot have, such as a space, as `%20`. An error is reported, and the action goes on. They
/// wait for `tell`, so that a command does not end before the CDN knows.
///
/// A page that was on its way to the CDN at that very moment can still be the old one. A short
/// [`cache_life`](crate::cache_life) limits how long.
pub fn on_expire<F>(header: &'static str, tell: impl Fn(Vec<String>) -> F + Send + Sync + 'static)
where
    F: Future<Output = Result<()>> + Send + 'static,
{
    let hook: Hook = Arc::new(move |tags| tell(tags).boxed());
    *CDN.write().unwrap_or_else(PoisonError::into_inner) = Some((header, hook));
}

/// This data has expired here.
pub(crate) async fn expired(tag: &str) {
    // Not under the lock: it is the app's code.
    let cdn = CDN.read().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some((_, tell)) = cdn {
        if let Err(error) = tell(vec![written(tag)]).await {
            laravel::report(error.context("the CDN was not told what has expired"));
        }
    }
}

/// The header that names what a page is made of.
pub(crate) fn header(tags: &[String]) -> Option<(&'static str, String)> {
    let cdn = CDN.read().unwrap_or_else(PoisonError::into_inner);
    let (name, _) = cdn.as_ref()?;
    let between = if name.eq_ignore_ascii_case("surrogate-key") {
        " "
    } else {
        ","
    };
    let tags: Vec<_> = tags.iter().map(|tag| written(tag)).collect();
    Some((name, tags.join(between)))
}

fn written(tag: &str) -> String {
    let mut out = String::with_capacity(tag.len());
    for byte in tag.bytes() {
        if byte.is_ascii_graphic() && !b",%\"".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}
