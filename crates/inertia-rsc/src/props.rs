//! The types with which the Rust compiler checks what an `.rsx` file passes to a
//! client component. Only generated code uses these.
//!
//! The `.rsx` compiler puts each value in a call such as
//! `required::<ts::string, _>(value)`. That only compiles for a Rust type that
//! implements `Accepts<ts::string>`.

use std::borrow::Cow;
use std::fmt::Display;
use std::future::Future;

use crate::rust_rsc::{failure, lazy, IntoNode, Node, Props, RenderError, Value};
use futures_util::future::BoxFuture;
use futures_util::FutureExt;
use serde::Serialize;

use crate::actions::{Action, FormData, LARGEST};
use crate::shapes::{self, Declared, Described};

/// Stand-ins for TypeScript types.
#[allow(non_camel_case_types, missing_debug_implementations)]
pub mod ts {
    use std::marker::PhantomData;

    pub struct string;
    pub struct number;
    pub struct boolean;
    /// `boolean | 'shell'`.
    pub struct prefetch;
    pub struct ReactNode;
    pub struct FormData;
    /// `any`, mixed types and the like: not checked, except that it can be sent.
    pub struct any;
    /// An argument or answer of an action with an object or fixed texts in it.
    pub struct Shaped<T>(PhantomData<T>);
    pub struct Array<T>(PhantomData<T>);
    pub struct Nullable<T>(PhantomData<T>);
    pub struct Function<Arguments, Result>(PhantomData<(Arguments, Result)>);
}

/// A Rust value of this type can be passed where TypeScript expects `Ts`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be passed to a client component prop of TypeScript type `{Ts}`",
    label = "the component's .tsx file declares this as `{Ts}`"
)]
pub trait Accepts<Ts> {
    /// Computing it stops the build when the objects of an action do not fit. Generated code does
    /// that, so that the error names a line of its own.
    const FITS: () = ();
    /// All that it can be, when that is known: the names of an enum.
    const TEXTS: &'static [&'static str] = &[];
    fn into_value(self) -> Value;
}

macro_rules! accepts {
    ($ts:ty: $($rust:ty),*) => {$(
        impl Accepts<$ts> for $rust {
            fn into_value(self) -> Value { Value::from(self) }
        }
    )*};
}
accepts!(ts::string: &str, String, &String, Cow<'_, str>);
accepts!(ts::boolean: bool);
accepts!(ts::prefetch: bool, &str);

macro_rules! numbers {
    ($($rust:ty),*) => {$(
        impl Accepts<ts::number> for $rust {
            /// # Panics
            ///
            /// Panics when a browser would round the number.
            #[allow(clippy::cast_lossless)]
            fn into_value(self) -> Value {
                assert!(
                    (self as i128).unsigned_abs() <= u128::from(LARGEST),
                    "a browser would round the number {self}: send it as a `String`"
                );
                Value::from(self)
            }
        }
    )*};
}
numbers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
accepts!(ts::number: f64);

impl Accepts<ts::number> for f32 {
    /// 4.8 stays 4.8, and does not become 4.800000190734863.
    fn into_value(self) -> Value {
        Value::Float(self.to_string().parse().unwrap_or(f64::from(self)))
    }
}

impl<T: IntoNode> Accepts<ts::ReactNode> for T {
    fn into_value(self) -> Value {
        Value::from(self.into_node())
    }
}

impl<T: Serialize> Accepts<ts::any> for T {
    /// # Panics
    ///
    /// Panics when the value cannot be written as JSON. The page then fails, as
    /// with any panic, instead of showing `null`.
    fn into_value(self) -> Value {
        match crate::actions::to_json(&self) {
            Ok(value) => Value::from(value),
            Err(error) => panic!("a prop of a client component cannot be sent: {error}"),
        }
    }
}

impl<Ts, T: Accepts<Ts>> Accepts<ts::Array<Ts>> for Vec<T> {
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value(self) -> Value {
        Value::Array(self.into_iter().map(Accepts::into_value).collect())
    }
}
impl<Ts, T: Accepts<Ts>, const N: usize> Accepts<ts::Array<Ts>> for [T; N] {
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value(self) -> Value {
        Value::Array(self.into_iter().map(Accepts::into_value).collect())
    }
}
impl<Ts, T: Accepts<Ts> + Clone> Accepts<ts::Array<Ts>> for &[T] {
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value(self) -> Value {
        Value::Array(self.iter().cloned().map(Accepts::into_value).collect())
    }
}
impl<Ts, T: Accepts<Ts> + Clone> Accepts<ts::Array<Ts>> for &Vec<T> {
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value(self) -> Value {
        self.as_slice().into_value()
    }
}
impl<Ts, T: Accepts<Ts>> Accepts<ts::Nullable<Ts>> for Option<T> {
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value(self) -> Value {
        self.map_or(Value::Null, Accepts::into_value)
    }
}

/// For `prop?: T` and `T | null`: the plain value, or an `Option` of it. `Kind`
/// tells the two apart, and the compiler works it out.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be passed to a client component prop of TypeScript type `{Ts}` (optional or nullable)",
    label = "the component's .tsx file declares this as `{Ts}`: pass that, or an `Option` of it"
)]
pub trait MaybeAccepts<Ts, Kind> {
    const FITS: () = ();
    const TEXTS: &'static [&'static str] = &[];
    fn into_value_or(self, none: Value) -> Value;
}
#[derive(Debug)]
pub struct Plain;
#[derive(Debug)]
pub struct Opt;

impl<Ts, T: Accepts<Ts>> MaybeAccepts<Ts, Plain> for T {
    const FITS: () = T::FITS;
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value_or(self, _: Value) -> Value {
        self.into_value()
    }
}
impl<Ts, T: Accepts<Ts>> MaybeAccepts<Ts, Opt> for Option<T> {
    const FITS: () = T::FITS;
    const TEXTS: &'static [&'static str] = T::TEXTS;
    fn into_value_or(self, none: Value) -> Value {
        self.map_or(none, Accepts::into_value)
    }
}

/// The compiler reports a mismatch on `value`, which is on its own line of the
/// `.rsx` file.
pub fn required<Ts, T: Accepts<Ts>>(value: T) -> Value {
    value.into_value()
}

/// The value of `dangerouslySetInnerHTML`, as React wants it.
pub fn raw_html(html: impl Into<String>) -> Value {
    Value::Object(Props::new().with("__html", html.into()))
}

pub fn maybe<Ts, Kind, T: MaybeAccepts<Ts, Kind>>(value: T, none: Value) -> Value {
    value.into_value_or(none)
}

/// What a prop of type `Promise<T>` takes: a call of an `async fn`, without `.await`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be passed to a client component prop that is a `Promise`",
    label = "the component's .tsx file declares this as a `Promise`: pass the call of an `async fn`, without `.await`, or an `async move {{ ... }}` block",
    note = "it runs while the page is shown, so it owns what it uses"
)]
pub trait Later: Future + Send + 'static {}
impl<F: Future + Send + 'static> Later for F {}

pub fn later<F: Later>(future: F) -> F {
    future
}

/// The value of a promise, once it is there. `convert` checks it, as other props are.
pub fn promise<T: 'static>(
    value: BoxFuture<'static, Result<T, RenderError>>,
    convert: impl FnOnce(T) -> Value + Send + 'static,
) -> Value {
    Value::Promise(Box::new(lazy(
        value.map(|value| value.map(|value| Node::Data(Box::new(convert(value))))),
    )))
}

// As with `ViaNode` in `lib.rs`, method lookup tries `ViaTry` first.
pub trait ViaTry<T> {
    fn rsx_promise(&mut self) -> BoxFuture<'static, Result<T, RenderError>>;
}
impl<F, T: 'static, E> ViaTry<T> for crate::Slot<F>
where
    F: Future<Output = Result<T, E>> + Send + 'static,
    E: Display + 'static,
{
    fn rsx_promise(&mut self) -> BoxFuture<'static, Result<T, RenderError>> {
        let future = self.0.take().expect("used once");
        future
            .map(|value| value.map_err(|error| failure(&error)))
            .boxed()
    }
}
pub trait ViaValue<T> {
    fn rsx_promise(&mut self) -> BoxFuture<'static, Result<T, RenderError>>;
}
impl<F, T: 'static> ViaValue<T> for &mut crate::Slot<F>
where
    F: Future<Output = T> + Send + 'static,
{
    fn rsx_promise(&mut self) -> BoxFuture<'static, Result<T, RenderError>> {
        self.0.take().expect("used once").map(Ok).boxed()
    }
}

// For `unchecked!`, which calls on a `&mut &mut Slot`. Method lookup tries that as it is, then a reference to it, and then
// what it refers to. So the order is `ViaInto`, `ViaSerialize`, `ViaAnything`.
pub trait ViaInto {
    fn rsx_unchecked(&mut self, component: &str, prop: &str) -> Value;
}
impl<T: Into<Value>> ViaInto for &mut crate::Slot<T> {
    fn rsx_unchecked(&mut self, _: &str, _: &str) -> Value {
        self.0.take().expect("used once").into()
    }
}
pub trait ViaSerialize {
    fn rsx_unchecked(&mut self, component: &str, prop: &str) -> Value;
}
impl<T: Serialize> ViaSerialize for &mut &mut crate::Slot<T> {
    /// # Panics
    ///
    /// Panics for a struct: with a check, the browser gets only the fields that the component declares, and here they are
    /// not known.
    fn rsx_unchecked(&mut self, component: &str, prop: &str) -> Value {
        match crate::actions::to_json(&self.0.take().expect("used once")) {
            Ok(value) if !has_object(&value) => Value::from(value),
            Ok(_) => cannot_be_sent(component, prop),
            Err(error) => {
                panic!("prop `{prop}` of <{component}> cannot be sent: {error}")
            }
        }
    }
}
pub trait ViaAnything {
    fn rsx_unchecked(&mut self, component: &str, prop: &str) -> Value;
}
impl<T> ViaAnything for crate::Slot<T> {
    /// # Panics
    ///
    /// Always: this is no value that can be sent.
    fn rsx_unchecked(&mut self, component: &str, prop: &str) -> Value {
        cannot_be_sent(component, prop)
    }
}

fn has_object(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(_) => true,
        serde_json::Value::Array(items) => items.iter().any(has_object),
        _ => false,
    }
}

fn cannot_be_sent(component: &str, prop: &str) -> ! {
    panic!(
        "prop `{prop}` of <{component}> cannot be sent while the component's file has a TypeScript error, because it is \
         not known which fields the browser may have. Fix the file and run `npx inertia-rsc props`"
    )
}

/// A text from a fixed set. One that is written in the `.rsx` file was checked
/// by the build, and the names of an enum by [`knows`](crate::shapes::knows). This checks the others, in debug builds.
///
/// # Panics
///
/// Panics in debug builds when it is not one of `allowed`.
pub fn one_of(value: Value, allowed: &[&str]) -> Value {
    fn check(value: &Value, allowed: &[&str]) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| check(item, allowed)),
            Value::String(text) => assert!(
                allowed.contains(&text.as_str()),
                "a client component was given the text {text:?}, but its .tsx file allows only {allowed:?}"
            ),
            _ => {}
        }
    }
    if cfg!(debug_assertions) {
        check(&value, allowed);
    }
    value
}

/// An object that may be absent is passed as an `Option`. This looks inside.
pub fn option<T: Absent>(value: &T) -> Option<&T::Inner> {
    value.option()
}

#[diagnostic::on_unimplemented(
    message = "an object that may be absent must be passed as an `Option`, not as `{Self}`",
    label = "write `Some(value)`, or pass an `Option`",
    note = "the component's .tsx file declares it as optional or nullable"
)]
pub trait Absent {
    type Inner;
    fn option(&self) -> Option<&Self::Inner>;
}
impl<T> Absent for Option<T> {
    type Inner = T;
    fn option(&self) -> Option<&T> {
        self.as_ref()
    }
}
impl<T: Absent> Absent for &T {
    type Inner = T::Inner;
    fn option(&self) -> Option<&T::Inner> {
        (**self).option()
    }
}

/// An argument of an action that the browser fills with a `Ts`.
#[diagnostic::on_unimplemented(
    message = "this action takes a `{Self}` where the client component passes a `{Ts}`",
    label = "the component's .tsx file calls this function with other arguments"
)]
pub trait Takes<Ts> {
    /// Reading it stops the build when the fields do not fit.
    const FITS: () = ();
}
/// The answer of an action that the component uses as a `Ts`.
#[diagnostic::on_unimplemented(
    message = "this action returns a `{Self}`, but the client component expects a `{Ts}`",
    label = "the component's .tsx file expects another answer from this function"
)]
pub trait Gives<Ts> {
    const FITS: () = ();
}

macro_rules! arguments {
    ($ts:ty: $($rust:ty),*) => {$(
        impl Takes<$ts> for $rust {}
        impl Takes<$ts> for Option<$rust> {}
        impl Takes<ts::Nullable<$ts>> for Option<$rust> {}
        impl Gives<$ts> for $rust {}
        impl Gives<ts::Nullable<$ts>> for $rust {}
        impl Gives<ts::Nullable<$ts>> for Option<$rust> {}
    )*};
}
arguments!(ts::string: String);
arguments!(ts::boolean: bool);
arguments!(ts::number: i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);
impl Takes<ts::FormData> for FormData {}
impl<D: Declared, T: Described> Takes<ts::Shaped<D>> for T {
    const FITS: () = shapes::takes::<T, D>();
}
impl<D: Declared, T: Described> Gives<ts::Shaped<D>> for T {
    const FITS: () = shapes::gives::<T, D>();
}
impl<T> Takes<ts::any> for T {}
impl<T> Gives<ts::any> for T {}
impl<Ts, T: Takes<Ts>> Takes<ts::Array<Ts>> for Vec<T> {}
impl<Ts, T: Gives<Ts>> Gives<ts::Array<Ts>> for Vec<T> {}
impl<Ts, T: Takes<Ts>> Takes<ts::Nullable<ts::Array<Ts>>> for Option<Vec<T>> {}
impl<Ts, T: Gives<Ts>> Gives<ts::Nullable<ts::Array<Ts>>> for Option<Vec<T>> {}

/// As in TypeScript, an action may take fewer arguments than it is given.
macro_rules! functions {
    ($([$($arg:ident: $ts:ident),*] $($extra:ident)*;)*) => {$(
        impl<$($arg, $ts,)* $($extra,)* Output, Result>
            Accepts<ts::Function<($($ts,)* $($extra,)*), Result>>
            for Action<fn($($arg),*) -> laravel::Result<Output>>
        where
            $($arg: Takes<$ts>,)*
            Output: Gives<Result>,
        {
            #[allow(path_statements, clippy::no_effect)] // Reading a constant is what computes it.
            const FITS: () = {
                $(<$arg as Takes<$ts>>::FITS;)*
                <Output as Gives<Result>>::FITS
            };
            fn into_value(self) -> Value { Value::from(self) }
        }
    )*};
}
functions! {
    [];
    [] X0;
    [] X0 X1;
    [] X0 X1 X2;
    [] X0 X1 X2 X3;
    [] X0 X1 X2 X3 X4;
    [] X0 X1 X2 X3 X4 X5;
    [A: P];
    [A: P] X0;
    [A: P] X0 X1;
    [A: P] X0 X1 X2;
    [A: P] X0 X1 X2 X3;
    [A: P] X0 X1 X2 X3 X4;
    [A: P, B: Q];
    [A: P, B: Q] X0;
    [A: P, B: Q] X0 X1;
    [A: P, B: Q] X0 X1 X2;
    [A: P, B: Q] X0 X1 X2 X3;
    [A: P, B: Q, C: R];
    [A: P, B: Q, C: R] X0;
    [A: P, B: Q, C: R] X0 X1;
    [A: P, B: Q, C: R] X0 X1 X2;
    [A: P, B: Q, C: R, D: S];
    [A: P, B: Q, C: R, D: S] X0;
    [A: P, B: Q, C: R, D: S] X0 X1;
    [A: P, B: Q, C: R, D: S, E: T];
    [A: P, B: Q, C: R, D: S, E: T] X0;
    [A: P, B: Q, C: R, D: S, E: T, F: U];
}

#[cfg(test)]
mod tests {
    use super::Value;
    use crate::rust_rsc::Node;

    #[derive(serde::Serialize)]
    #[serde(rename_all = "lowercase")]
    enum Mood {
        Info,
    }
    #[derive(serde::Serialize)]
    struct Account {
        secret: u8,
    }
    struct NotSerializable;

    /// What a page sends while the component's file has a TypeScript error.
    #[test]
    fn values_that_are_not_checked() {
        let text = |value: &Value| matches!(value, Value::String(text) if text == "info");
        assert!(text(&crate::unchecked!("Badge", "tone", Mood::Info)));
        assert!(text(&crate::unchecked!("Badge", "tone", &Mood::Info)));
        assert!(text(&crate::unchecked!("Badge", "tone", Some(Mood::Info))));
        assert!(text(&crate::unchecked!("Badge", "tone", "info")));
        let list = crate::unchecked!("Badge", "tones", vec![Mood::Info]);
        assert!(matches!(&list, Value::Array(items) if text(&items[0])));
        assert!(matches!(
            crate::unchecked!("Badge", "count", 3),
            Value::Int(3)
        ));
        // Not by way of JSON, which has no elements.
        let node = crate::unchecked!("Badge", "icon", Node::Empty);
        assert!(!matches!(node, Value::String(_) | Value::Object(_)));
    }

    /// Checked, only the fields that the component declares are sent. So no field is sent when they are not known.
    #[test]
    fn a_struct_is_not_sent_unchecked() {
        let message = |made: fn() -> Value| {
            let stopped = std::panic::catch_unwind(made).expect_err("it is not sent");
            *stopped.downcast::<String>().unwrap()
        };
        for message in [
            message(|| crate::unchecked!("Card", "account", Account { secret: 1 })),
            message(|| crate::unchecked!("Card", "account", vec![Account { secret: 1 }])),
            message(|| crate::unchecked!("Card", "account", NotSerializable)),
        ] {
            assert!(
                message.starts_with("prop `account` of <Card> cannot be sent while"),
                "{message}"
            );
        }
    }
}
