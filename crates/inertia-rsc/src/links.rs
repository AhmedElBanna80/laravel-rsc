//! Do the links of the app lead to one of its routes?

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use laravel::foundation::Application;

use crate::files::decoded;
use crate::page_query::PageQuery;
use crate::typescript::{queries, up_to_date};

/// A `<Link>` in an `.rsx` file whose address is written there. The compiler writes these for tests only.
#[doc(hidden)]
#[derive(Debug)]
pub struct LinkTo {
    /// `/films/{}`: as in `format!`, with something else at each `{…}`.
    pub address: &'static str,
    pub module: &'static str,
    pub line: u32,
}
inventory::collect!(LinkTo);

/// See [`check_links!`](crate::check_links).
#[doc(hidden)]
#[track_caller]
pub fn check_links(app: &Application, folder: &str) {
    let all: Vec<_> = inventory::iter::<PageQuery>()
        .filter(|query| !is_of_a_test(query.module))
        .collect();
    assert!(
        inventory::iter::<LinkTo>().next().is_some()
            || of_this_crate(&all),
        "this test sees no links. Put it in the crate that has the .rsx files, in `src` and not in `tests/`"
    );
    let patterns: BTreeSet<&str> = app
        .routes()
        .iter()
        .filter(|route| {
            route
                .methods
                .iter()
                .any(|method| method == "GET" || method == "ANY")
        })
        .map(|route| route.uri.as_str())
        // Laravel's name for "anything else", which answers that there is no such page.
        .filter(|uri| !uri.ends_with("{fallback}"))
        .collect();
    let folder = Path::new(folder);
    let mut wrong = String::new();
    for link in inventory::iter::<LinkTo>() {
        let path = path_of(link.address);
        let file = path
            .strip_prefix('/')
            .filter(|file| !file.is_empty() && !file.contains("..") && !file.contains(HOLE));
        if patterns.iter().any(|pattern| leads_to(&path, pattern))
            || file.is_some_and(|file| folder.join("public").join(file).is_file())
        {
            continue;
        }
        let LinkTo {
            address,
            module,
            line,
        } = link;
        let _ = write!(
            wrong,
            "\n  {address} in {module}, line {line} of its .rsx file"
        );
    }
    assert!(
        wrong.is_empty(),
        "these links lead to no route of the app:{wrong}"
    );
    let (types, queries) = page_queries(&patterns, &all);
    let code = declaration(&patterns, &types, &queries);
    up_to_date(
        folder,
        [(FILE.to_owned(), code)].into(),
        "the list of the app's addresses",
    );
}

/// No Rust module can have this name, so no file of actions has it. The reader of the components' props skips it.
const FILE: &str = "app-routes.d.ts";

/// Stands for a `{…}`. No address can have it.
const HOLE: char = '\u{0}';

/// The path of an address, with [`HOLE`] for what is not known, as the router reads it.
fn path_of(address: &str) -> String {
    let path = written_path(address);
    decoded(&path).unwrap_or(path)
}

fn written_path(address: &str) -> String {
    let mut path = String::new();
    let mut rest = address.trim().chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '{' | '}' if rest.peek() == Some(&c) => {
                rest.next();
                path.push(c);
            }
            '{' => {
                rest.by_ref().find(|&c| c == '}');
                path.push(HOLE);
            }
            '?' | '#' => break,
            c => path.push(c),
        }
    }
    path
}

/// `/films/7` or `/films/{…}` and the pattern `/films/{film}`.
fn leads_to(path: &str, pattern: &str) -> bool {
    fn segments(text: &str) -> Vec<&str> {
        let text = text.strip_prefix('/').unwrap_or(text);
        let text = text.strip_suffix('/').unwrap_or(text);
        if text.is_empty() {
            Vec::new()
        } else {
            text.split('/').collect()
        }
    }
    let (path, pattern) = (segments(path), segments(pattern));
    let mut path = path.iter();
    for expected in &pattern {
        if expected.starts_with("{*") {
            return path.next().is_some();
        }
        let optional = expected.ends_with("?}");
        match path.next() {
            Some(segment) if !segment.is_empty() && segment_fits(segment, expected) => {}
            None if optional => return true,
            _ => return false,
        }
    }
    path.next().is_none()
}

/// Can both stand for the same text? `film-{…}.html` and `{name}.html`, for example.
fn segment_fits(segment: &str, pattern: &str) -> bool {
    let mut holes = String::new();
    let mut inside = false;
    for c in pattern.chars() {
        match c {
            '{' => {
                inside = true;
                holes.push(HOLE);
            }
            '}' => inside = false,
            c if !inside => holes.push(c),
            _ => {}
        }
    }
    let (a, b): (Vec<char>, Vec<char>) = (segment.chars().collect(), holes.chars().collect());
    // `fits[j]`: the rest of `a` from here and the rest of `b` from `j` can be the same.
    let mut fits = vec![false; b.len() + 1];
    for i in (0..=a.len()).rev() {
        let after = fits.clone();
        for j in (0..=b.len()).rev() {
            let (hole_a, hole_b) = (a.get(i) == Some(&HOLE), b.get(j) == Some(&HOLE));
            fits[j] = if i == a.len() && j == b.len() {
                true
            } else if hole_a {
                after[j] || (j < b.len() && fits[j + 1])
            } else if hole_b {
                fits[j + 1] || (i < a.len() && after[j])
            } else {
                i < a.len() && j < b.len() && a[i] == b[j] && after[j + 1]
            };
        }
    }
    fits[0]
}

/// As with actions: in a module called `tests`, whatever the crate is called.
fn is_of_a_test(module: &str) -> bool {
    module.split("::").skip(1).any(|module| module == "tests")
}

/// A test in `tests/` also sees the queries of the app's library, but not its links.
fn of_this_crate(queries: &[&PageQuery]) -> bool {
    queries.iter().any(|query| query.in_test)
}

/// The TypeScript types of the page queries, and what each is called, by its route.
#[track_caller]
fn page_queries(
    patterns: &BTreeSet<&str>,
    all: &[&'static PageQuery],
) -> (String, BTreeMap<&'static str, String>) {
    let mut paths = BTreeSet::new();
    for query in all {
        let PageQuery {
            path, module, name, ..
        } = query;
        assert!(
            patterns
                .iter()
                .any(|pattern| pattern.trim_matches('/') == path.trim_matches('/')),
            "`{name}` in {module} is the query of {path}, which is no route of the app"
        );
        assert!(
            paths.insert(path.trim_matches('/')),
            "{path} has two structs with #[page_query]. One is `{name}` in {module}"
        );
        (query.try_it)();
    }
    queries(all.iter().copied()).unwrap_or_else(|clash| panic!("{clash}"))
}

/// For TypeScript, which can say "starts with" but not "one segment".
fn declaration(patterns: &BTreeSet<&str>, types: &str, queries: &BTreeMap<&str, String>) -> String {
    let mut paths = BTreeSet::new();
    // Those with `_` are of Laravel itself, and no pages.
    for pattern in patterns
        .iter()
        .filter(|pattern| !pattern.trim_start_matches('/').starts_with('_'))
    {
        let mut path = String::new();
        let segments = pattern
            .trim_matches('/')
            .split('/')
            .filter(|segment| !segment.is_empty());
        for segment in segments {
            if segment.starts_with('{') && segment.ends_with("?}") {
                paths.insert(if path.is_empty() {
                    "/".to_owned()
                } else {
                    path.clone()
                });
            }
            path.push('/');
            let mut inside = false;
            for c in segment.chars() {
                match c {
                    '{' => {
                        inside = true;
                        path.push_str("${string}");
                    }
                    '}' => inside = false,
                    _ if inside => {}
                    '`' | '\\' | '$' => path.extend(['\\', c]),
                    c => path.push(c),
                }
            }
        }
        paths.insert(if path.is_empty() {
            "/".to_owned()
        } else {
            path
        });
    }
    if paths.is_empty() {
        // Any address will do.
        return "// The app has no pages yet. Written by inertia-rsc.\nexport {};\n".to_owned();
    }
    let mut out = "\
// The addresses of the app's pages, for `<Link>` and `useRouter`. Written by inertia-rsc from the
// routes, in the test with `check_links!`. Do not edit or format this file.
export {};
"
    .to_owned();
    out.push_str(types);
    out.push_str(
        "
declare module 'inertia-rsc/navigation' {
  interface Addresses {
    path:
",
    );
    for path in paths {
        let _ = writeln!(out, "      | `{path}`");
    }
    out.truncate(out.trim_end().len());
    out.push_str(";\n");
    if !queries.is_empty() {
        out.push_str("    /** What `href` takes, by the route. */\n    queries: {\n");
        for (path, name) in queries {
            let _ = writeln!(out, "      '{path}': {name};");
        }
        out.push_str("    };\n");
    }
    out + "  }\n}\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_and_a_route() {
        let fits = |address: &str, pattern: &str| leads_to(&path_of(address), pattern);
        assert!(fits("/", "/"));
        assert!(fits("/films/7?from=a/b#top", "/films/{film}"));
        assert!(fits("/films/{}", "/films/{film}"));
        assert!(fits(" /films/{id}/ ", "films/{film}"));
        assert!(fits("/films/{}/edit", "/films/{film}/edit"));
        assert!(fits("/{}/{}", "/films/{film}"));
        assert!(fits("/films", "/films/{genre?}"));
        assert!(fits("/docs/a/b/c", "/docs/{*path}"));
        assert!(fits("/feed-{}.xml", "/feed-{name}.xml"));
        assert!(fits("/a{{b}}", "/a{b}"));
        assert!(!fits("/film/{}", "/films/{film}"));
        assert!(!fits("/films", "/films/{film}"));
        assert!(!fits("/films/{}/edit", "/films/{film}"));
        assert!(!fits("/films/{}.html", "/films/index.json"));
        assert!(!fits("/docs", "/docs/{*path}"));
        assert!(fits("/caf%C3%A9", "/café"));
        assert!(!fits("/films//7", "/films/{film}"));
        assert!(!fits("/films//", "/films/{film}"));
    }

    #[test]
    fn the_addresses_for_typescript() {
        let patterns = [
            "/",
            "/films/{film}",
            "/list/{genre?}",
            "/docs/{*path}",
            "/_health",
        ]
        .into();
        let code = declaration(&patterns, "", &BTreeMap::new());
        let lines: Vec<_> = code
            .lines()
            .filter(|line| line.contains("| `"))
            .map(str::trim)
            .collect();
        assert_eq!(
            lines,
            [
                "| `/`",
                "| `/docs/${string}`",
                "| `/films/${string}`",
                "| `/list`",
                "| `/list/${string}`;"
            ]
        );
        assert!(!declaration(&["/_health"].into(), "", &BTreeMap::new()).contains("Addresses"));
    }

    #[derive(serde::Serialize, ts_rs::TS)]
    struct Filters {
        page: u32,
        genre: Option<String>,
    }
    impl Default for Filters {
        fn default() -> Self {
            Self {
                page: 1,
                genre: None,
            }
        }
    }
    const fn of(path: &'static str) -> PageQuery {
        PageQuery {
            path,
            typed: |types| types.name::<Filters>(),
            try_it: crate::try_query::<Filters>,
            in_test: true,
            module: "app",
            name: "Filters",
        }
    }
    static FILMS: PageQuery = of("/films/{film}");
    static HOME: PageQuery = of("/");

    #[test]
    fn the_queries_for_typescript() {
        let patterns = ["/", "/films/{film}"].into();
        let (types, queries) = page_queries(&patterns, &[&FILMS, &HOME]);
        let code = declaration(&patterns, &types, &queries);
        assert_eq!(code.matches("type Filters = ").count(), 1, "{code}");
        assert!(code.contains("page: number"), "{code}");
        assert!(code.contains(
            "    queries: {\n      '/': Filters;\n      '/films/{film}': Filters;\n    };\n  }\n}\n"
        ));
    }

    #[test]
    #[should_panic(expected = "`Filters` in app is the query of /films/{film}, which is no route")]
    fn a_query_of_an_unknown_route() {
        page_queries(&["/", "/films/{id}"].into(), &[&HOME, &FILMS]);
    }

    #[test]
    fn a_query_of_a_test_is_left_out() {
        assert!(is_of_a_test("app::films::tests"));
        assert!(!is_of_a_test("tests::films"));
    }

    #[test]
    fn a_query_of_another_crate_does_not_show_that_links_are_seen() {
        static OF_A_LIBRARY: PageQuery = PageQuery {
            in_test: false,
            ..of("/")
        };
        assert!(!of_this_crate(&[&OF_A_LIBRARY]));
        assert!(of_this_crate(&[&OF_A_LIBRARY, &HOME]));
    }

    mod other {
        #[derive(serde::Serialize, Default, ts_rs::TS)]
        pub struct Filters {
            range: Range,
        }
        #[derive(serde::Serialize, Default, ts_rs::TS)]
        struct Range {
            from: u32,
        }
    }

    #[test]
    #[should_panic(expected = "are both called `Filters`")]
    fn two_types_with_one_name() {
        static OTHER: PageQuery = PageQuery {
            typed: |types| types.name::<other::Filters>(),
            ..of("/")
        };
        page_queries(&["/", "/films/{film}"].into(), &[&OTHER, &FILMS]);
    }

    #[test]
    #[should_panic(expected = "`range` of")]
    fn an_object_in_a_query() {
        static OTHER: PageQuery = PageQuery {
            try_it: crate::try_query::<other::Filters>,
            ..of("/")
        };
        page_queries(&["/"].into(), &[&OTHER]);
    }

    #[test]
    #[should_panic(expected = "/ has two structs with #[page_query]")]
    fn two_queries_of_one_route() {
        page_queries(&["/"].into(), &[&HOME, &HOME]);
    }
}
