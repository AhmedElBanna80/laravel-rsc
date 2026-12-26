//! Writes parsed pieces back out as Rust. Embedded Rust stays on its original
//! line where possible, so rustc errors point at the right line of the `.rsx`.

use crate::parse::{Attr, AttrValue, Child, Element, Piece};
use crate::props::{Manifest, Prop, Ty};
use crate::Error;

const RT: &str = "::rust_rsc_jsx";
const RSC: &str = "::rust_rsc_jsx::rust_rsc";
/// PROTOTYPE: the crate with the prop-checking types (runtime/).
const CHECK: &str = "::rsc_props";

type Result<T> = std::result::Result<T, Error>;

pub struct Emitter<'a> {
    clients: &'a Manifest,
    out: String,
    line: usize,
}

impl<'a> Emitter<'a> {
    pub fn new(clients: &'a Manifest) -> Self {
        Emitter { clients, out: String::new(), line: 1 }
    }

    pub fn file(mut self, pieces: &[Piece]) -> Result<String> {
        self.pieces(pieces)?;
        // After the last source line, so line numbers above still match the .rsx.
        self.out.push_str(&self.clients.object_types());
        Ok(self.out)
    }

    fn put(&mut self, code: &str) {
        self.line += code.matches('\n').count();
        self.out.push_str(code);
    }

    fn pieces(&mut self, pieces: &[Piece]) -> Result<()> {
        for piece in pieces {
            match piece {
                Piece::Rust { code, line } => {
                    while self.line < *line {
                        self.put("\n");
                    }
                    self.put(code);
                }
                Piece::Jsx(element) => self.element(element)?,
            }
        }
        Ok(())
    }

    fn element(&mut self, e: &Element) -> Result<()> {
        // PROTOTYPE: an element starts on its own source line too, so an error
        // in a value written without `{ }` is reported on the right line.
        while self.line < e.line {
            self.put("\n");
        }
        let fail = |message: String| Err(Error { message, line: e.line, column: e.column });
        let first = e.name.chars().next();
        match first {
            None => self.fragment(&e.children),
            _ if e.name == "Suspense" => {
                if let Some(a) = e.attrs.iter().find(|a| !matches!(a.name.as_str(), "fallback" | "key")) {
                    return fail(format!("<Suspense> has no `{}` attribute", a.name));
                }
                self.put(&format!("{RSC}::suspense("));
                match attr(e, "fallback") {
                    Some(a) => self.node_value(a)?,
                    None => self.put(&format!("{RSC}::Node::Empty")),
                }
                // Children run in their own async block, so `.await` works in them.
                self.put(", async move { ");
                match e.children.as_slice() {
                    // Passed through as is: it may be a Result.
                    [Child::Expr(pieces)] => self.pieces(pieces)?,
                    [only] => self.child(only)?,
                    many => self.fragment(many)?,
                }
                self.put(" })");
                self.key(e)
            }
            _ if self.clients.components.contains_key(&e.name) => self.client_component(e),
            Some(c) if c.is_uppercase() || e.name.rsplit('.').next().is_some_and(|n| n.starts_with(char::is_uppercase)) => self.server_component(e),
            Some(_) if e.name.contains(['.', ':']) => {
                fail(format!("<{}>: namespaced tags are not supported", e.name))
            }
            Some(_) => {
                self.put(&format!("{RSC}::el({:?}, ", e.name));
                self.props(e.attrs.iter())?;
                self.put(", ");
                self.children(&e.children)?;
                self.put(")");
                Ok(())
            }
        }
    }

    /// PROTOTYPE. A client component. Names, missing props and props that
    /// cannot be sent are checked here, against the component's .tsx file.
    /// Types are left to the Rust compiler: each value is wrapped in a call
    /// that only compiles for a Rust type the TypeScript type accepts.
    fn client_component(&mut self, e: &Element) -> Result<()> {
        let clients = self.clients;
        let name = &e.name;
        let fail = |message: String| Err(Error { message, line: e.line, column: e.column });
        let component = &clients.components[name];
        if let Some(error) = &component.error {
            return fail(format!("<{name}> cannot be used: {error}"));
        }
        let known = || match component.props.is_empty() {
            true => "It has no props".to_string(),
            false => format!("Its props are: {}", component.props.iter().map(describe_prop).collect::<Vec<_>>().join(", ")),
        };
        let find = |prop: &str| component.props.iter().find(|p| p.name == prop);
        let is_special = |a: &Attr| matches!(a.name.as_str(), "key" | "ssrFallback");

        // A required prop that cannot be sent means the component is for other client components only.
        for prop in &component.props {
            if let (false, Ty::Unsupported { reason }) = (prop.optional, &prop.ty) {
                return fail(format!(
                    "<{name}> cannot be used in an .rsx file: its required prop `{}` is {reason}, which cannot be sent from the server to the browser",
                    prop.name
                ));
            }
        }
        for a in e.attrs.iter().filter(|a| !is_special(a)) {
            let Some(prop) = find(&a.name) else {
                return fail(format!("<{name}> has no prop `{}`. {}", a.name, known()));
            };
            match (&prop.ty, &a.value) {
                (Ty::Unsupported { reason }, _) => {
                    return fail(format!("prop `{}` of <{name}> is {reason}, which cannot be sent from the server to the browser", a.name));
                }
                (Ty::Strings(allowed), AttrValue::Text(text)) if !allowed.contains(text) => {
                    return fail(format!("prop `{}` of <{name}> must be one of {}, not {text:?}", a.name, prop.ty.describe()));
                }
                _ => {}
            }
        }
        let has_children = !e.children.is_empty();
        if has_children && find("children").is_none() {
            return fail(format!("<{name}> does not take children. {}", known()));
        }
        for prop in component.props.iter().filter(|p| !p.optional) {
            let given = e.attrs.iter().any(|a| a.name == prop.name) || (prop.name == "children" && has_children);
            if !given {
                return fail(format!("<{name}> is missing its required prop `{}`. {}", prop.name, known()));
            }
        }

        self.put(&format!("{RSC}::client_with_children({name:?}, {RSC}::Props::new()"));
        for a in e.attrs.iter().filter(|a| !is_special(a)) {
            let prop = find(&a.name).expect("checked above");
            self.put(&format!(".with({:?}, ", a.name));
            self.checked_value(prop, a)?;
            self.put(")");
        }
        self.put(", ");
        self.children(&e.children)?;
        self.put(")");
        if let Some(a) = attr(e, "ssrFallback") {
            self.put(".fallback(");
            self.node_value(a)?;
            self.put(")");
        }
        self.key(e)
    }

    /// One prop value, wrapped so the Rust compiler checks its type.
    fn checked_value(&mut self, prop: &Prop, a: &Attr) -> Result<()> {
        // `prop?: T` and `T | null` take the plain value or an `Option` of it.
        let (inner, nullable) = match &prop.ty {
            Ty::Nullable(inner) => (&**inner, true),
            other => (other, false),
        };
        if matches!(inner, Ty::Node) {
            return self.node_value(a);
        }
        // EXPERIMENT (struct copy): an object, or a list of objects, is copied
        // field by field, so an existing Rust struct can be passed as it is.
        if inner.has_object() {
            self.put("{ let __p0 = &(");
            self.value(a)?;
            self.put("); ");
            let code = if prop.optional || nullable {
                crate::props::maybe_expr(inner, "__p0", if nullable { "Null" } else { "Undefined" }, 1)
            } else {
                crate::props::copy_expr(inner, "__p0", 1)
            };
            self.put(&code);
            self.put(" }");
            return Ok(());
        }
        let marker = inner.marker("client::ts::");
        // `any` already accepts an `Option`, so it needs no special case.
        if (prop.optional || nullable) && !matches!(inner, Ty::Json) {
            let none = if nullable { "Null" } else { "Undefined" };
            self.put(&format!("{CHECK}::Prop::<{marker}>::maybe("));
            self.value(a)?;
            self.put(&format!(", {RSC}::Value::{none})"));
        } else {
            self.put(&format!("{CHECK}::Prop::<{marker}>::required("));
            self.value(a)?;
            self.put(")");
        }
        Ok(())
    }

    /// `<Card venue={v} />` becomes `Card(CardProps { venue: v })`;
    /// `<Footer />` becomes `Footer()`.
    fn server_component(&mut self, e: &Element) -> Result<()> {
        let path = e.name.replace('.', "::");
        self.put(&format!("{RSC}::IntoNode::into_node({path}("));
        let has_children = !e.children.is_empty();
        if has_children || e.attrs.iter().any(|a| a.name != "key") {
            self.put(&format!("{path}Props {{ "));
            for a in e.attrs.iter().filter(|a| a.name != "key") {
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
            self.put(" }");
        }
        self.put("))");
        self.key(e)
    }

    fn key(&mut self, e: &Element) -> Result<()> {
        if let Some(a) = attr(e, "key") {
            self.put(".key(");
            self.value(a)?;
            self.put(")");
        }
        Ok(())
    }

    fn props<'b>(&mut self, attrs: impl Iterator<Item = &'b Attr>) -> Result<()> {
        self.put(&format!("{RSC}::Props::new()"));
        for a in attrs {
            self.put(&format!(".with({:?}, ", a.name));
            self.value(a)?;
            self.put(")");
        }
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
        match child {
            Child::Text(text) => self.put(&format!("{RSC}::text({text:?})")),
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

fn describe_prop(prop: &Prop) -> String {
    format!("{}{}: {}", prop.name, if prop.optional { "?" } else { "" }, prop.ty.describe())
}

fn attr<'e>(e: &'e Element, name: &str) -> Option<&'e Attr> {
    e.attrs.iter().find(|a| a.name == name)
}
