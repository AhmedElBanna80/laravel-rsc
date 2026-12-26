//! Writes parsed pieces back out as Rust. Embedded Rust stays on its original
//! line where possible, so rustc errors point at the right line of the `.rsx`.

use std::collections::BTreeSet;

use crate::parse::{Attr, AttrValue, Child, Element, Piece};
use crate::Error;

const RT: &str = "::inertia_rsc";
const RSC: &str = "::inertia_rsc::rust_rsc";

type Result<T> = std::result::Result<T, Error>;

pub struct Emitter<'a> {
    clients: &'a BTreeSet<String>,
    out: String,
    line: usize,
}

impl<'a> Emitter<'a> {
    pub fn new(clients: &'a BTreeSet<String>) -> Self {
        Emitter {
            clients,
            out: String::new(),
            line: 1,
        }
    }

    pub fn file(mut self, pieces: &[Piece]) -> Result<String> {
        self.pieces(pieces)?;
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
        // An element starts on its own source line, so an error in a value
        // written without `{ }` is reported on the right line too.
        while self.line < e.line {
            self.put("\n");
        }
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
            _ if self.clients.contains(&e.name) => {
                self.put(&format!("{RSC}::client_with_children({:?}, ", e.name));
                self.props(e.attrs.iter().filter(|a| a.name != "ssrFallback"))?;
                self.put(", ");
                self.children(&e.children)?;
                self.put(")");
                if let Some(a) = attr(e, "ssrFallback") {
                    self.put(".fallback(");
                    self.node_value(a)?;
                    self.put(")");
                }
                Ok(())
            }
            Some(c)
                if c.is_uppercase()
                    || e.name
                        .rsplit('.')
                        .next()
                        .is_some_and(|n| n.starts_with(char::is_uppercase)) =>
            {
                self.server_component(e)
            }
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

    /// `<Card venue={v} />` becomes `Card(CardProps { venue: v })`;
    /// `<Footer />` becomes `Footer()`.
    fn server_component(&mut self, e: &Element) -> Result<()> {
        let path = e.name.replace('.', "::");
        let key = attr(e, "key");
        if key.is_some() {
            self.put(&format!("{RT}::keyed("));
        }
        self.put(&format!("{RT}::component!({path}("));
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
        if let Some(key) = key {
            self.put(", ");
            self.value(key)?;
            self.put(")");
        }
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

fn attr<'e>(e: &'e Element, name: &str) -> Option<&'e Attr> {
    e.attrs.iter().find(|a| a.name == name)
}
