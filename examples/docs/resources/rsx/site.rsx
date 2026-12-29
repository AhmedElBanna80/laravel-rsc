//! Around the texts: the list of chapters, the search, and what is on the page.
use inertia_rsc::Node;

use crate::chapters::{Chapter, CHAPTERS};
use crate::search::Found;

const ABOUT: &str =
    "React server components for Laravel Rust, written in Rust, inside Inertia pages.";

pub fn chapter(at: usize) -> Node {
    let chapter = &CHAPTERS[at];
    let before = at.checked_sub(1).map(|at| &CHAPTERS[at]);
    let after = CHAPTERS.get(at + 1);
    <Site title={chapter.title} current={Some(chapter.slug)} question="">
        <article>
            <h1>{chapter.title}</h1>
            {(chapter.content)()}
            <nav className="next" aria-label="Before and after">
                {before.map(|chapter| <Link href={chapter.address()} rel="prev">
                    {"← "}{chapter.title}
                </Link>)}
                {after.map(|chapter| <Link href={chapter.address()} rel="next">
                    {chapter.title}{" →"}
                </Link>)}
            </nav>
        </article>
        <Contents chapter={chapter} />
    </Site>
}

pub fn results(question: &str, found: &[Found]) -> Node {
    <Site title="Search" current={None} question={question}>
        <article>
            <h1>Search</h1>
            <p role="status">{if question.trim().is_empty() {
                "Write a word in the field above.".to_owned()
            } else {
                match found.len() {
                    0 => format!("Nothing has “{question}”."),
                    1 => "One section".to_owned(),
                    many => format!("{many} sections"),
                }
            }}</p>
            <ol className="found">
                {found.iter().map(|found| <li key={found.address.as_str()}>
                    <Link href={found.address.as_str()}>{found.heading}</Link>
                    <small>{found.chapter}</small>
                    <p>
                        {found.around.0.as_str()}<mark>{found.around.1.as_str()}</mark>{found.around.2.as_str()}
                    </p>
                </li>)}
            </ol>
        </article>
    </Site>
}

struct SiteProps<'a> {
    title: &'a str,
    current: Option<&'a str>,
    question: &'a str,
    children: Node,
}

fn Site(props: SiteProps) -> Node {
    <>
        <Head>
            <title>{format!("{} – inertia-rsc", props.title)}</title>
            <meta name="description" content={ABOUT} />
        </Head>
        <header>
            <Link href="/" className="name">inertia-rsc</Link>
            <Form action="/search" role="search">
                <input
                    key={props.question}
                    type="search"
                    name="q"
                    defaultValue={props.question}
                    placeholder="Search"
                    aria-label="Search"
                />
            </Form>
        </header>
        <div className="site">
            <nav className="chapters" aria-label="Chapters">
                <Chapters guides={false} current={props.current} />
                <h2>Guides</h2>
                <Chapters guides={true} current={props.current} />
            </nav>
            {props.children}
        </div>
    </>
}

struct ChaptersProps<'a> {
    guides: bool,
    current: Option<&'a str>,
}

fn Chapters(props: ChaptersProps) -> Node {
    let chapters = CHAPTERS
        .iter()
        .filter(|chapter| chapter.guide == props.guides);
    <ul>
        {chapters.map(|chapter| {
            let current = props.current == Some(chapter.slug);
            <li key={chapter.slug}>
                <Link href={chapter.address()} aria-current={current.then_some("page")}>
                    {chapter.title}
                </Link>
            </li>
        })}
    </ul>
}

struct ContentsProps<'a> {
    chapter: &'a Chapter,
}

/// The headings of the page.
fn Contents(props: ContentsProps) -> Node {
    if props.chapter.headings.is_empty() {
        return <></>;
    }
    <nav className="contents" aria-label="On this page">
        <h2>On this page</h2>
        <ul>
            {props
                .chapter
                .headings
                .iter()
                .map(|(large, id, text)| <li
                    key={*id}
                    className={if *large { "large" } else { "small" }}
                >
                    <a href={format!("#{id}")}>{*text}</a>
                </li>)}
        </ul>
    </nav>
}

pub struct PreProps {
    pub children: Node,
}

/// Every piece of code in the texts.
pub fn Pre(props: PreProps) -> Node {
    <div className="code"><Copy /><pre>{props.children}</pre></div>
}
