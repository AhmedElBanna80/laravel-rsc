//! PROTOTYPE. The types that let the Rust compiler check a value passed from an
//! `.rsx` file against the TypeScript type a client component declares.
//!
//! The `.rsx` compiler wraps every client component prop in a call such as
//! `Prop::<ts::string>::required(value)`. The call only compiles when the value's
//! Rust type implements `Accepts<ts::string>`.
pub use rust_rsc;

use std::borrow::Cow;

use rust_rsc::{Node, Value};

/// Stand-ins for TypeScript types. They are never constructed.
#[allow(non_camel_case_types)]
pub mod ts {
    use std::marker::PhantomData;

    pub struct string;
    pub struct number;
    pub struct boolean;
    /// `any`, `unknown` and mixed unions: any serializable value, shape unchecked.
    pub struct json;
    /// `ReactNode`.
    pub struct node;
    pub struct Array<T>(PhantomData<T>);
    /// `T | null`
    pub struct Nullable<T>(PhantomData<T>);
    /// An optional field of an object: `field?: T`
    pub struct Optional<T>(PhantomData<T>);
}

/// "A Rust value of this type may be sent where TypeScript expects `Ts`."
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be passed to a client component prop of TypeScript type `{Ts}`",
    label = "the client component declares this as `{Ts}`",
    note = "client component props are declared in the component's .tsx file"
)]
pub trait Accepts<Ts> {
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
accepts!(ts::number: i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);
accepts!(ts::boolean: bool);
accepts!(ts::node: Node);

impl<T: serde::Serialize> Accepts<ts::json> for T {
    fn into_value(self) -> Value {
        Value::json(&self)
    }
}

impl<Ts, T: Accepts<Ts>> Accepts<ts::Array<Ts>> for Vec<T> {
    fn into_value(self) -> Value {
        Value::Array(self.into_iter().map(Accepts::into_value).collect())
    }
}
impl<Ts, T: Accepts<Ts> + Clone> Accepts<ts::Array<Ts>> for &[T] {
    fn into_value(self) -> Value {
        Value::Array(self.iter().cloned().map(Accepts::into_value).collect())
    }
}
impl<Ts, T: Accepts<Ts> + Clone> Accepts<ts::Array<Ts>> for &Vec<T> {
    fn into_value(self) -> Value {
        Value::Array(self.iter().cloned().map(Accepts::into_value).collect())
    }
}
impl<Ts, T: Accepts<Ts>, const N: usize> Accepts<ts::Array<Ts>> for [T; N] {
    fn into_value(self) -> Value {
        Value::Array(self.into_iter().map(Accepts::into_value).collect())
    }
}

impl<Ts, T: Accepts<Ts>> Accepts<ts::Nullable<Ts>> for Option<T> {
    fn into_value(self) -> Value {
        self.map_or(Value::Null, Accepts::into_value)
    }
}
impl<Ts, T: Accepts<Ts>> Accepts<ts::Optional<Ts>> for Option<T> {
    fn into_value(self) -> Value {
        self.map_or(Value::Undefined, Accepts::into_value)
    }
}

/// How a value for an optional (`prop?: T`) or nullable (`T | null`) prop was
/// written: as the plain value, or as an `Option`. `Kind` is worked out by the
/// compiler; it exists so the two implementations do not overlap.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be passed to a client component prop of TypeScript type `{Ts}` (optional or nullable)",
    label = "the client component declares this as `{Ts}`, so pass that or an `Option` of it",
    note = "client component props are declared in the component's .tsx file"
)]
pub trait MaybeAccepts<Ts, Kind> {
    fn into_value_or(self, none: Value) -> Value;
}
pub struct Plain;
pub struct Opt;

impl<Ts, T: Accepts<Ts>> MaybeAccepts<Ts, Plain> for T {
    fn into_value_or(self, _none: Value) -> Value {
        self.into_value()
    }
}
impl<Ts, T: Accepts<Ts>> MaybeAccepts<Ts, Opt> for Option<T> {
    fn into_value_or(self, none: Value) -> Value {
        self.map_or(none, Accepts::into_value)
    }
}

/// EXPERIMENT (struct copy). An object prop that may be absent has to be
/// written as an `Option`; this is how the generated code looks inside it.
pub fn option_ref<A: Absent>(value: &A) -> Option<&A::Inner> {
    value.option_ref()
}

#[diagnostic::on_unimplemented(
    message = "an object prop that may be absent must be passed as an `Option`, not as `{Self}`",
    label = "write `Some(value)`, or pass an `Option`",
    note = "the client component declares this prop as optional or nullable in its .tsx file"
)]
pub trait Absent {
    type Inner;
    fn option_ref(&self) -> Option<&Self::Inner>;
}
impl<T> Absent for Option<T> {
    type Inner = T;
    fn option_ref(&self) -> Option<&T> {
        self.as_ref()
    }
}
impl<A: Absent> Absent for &A {
    type Inner = A::Inner;
    fn option_ref(&self) -> Option<&A::Inner> {
        (**self).option_ref()
    }
}

/// One prop of TypeScript type `Ts`. The generated code calls
/// `Prop::<ts::string>::required(value)`. The value's type is worked out from
/// the argument, so a mismatch is reported on the value itself, at its
/// position in the `.rsx` file.
pub struct Prop<Ts>(std::marker::PhantomData<Ts>);

impl<Ts> Prop<Ts> {
    /// A prop that must be given.
    pub fn required<T: Accepts<Ts>>(value: T) -> Value {
        value.into_value()
    }

    /// A prop that may be left out or null. `none` is what `None` becomes.
    pub fn maybe<Kind, T: MaybeAccepts<Ts, Kind>>(value: T, none: Value) -> Value {
        value.into_value_or(none)
    }
}
