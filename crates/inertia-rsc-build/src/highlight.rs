//! Colours for code in Markdown, as HTML with a class for each kind of word. It reads words and not
//! grammar, so it can be wrong about one, but it never changes the code itself.

#[derive(Clone, Copy, PartialEq)]
enum Language {
    Rust,
    Script,
    Json,
    Toml,
    Shell,
}

const RUST: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];
const SCRIPT: &[&str] = &[
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "of",
    "return",
    "static",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "yield",
];
const VALUES: &[&str] = &["false", "null", "true"];

/// The pieces of the code, each with its class or `""`. `None` for a language that it does not know.
pub(crate) fn pieces<'a>(code: &'a str, language: &str) -> Option<Vec<(&'static str, &'a str)>> {
    let language = match language {
        "rust" | "rs" | "rsx" => Language::Rust,
        "js" | "jsx" | "ts" | "tsx" | "javascript" | "typescript" => Language::Script,
        "json" => Language::Json,
        "toml" => Language::Toml,
        "sh" | "bash" | "shell" => Language::Shell,
        _ => return None,
    };
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let (length, class) = next(code, at, language);
        pieces.push((class, &code[at..at + length]));
        at += length;
    }
    Some(pieces)
}

pub(crate) fn html(pieces: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (class, text) in pieces {
        let text = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        match *class {
            "" => out.push_str(&text),
            class => out.push_str(&format!("<span class=\"hl-{class}\">{text}</span>")),
        }
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// How long the piece at `at` is, and its class.
fn next(code: &str, at: usize, language: Language) -> (usize, &'static str) {
    use Language::{Json, Rust, Script, Shell, Toml};
    let rest = &code[at..];
    let first = rest.chars().next().expect("is not empty");
    let before = code[..at].chars().next_back();
    let line = rest.find('\n').unwrap_or(rest.len());
    let starts_line = code[..at]
        .rsplit('\n')
        .next()
        .is_some_and(|start| start.trim().is_empty());

    if matches!(language, Rust | Script) {
        // Not the one in `https://`.
        if rest.starts_with("//") && before != Some(':') {
            return (line, "comment");
        }
        if rest.starts_with("/*") {
            return (rest.find("*/").map_or(rest.len(), |end| end + 2), "comment");
        }
        if first == '<' && !before.is_some_and(|c| is_word(c) || c == ':') {
            let name = rest[1..].strip_prefix('/').unwrap_or(&rest[1..]);
            let start = rest.len() - name.len();
            let end = name
                .find(|c| !is_word(c) && !matches!(c, '.' | '-'))
                .unwrap_or(name.len());
            if name.starts_with(|c: char| c.is_alphabetic()) {
                return (start + end, "tag");
            }
        }
    }
    if matches!(language, Toml | Shell) && first == '#' && before.is_none_or(char::is_whitespace) {
        return (line, "comment");
    }
    if language == Toml && first == '[' && starts_line {
        return (line, "keyword");
    }
    if language == Rust && (rest.starts_with("#[") || rest.starts_with("#![")) {
        return (attribute(rest), "meta");
    }
    if language == Rust && first == '\'' {
        // A letter, or else the name of a lifetime.
        let end = match rest[1..].strip_prefix('\\') {
            Some(escaped) => escaped
                .get(1..)
                .and_then(|rest| rest.find('\''))
                .map(|end| end + 4),
            None => {
                let letter = rest[1..].chars().next().map_or(0, char::len_utf8);
                rest[1 + letter..].starts_with('\'').then_some(letter + 2)
            }
        };
        return end.map_or((1, ""), |end| (end, "string"));
    }
    let can_quote = match first {
        '"' => true,
        '\'' => matches!(language, Script | Toml | Shell),
        '`' => language == Script,
        _ => false,
    };
    if can_quote {
        let lines = first == '`' || matches!(language, Rust | Shell);
        if let Some(end) = quoted(rest, first, lines) {
            return (end, "string");
        }
    }
    if first.is_ascii_digit() {
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
            .unwrap_or(rest.len());
        // `0..3` and `1.max(2)`: a number ends before a point that has no digit after it.
        let number = &rest[..end];
        let point = number
            .match_indices('.')
            .find(|(point, _)| !number[point + 1..].starts_with(|c: char| c.is_ascii_digit()));
        return (point.map_or(end, |(point, _)| point), "number");
    }
    if is_word(first) {
        let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        let keywords = match language {
            Rust => RUST,
            Script => SCRIPT,
            Json | Toml => VALUES,
            Shell => &[],
        };
        // `route.type` is a name.
        let class = if keywords.contains(&word) && (before != Some('.') || word == "await") {
            "keyword"
        } else if matches!(language, Shell) {
            if starts_line {
                "function"
            } else {
                ""
            }
        } else if matches!(language, Json | Toml) {
            ""
        } else if after.starts_with('(')
            || (language == Rust && after.starts_with('!') && !after.starts_with("!="))
        {
            "function"
        } else if first.is_uppercase() {
            "type"
        } else {
            ""
        };
        return (end, class);
    }
    (first.len_utf8(), "")
}

/// The length of a text with its quotes. `None` when it does not end where it must.
fn quoted(rest: &str, quote: char, lines: bool) -> Option<usize> {
    let mut escaped = false;
    for (at, c) in rest.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' if !lines => return None,
            c if c == quote => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// `#[action(limit = "[a]")]`, up to the bracket that closes it.
fn attribute(rest: &str) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while let Some(c) = rest[at..].chars().next() {
        match c {
            '"' => {
                at += quoted(&rest[at..], '"', true).unwrap_or(1);
                continue;
            }
            '[' => depth += 1,
            ']' if depth == 1 => return at + 1,
            ']' => depth -= 1,
            _ => {}
        }
        at += c.len_utf8();
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(code: &str, language: &str) -> Option<String> {
        pieces(code, language).map(|pieces| super::html(&pieces))
    }

    /// `[keyword let]` for each word that has a colour.
    fn short(code: &str, language: &str) -> String {
        let html = html(code, language).unwrap();
        let html = html.replace("<span class=\"hl-", "[");
        let html = html.replace("\">", " ").replace("</span>", "]");
        html.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    }

    #[test]
    fn rust() {
        assert_eq!(
            short("#[action(a = \"]\")]\npub fn a<'a>(b: &'a Vec<u8>) { b.len() != 0.5 } // it's", "rust"),
            "[meta #[action(a = \"]\")]]\n[keyword pub] [keyword fn] a<'a>(b: &'a [type Vec]<u8>) { b.[function len]() != [number 0.5] } [comment // it's]"
        );
        assert_eq!(
            short("let x = 'x'; '\\n' '\\u{1}' vec![0..3, 1.max(2)]", "rust"),
            "[keyword let] x = [string 'x']; [string '\\n'] [string '\\u{1}'] [function vec]![[number 0]..[number 3], [number 1].[function max]([number 2])]"
        );
        assert_eq!(
            short("<main className=\"a\"><Card.Top /></main>", "rsx"),
            "[tag <main] className=[string \"a\"]>[tag <Card.Top] />[tag </main]>"
        );
    }

    #[test]
    fn others() {
        assert_eq!(
            short("import a from 'b'; `x\n${y}` // don't", "tsx"),
            "[keyword import] a [keyword from] [string 'b']; [string `x\n${y}`] [comment // don't]"
        );
        assert_eq!(short("isn't\nhttps://a.b", "js"), "isn't\nhttps://a.b");
        assert_eq!(
            short("npm run \"a b\" # why\na#b", "sh"),
            "[function npm] run [string \"a b\"] [comment # why]\n[function a]#b"
        );
        assert_eq!(
            short("[a.b]\nc = [1, true] # d", "toml"),
            "[keyword [a.b]]\nc = [[number 1], [keyword true]] [comment # d]"
        );
        assert_eq!(
            short("{\"a\": null}", "json"),
            "{[string \"a\"]: [keyword null]}"
        );
        assert_eq!(html("a", "cobol"), None);
    }

    /// Whatever it is given: no crash, and the same code when the colours are taken away.
    #[test]
    fn it_only_adds_colours() {
        let pieces = [
            "'", "\"", "`", "\\", "#[", "]", "/*", "*/", "//", "é", "🦀", "0.", "\n", "<", "</",
            "a", "&", "'é'", " ", "\\é",
        ];
        let mut seed = 7_u64;
        for _ in 0..20_000 {
            let mut code = String::new();
            for _ in 0..8 {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                code.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
            }
            for language in ["rust", "tsx", "json", "toml", "sh"] {
                let mut plain = html(&code, language).unwrap().replace("</span>", "");
                while let Some(start) = plain.find("<span class=") {
                    let end = start + plain[start..].find('>').unwrap();
                    plain.replace_range(start..=end, "");
                }
                let plain = plain
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&");
                assert_eq!(plain, code, "{language}");
            }
        }
    }
}
