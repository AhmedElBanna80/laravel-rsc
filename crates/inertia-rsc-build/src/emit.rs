//! Writes parsed pieces back out as Rust. Embedded Rust stays on its original
//! line where possible, so rustc errors point at the right line of the `.rsx`.

use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{json, Value as Json};

use crate::manifest::knows;
use crate::manifest::{Component, Manifest, Prop, Ty};
use crate::parse::{Attr, AttrValue, Child, Element, Parser, Piece, SPREAD};
use crate::{manifest, suggest, Error};

const RAW: &str = "dangerouslySetInnerHTML";
const RT: &str = "::inertia_rsc";
const CHECK: &str = "::inertia_rsc::props";
const RSC: &str = "::inertia_rsc::rust_rsc";

/// Elements that only SVG pictures have, and that can hold a `<title>`.
#[rustfmt::skip]
const SVG: &[&str] = &[
    "svg", "g", "defs", "symbol", "use", "marker", "mask", "pattern", "clipPath", "filter",
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "image", "text",
    "tspan", "textPath", "linearGradient", "radialGradient", "stop", "foreignObject",
];

type Result<T> = std::result::Result<T, Error>;

pub struct Emitter<'a> {
    clients: &'a Manifest,
    file: &'a [Piece],
    out: String,
    line: usize,
    /// How many elements of an SVG picture are around the current one.
    svg: usize,
    /// In the built-in `<Head>`.
    head: bool,
    /// The addresses of the built-in `<Link>` that are written in the file, and their lines.
    links: Vec<(String, usize)>,
    /// For a debug build: the templates of the markup, which can change without a build. Until the end, `\0` is in their place.
    quick: Option<Vec<Json>>,
    /// How many the current template has.
    holes: usize,
    /// How many tags of the current template are around the current one.
    depth: usize,
}

/// So many tags can be in each other in one template. What reads it allows 128 lists in each other, and a tag is two.
const DEEPEST: usize = 50;

/// Compiled for a debug build.
pub struct Quick {
    pub code: String,
    /// The module, and what its code is without the templates: with the same one, their numbers and holes mean the same.
    pub module: String,
    /// What quick_markup.rs draws: a text, the number of a hole, or `[tag, attributes, children]`.
    pub templates: Vec<String>,
}

/// Rust has `//!` at the top of a file, but not in a file that `include!` brings in.
fn without_inner_docs(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    loop {
        let start = rest.trim_start();
        out.push_str(&rest[..rest.len() - start.len()]);
        // Only what is before the first code.
        let length = if start.starts_with("//") {
            start.find('\n').unwrap_or(start.len())
        } else if start.starts_with("/*") {
            start.find("*/").map_or(start.len(), |end| end + 2)
        } else {
            out.push_str(start);
            return out;
        };
        let (comment, after) = start.split_at(length);
        match comment.strip_prefix("//!") {
            Some(text) => {
                out.push_str("//");
                out.push_str(text);
            }
            None => out.push_str(comment),
        }
        rest = after;
    }
}

impl<'a> Emitter<'a> {
    pub fn new(clients: &'a Manifest, file: &'a [Piece]) -> Self {
        Emitter {
            clients,
            file,
            out: String::new(),
            line: 1,
            svg: 0,
            head: false,
            links: Vec::new(),
            quick: None,
            holes: 0,
            depth: 0,
        }
    }

    pub fn quick_file(mut self, module: &str) -> Result<Quick> {
        self.quick = Some(Vec::new());
        let (without, links, templates) = self.whole_file()?;
        let mut hasher = DefaultHasher::new();
        // A new tag moves what is below it, so neither lines nor the links with theirs.
        Parser::new(&without).tokens().hash(&mut hasher);
        let module = format!("{module} {:016x}", hasher.finish());
        let templates: Vec<String> = templates.iter().map(Json::to_string).collect();
        let mut parts = without.split('\0');
        let mut code = parts.next().unwrap_or_default().to_owned();
        for (number, (template, part)) in templates.iter().zip(parts).enumerate() {
            code.push_str(&format!("{module:?}, {number}, {template:?}{part}"));
        }
        Ok(Quick {
            code: code + &links,
            module,
            templates,
        })
    }

    pub fn file(self) -> Result<String> {
        let (code, links, _) = self.whole_file()?;
        Ok(code + &links)
    }

    /// The code, what `check_links!` reads, and the templates.
    fn whole_file(mut self) -> Result<(String, String, Vec<Json>)> {
        self.pieces(self.file)?;
        self.out = without_inner_docs(&self.out);
        self.out.push_str(&self.clients.objects());
        let links = self.links.iter().map(|(address, line)| {
            format!(
                "\n#[cfg(test)] {RT}::inventory::submit! {{ {RT}::LinkTo {{ address: {address:?}, module: ::core::module_path!(), line: {line} }} }}"
            )
        });
        let links = links.collect();
        Ok((self.out, links, self.quick.unwrap_or_default()))
    }

    /// For a debug build: a call of `name` with a template and its holes, which `draw` writes.
    fn template(&mut self, name: &str, draw: impl FnOnce(&mut Self) -> Result<Json>) -> Result<()> {
        let templates = self.quick.as_mut().expect("only for a debug build");
        let number = templates.len();
        templates.push(Json::Null);
        let around = (
            std::mem::take(&mut self.holes),
            std::mem::take(&mut self.depth),
        );
        self.put(&format!("{RT}::{name}(\0, ["));
        let template = draw(self)?;
        self.put("])");
        (self.holes, self.depth) = around;
        self.quick.as_mut().expect("was there")[number] = template;
        Ok(())
    }

    fn hole(&mut self, open: &str, write: impl FnOnce(&mut Self) -> Result<()>) -> Result<Json> {
        self.put(&format!("{RT}::{open}"));
        write(self)?;
        self.put("), ");
        self.holes += 1;
        Ok(json!(self.holes - 1))
    }

    fn drawn(&mut self, child: &Child) -> Result<Json> {
        match child {
            Child::Text(text) => Ok(json!(text)),
            Child::Element(e) => self.drawn_element(e),
            Child::Expr(pieces) => match only_text(pieces) {
                Some(text) => Ok(json!(text)),
                None => self.hole("Hole::node(", |it| it.code_of(child)),
            },
        }
    }

    fn drawn_element(&mut self, e: &Element) -> Result<Json> {
        if self.depth == DEEPEST {
            return self.hole("Hole::node(", |it| {
                it.template("quick_markup", |it| it.drawn_element(e))
            });
        }
        if e.name.is_empty() {
            return Ok(json!(["", [], self.drawn_children(&e.children)?]));
        }
        if !self.is_html(&e.name) {
            return self.hole("Hole::node(", |it| it.element(e));
        }
        self.check_html(e)?;
        let mut attrs = Vec::new();
        for a in &e.attrs {
            attrs.push(match &a.value {
                AttrValue::True if a.name != RAW => json!([a.name, true]),
                AttrValue::Text(text) => json!([a.name, text]),
                AttrValue::Expr(pieces) if a.name != SPREAD && only_text(pieces).is_some() => {
                    json!([a.name, only_text(pieces)])
                }
                _ => self.hole(&format!("Hole::props({RSC}::Props::new()"), |it| it.prop(a))?,
            });
        }
        let svg = usize::from(SVG.contains(&e.name.as_str()));
        self.svg += svg;
        let children = self.drawn_children(&e.children)?;
        self.svg -= svg;
        Ok(json!([e.name, attrs, children]))
    }

    fn drawn_children(&mut self, children: &[Child]) -> Result<Json> {
        self.depth += 1;
        let drawn = children.iter().map(|child| self.drawn(child)).collect();
        self.depth -= 1;
        drawn
    }

    fn put(&mut self, code: &str) {
        self.line += code.matches('\n').count();
        self.out.push_str(code);
    }

    fn go_to(&mut self, line: usize) {
        while self.line < line {
            self.put("\n");
        }
    }

    fn pieces(&mut self, pieces: &[Piece]) -> Result<()> {
        for piece in pieces {
            match piece {
                Piece::Rust { code, line, .. } => {
                    self.go_to(*line);
                    self.put(code);
                }
                Piece::Jsx(element) if self.quick.is_some() => {
                    self.go_to(element.line);
                    self.template("quick_markup", |it| it.drawn_element(element))?;
                }
                Piece::Jsx(element) => self.element(element)?,
            }
        }
        Ok(())
    }

    fn element(&mut self, e: &Element) -> Result<()> {
        // An element starts on its own source line, so an error in a value
        // written without `{ }` is reported on the right line too.
        self.go_to(e.line);
        let fail = |message: String| {
            Err(Error {
                message,
                line: e.line,
                column: e.column,
            })
        };
        let first = e.name.chars().next();
        match first {
            None => self.fragment(&e.children),
            _ if e.name == "Suspense" => {
                if attr(e, SPREAD).is_some() {
                    return fail("<Suspense> does not take `{...}`".to_owned());
                }
                if let Some(a) = e
                    .attrs
                    .iter()
                    .find(|a| !matches!(a.name.as_str(), "fallback" | "key"))
                {
                    return fail(format!("<Suspense> has no `{}` attribute", a.name));
                }
                self.put(&format!("{RSC}::suspense("));
                match attr(e, "fallback") {
                    Some(a) => self.node_value(a)?,
                    None => self.put(&format!("{RSC}::Node::Empty")),
                }
                if let [Child::Element(only)] = e.children.as_slice() {
                    if self.has_simple_props(only) {
                        // Only the values go into the block, and not all of what they are fields of.
                        let path = only.name.replace('.', "::");
                        self.put(", { let __props = ");
                        self.props_of(only)?;
                        self.put(&format!(
                            "; async move {{ {RT}::component!({path}(__props)) }} }})"
                        ));
                        return self.key(e);
                    }
                }
                // Children run in their own async block, so `.await` works in them.
                self.put(", async move { ");
                match e.children.as_slice() {
                    // Unlike elsewhere, this may be a Result.
                    [Child::Expr(pieces)] => {
                        self.put(&format!("{RT}::content!("));
                        self.pieces(pieces)?;
                        self.put(")");
                    }
                    [only] => self.child(only)?,
                    many => self.fragment(many)?,
                }
                self.put(" })");
                self.key(e)
            }
            _ if self.client(&e.name).is_some() => {
                let component = self.client(&e.name).expect("was found");
                self.client_component(e, component)
            }
            _ if is_component(&e.name) => {
                if let Some(meant) = suggest::tag(&e.name, self.file, self.clients) {
                    return fail(format!(
                        "there is no <{}>. Did you mean <{meant}>? For a server component, define the function in this file or name it in a `use` line",
                        e.name
                    ));
                }
                self.server_component(e)
            }
            Some(_) => {
                self.check_html(e)?;
                self.put(&format!("{RSC}::known::el({:?}, ", e.name));
                self.props(e)?;
                self.put(", ");
                let svg = usize::from(SVG.contains(&e.name.as_str()));
                self.svg += svg;
                self.children(&e.children)?;
                self.svg -= svg;
                self.put(")");
                Ok(())
            }
        }
    }

    fn is_html(&self, name: &str) -> bool {
        name != "Suspense" && !is_component(name) && self.client(name).is_none()
    }

    fn check_html(&self, e: &Element) -> Result<()> {
        let fail = |message: String| {
            Err(Error {
                message,
                line: e.line,
                column: e.column,
            })
        };
        if e.name.contains(['.', ':']) {
            return fail(format!("<{}>: namespaced tags are not supported", e.name));
        }
        // In an SVG picture it is a description, not the title of the page.
        if e.name == "title" && self.svg == 0 && !self.head {
            return fail("put <title> in a <Head>: <Head><title>…</title></Head>. On its own it is not updated on navigation".into());
        }
        attr(e, RAW).map_or(Ok(()), |html| raw_html(e, html).or_else(fail))
    }

    /// One of the app's client components, or a built-in one, such as `<Link>`, if neither the app
    /// nor this file has another one.
    fn client(&self, name: &str) -> Option<&'a Component> {
        let own = self.clients.components.get(name);
        own.or_else(|| manifest::built_in(name).filter(|_| !suggest::is_defined(name, self.file)))
    }

    fn client_component(&mut self, e: &Element, component: &Component) -> Result<()> {
        let name = &e.name;
        if attr(e, SPREAD).is_some() {
            return Err(Error {
                message: format!("<{name}> does not take `{{...}}`: what a client component is given is checked by name"),
                line: e.line,
                column: e.column,
            });
        }
        let checked = component.unchecked.is_none();
        if checked {
            check(e, component).map_err(|message| Error {
                message,
                line: e.line,
                column: e.column,
            })?;
        }
        if name == "Image" && !self.clients.components.contains_key("Image") {
            let has = |name| attr(e, name).is_some();
            if !has("fill") && !(has("width") && has("height")) {
                return Err(Error {
                    message: "<Image> needs a `width` and a `height`, so that nothing moves when it arrives, or `fill`".into(),
                    line: e.line,
                    column: e.column,
                });
            }
        }
        if name == "Link" && !self.clients.components.contains_key("Link") {
            let address = attr(e, "href").and_then(|href| address(&href.value));
            self.links.extend(address.map(|address| (address, e.line)));
        }
        self.put(&format!(
            "{RSC}::known::client_with_children({name:?}, {RSC}::Props::new()"
        ));
        for a in e.attrs.iter().filter(|a| a.name != "ssrFallback") {
            self.put(&format!(".named({:?}, ", a.name));
            match component.props.iter().find(|prop| prop.name == a.name) {
                Some(prop) if checked => self.checked_value(prop, a)?,
                // Also one that is not in the list: with an error, that may be because its type was not found.
                prop if !checked && a.name != "key" => self.unchecked_value(name, prop, a)?,
                _ => self.value(a)?,
            }
            self.put(")");
        }
        self.put(", ");
        let around = self.head;
        if name == "Head" && !self.clients.components.contains_key("Head") {
            only_tags_of_a_head(&e.children)?;
            self.head = true;
        }
        self.children(&e.children)?;
        self.head = around;
        self.put(")");
        if let Some(a) = attr(e, "ssrFallback") {
            self.put(".fallback(");
            self.node_value(a)?;
            self.put(")");
        }
        Ok(())
    }

    /// A prop's value while the component's file has a TypeScript error: its type is not known for sure, so any value
    /// compiles.
    fn unchecked_value(&mut self, component: &str, prop: Option<&Prop>, a: &Attr) -> Result<()> {
        let AttrValue::Expr(pieces) = &a.value else {
            return self.value(a);
        };
        let of = format!("{component:?}, {:?}", a.name);
        let is_variable =
            matches!(pieces.as_slice(), [Piece::Rust { code, .. }] if may_be_borrowed(code));
        let (before, after) = match prop.map(|prop| prop.absent().0) {
            Some(Ty::Promise { .. }) => (
                format!("{CHECK}::promise({RT}::later!("),
                format!("), |__p0| {RT}::unchecked!({of}, __p0))"),
            ),
            // A variable or field is borrowed, as a check borrows an object: it may be used again, or be that of someone
            // else. An element cannot be copied, so that is moved, as with a check.
            ty if is_variable && !ty.is_some_and(Ty::has_node) => (
                "match &(".into(),
                format!(") {{ __p0 => {RT}::unchecked!({of}, @borrowed __p0) }}"),
            ),
            _ => (format!("{RT}::unchecked!({of}, "), ")".into()),
        };
        self.put(&before);
        self.value(a)?;
        self.put(&after);
        Ok(())
    }

    /// A prop's value, in code that only compiles when its type fits.
    fn checked_value(&mut self, prop: &Prop, a: &Attr) -> Result<()> {
        let (ty, none) = prop.absent();
        if matches!(ty, Ty::Node) {
            return self.node_value(a);
        }
        if let Ty::Promise { value } = ty {
            self.put(&format!("{CHECK}::promise({RT}::later!("));
            self.value(a)?;
            self.put(&format!("), |__p0| {})", value.convert()));
            return Ok(());
        }
        // An object, or a list of them, is copied field by field.
        if ty.has_object() {
            // `match` and not `let`, which would drop what `{venues().first()}`
            // borrows from.
            self.put("match &(");
            self.value(a)?;
            self.put(&format!(
                ") {{ __p0 => {} }}",
                ty.copy_maybe("__p0", none, 1)
            ));
            return Ok(());
        }
        let allowed = match &a.value {
            AttrValue::Expr(_) => ty.texts(),
            _ => None,
        };
        if allowed.is_some() {
            self.put(&format!("{CHECK}::one_of("));
        }
        let marker = ty.marker();
        // The objects of an action are compared in a constant. Its error names the line of the
        // function that computes it, so that function is here.
        let declarations = ty.declarations();
        // So are the names of an enum with the texts that the component knows.
        let is_compared = !declarations.is_empty() || allowed.is_some();
        let close = if is_compared { ")" } else { "" };
        if is_compared {
            let (generics, fits) = match none {
                Some(_) => ("K, ", format!("MaybeAccepts<{marker}, K>")),
                None => ("", format!("Accepts<{marker}>")),
            };
            let compare = match allowed {
                Some(texts) => knows(
                    &format!("prop `{}`: ", prop.name),
                    &format!("<T as {CHECK}::{fits}>::TEXTS"),
                    texts,
                ),
                None => format!("<T as {CHECK}::{fits}>::FITS"),
            };
            self.put(&format!(
                "{{ {declarations}fn __fits<{generics}T: {CHECK}::{fits}>(value: T) -> T {{ const {{ {compare} }}; value }} "
            ));
        }
        let open = if is_compared { "__fits(" } else { "" };
        match none {
            Some(none) => {
                self.put(&format!("{CHECK}::maybe::<{marker}, _, _>({open}"));
                self.value(a)?;
                self.put(&format!("{close}, {RSC}::Value::{none})"));
            }
            None => {
                self.put(&format!("{CHECK}::required::<{marker}, _>({open}"));
                self.value(a)?;
                self.put(&format!("{close})"));
            }
        }
        if is_compared {
            self.put(" }");
        }
        if let Some(values) = allowed {
            self.put(&format!(", &{values:?})"));
        }
        Ok(())
    }

    /// `<Card venue={v} />` becomes `Card(CardProps { venue: v })`;
    /// `<Footer />` becomes `Footer()`.
    /// Is it a server component that only gets what is there already? A call stays where it is written: it can take
    /// long, or read something that only this part of the page may depend on.
    fn has_simple_props(&self, e: &Element) -> bool {
        let is_value = |a: &Attr| match &a.value {
            AttrValue::Expr(pieces) => match pieces.as_slice() {
                [Piece::Rust { code, .. }] => is_place(code),
                _ => false,
            },
            _ => true,
        };
        let name = e.name.rsplit('.').next().unwrap_or_default();
        name.starts_with(char::is_uppercase)
            && name != "Suspense"
            && self.client(&e.name).is_none()
            && suggest::tag(&e.name, self.file, self.clients).is_none()
            && e.children.is_empty()
            && !e.attrs.is_empty()
            && e.attrs
                .iter()
                .all(|a| !matches!(a.name.as_str(), "key" | SPREAD) && is_value(a))
    }

    fn server_component(&mut self, e: &Element) -> Result<()> {
        let path = e.name.replace('.', "::");
        let key = attr(e, "key");
        if key.is_some() {
            self.put(&format!("{RT}::keyed("));
        }
        // First, so that an error in it is reported on its own line. `match` and not
        // `let`, which would drop what the value borrows from.
        let spread = attr(e, SPREAD);
        if let Some(a) = spread {
            self.put("match ");
            self.value(a)?;
            self.put(" { __spread => ");
        }
        self.put(&format!("{RT}::component!({path}("));
        if !e.children.is_empty() || e.attrs.iter().any(|a| a.name != "key") {
            self.props_of(e)?;
        }
        self.put("))");
        if spread.is_some() {
            self.put(" }");
        }
        if let Some(key) = key {
            self.put(", ");
            self.value(key)?;
            self.put(")");
        }
        Ok(())
    }

    fn props_of(&mut self, e: &Element) -> Result<()> {
        let path = e.name.replace('.', "::");
        let spread = attr(e, SPREAD);
        let has_children = !e.children.is_empty();
        self.put(&format!("{path}Props {{ "));
        for a in e
            .attrs
            .iter()
            .filter(|a| !matches!(a.name.as_str(), "key" | SPREAD))
        {
            if a.name.contains(['-', ':', '.']) {
                return Err(Error {
                    message: format!("`{}` cannot be a field of {path}Props", a.name),
                    line: e.line,
                    column: e.column,
                });
            }
            self.put(&format!("{}: ", a.name));
            self.value(a)?;
            self.put(", ");
        }
        if has_children {
            self.put("children: ");
            self.fragment(&e.children)?;
        }
        if spread.is_some() {
            // Rust wants it last, and the other fields win too.
            self.put(if has_children {
                ", ..__spread"
            } else {
                "..__spread"
            });
        }
        self.put(" }");
        Ok(())
    }

    fn key(&mut self, e: &Element) -> Result<()> {
        if let Some(a) = attr(e, "key") {
            self.put(".key(");
            self.value(a)?;
            self.put(")");
        }
        Ok(())
    }

    fn props(&mut self, e: &Element) -> Result<()> {
        self.put(&format!("{RSC}::Props::new()"));
        for a in &e.attrs {
            self.prop(a)?;
        }
        Ok(())
    }

    fn prop(&mut self, a: &Attr) -> Result<()> {
        if a.name == SPREAD {
            self.put(".with_all(");
        } else {
            self.put(&format!(".named({:?}, ", a.name));
        }
        if a.name == RAW {
            self.put(&format!("{CHECK}::raw_html("));
            self.value(a)?;
            self.put(")");
        } else {
            self.value(a)?;
        }
        self.put(")");
        Ok(())
    }

    fn value(&mut self, a: &Attr) -> Result<()> {
        match &a.value {
            AttrValue::True => self.put("true"),
            AttrValue::Text(text) => self.put(&format!("{text:?}")),
            AttrValue::Expr(pieces) => self.pieces(pieces)?,
        }
        Ok(())
    }

    fn node_value(&mut self, a: &Attr) -> Result<()> {
        if let AttrValue::Expr(pieces) = &a.value {
            self.put(&format!("{RT}::child!("));
            self.pieces(pieces)?;
            self.put(")");
            return Ok(());
        }
        self.value(a)
    }

    fn fragment(&mut self, children: &[Child]) -> Result<()> {
        if self.quick.is_some() {
            return self.template("quick_markup", |it| {
                Ok(json!(["", [], it.drawn_children(children)?]))
            });
        }
        self.put(&format!("{RSC}::fragment("));
        self.children(children)?;
        self.put(")");
        Ok(())
    }

    fn children(&mut self, children: &[Child]) -> Result<()> {
        if children.is_empty() {
            self.put("()");
            return Ok(());
        }
        if self.quick.is_some() {
            return self.template("quick_list", |it| it.drawn_children(children));
        }
        self.put("[");
        for child in children {
            self.child(child)?;
            self.put(", ");
        }
        self.put("]");
        Ok(())
    }

    /// Always an expression of type `Node`.
    fn child(&mut self, child: &Child) -> Result<()> {
        if self.quick.is_some() {
            return self.template("quick_markup", |it| it.drawn(child));
        }
        self.code_of(child)
    }

    fn code_of(&mut self, child: &Child) -> Result<()> {
        match child {
            Child::Text(text) => self.put(&format!("{RSC}::known::text({text:?})")),
            Child::Element(element) => self.element(element)?,
            Child::Expr(pieces) => {
                self.put(&format!("{RT}::child!("));
                self.pieces(pieces)?;
                self.put(")");
            }
        }
        Ok(())
    }
}

/// What `{"…"}` says, when that is all. Every text of a Markdown file is written so.
pub(crate) fn only_text(pieces: &[Piece]) -> Option<String> {
    let [Piece::Rust { code, .. }] = pieces else {
        return None;
    };
    let mut rest = code.trim().strip_prefix('"')?.chars();
    let mut text = String::new();
    loop {
        match rest.next()? {
            '"' => return rest.as_str().is_empty().then_some(text),
            '\\' => text.push(match rest.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                same @ ('\\' | '"' | '\'') => same,
                'u' => {
                    let (number, after) = rest.as_str().strip_prefix('{')?.split_once('}')?;
                    if !(1..=6).contains(&number.len())
                        || !number.bytes().all(|digit| digit.is_ascii_hexdigit())
                    {
                        return None;
                    }
                    rest = after.chars();
                    char::from_u32(u32::from_str_radix(number, 16).ok()?)?
                }
                _ => return None, // Rare. It waits for the build.
            }),
            '\r' => return None, // rustc reads a line end of Windows as `\n`.
            c => text.push(c),
        }
    }
}

/// `<Card>` or `<cards.Card>`.
fn is_component(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or_default();
    name.starts_with(char::is_uppercase) || last.starts_with(char::is_uppercase)
}

/// React takes an object with `__html`, which Rust cannot write.
fn raw_html(e: &Element, html: &Attr) -> std::result::Result<(), String> {
    let written_for_react = match &html.value {
        AttrValue::Expr(pieces) => matches!(
            pieces.first(),
            Some(Piece::Rust { code, .. })
                if code.trim_start().strip_prefix('{').is_some_and(|code| code.trim_start().starts_with("__html"))
        ),
        AttrValue::True => true,
        AttrValue::Text(_) => false,
    };
    if written_for_react {
        return Err(format!("write the HTML itself: {RAW}={{html}}"));
    }
    if !e.children.is_empty() {
        return Err(format!(
            "<{}> has both `{RAW}` and children. React allows one of them",
            e.name
        ));
    }
    Ok(())
}

/// The browser moves these to the document's head. Anything else would be lost.
fn only_tags_of_a_head(children: &[Child]) -> Result<()> {
    for child in children {
        let Child::Element(e) = child else { continue };
        if !matches!(e.name.as_str(), "title" | "meta" | "link") {
            return Err(Error {
                message: format!(
                    "<Head> can have <title>, <meta> and <link> in it, not <{}>",
                    e.name
                ),
                line: e.line,
                column: e.column,
            });
        }
    }
    Ok(())
}

/// What can be checked without knowing the types of Rust values.
fn check(e: &Element, component: &Component) -> std::result::Result<(), String> {
    let name = &e.name;
    if let Some(error) = &component.error {
        return Err(format!("<{name}> cannot be used: {error}"));
    }
    let known = || match component.props.as_slice() {
        [] => "It has no props".to_owned(),
        // Such as all attributes of an HTML button.
        many if many.len() > 20 => format!("It has {} props", many.len()),
        props => {
            let props: Vec<_> = props.iter().map(Prop::describe).collect();
            format!("Its props are: {}", props.join(", "))
        }
    };
    for a in &e.attrs {
        if matches!(a.name.as_str(), "key" | "ssrFallback") {
            continue;
        }
        let Some(prop) = component.props.iter().find(|prop| prop.name == a.name) else {
            return Err(format!("<{name}> has no prop `{}`. {}", a.name, known()));
        };
        match (prop.absent().0, &a.value) {
            (Ty::Unsupported { reason }, _) => {
                return Err(format!(
                    "prop `{}` of <{name}> is {reason}, which cannot be sent to the browser",
                    a.name
                ));
            }
            (ty @ Ty::Strings { values }, AttrValue::Text(text)) if !values.contains(text) => {
                return Err(format!(
                    "prop `{}` of <{name}> must be one of {}, not {text:?}",
                    a.name,
                    ty.describe()
                ));
            }
            (Ty::Prefetch, AttrValue::Text(text)) if text != "shell" => {
                return Err(format!(
                    "prop `{}` of <{name}> must be one of {}, not {text:?}",
                    a.name,
                    Ty::Prefetch.describe()
                ));
            }
            _ => {}
        }
    }
    let children = !e.children.is_empty();
    if children {
        let prop = component.props.iter().find(|prop| prop.name == "children");
        let Some(prop) = prop else {
            return Err(format!("<{name}> does not take children. {}", known()));
        };
        let elements = e.children.iter().any(|c| matches!(c, Child::Element(_)));
        let what = match prop.absent().0 {
            Ty::Node | Ty::Json => None,
            Ty::Array { item } if matches!(**item, Ty::Node | Ty::Json) => None,
            Ty::String | Ty::Strings { .. } | Ty::Number if !elements => None,
            Ty::String | Ty::Strings { .. } | Ty::Number => Some("elements"),
            _ => Some("children"),
        };
        if let Some(what) = what {
            let ty = prop.ty.describe();
            return Err(format!(
                "the children of <{name}> are declared as {ty}, so it cannot have {what} in it"
            ));
        }
    }
    for prop in component.props.iter().filter(|prop| !prop.optional) {
        if let Ty::Unsupported { reason } = &prop.ty {
            return Err(format!(
                "<{name}> cannot be used in an .rsx file: its required prop `{}` is {reason}, which cannot be sent to the browser",
                prop.name
            ));
        }
        if attr(e, &prop.name).is_none() && !(prop.name == "children" && children) {
            return Err(format!(
                "<{name}> is missing its required prop `{}`. {}",
                prop.name,
                known()
            ));
        }
    }
    Ok(())
}

/// `/films` in `href="/films"`, and `/films/{}` in `href={format!("/films/{}", id)}`.
fn address(value: &AttrValue) -> Option<String> {
    let (text, formatted) = match value {
        AttrValue::True => return None,
        AttrValue::Text(text) => (text.as_str(), false),
        AttrValue::Expr(pieces) => {
            let [Piece::Rust { code, .. }] = pieces.as_slice() else {
                return None;
            };
            let code = code.trim();
            let (code, formatted) = match code.strip_prefix("format!(") {
                Some(rest) => (rest.trim_start(), true),
                None => (code, false),
            };
            let (text, rest) = code.strip_prefix('"')?.split_once('"')?;
            // Not the first part of something longer, such as `"/a".repeat(2)` or `format!(…) + "/b"`.
            let ends = if formatted {
                closes_at_the_end(rest)
            } else {
                rest.is_empty()
            };
            if !ends || text.contains('\\') {
                return None;
            }
            (text, formatted)
        }
    };
    let text = text.trim();
    // Of this app, and with a path. Not `//other.example`.
    if !text.starts_with('/') || text.starts_with("//") {
        return None;
    }
    // As `format!` would have it.
    Some(if formatted {
        text.to_owned()
    } else {
        text.replace('{', "{{").replace('}', "}}")
    })
}

/// Is the `)` of this call, whose first argument was just read, the last of the code?
fn closes_at_the_end(rest: &str) -> bool {
    if !rest.trim_start().starts_with([',', ')']) {
        return false;
    }
    let (mut open, mut text, mut chars) = (1, false, rest.char_indices());
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' if text => drop(chars.next()),
            '"' => text = !text,
            _ if text => {}
            '(' => open += 1,
            ')' => {
                open -= 1;
                if open == 0 {
                    return at + 1 == rest.len();
                }
            }
            _ => {}
        }
    }
    false
}

fn attr<'e>(e: &'e Element, name: &str) -> Option<&'e Attr> {
    e.attrs.iter().find(|a| a.name == name)
}

/// Is it a variable, or a field or an index of something: `team`, `*team`, `teams()[0].name`? Only such a value can be that of
/// someone else. All others are new, and can be given away.
fn may_be_borrowed(code: &str) -> bool {
    let code = code.trim();
    if code.starts_with('*') || is_place(code) {
        return true;
    }
    if let Some(before) = code.strip_suffix(']') {
        let mut depth = 1;
        let list = before.rfind(|c: char| {
            depth += i32::from(c == ']') - i32::from(c == '[');
            depth == 0
        });
        // A list, `[a, b]`, has nothing before it, and `vec![a]` a `!`.
        return list.is_some_and(|at| {
            let of = before[..at].trim_end();
            of.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | ')' | ']' | '?'))
        });
    }
    let of = code.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    let name = &code[of.len()..];
    let of = of.strip_suffix("r#").unwrap_or(of);
    !matches!(name, "" | "await") && of.trim_end().ends_with('.')
}

/// `team`, `team.name.clone()`, `Sort::Title` or `7`. Nothing borrowed: that lives as long as the block it is in. And no
/// `.await`: the fallback is there for that.
fn is_place(code: &str) -> bool {
    let mut code = code.trim().to_owned();
    for copy in [".clone()", ".to_owned()", ".to_string()"] {
        code = code.replace(copy, "");
    }
    !code.is_empty()
        && !code.contains(char::is_whitespace)
        && !code.split('.').any(|part| part == "await")
        && code
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':'))
}

#[cfg(test)]
mod tests {
    use super::may_be_borrowed;

    #[test]
    fn what_may_be_that_of_someone_else() {
        for code in [
            "team",
            " *team ",
            "*team.place()",
            "team.name",
            "teams[at + 1]",
            "teams()[0].name",
            "team.r#type",
            "first(x)?.name",
            "a[b[0]]",
        ] {
            assert!(may_be_borrowed(code), "{code}");
        }
        for code in [
            "[a, b]",
            "vec![a]",
            "teams()",
            "team().await",
            "a.len()",
            "json!({})",
            "if a { b } else { c }",
            "|x| x",
            "",
        ] {
            assert!(!may_be_borrowed(code), "{code}");
        }
    }
}
