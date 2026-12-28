use std::time::Duration;

use inertia_rsc::Node;

use crate::actions::{delete, like};
use crate::data::Photo;

pub fn photos(photos: &[Photo]) -> Node {
    <main className="page">
        <Head><title>Photos</title></Head>
        <h1>Photos</h1>
        <Note />
        <section className="grid" aria-label="Photos">
            {photos.iter().map(|photo| <figure key={photo.id}>
                <Link href={format!("/photos/{}", photo.id)} into="modal">
                    <img src={format!("/photos/{}.jpg", photo.file)} alt={&photo.title} width={400} />
                    <Pending />
                </Link>
                <figcaption>{format!("{} · {} likes", photo.title, photo.likes)}</figcaption>
            </figure>)}
        </section>
        <Slot name="modal" />
    </main>
}

/// The photo on a page of its own.
pub fn photo(photo: Photo) -> Node {
    <main className="page photo-page">
        <Head><title>{&photo.title}</title></Head>
        <Link href="/">← All photos</Link>
        <Details photo={photo} />
    </main>
}

/// The same photo, over the page with all photos.
pub fn photo_over_page(photo: Photo) -> Node {
    let next = photo.id % 4 + 1;
    <Modal title={&photo.title}>
        <Details photo={photo} />
        <Link href={format!("/photos/{next}")} into="modal">Next photo</Link>
    </Modal>
}

struct DetailsProps {
    photo: Photo,
}

fn Details(DetailsProps { photo }: DetailsProps) -> Node {
    <article className="details">
        <h2>{&photo.title}</h2>
        <img src={format!("/photos/{}.jpg", photo.file)} alt="" width={800} />
        <p className="likes">{photo.likes} likes</p>
        <form action={like.bind(photo.id)}><button>Like</button></form>
        <form action={delete.bind(photo.id)}><button>Delete</button></form>
        <Suspense fallback={<p className="muted">Reading the camera’s data…</p>}>
            <Exif id={photo.id} />
        </Suspense>
    </article>
}

struct ExifProps {
    id: u32,
}

async fn Exif(props: ExifProps) -> Node {
    tokio::time::sleep(Duration::from_millis(500)).await;
    <p className="exif">{format!("1/{} s, f/8", props.id * 100)}</p>
}
