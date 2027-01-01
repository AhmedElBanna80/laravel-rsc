use std::time::Duration;

use inertia_rsc::{redirect, Consent, Node};

use crate::actions::leave;

pub fn tour() -> Node {
    <main className="page">
        <Head><title>Tour</title></Head>
        <h1>Tour</h1>
        <Where />
        <Link href="/tour/inside/bedroom?floor=2" transitionTypes={["forwards"]}>
            Bedroom <Pending />
        </Link>
        <form action={leave}><button>To the kitchen</button></form>
    </main>
}

pub fn part(what: String) -> Node {
    <main className="page">
        <h1>A part of a page</h1>
        <Caught title="This part is missing">
            <Suspense fallback={<p>Loading…</p>}><Part what={what} slow={true} /></Suspense>
        </Caught>
        <Link href="/parts/fine">Another one</Link>
    </main>
}

pub fn at_once(what: String) -> Node {
    <main className="page">
        <h1>A part without a fallback</h1>
        <Part what={what} slow={false} />
    </main>
}

pub fn waits() -> Node {
    <main className="page">
        <h1>A page that waits</h1>
        <Slowly />
    </main>
}

async fn Slowly() -> Node {
    tokio::time::sleep(Duration::from_millis(300)).await;
    <p className="slowly">Here at last.</p>
}

pub fn styled() -> Node {
    <main className="page">
        <h1>Styled</h1>
        <Styles>
            <Badge name="early" color="rgb(200, 0, 0)" />
            <Suspense fallback={<p>Loading…</p>}><Late /></Suspense>
        </Styles>
        <Hosted />
        <Link href="/about">About</Link>
    </main>
}

async fn Late() -> Node {
    tokio::time::sleep(Duration::from_millis(300)).await;
    <Badge name="late" color="rgb(0, 0, 200)" />
}

struct PartProps {
    what: String,
    slow: bool,
}

async fn Part(props: PartProps) -> laravel::Result<Node> {
    if props.slow {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    match props.what.as_str() {
        "missing" => Err(laravel::abort(404)),
        "forbidden" => Err(laravel::abort(403)),
        "broken" => Err(laravel::Error::msg("no database")),
        "moved" => redirect("/tour/inside/hall"),
        _ => Ok(<p className="fine">This part is fine.</p>),
    }
}

pub fn outside(consent: &Consent) -> Node {
    <main className="page">
        <h1>From others</h1><Outside agreed={consent.answer("analytics")} />
    </main>
}

pub fn outside_more() -> Node {
    <main className="page"><h1>More from others</h1><OutsideMore /></main>
}

pub fn scripts() -> Node {
    <main className="page">
        <h1>Scripts</h1>
        <Script src="/scripts/early.js" strategy="beforeInteractive" />
        <Script src="/scripts/after.js" />
        <Script src="/scripts/idle.js" strategy="lazyOnload" />
        <Script id="inline">{"window.__order.push('inline <b>&')"}</Script>
        <Chart />
        <Vitals />
        <Suspense fallback={<p>One more script…</p>}>{late().await}</Suspense>
        <Link href="/">Photos</Link>
    </main>
}

async fn late() -> Node {
    tokio::time::sleep(Duration::from_millis(300)).await;
    <Script src="/scripts/late.js" strategy="beforeInteractive" />
}
