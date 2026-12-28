//! CSS written as a text, turned into the object that React wants.

use crate::rust_rsc::{Props, Value};

/// A style for a client component: `<Card style={style("position: relative; height: 100px")} />`.
///
/// Elements don't need it: `<div style="position: relative">` works.
///
/// ```
/// assert!(!inertia_rsc::style("margin-top: 4px; --gap: 2px").is_empty());
/// ```
#[must_use]
pub fn style(css: &str) -> Props {
    let mut props = Props::new();
    for rule in split(css, ';') {
        // Only the first colon: a value has its own, such as in an address.
        let Some((name, value)) = rule.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if !name.is_empty() && !value.is_empty() {
            props.insert(react_name(name), value);
        }
    }
    props
}

/// The `style` of an element, when it is a text.
pub(crate) fn react_style(props: &mut Props) {
    let Some(Value::String(css)) = props.get("style") else {
        return;
    };
    let object = style(css);
    props.insert("style", Value::Object(object));
}

/// `font-size` is `fontSize`, `-webkit-line-clamp` is `WebkitLineClamp`, `--gap` stays.
fn react_name(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_owned();
    }
    let name = name.to_ascii_lowercase();
    let mut out = String::new();
    let mut upper = false;
    for letter in name
        .strip_prefix("-ms-")
        .map_or(name.as_str(), |_| &name[1..])
        .chars()
    {
        match letter {
            '-' => upper = true,
            letter if upper => {
                out.push(letter.to_ascii_uppercase());
                upper = false;
            }
            letter => out.push(letter),
        }
    }
    out
}

/// The parts between `separator`, except inside quotes and brackets.
fn split(css: &str, separator: char) -> Vec<&str> {
    let (mut parts, mut start, mut depth, mut quote, mut escaped) =
        (Vec::new(), 0, 0_usize, None, false);
    for (index, letter) in css.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (letter, quote) {
            ('\\', _) => escaped = true,
            (letter, Some(open)) => {
                if letter == open {
                    quote = None;
                }
            }
            ('"' | '\'', None) => quote = Some(letter),
            ('(', None) => depth += 1,
            (')', None) => depth = depth.saturating_sub(1),
            (letter, None) if letter == separator && depth == 0 => {
                parts.push(&css[start..index]);
                start = index + letter.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&css[start..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(css: &str) -> Vec<(String, String)> {
        style(css)
            .iter()
            .map(|(name, value)| match value {
                Value::String(value) => (name.to_owned(), value.clone()),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn names_are_the_ones_of_react() {
        assert_eq!(
            entries("font-size: 4px; -webkit-line-clamp: 2; -ms-flex: 1; --my-Gap: 2px;COLOR:red;"),
            pairs(&[
                ("fontSize", "4px"),
                ("WebkitLineClamp", "2"),
                ("msFlex", "1"),
                ("--my-Gap", "2px"),
                ("color", "red")
            ])
        );
    }

    #[test]
    fn a_value_keeps_its_own_colons_and_semicolons() {
        assert_eq!(
            entries(
                "background: url(data:image/png;base64,AA); content: \"a;b\\\";c\"; broken; : x"
            ),
            pairs(&[
                ("background", "url(data:image/png;base64,AA)"),
                ("content", "\"a;b\\\";c\"")
            ])
        );
    }
}
