//! The pages are the README and the guides of this repository. Each chapter becomes an `.mdx` file, which the
//! library compiles like one that is written by hand. A link that leads nowhere stops the build.
use std::collections::HashMap;
use std::{env, fs, path::Path};

use inertia_rsc_build::{headings, Compiler};
use pulldown_cmark::{Event, Options, Parser};

/// The file, the address of its page, and the name of the page. The README has a page for each chapter.
const GUIDES: [(&str, &str, &str); 4] = [
    (
        "docs/from-nextjs.md",
        "coming-from-nextjs",
        "Coming from Next.js",
    ),
    (
        "docs/deploying.md",
        "deploying",
        "Putting an app on a server",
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
}

fn main() {
    let read = |file: &str| {
        println!("cargo::rerun-if-changed={ROOT}/{file}");
        fs::read_to_string(format!("{ROOT}/{file}")).unwrap_or_else(|e| panic!("{file}: {e}"))
    };
    let mut chapters = readme(&read("README.md"));
    for (file, slug, title) in GUIDES {
        let markdown = read(file);
        // The name of the guide, which the page shows itself.
        let markdown = markdown[headings(&markdown)[0].range.end..].to_owned();
        chapters.push(Chapter {
            file,
            slug: slug.into(),
            title: title.into(),
            markdown,
        });
    }

    // Where each heading is: `README.md#set-up` is on `/set-up`.
    let mut places = HashMap::new();
    for Chapter {
        file,
        slug,
        markdown,
        ..
    } in &chapters
    {
        places
            .entry((*file).to_owned())
            .or_insert(format!("/{slug}"));
        if *file == "README.md" {
            places.insert(format!("README.md#{slug}"), format!("/{slug}"));
        }
        for heading in headings(markdown) {
            places.insert(
                format!("{file}#{}", heading.id),
                format!("/{slug}#{}", heading.id),
            );
        }
    }

    fs::create_dir_all(CHAPTERS).expect("a folder for the chapters");
    let (mut modules, mut list, mut files) = (String::new(), String::new(), HashMap::new());
    for chapter in &chapters {
        let module = format!("page_{}", chapter.slug.replace('-', "_"));
        let file = Path::new(CHAPTERS).join(format!("{module}.mdx"));
        // Only what has changed, or each build would ask for another one.
        if fs::read_to_string(&file).ok().as_ref() != Some(&chapter.markdown) {
            fs::write(&file, &chapter.markdown).expect("a chapter is written");
        }
        modules += &format!("inertia_rsc::rsx_mod!(pub chapters::{module});\n");
        list += &format!(
            "Chapter {{ slug: {:?}, title: {:?}, guide: {}, headings: {module}::HEADINGS, sections: &{:?}, content: {module}::Content }},\n",
            chapter.slug, chapter.title, chapter.file != "README.md", sections(chapter),
        );
        files.insert(file, chapter.file);
    }
    for old in fs::read_dir(CHAPTERS).expect("it was made").flatten() {
        if !files.contains_key(&old.path()) {
            fs::remove_file(old.path()).expect("a chapter that is gone is removed");
        }
    }
    let out = env::var("OUT_DIR").expect("Cargo sets it");
    let source = format!("{modules}\npub static CHAPTERS: &[Chapter] = &[\n{list}];\n");
    fs::write(Path::new(&out).join("chapters.rs"), source).expect("the list is written");

    Compiler::new("resources/rsx")
        .mdx_components("crate::site", ["a", "pre"])
        .mdx_highlight()
        .mdx_links(move |file, address| place(files[file], address, &places))
        .run_or_exit();
}

/// One chapter for each `##`, and one for what is before the first.
fn readme(markdown: &str) -> Vec<Chapter> {
    let all = headings(markdown);
    let mut starts = vec![(String::new(), "Introduction".to_owned(), all[0].range.end)];
    let mut ends = Vec::new();
    for heading in all.into_iter().filter(|heading| heading.level == 2) {
        starts.push((heading.id, heading.text, heading.range.end));
        ends.push(heading.range.start);
    }
    ends.push(markdown.len());
    let chapters = starts.into_iter().zip(ends);
    chapters
        .map(|((slug, title, start), end)| Chapter {
            file: "README.md",
            slug,
            title,
            markdown: one_level_up(&markdown[start..end]),
        })
        .collect()
}

/// `###` in the README is under the title of a page here, so it is a `##`.
fn one_level_up(markdown: &str) -> String {
    let mut text = markdown.to_owned();
    for heading in headings(markdown).iter().rev() {
        if heading.level > 2 {
            text.remove(heading.range.start);
        }
    }
    text
}

/// The page of a link in one of the texts, which are written for GitHub.
fn place(file: &str, link: &str, places: &HashMap<String, String>) -> Result<String, String> {
    if link.contains("://") {
        return Ok(link.to_owned());
    }
    let (path, anchor) = link
        .split_once('#')
        .map_or((link, ""), |(path, anchor)| (path, anchor));
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let target = match path.strip_prefix("../") {
        _ if path.is_empty() => file.to_owned(),
        Some(above) => above.to_owned(),
        None if folder.is_empty() => path.to_owned(),
        None => format!("{folder}/{path}"),
    };
    if !Path::new(ROOT).join(&target).exists() {
        return Err(format!(
            "{file} has a link to {link}, and there is no such file"
        ));
    }
    if !places.contains_key(&target) {
        return Ok(String::new()); // A file that this site does not show: only the text.
    }
    let whole = if anchor.is_empty() {
        target
    } else {
        format!("{target}#{anchor}")
    };
    let place = places.get(&whole).cloned();
    place.ok_or_else(|| format!("{file} has a link to {link}, and there is no such heading"))
}

/// For the search: the id of a heading, its text, and the words under it.
fn sections(chapter: &Chapter) -> Vec<(String, String, String)> {
    let mut starts = vec![(String::new(), chapter.title.clone(), 0)];
    let mut ends = Vec::new();
    for heading in headings(&chapter.markdown) {
        ends.push(heading.range.start);
        starts.push((heading.id, heading.text, heading.range.end));
    }
    ends.push(chapter.markdown.len());
    let sections = starts.into_iter().zip(ends);
    sections
        .map(|((id, heading, start), end)| (id, heading, words(&chapter.markdown[start..end])))
        .collect()
}

fn words(markdown: &str) -> String {
    let mut words = String::new();
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        match event {
            Event::Text(text) | Event::Code(text) => words += &text,
            Event::SoftBreak | Event::HardBreak | Event::End(_) if !words.ends_with(' ') => {
                words.push(' ')
            }
            _ => {}
        }
    }
    words
}
