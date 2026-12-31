use inertia_rsc::{cache_life, cache_tag, text_stream, use_cache, CacheLife, Node};

use crate::actions::{add_review, rate};
use crate::ask::{self, LONGEST};
use crate::data::{self, Movie, Score, Sort};
use crate::Search;

pub fn movies(search: &Search, genres: &[String], found: &[Movie]) -> Node {
    let genre = search.genre.as_str();
    <main className="page">
        <Head><title>Movies</title></Head>
        <h1>Movies</h1>
        <p><Link href="/ask">Ask about the movies</Link></p>
        <SearchBox query={&search.q} genre={genre} sort={sort_name(search.sort)} />
        <nav className="genres" aria-label="Genres">
            <Genre name="" label="All" search={search} />
            {genres.iter().map(|name| <Genre key={name} name={name} label={name} search={search} />)}
        </nav>
        <Suspense fallback={<p className="muted">Counting hearts…</p>}>
            <MostLoved />
        </Suspense>
        <section className="grid" aria-label="Results">
            {found.iter().map(|movie| <Card key={movie.id} movie={movie} />)}
        </section>
        {if found.is_empty() {
            <p className="empty">No movie, and no review, has this text.</p>
        } else {
            <></>
        }}
    </main>
}

struct GenreProps<'a> {
    name: &'a str,
    label: &'a str,
    search: &'a Search,
}

fn Genre(
    GenreProps {
        name,
        label,
        search,
    }: GenreProps,
) -> Node {
    let sort = sort_name(search.sort);
    let address = format!(
        "/?{}",
        query(&[("q", &search.q), ("genre", name), ("sort", sort)])
    );
    let current = search.genre == name;
    <Link href={address} className={if current { "chip current" } else { "chip" }} preserveScroll>
        {label}
    </Link>
}

fn query(values: &[(&str, &str)]) -> String {
    let given = values.iter().filter(|(_, value)| !value.is_empty());
    given
        .map(|(name, value)| format!("{name}={}", encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn sort_name(sort: Sort) -> &'static str {
    match sort {
        Sort::Title => "title",
        Sort::Rating => "rating",
        Sort::Reviews => "reviews",
    }
}

/// Reads all movies to show three.
#[use_cache]
async fn MostLoved() -> laravel::Result<Node> {
    cache_tag("most-loved");
    cache_life(CacheLife::HOURS);
    let movies = data::most_loved().await?;
    Ok(<aside className="most-loved">
        <h2>Most loved</h2>
        <ol>
            {movies.iter().map(|movie| <li key={movie.id}>
                <Link href={format!("/movies/{}", movie.id)}>{&movie.title}</Link>
                <Numbers movie={movie} />
            </li>)}
        </ol>
    </aside>)
}

struct CardProps<'a> {
    movie: &'a Movie,
}

fn Card(CardProps { movie }: CardProps) -> Node {
    <article className="card">
        <h2><Link href={format!("/movies/{}", movie.id)} prefetch="shell">{&movie.title}</Link></h2>
        <p className="muted">{format!("{} · {}", movie.genre, movie.year)}</p>
        <p>{&movie.summary}</p>
        <Numbers movie={movie} />
    </article>
}

struct NumbersProps<'a> {
    movie: &'a Movie,
}

fn Numbers(NumbersProps { movie }: NumbersProps) -> Node {
    <p className="numbers muted">
        {format!(
            "👍 {} · ❤️ {} · {}",
            movie.likes,
            movie.loves,
            count(movie.reviews, "review")
        )}
    </p>
}

fn count(number: i64, what: &str) -> String {
    format!("{number} {what}{}", if number == 1 { "" } else { "s" })
}

// The reviews have no Suspense around them, so they also appear without JavaScript.
pub fn movie(movie: &Movie, visitor: Option<String>) -> Node {
    let similar = data::similar(movie.clone()); // Not awaited: a promise.
    <main className="page">
        <Head>
            <title>{&movie.title} ({movie.year})</title>
            <meta name="description" content={&movie.summary} />
        </Head>
        <p><Link href="/">← All movies</Link></p>
        <h1>{&movie.title}</h1>
        <p className="muted">{format!("{} · {}", movie.genre, movie.year)}</p>
        <p>{&movie.summary}</p>
        <div className="ratings">
            <Rate
                movie={movie.id}
                score={Score::Like}
                label="👍 Like"
                count={movie.likes}
                visitor={visitor.clone()}
            />
            <Rate
                movie={movie.id}
                score={Score::LikeVeryMuch}
                label="❤️ Like very much"
                count={movie.loves}
                visitor={visitor}
            />
        </div>
        <h2>Reviews</h2>
        <ReviewForm save={add_review.bind(movie.id)} />
        <Reviews movie={movie.id} />
        <h2>Similar movies</h2>
        <Suspense fallback={<p className="muted">Looking for similar movies…</p>}>
            <Similar movies={similar} />
        </Suspense>
    </main>
}

struct RateProps {
    movie: i64,
    score: Score,
    label: &'static str,
    count: i64,
    visitor: Option<String>,
}

/// A form for one button, so it works before the scripts have loaded.
async fn Rate(props: RateProps) -> laravel::Result<Node> {
    let mine = match props.visitor {
        Some(visitor) => data::score_of(visitor, props.movie).await?,
        None => None,
    };
    let chosen = mine == Some(props.score);
    // Pressing it again takes the rating back.
    let next = if chosen { None } else { Some(props.score) };
    Ok(<form action={rate.bind(props.movie).bind(next)}>
        <RateButton label={props.label} count={props.count} chosen={chosen} />
    </form>)
}

#[derive(serde::Serialize)]
struct ReviewsProps {
    movie: i64,
}

#[use_cache]
async fn Reviews(props: ReviewsProps) -> laravel::Result<Node> {
    cache_tag(data::movie_tag(props.movie));
    let reviews = data::reviews(props.movie).await?;
    if reviews.is_empty() {
        return Ok(<p className="empty">No reviews yet. Write the first one.</p>);
    }
    Ok(<ul className="reviews">
        {reviews.iter().map(|review| <li key={review.id}>
            <p>{&review.body}</p>
            <p className="muted">{format!(
                "{}, {}",
                review.name,
                review.created_at.strftime("%-d %B %Y")
            )}</p>
        </li>)}
    </ul>)
}

pub fn ask(question: String) -> Node {
    <main className="page">
        <Head>
            <title>Ask about the movies</title>
            <meta name="robots" content="noindex" />
        </Head>
        <p><Link href="/">← All movies</Link></p>
        <h1>Ask about the movies</h1>
        // Safari draws a page that is still arriving once it has 200 letters.
        <p>
            Describe your evening, your company or a film that you loved, and a language model suggests what to
            watch. It knows only the movies of this site, with their year and summary, and nothing about you. It
            can be wrong: the page of a movie has what other visitors think of it.
        </p>
        <Form action="/ask" className="search">
            <input
                type="search"
                name="question"
                aria-label="Question"
                placeholder="What should I see on a rainy day?"
                maxLength={LONGEST}
                defaultValue={&question}
                required
            />
            <button>Ask</button>
        </Form>
        {if question.is_empty() {
            <></>
        } else {
            <NoAnswer key={&question}>
                <Suspense fallback={<p className="muted">Thinking…</p>}>
                    <Answer question={question} />
                </Suspense>
            </NoAnswer>
        }}
    </main>
}

struct AnswerProps {
    question: String,
}

async fn Answer(AnswerProps { question }: AnswerProps) -> laravel::Result<Node> {
    if let Some(answer) = ask::known(&question).await? {
        return Ok(<p className="answer">{answer}</p>);
    }
    let answer = ask::answer(&question).await?;
    Ok(<p className="answer">{text_stream(answer)}</p>)
}
