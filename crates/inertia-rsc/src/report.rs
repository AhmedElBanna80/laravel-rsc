//! What failed, and where, like Next.js's `onRequestError`.
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

type Hook = Arc<dyn Fn(&laravel::Error, &RequestError<'_>) + Send + Sync>;
static HOOKS: RwLock<Vec<Hook>> = RwLock::new(Vec::new());

/// Where in a request something failed. For [`on_request_error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequestError<'a> {
    /// The address: path and query.
    pub url: &'a str,
    /// The route as it is registered, such as `/photos/{photo}`.
    pub route: Option<&'a str>,
    pub kind: ErrorKind,
    /// The action that failed, such as `app::notes::remove`.
    pub action: Option<&'a str>,
    /// The id that the browser has as `error.digest`, and that is in Laravel's log.
    pub digest: Option<&'a str>,
}

/// What was being done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// Content, before anything was sent: the visitor gets Laravel's error page.
    Render,
    /// A slow part, after the page was sent: the visitor gets an error boundary.
    SlowPart,
    /// A page that would have been stored.
    StoredPage,
    Action,
    /// Inertia's Node process does not answer: pages have no HTML until their scripts have run. Once
    /// each time it goes, with the page that noticed it.
    FirstHtml,
}

/// Call this for each error in a server component or an action that is not an expected
/// outcome, such as a 404 or a redirect. For a service that collects errors, with what
/// Laravel's own log does not say: the action, the route, and whether the page was already
/// sent. Laravel logs the errors as well.
///
/// ```ignore
/// .booted(async |_| {
///     inertia_rsc::on_request_error(|error, at| tracker::send(error, at.route, at.digest));
///     Ok(())
/// })
/// ```
///
/// `booted` is also the place for what Next.js does in `register`. The hook runs while the
/// visitor waits, so do slow work in a task.
pub fn on_request_error(hook: impl Fn(&laravel::Error, &RequestError<'_>) + Send + Sync + 'static) {
    let mut hooks = HOOKS.write().unwrap_or_else(PoisonError::into_inner);
    hooks.push(Arc::new(hook));
}

pub(crate) fn tell(error: &laravel::Error, at: &RequestError<'_>) {
    if !error.status().is_server_error() {
        return;
    }
    // Not under the lock: it is the app's code.
    let hooks = HOOKS.read().unwrap_or_else(PoisonError::into_inner).clone();
    hooks.iter().for_each(|hook| hook(error, at));
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Render => "render",
            Self::SlowPart => "slow part",
            Self::StoredPage => "stored page",
            Self::Action => "action",
            Self::FirstHtml => "first html",
        })
    }
}
