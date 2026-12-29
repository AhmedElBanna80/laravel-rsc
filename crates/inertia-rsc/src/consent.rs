//! What the visitor has agreed to, as `setConsent` from `inertia-rsc/third-parties` stores it.

use std::collections::BTreeMap;
use std::convert::Infallible;

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::header::{HeaderMap, COOKIE};
use laravel::axum::http::request::Parts;

/// The same name is in third-parties.tsx.
const NAME: &str = "rsc_consent";

/// The visitor's answers, by purpose. In a component, inside `<Suspense>` on a stored page:
///
/// ```ignore
/// pub async fn analytics() -> laravel::Result<Node> {
///     let consent: Consent = connection().await.extract().await?;
///     Ok(<Analytics answer={consent.answer("analytics")} />)
/// }
/// ```
///
/// A handler takes it as an argument, and an action with `cx.extract::<Consent>()`.
///
/// It comes from a cookie that the visitor can change, so it says nothing about who that is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Consent(BTreeMap<String, bool>);

impl Consent {
    /// The answer for a purpose such as `analytics`. `None` when there is none yet.
    #[must_use]
    pub fn answer(&self, purpose: &str) -> Option<bool> {
        self.0.get(purpose).copied()
    }

    /// Has the visitor agreed to it?
    #[must_use]
    pub fn allows(&self, purpose: &str) -> bool {
        self.answer(purpose) == Some(true)
    }

    /// Read before Laravel's `EncryptCookies`, which drops what it did not write.
    pub(crate) fn read(headers: &HeaderMap) -> Option<Self> {
        let mut cookies = headers
            .get_all(COOKIE)
            .iter()
            // One by one: that of someone else may not be ASCII.
            .flat_map(|cookies| cookies.as_bytes().split(|&byte| byte == b';'))
            .filter_map(|cookie| std::str::from_utf8(cookie).ok()?.trim().split_once('='));
        let (_, answers) = cookies.find(|(name, _)| *name == NAME)?;
        let answers: Vec<(String, String)> = serde_urlencoded::from_str(answers).ok()?;
        let answers = answers.into_iter().filter_map(|(purpose, answer)| {
            let answer = match answer.as_str() {
                "1" => true,
                "0" => false,
                _ => return None,
            };
            Some((purpose, answer))
        });
        Some(Self(answers.collect()))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Consent {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.extensions.get().cloned().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel::axum::http::HeaderValue;

    fn read(cookies: &[&'static str]) -> Option<Consent> {
        let mut headers = HeaderMap::new();
        for cookie in cookies {
            headers.append(COOKIE, HeaderValue::from_bytes(cookie.as_bytes()).unwrap());
        }
        Consent::read(&headers)
    }

    #[test]
    fn the_answers_in_the_cookie() {
        let consent = read(&[
            "a=b",
            "theme=dark; rsc_consent=analytics=1&media=0&my+own%3B=1&odd=yes; x=y",
        ])
        .unwrap();
        assert!(consent.allows("analytics") && consent.allows("my own;"));
        assert_eq!(consent.answer("media"), Some(false));
        assert_eq!(consent.answer("odd"), None);
        assert_eq!(consent.answer("other"), None);
        assert!(read(&["city=Zürich; rsc_consent=analytics=1"])
            .unwrap()
            .allows("analytics"));
        assert_eq!(read(&["my_rsc_consent=analytics=1"]), None);
        assert_eq!(read(&[]), None);
        assert_eq!(read(&["rsc_consent="]), Some(Consent::default()));
    }
}
