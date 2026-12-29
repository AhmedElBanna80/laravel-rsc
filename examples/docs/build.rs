//! The pages are the README and the guides of this repository. Each chapter becomes an `.mdx` file, which the
//! library compiles like one that is written by hand. A link that leads nowhere stops the build.
use std::collections::HashMap;
use std::ops::Range;
use std::{env, fs, path::Path};

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// The file, the address of its page, and the name of the page. The README has a page for each chapter.
const GUIDES: [(&str, &str, &str); 3] = [
    (
        "docs/from-nextjs.md",
        "coming-from-nextjs",
        "Coming from Next.js",
    ),
    ("docs/measurements.md", "measurements", "Measurements"),
    ("docs/interface.md", "interface", "The interface"),
];
const ROOT: &str = "../..";
const CHAPTERS: &str = "resources/rsx/chapters";

struct Chapter {
    file: &'static str,
    slug: String,
    title: String,
    markdown: String,
    headings: Vec<Heading>,
}

struct Heading {
    level: HeadingLevel,
    range: Range<usize>,
    markdown: String,
    text: String,
    id: String,
}

fn main() {
    let read = |file: &str| {
        println!("cargo::rerun-if-changed={ROOT}/{file}");
        fs::read_to_string(format!("{ROOT}/{file}")).unwrap_or_else(|e| panic!("{file}: {e}"))
    };
    let mut chapters = readme(&read("README.md"));
    for (file, slug, title) in GUIDES {
        let markdown = read(file);
        let mut headings = headings(&markdown);
        let first = headings.remove(0); // The name of the guide, which the page shows itself.
        let rest = markdown[first.range.end..].to_owned();
        for heading in &mut headings {
            heading.range =
                heading.range.start - first.range.end..heading.range.end - first.range.end;
        }
        chapters.push(Chapter {
            file,
            slug: slug.into(),
            title: title.into(),
            markdown: rest,
            headings,
        });
    }

    // Where each heading is: `README.md#set-up` is on `/set-up`.
    let mut places = HashMap::new();
    for chapter in &chapters {
        places
            .entry(chapter.file.to_owned())
            .or_insert(address(&chapter.slug));
        if chapter.file == "README.md" {
            places.insert(
                format!("README.md#{}", chapter.slug),
                address(&chapter.slug),
            );
        }
        for heading in &chapter.headings {
            places.insert(
                format!("{}#{}", chapter.file, heading.id),
                format!("{}#{}", address(&chapter.slug), heading.id),
            );
        }
    }

    fs::create_dir_all(CHAPTERS).expect("a folder for the chapters");
    let (mut modules, mut list, mut files) = (String::new(), String::new(), Vec::new());
    for chapter in &chapters {
        let module = format!("page_{}", chapter.slug.replace('-', "_"));
        let file = Path::new(CHAPTERS).join(format!("{module}.mdx"));
        let text = mdx(chapter, &places);
        // Only what has changed, or each build would ask for another one.
        if fs::read_to_string(&file).ok().as_ref() != Some(&text) {
            fs::write(&file, text).expect("a chapter is written");
        }
        files.push(file);
        modules += &format!("inertia_rsc::rsx_mod!(pub chapters::{module});\n");
        let headings: Vec<_> = chapter
            .headings
            .iter()
            .map(|heading| {
                (
                    heading.level == HeadingLevel::H2,
                    &heading.id,
                    &heading.text,
                )
            })
            .collect();
        list += &format!(
            "Chapter {{ slug: {:?}, title: {:?}, guide: {}, headings: &{headings:?}, sections: &{:?}, content: {module}::Content }},\n",
            chapter.slug, chapter.title, chapter.file != "README.md", sections(chapter),
        );
    }
    for old in fs::read_dir(CHAPTERS).expect("it was made").flatten() {
        if !files.contains(&old.path()) {
            fs::remove_file(old.path()).expect("a chapter that is gone is removed");
        }
    }
    let out = env::var("OUT_DIR").expect("Cargo sets it");
    let source = format!("{modules}\npub static CHAPTERS: &[Chapter] = &[\n{list}];\n");
    fs::write(Path::new(&out).join("chapters.rs"), source).expect("the list is written");

    inertia_rsc_build::Compiler::new("resources/rsx")
        .mdx_components("crate::site", ["pre"])
        .run_or_exit();
}

fn address(slug: &str) -> String {
    format!("/{slug}")
}

fn parser(markdown: &str) -> impl Iterator<Item = (Event<'_>, Range<usize>)> {
    Parser::new_ext(markdown, Options::ENABLE_TABLES).into_offset_iter()
}

/// One chapter for each `##`, and one for what is before the first.
fn readme(markdown: &str) -> Vec<Chapter> {
    let all = headings(markdown);
    let title = all.first().expect("the README has a name");
    let mut starts = vec![(String::new(), "Introduction".to_owned(), title.range.end)];
    let mut ends = Vec::new();
    for heading in all
        .iter()
        .filter(|heading| heading.level == HeadingLevel::H2)
    {
        starts.push((heading.id.clone(), heading.text.clone(), heading.range.end));
        ends.push(heading.range.start);
    }
    ends.push(markdown.len());
    let chapters = starts.into_iter().zip(ends);
    chapters
        .map(|((slug, title, start), end)| {
            let markdown = markdown[start..end].to_owned();
            let headings = headings(&markdown);
            Chapter {
                file: "README.md",
                slug,
                title,
                markdown,
                headings,
            }
        })
        .collect()
}

fn headings(markdown: &str) -> Vec<Heading> {
    let mut found: Vec<Heading> = Vec::new();
    let mut inside = false;
    for (event, range) in parser(markdown) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                inside = true;
                let own = markdown[range.clone()]
                    .trim()
                    .trim_start_matches('#')
                    .trim()
                    .to_owned();
                found.push(Heading {
                    level,
                    range,
                    markdown: own,
                    text: String::new(),
                    id: String::new(),
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                inside = false;
                let last = found.last_mut().expect("it has started");
                last.id = id(&last.text);
            }
            Event::Text(text) | Event::Code(text) if inside => {
                found.last_mut().expect("it has started").text += &text
            }
            _ => {}
        }
    }
    found
}

/// As GitHub makes them, so that a link works in both places.
fn id(text: &str) -> String {
    let kept = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect::<String>();
    kept.replace(' ', "-")
}

/// The chapter with ids on its headings, and with links that lead to pages of this site.
fn mdx(chapter: &Chapter, places: &HashMap<String, String>) -> String {
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    for Heading {
        level,
        range,
        markdown,
        id,
        ..
    } in &chapter.headings
    {
        changes.push((
            range.clone(),
            format!("<{level} id=\"{id}\">{markdown}</{level}>\n"),
        ));
    }
    for (event, range) in parser(&chapter.markdown) {
        let Event::Start(Tag::Link { dest_url, .. }) = event else {
            continue;
        };
        if dest_url.contains("://") {
            continue;
        }
        let whole = &chapter.markdown[range.clone()];
        let text = whole
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(&format!("]({dest_url})")));
        let text = text.unwrap_or_else(|| {
            panic!(
                "{}: write this link as [text](address): {whole}",
                chapter.file
            )
        });
        changes.push((
            range,
            match place(chapter.file, &dest_url, places) {
                Some(place) => format!("[{text}]({place})"),
                None => text.to_owned(), // A file that this site does not show.
            },
        ));
    }
    changes.sort_by_key(|(range, _)| range.start);
    let (mut out, mut at) = (String::new(), 0);
    for (range, new) in changes {
        assert!(range.start >= at, "{}: a link in a heading", chapter.file);
        out += &chapter.markdown[at..range.start];
        out += &new;
        at = range.end;
    }
    out + &chapter.markdown[at..]
}

fn place(file: &str, link: &str, places: &HashMap<String, String>) -> Option<String> {
    let (path, anchor) = link
        .split_once('#')
        .map_or((link, None), |(path, anchor)| (path, Some(anchor)));
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let target = match path.strip_prefix("../") {
        _ if path.is_empty() => file.to_owned(),
        Some(above) => above.to_owned(),
        None if folder.is_empty() => path.to_owned(),
        None => format!("{folder}/{path}"),
    };
    assert!(
        Path::new(ROOT).join(&target).exists(),
        "{file}: no file at {link}"
    );
    let page = places.get(&target)?;
    match anchor {
        None => Some(page.clone()),
        Some(anchor) => Some(
            places
                .get(&format!("{target}#{anchor}"))
                .unwrap_or_else(|| panic!("{file}: no heading at {link}"))
                .clone(),
        ),
    }
}

/// For the search: the id of a heading, its text, and the words under it.
fn sections(chapter: &Chapter) -> Vec<(String, String, String)> {
    let mut found = vec![(String::new(), chapter.title.clone(), String::new())];
    let mut headings = chapter.headings.iter();
    let mut inside = false;
    for (event, _) in parser(&chapter.markdown) {
        let words = &mut found.last_mut().expect("there is one").2;
        match event {
            Event::Start(Tag::Heading { .. }) => {
                inside = true;
                let Heading { id, text, .. } = headings.next().expect("as many as before");
                found.push((id.clone(), text.clone(), String::new()));
            }
            Event::End(TagEnd::Heading(_)) => inside = false,
            Event::Text(text) | Event::Code(text) if !inside => *words += &text,
            Event::SoftBreak | Event::HardBreak | Event::End(_) if !words.ends_with(' ') => {
                words.push(' ')
            }
            _ => {}
        }
    }
    found
}
