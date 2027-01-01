use std::time::Duration;

use inertia_rsc::{picture, Node};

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
                    <Image
                        src={format!("/images/{}.jpg", photo.file)}
                        alt={&photo.title}
                        width={400}
                        height={267}
                    />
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
        <Head>
            <title>{&photo.title}</title>
            <meta
                property="og:image"
                content={laravel::url::to(&format!("/photos/{}/share.png", photo.id))}
            />
        </Head>
        <Link href="/">← All photos</Link>
        <h1>{&photo.title}</h1>
        <Details photo={photo} />
    </main>
}

/// The same photo, over the page with all photos.
pub fn photo_over_page(photo: Photo) -> Node {
    let next = photo.id % 4 + 1;
    <Modal title={&photo.title}>
        <h2>{&photo.title}</h2>
        <Details photo={photo} />
        <Link href={format!("/photos/{next}")} into="modal">Next photo</Link>
    </Modal>
}

struct DetailsProps {
    photo: Photo,
}

fn Details(DetailsProps { photo }: DetailsProps) -> Node {
    <article className="details">
        <Image
            src={format!("/images/{}.jpg", photo.file)}
            alt=""
            width={800}
            height={534}
            preload
        />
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

/// Every way to show a picture.
pub fn pictures() -> laravel::Result<Node> {
    let dunes = picture("images/dunes.jpg")?;
    Ok(<main className="page">
        <h1>Pictures</h1>
        <Image id="fixed" src={&dunes.src} width={300} height={200} alt="Dunes" />
        <Image
            id="wide"
            src={&dunes.src}
            width={dunes.width}
            height={dunes.height}
            sizes="(max-width: 700px) 100vw, 50vw"
            quality={40}
            placeholder="blur"
            blurDataURL={&dunes.blur_data_url}
            alt="Dunes"
        />
        <div style="position: relative; height: 100px"><Image
            id="filled"
            src="/images/fjord.jpg"
            fill
            alt="Fjord"
        /></div>
        <Image
            id="as-it-is"
            src="/images/fjord.jpg"
            width={30}
            height={20}
            unoptimized
            alt="Fjord"
        />
    </main>)
}

pub fn share_card(photo: &Photo) -> Node {
    <div
        style="display: flex; flex-direction: column; justify-content: flex-end; width: 100%; height: 100%; background: #222"
    >
        {/* allow-unnamed: this markup becomes a picture itself, whose text is in the page that shows it */}
        <img
            src={format!("/images/{}.jpg", photo.file)}
            style="position: absolute; width: 1200px; height: 630px; object-fit: cover"
        />
        <h1 style="position: relative; margin: 48px; font-size: 120px; color: white">
            {&photo.title}
        </h1>
        <Likes likes={photo.likes} />
    </div>
}

struct LikesProps {
    likes: u32,
}

async fn Likes(props: LikesProps) -> Node {
    <p style="position: relative; margin: 0 48px 48px; font-size: 48px; color: white">
        {props.likes} likes
    </p>
}

pub struct H2Props {
    pub children: Node,
}

/// Every heading of this level in an `.mdx` file.
pub fn H2(props: H2Props) -> Node {
    <h2 className="own-heading">{props.children}</h2>
}
