//! A text that Vite gives to the running app. In a file of its own: where they are is known once in each process.
use std::time::Duration;

use inertia_rsc::{quick, quick_text, rust_rsc::Node};

#[test]
fn a_text_changes_while_the_app_runs() {
    let file = std::env::temp_dir().join(format!("quick-texts-{}.json", std::process::id()));
    // SAFETY: the only test in this process, and nothing else reads the environment yet.
    unsafe { std::env::set_var("INERTIA_RSC_TEXTS", &file) };
    let wait = || std::thread::sleep(Duration::from_millis(15));
    assert_eq!(quick("pages 1", 0, "old"), "old");

    std::fs::write(&file, r#"{"pages 1":{"0":"new"}}"#).unwrap();
    wait();
    assert_eq!(quick("pages 1", 0, "old"), "new");
    assert!(matches!(quick_text("pages 1", 0, "old"), Node::Text(text) if text == "new"));
    assert_eq!(quick("pages 1", 1, "other"), "other");
    assert_eq!(quick("pages 2", 0, "old"), "old", "its code is another one");

    std::fs::remove_file(&file).unwrap();
    wait();
    assert_eq!(quick("pages 1", 0, "old"), "old");
}
