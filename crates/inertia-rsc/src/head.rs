//! The title and `<meta>` tags of the built-in `<Head>`, for the first HTML.
//!
//! Inertia puts them in the document while it runs in the browser. In the HTML, Laravel
//! gives its own head precedence, so they are made part of that one.
use laravel::head::{self, Head};

use crate::rust_rsc::{Element, ElementType, Node, Value};

/// Called for every client component. Once the page has been sent it changes nothing.
pub(crate) fn merge(name: &str, element: &Element) {
    if name != "Head" {
        return;
    }
    let mut found = None;
    for child in &element.children {
        collect(child, &mut found);
    }
    // An app's own component of this name has no such tags in it.
    if let Some(found) = found {
        head::merge(found);
    }
}

fn collect(node: &Node, found: &mut Option<Head>) {
    match node {
        Node::Fragment(nodes) | Node::List(nodes) => {
            nodes.iter().for_each(|node| collect(node, found));
        }
        Node::Element(element) => {
            let ElementType::Host(tag) = &element.kind else {
                return;
            };
            let prop = |name| match element.props.get(name) {
                Some(Value::String(text)) => Some(text),
                _ => None,
            };
            let head = || found.clone().unwrap_or_default();
            if tag == "title" {
                let mut title = String::new();
                element
                    .children
                    .iter()
                    .for_each(|node| text(node, &mut title));
                *found = Some(head().exact_title(title));
            } else if let (true, Some(name), Some(content), None) =
                // Laravel's have no `media`. Such a tag comes from Node.
                (tag == "meta", prop("name"), prop("content"), prop("media"))
            {
                *found = Some(head().meta(name, content));
            }
        }
        _ => {}
    }
}

fn text(node: &Node, out: &mut String) {
    match node {
        Node::Text(text) => out.push_str(text),
        Node::Number(number) => out.push_str(&number.to_string()),
        Node::Fragment(nodes) | Node::List(nodes) => nodes.iter().for_each(|node| text(node, out)),
        _ => {}
    }
}
