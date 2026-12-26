//! Rust functions that the browser can call, like Next.js's server actions.

use std::fmt;
use std::sync::{Arc, LazyLock};

use futures_util::future::{BoxFuture, FutureExt};
use laravel::axum::body::Body;
use laravel::axum::extract::{FromRequest, FromRequestParts, Json as JsonBody};
use laravel::axum::http::{self, header, request::Parts, HeaderValue};
use laravel::http::{Request, Response};
use laravel::routing::Router;
use laravel::validation::{ValidatesRequest, ValidationError};
use rust_rsc::Value;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

/// Declare which functions of this module the browser can call.
///
/// ```ignore
/// inertia_rsc::actions!(remove_note);
///
/// async fn remove_note(cx: ActionContext, id: u32) -> laravel::Result<()> { ... }
/// ```
///
/// This makes a module `action`. In an `.rsx` file, `action::remove_note` is the
/// function's [`Action`]; `action::ALL` is what [`route_actions`] needs.
///
/// The function's arguments, after the context, are what the browser sends. It
/// returns a `laravel::Result` of anything `serde` can write.
///
/// **Anyone can call it, with any arguments**, also when no page shows it. It
/// must check itself what the visitor may do, and validate what it gets.
#[macro_export]
macro_rules! actions {
    ($($name:ident),+ $(,)?) => {
        /// The functions of this module that the browser can call.
        #[allow(non_upper_case_globals)]
        pub mod action {
            $(pub const $name: $crate::Action = $crate::Action::new(module_path!(), stringify!($name));)+
            pub const ALL: &[$crate::Registered] = &[
                $($crate::Registered::new($name, |cx, args| $crate::run_action(super::$name, cx, args)),)+
            ];
        }
    };
}

/// A function that the browser can call, as a value for a prop:
/// `<form action={action::remove_note.bind(note.id)}>`.
#[derive(Debug, Clone)]
pub struct Action {
    module: &'static str,
    name: &'static str,
    bound: Vec<Json>,
}

impl Action {
    #[doc(hidden)]
    pub const fn new(module: &'static str, name: &'static str) -> Self {
        Self {
            module,
            name,
            bound: Vec::new(),
        }
    }

    /// Fix the next argument, like `fn.bind(null, value)` in JavaScript. The
    /// visitor can see the value and change it.
    ///
    /// # Panics
    ///
    /// Panics when the value cannot be written as JSON.
    #[must_use]
    pub fn bind(mut self, value: impl Serialize) -> Self {
        self.bound
            .push(serde_json::to_value(value).expect("a bound argument can be written as JSON"));
        self
    }

    /// `crate::module::function`: the module without the `action` in it.
    fn id(&self) -> String {
        let module = self.module.strip_suffix("::action").unwrap_or(self.module);
        format!("{module}::{}", self.name)
    }
}

/// Marks a string as an [`Action`] on its way through rust-rsc, which cannot
/// write one. It is never sent to a browser, so text cannot imitate it.
static MARK: LazyLock<String> =
    LazyLock::new(|| format!("rsc-action-{}:", laravel::str::random(32)));

impl From<Action> for Value {
    fn from(action: Action) -> Value {
        let bound: Vec<_> = action.bound.iter().map(escaped).collect();
        let row = json!({ "id": action.id(), "bound": bound });
        Value::from(format!("{}{row}", *MARK))
    }
}

/// In React's format, a string that starts with `$` is a reference.
fn escaped(value: &Json) -> Json {
    match value {
        Json::String(text) if text.starts_with('$') => Json::String(format!("${text}")),
        Json::Array(items) => items.iter().map(escaped).collect(),
        Json::Object(fields) => Json::Object(
            fields
                .iter()
                .map(|(name, value)| (name.clone(), escaped(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Write each marked string in `rows` as React's reference to a function, with
/// the rows they refer to first. `next` numbers those rows.
pub(crate) fn link(rows: String, next: &mut u32) -> String {
    let start = format!("\"{}", *MARK);
    if !rows.contains(&start) {
        return rows;
    }
    let (mut functions, mut out, mut rest) = (String::new(), String::new(), rows.as_str());
    while let Some(at) = rest.find(&start) {
        out.push_str(&rest[..at]);
        let mut literal = serde_json::Deserializer::from_str(&rest[at..]).into_iter::<String>();
        let text = literal
            .next()
            .and_then(Result::ok)
            .expect("rust-rsc writes strings as JSON");
        functions.push_str(&format!("{next:x}:{}\n", &text[MARK.len()..]));
        out.push_str(&format!("\"$h{next:x}\""));
        *next += 1;
        rest = &rest[at + literal.byte_offset()..];
    }
    functions + &out + rest
}

/// The request in which an action was called.
#[derive(Debug, Clone)]
pub struct ActionContext {
    parts: Parts,
}

impl ActionContext {
    /// Anything a Laravel handler can take as an argument, other than the body:
    /// `cx.extract::<Authenticated<User>>().await?` or
    /// `cx.extract::<Session>().await?`.
    ///
    /// # Errors
    ///
    /// Fails where the handler would not have been called, for example for a
    /// guest. Pass the error on with `?`.
    pub async fn extract<T>(&self) -> laravel::Result<T>
    where
        T: FromRequestParts<()>,
        T::Rejection: Into<laravel::Error>,
    {
        let mut parts = self.parts.clone();
        T::from_request_parts(&mut parts, &())
            .await
            .map_err(Into::into)
    }
}

/// The fields of a submitted form.
#[derive(Debug, Clone, Deserialize)]
pub struct FormData {
    #[serde(rename = "$form")]
    fields: Vec<(String, String)>,
}

impl FormData {
    /// The first value of a field.
    pub fn get(&self, name: &str) -> Option<&str> {
        let field = self.fields.iter().find(|(field, _)| field == name);
        field.map(|(_, value)| value.as_str())
    }

    /// Read the form into a type with Laravel's validation rules, as
    /// `Request::validate` does.
    ///
    /// # Errors
    ///
    /// [`ValidationError::Invalid`] has the messages for each field. Return them
    /// to the form, or pass the error on with `?`: the call then fails in the
    /// browser, with the messages in the error's `errors`.
    pub async fn validate<T>(&self, cx: &ActionContext) -> Result<T, ValidationError>
    where
        T: DeserializeOwned + ValidatesRequest + Send,
    {
        let body = serde_urlencoded::to_string(&self.fields)
            .map_err(|error| ValidationError::Failed(error.into()))?;
        let mut parts = cx.parts.clone();
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
        let request = http::Request::from_parts(parts, Body::from(body));
        let request = Request::from_request(request, &())
            .await
            .map_err(|_| ValidationError::Failed(refused("the form cannot be read")))?;
        request.validate().await
    }
}

/// Send the visitor to another page: `return Err(redirect("/"))`.
///
/// To stay on the page, return a value instead: the page is refreshed anyway.
pub fn redirect(url: impl Into<String>) -> laravel::Error {
    RedirectTo(url.into()).into()
}

#[derive(Debug)]
struct RedirectTo(String);

impl fmt::Display for RedirectTo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "redirect to {}", self.0)
    }
}
impl std::error::Error for RedirectTo {}

type Run = fn(ActionContext, Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>>;

/// A function that can be called, as [`actions!`](crate::actions!) lists it.
#[derive(Debug, Clone)]
pub struct Registered {
    action: Action,
    run: Run,
}

impl Registered {
    #[doc(hidden)]
    pub const fn new(action: Action, run: Run) -> Self {
        Self { action, run }
    }
}

/// Add the route through which the browser calls actions. Put it among the
/// `web` routes, so that sessions and the CSRF check apply, and not in a group
/// with a prefix.
///
/// ```ignore
/// inertia_rsc::route_actions(route, [notes::action::ALL, profile::action::ALL]);
/// ```
pub fn route_actions(route: &mut Router, lists: impl IntoIterator<Item = &'static [Registered]>) {
    let actions: Arc<[_]> = lists
        .into_iter()
        .flatten()
        .map(|registered| (registered.action.id(), registered.run))
        .collect();
    route.post(
        "/_rsc/action",
        move |parts: Parts, JsonBody(call): JsonBody<Call>| answer(actions.clone(), parts, call),
    );
}

#[derive(Deserialize)]
struct Call {
    id: String,
    args: Vec<Json>,
}

async fn answer(
    actions: Arc<[(String, Run)]>,
    parts: Parts,
    call: Call,
) -> laravel::Result<Response> {
    let Some((_, run)) = actions.iter().find(|(id, _)| *id == call.id) else {
        // Most likely a page from before the last deployment.
        return Err(laravel::abort_with(404, "There is no such action."));
    };
    let answer = match run(ActionContext { parts }, call.args).await {
        Ok(result) => json!({ "result": result }),
        Err(error) => match error.downcast_ref::<RedirectTo>() {
            Some(RedirectTo(url)) => json!({ "redirect": url }),
            None => return Err(error),
        },
    };
    Ok(Response::new(JsonBody(answer)))
}

fn refused(message: impl Into<String>) -> laravel::Error {
    laravel::abort_with(422, message)
}

/// A function that [`actions!`](crate::actions!) accepts: async, with a context
/// and up to six arguments.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "this function cannot be an action",
    note = "an action is `async fn name(cx: ActionContext, ...) -> laravel::Result<T>`, with at most six arguments that implement `Deserialize`, and a `T` that implements `Serialize`"
)]
pub trait ActionFn<Types> {
    fn call(self, cx: ActionContext, args: Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>>;
}

macro_rules! action_fn {
    ($($arg:ident)*) => {
        impl<Function, Answer, Output, $($arg,)*> ActionFn<(Answer, Output, $($arg,)*)> for Function
        where
            Function: FnOnce(ActionContext, $($arg),*) -> Answer + Send + 'static,
            Answer: std::future::Future<Output = laravel::Result<Output>> + Send + 'static,
            Output: Serialize,
            $($arg: DeserializeOwned + Send + 'static,)*
        {
            #[allow(non_snake_case, unused_mut, unused_variables)]
            fn call(self, cx: ActionContext, args: Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>> {
                async move {
                    // As in JavaScript: extra arguments are ignored (React adds
                    // the form), and missing ones are nothing.
                    let mut args = args.into_iter();
                    $(let $arg = argument::<$arg>(&mut args)?;)*
                    Ok(serde_json::to_value(self(cx, $($arg),*).await?)?)
                }
                .boxed()
            }
        }
    };
}
action_fn!();
action_fn!(A);
action_fn!(A B);
action_fn!(A B C);
action_fn!(A B C D);
action_fn!(A B C D E);
action_fn!(A B C D E F);

fn argument<T: DeserializeOwned>(args: &mut impl Iterator<Item = Json>) -> laravel::Result<T> {
    serde_json::from_value(args.next().unwrap_or_default())
        .map_err(|error| refused(format!("An argument of this action is not valid: {error}")))
}

#[doc(hidden)]
pub fn run_action<Types>(
    function: impl ActionFn<Types>,
    cx: ActionContext,
    args: Vec<Json>,
) -> BoxFuture<'static, laravel::Result<Json>> {
    function.call(cx, args)
}
