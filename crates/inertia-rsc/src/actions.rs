//! Rust functions that the browser can call, like Next.js's server actions.

use std::any::TypeId;
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use crate::rust_rsc::Value;
use futures_util::future::{BoxFuture, FutureExt};
use laravel::axum::body::Body;
use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::{self, request::Parts};
use laravel::http::Request;
use laravel::rate_limit::{self, Limit, TooManyAttempts};
use laravel::session::Session;
use laravel::validation::{InvalidInput, ValidatesRequest, ValidationError};
use laravel_http::http::identity::Identify;
use serde::de::{DeserializeOwned, Error as _, IgnoredAny};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value as Json};
use ts_rs::TS;

use crate::call::Call;
use crate::sealed::in_place;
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

// Not derived, which would ask it of `Function` too.
impl<Function> Clone for Action<Function> {
    fn clone(&self) -> Self {
        Self {
            bound: self.bound.clone(),
            ..*self
        }
    }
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
                let action = id(self.module, self.name);
                let value = in_place(&action, self.bound.len(), || to_json(&value))
                    .unwrap_or_else(|error| panic!("an argument cannot be bound: {error}"));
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

/// The largest whole number that is exact in JavaScript.
pub(crate) const LARGEST: u64 = (1 << 53) - 1;

/// `value` as the browser will read it.
pub(crate) fn to_json<T: Serialize>(value: &T) -> laravel::Result<Json> {
    let json = serde_json::to_value(value)?;
    match rounded(&json) {
        Some(number) => Err(laravel::Error::msg(format!(
            "a browser would round the number {number}: send it as a `String`"
        ))),
        None => Ok(json),
    }
}

/// Marks a string as an [`Action`] on its way through rust-rsc, which cannot
/// write one. It is never sent to a browser, so text cannot imitate it.
static MARK: LazyLock<String> =
    LazyLock::new(|| format!("rsc-action-{}:", laravel::str::random(32)));

impl<Function> Action<Function> {
    /// For a test: how a browser names it, and the arguments that it has.
    pub(crate) fn into_call(self) -> (String, Vec<Json>) {
        (id(self.module, self.name), self.bound)
    }

    /// What React's reference to the function refers to.
    pub(crate) fn row(&self) -> String {
        // React has a place of its own for bound arguments, but reads them later.
        // In the id, Node has them at once, for forms that work without a script.
        let mut id = id(self.module, self.name);
        if !self.bound.is_empty() {
            id = format!("{id} {}", Json::Array(self.bound.clone()));
        }
        json!({ "id": id, "bound": null }).to_string()
    }
}

impl<Function> From<Action<Function>> for Value {
    fn from(action: Action<Function>) -> Value {
        Value::from(mark(&action.row()))
    }
}

/// The string that stands for the action with this row.
pub(crate) fn mark(row: &str) -> String {
    format!("{}{row}", *MARK)
}

/// The row of the action that the string stands for, if it does.
pub(crate) fn row_in(text: &str) -> Option<&str> {
    text.strip_prefix(MARK.as_str())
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

/// Where Inertia looks for what an earlier request has left. An action runs before its middleware.
const FLASH: &str = "inertia.flash_data";
const CLEAR_HISTORY: &str = "inertia.clear_history";

/// The request in which an action was called.
#[derive(Debug, Clone)]
pub struct ActionContext {
    parts: Parts,
    skip_refresh: Arc<AtomicBool>,
    action: String,
}

impl ActionContext {
    /// Anything a Laravel handler can take as an argument, other than the body:
    /// `cx.extract::<Authenticated<User>>().await?` or
    /// `cx.extract::<Session>().await?`.
    ///
    /// The request has the address of the page, but **do not rely on it** for what
    /// the visitor may do: a caller can choose any page. Middleware of the page's
    /// route runs after the action.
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

    /// Only so many calls of this action, for each user, and for each address of guests. One more
    /// is answered with status 429, which the browser has as `error.status`:
    ///
    /// ```ignore
    /// #[action]
    /// async fn send_link(cx: ActionContext, email: String) -> laravel::Result<()> {
    ///     cx.limit(Limit::per_minute(5)).await?;
    /// ```
    ///
    /// Put it first. It counts as Laravel's `Throttle` does, which is for routes: a caller of an
    /// action chooses the page, and so the route. The counts are in the default cache store.
    ///
    /// # Errors
    ///
    /// Fails over the limit. Pass the error on with `?`.
    pub async fn limit(&self, limit: Limit) -> laravel::Result<()> {
        let request =
            Request::from_http(http::Request::from_parts(self.parts.clone(), Body::empty()));
        let users = laravel::container::resolve::<dyn Identify>().await?;
        let who = match users.user_key(&request).await? {
            Some(user) => format!("user:{user}"),
            None => format!("ip:{}", request.ip_network()),
        };
        let key = format!("inertia-rsc:action:{}|{who}|{limit:?}", self.action);
        rate_limit::attempt(&key, limit).await??;
        Ok(())
    }

    /// A message for the next page, in `usePage().flash`: the page that comes with the answer, or the one that the action
    /// redirects to. As `laravel::inertia::flash`, which does not work in an action.
    ///
    /// # Errors
    ///
    /// Fails without a session, and when `value` cannot be JSON.
    pub fn flash(&self, key: impl Into<String>, value: impl Serialize) -> laravel::Result<()> {
        let session = self.session()?;
        let all = session.get::<serde_json::Map<String, Json>>(FLASH);
        let mut all = all.unwrap_or_default();
        all.insert(key.into(), serde_json::to_value(value)?);
        session.put(FLASH, all);
        Ok(())
    }

    /// For signing out: the back button cannot show the pages of before any more, when Inertia encrypts its history.
    /// As `laravel::inertia::clear_history`, which does not work in an action.
    ///
    /// # Errors
    ///
    /// Fails without a session.
    pub fn clear_history(&self) -> laravel::Result<()> {
        self.session()?.put(CLEAR_HISTORY, true);
        Ok(())
    }

    fn session(&self) -> laravel::Result<&Session> {
        let session = self.parts.extensions.get();
        session.ok_or_else(|| laravel::Error::msg("this action has no session"))
    }

    /// The page stays as it is: it is not made again after this action. Use it when
    /// nothing on the page has changed, for example after a search.
    pub fn skip_refresh(&self) {
        self.skip_refresh.store(true, Ordering::Relaxed);
    }
}

/// The fields and files of a submitted form. In TypeScript: `FormData`.
#[derive(Debug, Clone, TS)]
#[ts(type = "FormData")]
pub struct FormData(#[ts(skip)] Arc<Form>);

#[derive(Debug)]
pub(crate) struct Form {
    pub(crate) texts: Vec<(String, String)>,
    /// Has the form as its input, files included.
    pub(crate) request: Request,
    /// The messages, if the form was found invalid.
    invalid: Mutex<Option<InvalidInput>>,
}

impl Form {
    pub(crate) fn new(texts: Vec<(String, String)>, request: Request) -> Self {
        Self {
            texts,
            request,
            invalid: Mutex::default(),
        }
    }

    /// For a visitor without scripts, who does not see what the action returns.
    fn is_invalid(&self, invalid: &InvalidInput) {
        let mut slot = self.invalid.lock().unwrap_or_else(PoisonError::into_inner);
        let all = slot.get_or_insert_default();
        for (field, messages) in invalid.errors() {
            for message in messages {
                let known = all.errors().get(field);
                if !known.is_some_and(|known| known.contains(message)) {
                    all.add(field, message);
                }
            }
        }
    }

    /// Stands for the form among the arguments: `{"$form": 0}`.
    pub(crate) const MARK: &str = "$form";
}

tokio::task_local! {
    /// The form of the call that is running.
    static FORM: Option<Arc<Form>>;
}

impl<'de> Deserialize<'de> for FormData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mark = BTreeMap::<String, IgnoredAny>::deserialize(deserializer)?;
        let form = FORM.try_with(Clone::clone).ok().flatten();
        match form {
            Some(form) if mark.contains_key(Form::MARK) => Ok(Self(form)),
            _ => Err(D::Error::custom("expected a form")),
        }
    }
}

impl FormData {
    /// The first text in a field, as the visitor typed it: Laravel's middleware that
    /// trims texts only works for [`validate`](Self::validate). That gives files too.
    pub fn get(&self, name: &str) -> Option<&str> {
        let field = self.0.texts.iter().find(|(field, _)| field == name);
        field.map(|(_, value)| value.as_str())
    }

    /// Every text in a field, for example of checkboxes that share a name.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        let fields = self.0.texts.iter().filter(move |(field, _)| field == name);
        fields.map(|(_, value)| value.as_str())
    }

    /// Read the form into a type with Laravel's validation rules, as
    /// `Request::validate` does. A field of type `laravel::http::UploadedFile` is a
    /// file.
    ///
    /// # Errors
    ///
    /// [`ValidationError::Invalid`] has the messages for each field. Return them
    /// to the form, or pass the error on with `?`: the call then fails in the
    /// browser, with the messages in the error's `errors`. Without a script, the
    /// visitor goes back to the page, with the messages in Inertia's `errors`.
    pub async fn validate<T>(&self) -> Result<T, ValidationError>
    where
        T: DeserializeOwned + ValidatesRequest + Send,
    {
        let result = self.0.request.validate().await;
        if let Err(ValidationError::Invalid(invalid)) = &result {
            self.0.is_invalid(invalid);
        }
        result
    }

    /// [`validate`](Self::validate), for a form that shows the messages itself, with
    /// `useActionState`:
    ///
    /// ```ignore
    /// let note = match form.check::<NewNote>().await? {
    ///     Ok(note) => note,
    ///     Err(errors) => return Ok(NoteState { errors: Some(errors) }),
    /// };
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when the form cannot be checked, for example without a database.
    pub async fn check<T>(&self) -> laravel::Result<Result<T, FieldErrors>>
    where
        T: DeserializeOwned + ValidatesRequest + Send,
    {
        match self.validate().await {
            Ok(value) => Ok(Ok(value)),
            Err(ValidationError::Invalid(invalid)) => Ok(Err(invalid.into())),
            Err(error) => Err(error.into()),
        }
    }
}

/// Laravel's validation messages, by field.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FieldErrors(BTreeMap<String, Vec<String>>);

impl FieldErrors {
    /// Add a message of your own:
    /// `FieldErrors::default().with("email", "This address is taken.")`.
    #[must_use]
    pub fn with(mut self, field: impl Into<String>, message: impl Into<String>) -> Self {
        let (field, message) = (field.into(), message.into());
        if let Ok(Some(form)) = FORM.try_with(Clone::clone) {
            form.is_invalid(&InvalidInput::new().with(&field, &message));
        }
        self.0.entry(field).or_default().push(message);
        self
    }

    /// The messages of something else in Laravel that checks what was typed, such as a sign-in:
    ///
    /// ```ignore
    /// let auth = cx.extract::<Auth<User>>().await?;
    /// if let Err(errors) = FieldErrors::catch(auth.attempt(&form.email, &form.password).await)? {
    ///     return Ok(FormState { errors: Some(errors) });
    /// }
    /// ```
    ///
    /// So it does for `cx.limit(…).await`: over the limit, there is a message for the field `limit`.
    ///
    /// # Errors
    ///
    /// Every error without messages for fields, as it was.
    pub fn catch<T>(result: laravel::Result<T>) -> laravel::Result<Result<T, Self>> {
        let error = match result {
            Ok(value) => return Ok(Ok(value)),
            Err(error) => error,
        };
        let invalid = if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
            invalid.clone()
        } else if let Some(over) = error.downcast_ref::<TooManyAttempts>() {
            let seconds = over.retry_after().as_secs().max(1);
            let unit = if seconds == 1 { "second" } else { "seconds" };
            let message = format!("Too many attempts. Try again in {seconds} {unit}.");
            InvalidInput::new().with("limit", &message)
        } else {
            return Err(error);
        };
        if let Ok(Some(form)) = FORM.try_with(Clone::clone) {
            form.is_invalid(&invalid);
        }
        Ok(Err(invalid.into()))
    }
}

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

/// Send the visitor to another page: `return redirect("/")`. In an action, and in an async
/// component, also after the page has been sent.
///
/// It takes an address, or a [`Redirect`](laravel::http::Redirect) of Laravel without a flash message. After a sign-in,
/// `redirect(Redirect::intended(home, ()))` goes to the page that the visitor had asked for.
///
/// To stay on the page after an action, return a value instead: the page is refreshed anyway.
///
/// # Errors
///
/// Always: that is how it ends the function, whatever that returns.
pub fn redirect<T>(to: impl Destination) -> laravel::Result<T> {
    let url = to.address()?;
    // For a component in a page that is not sent yet, Laravel makes the answer of it.
    let see_other = http::StatusCode::SEE_OTHER;
    let error = laravel::Error::new(see_other, RedirectTo(url.clone()));
    Err(match http::HeaderValue::try_from(&url) {
        Ok(url) => error.with_header(http::header::LOCATION, url),
        Err(_) => error,
    })
}

/// Where [`redirect`] can go to.
#[diagnostic::on_unimplemented(
    message = "`redirect` cannot go to a `{Self}`",
    note = "give it an address, or a `laravel::http::Redirect`"
)]
pub trait Destination {
    #[doc(hidden)]
    fn address(self) -> laravel::Result<String>;
}

macro_rules! addresses {
    ($($text:ty)*) => {$(
        impl Destination for $text {
            fn address(self) -> laravel::Result<String> {
                Ok(self.into())
            }
        }
    )*};
}
addresses!(&str String &String std::borrow::Cow<'_, str>);

impl Destination for laravel::http::Redirect {
    fn address(self) -> laravel::Result<String> {
        let written = format!("{self:?}");
        let response = laravel::http::IntoResponse::into_response(self);
        let address = response.headers().get(http::header::LOCATION);
        let Some(address) = address.and_then(|address| address.to_str().ok()) else {
            return Err(laravel::Error::msg(format!(
                "this redirect has no address: {written}"
            )));
        };
        // Laravel's type for it is private. Nothing else is in there.
        if !response.extensions().is_empty() {
            return Err(laravel::Error::msg(
                "a message in a `Redirect` does not arrive from an action. Use `cx.flash(…)` before `redirect`",
            ));
        }
        Ok(address.to_owned())
    }
}

#[derive(Debug)]
pub(crate) struct RedirectTo(pub(crate) String);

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
    /// Which of so many arguments is the state of `useActionState`.
    pub state: fn(usize) -> Option<usize>,
}
inventory::collect!(Registered);

pub(crate) fn registered() -> impl Iterator<Item = &'static Registered> {
    inventory::iter::<Registered>()
}

/// The browser names an action by its module and name, and a function in another function has
/// the module around both.
pub(crate) fn all_have_their_own_name() {
    let mut names = std::collections::HashSet::new();
    for action in registered() {
        let name = id(action.module, action.name);
        assert!(
            names.insert(name.clone()),
            "there are two actions called `{name}`: give one of them another name"
        );
    }
}

pub(crate) fn id(module: &str, name: &str) -> String {
    format!("{module}::{name}")
}

/// What an action did.
pub(crate) enum Outcome {
    Returned {
        result: Json,
        refresh: bool,
    },
    /// `state`: the argument that a form keeps when it stays on screen all the same.
    Redirect {
        url: String,
        state: Option<usize>,
    },
}

pub(crate) async fn run(call: &Call, request: Request) -> laravel::Result<Outcome> {
    let Some(action) = registered().find(|action| id(action.module, action.name) == call.id) else {
        // Most likely a page from before the last deployment.
        return Err(laravel::abort_with(
            404,
            "This page is from before the last update of the app. Load it again.",
        ));
    };
    let (parts, body) = request.into_http().into_parts();
    let cx = ActionContext {
        parts: parts.clone(),
        skip_refresh: Arc::default(),
        action: call.id.clone(),
    };
    let skip_refresh = cx.skip_refresh.clone();
    let request = Request::from_http(http::Request::from_parts(parts, body));
    let (args, form) = call.read(request).await?;
    let state = (action.state)(args.len());
    // Arguments are read when it starts.
    let outcome = FORM.scope(form.clone(), (action.run)(cx, args)).await;
    if let (false, Ok(_), Some(form)) = (call.from_script, &outcome, form) {
        // Nobody sees what it returned. Laravel takes the messages to the page.
        let mut invalid = form.invalid.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(invalid) = invalid.take() {
            return Err(ValidationError::Invalid(invalid).into());
        }
    }
    match outcome {
        Ok(result) => Ok(Outcome::Returned {
            result,
            refresh: !skip_refresh.load(Ordering::Relaxed),
        }),
        Err(error) => match error.downcast_ref::<RedirectTo>() {
            Some(RedirectTo(url)) => Ok(Outcome::Redirect {
                url: url.clone(),
                state,
            }),
            None => Err(error),
        },
    }
}

pub(crate) fn refused(message: impl Into<String>) -> laravel::Error {
    laravel::abort_with(422, message)
}

/// A function that `#[action]` accepts.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "this function cannot be an action",
    note = "an action is `async fn name(cx: ActionContext, ...) -> laravel::Result<T>`, with at most six arguments that implement `Deserialize` and have `#[inertia_rsc::typescript]`, and a `T` that implements `Serialize` and `ts_rs::TS`"
)]
pub trait ActionFn<Signature> {
    fn call(self, cx: ActionContext, args: Vec<Json>) -> BoxFuture<'static, laravel::Result<Json>>;

    fn types(types: &mut Types) -> (Vec<String>, String);

    fn state(sent: usize) -> Option<usize>;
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
                    let mut args = args.into_iter().enumerate();
                    $(let $arg = argument::<$arg>(&cx.action, &mut args)?;)*
                    to_json(&self(cx, $($arg),*).await?)
                }
                .boxed()
            }

            fn types(types: &mut Types) -> (Vec<String>, String) {
                let arguments = vec![$(types.name::<$arg>()),*];
                let answer = types.name::<Output>();
                // `()` is `null` in JSON. In TypeScript it is no answer.
                (arguments, if answer == "null" { "void".to_owned() } else { answer })
            }

            /// React sends the state and then what the form has, after what was bound. The type tells it from
            /// most calls without React, but not from one with two arguments of which the first has that type.
            fn state(sent: usize) -> Option<usize> {
                let arguments: &[TypeId] = &[$(TypeId::of::<$arg>()),*];
                let state = sent.checked_sub(2)?;
                (*arguments.get(state)? == TypeId::of::<Output>()).then_some(state)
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

fn argument<T: DeserializeOwned>(
    action: &str,
    args: &mut impl Iterator<Item = (usize, Json)>,
) -> laravel::Result<T> {
    let (number, value) = args.next().unwrap_or_default();
    in_place(action, number, || serde_json::from_value(value))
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

#[doc(hidden)]
pub fn action_state<Function: ActionFn<Arguments>, Arguments>(
    _: Function,
    sent: usize,
) -> Option<usize> {
    Function::state(sent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel::http::Redirect;

    #[test]
    fn the_state_of_a_form_is_sent_before_what_the_form_has() {
        async fn add(_: ActionContext, _list: i64, _before: i64, _by: i64) -> laravel::Result<i64> {
            Ok(0)
        }
        assert_eq!(action_state(add, 3), Some(1));
        assert_eq!(action_state(add, 1), None, "a call without React");
        assert_eq!(action_state(add, 9), None);
        async fn rename(_: ActionContext, _id: i64, _name: String) -> laravel::Result<String> {
            Ok(String::new())
        }
        assert_eq!(action_state(rename, 2), None, "the state has another type");
    }

    #[test]
    fn a_redirect_of_laravel_loses_nothing_without_a_word() {
        assert_eq!(Redirect::to("/a?b=c").address().unwrap(), "/a?b=c");
        let error = |redirect: Redirect| redirect.address().unwrap_err().to_string();
        let flash = error(Redirect::to("/").with("status", "Saved"));
        assert!(flash.contains("cx.flash"), "{flash}");
        let wrong = error(Redirect::to("/a\nb"));
        assert!(wrong.contains("a\\nb"), "{wrong}");
    }
}
