//! Rust functions that the browser can call, like Next.js's server actions.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

use futures_util::future::{BoxFuture, FutureExt};
use laravel::axum::body::{Body, Bytes};
use laravel::axum::extract::{FromRequest, FromRequestParts, Json as JsonBody};
use laravel::axum::http::{self, header, request::Parts, HeaderValue};
use laravel::http::{Request, Response};
use laravel::routing::Router;
use laravel::validation::{InvalidInput, ValidatesRequest, ValidationError};
use rust_rsc::Value;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use ts_rs::TS;

use crate::typescript::Types;

/// A function that the browser can call, as a value for a prop:
/// `<form action={remove_note.bind(note.id)}>`. Made by
/// [`#[action]`](crate::action).
///
/// `Function` has the arguments that are still to come, so `bind` takes only a
/// value of the right type:
///
/// ```
/// #[inertia_rsc::action]
/// async fn remove_note(_cx: inertia_rsc::ActionContext, id: u32) -> laravel::Result<()> {
///     Ok(())
/// }
/// let _ = remove_note.bind(1);
/// ```
///
/// ```compile_fail,E0308
/// # #[inertia_rsc::action]
/// # async fn remove_note(_cx: inertia_rsc::ActionContext, id: u32) -> laravel::Result<()> {
/// #     Ok(())
/// # }
/// let _ = remove_note.bind("one");
/// ```
pub struct Action<Function> {
    module: &'static str,
    name: &'static str,
    bound: Vec<Json>,
    function: PhantomData<Function>,
}

impl<Function> Action<Function> {
    #[doc(hidden)]
    pub const fn new(module: &'static str, name: &'static str) -> Self {
        Self {
            module,
            name,
            bound: Vec::new(),
            function: PhantomData,
        }
    }
}

macro_rules! bind {
    ($first:ident $($rest:ident)*) => {
        impl<$first: Serialize, $($rest,)* Output> Action<fn($first, $($rest),*) -> Output> {
            /// Fix the next argument, like `fn.bind(null, value)` in JavaScript.
            /// The visitor can see the value and change it.
            ///
            /// # Panics
            ///
            /// Panics when the value cannot be written as JSON, or has a whole
            /// number that a browser would round: one beyond 2^53. Pass such a
            /// number as a `String`.
            #[must_use]
            pub fn bind(self, value: $first) -> Action<fn($($rest),*) -> Output> {
                let value = serde_json::to_value(value).expect("a bound argument can be written as JSON");
                if let Some(number) = rounded(&value) {
                    panic!("{}", too_large(number));
                }
                let mut bound = self.bound;
                bound.push(value);
                Action { module: self.module, name: self.name, bound, function: PhantomData }
            }
        }
        bind!($($rest)*);
    };
    () => {};
}
bind!(A B C D E F);

/// A whole number in `value` that JavaScript cannot hold. It would become another
/// number, perhaps the id of another record.
fn rounded(value: &Json) -> Option<&serde_json::Number> {
    const LARGEST: u64 = (1 << 53) - 1;
    match value {
        Json::Number(number) => {
            let size = number.as_u64().or(number.as_i64().map(i64::unsigned_abs));
            size.is_some_and(|size| size > LARGEST).then_some(number)
        }
        Json::Array(items) => items.iter().find_map(rounded),
        Json::Object(fields) => fields.values().find_map(rounded),
        _ => None,
    }
}

fn too_large(number: &serde_json::Number) -> String {
    format!("a browser would round the number {number}: send it as a `String`")
}

/// Marks a string as an [`Action`] on its way through rust-rsc, which cannot
/// write one. It is never sent to a browser, so text cannot imitate it.
static MARK: LazyLock<String> =
    LazyLock::new(|| format!("rsc-action-{}:", laravel::str::random(32)));

impl<Function> From<Action<Function>> for Value {
    fn from(action: Action<Function>) -> Value {
        let bound: Vec<_> = action.bound.iter().map(escaped).collect();
        let row = json!({ "id": id(action.module, action.name), "bound": bound });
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
    if !ROUTED.load(Ordering::Relaxed) {
        laravel::report(laravel::Error::msg(
            "this page has actions, but nothing answers them: add `inertia_rsc::route_actions(route);` to the `web` routes",
        ));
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
    /// The request is the call, not the page: its URL is not the page's, and
    /// middleware of the page's route has not run.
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

/// The fields of a submitted form. In TypeScript: `FormData`.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(type = "FormData")]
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

    /// Every value of a field, for example of checkboxes that share a name.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        let fields = self.fields.iter().filter(move |(field, _)| field == name);
        fields.map(|(_, value)| value.as_str())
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

/// Laravel's validation messages, by field.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FieldErrors(BTreeMap<String, Vec<String>>);

/// For what an action returns: `errors.into()`, with the errors of
/// [`ValidationError::Invalid`].
impl From<InvalidInput> for FieldErrors {
    fn from(input: InvalidInput) -> Self {
        let errors = input.errors().iter();
        Self(
            errors
                .map(|(name, all)| (name.clone(), all.clone()))
                .collect(),
        )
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

/// What `#[action]` registers. `inventory` collects these from the whole
/// app, as Laravel does with its services and commands.
#[doc(hidden)]
pub struct Registered {
    pub module: &'static str,
    pub name: &'static str,
    pub docs: &'static str,
    pub arguments: &'static [&'static str],
    pub run: fn(ActionContext, Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>>,
    /// The TypeScript of the arguments and of the answer.
    pub types: fn(&mut Types) -> (Vec<String>, String),
}
inventory::collect!(Registered);

pub(crate) fn registered() -> impl Iterator<Item = &'static Registered> {
    inventory::iter::<Registered>()
}

pub(crate) fn id(module: &str, name: &str) -> String {
    format!("{module}::{name}")
}

static ROUTED: AtomicBool = AtomicBool::new(false);

/// Not `application/json`: Laravel would read that body as the request's input,
/// which is then what a form is validated from. And a form on another site can
/// not send this type.
const CONTENT_TYPE: &str = "application/x-rsc-action";

/// Add the route through which the browser calls every function marked
/// [`#[action]`](crate::action). Put it among the `web` routes, so that sessions
/// and the CSRF check apply, and not in a group with a prefix.
pub fn route_actions(route: &mut Router) {
    ROUTED.store(true, Ordering::Relaxed);
    route.post("/_rsc/action", answer);
}

#[derive(Deserialize)]
struct Call {
    id: String,
    args: Vec<Json>,
}

async fn answer(parts: Parts, body: Bytes) -> laravel::Result<Response> {
    let content_type = parts.headers.get(header::CONTENT_TYPE);
    if content_type.is_none_or(|value| value != CONTENT_TYPE) {
        return Err(laravel::abort_with(415, "This is not a call to an action."));
    }
    let call: Call = serde_json::from_slice(&body)
        .map_err(|_| laravel::abort_with(400, "This is not a call to an action."))?;
    let Some(action) = registered().find(|action| id(action.module, action.name) == call.id) else {
        // Most likely a page from before the last deployment.
        return Err(laravel::abort_with(
            404,
            "This page is from before the last update of the app. Load it again.",
        ));
    };
    let answer = match (action.run)(ActionContext { parts }, call.args).await {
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

/// A function that `#[action]` accepts.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "this function cannot be an action",
    note = "an action is `async fn name(cx: ActionContext, ...) -> laravel::Result<T>`, with at most six arguments that implement `Deserialize` and `ts_rs::TS`, and a `T` that implements `Serialize` and `ts_rs::TS`"
)]
pub trait ActionFn<Signature> {
    fn call(self, cx: ActionContext, args: Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>>;

    fn types(types: &mut Types) -> (Vec<String>, String);
}

macro_rules! action_fn {
    ($($arg:ident)*) => {
        impl<Function, Answer, Output, $($arg,)*> ActionFn<(Answer, Output, $($arg,)*)> for Function
        where
            Function: FnOnce(ActionContext, $($arg),*) -> Answer + Send + 'static,
            Answer: std::future::Future<Output = laravel::Result<Output>> + Send + 'static,
            Output: Serialize + TS + 'static,
            $($arg: DeserializeOwned + TS + Send + 'static,)*
        {
            #[allow(non_snake_case, unused_mut, unused_variables)]
            fn call(self, cx: ActionContext, args: Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>> {
                async move {
                    // As in JavaScript: extra arguments are ignored (React adds
                    // the form), and missing ones are nothing.
                    let mut args = args.into_iter();
                    $(let $arg = argument::<$arg>(&mut args)?;)*
                    let answer = serde_json::to_value(self(cx, $($arg),*).await?)?;
                    match rounded(&answer) {
                        Some(number) => Err(laravel::Error::msg(too_large(number))),
                        None => Ok(answer),
                    }
                }
                .boxed()
            }

            fn types(types: &mut Types) -> (Vec<String>, String) {
                let arguments = vec![$(types.name::<$arg>()),*];
                let answer = types.name::<Output>();
                // `()` is `null` in JSON. In TypeScript it is no answer.
                (arguments, if answer == "null" { "void".to_owned() } else { answer })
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
pub fn run_action<Signature>(
    function: impl ActionFn<Signature>,
    cx: ActionContext,
    args: Vec<Json>,
) -> BoxFuture<'static, laravel::Result<Json>> {
    function.call(cx, args)
}

#[doc(hidden)]
pub fn action_types<Function: ActionFn<Arguments>, Arguments>(
    _: Function,
    types: &mut Types,
) -> (Vec<String>, String) {
    Function::types(types)
}
