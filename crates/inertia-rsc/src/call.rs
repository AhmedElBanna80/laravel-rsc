//! A call to an action on its way in. The browser posts it to the address of the
//! page it is on, as in Next.js, with the action's id in the query:
//!
//! - A script sends the arguments as JSON. It gets one answer with the result, the
//!   page as it now is, and the slow parts of that page.
//! - A form without a script sends its fields. It is sent back to the page.
//!
//! The page's route only answers `GET`, so before routing the call becomes one,
//! and [`RscMiddleware`](crate::RscMiddleware) runs the action in front of the page.

use std::sync::{Arc, Mutex, PoisonError};

use futures_util::{future, stream, StreamExt};
use laravel::axum::body::{Body, Bytes};
use laravel::axum::extract::OriginalUri;
use laravel::axum::http::header::{self, HeaderMap, HeaderValue};
use laravel::axum::http::{self, request::Parts, Method, Uri};
use laravel::http::middleware::PreventRequestForgery;
use laravel::http::{Middleware, Next, Request, Response};
use serde_json::Value as Json;
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::actions::{refused, Form};
use crate::consent::Consent;
use crate::files::decoded;

/// In the query of the address: the id of the action, and the number of the field
/// with its bound arguments. That field has a number because a form can have a
/// button with an action of its own.
pub(crate) const ACTION: &str = "_rsc_action";
const ARGS: &str = "_rsc_args";
/// Fields that are not the visitor's start with `$`, also React's own.
pub(crate) const ARGS_FIELD: &str = "$args";

/// In the query of a visit, when the app has pages that a CDN may keep: many of those ignore
/// `Vary`, so the page as JSON needs another address than its document. See cdn.ts.
const VISIT: &str = "_rsc";

/// What a visit had there: Inertia's version, or something else when it is not for everyone.
#[derive(Debug, Clone)]
pub(crate) struct VisitAddress(pub(crate) String);

/// A call that is recognized before routing.
#[derive(Debug)]
pub(crate) struct Call {
    pub(crate) id: String,
    /// Made by a script, which reads the answer.
    pub(crate) from_script: bool,
    args_field: String,
    /// The body of a form, once more. Laravel keeps only the last of the fields
    /// that share a name.
    copy: Mutex<Option<UnboundedReceiver<Bytes>>>,
}

/// Global middleware. A call becomes a `GET` of the page, with a [`Call`].
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct FindCalls;

impl Middleware for FindCalls {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        if let Some(consent) = Consent::read(request.headers()) {
            request.extensions_mut().insert(consent);
        }
        let named = |request: &Request| request.uri().query().is_some_and(|q| q.contains(ACTION));
        if *request.method() != Method::POST || !named(&request) {
            return Ok(next.run(without_visit_address(request)).await);
        }
        let mut request = request.into_http();
        if let Some((uri, id, number)) = split(request.uri()) {
            // Set before the global middleware; Inertia and Laravel prefer it.
            if let Some(original) = request.extensions_mut().get_mut::<OriginalUri>() {
                original.0 = uri.clone();
            }
            *request.uri_mut() = uri;
            *request.method_mut() = Method::GET;
            let mut copy = None;
            if is_form(request.headers()) {
                let (send, receive) = mpsc::unbounded_channel();
                let body = std::mem::take(request.body_mut()).into_data_stream();
                *request.body_mut() = Body::from_stream(body.inspect(move |chunk| {
                    if let Ok(chunk) = chunk {
                        let _ = send.send(chunk.clone());
                    }
                }));
                copy = Some(receive);
            }
            let from_script = request.headers().contains_key("x-rsc-action");
            request.extensions_mut().insert(Arc::new(Call {
                id,
                from_script,
                args_field: number.map_or(ARGS_FIELD.into(), |n| format!("{ARGS_FIELD}:{n}")),
                copy: Mutex::new(copy),
            }));
        }
        Ok(next.run(Request::from_http(request)).await)
    }
}

/// The app must not see it, or it would be in the links of a paginator.
fn without_visit_address(request: Request) -> Request {
    let Some((uri, address)) = visit_address(request.uri()) else {
        return request;
    };
    let mut request = request.into_http();
    if let Some(original) = request.extensions_mut().get_mut::<OriginalUri>() {
        original.0 = uri.clone();
    }
    *request.uri_mut() = uri;
    request.extensions_mut().insert(VisitAddress(address));
    Request::from_http(request)
}

fn visit_address(uri: &Uri) -> Option<(Uri, String)> {
    let (mut own, mut address) = (Vec::new(), None);
    for pair in uri.query()?.split('&') {
        match pair.split_once('=') {
            Some((VISIT, value)) => address = Some(decoded(value)?),
            _ => own.push(pair),
        }
    }
    Some((with_query(uri, &own)?, address?))
}

fn with_query(uri: &Uri, own: &[&str]) -> Option<Uri> {
    let address = match own {
        [] => uri.path().to_owned(),
        own => format!("{}?{}", uri.path(), own.join("&")),
    };
    let mut parts = uri.clone().into_parts();
    parts.path_and_query = Some(address.parse().ok()?);
    Uri::from_parts(parts).ok()
}

/// The page's own address, the action's id, and the number of its arguments.
fn split(uri: &Uri) -> Option<(Uri, String, Option<String>)> {
    let (mut id, mut number) = (None, None);
    let mut own = Vec::new();
    for pair in uri.query()?.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let found = match name {
            ACTION => &mut id,
            ARGS => &mut number,
            _ => {
                own.push(pair);
                continue;
            }
        };
        let decoded: Vec<(String, String)> =
            serde_urlencoded::from_str(&format!("v={value}")).ok()?;
        *found = Some(decoded.into_iter().next()?.1);
    }
    Some((with_query(uri, &own)?, id?, number))
}

fn is_form(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"multipart/form-data"))
}

/// Is this request a call to an action? For middleware, which otherwise sees a
/// `GET` of the page that the action was called on.
pub fn is_action(request: &Request) -> bool {
    request.extension::<Arc<Call>>().is_some()
}

/// `web` middleware, after the session has started. Laravel does not check where a
/// `GET` comes from, and a call is one only for the router.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct CheckCalls(pub PreventRequestForgery);

impl Middleware for CheckCalls {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if !is_action(&request) {
            return Ok(next.run(request).await);
        }
        let mut request = request.into_http();
        *request.method_mut() = Method::POST;
        self.0.handle(Request::from_http(request), next).await
    }
}

impl Call {
    /// The arguments, and the form that one of them may stand for.
    pub(crate) async fn read(
        &self,
        mut request: Request,
    ) -> laravel::Result<(Vec<Json>, Option<Arc<Form>>)> {
        if !is_form(request.headers()) {
            request.load_input().await?;
            let body = request.content().map_or(&[][..], |body| body);
            let args = serde_json::from_slice(body).map_err(|_| malformed())?;
            return Ok((args, None));
        }
        let copy = self
            .copy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let boundary = request
            .header(header::CONTENT_TYPE)
            .and_then(|kind| multer::parse_boundary(kind).ok());
        let (Some(copy), Some(boundary)) = (copy, boundary) else {
            return Err(malformed());
        };
        request.transform_input(|input| input.retain(|name, _| !name.starts_with('$')));
        // At the same time: Laravel writes files to disk and enforces its limits,
        // while the texts are read from the copy.
        let (loaded, texts) = future::join(request.load_input(), texts(copy, boundary)).await;
        loaded?;
        let mut texts = texts.map_err(|_| malformed())?;
        let args = texts.iter().find(|(name, _)| *name == self.args_field);
        let mut args: Vec<Json> = match args {
            Some((_, args)) => serde_json::from_str(args).map_err(|_| malformed())?,
            None => Vec::new(),
        };
        if !self.from_script {
            args.push(serde_json::json!({ (Form::MARK): 0 }));
        }
        texts.retain(|(name, _)| !name.starts_with('$'));
        Ok((args, Some(Arc::new(Form::new(texts, request)))))
    }

    /// Where a form without a script goes when the action is done. Its address has
    /// no room for the query of the page, but the browser tells which page it was.
    pub(crate) fn page(parts: &Parts) -> String {
        let own = parts.uri.path_and_query().map_or("/", |own| own.as_str());
        let from = parts
            .headers
            .get(header::REFERER)
            .and_then(|from| from.to_str().ok()?.parse::<Uri>().ok())
            .filter(|from| from.path() == parts.uri.path())
            .and_then(|from| Some(from.path_and_query()?.as_str().to_owned()));
        from.unwrap_or_else(|| own.to_owned())
    }
}

/// The request for the page, as Inertia's script would make it.
pub(crate) fn visit(mut parts: Parts) -> http::Request<Body> {
    parts.method = Method::GET;
    parts.extensions.remove::<Arc<Call>>();
    for name in ["content-type", "content-length", "x-rsc-action"] {
        parts.headers.remove(name);
    }
    parts
        .headers
        .insert("x-inertia", HeaderValue::from_static("true"));
    parts.headers.insert(
        header::ACCEPT,
        HeaderValue::from_static("text/html, application/xhtml+xml"),
    );
    http::Request::from_parts(parts, Body::empty())
}

fn malformed() -> laravel::Error {
    refused("This is not a call to an action.")
}

/// The text fields of a form, all of them, in order.
async fn texts(
    copy: UnboundedReceiver<Bytes>,
    boundary: String,
) -> multer::Result<Vec<(String, String)>> {
    let chunks = stream::unfold(copy, |mut copy| async {
        let chunk = copy.recv().await?;
        Some((Ok::<_, std::convert::Infallible>(chunk), copy))
    });
    let mut form = multer::Multipart::new(chunks, boundary);
    let mut texts = Vec::new();
    while let Some(field) = form.next_field().await? {
        if let (None, Some(name)) = (field.file_name(), field.name()) {
            let name = name.to_owned();
            texts.push((name, field.text().await?));
        }
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_the_page_is_kept_letter_for_letter() {
        let split = |uri: &str| {
            let (uri, id, number) = split(&uri.parse().unwrap())?;
            Some((uri.to_string(), id, number))
        };
        assert_eq!(
            split("/a?q=x%20y&_rsc_action=app%3A%3Alike&b&_rsc_args=2"),
            Some(("/a?q=x%20y&b".into(), "app::like".into(), Some("2".into())))
        );
        assert_eq!(
            split("/a?_rsc_action=app::like"),
            Some(("/a".into(), "app::like".into(), None))
        );
        assert_eq!(split("/a?q=_rsc_action"), None);
        assert_eq!(split("/a"), None);
    }
}
