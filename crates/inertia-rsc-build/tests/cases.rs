//! Are wrong props refused, with a message that says what is wrong and where?
//! The components are in `fixture/`. `js/test/props.test.mjs` keeps their
//! `client-props.json` up to date.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use inertia_rsc_build::{compile, Compiler, Manifest};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture")
}

/// The message of the `.rsx` compiler for one element.
fn refused(element: &str) -> String {
    let text = fs::read_to_string(fixture().join("resources/js/client-props.json")).unwrap();
    let source = format!("fn page() -> Node {{\n    {element}\n}}");
    let error = compile(&source, &Manifest::parse(&text).unwrap()).unwrap_err();
    assert_eq!((error.line, error.column), (2, 5), "{error}");
    error.message
}

#[test]
fn names_and_missing_props() {
    let message = refused("<FavoriteButton title={name} />");
    assert_eq!(
        message,
        "<FavoriteButton> has no prop `title`. Its props are: name: string"
    );
    let cases = [
        (
            "<FavoriteButton />",
            "<FavoriteButton> is missing its required prop `name`",
        ),
        (
            "<FavoriteButton name=\"x\">text</FavoriteButton>",
            "<FavoriteButton> does not take children",
        ),
        (
            "<Dialog title=\"x\" />",
            "<Dialog> is missing its required prop `children`",
        ),
        (
            "<Badge label=\"x\" tone=\"danger\" />",
            "prop `tone` of <Badge> must be one of \"info\" | \"warning\", not \"danger\"",
        ),
        (
            "<SortMenu options={[\"a\"]} />",
            "<SortMenu> is missing its required prop `onChange`",
        ),
        (
            "<Panel style={s}><b>x</b></Panel>",
            "the children of <Panel> are declared as string, so it cannot have elements in it",
        ),
        (
            "<Calendar />",
            "<Calendar> cannot be used in an .rsx file: its required prop `day` is a Date",
        ),
        (
            "<Calendar format={f} />",
            "prop `format` of <Calendar> is a function that answers at once",
        ),
    ];
    for (element, expected) in cases {
        let message = refused(element);
        assert!(message.starts_with(expected), "{element}: {message}");
    }
}

/// One build finds them all, each on its own line.
#[test]
fn types() {
    all_reported("check", "wrong", 22);
}

/// The objects of actions, and the names of enums, are compared in constants, which `cargo check` does not compute.
#[test]
fn objects_of_actions() {
    all_reported("build", "wrong_actions", 13);
}

/// An action can be written after the component that imports it, whatever the page gives to that component.
#[test]
fn a_component_with_a_typescript_error_stops_no_build() {
    let build = Command::new(env!("CARGO"))
        .args(["build", "-p", "prop-cases", "--color", "never"])
        .env("PROP_CASES", "unchecked")
        .output()
        .unwrap();
    let output = String::from_utf8(build.stderr).unwrap();
    assert!(build.status.success(), "{output}");
    let warning = "what <VenueMap> is given is not checked, because of an error in its file";
    assert!(output.contains(warning), "{output}");
    let unnamed = "resources/unchecked/pages.rsx:";
    let found = output.lines().filter(|line| line.contains(unnamed));
    let found: Vec<&str> = found.collect();
    assert!(
        found.len() == 1 && found[0].contains("<img> has no `alt`"),
        "{output}"
    );
}

fn all_reported(command: &str, folder: &str, expected_cases: usize) {
    let file = format!("resources/{folder}/pages.rsx");
    let source = fs::read_to_string(fixture().join(file)).unwrap();
    let build = Command::new(env!("CARGO"))
        .args([command, "--quiet", "-p", "prop-cases", "--color", "never"])
        .env("PROP_CASES", folder)
        .output()
        .unwrap();
    let output = String::from_utf8(build.stderr).unwrap();
    assert!(!build.status.success());

    let errors: Vec<&str> = output.split("\nerror").collect();
    let mut problems = Vec::new();
    let mut cases = 0;
    for (at, line) in source.lines().enumerate() {
        let Some(expected) = line.strip_prefix("// expect: ") else {
            continue;
        };
        cases += 1;
        let place = format!("/pages.rs:{}:", at + 2);
        let found = errors.iter().any(|error| {
            error.contains(&place) && expected.split(" | ").all(|text| error.contains(text))
        });
        if !found {
            problems.push(format!("line {}: {expected}", at + 2));
        }
    }
    assert_eq!(cases, expected_cases);
    assert!(
        problems.is_empty(),
        "not reported:\n{}\n\n{output}",
        problems.join("\n")
    );
}

/// Folders are compiled to folders, and those that start with `_` are left alone.
#[test]
fn files_in_folders() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("folders");
    let _ = fs::remove_dir_all(&folder);
    let (source, out) = (folder.join("rsx"), folder.join("out"));
    for name in [
        "page.rsx",
        ".#page.broken.rsx",
        "venues/parts/card.rsx",
        "_notes/broken.rsx",
    ] {
        let file = source.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(
            file,
            if name.contains("broken") {
                "= <p"
            } else {
                "fn f() {}"
            },
        )
        .unwrap();
    }
    fs::create_dir_all(&out).unwrap();
    Compiler::new(&source).run_to(&out).unwrap();
    let out = out.join("rsx");
    assert!(out.join("page.rs").exists() && out.join("venues/parts/card.rs").exists());
    assert!(!out.join("_notes").exists());

    // A file that is gone is no longer found.
    fs::remove_file(source.join("page.rsx")).unwrap();
    Compiler::new(&source).run_to(&folder.join("out")).unwrap();
    assert!(!out.join("page.rs").exists());

    fs::create_dir(source.join("guest-book")).unwrap();
    fs::write(source.join("guest-book/page.rsx"), "").unwrap();
    let error = Compiler::new(&source).run_to(&out).unwrap_err().to_string();
    assert!(
        error.contains("`guest-book` cannot be the name of a Rust module"),
        "{error}"
    );
}

#[test]
fn a_component_file_that_changed_is_noticed() {
    let folder = env::temp_dir().join(format!("inertia-rsc-stale-{}", std::process::id()));
    let components = folder.join("components");
    fs::create_dir_all(&components).unwrap();
    fs::create_dir_all(folder.join("rsx")).unwrap();
    let build = || {
        let compiler = Compiler::new(folder.join("rsx")).client_dir(&components);
        compiler.run_to(&folder).map_err(|error| error.to_string())
    };
    let props = folder.join("client-props.json");
    assert!(build()
        .unwrap_err()
        .contains("client-props.json does not exist. Run `npx inertia-rsc props`"));

    // The hash of an empty file.
    let inputs = r#"{"components/A.tsx": "cbf29ce484222325"}"#;
    let text = format!(r#"{{"format": 1, "build": "b", "inputs": {inputs}, "components": {{}}}}"#);
    fs::write(&props, &text).unwrap();
    fs::write(components.join("A.tsx"), "").unwrap();
    build().unwrap();

    fs::write(components.join("B.tsx"), "").unwrap();
    assert!(build()
        .unwrap_err()
        .contains("out of date: components/B.tsx is new"));
    fs::remove_file(components.join("B.tsx")).unwrap();
    fs::write(components.join("A.tsx"), "x").unwrap();
    assert!(build()
        .unwrap_err()
        .contains("out of date: components/A.tsx has changed"));
    fs::remove_file(components.join("A.tsx")).unwrap();
    assert!(build()
        .unwrap_err()
        .contains("out of date: components/A.tsx is gone"));
    fs::write(&props, text.replace("\"format\": 1", "\"format\": 9")).unwrap();
    assert!(build().unwrap_err().contains("it has format 9"));
    fs::remove_dir_all(&folder).unwrap();
}
