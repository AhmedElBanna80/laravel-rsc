// `<Link>` needs no component of the app: inertia-rsc brings it.
use inertia_rsc::{Node, Props};

pub fn links(home: &str) -> Node {
    <>
        <Head>
            <title>Links &amp; {"</title><b>more"}</title>
            <meta name="description" content={"Every kind of \"link\""} />
        </Head>
        <main>
            <h1>Every kind of link</h1>
            <Form action="/" className="find"><input name="q" aria-label="Venue" /><button>
                Find
            </button></Form>
            <div className="raw" dangerouslySetInnerHTML={"<em>From a CMS</em> $1"} />
            <ul className="links">
                <li><Link href="/">Plain</Link></li>
                <li><Link href="/?q=gent" prefetch>Fetched in advance</Link></li>
                <li><Link href="/?q=brugge" prefetch="shell">Shell in advance</Link></li>
                <li><Link href={home} className="whole">Whole address</Link></li>
                <li><Link href="https://example.com" prefetch>Another site</Link></li>
                <li><Link href=" https://example.com/spaced ">With spaces</Link></li>
                <li><Link href="http://">Not an address</Link></li>
                <li><Link href="mailto:venues@example.com">Mail</Link></li>
                <Row attributes={Props::new().with("id", "last").with("title", "given")}>
                    Spread
                </Row>
            </ul>
        </main>
    </>
}

struct RowProps {
    attributes: Props,
    children: Node,
}

fn Row(
    RowProps {
        attributes,
        children,
    }: RowProps,
) -> Node {
    <li {...attributes} title="Row">{children}</li>
}
