//! Warns about markup that keeps people from using a page: a picture without a text, and a button, link or field without a
//! name. Only where that is sure. An expression, a spread or a component can bring the name, so those are never named here.
use std::collections::HashMap;

use crate::emit::only_text;
use crate::parse::{AttrValue, Child, Element, Parser, Piece, SPREAD};
use crate::{manifest, suggest, Error, Manifest};

/// In a comment on the line of the tag or the one above, with a reason after it.
const ALLOWED: &str = "allow-unnamed:";

/// A `<label>` can have none of these in it. So a field in one of them has no label around it in another file either.
const NEVER_IN_A_LABEL: [&str; 24] = [
    "article", "aside", "body", "dialog", "fieldset", "footer", "form", "h1", "h2", "h3", "h4",
    "h5", "h6", "header", "html", "li", "main", "nav", "ol", "p", "section", "table", "td", "ul",
];

/// What is around an element.
#[derive(Clone, Copy, Default)]
struct Around {
    label: bool,
    /// One of [`NEVER_IN_A_LABEL`], with no component between.
    never_in_a_label: bool,
    /// A component of the app, which may put a label around it, or give it a name.
    component: bool,
    hidden: bool,
}

/// `compiled` is `written`, or what was made of its Markdown, with the same lines.
pub(crate) fn warnings(
    written: &str,
    compiled: &str,
    clients: &Manifest,
) -> Result<Vec<Error>, Error> {
    let file = Parser::new(compiled).file()?;
    let mut reader = Reader {
        clients,
        file: &file,
        tags: HashMap::new(),
        found: Vec::new(),
    };
    reader.pieces(&file, Around::default());
    let lines: Vec<&str> = written.lines().collect();
    let is_meant = |(name, number, warning): &(String, usize, Error)| {
        let line = |number: usize| {
            lines
                .get(number.wrapping_sub(1))
                .copied()
                .unwrap_or_default()
        };
        let (own, above) = (line(warning.line), line(warning.line.wrapping_sub(1)));
        // What Markdown makes has the line of the author's tag before it. So the first ones on a line are the author's.
        *number > own.matches(&format!("<{name}")).count()
            || reason(own).is_some()
            || (is_comment(above) && reason(above).is_some())
    };
    let found = reader.found.into_iter().filter(|one| !is_meant(one));
    Ok(found.map(|(_, _, warning)| warning).collect())
}

/// Is there a reason after [`ALLOWED`], in the same comment?
fn reason(line: &str) -> Option<&str> {
    let (_, after) = line.split_once(ALLOWED)?;
    let reason = after.split("*/").next().unwrap_or_default();
    reason.chars().any(char::is_alphanumeric).then_some(reason)
}

/// Is a comment all that is on this line?
fn is_comment(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix('{').unwrap_or(line).trim_start();
    line.starts_with("//")
        || line.strip_prefix("/*").is_some_and(|rest| {
            let after = rest.split_once("*/").map_or("", |(_, after)| after);
            matches!(after.trim(), "" | "}")
        })
}

struct Reader<'a> {
    clients: &'a Manifest,
    file: &'a [Piece],
    /// How many tags of a name have started on a line.
    tags: HashMap<(usize, String), usize>,
    /// Each with the name of its tag, and which one of its line it is.
    found: Vec<(String, usize, Error)>,
}

impl Reader<'_> {
    /// Is this the library's own `<Link>` or `<Image>`, and not one of the app?
    fn is_built_in(&self, name: &str) -> bool {
        manifest::built_in(name).is_some()
            && !self.clients.components.contains_key(name)
            && !suggest::is_defined(name, self.file)
    }

    fn pieces(&mut self, pieces: &[Piece], around: Around) {
        for piece in pieces {
            if let Piece::Jsx(e) = piece {
                self.element(e, around);
            }
        }
    }

    fn element(&mut self, e: &Element, around: Around) {
        let tags = self.tags.entry((e.line, e.name.clone())).or_default();
        *tags += 1;
        let number = *tags;
        // Who does not see the page is not told about it, or about what is in it.
        let hidden = around.hidden || is_hidden(e);
        let missing = self.missing(e, around).filter(|_| !hidden);
        let around = Around { hidden, ..around };
        if let Some(message) = missing {
            let message = format!(
                "{message}. If it is meant so, say why in a comment above it: `{ALLOWED} …`"
            );
            let (line, column) = (e.line, e.column);
            self.found.push((
                e.name.clone(),
                number,
                Error {
                    message,
                    line,
                    column,
                },
            ));
        }
        let inside = if is_html(&e.name) {
            Around {
                label: around.label || e.name == "label",
                never_in_a_label: around.never_in_a_label
                    || NEVER_IN_A_LABEL.contains(&e.name.as_str()),
                ..around
            }
        } else if matches!(e.name.as_str(), "" | "Suspense") {
            around
        } else if matches!(e.name.as_str(), "Link" | "Form") && self.is_built_in(&e.name) {
            Around {
                never_in_a_label: around.never_in_a_label || e.name == "Form",
                ..around
            }
        } else {
            Around {
                never_in_a_label: false,
                component: true,
                ..around
            }
        };
        // Such as `fallback={<p>…</p>}`. A component does with it what it wants, as with its children.
        for a in &e.attrs {
            if let AttrValue::Expr(pieces) = &a.value {
                self.pieces(pieces, inside);
            }
        }
        for child in &e.children {
            match child {
                Child::Text(_) => {}
                Child::Expr(pieces) => self.pieces(pieces, inside),
                Child::Element(child) => self.element(child, inside),
            }
        }
    }

    fn missing(&self, e: &Element, around: Around) -> Option<String> {
        if may_have(e, &["aria-label", "aria-labelledby", "title"]) {
            return None;
        }
        let has = |name: &str| attr(e, name).is_some();
        match e.name.as_str() {
            "img" if !has("alt") && !has("role") => Some(
                "<img> has no `alt`, which says what the picture shows. Write `alt=\"\"` when it is only decoration".to_owned(),
            ),
            "button" if !around.label && !around.component && !may_have(e, &["id"]) && !self.may_say(&e.children) && !has("dangerouslySetInnerHTML") => {
                Some("<button> has no name: nobody who cannot see it knows what it does. Write a text in it, or an `aria-label`".to_owned())
            }
            "a" if has("href") && !around.component => self.link(e),
            "Link" if !around.component && self.is_built_in("Link") => self.link(e),
            "input" | "select" | "textarea" => field(e, around),
            _ => None,
        }
    }

    fn link(&self, e: &Element) -> Option<String> {
        let is_empty = !self.may_say(&e.children) && attr(e, "dangerouslySetInnerHTML").is_none();
        is_empty.then(|| format!("<{}> has no name: nobody who cannot see it knows where it leads. Write a text in it, or an `aria-label`", e.name))
    }

    /// Is there a text in it, or something that may bring one?
    fn may_say(&self, children: &[Child]) -> bool {
        children.iter().any(|child| match child {
            Child::Text(text) => !text.trim().is_empty(),
            Child::Expr(pieces) => only_text(pieces).is_none_or(|text| !text.trim().is_empty()),
            Child::Element(e) => {
                if is_true(e, "aria-hidden") {
                    return false;
                }
                if may_have(
                    e,
                    &[
                        "aria-label",
                        "aria-labelledby",
                        "title",
                        "alt",
                        "dangerouslySetInnerHTML",
                    ],
                ) {
                    return true;
                }
                let is_known = is_html(&e.name)
                    || matches!(e.name.as_str(), "" | "Suspense")
                    || (matches!(e.name.as_str(), "Link" | "Image") && self.is_built_in(&e.name));
                // What is chosen or typed in a field is a part of the name.
                let is_field = matches!(e.name.as_str(), "input" | "select" | "textarea");
                !is_known || is_field || self.may_say(&e.children)
            }
        })
    }
}

fn field(e: &Element, around: Around) -> Option<String> {
    // With an `id`, a `<label htmlFor>` anywhere can name it.
    if around.label || around.component || may_have(e, &["id", "placeholder"]) {
        return None;
    }
    if e.name == "input" {
        let kind = match attr(e, "type").map(|a| &a.value) {
            None => "text".to_owned(),
            Some(AttrValue::Text(kind)) => kind.to_lowercase(),
            Some(AttrValue::Expr(pieces)) => only_text(pieces)?.to_lowercase(),
            Some(AttrValue::True) => return None,
        };
        match kind.as_str() {
            // The browser gives `submit` and `reset` a text.
            "hidden" | "submit" | "reset" => return None,
            // Often hidden by a class, with a button of one's own in front of it.
            "file" if may_have(e, &["className", "style"]) => return None,
            "button" if may_have(e, &["value"]) => return None,
            "image" if may_have(e, &["alt"]) => return None,
            "button" | "image" => {
                let name = if kind == "button" { "value" } else { "alt" };
                return Some(format!(
                    "<input type=\"{kind}\"> has no `{name}`, so nobody who cannot see it knows what it does"
                ));
            }
            _ => {}
        }
    }
    around.never_in_a_label.then(|| format!("<{}> has no name: nobody who cannot see it knows what to enter. Put a <label> around it, or write an `aria-label`", e.name))
}

/// A tag of HTML or SVG. Not a component such as `<Card>` or `<cards.Card>`, nor an element of one's own such as `<my-icon>`.
fn is_html(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && !name.contains(['.', '-'])
}

fn attr<'e>(e: &'e Element, name: &str) -> Option<&'e crate::parse::Attr> {
    e.attrs.iter().find(|a| a.name == name)
}

/// Has it one of these with something in it, or a spread, which can bring them?
fn may_have(e: &Element, names: &[&str]) -> bool {
    e.attrs.iter().any(|a| {
        a.name == SPREAD
            || (names.contains(&a.name.as_str())
                && match &a.value {
                    AttrValue::True => false,
                    AttrValue::Text(text) => !text.trim().is_empty(),
                    AttrValue::Expr(pieces) => {
                        only_text(pieces).is_none_or(|text| !text.trim().is_empty())
                    }
                })
    })
}

/// For everyone, or for screen readers. With `hidden={…}` that is not sure, but then a warning is not either.
fn is_hidden(e: &Element) -> bool {
    let style = attr(e, "style").map(|a| &a.value);
    is_true(e, "aria-hidden")
        || attr(e, "hidden").is_some()
        || matches!(style, Some(AttrValue::Text(css)) if css.replace(' ', "").contains("display:none"))
}

/// `aria-hidden`, `aria-hidden="true"` or `aria-hidden={true}`. Not one that is decided when the page is drawn.
fn is_true(e: &Element, name: &str) -> bool {
    match attr(e, name).map(|a| &a.value) {
        Some(AttrValue::True) => true,
        Some(AttrValue::Text(text)) => text == "true",
        Some(AttrValue::Expr(pieces)) => match pieces.as_slice() {
            [Piece::Rust { code, .. }] => matches!(code.trim(), "true" | "\"true\""),
            _ => false,
        },
        None => false,
    }
}
