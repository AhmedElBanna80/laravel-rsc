//! Finds JSX inside Rust source and parses it. Rust itself is only tokenized
//! far enough to skip strings, chars and comments and to match brackets.

use crate::Error;

#[derive(Debug)]
pub enum Piece {
    Rust {
        code: String,
        line: usize,
        /// Its identifiers and keywords, and each `;`. Not what is in texts or comments.
        words: Vec<String>,
    },
    Jsx(Element),
}

#[derive(Debug)]
pub struct Element {
    /// Empty for a fragment.
    pub name: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<Child>,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug)]
pub struct Attr {
    /// [`SPREAD`] for `{...values}`.
    pub name: String,
    pub value: AttrValue,
}

/// No attribute can have this name.
pub const SPREAD: &str = "{...}";

#[derive(Debug)]
pub enum AttrValue {
    True,
    Text(String),
    Expr(Vec<Piece>),
}

#[derive(Debug)]
pub enum Child {
    Text(String),
    Expr(Vec<Piece>),
    Element(Element),
}

type Result<T> = std::result::Result<T, Error>;

pub struct Parser {
    src: Vec<char>,
    pos: usize,
    /// Of the Rust that is being read.
    words: Vec<String>,
}

fn ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}
fn ident_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

impl Parser {
    pub fn new(source: &str) -> Self {
        Parser {
            src: source.chars().collect(),
            pos: 0,
            words: Vec::new(),
        }
    }

    fn at(&self, i: usize) -> char {
        self.src.get(i).copied().unwrap_or('\0')
    }
    fn cur(&self) -> char {
        self.at(self.pos)
    }
    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }
    fn line_col(&self, pos: usize) -> (usize, usize) {
        let before = &self.src[..pos.min(self.src.len())];
        let line = before.iter().filter(|c| **c == '\n').count() + 1;
        let column = before.iter().rev().take_while(|c| **c != '\n').count() + 1;
        (line, column)
    }
    fn err<T>(&self, pos: usize, message: impl Into<String>) -> Result<T> {
        let (line, column) = self.line_col(pos);
        Err(Error {
            message: message.into(),
            line,
            column,
        })
    }
    fn skip_ws(&mut self) {
        while self.cur().is_whitespace() {
            self.pos += 1;
        }
    }

    pub fn file(&mut self) -> Result<Vec<Piece>> {
        Ok(self.rust(None)?.0)
    }

    /// The same for two sources with the same tokens: without comments, and with white space only where it matters.
    pub fn tokens(mut self) -> String {
        const OPERATORS: &str = "&|=<>-+*/!.:%^";
        let mut out = String::with_capacity(self.src.len());
        let mut is_apart = false;
        while !self.eof() {
            let (from, c) = (self.pos, self.cur());
            if c.is_whitespace() {
                self.pos += 1;
                is_apart = true;
                continue;
            }
            let read = match c {
                '/' if matches!(self.at(from + 1), '/' | '*') => {
                    is_apart = true;
                    if self.comment().is_ok() {
                        continue;
                    }
                    Err(())
                }
                '"' => self.string().map_err(drop),
                '\'' => {
                    self.char_or_lifetime();
                    Ok(())
                }
                _ if ident_start(c) => {
                    while ident_part(self.cur()) {
                        self.pos += 1;
                    }
                    let is_raw = matches!(self.src[from..self.pos], ['r'] | ['b' | 'c', 'r']);
                    if is_raw {
                        self.raw_string().map(drop).map_err(drop)
                    } else {
                        Ok(())
                    }
                }
                _ => {
                    self.pos += 1;
                    Ok(())
                }
            };
            // Never closed. Rust will say so.
            if read.is_err() {
                self.pos = self.src.len();
            }
            let before = out.chars().next_back().unwrap_or(' ');
            let is_word = |c: char| ident_part(c) || matches!(c, '"' | '\'');
            if is_apart
                && (is_word(before) && is_word(c)
                    || OPERATORS.contains(before) && OPERATORS.contains(c))
            {
                out.push(' ');
            }
            is_apart = false;
            out.extend(&self.src[from..self.pos.min(self.src.len())]);
        }
        out
    }

    /// Reads Rust. With `open`, stops after the `}` matching that position.
    /// The bool says whether there was anything besides whitespace and comments.
    fn rust(&mut self, open: Option<usize>) -> Result<(Vec<Piece>, bool)> {
        let mut pieces = Vec::new();
        let mut start = self.pos;
        let mut depth = 0usize;
        let mut significant = false;
        // May an expression start here? Decides whether `<` is JSX or less-than.
        let mut expr_start = true;

        while !self.eof() {
            let c = self.cur();
            if c.is_whitespace() {
                self.pos += 1;
                continue;
            }
            if c == '/' && matches!(self.at(self.pos + 1), '/' | '*') {
                self.comment()?;
                continue;
            }
            if c == '}' && depth == 0 && open.is_some() {
                self.push_rust(&mut pieces, start);
                self.pos += 1;
                return Ok((pieces, significant));
            }
            significant = true;
            if c == '<' && expr_start && self.jsx_ahead() {
                self.push_rust(&mut pieces, start);
                pieces.push(Piece::Jsx(self.element()?));
                start = self.pos;
                expr_start = false;
            } else if c == '"' {
                self.string()?;
                expr_start = false;
            } else if c == '\'' {
                self.char_or_lifetime();
                expr_start = false;
            } else if ident_start(c) {
                let from = self.pos;
                while ident_part(self.cur()) {
                    self.pos += 1;
                }
                let word: String = self.src[from..self.pos].iter().collect();
                let raw = matches!(word.as_str(), "r" | "br" | "cr");
                if raw && self.raw_string()? {
                    expr_start = false;
                } else {
                    // b"..", c".." and b'..' are handled by the next iteration.
                    expr_start = matches!(word.as_str(), "return" | "break");
                    self.words.push(word);
                }
            } else {
                match c {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    ';' => self.words.push(";".to_owned()),
                    _ => {}
                }
                let arrow = c == '>' && self.pos > 0 && self.at(self.pos - 1) == '=';
                expr_start =
                    arrow || matches!(c, '(' | '[' | '{' | '}' | ',' | ';' | '=' | '|' | '&');
                self.pos += 1;
            }
        }
        if let Some(open) = open {
            return self.err(open, "this `{` is never closed");
        }
        self.push_rust(&mut pieces, start);
        Ok((pieces, significant))
    }

    fn push_rust(&mut self, pieces: &mut Vec<Piece>, start: usize) {
        if start < self.pos {
            pieces.push(Piece::Rust {
                code: self.src[start..self.pos].iter().collect(),
                line: self.line_col(start).0,
                words: std::mem::take(&mut self.words),
            });
        }
    }

    /// `<` is where an expression may start: a tag, or a type path such as
    /// `<T as Trait>::f()` or `<String>::new()`?
    fn jsx_ahead(&self) -> bool {
        let mut i = self.pos + 1;
        if self.at(i) == '>' {
            return true;
        }
        if !ident_start(self.at(i)) {
            return false;
        }
        while ident_part(self.at(i)) || matches!(self.at(i), '-' | '.' | ':') {
            i += 1;
        }
        if self.at(i) == '<'
            || (self.at(i) == '>' && self.at(i + 1) == ':' && self.at(i + 2) == ':')
        {
            return false;
        }
        while self.at(i).is_whitespace() {
            i += 1;
        }
        !(self.at(i) == 'a' && self.at(i + 1) == 's' && self.at(i + 2).is_whitespace())
    }

    fn comment(&mut self) -> Result<()> {
        let from = self.pos;
        if self.at(self.pos + 1) == '/' {
            while !self.eof() && self.cur() != '\n' {
                self.pos += 1;
            }
            return Ok(());
        }
        let mut depth = 0;
        while !self.eof() {
            match (self.cur(), self.at(self.pos + 1)) {
                ('/', '*') => {
                    depth += 1;
                    self.pos += 2;
                }
                ('*', '/') => {
                    depth -= 1;
                    self.pos += 2;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ => self.pos += 1,
            }
        }
        self.err(from, "this comment is never closed")
    }

    fn string(&mut self) -> Result<()> {
        let from = self.pos;
        self.pos += 1;
        while !self.eof() {
            match self.cur() {
                '\\' => self.pos += 2,
                '"' => {
                    self.pos += 1;
                    return Ok(());
                }
                _ => self.pos += 1,
            }
        }
        self.err(from, "this string is never closed")
    }

    /// Just after an `r`: `r"..."` or `r#"..."#`. False for raw identifiers.
    fn raw_string(&mut self) -> Result<bool> {
        let from = self.pos;
        let mut i = self.pos;
        while self.at(i) == '#' {
            i += 1;
        }
        if self.at(i) != '"' {
            return Ok(false);
        }
        let hashes = i - self.pos;
        i += 1;
        while i < self.src.len() {
            if self.at(i) == '"' && (1..=hashes).all(|n| self.at(i + n) == '#') {
                self.pos = i + 1 + hashes;
                return Ok(true);
            }
            i += 1;
        }
        self.err(from, "this raw string is never closed")
    }

    fn char_or_lifetime(&mut self) {
        if self.at(self.pos + 1) == '\\' {
            self.pos += 3;
            while !self.eof() && self.cur() != '\'' {
                self.pos += 1;
            }
            self.pos += 1;
        } else if self.at(self.pos + 2) == '\'' {
            self.pos += 3;
        } else {
            self.pos += 1; // a lifetime; its name is read as an identifier
        }
    }

    fn tag_name(&mut self) -> String {
        let from = self.pos;
        while ident_part(self.cur()) || matches!(self.cur(), '-' | '.' | ':') {
            self.pos += 1;
        }
        self.src[from..self.pos].iter().collect()
    }

    fn element(&mut self) -> Result<Element> {
        let from = self.pos;
        let (line, column) = self.line_col(from);
        self.pos += 1;
        let name = self.tag_name();
        let mut element = Element {
            name,
            attrs: vec![],
            children: vec![],
            line,
            column,
        };
        loop {
            self.skip_ws();
            match self.cur() {
                '/' if self.at(self.pos + 1) == '>' => {
                    self.pos += 2;
                    return Ok(element);
                }
                '/' if matches!(self.at(self.pos + 1), '/' | '*') => self.comment()?,
                '>' => {
                    self.pos += 1;
                    break;
                }
                c if ident_start(c) => {
                    let at = self.pos;
                    let attr = self.attr()?;
                    if element.attrs.iter().any(|a| a.name == attr.name) {
                        return self.err(at, format!("`{}` is set twice", attr.name));
                    }
                    element.attrs.push(attr);
                }
                '{' => {
                    // Rust's own `..values` is the same wherever it is written, so it must
                    // look that way.
                    let html =
                        element.name.starts_with(char::is_lowercase) && !element.name.contains('.');
                    let spread = self.spread(html || element.attrs.is_empty())?;
                    element.attrs.push(spread);
                }
                _ if self.eof() => {
                    return self.err(from, format!("<{}> is never closed", element.name))
                }
                c => return self.err(self.pos, format!("unexpected `{c}` in <{}>", element.name)),
            }
        }
        self.children(&mut element, from)?;
        Ok(element)
    }

    fn spread(&mut self, first: bool) -> Result<Attr> {
        let from = self.pos;
        self.pos += 1;
        self.skip_ws();
        if (0..3).any(|at| self.at(self.pos + at) != '.') {
            return self.err(from, "expected `name={value}` or `{...values}`");
        }
        self.pos += 3;
        let (pieces, significant) = self.rust(Some(from))?;
        if !significant {
            return self.err(from, "`{...}` has an empty value");
        }
        if !first {
            let written: String = self.src[from..self.pos].iter().collect();
            return self.err(
                from,
                format!(
                    "put `{written}` before the other attributes of a component. Those win over it"
                ),
            );
        }
        Ok(Attr {
            name: SPREAD.to_owned(),
            value: AttrValue::Expr(pieces),
        })
    }

    fn attr(&mut self) -> Result<Attr> {
        let name = self.tag_name();
        self.skip_ws();
        if self.cur() != '=' {
            return Ok(Attr {
                name,
                value: AttrValue::True,
            });
        }
        self.pos += 1;
        self.skip_ws();
        let from = self.pos;
        let value = match self.cur() {
            quote @ ('"' | '\'') => {
                self.pos += 1;
                while !self.eof() && self.cur() != quote {
                    self.pos += 1;
                }
                if self.eof() {
                    return self.err(from, "this string is never closed");
                }
                let raw: String = self.src[from + 1..self.pos].iter().collect();
                self.pos += 1;
                AttrValue::Text(self.entities(&raw, from)?)
            }
            '{' => {
                self.pos += 1;
                let (pieces, significant) = self.rust(Some(from))?;
                if !significant {
                    return self.err(from, format!("`{name}` has an empty value"));
                }
                AttrValue::Expr(pieces)
            }
            _ => return self.err(from, format!("`{name}` needs a \"string\" or a {{value}}")),
        };
        Ok(Attr { name, value })
    }

    fn children(&mut self, element: &mut Element, from: usize) -> Result<()> {
        loop {
            let at = self.pos;
            match self.cur() {
                _ if self.eof() => {
                    return self.err(from, format!("<{}> is never closed", element.name));
                }
                '<' if self.at(self.pos + 1) == '/' => {
                    self.pos += 2;
                    self.skip_ws();
                    let name = self.tag_name();
                    self.skip_ws();
                    if name != element.name || self.cur() != '>' {
                        return self.err(at, format!("expected </{}>", element.name));
                    }
                    self.pos += 1;
                    return Ok(());
                }
                '<' if ident_start(self.at(self.pos + 1)) || self.at(self.pos + 1) == '>' => {
                    let child = self.element()?;
                    element.children.push(Child::Element(child));
                }
                '<' => return self.err(at, "write `&lt;` for a literal `<`"),
                '{' => {
                    self.pos += 1;
                    let (pieces, significant) = self.rust(Some(at))?;
                    if significant {
                        element.children.push(Child::Expr(pieces));
                    }
                }
                _ => {
                    while !self.eof() && !matches!(self.cur(), '<' | '{') {
                        if self.cur() == '}' {
                            return self.err(self.pos, "write `&#125;` for a literal `}`");
                        }
                        self.pos += 1;
                    }
                    let raw: String = self.src[at..self.pos].iter().collect();
                    let text = self.entities(&collapse(&raw), at)?;
                    if !text.is_empty() {
                        element.children.push(Child::Text(text));
                    }
                }
            }
        }
    }

    fn entities(&self, raw: &str, at: usize) -> Result<String> {
        let mut out = String::new();
        let mut rest = raw;
        while let Some(i) = rest.find('&') {
            out.push_str(&rest[..i]);
            rest = &rest[i + 1..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
                .unwrap_or(rest.len());
            if end == 0 || !rest[end..].starts_with(';') {
                out.push('&'); // a plain ampersand
                continue;
            }
            let name = &rest[..end];
            let decoded = if let Some(hex) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(decimal) = name.strip_prefix('#') {
                decimal.parse().ok().and_then(char::from_u32)
            } else {
                Some(match name {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    "nbsp" => '\u{a0}',
                    "copy" => '©',
                    "hellip" => '…',
                    "mdash" => '—',
                    "ndash" => '–',
                    "middot" => '·',
                    "larr" => '←',
                    "rarr" => '→',
                    "times" => '×',
                    _ => '\0',
                })
                .filter(|c| *c != '\0')
            };
            match decoded {
                Some(c) => out.push(c),
                None => {
                    return self.err(
                        at,
                        format!("unknown entity `&{name};`: use the character itself"),
                    )
                }
            }
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }
}

/// JSX whitespace: lines are trimmed where they meet a line break, blank lines
/// disappear, and the remaining lines are joined with one space.
fn collapse(raw: &str) -> String {
    let lines: Vec<&str> = raw.split('\n').collect();
    let last = lines.len() - 1;
    let blank = |c: char| matches!(c, ' ' | '\t' | '\r');
    let kept: Vec<&str> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let line = if i > 0 {
                line.trim_start_matches(blank)
            } else {
                line
            };
            if i < last {
                line.trim_end_matches(blank)
            } else {
                line
            }
        })
        .filter(|line| !line.is_empty())
        .collect();
    kept.join(" ")
}
