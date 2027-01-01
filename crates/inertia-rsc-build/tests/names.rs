//! Which markup gets a warning because it keeps people from using a page, and which does not.

use inertia_rsc_build::{warnings, Manifest};

/// The lines and the start of each message, for markup that is in a page from its second line on.
fn warned(markup: &str) -> Vec<(usize, String)> {
    let source = format!("fn page() -> Node {{ <main>\n{markup}\n</main> }}");
    let found = warnings(&source, &Manifest::default()).unwrap();
    found
        .into_iter()
        .map(|one| (one.line, one.message))
        .collect()
}

fn assert_silent(markup: &str) {
    assert_eq!(warned(markup), [], "{markup}");
}

#[test]
fn what_surely_has_no_name() {
    for (markup, start) in [
        (r#"<img src="/a.png" />"#, "<img> has no `alt`"),
        ("<button />", "<button> has no name"),
        (
            r#"<button aria-label=" "><svg><path d="M0 0" /></svg></button>"#,
            "<button> has no name",
        ),
        (
            r#"<button><img src="/a.png" alt="" /></button>"#,
            "<button> has no name",
        ),
        (
            r#"<button><span aria-hidden="true">×</span></button>"#,
            "<button> has no name",
        ),
        (r#"<button>{" "}</button>"#, "<button> has no name"),
        (
            r#"<a href="/a"><i className="icon" /></a>"#,
            "<a> has no name",
        ),
        (r#"<Link href="/a"></Link>"#, "<Link> has no name"),
        (r#"<input name="q" />"#, "<input> has no name"),
        (r#"<input type="checkbox" />"#, "<input> has no name"),
        (
            "<select><option>1</option></select>",
            "<select> has no name",
        ),
        ("<textarea />", "<textarea> has no name"),
        (
            r#"<input type="button" />"#,
            "<input type=\"button\"> has no `value`",
        ),
        (
            r#"<input type="image" src="/a.png" />"#,
            "<input type=\"image\"> has no `alt`",
        ),
        // Also in what Rust code makes, in a part that is shown first, and in a component.
        ("{names.iter().map(|_| <button />)}", "<button> has no name"),
        (
            "<Suspense fallback={<button />}><p>x</p></Suspense>",
            "<button> has no name",
        ),
        (
            r#"<Form action={save}><input name="q" /></Form>"#,
            "<input> has no name",
        ),
        (r#"<Card><img src="/a.png" /></Card>"#, "<img> has no `alt`"),
    ] {
        let found = warned(markup);
        assert!(
            found.len() == 1 && found[0].0 == 2 && found[0].1.starts_with(start),
            "{markup}: {found:?}"
        );
        assert!(found[0].1.contains("`allow-unnamed: …`"), "{found:?}");
    }
}

#[test]
fn what_has_a_name() {
    for markup in [
        r#"<img src="/a.png" alt="A hall" />"#,
        r#"<img src="/a.png" alt="" />"#,
        r#"<img src="/a.png" role="presentation" />"#,
        "<button>Save</button>",
        r#"<button>{"Save"}</button>"#,
        r#"<button aria-label="Close"><svg /></button>"#,
        "<button><svg><title>Close</title></svg></button>",
        r#"<button><img src="/a.png" alt="Close" /></button>"#,
        r#"<a href="/a"><strong>Read</strong></a>"#,
        r#"<a id="here" />"#,
        "<label>Name <input name=\"n\" /></label>",
        "<label><span>Name</span><select></select></label>",
        r#"<input id="n" />"#,
        r#"<input placeholder="Search" />"#,
        r#"<input type="hidden" name="n" />"#,
        r#"<input type="submit" />"#,
        r#"<input type="button" value="Go" />"#,
    ] {
        assert_silent(markup);
    }
}

#[test]
fn nothing_is_said_when_it_is_not_sure() {
    for markup in [
        "<img {...picture} />",
        "<button {...more} />",
        "<button>{label}</button>",
        "<button>{if open { \"Close\" } else { \"Open\" }}</button>",
        "<button><Icon /></button>",
        "<button><icons.Close /></button>",
        "<button><my-icon></my-icon></button>",
        "<button aria-label={label} />",
        "<button dangerouslySetInnerHTML={html} />",
        r#"<Link href="/a">{title}</Link>"#,
        "<input {...field} />",
        "<input type={kind} />",
        // `Field` may have a label.
        r#"<Field><input name="n" /></Field>"#,
        "<Field><p><button /></p></Field>",
        "<Tip trigger={<button><svg /></button>} />",
        "<label>Dark <Suspense fallback={<button />}><p>x</p></Suspense></label>",
        r#"<Tip text="Close"><a href="/a" /></Tip>"#,
        // A label can be anywhere.
        r#"<button id="dark" role="switch" />"#,
        // Who cannot see it is not told about it.
        r#"<div aria-hidden="true"><button /></div>"#,
        r#"<input type="file" hidden />"#,
        r#"<input type="file" className="hidden" />"#,
        "<div hidden={closed}><button /></div>",
        r#"<button style="display: none" />"#,
    ] {
        assert_silent(markup);
    }
    // This part may be used in a label of another file. A `<form>` cannot be.
    let part = |markup: &str| {
        warnings(
            &format!("fn part() -> Node {{ {markup} }}"),
            &Manifest::default(),
        )
        .unwrap()
        .len()
    };
    assert_eq!(part(r#"<span><input name="n" /></span>"#), 0);
    assert_eq!(part(r#"<form><input name="n" /></form>"#), 1);
    // A `Link` of one's own may bring a name.
    let own = r#"use crate::site::Link; fn part() -> Node { <Link href="/a" /> }"#;
    assert_eq!(warnings(own, &Manifest::default()).unwrap(), []);
}

#[test]
fn one_place_can_be_allowed_with_a_reason() {
    assert_silent("{/* allow-unnamed: the script of the map names it */}\n<button />");
    assert_silent("{/* allow-unnamed: the map names it */}<button />");
    assert_silent("{ /* allow-unnamed: the map names it */ }\n<button />");
    for without in [
        "{/* allow-unnamed: */}<button />",
        "{/* allow-unnamed: the map */}<button />\n<button />",
        "<p>x</p>{/* allow-unnamed: the map */}\n<button />",
        "{/* allow-unnamed: */}\n<button />",
        "{/* allow-unnamed: the map */}\n<p>x</p>\n<button />",
    ] {
        assert_eq!(warned(without).len(), 1, "{without}");
    }
}
