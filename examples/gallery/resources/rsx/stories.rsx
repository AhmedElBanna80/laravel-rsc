// Pages that are stored: Next.js's static pages with a part for the visitor in them.
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use inertia_rsc::{
    action, cache_tag, connection, update_tag, use_cache, ActionContext, Node, Sealed,
};
use laravel::session::Session;

use crate::data::{Photo, STORIES};

static MADE: AtomicU32 = AtomicU32::new(0);

pub fn story(photo: Photo) -> Node {
    let made = MADE.fetch_add(1, Ordering::SeqCst) + 1;
    <main className="page">
        <Head><title>{format!("The story of {}", photo.title)}</title></Head>
        <h1>{&photo.title}</h1>
        <p className="made">{format!("Made {made} times, {} likes", photo.likes)}</p>
        <Suspense fallback={<p>Looking for the text…</p>}><Text id={photo.id} /></Suspense>
        <Suspense fallback={<p className="who">Who are you?</p>}>
            <Visitor id={photo.id} />
        </Suspense>
        <Counter start={0}>Pressed</Counter>
        <Link href="/about" prefetch="shell">About</Link>
    </main>
}

/// Slow, and the same for everyone.
#[derive(serde::Serialize)]
struct TextProps {
    id: u32,
}
#[use_cache]
async fn Text(props: TextProps) -> laravel::Result<Node> {
    cache_tag("stories");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let texts = STORIES.lock().unwrap().join(", ");
    Ok(<p className="text">{format!("Photo {} was taken at dawn. {texts}", props.id)}</p>)
}

struct VisitorProps {
    id: u32,
}

/// The visitor's own part, with an action that only it uses.
async fn Visitor(props: VisitorProps) -> laravel::Result<Node> {
    let visitor = connection().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let session = visitor.extract::<Session>().await?;
    let name = session
        .get::<String>("name")
        .unwrap_or_else(|| "stranger".to_owned());

    #[action]
    async fn write(
        _cx: ActionContext,
        Sealed((id, name)): Sealed<(u32, String)>,
    ) -> laravel::Result<()> {
        STORIES
            .lock()
            .unwrap()
            .push(format!("{name} was at photo {id}"));
        update_tag("stories").await
    }
    let was_there = write.bind(Sealed((props.id, name.clone())));
    Ok(<form className="who" action={was_there}>{format!("Hello, {name}. ")}<button>
        I was there
    </button></form>)
}

pub fn welcome(first: Option<String>) -> Node {
    <main className="page">
        <h1>Welcome</h1>
        <p className="first">{format!("Made for {}", first.as_deref().unwrap_or("everyone"))}</p>
        <Suspense fallback={<p className="who">Who are you?</p>}><Visitor id={1} /></Suspense>
    </main>
}

pub fn about() -> Node {
    let made = MADE.fetch_add(1, Ordering::SeqCst) + 1;
    <main className="page">
        <h1>About</h1>
        <p className="made">{format!("Made {made} times")}</p>
        <Link href="/stories/1" prefetch="shell">The first story</Link>
        <Link href="/stories/2">The second story</Link>
    </main>
}
