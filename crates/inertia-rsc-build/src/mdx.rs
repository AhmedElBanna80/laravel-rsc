//! Turns an `.mdx` file (Markdown with components) into the source of an `.rsx` file with one
//! component, `Content`. Tags and `{...}` stay on their own line, so that errors name the right one.
use pulldown_cmark::{Alignment, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};

use std::collections::HashMap;

use crate::{highlight, Error, Heading};

/// Around the number of a tag or `{...}` while the Markdown is read. For private use, so no
/// text has them.
const OPEN: char = '\u{e000}';
const CLOSE: char = '\u{e001}';

/// Something that Markdown must not look into.
struct Piece {
    code: String,
    line: usize,
    kind: Kind,
}

#[derive(Debug, PartialEq, Clone)]
enum Kind {
    Opens(String),
    Closes(String),
    /// `<Chart />` or `{...}`.
    Whole,
}

/// Finds the page for the address of a link, or says why there is none.
pub(crate) type FindPage<'a> = dyn Fn(&str) -> Result<String, String> + 'a;

/// What the app wants of its Markdown.
#[derive(Default, Clone, Copy)]
pub(crate) struct Wishes<'a> {
    /// The HTML tags that the app has a component of its own for, and the module that they are in.
    pub(crate) components: Option<(&'a str, &'a [String])>,
    /// The app's own components for headings have a prop `id`.
    pub(crate) heading_ids: bool,
    pub(crate) highlight: bool,
    pub(crate) link: Option<&'a FindPage<'a>>,
}

const MARKDOWN: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS);

/// What is before the Markdown: `title: …` between two lines `---`, and `use` for the components in it.
struct Top<'a> {
    front_matter: &'a str,
    /// Each with its line.
    uses: Vec<(usize, &'a str)>,
    /// Where the Markdown starts, and its line.
    end: usize,
    line: usize,
}

fn top(source: &str) -> Result<Top<'_>, Error> {
    let mut top = Top {
        front_matter: "",
        uses: Vec::new(),
        end: 0,
        line: 1,
    };
    if let Some(after) = source.strip_prefix("---\n") {
        let mut end = 0;
        let last = after.split_inclusive('\n').find(|text| {
            let found = text.trim_end() == "---";
            end += if found { 0 } else { text.len() };
            found
        });
        let Some(last) = last else {
            return Err(Error {
                message: "the values at the top end with a line `---`".into(),
                line: 1,
                column: 1,
            });
        };
        top.front_matter = &after[..end];
        top.end = source.len() - after.len() + end + last.len();
        top.line += source[..top.end].matches('\n').count();
    }
    // What the components in it need, as in Rust.
    loop {
        let rest = &source[top.end..];
        let (first, after) = rest.split_once('\n').unwrap_or((rest, ""));
        if first.starts_with("use ") && first.trim_end().ends_with(';') {
            top.uses.push((top.line, first));
        } else if !first.trim().is_empty() || after.is_empty() {
            break;
        }
        top.line += 1;
        top.end = source.len() - after.len();
    }
    Ok(top)
}

/// The headings of a whole file, as [`to_rsx`] finds them, with their places in that file.
pub(crate) fn headings_of(source: &str) -> Result<Vec<Heading>, Error> {
    let text = source.replace("\r\n", "\n");
    let top = top(&text)?;
    let taken = take_out(&text[top.end..], top.line)?;
    let mut found = headings(&taken.markdown);
    // Where the line ends of Windows were, the file is longer.
    let longer: Vec<usize> = source
        .match_indices("\r\n")
        .enumerate()
        .map(|(before, (at, _))| at - before)
        .collect();
    let place = |at: usize| {
        let at = top.end + taken.place(at);
        at + longer.partition_point(|&end| end < at)
    };
    for heading in &mut found {
        heading.range = place(heading.range.start)..place(heading.range.end);
    }
    Ok(found)
}

/// The headings of a text, with the ids that GitHub gives them.
pub(crate) fn headings(markdown: &str) -> Vec<Heading> {
    let mut found: Vec<Heading> = Vec::new();
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut inside = false;
    let mut in_piece = false;
    for (event, range) in Parser::new_ext(markdown, MARKDOWN).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                inside = true;
                found.push(Heading {
                    level: level as u8,
                    id: String::new(),
                    text: String::new(),
                    range,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                inside = false;
                let Some(heading) = found.last_mut() else {
                    continue;
                };
                heading.text = heading.text.trim().to_owned();
                let id: String = heading
                    .text
                    .to_lowercase()
                    .chars()
                    .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                    .map(|c| if c == ' ' { '-' } else { c })
                    .collect();
                heading.id.clone_from(&id);
                // `Set up 1` can have the id that the second `Set up` would get.
                while ids.contains_key(&heading.id) {
                    let before = ids.entry(id.clone()).or_default();
                    *before += 1;
                    heading.id = format!("{id}-{before}");
                }
                ids.insert(heading.id.clone(), 0);
            }
            Event::SoftBreak | Event::HardBreak if inside => {
                if let Some(heading) = found.last_mut() {
                    heading.text.push(' ');
                }
            }
            Event::Text(text) | Event::Code(text) if inside => {
                // Without the numbers of what Markdown must not look into.
                let shown = text.chars().filter(|&c| {
                    in_piece = c == OPEN || (in_piece && c != CLOSE);
                    !in_piece && c != CLOSE
                });
                if let Some(heading) = found.last_mut() {
                    heading.text.extend(shown);
                }
            }
            _ => {}
        }
    }
    found
}

pub(crate) fn to_rsx(source: &str, wishes: Wishes) -> Result<String, Error> {
    let source = source.replace("\r\n", "\n");
    let mut out = Out {
        text: String::new(),
        line: 1,
        wishes,
    };
    let top = top(&source)?;
    out.front_matter(top.front_matter);
    for (line, code) in &top.uses {
        out.at(*line);
        out.put(code);
    }

    let line = top.line;
    let Taken {
        markdown, pieces, ..
    } = take_out(&source[top.end..], line)?;
    let headings = headings(&markdown);
    let list: String = headings
        .iter()
        .map(
            |Heading {
                 level, id, text, ..
             }| {
                format!("::inertia_rsc::Heading {{ level: {level}, id: {id:?}, text: {text:?} }}, ")
            },
        )
        .collect();
    out.put(&format!(
        "#[allow(dead_code)] pub const HEADINGS: &[::inertia_rsc::Heading] = &[{list}]; "
    ));
    out.put("#[allow(non_snake_case)] pub fn Content() -> ::inertia_rsc::Node { <>");
    out.markdown(&markdown, &pieces, &headings, line)?;
    out.put("</> }\n");
    Ok(out.text)
}

struct Out<'a> {
    text: String,
    line: usize,
    wishes: Wishes<'a>,
}

impl Out<'_> {
    fn put(&mut self, code: &str) {
        self.line += code.matches('\n').count();
        self.text.push_str(code);
    }

    fn at(&mut self, line: usize) {
        while self.line < line {
            self.put("\n");
        }
    }

    /// `title: A guide` becomes `FRONT_MATTER = &[("title", "A guide")]`.
    fn front_matter(&mut self, text: &str) {
        let pairs = text.lines().filter_map(|line| line.split_once(':'));
        let pairs: Vec<_> = pairs
            .map(|(name, value)| {
                let value = value.trim();
                let quoted = value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'));
                (name.trim(), quoted.unwrap_or(value))
            })
            .collect();
        self.put(&format!(
            "#[allow(dead_code)] pub const FRONT_MATTER: &[(&str, &str)] = &{pairs:?}; "
        ));
    }

    fn tag(&self, tag: &str) -> String {
        match self.wishes.components {
            Some((module, tags)) if tags.iter().any(|own| own == tag) => {
                let mut name = tag.to_owned();
                name[..1].make_ascii_uppercase();
                format!("{}.{name}", module.replace("::", "."))
            }
            _ if tag == "a" => "Link".into(),
            _ => tag.into(),
        }
    }

    fn open(&mut self, tag: &str, attributes: &str) {
        let tag = self.tag(tag);
        self.put(&format!("<{tag}{attributes}>"));
    }

    fn close(&mut self, tag: &str) {
        let tag = self.tag(tag);
        self.put(&format!("</{tag}>"));
    }

    /// Text, with the pieces in it back in their places.
    fn text(&mut self, text: &str, pieces: &[Piece]) {
        let mut rest = text;
        while let Some(at) = rest.find(OPEN) {
            self.literal(&rest[..at]);
            rest = &rest[at + OPEN.len_utf8()..];
            let end = rest.find(CLOSE).unwrap_or(rest.len());
            if let Some(piece) = rest[..end]
                .parse()
                .ok()
                .and_then(|at: usize| pieces.get(at))
            {
                self.at(piece.line);
                self.put(&piece.code);
            }
            rest = rest.get(end + CLOSE.len_utf8()..).unwrap_or_default();
        }
        self.literal(rest);
    }

    fn literal(&mut self, text: &str) {
        if !text.is_empty() {
            self.put(&format!("{{{text:?}}}"));
        }
    }

    fn markdown(
        &mut self,
        markdown: &str,
        pieces: &[Piece],
        headings: &[Heading],
        first_line: usize,
    ) -> Result<(), Error> {
        let (events, places): (Vec<_>, Vec<_>) = Parser::new_ext(markdown, MARKDOWN)
            .into_offset_iter()
            .unzip();
        let mut headings = headings.iter();
        let mut is_link = true; // Links are never in each other.
        let mut coloured: Option<(&str, String)> = None; // The code so far, and its language.
        let mut columns: Vec<Alignment> = Vec::new();
        let (mut column, mut in_head) = (0, false);
        let mut bare = false; // The paragraph has no `<p>`.
        let mut picture: Option<(CowStr, CowStr, String)> = None;
        for (at, event) in events.iter().enumerate() {
            if let Some((_, _, alt)) = &mut picture {
                // What is in it describes the picture.
                match event {
                    Event::Text(text) | Event::Code(text) => alt.push_str(text),
                    Event::End(TagEnd::Image) => {
                        let (url, title, alt) = picture.take().expect("was found");
                        self.at(line_of(&[&url, &title, &alt], pieces));
                        let (src, alt) = (value(&url, pieces), value(&alt, pieces));
                        let title = attribute("title", &title, pieces);
                        self.open("img", &format!(" src={{{src}}} alt={{{alt}}}{title} /"));
                    }
                    _ => {}
                }
                continue;
            }
            match event {
                Event::Text(text) => match &mut coloured {
                    Some((_, code)) => code.push_str(text),
                    None => self.text(text, pieces),
                },
                Event::Code(text) => {
                    self.open("code", "");
                    self.literal(text);
                    self.close("code");
                }
                // Only what is no tag of a component gets here, such as a comment.
                Event::Html(_) | Event::InlineHtml(_) => {}
                Event::SoftBreak => self.literal("\n"),
                Event::HardBreak => self.put("<br />"),
                Event::Rule => self.open("hr", " /"),
                Event::TaskListMarker(done) => {
                    let checked = if *done { " checked" } else { "" };
                    self.put(&format!("<input type=\"checkbox\" disabled{checked} />"));
                }
                Event::Start(Tag::Paragraph) => {
                    bare = is_bare(&events[at + 1..], pieces);
                    if !bare {
                        self.open("p", "");
                    }
                }
                Event::End(TagEnd::Paragraph) => {
                    if !bare {
                        self.close("p");
                    }
                    bare = false;
                }
                Event::Start(Tag::Image {
                    dest_url, title, ..
                }) => {
                    picture = Some((dest_url.clone(), title.clone(), String::new()));
                }
                Event::Start(Tag::Link {
                    dest_url, title, ..
                }) => {
                    self.at(line_of(&[dest_url, title], pieces));
                    let found = match self.wishes.link {
                        // One with a value in it is not known yet.
                        Some(find) if !dest_url.contains(OPEN) => {
                            find(dest_url).map_err(|message| {
                                let (line, column) =
                                    place(markdown, places[at].start, pieces, first_line);
                                Error {
                                    message,
                                    line,
                                    column,
                                }
                            })?
                        }
                        _ => dest_url.to_string(),
                    };
                    is_link = !found.is_empty();
                    if !is_link {
                        continue;
                    }
                    let (href, title) = (value(&found, pieces), attribute("title", title, pieces));
                    self.open("a", &format!(" href={{{href}}}{title}"));
                }
                Event::End(TagEnd::Link) if !is_link => {}
                Event::Start(Tag::CodeBlock(kind)) => {
                    let language = match kind {
                        CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or(""),
                        CodeBlockKind::Indented => "",
                    };
                    // Long lines scroll, and not everyone has a mouse for that. A component of the app's own decides itself.
                    let focus = match self.tag("pre").as_ref() {
                        "pre" => " tabIndex={0}",
                        _ => "",
                    };
                    self.open("pre", focus);
                    let class = match language {
                        "" => String::new(),
                        language => attribute("className", &format!("language-{language}"), pieces),
                    };
                    if self.wishes.highlight && highlight::pieces("", language).is_some() {
                        coloured = Some((language, String::new()));
                    } else {
                        self.open("code", &class);
                    }
                }
                Event::End(TagEnd::CodeBlock) => {
                    if let Some((language, code)) = coloured.take() {
                        let parts = highlight::pieces(&code, language).unwrap_or_default();
                        let class = format!(" className={{\"language-{language}\"}}");
                        if self.tag("code") == "code" {
                            let html = highlight::html(&parts);
                            self.open(
                                "code",
                                &format!("{class} dangerouslySetInnerHTML={{{html:?}}}"),
                            );
                        } else {
                            // A component of the app's own has `children`, with colours or without.
                            self.open("code", &class);
                            for (class, text) in parts {
                                if class.is_empty() {
                                    self.literal(text);
                                } else {
                                    self.put(&format!(
                                        "<span className=\"hl-{class}\">{{{text:?}}}</span>"
                                    ));
                                }
                            }
                        }
                    }
                    self.close("code");
                    self.close("pre");
                }
                Event::Start(Tag::List(Some(first))) if *first != 1 => {
                    self.open("ol", &format!(" start={{{first}}}"));
                }
                Event::Start(Tag::Table(alignments)) => {
                    columns.clone_from(alignments);
                    self.open("table", "");
                }
                Event::Start(Tag::TableHead) => {
                    (in_head, column) = (true, 0);
                    self.put("<thead><tr>");
                }
                Event::End(TagEnd::TableHead) => {
                    in_head = false;
                    self.put("</tr></thead><tbody>");
                }
                Event::End(TagEnd::Table) => {
                    self.put("</tbody>");
                    self.close("table");
                }
                Event::Start(Tag::TableRow) => {
                    column = 0;
                    self.put("<tr>");
                }
                Event::End(TagEnd::TableRow) => self.put("</tr>"),
                Event::Start(Tag::TableCell) => {
                    let side = match columns.get(column) {
                        Some(Alignment::Left) => "left",
                        Some(Alignment::Center) => "center",
                        Some(Alignment::Right) => "right",
                        _ => "",
                    };
                    column += 1;
                    let side = attribute("align", side, pieces);
                    self.open(if in_head { "th" } else { "td" }, &side);
                }
                Event::End(TagEnd::TableCell) => self.close(if in_head { "th" } else { "td" }),
                Event::Start(Tag::Heading { level, .. }) => {
                    let name = level.to_string();
                    let id = headings.next().map_or("", |heading| &heading.id);
                    let is_own = self.tag(&name) != name;
                    if id.is_empty() || (is_own && !self.wishes.heading_ids) {
                        self.open(&name, "");
                    } else {
                        self.open(&name, &format!(" id={{{id:?}}}"));
                    }
                }
                Event::Start(tag) => {
                    if let Some(name) = name_of(&tag.to_end()) {
                        self.open(&name, "");
                    }
                }
                Event::End(tag) => {
                    if let Some(name) = name_of(tag) {
                        self.close(&name);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn attribute(name: &str, text: &str, pieces: &[Piece]) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!(" {name}={{{}}}", value(text, pieces))
    }
}

/// The numbers of the pieces in a text, and what is between them.
fn parts(text: &str) -> impl Iterator<Item = (&str, Option<usize>)> {
    text.split(OPEN).enumerate().flat_map(|(at, part)| {
        let (number, rest) = match part.split_once(CLOSE) {
            Some((number, rest)) if at > 0 => (number.parse().ok(), rest),
            _ => (None, part),
        };
        [("", number), (rest, None)]
    })
}

/// The line of the first piece in these, or 0.
fn line_of(texts: &[&str], pieces: &[Piece]) -> usize {
    let mut numbers = texts.iter().flat_map(|text| parts(text));
    let first = numbers.find_map(|(_, number)| pieces.get(number?));
    first.map_or(0, |piece| piece.line)
}

/// The line and column in the file of what is at `at` in the Markdown, where a piece that is taken
/// out can have been several lines.
fn place(markdown: &str, at: usize, pieces: &[Piece], first_line: usize) -> (usize, usize) {
    let before = &markdown[..at];
    let hidden: usize = parts(before)
        .filter_map(|(_, number)| pieces.get(number?))
        .map(|piece| piece.code.matches('\n').count())
        .sum();
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    let lines = before.matches('\n').count();
    (first_line + lines + hidden, column)
}

/// Rust for an address or another text of a tag: `"/users"`, or `format!("/users/{}", id)`.
fn value(text: &str, pieces: &[Piece]) -> String {
    let (mut plain, mut format, mut arguments) = (String::new(), String::new(), String::new());
    for (text, number) in parts(text) {
        let mut add = |text: &str| {
            plain.push_str(text);
            format.push_str(&text.replace('{', "{{").replace('}', "}}"));
        };
        add(text);
        let Some(code) = number
            .and_then(|at| pieces.get(at))
            .map(|piece| &*piece.code)
        else {
            continue;
        };
        match code
            .strip_prefix('{')
            .and_then(|code| code.strip_suffix('}'))
        {
            Some(code) => {
                format.push_str("{}");
                arguments.push_str(&format!(", {code}"));
            }
            // It looked like a tag.
            None => add(code),
        }
    }
    if arguments.is_empty() {
        format!("{plain:?}")
    } else {
        format!("format!({format:?}{arguments})")
    }
}

fn name_of(tag: &TagEnd) -> Option<String> {
    Some(match tag {
        TagEnd::Heading(level) => level.to_string(),
        TagEnd::BlockQuote(_) => "blockquote".into(),
        TagEnd::List(true) => "ol".into(),
        TagEnd::List(false) => "ul".into(),
        TagEnd::Item => "li".into(),
        TagEnd::Emphasis => "em".into(),
        TagEnd::Strong => "strong".into(),
        TagEnd::Strikethrough => "del".into(),
        TagEnd::Link => "a".into(),
        _ => return None,
    })
}

/// Is this paragraph only components, or one that has all of its text in it?
fn is_bare(events: &[Event], pieces: &[Piece]) -> bool {
    let mut open: Vec<&str> = Vec::new();
    let mut depth_in_markdown = 0;
    for event in events {
        match event {
            Event::End(TagEnd::Paragraph) => return true,
            Event::Start(_) => depth_in_markdown += 1,
            Event::End(_) => depth_in_markdown -= 1,
            Event::Text(text) => {
                for part in text.split_inclusive([OPEN, CLOSE]) {
                    if let Some(number) = part.strip_suffix(CLOSE) {
                        match number
                            .parse()
                            .ok()
                            .and_then(|at: usize| pieces.get(at))
                            .map(|piece| &piece.kind)
                        {
                            Some(Kind::Opens(name)) => open.push(name),
                            // One that was opened in an earlier paragraph ends here.
                            Some(Kind::Closes(_)) => drop(open.pop()),
                            _ => {}
                        }
                    } else if open.is_empty() && !part.trim_end_matches(OPEN).trim().is_empty() {
                        return false;
                    }
                }
                continue;
            }
            Event::SoftBreak => continue,
            _ => {}
        }
        if open.is_empty() && depth_in_markdown >= 0 && !matches!(event, Event::End(_)) {
            return false;
        }
    }
    true
}

/// The Markdown without what it must not look into.
struct Taken {
    markdown: String,
    pieces: Vec<Piece>,
    /// Where in `markdown` it goes on differently from the source, and where that is in the source.
    places: Vec<(usize, usize)>,
}

impl Taken {
    /// Where in the source this place in the Markdown is.
    fn place(&self, at: usize) -> usize {
        let next = self.places.partition_point(|&(own, _)| own <= at);
        match self.places[..next].last() {
            Some((own, source)) => source + at - own,
            None => at,
        }
    }
}

/// Replaces tags and `{...}` by a number, except in code.
fn take_out(source: &str, first_line: usize) -> Result<Taken, Error> {
    let mut places: Vec<(usize, usize)> = Vec::new();
    let mut out = String::with_capacity(source.len());
    let mut pieces: Vec<Piece> = Vec::new();
    let mut fence: Option<String> = None;
    // The components around this, each with its own indent and that of the first line in it.
    let mut around: Vec<(usize, Option<usize>)> = Vec::new();
    let mut at = 0;
    let mut line = first_line;
    while at < source.len() {
        places.push((out.len(), at));
        let mut rest = &source[at..];
        if out.is_empty() || out.ends_with('\n') {
            // What is in a component is indented to be readable, and is no block of code.
            let indent = rest.len() - rest.trim_start_matches(' ').len();
            if let Some((own, first)) = around.last_mut() {
                if !rest[indent..].starts_with('\n') {
                    let first = *first.get_or_insert(indent);
                    at += indent.min(first).saturating_sub(*own);
                    rest = &source[at..];
                }
            }
            let trimmed = rest.trim_start_matches(' ');
            let mark: String = trimmed
                .chars()
                .take_while(|c| matches!(c, '`' | '~'))
                .collect();
            let is_mark = mark.len() >= 3 && mark.chars().all(|c| mark.starts_with(c));
            let ends = fence
                .as_ref()
                .is_some_and(|open| mark.starts_with(open.as_str()));
            if fence.is_some() || is_mark {
                if fence.is_none() {
                    fence = Some(mark);
                } else if ends {
                    fence = None;
                }
                let end = rest.find('\n').map_or(rest.len(), |end| end + 1);
                out.push_str(&rest[..end]);
                line += rest[..end].matches('\n').count();
                at += end;
                continue;
            }
        }
        let first = rest.chars().next().expect("is not empty");
        let fail = |message: &str| {
            let column = source[..at].rfind('\n').map_or(at, |start| at - start - 1) + 1;
            Err(Error {
                message: message.into(),
                line,
                column,
            })
        };
        match first {
            '\\' if rest[1..].starts_with(['{', '}', '<']) => {
                // Markdown knows this for `<`, and takes the backslash away before others too.
                out.push_str(&rest[..2]);
                at += 2;
            }
            '`' => {
                let start = out.rfind('\n').map_or(0, |end| end + 1);
                let end = code_in_text(out[start..].trim_start(), rest);
                out.push_str(&rest[..end]);
                line += rest[..end].matches('\n').count();
                at += end;
            }
            '{' => {
                let Some(length) = braces(rest) else {
                    return fail("this `{` is not closed. Write `\\{` for the character itself");
                };
                number(&mut out, &mut pieces, &rest[..length], line, Kind::Whole);
                line += rest[..length].matches('\n').count();
                at += length;
            }
            '<' if is_tag(rest) => {
                let Some(length) = tag(rest) else {
                    return fail("this tag is not closed. Write `\\<` for the character itself");
                };
                let code = &rest[..length];
                let name = code.trim_start_matches(['<', '/']);
                let name = name
                    .split(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
                    .next();
                let name = name.unwrap_or_default().to_owned();
                let kind = if code.starts_with("</") {
                    Kind::Closes(name)
                } else if code.ends_with("/>") {
                    Kind::Whole
                } else {
                    Kind::Opens(name)
                };
                let after = rest[length..].trim_start_matches(' ');
                let start = out.rfind('\n').map_or(0, |end| end + 1);
                let indent = out.len() - start;
                let alone =
                    out[start..].trim().is_empty() && (after.is_empty() || after.starts_with('\n'));
                let is_whole = kind == Kind::Whole;
                number(&mut out, &mut pieces, code, line, kind);
                if alone && !is_whole {
                    // On a line of its own, so what is between is Markdown with paragraphs. The
                    // line numbers of `out` do not matter: each piece knows its own.
                    if code.starts_with("</") {
                        around.pop();
                    } else {
                        around.push((indent, None));
                    }
                    out.insert(start, '\n');
                    for (own, _) in places.iter_mut().rev().take_while(|(own, _)| *own >= start) {
                        *own += 1;
                    }
                    out.push('\n');
                }
                line += code.matches('\n').count();
                at += length;
            }
            _ => {
                out.push(first);
                line += usize::from(first == '\n');
                at += first.len_utf8();
            }
        }
    }
    places.push((out.len(), source.len()));
    Ok(Taken {
        markdown: out,
        pieces,
        places,
    })
}

/// The length of the code between backticks at the start of `text`, or that of the backticks
/// when no others end it in the same paragraph. `before` is what the line has in front of it.
fn code_in_text(before: &str, text: &str) -> usize {
    let ticks = text.len() - text.trim_start_matches('`').len();
    // A heading and a row of a table are one line.
    let one_line = before.starts_with(['#', '|']);
    let mut at = ticks;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        if first == '`' {
            let run = rest.len() - rest.trim_start_matches('`').len();
            if run == ticks {
                return at + run;
            }
            at += run;
            continue;
        }
        if first == '\n' {
            let next = rest[1..].split('\n').next().unwrap_or_default().trim();
            let other = ["#", ">", "- ", "* ", "+ ", "|", "```", "~~~"];
            if one_line || next.is_empty() || other.iter().any(|mark| next.starts_with(mark)) {
                break;
            }
        }
        at += first.len_utf8();
    }
    ticks
}

fn number(out: &mut String, pieces: &mut Vec<Piece>, code: &str, line: usize, kind: Kind) {
    out.push(OPEN);
    out.push_str(&pieces.len().to_string());
    out.push(CLOSE);
    pieces.push(Piece {
        code: code.to_owned(),
        line,
        kind,
    });
}

/// Not `a < b`, `<https://…>` or `<!-- … -->`.
fn is_tag(text: &str) -> bool {
    let text = text[1..].strip_prefix('/').unwrap_or(&text[1..]);
    if text.starts_with('>') {
        return true;
    }
    let name = text.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '-')));
    let (name, after) = text.split_at(name.unwrap_or(text.len()));
    name.starts_with(char::is_alphabetic) && !after.starts_with([':', '@'])
}

/// The length of the tag at the start.
fn tag(text: &str) -> Option<usize> {
    let mut at = 1;
    while at < text.len() {
        let rest = &text[at..];
        let first = rest.chars().next()?;
        match first {
            '>' => return Some(at + 1),
            '"' | '\'' => at += rest[1..].find(first)? + 2,
            '{' => at += braces(rest)?,
            _ => at += first.len_utf8(),
        }
    }
    None
}

/// The length of the `{...}` at the start, which has Rust in it.
fn braces(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let first = rest.chars().next()?;
        at += match first {
            '{' => {
                depth += 1;
                1
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 1);
                }
                1
            }
            '"' => quoted(rest)?,
            // Not a lifetime.
            '\'' if rest[1..].starts_with(['{', '}', '"']) && rest[2..].starts_with('\'') => 3,
            '/' if rest.starts_with("/*") => rest.find("*/")? + 2,
            '/' if rest.starts_with("//") => rest.find('\n')?,
            _ => first.len_utf8(),
        };
    }
    None
}

fn quoted(text: &str) -> Option<usize> {
    let mut letters = text.char_indices().skip(1);
    while let Some((at, letter)) = letters.next() {
        match letter {
            '\\' => drop(letters.next()),
            '"' => return Some(at + 1),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what is in the component.
    fn body(source: &str) -> String {
        let rsx = to_rsx(source, Wishes::default()).unwrap();
        let start = rsx.find("{ <>").unwrap() + 4;
        let end = rsx.rfind("</> }").unwrap();
        rsx[start..end].replace('\n', "")
    }

    #[test]
    fn markdown() {
        assert_eq!(
            body("# A *b*\n\nText `x < {y}` and [c](/d \"e\").\n"),
            r#"<h1 id={"a-b"}>{"A "}<em>{"b"}</em></h1><p>{"Text "}<code>{"x < {y}"}</code>{" and "}<Link href={"/d"} title={"e"}>{"c"}</Link>{"."}</p>"#
        );
        assert_eq!(
            body("```rust\nlet a = <b>{c};\n```\n"),
            r#"<pre tabIndex={0}><code className={"language-rust"}>{"let a = <b>{c};\n"}</code></pre>"#
        );
        assert_eq!(
            body("| a | b |\n|---|--:|\n| 1 | 2 |\n"),
            r#"<table><thead><tr><th>{"a"}</th><th align={"right"}>{"b"}</th></tr></thead><tbody><tr><td>{"1"}</td><td align={"right"}>{"2"}</td></tr></tbody></table>"#
        );
        assert_eq!(
            body("1. a\n2. b\n\n![c *d*](e.jpg)\n"),
            r#"<ol><li>{"a"}</li><li>{"b"}</li></ol><p><img src={"e.jpg"} alt={"c d"} /></p>"#
        );
        assert_eq!(
            body("3 < 4, \\{a\\} \\<b> <https://a.be>"),
            r#"<p>{"3 "}{"<"}{" 4, "}{"{a"}{"} "}{"<b> "}<Link href={"https://a.be"}>{"https://a.be"}</Link></p>"#
        );
    }

    #[test]
    fn components_in_it() {
        assert_eq!(
            body("<Chart data={[1, 2].iter().map(|n| n * 2)} title=\"a > b\" />\n"),
            r#"<Chart data={[1, 2].iter().map(|n| n * 2)} title="a > b" />"#
        );
        assert_eq!(
            body("<Note>\nSome *text*.\n</Note>\n"),
            r#"<Note><p>{"Some "}<em>{"text"}</em>{"."}</p></Note>"#
        );
        assert_eq!(
            body("<Note>\n\n- a\n- b\n\n</Note>\n"),
            r#"<Note><ul><li>{"a"}</li><li>{"b"}</li></ul></Note>"#
        );
        assert_eq!(
            body("<Head><title>A guide</title></Head>\n\nIt has {1 + 1} parts, <b>two</b>."),
            r#"<Head><title>{"A guide"}</title></Head><p>{"It has "}{1 + 1}{" parts, "}<b>{"two"}</b>{"."}</p>"#
        );
        assert_eq!(
            body(r#"{format!("}} {}", '{')}"#),
            r#"{format!("}} {}", '{')}"#
        );
    }

    #[test]
    fn a_backtick_alone_hides_nothing() {
        assert_eq!(
            body("A ` here.\n\n<Chart />\n\nAnd ` here.\n"),
            r#"<p>{"A "}{"`"}{" here."}</p><Chart /><p>{"And "}{"`"}{" here."}</p>"#
        );
        assert_eq!(
            body("# A `\n<Chart /> `b`"),
            r#"<h1 id={"a-"}>{"A "}{"`"}</h1><p><Chart />{" "}<code>{"b"}</code></p>"#
        );
        // Over two lines, and with another number of them in it.
        assert_eq!(
            body("``a ` <b>\n{c}`` {d}"),
            r#"<p><code>{"a ` <b> {c}"}</code>{" "}{d}</p>"#
        );
    }

    #[test]
    fn values_in_addresses() {
        assert_eq!(
            body("[a](/users/{user.id}/\\{b\\} \"{name}\") ![{c} d](/{e}.jpg)"),
            r#"<p><Link href={format!("/users/{}/{{b}}", user.id)} title={format!("{}", name)}>{"a"}</Link>{" "}<img src={format!("/{}.jpg", e)} alt={format!("{} d", c)} /></p>"#
        );
    }

    #[test]
    fn what_is_in_a_component_can_be_indented() {
        assert_eq!(
            body("<Note>\n    Some *text*.\n\n    <Box>\n        - a\n          - b\n    </Box>\n\n    ```\n    c\n      d\n    ```\n</Note>\n\n    code\n"),
            r#"<Note><p>{"Some "}<em>{"text"}</em>{"."}</p><Box><ul><li>{"a"}<ul><li>{"b"}</li></ul></li></ul></Box><pre tabIndex={0}><code>{"c\n  d\n"}</code></pre></Note><pre tabIndex={0}><code>{"code\n"}</code></pre>"#
        );
        // In a list it stays there.
        assert_eq!(
            body("- a\n\n  <Note>\n      b\n  </Note>\n\n- c\n"),
            r#"<ul><li><p>{"a"}</p><Note><p>{"b"}</p></Note></li><li><p>{"c"}</p></li></ul>"#
        );
    }

    #[test]
    fn values_at_the_top_can_be_empty_or_all_there_is() {
        for source in ["---\n---\n# a", "---\n\n---\n# a"] {
            assert_eq!(body(source), r#"<h1 id={"a"}>{"a"}</h1>"#);
        }
        let rsx = to_rsx("---\ntitle: A\n---", Wishes::default()).unwrap();
        assert!(rsx.contains(r#"&[("title", "A")]"#), "{rsx}");
        assert!(to_rsx("---\ntitle: A\n", Wishes::default()).is_err());
    }

    #[test]
    fn pieces_stay_on_their_line() {
        let rsx = to_rsx("---\ntitle: \"A: b\"\ndraft: true\n---\nuse crate::Chart;\n\n# T\n\ntext\n\n<Chart\n  a={1} />\n\n{x}", Wishes::default()).unwrap();
        let line = |text: &str| rsx.lines().position(|line| line.contains(text)).unwrap() + 1;
        assert_eq!(
            (
                line("use crate::Chart;"),
                line("<Chart"),
                line("a={1}"),
                line("{x}")
            ),
            (5, 11, 12, 14),
            "{rsx}"
        );
        assert!(
            rsx.contains(
                r#"FRONT_MATTER: &[(&str, &str)] = &[("title", "A: b"), ("draft", "true")];"#
            ),
            "{rsx}"
        );
    }

    #[test]
    fn components_for_the_tags_of_markdown() {
        let tags = ["a".to_owned(), "h1".to_owned()];
        let mut own = Wishes {
            components: Some(("crate::mdx", &tags)),
            ..Wishes::default()
        };
        let rsx = to_rsx("# [a](/b) *c*", own).unwrap();
        assert!(
            rsx.contains(r#"<crate.mdx.H1><crate.mdx.A href={"/b"}>{"a"}</crate.mdx.A>{" "}<em>"#),
            "{rsx}"
        );
        own.heading_ids = true;
        let rsx = to_rsx("# A b", own).unwrap();
        assert!(rsx.contains(r#"<crate.mdx.H1 id={"a-b"}>"#), "{rsx}");
    }

    #[test]
    fn mistakes_have_a_place() {
        let error = to_rsx("# a\n\nb {c", Wishes::default()).unwrap_err();
        assert_eq!((error.line, error.column), (3, 3), "{error}");
        assert!(to_rsx("a <Chart b={1}", Wishes::default()).is_err());
    }

    #[test]
    fn headings_have_an_id_and_a_list() {
        let source =
            "# The `<Form>` and {1 + 1} more!\n\n## Set up\n\n## Set up\n\n### Ünï *code*\n";
        let rsx = to_rsx(source, Wishes::default()).unwrap();
        for part in [
            r#"HEADINGS: &[::inertia_rsc::Heading] = &[::inertia_rsc::Heading { level: 1, id: "the-form-and--more", text: "The <Form> and  more!" }, "#,
            r#"{ level: 2, id: "set-up-1", text: "Set up" }"#,
            r#"<h2 id={"set-up"}>"#,
            r#"<h2 id={"set-up-1"}>"#,
            r#"<h3 id={"ünï-code"}>"#,
        ] {
            assert!(rsx.contains(part), "{part} in {rsx}");
        }
        let ids = |source| {
            let found = headings(source).into_iter();
            found.map(|heading| heading.id).collect::<Vec<_>>()
        };
        // As GitHub does it.
        assert_eq!(
            ids("# Set up\n# Set up\n# Set up 1\n# Set up\n"),
            ["set-up", "set-up-1", "set-up-1-1", "set-up-2"]
        );
        assert_eq!(headings("Two\nlines\n===\n")[0].text, "Two lines");
    }

    /// A list that `build.rs` makes must name what is on the page.
    #[test]
    fn headings_of_a_file_are_those_of_its_page() {
        let source = "---\ntitle: A\n---\nuse crate::Note;\n\n# A {x\n + 1} b\n\n<Note>\n  ## In <b>it</b>\n</Note>\n\n## Last `c`\nend\n";
        for source in [source.to_owned(), source.replace('\n', "\r\n")] {
            let rsx = to_rsx(&source, Wishes::default()).unwrap();
            let found = headings_of(&source).unwrap();
            let found: Vec<_> = found
                .iter()
                .map(|heading| {
                    assert!(rsx.contains(&format!("id={{{:?}}}", heading.id)), "{rsx}");
                    (&*heading.id, source[heading.range.clone()].trim())
                })
                .collect();
            let first = source.find("# A").unwrap();
            let first = &source[first..first + source[first..].find(" b").unwrap() + 2];
            assert_eq!(
                found,
                [
                    ("a--b", first),
                    ("in-it", "## In <b>it</b>"),
                    ("last-c", "## Last `c`")
                ]
            );
        }
    }

    #[test]
    fn code_has_colours_when_the_app_wants_them() {
        let wishes = Wishes {
            highlight: true,
            ..Wishes::default()
        };
        let rsx = to_rsx("```rust\nlet a = \"<\";\n```\n\n```txt\nlet\n```\n", wishes).unwrap();
        let code = r#"<code className={"language-rust"} dangerouslySetInnerHTML={"<span class=\"hl-keyword\">let</span> a = <span class=\"hl-string\">\"&lt;\"</span>;\n"}></code></pre>"#;
        assert!(rsx.contains(code), "{rsx}");
        assert!(
            rsx.contains(r#"<code className={"language-txt"}>{"let\n"}</code>"#),
            "{rsx}"
        );
        // A component of the app's own gets them as its children.
        let tags = ["code".to_owned()];
        let own = Wishes {
            components: Some(("crate::mdx", &tags)),
            ..wishes
        };
        let rsx = to_rsx("```rust\nlet a;\n```\n", own).unwrap();
        let code = r#"<crate.mdx.Code className={"language-rust"}><span className="hl-keyword">{"let"}</span>{" "}"#;
        assert!(rsx.contains(code) && !rsx.contains("dangerously"), "{rsx}");
    }

    #[test]
    fn a_link_leads_where_the_app_says() {
        let find = |address: &str| match address.strip_suffix(".mdx") {
            Some("gone") => Err("there is no such page".to_owned()),
            Some("other") => Ok(String::new()),
            Some(page) => Ok(format!("/{page}")),
            None => Ok(address.to_owned()),
        };
        let wishes = Wishes {
            link: Some(&find),
            ..Wishes::default()
        };
        let rsx = to_rsx("[a](b.mdx) [c](/d) [e]({f}.mdx)", wishes).unwrap();
        for href in [r#"{"/b"}"#, r#"{"/d"}"#, r#"{format!("{}.mdx", f)}"#] {
            assert!(rsx.contains(&format!("href={href}")), "{href} in {rsx}");
        }
        assert!(to_rsx("a [*b*](other.mdx) c", wishes)
            .unwrap()
            .contains(r#"<p>{"a "}<em>{"b"}</em>{" c"}</p>"#));
        let error = to_rsx("# a\n\n<Chart\n a={1} />\n\nb [c](gone.mdx)", wishes).unwrap_err();
        assert_eq!((error.line, error.column), (6, 3), "{error}");
        assert!(error.to_string().contains("no such page"));
    }
}
