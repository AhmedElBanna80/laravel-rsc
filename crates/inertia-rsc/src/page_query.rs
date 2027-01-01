//! Addresses with a query, from the struct that the page reads: see `#[page_query]`.
//!
//! ```
//! #[inertia_rsc::page_query("/blog/{type}/{post:slug}")]
//! struct Comments {
//!     #[default = 1]
//!     page: u32,
//! }
//! let second = Comments { page: 2 };
//! assert_eq!(second.href("news", "a b"), "/blog/news/a%20b?page=2");
//! ```
//!
//! A wrong name, a wrong type and a forgotten parameter do not compile:
//!
//! ```
//! # #[inertia_rsc::page_query("/films/{film}")]
//! # struct Reviews { #[default = 1] page: u32 }
//! Reviews { page: 2, ..Default::default() }.href(7);
//! ```
//!
//! ```compile_fail,E0560
//! # #[inertia_rsc::page_query("/films/{film}")]
//! # struct Reviews { #[default = 1] page: u32 }
//! Reviews { pages: 2, ..Default::default() };
//! ```
//!
//! ```compile_fail,E0308
//! # #[inertia_rsc::page_query("/films/{film}")]
//! # struct Reviews { #[default = 1] page: u32 }
//! Reviews { page: "2" };
//! ```
//!
//! ```compile_fail,E0061
//! # #[inertia_rsc::page_query("/films/{film}")]
//! # struct Reviews { #[default = 1] page: u32 }
//! Reviews { page: 2 }.href();
//! ```

use std::any::type_name;
use std::fmt::Display;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::typescript::Types;

/// One for each `#[page_query]` of the app.
#[doc(hidden)]
pub struct PageQuery {
    /// The route: `/films/{film}`.
    pub path: &'static str,
    /// Its TypeScript type, which this also adds to the others.
    pub typed: fn(&mut Types) -> String,
    /// Writes the address of the defaults, which fails when a field cannot be in an address.
    pub try_it: fn(),
    /// Made while its crate is compiled as a test, as each `LinkTo` is.
    pub in_test: bool,
    pub module: &'static str,
    pub name: &'static str,
}
inventory::collect!(PageQuery);

/// What `#[derive(Default)]` would make has 0 for `#[default = 1]`.
#[doc(hidden)]
#[must_use]
pub fn empty_query<T: DeserializeOwned>() -> T {
    serde_json::from_str("{}").expect("each field has a fallback, or the macro refuses it")
}

/// Finds a field that cannot be in an address, if its default shows that.
#[doc(hidden)]
pub fn try_query<T: Serialize + Default>() {
    for (name, value) in fields(&T::default()) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| drop(text::<T>(&name, item))),
            value => drop(text::<T>(&name, &value)),
        }
    }
}

/// The address of `path`, whose `{…}` are `parameters`. What is equal to the default is left out, because Laravel reads it so.
#[doc(hidden)]
#[must_use]
pub fn page_address<T: Serialize + Default>(
    path: &str,
    parameters: &[&dyn Display],
    query: &T,
) -> String {
    let mut address = String::new();
    let mut parameters = parameters.iter();
    for (at, part) in path.split(['{', '}']).enumerate() {
        if at % 2 == 0 {
            address.push_str(part);
        } else if let Some(parameter) = parameters.next() {
            encode(&parameter.to_string(), &mut address);
        }
    }
    let defaults = fields(&T::default());
    let changed = fields(query)
        .into_iter()
        .filter(|(name, value)| defaults.get(name) != Some(value));
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (name, value) in changed {
        match value {
            Value::Array(items) => {
                let items = items.iter().map(|item| text::<T>(&name, item));
                pairs.extend(items.map(|item| (format!("{name}[]"), item)));
            }
            value => {
                let value = text::<T>(&name, &value);
                pairs.push((name, value));
            }
        }
    }
    // Laravel reads a blank one as the default.
    pairs.retain(|(_, value)| !value.is_empty());
    if !pairs.is_empty() {
        address.push('?');
        address.push_str(&serde_urlencoded::to_string(pairs).expect("only texts"));
    }
    address
}

fn fields<T: Serialize>(query: &T) -> Map<String, Value> {
    // Not `to_value`: that makes 0.10000000149011612 of an `f32` of 0.1.
    let json = serde_json::to_string(query).expect("a struct with simple fields");
    match serde_json::from_str(&json) {
        Ok(Value::Object(fields)) => fields,
        _ => panic!("{} is no struct with named fields", type_name::<T>()),
    }
}

/// As Laravel reads it.
fn text<T>(name: &str, value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::Array(_) | Value::Object(_) => panic!(
            "`{name}` of {} cannot be in an address: only numbers, texts, bools, enums without data, and lists of these",
            type_name::<T>()
        ),
    }
}

/// One segment of a path.
fn encode(text: &str, address: &mut String) {
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                address.push(char::from(byte));
            }
            _ => address.push_str(&format!("%{byte:02X}")),
        }
    }
}
