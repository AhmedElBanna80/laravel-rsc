use inertia_rsc_build::{compile, Manifest};

/// `Fav` takes a text, and has optional props of any kind.
fn fav() -> Manifest {
    Manifest::parse(
        r#"{"format": 1, "build": "b", "inputs": {}, "components": {"Fav": {"props": [
            {"name": "name", "optional": false, "type": {"kind": "string"}},
            {"name": "other", "optional": true, "type": {"kind": "json"}}
        ]}}}"#,
    )
    .unwrap()
}

fn ok(source: &str) -> String {
    compile(source, &fav())
        .unwrap()
        .replace("::inertia_rsc::rust_rsc::", "")
        .replace("::inertia_rsc::", "")
}
fn fails(source: &str) -> String {
    compile(source, &Default::default())
        .unwrap_err()
        .to_string()
}

#[test]
fn plain_rust_is_untouched() {
    for source in [
        "fn f<T: Into<String>>(a: Vec<<T as X>::Y>) -> bool { a < b && c<d }",
        "let x = <T as Default>::default(); let y = <String>::new(); let z = <Vec<u8>>::new();",
        r##"let s = "<p>"; let r = r#"= <p> " "#; let c = '<'; let q = '\''; let b = b"<p>";"##,
        "/* = <p> /* nested */ */ // = <p>\nstruct S<'a>(&'a str);",
        "if a <b { 1 } else { r#type }",
    ] {
        assert_eq!(ok(source), source);
    }
}

#[test]
fn elements() {
    assert_eq!(ok("= <br/>"), r#"= el("br", Props::new(), ())"#);
    assert_eq!(
        ok(r#"= <a data-id="1" hidden n={x + 1}>it's "ok" &amp; {y}</a>"#),
        r#"= el("a", Props::new().with("data-id", "1").with("hidden", true).with("n", x + 1), [text("it's \"ok\" & "), child!(y), ])"#
    );
    assert_eq!(ok("= <>a</>"), r#"= fragment([text("a"), ])"#);
}

#[test]
fn whitespace_follows_jsx() {
    assert_eq!(
        ok("= <p>\n  one\n\n  two <b/> \n</p>"),
        "= el(\"p\", Props::new(), [text(\"one two \"), \n\n\nel(\"b\", Props::new(), ()), ])"
    );
    assert_eq!(
        ok("= <p>{/* nothing */}</p>"),
        r#"= el("p", Props::new(), ())"#
    );
}

#[test]
fn components() {
    assert_eq!(
        ok("= <Fav name={n} ssrFallback=\"x\" />"),
        r#"= client_with_children("Fav", Props::new().with("name", props::required::<props::ts::string, _>(n)), ()).fallback("x")"#
    );
    assert_eq!(ok("= <Foot />"), "= component!(Foot())");
    assert_eq!(
        ok("= <ui.Card key={1} v={v}>a</ui.Card>"),
        r#"= keyed(component!(ui::Card(ui::CardProps { v: v, children: fragment([text("a"), ]) })), 1)"#
    );
    assert_eq!(
        ok("= <Suspense fallback=\"…\">{load().await}</Suspense>"),
        r#"= suspense("…", async move { content!(load().await) })"#
    );
}

#[test]
fn jsx_nested_in_rust_in_jsx() {
    assert_eq!(
        ok("= <ul>{v.map(|x| <li key={x}>{x}</li>)}</ul>"),
        r#"= el("ul", Props::new(), [child!(v.map(|x| el("li", Props::new().with("key", x), [child!(x), ]))), ])"#
    );
}

#[test]
fn rust_keeps_its_line() {
    let source = "fn f() -> Node {\n  <p\n    a=\"1\"\n    b={here}\n  >\n    {there}\n  </p>\n}\nfn after() {}";
    let out = ok(source);
    let line = |s: &str, word: &str| s.lines().position(|l| l.contains(word));
    for word in ["here", "there", "after"] {
        assert_eq!(line(&out, word), line(source, word), "{word}\n{out}");
    }
}

#[test]
fn errors_have_positions() {
    assert_eq!(fails("= <p>\n<b></p>"), "2:4: expected </b>");
    assert_eq!(fails("= <p>"), "1:3: <p> is never closed");
    assert_eq!(
        fails("= <p {...x}/>"),
        "1:6: spread attributes are not supported"
    );
    assert_eq!(fails("= <p a={x"), "1:8: this `{` is never closed");
    assert_eq!(fails("= <p a a/>"), "1:8: `a` is set twice");
    assert_eq!(
        fails("= <p>&bogus;</p>"),
        "1:6: unknown entity `&bogus;`: use the character itself"
    );
}

/// Each piece of Rust stays on its own line, so rustc points at the right one.
#[test]
fn line_numbers_are_kept() {
    let source = "fn f() -> Node {\n    <main>\n        <Fav\n            name={one}\n            other=\"x\"\n        />\n        <p>\n            {two}\n        </p>\n    </main>\n}\n";
    let code = ok(source);
    for (line, text) in [(4, "one"), (8, "two"), (11, "}")] {
        assert!(
            code.lines().nth(line - 1).unwrap().contains(text),
            "line {line} should hold {text}:\n{code}"
        );
    }
}
