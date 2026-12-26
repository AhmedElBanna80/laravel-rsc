//! PROTOTYPE. See ../README.md.
rust_rsc_jsx::rsx_mod!(pub pages);

#[cfg(test)]
mod tests {
    use crate::pages::{demo_page, Venue};

    /// The correct page compiles, and the values arrive in the output as written.
    #[test]
    fn props_reach_the_output() {
        let venue = Venue { id: 7, name: "Kasteel Ter Hooie", capacity: 180, waiting_list: None, scores: vec![4.5, 5.0], tags: vec!["lake"] };
        let flight = futures::executor::block_on(rust_rsc::render_to_string(demo_page(&venue)));
        println!("{flight}");
        for expected in [
            r#"{"name":"Kasteel Ter Hooie"}"#,
            r#"{"name":"Kasteel Ter Hooie (again)"}"#,
            r#"{"label":"Plain"}"#,
            r#"{"label":"Capacity","count":180,"tone":"warning"}"#,
            r#"{"label":"Waiting list","count":"$undefined","hidden":true}"#,
            r#"{"label":"Literal","count":3,"hidden":true}"#,
            r#"{"scores":[4.5,5],"best":4.5}"#,
            r#"{"scores":[1,2,3],"best":5}"#,
            r#"{"scores":[4.5,5],"best":null}"#,
            r#"{"venue":{"id":7,"name":"Kasteel Ter Hooie","tags":["garden","castle"]},"zoom":12}"#,
            r#""title":"Details""#,
            r#"{"text":"new"}"#,
            r#"{"data":{"day":"Saturday","hours":[10,18]}}"#,
        ] {
            assert!(flight.contains(expected), "missing {expected}");
        }
    }

    /// EXPERIMENT (struct copy). Existing Rust structs are passed as they are;
    /// only the fields the .tsx file declares arrive.
    #[test]
    fn structs_are_copied_field_by_field() {
        use crate::pages::{card_page, demo_page, Detail, Location, Place, Venue};
        let place = |id, name: &str| Place { id, name: name.into(), tags: vec!["park".into()], owner_email: "owner@example.test".into() };
        let detail = Detail {
            id: 9,
            display_name: "Kasteel".into(),
            address: Location { city: "Gent".into(), postal_code: "9000", door_code: 4711 },
            rating_count: Some(12),
            internal_cost: 1250.5,
        };
        let before = place(1, "Before");
        let flight = futures::executor::block_on(rust_rsc::render_to_string(card_page(&detail, vec![place(2, "Two"), place(3, "Three")], Some(&before))));
        println!("{flight}");
        let d = r#""detail":{"id":9,"displayName":"Kasteel","address":{"city":"Gent","postalCode":"9000"},"ratingCount":12}"#;
        let two = r#"{"id":2,"name":"Two","tags":["park"]}"#;
        let three = r#"{"id":3,"name":"Three","tags":["park"]}"#;
        for expected in [
            format!(r#"{{{d},"similar":[{two},{three}],"previous":{{"id":1,"name":"Before","tags":["park"]}},"next":null}}"#),
            format!(r#"{{{d},"similar":[{two}],"next":{two}}}"#),
        ] {
            assert!(flight.contains(&expected), "missing {expected}");
        }
        for secret in ["owner@example.test", "4711", "1250.5", "internal", "door", "owner"] {
            assert!(!flight.contains(secret), "{secret} was sent to the browser");
        }

        let venue = Venue { id: 7, name: "Kasteel Ter Hooie", capacity: 180, waiting_list: None, scores: vec![4.5, 5.0], tags: vec!["lake"] };
        let flight = futures::executor::block_on(rust_rsc::render_to_string(demo_page(&venue)));
        assert!(flight.contains(r#"{"venue":{"id":7,"name":"Kasteel Ter Hooie","tags":["lake"]},"zoom":3}"#), "{flight}");
    }
}
