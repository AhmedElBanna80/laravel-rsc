//! Draft mode, as in Next.js: an editor sees the site without anything stored.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use laravel::axum::http::header::{HeaderMap, HeaderValue, COOKIE, SET_COOKIE};
use laravel::http::Response;
use laravel::Result;

const NAME: &str = "rsc_draft";
/// What the cookie holds, encrypted with the key of the app, and then the second when it ends.
const VALUE: &str = "inertia-rsc:draft:";
/// A cookie that someone has copied does not work for ever.
const LASTS: i64 = 24 * 60 * 60;

/// Draft mode of this visitor, like Next.js's `draftMode()`. While it is on, stored pages are
/// made anew, and [`use_cache`](crate::use_cache) functions and [`cached`](crate::cached) read
/// again, and none of it is kept.
///
/// Anyone who calls the route that turns it on gets drafts, so check there who it is:
///
/// ```ignore
/// async fn preview(Params(slug): Params<String>, user: Auth<User>) -> laravel::Result<Redirect> {
///     user.can_edit()?;
///     draft_mode().await.enable();
///     Ok(Redirect::to(format!("/posts/{slug}")))
/// }
/// ```
///
/// Your own queries decide what a draft is: `if draft_mode().await.is_enabled() { … }`.
pub async fn draft_mode() -> DraftMode {
    laravel::once(|| async { DraftMode::default() }).await
}

pub(crate) async fn is_on() -> bool {
    draft_mode().await.is_enabled()
}

/// From [`draft_mode`].
#[derive(Debug, Clone, Default)]
pub struct DraftMode(Arc<State>);

#[derive(Debug, Default)]
struct State {
    on: AtomicBool,
    /// It was turned on or off in this request.
    changed: Mutex<Option<bool>>,
}

impl DraftMode {
    /// Is it on for this visitor?
    pub fn is_enabled(&self) -> bool {
        self.0.on.load(Ordering::Relaxed)
    }

    /// Turn it on, until the visitor closes the browser, and for a day at most. It works in a handler of the `web`
    /// routes and in an action, but not in a component, which may run after the headers were sent.
    pub fn enable(&self) {
        self.change(true);
    }

    /// Turn it off. See [`enable`](Self::enable) for where that works.
    pub fn disable(&self) {
        self.change(false);
    }

    fn change(&self, on: bool) {
        self.0.on.store(on, Ordering::Relaxed);
        *self
            .0
            .changed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(on);
    }

    /// From the cookie of the visitor.
    pub(crate) fn read(&self, headers: &HeaderMap) {
        let cookies = headers.get_all(COOKIE).iter();
        let mut cookies = cookies
            .filter_map(|cookies| cookies.to_str().ok())
            .flat_map(|cookies| cookies.split(';'))
            .filter_map(|cookie| cookie.trim().split_once('='));
        let on = cookies.any(|(name, value)| {
            // Some clients and proxies write base64 this way.
            let value = || {
                value
                    .replace("%3D", "=")
                    .replace("%2B", "+")
                    .replace("%2F", "/")
            };
            name == NAME
                && laravel::crypt::decrypt_string(&value()).is_ok_and(|text| is_valid(&text))
        });
        self.0.on.store(on, Ordering::Relaxed);
    }

    /// Tells the browser, if it has changed.
    pub(crate) fn write(&self, response: &mut Response, secure: bool) -> Result<()> {
        let changed = self
            .0
            .changed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let (value, ends) = match changed {
            Some(true) => {
                let ends = laravel::now().timestamp().as_second() + LASTS;
                (
                    laravel::crypt::encrypt_string(&format!("{VALUE}{ends}"))?,
                    "",
                )
            }
            Some(false) => (String::new(), "; Max-Age=0"),
            None => return Ok(()),
        };
        let secure = if secure { "; Secure" } else { "" };
        let cookie = format!("{NAME}={value}; Path=/; HttpOnly; SameSite=Lax{secure}{ends}");
        let headers = response.headers_mut();
        headers.append(SET_COOKIE, HeaderValue::from_str(&cookie)?);
        Ok(())
    }
}

fn is_valid(text: &str) -> bool {
    let ends = text.strip_prefix(VALUE).and_then(|ends| ends.parse().ok());
    ends.is_some_and(|ends: i64| laravel::now().timestamp().as_second() < ends)
}
