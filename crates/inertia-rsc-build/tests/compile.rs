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
        // For names that need no copy.
        .replace("known::", "")
        .replace(".named(", ".with(")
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
    // Not all of `team` goes into the slow part, which outlives it.
    assert_eq!(
        ok("= <Suspense><People team={team.id} name={team.name.clone()} all /></Suspense>"),
        "= suspense(Node::Empty, { let __props = PeopleProps { team: team.id, name: team.name.clone(), all: true,  }; async move { component!(People(__props)) } })"
    );
    // What is borrowed lives in the slow part, and what it waits for is behind the fallback.
    assert_eq!(
        ok("= <Suspense><People name={&title} /></Suspense>"),
        "= suspense(Node::Empty, async move { component!(People(PeopleProps { name: &title,  })) })"
    );
    assert_eq!(
        ok("= <Suspense><People team={pending.await} /></Suspense>"),
        "= suspense(Node::Empty, async move { component!(People(PeopleProps { team: pending.await,  })) })"
    );
    // What a call reads belongs to the slow part.
    assert_eq!(
        ok("= <Suspense><People team={team()} /></Suspense>"),
        "= suspense(Node::Empty, async move { component!(People(PeopleProps { team: team(),  })) })"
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

/// A typo would otherwise reach rustc, which does not know the client components.
#[test]
fn misspelled_client_components() {
    let refused = |source: &str| compile(source, &favorites()).unwrap_err().to_string();
    assert_eq!(
        refused("fn page() -> Node {\n  <FavoritButton name=\"x\" />\n}"),
        "2:3: there is no <FavoritButton>. Did you mean <FavoriteButton>? For a server component, define the function in this file or name it in a `use` line"
    );
    assert!(refused("= <Suspence>a</Suspence>").contains("Did you mean <Suspense>?"));
    // As close to `Card`, which is too short for two mistakes.
    let lists = Manifest::parse(
        r#"{"format": 1, "build": "b", "inputs": {}, "components": {"Card": {"props": []}, "CardList": {"props": []}}}"#,
    );
    let error = compile("= <CardLi/>", &lists.unwrap()).unwrap_err();
    assert!(error.message.contains("<CardList>"), "{error}");
    // Two letters that changed places are one mistake.
    for name in [
        "FavoriteButtno",
        "FavouriteButtons",
        "favoriteButton",
        "Crad",
        "Cards",
    ] {
        let source = format!("= <{name} />");
        let known = name.starts_with(char::is_uppercase);
        assert_eq!(compile(&source, &favorites()).is_err(), known, "{name}");
    }
}

#[test]
fn names_that_only_look_misspelled() {
    for source in [
        "fn FavoritButton() -> Node { <p/> } fn page() -> Node { <FavoritButton/> }",
        "use crate::shared::{Header, FavoritButton}; fn page() -> Node { <FavoritButton/> }",
        "fn page() -> Node { <shared.FavoritButton/> }",
        "fn page() -> Node { <FavoriteList/> }",
        // Short names are often close to each other: two letters are too many.
        "fn page() -> Node { <Cat/> }",
    ] {
        assert!(compile(source, &favorites()).is_ok(), "{source}");
    }
}

fn favorites() -> Manifest {
    Manifest::parse(
        r#"{"format": 1, "build": "b", "inputs": {}, "components": {
            "FavoriteButton": {"props": [{"name": "name", "optional": true, "type": {"kind": "json"}}]},
            "Card": {"props": []}
        }}"#,
    )
    .unwrap()
}

/// Inertia manages the title, so one outside `<Head>` would stay after a navigation.
/// Only what a component with a TypeScript error is given compiles whatever it is.
#[test]
fn what_is_checked_stays_checked() {
    assert!(!ok("let x = <Fav name={name} key={id} />;").contains("unchecked!"));
}

#[test]
fn a_page_title_goes_in_a_head() {
    assert_eq!(
        fails("fn page() -> Node {\n  <main><title>Venues</title></main>\n}"),
        "2:9: put <title> in a <Head>: <Head><title>…</title></Head>. On its own it is not updated on navigation"
    );
    ok("= <svg><g>{x.map(|x| <g><title>{x}</title></g>)}</g></svg>");
    ok("fn Dot() -> Node { <circle><title>{label}</title></circle> }"); // Used in an <svg> elsewhere.
    assert!(fails("= <><svg/><title>a</title></>").contains("<title>"));
    assert_eq!(
        ok("= <Head><title>{name} - Venues</title></Head>"),
        r#"= client_with_children("Head", Props::new(), [el("title", Props::new(), [child!(name), text(" - Venues"), ]), ])"#
    );
    ok("= <Head>{x.map(|x| <title>{x}</title>)}<meta name=\"a\" content={b}/><link rel=\"c\"/></Head>");
    assert_eq!(
        fails("= <Head><p>a</p></Head>"),
        "1:9: <Head> can have <title>, <meta> and <link> in it, not <p>"
    );
    assert!(fails("= <Head><Title/></Head>").contains("not <Title>"));
    // Of the app itself: a header of the page.
    ok("fn Head() -> Node { <p/> } fn x() -> Node { <Head/> }");
}

#[test]
fn raw_html() {
    assert_eq!(
        ok("= <div id=\"a\" dangerouslySetInnerHTML={html}/>"),
        r#"= el("div", Props::new().with("id", "a").with("dangerouslySetInnerHTML", props::raw_html(html)), ())"#
    );
    assert_eq!(
        fails("= <div dangerouslySetInnerHTML={html}>a</div>"),
        "1:3: <div> has both `dangerouslySetInnerHTML` and children. React allows one of them"
    );
    for source in [
        "= <div dangerouslySetInnerHTML={{ __html: html }}/>",
        "= <div dangerouslySetInnerHTML/>",
    ] {
        assert_eq!(
            fails(source),
            "1:3: write the HTML itself: dangerouslySetInnerHTML={html}"
        );
    }
}

#[test]
fn a_form_that_navigates_is_built_in() {
    let form = ok("= <Form action=\"/search\"><input name=\"q\"/></Form>");
    assert!(form.contains("client_with_children(\"Form\""), "{form}");
    assert!(fails("= <Form method=\"post\">x</Form>").contains("<Form> has no prop `method`"));
}

#[test]
fn spread_attributes() {
    assert_eq!(
        ok("= <p {...a} id=\"a\" {...b}/>"),
        r#"= el("p", Props::new().with_all(a).with("id", "a").with_all(b), ())"#
    );
    assert_eq!(
        ok("= <Card {...Card::plain()} v={v}>a</Card>"),
        r#"= match Card::plain() { __spread => component!(Card(CardProps { v: v, children: fragment([text("a"), ]), ..__spread })) }"#
    );
    let cases = [
        (
            "= <C id=\"a\" {...rest}/>",
            "1:13: put `{...rest}` before the other attributes of a component. Those win over it",
        ),
        (
            "= <ui.p {...a} {...b}/>",
            "1:16: put `{...b}` before the other attributes of a component. Those win over it",
        ),
        (
            "= <p {rest}/>",
            "1:6: expected `name={value}` or `{...values}`",
        ),
        ("= <p {...}/>", "1:6: `{...}` has an empty value"),
        (
            "= <Suspense {...a}>x</Suspense>",
            "1:3: <Suspense> does not take `{...}`",
        ),
    ];
    for (source, message) in cases {
        assert_eq!(fails(source), message);
    }
    let error = compile("= <Fav {...a} />", &fav()).unwrap_err();
    assert_eq!(
        error.message,
        "<Fav> does not take `{...}`: what a client component is given is checked by name"
    );
}

#[test]
fn a_link_is_built_in() {
    assert_eq!(
        ok("= <Link href={url} prefetch>x</Link>"),
        r#"= client_with_children("Link", Props::new().with("href", props::required::<props::ts::string, _>(url)).with("prefetch", props::maybe::<props::ts::prefetch, _, _>(true, Value::Undefined)), [text("x"), ])"#
    );
    assert!(fails("= <Link to=\"/\">x</Link>")
        .contains("<Link> has no prop `to`. Its props are: href: string"));
    assert!(fails("= <Lnik href=\"/\">x</Lnik>").contains("Did you mean <Link>?"));
    let source = "// Link to it\n/* Link */ let s = \"a Link\"; let x = <Link href=\"/\"/>;";
    assert!(ok(source).contains("client_with_children(\"Link\""));
    for source in [
        "let c = '\"'; let s = \"a \\\" fn Link\"; let x = <Link href=\"/\"/>;",
        "/* a /* b */ use x::Link; */ let y = Nav::Link; let x = <Link href=\"/\"/>;",
        "use site::Link as Other; let x = <Link href=\"/\"/>;",
    ] {
        assert!(
            ok(source).contains("client_with_children(\"Link\""),
            "{source}"
        );
    }
    let shell = ok("= <Link href=\"/\" prefetch=\"shell\">x</Link>");
    assert!(shell.contains("\"shell\""), "{shell}");
    assert!(fails("= <Link href=\"/\" prefetch=\"hover\">x</Link>")
        .contains("prop `prefetch` of <Link> must be one of boolean | \"shell\", not \"hover\""));
    // One of the app's own.
    assert!(ok("let c = '\"'; use a::{B, Link}; let x = <Link/>;").contains("component!(Link())"));
    assert!(ok("fn Link() -> Node { x }\nlet x = <Link/>;").contains("component!(Link())"));
    assert!(ok("use crate::Link;\nlet x = <Link/>;").contains("component!(Link())"));
}

#[test]
fn the_links_that_are_written_in_the_file_are_for_a_test() {
    let source = r#"fn page() -> Node {
    <p>
        <Link href="/films">A</Link><Link href={format!("/films/{}?a={b}", film.id)}>B</Link>
        <Link href={"/a{b"}>C</Link>
        <Link href={address}>D</Link><Link href="https://laravel.com">E</Link><Link href="?page=2">F</Link>
        <Link href={"/x".to_owned() + &name}>G</Link><a href="/file.pdf">H</a>
        <Link href={format!("/y/{}", id) + "/edit"}>I</Link><Link href={format!("/z/{}", id).to_lowercase()}>J</Link>
        <Link href={format!("/w/{}", name("):", 1))}>K</Link>
    </p>
}"#;
    let code = inertia_rsc_build::compile(source, &inertia_rsc_build::Manifest::default()).unwrap();
    let links: Vec<_> = code
        .lines()
        .filter_map(|line| line.split_once("LinkTo { address: "))
        .map(|(_, rest)| rest.replace(", module: ::core::module_path!()", ""))
        .collect();
    assert_eq!(
        links,
        [
            r#""/films", line: 3 } }"#,
            r#""/films/{}?a={b}", line: 3 } }"#,
            r#""/a{{b", line: 4 } }"#,
            r#""/w/{}", line: 8 } }"#
        ]
    );
}

#[test]
fn a_description_at_the_top_of_a_file_becomes_a_comment() {
    let out = compile(
        "//! About it.\n//! More.\n\nfn a() -> Node { <p /> }\n//! no\n",
        &Default::default(),
    );
    let out = out.unwrap();
    assert!(out.starts_with("// About it.\n// More.\n\nfn a()"), "{out}");
    assert!(out.contains("//! no"), "Rust explains that one");
    let licence = compile(
        "/* MIT\n   Someone */\n//! About it.\nfn a() {}\n",
        &Default::default(),
    );
    assert!(licence.unwrap().contains("*/\n// About it.\nfn a()"));
}
