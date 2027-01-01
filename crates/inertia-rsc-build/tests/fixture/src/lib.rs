//! See ../resources/rsx/pages.rsx for the right uses and ../resources/wrong for
//! the wrong ones.
#![allow(dead_code, clippy::unused_async)]

use inertia_rsc::{action, ActionContext, FormData};

inertia_rsc::rsx_mod!(pub pages);

pub struct Venue {
    pub id: u32,
    pub name: &'static str,
    pub capacity: u32,
    pub waiting_list: Option<u16>,
    pub scores: Vec<f32>,
    pub tags: Vec<&'static str>,
    pub tone: &'static str,
}

// Ordinary structs. None can be serialized, and each has fields that the browser
// must not receive.
#[derive(Clone)]
pub struct Place {
    pub id: u64,
    pub name: String,
    pub tags: Vec<String>,
    pub owner_email: String,
}
pub struct Location {
    pub city: String,
    pub postal_code: &'static str,
    pub door_code: u16,
}
impl Detail {
    pub fn places(&self) -> &[Place] {
        &[]
    }
}
pub struct Detail {
    pub id: u32,
    pub display_name: String,
    pub address: Location,
    pub rating_count: Option<u32>,
    pub internal_cost: f64,
}

pub struct Style {
    pub tone: &'static str,
    pub size: Option<&'static str>,
}

/// Goes to a component as it is: each name is one that the component knows.
#[inertia_rsc::typescript]
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Info,
    #[serde(rename = "warning")]
    Careful,
}
pub struct MoodStyle {
    pub tone: Mood,
    pub size: Option<&'static str>,
}
/// What the macro writes about the old name is no warning: clippy refuses each in this repository.
#[inertia_rsc::typescript]
#[derive(Clone, Copy, serde::Serialize)]
pub enum Dated {
    Now,
    #[deprecated]
    Former,
}
/// Has a name that the components do not know.
#[inertia_rsc::typescript]
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Alarm {
    Info,
    Danger,
}
pub struct AlarmStyle {
    pub tone: Alarm,
    pub size: Option<&'static str>,
}

#[derive(serde::Serialize)]
pub struct Opening {
    pub day: &'static str,
    pub hours: (u8, u8),
}

#[action]
pub async fn sort(_cx: ActionContext, by: String) -> laravel::Result<u32> {
    Ok(by.len() as u32)
}
#[action]
pub async fn sort_in(_cx: ActionContext, _list: u32, by: Option<String>) -> laravel::Result<u32> {
    Ok(by.map_or(0, |by| by.len() as u32))
}
/// Takes fewer arguments than it is given, as TypeScript allows.
#[action]
pub async fn count_all(_cx: ActionContext) -> laravel::Result<u32> {
    Ok(1)
}
#[action]
pub async fn refresh(_cx: ActionContext) -> laravel::Result<()> {
    Ok(())
}
#[action]
pub async fn clear(_cx: ActionContext, _form: FormData) -> laravel::Result<()> {
    Ok(())
}
#[inertia_rsc::typescript]
#[derive(serde::Serialize)]
pub struct Found {
    pub tone: String,
    pub size: Size,
}
#[inertia_rsc::typescript]
#[derive(serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Large,
}

/// What `NoteForm` sends and gets, with other names in Rust, more fields, and fewer.
pub mod notes {
    use super::{action, ActionContext};
    use serde::{Deserialize, Serialize};

    #[inertia_rsc::typescript]
    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum Tone {
        Info,
        Warning,
    }
    #[inertia_rsc::typescript]
    #[derive(Deserialize)]
    pub struct Author {
        pub name: String,
        pub email: Option<String>,
        #[serde(default)]
        pub replies: Vec<Author>,
    }
    #[inertia_rsc::typescript]
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Draft {
        #[serde(rename = "title")]
        pub heading: String,
        pub max_length: u32,
        pub authors: Vec<Author>,
        pub body: Option<String>,
        #[serde(default)]
        pub pages: u8,
        #[serde(skip)]
        pub secret: String,
    }
    #[inertia_rsc::typescript]
    #[derive(Serialize)]
    pub struct Saved {
        pub id: i64,
        pub tone: Tone,
        pub note: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub pinned: Option<bool>,
        pub more: u8,
    }
    #[action]
    pub async fn save(_cx: ActionContext, draft: Draft) -> laravel::Result<Saved> {
        Ok(Saved {
            id: 1,
            tone: Tone::Info,
            note: draft.body,
            pinned: None,
            more: 0,
        })
    }

    // Types that contain each other, fields that are not there, and an answer of another kind of list.
    // The names that the generated code uses itself.
    #[inertia_rsc::typescript]
    #[derive(Serialize)]
    pub struct Field<T> {
        pub value: T,
    }
    #[inertia_rsc::typescript]
    #[derive(Serialize)]
    pub struct Shape {
        pub field: Field<String>,
    }
    #[inertia_rsc::typescript]
    #[derive(Serialize)]
    pub struct User {
        pub name: String,
        pub shape: Shape,
        pub comments: Vec<Comment>,
    }
    #[inertia_rsc::typescript]
    #[derive(Serialize)]
    pub struct Comment {
        pub author: Option<Box<User>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub pinned: Option<bool>,
        #[cfg(any())]
        pub missing: Missing,
    }
    #[action]
    pub async fn comments(_cx: ActionContext, _user: String) -> laravel::Result<[Comment; 2]> {
        unreachable!()
    }

    // Each of these differs from what `NoteForm` declares in one way.
    macro_rules! wrong {
        ($name:ident takes { $($taken:tt)* } gives { $($given:tt)* }) => {
            pub mod $name {
                #[allow(unused_imports)]
                use super::{action, ActionContext, Shade, Tone, Writer};
                #[inertia_rsc::typescript]
                #[derive(serde::Deserialize)]
                pub struct Draft { pub title: String, $($taken)* }
                #[inertia_rsc::typescript]
                #[derive(serde::Serialize)]
                pub struct Saved { pub id: i64, pub note: Option<String>, $($given)* }
                #[action]
                pub async fn save(_cx: ActionContext, _draft: Draft) -> laravel::Result<Saved> {
                    unreachable!()
                }
            }
        };
    }
    wrong!(unsent takes { pub place: String } gives { pub tone: Tone });
    wrong!(left_out takes { pub body: String } gives { pub tone: Tone });
    wrong!(other_type takes { #[serde(rename = "maxLength")] pub max_length: String } gives { pub tone: Tone });
    wrong!(deeper takes { pub authors: Vec<Writer> } gives { pub tone: Tone });
    wrong!(unanswered takes {} gives {});
    wrong!(null_answer takes {} gives { pub tone: Tone, pub pinned: Option<bool> });
    wrong!(other_text takes {} gives { pub tone: Shade });

    #[inertia_rsc::typescript]
    #[derive(Deserialize)]
    pub struct Writer {
        pub name: String,
        pub email: String,
    }
    #[inertia_rsc::typescript]
    #[derive(Serialize)]
    pub enum Shade {
        Dark,
    }
}
#[action]
pub async fn find(_cx: ActionContext, _id: u32) -> laravel::Result<Option<Found>> {
    Ok(None)
}
#[action]
pub async fn sort_number(_cx: ActionContext, _by: u32) -> laravel::Result<u32> {
    Ok(1)
}
#[action]
pub async fn sort_text(_cx: ActionContext, by: String) -> laravel::Result<String> {
    Ok(by)
}

pub async fn places(waits: bool) -> laravel::Result<Vec<Place>> {
    if waits {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    Ok(vec![Place {
        id: 1,
        name: "$Kasteel".into(),
        tags: vec![],
        owner_email: "owner@example.test".into(),
    }])
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use inertia_rsc::props::{ts, Accepts};
    use inertia_rsc::rust_rsc::{self, Value};
    use inertia_rsc::Node;

    use super::*;

    fn flight(node: Node) -> String {
        let render = rust_rsc::render_to_string(node);
        render.now_or_never().expect("nothing to wait for")
    }

    fn has(flight: &str, expected: &[&str]) {
        for text in expected {
            assert!(flight.contains(text), "missing {text} in {flight}");
        }
    }

    fn venue() -> Venue {
        Venue {
            id: 7,
            name: "Kasteel",
            capacity: 180,
            waiting_list: None,
            scores: vec![4.8, 5.0],
            tags: vec!["lake"],
            tone: "info",
        }
    }

    #[test]
    fn props_arrive_as_written() {
        has(
            &flight(pages::demo_page(&venue())),
            &[
                r#"{"name":"Kasteel"}"#,
                r#"{"name":"Kasteel (again)"}"#,
                r#"{"label":"Plain"}"#,
                r#"{"label":"Capacity","count":180,"tone":"warning"}"#,
                r#"{"label":"Waiting list","count":"$undefined","hidden":true}"#,
                r#"{"label":"Literal","count":3,"hidden":true,"tone":"info"}"#,
                r#"{"scores":[4.8,5],"best":4.8}"#,
                r#"{"scores":[1,2,3],"best":5}"#,
                r#"{"scores":[4.5,5],"best":null}"#,
                r#"{"venue":{"id":7,"name":"Kasteel","tags":["garden"]},"zoom":12}"#,
                r#"{"venue":{"id":7,"name":"Kasteel","tags":["lake"]},"zoom":3}"#,
                r#""title":"Details""#,
                r#"{"text":"new"}"#,
                r#"{"data":{"day":"Saturday","hours":[10,18]}}"#,
            ],
        );
    }

    #[tokio::test]
    async fn a_promise_is_followed_by_its_value() {
        for waits in [false, true] {
            let flight = rust_rsc::render_to_string(pages::promises(waits)).await;
            has(
                &flight,
                &[
                    // The app's own fallback is shown, so there is no other boundary inside it.
                    "\n2:[\"$\",\"$L3\",null,{\"venues\":\"$@4\",\"best\":\"$@5\"",
                    "\n4:[{\"id\":1,\"name\":\"$$Kasteel\",\"tags\":[]}]\n",
                    "\n5:null\n",
                    ":12\n",
                    ":\"warning\"\n",
                    ":[\"$\",\"b\",null,{\"children\":\"Windy\"}]\n",
                    ":[1,2]\n",
                ],
            );
            assert!(!flight.contains("owner@"), "{flight}");
        }
    }

    #[tokio::test]
    async fn a_boundary_with_something_to_show_stays() {
        let flight = rust_rsc::render_to_string(pages::promise_with_a_fallback()).await;
        has(&flight, &["\"fallback\":\"own\""]);
        let flight = rust_rsc::render_to_string(pages::promise_without_suspense()).await;
        has(&flight, &["\"fallback\":null"]);
    }

    #[test]
    fn a_struct_sends_only_what_the_component_declares() {
        let place = |id, name: &str| Place {
            id,
            name: name.into(),
            tags: vec!["park".into()],
            owner_email: "owner@example.test".into(),
        };
        let detail = Detail {
            id: 9,
            display_name: "Kasteel".into(),
            address: Location {
                city: "Gent".into(),
                postal_code: "9000",
                door_code: 4711,
            },
            rating_count: Some(12),
            internal_cost: 1250.5,
        };
        let similar = vec![place(2, "Two"), place(3, "Three")];
        let flight = flight(pages::card_page(&detail, similar, Some(&place(1, "One"))));
        let detail = r#""detail":{"id":9,"displayName":"Kasteel","address":{"city":"Gent","postalCode":"9000"},"ratingCount":12}"#;
        let two = r#"{"id":2,"name":"Two","tags":["park"]}"#;
        let three = r#"{"id":3,"name":"Three","tags":["park"]}"#;
        let one = r#"{"id":1,"name":"One","tags":["park"]}"#;
        has(
            &flight,
            &[
                &format!(r#"{{{detail},"similar":[{two},{three}],"previous":{one},"next":null}}"#),
                &format!(r#"{{{detail},"similar":[{two}],"next":{two}}}"#),
            ],
        );
        for secret in ["owner", "4711", "1250.5", "internal", "door"] {
            assert!(!flight.contains(secret), "{secret} was sent");
        }
    }

    #[test]
    fn a_prop_can_borrow_from_a_value_made_on_the_spot() {
        let venues = || {
            vec![Place {
                id: 1,
                name: "One".into(),
                tags: vec![],
                owner_email: String::new(),
            }]
        };
        has(
            &flight(pages::borrowed_page(venues)),
            &[r#"{"id":1,"name":"One","tags":[]}"#],
        );
    }

    #[test]
    fn actions_are_accepted_as_functions() {
        let flight = flight(pages::actions_page());
        for name in ["onChange", "onClear", "onClose"] {
            let action = format!("\"{name}\":\"rsc-action-");
            assert!(flight.contains(&action), "no {name} in {flight}");
        }
    }

    #[test]
    fn mixed_types_that_may_be_null() {
        has(
            &flight(pages::panel_page("info", vec!["warning"])),
            &[
                r#""tones":["warning"],"extra":1"#,
                r#""extra":null"#,
                r#""extra":"x""#,
            ],
        );
    }

    /// The name that is sent is the one that serde writes, and TypeScript has it too.
    #[test]
    fn the_names_of_an_enum_are_those_of_serde() {
        #[inertia_rsc::typescript]
        #[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        #[allow(non_camel_case_types)]
        enum Kind {
            r#type,
            TwoWords,
            #[serde(alias = "former")]
            Now,
            #[cfg(test)]
            #[rustfmt::skip]
            #[serde(rename = "Only In-Tests",)]
            InTests,
            #[cfg(not(test))]
            Never,
        }
        // What stays of it is an enum without a name, and it compiles as before.
        #[inertia_rsc::typescript]
        #[derive(serde::Serialize)]
        enum Nothing {
            #[cfg(not(test))]
            Gone,
        }
        #[inertia_rsc::typescript]
        #[derive(Clone, Copy, serde::Serialize)]
        enum Level<const N: usize> {
            Low,
        }
        fn sent<T: Accepts<ts::string>>(value: T) -> (String, &'static [&'static str]) {
            let Value::String(text) = value.into_value() else {
                panic!("no text");
            };
            (text.to_string(), T::TEXTS)
        }
        let all = ["type", "two_words", "now", "Only In-Tests"];
        for (kind, name) in [Kind::r#type, Kind::TwoWords, Kind::Now, Kind::InTests]
            .into_iter()
            .zip(all)
        {
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
            assert_eq!(sent(kind), (name.to_string(), &all[..]));
            let borrowed: &Kind = &kind;
            assert_eq!(sent(borrowed), sent(kind));
        }
        assert_eq!(sent(Level::<3>::Low).0, "Low");
        assert!(<Nothing as Accepts<ts::string>>::TEXTS.is_empty());
        let typed =
            <Kind as inertia_rsc::ts_rs::TS>::inline(&inertia_rsc::ts_rs::Config::default());
        assert_eq!(typed, r#""type" | "two_words" | "now" | "Only In-Tests""#);
    }

    #[test]
    fn an_enum_goes_as_its_name() {
        has(
            &flight(pages::mood_page(crate::Mood::Careful)),
            &[
                r#""label":"plain","tone":"warning""#,
                r#""label":"maybe","tone":"warning""#,
                r#""label":"Careful","tone":"info""#,
                r#""style":{"tone":"warning""#,
                r#""tones":["info","warning"]"#,
                r#"["$","$L4",null,{"tone":"warning"}]"#,
            ],
        );
    }

    #[test]
    #[should_panic(expected = "allows only [\"info\", \"warning\"]")]
    fn a_text_in_an_object_is_checked_too() {
        pages::panel_page("danger", vec![]);
    }

    #[test]
    #[should_panic(expected = "allows only [\"info\", \"warning\"]")]
    fn a_text_in_a_list_is_checked_too() {
        pages::panel_page("info", vec!["danger"]);
    }

    #[test]
    #[should_panic(expected = "allows only [\"info\", \"warning\"]")]
    fn a_text_outside_the_set_is_noticed_in_development() {
        pages::tone_page("danger");
    }

    #[test]
    #[should_panic(expected = "a browser would round the number 9007199254740993")]
    fn a_number_that_would_be_rounded_is_refused() {
        flight(pages::number_page(9_007_199_254_740_991));
        pages::number_page(9_007_199_254_740_993);
    }

    #[tokio::test]
    async fn an_error_names_the_component_its_line_and_what_is_around_it() {
        let source = include_str!("../resources/rsx/pages.rsx");
        let line = |tag: &str| 1 + source.lines().position(|line| line.contains(tag)).unwrap();
        let options = inertia_rsc::rust_rsc::RenderOptions::new().dev(true);
        let flight = inertia_rsc::rust_rsc::render_to_string_with(pages::fails(), options).await;
        let message = format!(
            r#""message":"no row 7\n    in Inner (pages.rsx:{})\n    in Outer (pages.rsx:{})\n    in fails (pages.rsx:{})""#,
            line("<Inner id"),
            line("<Outer />"),
            line("<Outer />")
        );
        assert!(flight.contains(&message), "{message} in {flight}");
    }
}
