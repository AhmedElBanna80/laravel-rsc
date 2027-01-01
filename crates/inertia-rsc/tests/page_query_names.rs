//! A field of a `#[page_query]` has one name: in the address, for Laravel, and in TypeScript, which ts-rs writes.
use inertia_rsc::page_query;
use inertia_rsc::ts_rs::{Config, TS};
use laravel::prelude::*;

// Written as rustfmt breaks a long line, with a comma at the end. ts-rs alone would then forget the whole attribute.
#[page_query("/")]
#[serde(rename_all = "camelCase",)]
#[rustfmt::skip]
struct Names {
    #[default]
    two_words: u32,
    #[default]
    #[serde(rename = "p",)]
    page: u32,
    #[default]
    #[serde(rename = "s", alias = "sorted")]
    sort: u32,
    #[default]
    #[serde(alias = "length", rename = "l",)]
    longest: u32,
}

#[test]
fn typescript_has_the_names_of_the_address() {
    let names = Names {
        two_words: 1,
        page: 2,
        sort: 3,
        longest: 4,
    };
    assert_eq!(names.href(), "/?twoWords=1&p=2&s=3&l=4");
    let typed = Names::inline(&Config::default());
    for name in ["twoWords", "p", "s", "l"] {
        assert!(
            typed.contains(&format!("{name}: ")) || typed.contains(&format!("{name}?: ")),
            "{name} in {typed}"
        );
    }
    assert!(
        !typed.contains("page") && !typed.contains("sort"),
        "{typed}"
    );
}
