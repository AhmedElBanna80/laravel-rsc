//! Compares the objects that an action takes and returns with the types that a client component
//! declares for them, while the app is compiled, and the names of an enum with the texts that a prop
//! takes. Only generated code uses these.
//!
//! `#[typescript]` writes down the [`Shape`] of a Rust struct, and the `.rsx` compiler that of the
//! component's type. Rust's own trait errors cannot name a field, so the two are compared in
//! constants, whose failure is an error with a text of our own.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::marker::PhantomData;
use std::sync::Arc;

use crate::actions::FormData;

/// What a value looks like in JSON.
#[derive(Debug, Clone, Copy)]
pub enum Shape {
    /// Not compared.
    Any,
    String,
    Number,
    Boolean,
    Form,
    /// One of these texts.
    Strings(&'static [&'static str]),
    Array(&'static Shape),
    Nullable(&'static Shape),
    /// Its name is for the message.
    Object(&'static str, &'static [Field]),
}

#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub name: &'static str,
    pub shape: Shape,
    /// Whoever reads the object cannot do without it.
    pub needed: bool,
    /// It is in every object that is sent. Only of the component: what serde leaves out counts as
    /// there, as in the type that ts-rs writes.
    pub always: bool,
}

/// How many objects may be in each other before what is inside is no longer compared. Types can
/// contain each other, and a constant cannot refer to itself. So each depth has its own.
#[derive(Debug)]
pub struct Under<Depth>(PhantomData<Depth>);
pub type Depth0 = ();
pub type Depth1 = Under<Depth0>;
pub type Depth2 = Under<Depth1>;
pub type Depth3 = Under<Depth2>;
pub type Depth4 = Under<Depth3>;
pub type Depth5 = Under<Depth4>;
pub type Depth6 = Under<Depth5>;

/// A Rust type whose shape is known.
#[diagnostic::on_unimplemented(
    message = "the fields of `{Self}` are not known, so it cannot be compared with the object that the client component declares",
    label = "an action takes or returns this type",
    note = "put `#[inertia_rsc::typescript]` above its `#[derive(...)]`, or declare it as `unknown` in the .tsx file"
)]
pub trait Described<Depth = Depth6> {
    const SHAPE: Shape;
}

/// A type in a client component's `.tsx` file.
pub trait Declared {
    const SHAPE: Shape;
}

macro_rules! described {
    ($shape:expr; $([$($letter:ident),*] $rust:ty),*) => {$(
        impl<Depth, $($letter),*> Described<Depth> for $rust { const SHAPE: Shape = $shape; }
    )*};
}
described!(Shape::String; [] String, [] char);
described!(Shape::Boolean; [] bool);
described!(Shape::Number; [] i8, [] i16, [] i32, [] i64, [] isize, [] u8, [] u16, [] u32, [] u64, [] usize, [] f32, [] f64);
described!(Shape::Form; [] FormData);
// A map and a tuple are not compared.
described!(Shape::Any; [] serde_json::Value, [K, V, S] HashMap<K, V, S>, [K, V] BTreeMap<K, V>);
described!(Shape::Any; [A] (A,), [A, B] (A, B), [A, B, C] (A, B, C), [A, B, C, D] (A, B, C, D));

macro_rules! lists {
    ($([$($letter:ident),*] $rust:ty),*) => {$(
        impl<Depth, T: Described<Depth>, $($letter),*> Described<Depth> for $rust {
            const SHAPE: Shape = Shape::Array(&T::SHAPE);
        }
    )*};
}
lists!([] Vec<T>, [S] HashSet<T, S>, [] BTreeSet<T>);
impl<Depth, T: Described<Depth>, const N: usize> Described<Depth> for [T; N] {
    const SHAPE: Shape = Shape::Array(&T::SHAPE);
}
impl<Depth, T: Described<Depth>> Described<Depth> for Option<T> {
    const SHAPE: Shape = Shape::Nullable(&T::SHAPE);
}
impl<Depth, T: Described<Depth>> Described<Depth> for Box<T> {
    const SHAPE: Shape = T::SHAPE;
}
impl<Depth, T: Described<Depth>> Described<Depth> for Arc<T> {
    const SHAPE: Shape = T::SHAPE;
}

/// `Probe::<T, _>::SHAPE` is that of a `Described` type, and otherwise `Any`: the constant of the
/// type itself goes before that of a trait.
#[derive(Debug)]
pub struct Probe<T, Depth>(PhantomData<(T, Depth)>);
impl<Depth, T: Described<Depth>> Probe<T, Depth> {
    pub const SHAPE: Shape = T::SHAPE;
}
pub trait Unknown {
    const SHAPE: Shape = Shape::Any;
}
impl<T, Depth> Unknown for Probe<T, Depth> {}

/// Who sends the value.
#[derive(Clone, Copy)]
enum Sender {
    Component,
    Action,
}

/// The message under construction. Constants cannot use `format!`.
#[derive(Debug, Clone, Copy)]
pub struct Text {
    bytes: [u8; 400],
    length: usize,
}

impl Text {
    const fn new() -> Self {
        Self {
            bytes: [0; 400],
            length: 0,
        }
    }

    /// What does not fit in is left out.
    const fn and(mut self, text: &str) -> Self {
        let text = text.as_bytes();
        if self.length + text.len() <= self.bytes.len() {
            let mut at = 0;
            while at < text.len() {
                self.bytes[self.length] = text[at];
                self.length += 1;
                at += 1;
            }
        }
        self
    }

    const fn as_str(&self) -> &str {
        match std::str::from_utf8(self.bytes.split_at(self.length).0) {
            Ok(text) => text,
            Err(_) => "an action does not fit its prop",
        }
    }
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}

const fn kind(shape: &Shape) -> &'static str {
    match shape {
        Shape::Any => "any value",
        Shape::String => "a string",
        Shape::Number => "a number",
        Shape::Boolean => "a boolean",
        Shape::Form => "a FormData",
        Shape::Strings(_) => "one of a few texts",
        Shape::Array(_) => "a list",
        Shape::Nullable(_) => "something that can be null",
        Shape::Object(..) => "an object",
    }
}

/// Why a value of the shape `from` cannot be read as `to`. `place` is the field it is in.
const fn misfit(from: &Shape, to: &Shape, sender: Sender, place: Text) -> Option<Text> {
    match (from, to) {
        (Shape::Any, _)
        | (_, Shape::Any)
        | (Shape::String, Shape::String)
        | (Shape::Strings(_), Shape::String)
        | (Shape::Number, Shape::Number)
        | (Shape::Boolean, Shape::Boolean)
        | (Shape::Form, Shape::Form) => None,
        // As with a prop: any text of Rust's goes where the component wants one of a few.
        (Shape::String, Shape::Strings(_)) if matches!(sender, Sender::Action) => None,
        // The compiler does not like long work.
        (Shape::Strings(sent), Shape::Strings(known)) if sent.len() * known.len() > 10_000 => None,
        (Shape::Strings(sent), Shape::Strings(known)) => {
            let mut at = 0;
            while at < sent.len() {
                let mut found = false;
                let mut other = 0;
                while other < known.len() {
                    found = found || same(sent[at], known[other]);
                    other += 1;
                }
                if !found {
                    let text = place.and("the text \"").and(sent[at]);
                    return Some(match sender {
                        Sender::Component => text.and("\" is not one that the action takes"),
                        Sender::Action => text.and("\" is not one that the component knows"),
                    });
                }
                at += 1;
            }
            None
        }
        (Shape::Array(from), Shape::Array(to)) | (Shape::Nullable(from), Shape::Nullable(to)) => {
            misfit(from, to, sender, place)
        }
        (Shape::Nullable(_), _) => Some(match sender {
            Sender::Component => {
                place.and("the component can send null, and the action does not take that")
            }
            Sender::Action => {
                place.and("the action can answer null, and the component does not expect that")
            }
        }),
        (_, Shape::Nullable(to)) => misfit(from, to, sender, place),
        (Shape::Object(_, sent), Shape::Object(name, read)) => {
            let rust = match (sender, from) {
                (Sender::Action, Shape::Object(rust, _)) => rust,
                _ => name,
            };
            let mut at = 0;
            while at < read.len() {
                let wanted = &read[at];
                // An absent `Option` is `None`, also when it is not marked in Rust.
                let needed = wanted.needed
                    && !(matches!(sender, Sender::Component)
                        && matches!(wanted.shape, Shape::Nullable(_) | Shape::Any));
                let place = place
                    .and("`")
                    .and(wanted.name)
                    .and("` of `")
                    .and(rust)
                    .and("`: ");
                let mut found = false;
                let mut other = 0;
                while other < sent.len() {
                    let given = &sent[other];
                    if same(given.name, wanted.name) {
                        found = true;
                        if needed && !given.always && matches!(sender, Sender::Component) {
                            return Some(
                                place
                                    .and("the component can leave it out, and the action needs it"),
                            );
                        }
                        // With `skip_serializing_if = "Option::is_none"` it is absent, not null.
                        let shape = match (sender, &given.shape) {
                            (Sender::Action, Shape::Nullable(inner)) if !given.always => inner,
                            (_, shape) => shape,
                        };
                        let inner = misfit(shape, &wanted.shape, sender, place);
                        if inner.is_some() {
                            return inner;
                        }
                    }
                    other += 1;
                }
                if needed && !found {
                    return Some(match sender {
                        Sender::Component => {
                            place.and("the action needs it, and the component does not send it")
                        }
                        Sender::Action => place
                            .and("the component needs it, and the action does not answer with it"),
                    });
                }
                at += 1;
            }
            None
        }
        _ => Some(match sender {
            Sender::Component => place
                .and("the component sends ")
                .and(kind(from))
                .and(", and the action takes ")
                .and(kind(to)),
            Sender::Action => place
                .and("the action answers with ")
                .and(kind(from))
                .and(", and the component expects ")
                .and(kind(to)),
        }),
    }
}

/// Stops the build when a prop that takes a few texts does not know a name of the enum.
pub const fn knows(place: &str, sent: &'static [&'static str], known: &'static [&'static str]) {
    let (sent, known) = (Shape::Strings(sent), Shape::Strings(known));
    if let Some(text) = misfit(&sent, &known, Sender::Action, Text::new().and(place)) {
        panic!("{}", text.as_str());
    }
}

/// Stops the build when the action cannot read what the component sends.
pub(crate) const fn takes<T: Described, D: Declared>() {
    if let Some(text) = misfit(&D::SHAPE, &T::SHAPE, Sender::Component, Text::new()) {
        panic!("{}", text.as_str());
    }
}

/// Stops the build when the component cannot read what the action answers.
pub(crate) const fn gives<T: Described, D: Declared>() {
    if let Some(text) = misfit(&T::SHAPE, &D::SHAPE, Sender::Action, Text::new()) {
        panic!("{}", text.as_str());
    }
}
