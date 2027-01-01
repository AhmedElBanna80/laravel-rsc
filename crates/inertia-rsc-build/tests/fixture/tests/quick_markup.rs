//! The running app has the holes of before.rsx. With the templates of after.rsx it must draw what an app that was built from after.rsx
//! draws. In a file of its own: where the templates are is known once in each process.
use std::collections::BTreeMap;
use std::time::Duration;

use inertia_rsc::rust_rsc::{render_to_string, Node, Props};

// Here and not in the crate, which cases.rs also builds from folders without them.
inertia_rsc::rsx_mod!(after);
inertia_rsc::rsx_mod!(before);

const MADE: &str = concat!(env!("OUT_DIR"), "/rsx/");

async fn drawn(page: fn(u32, Option<&str>, &[&str], Props) -> Node) -> String {
    let rest = Props::new().with("className", "rest").with("href", "/a");
    render_to_string(page(7, Some("hint"), &["Ann", "", "Bo"], rest)).await
}

#[tokio::test]
async fn new_markup_goes_into_the_holes_of_the_running_app() {
    let file = std::env::temp_dir().join(format!("quick-markup-{}.json", std::process::id()));
    // SAFETY: the only test in this process, and nothing else reads the environment yet.
    unsafe { std::env::set_var("INERTIA_RSC_MARKUP", &file) };

    // Written by a release build, and a debug build draws the same.
    let wanted = drawn(after::page).await;
    assert_eq!(wanted.trim_end(), include_str!("after.txt").trim_end());
    let Ok(templates) = std::fs::read_to_string(format!("{MADE}markup.json")) else {
        // With INERTIA_RSC_QUICK=false, or in a release build.
        let code = std::fs::read_to_string(format!("{MADE}before.rs")).unwrap();
        assert!(!code.contains("quick"), "{code}");
        return;
    };
    let all: BTreeMap<String, Vec<String>> = serde_json::from_str(&templates).unwrap();
    let of = |name: &str| {
        all.iter()
            .find(|(module, _)| module.split(' ').next() == Some(name))
            .unwrap()
    };
    let ((old, _), (new, templates)) = (of("before"), of("after"));
    assert_eq!(
        old.split(' ').nth(1),
        new.split(' ').nth(1),
        "only the markup differs"
    );

    let wait = || std::thread::sleep(Duration::from_millis(15));
    let was = drawn(before::page).await;
    assert_ne!(was, wanted);

    let numbered: BTreeMap<_, _> = templates.iter().enumerate().collect();
    std::fs::write(
        &file,
        serde_json::to_string(&BTreeMap::from([(old, numbered)])).unwrap(),
    )
    .unwrap();
    wait();
    assert_eq!(drawn(before::page).await, wanted);

    // One that has not the same holes is not drawn.
    std::fs::write(
        &file,
        serde_json::to_string(&BTreeMap::from([(
            old,
            BTreeMap::from([(0, "[\"p\",[],[0]]")]),
        )]))
        .unwrap(),
    )
    .unwrap();
    wait();
    assert_eq!(drawn(before::page).await, was);
    std::fs::remove_file(&file).unwrap();
}
