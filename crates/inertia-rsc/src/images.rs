//! Pictures of the right size and format for `<Image>`, like the image optimizer of Next.js.
use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use bytes::Bytes;
use fast_image_resize::{images::Image as Pixels, IntoImageView, PixelType, Resizer};
use futures_util::StreamExt;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use laravel::axum::body::Body;
use laravel::axum::extract::Query;
use laravel::axum::http::{header, HeaderMap, Response as HttpResponse, StatusCode, Uri};
use laravel::http::{client, Response};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::files::{base64, public_file};

/// Where `<Image>` asks for pictures. `js/src/image.tsx` has the same address and widths.
const PATH: &str = "/_image";
/// Of the browser window, and of smaller pictures. Other widths are refused, so that nobody
/// can fill the disk.
const WIDTHS: [u32; 16] = [
    16, 32, 48, 64, 96, 128, 256, 384, 640, 750, 828, 1080, 1200, 1920, 2048, 3840,
];
/// A picture that is larger than this is not read.
const LARGEST_FILE: usize = 50 << 20;
const LARGEST_SIDE: u32 = 16_384;

/// The route that makes the pictures of `<Image>`: smaller ones, as WebP. Each is made once
/// and kept in `storage/framework/cache/images`.
///
/// ```ignore
/// .with_routing(|routing, _| {
///     routing.routes(|route| inertia_rsc::Images::new().routes(route));
/// })
/// ```
///
/// Pictures come from the app's `public` folder. Those of other sites have to be allowed.
#[derive(Debug, Clone)]
pub struct Images {
    allowed: Vec<String>,
    qualities: Vec<u8>,
    keep: Duration,
    most: u64,
}

impl Default for Images {
    fn default() -> Self {
        Self::new()
    }
}

impl Images {
    /// As in Next.js: quality 75, kept for four hours by browsers, and at most 500 MB.
    pub fn new() -> Self {
        Self {
            allowed: Vec::new(),
            qualities: vec![75],
            keep: Duration::from_secs(4 * 3600),
            most: 500 << 20,
        }
    }

    /// Also pictures whose address starts with this, such as `https://cdn.example.com/photos/`.
    /// The host is always complete: `https://cdn.example.com` does not allow
    /// `https://cdn.example.com.other.net`.
    ///
    /// # Panics
    ///
    /// Panics when it does not start with `https://` or `http://` and a host.
    #[must_use]
    pub fn allow(mut self, start: impl Into<String>) -> Self {
        let mut start = start.into();
        let host = start
            .strip_prefix("https://")
            .or_else(|| start.strip_prefix("http://"));
        match host {
            None | Some("") => panic!("`{start}` is not the start of an address, such as `https://cdn.example.com/photos/`"),
            Some(rest) if !rest.contains('/') => start.push('/'),
            Some(_) => {}
        }
        self.allowed.push(start);
        self
    }

    /// The values that `<Image quality>` can have, from 1 to 100. The default is only 75.
    #[must_use]
    pub fn qualities(mut self, qualities: impl IntoIterator<Item = u8>) -> Self {
        self.qualities = qualities.into_iter().collect();
        self
    }

    /// How long a browser keeps a picture before it asks again.
    #[must_use]
    pub fn keep(mut self, time: Duration) -> Self {
        self.keep = time;
        self
    }

    /// How many bytes of pictures are kept on disk. The oldest go first.
    #[must_use]
    pub fn disk(mut self, bytes: u64) -> Self {
        self.most = bytes;
        self
    }

    /// Adds the route `GET /_image`.
    pub fn routes(self, route: &mut Router) {
        let images = Arc::new(self);
        route.get(
            PATH,
            async move |headers: HeaderMap, Query(asked): Query<Asked>| {
                images.answer(&headers, asked).await
            },
        );
    }

    async fn answer(&self, headers: &HeaderMap, asked: Asked) -> laravel::Result<Response> {
        let quality = asked.q.unwrap_or(75);
        if !WIDTHS.contains(&asked.w) || !self.qualities.contains(&quality) {
            return Err(laravel::abort_with(
                400,
                "this width or quality is not one of those allowed",
            ));
        }
        let source = self.source(&asked.url)?;
        let webp = headers.get_all(header::ACCEPT).iter().any(|accept| {
            accept
                .to_str()
                .is_ok_and(|accept| accept.contains("image/webp"))
        });
        let mut key = DefaultHasher::new();
        // A file that has changed is another one.
        (&asked.url, asked.w, quality, webp).hash(&mut key);
        if let Source::File(path) = &source {
            let file = path.metadata().map_err(|_| laravel::abort(404))?;
            (file.len(), file.modified().ok()).hash(&mut key);
        }
        let key = format!("{:016x}", key.finish());
        let folder = laravel::config().app.storage_path("framework/cache/images");
        let picture = self.find_or_make(&folder, &key, source, asked.w, quality, webp);
        let (kind, bytes) = picture.await?;

        let tag = format!("\"{key}\"");
        let known = headers.get(header::IF_NONE_MATCH);
        let unchanged = known.is_some_and(|known| known.as_bytes() == tag.as_bytes());
        let answer = HttpResponse::builder()
            .header(header::ETAG, tag)
            .header(header::VARY, "Accept")
            .header(
                header::CACHE_CONTROL,
                format!("public, max-age={}, must-revalidate", self.keep.as_secs()),
            )
            // It may have come from another site. Opened on its own, it is not a page of this one.
            .header(
                header::CONTENT_SECURITY_POLICY,
                "script-src 'none'; sandbox;",
            )
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
        let answer = if unchanged {
            answer.status(StatusCode::NOT_MODIFIED).body(Body::empty())
        } else {
            answer
                .header(header::CONTENT_TYPE, kind.to_mime_type())
                .body(Body::from(bytes))
        };
        Ok(Response::from_http(answer?))
    }

    fn source(&self, url: &str) -> laravel::Result<Source> {
        if url.starts_with('/') && !url.starts_with("//") {
            let path = public_file(url).ok_or_else(|| laravel::abort(404))?;
            return Ok(Source::File(path));
        }
        let allowed = self.is_allowed(url);
        allowed
            .then(|| Source::Remote(url.to_owned()))
            .ok_or_else(|| laravel::abort_with(400, "pictures of this address are not allowed"))
    }

    fn is_allowed(&self, url: &str) -> bool {
        // `https://cdn.example.com@other.net/` and `/photos/../private`.
        let plain =
            !url.contains(['\\', '@', '#']) && !has_dots(url.split('?').next().unwrap_or(url));
        plain && self.allowed.iter().any(|start| url.starts_with(start))
    }

    async fn find_or_make(
        &self,
        folder: &Path,
        key: &str,
        source: Source,
        width: u32,
        quality: u8,
        webp: bool,
    ) -> laravel::Result<(ImageFormat, Bytes)> {
        let fresh = matches!(source, Source::Remote(_)).then_some(self.keep);
        if let Some(found) = find(folder, key, fresh).await {
            return Ok(found);
        }
        // The others who want the same one wait for it.
        let turn = turn_for(key);
        let _turn = turn.lock().await;
        if let Some(found) = find(folder, key, fresh).await {
            return Ok(found);
        }
        let original = match source {
            Source::File(path) => {
                let size = tokio::task::spawn_blocking(move || {
                    let size = fs::metadata(&path)?.len();
                    let small = size <= LARGEST_FILE as u64;
                    small.then(|| fs::read(path)).transpose()
                });
                let read = size.await?.map_err(|_| laravel::abort(404))?;
                Bytes::from(read.ok_or_else(too_large)?)
            }
            Source::Remote(url) => fetch(self, url).await?,
        };
        // As many at a time as there are processors: a large picture takes much memory.
        static WORKERS: LazyLock<Semaphore> = LazyLock::new(|| {
            Semaphore::new(std::thread::available_parallelism().map_or(2, usize::from))
        });
        let _worker = WORKERS.acquire().await?;
        let made = tokio::task::spawn_blocking(move || make(&original, width, quality, webp));
        let (kind, bytes) = made
            .await?
            .map_err(|error| laravel::Error::new(400, error))?;
        let (folder, key, most) = (folder.to_owned(), key.to_owned(), self.most);
        let copy = bytes.clone();
        tokio::task::spawn_blocking(move || {
            // Without the disk each picture is made again, which still works.
            if let Err(error) = store(&folder, &key, kind, &copy, most) {
                laravel::report(laravel::Error::from(error).context("a picture was not kept"));
            }
        })
        .await?;
        Ok((kind, bytes))
    }
}

#[derive(Debug, Deserialize)]
struct Asked {
    url: String,
    w: u32,
    q: Option<u8>,
}

#[derive(Debug, PartialEq)]
enum Source {
    File(PathBuf),
    Remote(String),
}

fn too_large() -> laravel::Error {
    laravel::abort_with(413, "the picture is too large")
}

/// `..`, also written as `%2e%2e`.
fn has_dots(path: &str) -> bool {
    let path = path
        .to_ascii_lowercase()
        .replace("%2e", ".")
        .replace("%2f", "/");
    path.split('/').any(|part| part == "..")
}

/// One for each picture that is being made.
fn turn_for(key: &str) -> Arc<tokio::sync::Mutex<()>> {
    type Turns = Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>;
    static TURNS: LazyLock<Turns> = LazyLock::new(Mutex::default);
    let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
    turns.retain(|_, turn| Arc::strong_count(turn) > 1);
    turns.entry(key.to_owned()).or_default().clone()
}

const KINDS: [(ImageFormat, &str); 4] = [
    (ImageFormat::WebP, "webp"),
    (ImageFormat::Jpeg, "jpg"),
    (ImageFormat::Png, "png"),
    (ImageFormat::Gif, "gif"),
];

async fn find(folder: &Path, key: &str, fresh: Option<Duration>) -> Option<(ImageFormat, Bytes)> {
    let start = folder.join(key);
    let found = tokio::task::spawn_blocking(move || {
        KINDS.into_iter().find_map(|(kind, extension)| {
            let path = start.with_extension(extension);
            let bytes = fs::read(&path).ok()?;
            if let Some(fresh) = fresh {
                let made = path.metadata().ok()?.modified().ok()?;
                // The other site may have another one by now.
                if made.elapsed().unwrap_or_default() > fresh {
                    return None;
                }
            }
            Some((kind, Bytes::from(bytes)))
        })
    });
    found.await.ok()?
}

fn store(
    folder: &Path,
    key: &str,
    kind: ImageFormat,
    bytes: &[u8],
    most: u64,
) -> std::io::Result<()> {
    static STORED: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(folder)?;
    let extension = KINDS.into_iter().find(|(other, _)| *other == kind);
    let extension = extension.map_or("webp", |(_, extension)| extension);
    // Nobody can read half of it.
    let number = STORED.fetch_add(1, Ordering::Relaxed);
    let part = folder.join(format!("{key}.{}-{number}.part", std::process::id()));
    fs::write(&part, bytes)?;
    fs::rename(part, folder.join(key).with_extension(extension))?;
    if number.is_multiple_of(100) {
        tidy(folder, most)?;
    }
    Ok(())
}

/// Takes the oldest away until the others fit.
fn tidy(folder: &Path, most: u64) -> std::io::Result<()> {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = fs::read_dir(folder)?
        .filter_map(|entry| {
            let (path, data) = entry.ok().map(|entry| (entry.path(), entry.metadata()))?;
            let data = data.ok().filter(fs::Metadata::is_file)?;
            Some((data.modified().ok()?, data.len(), path))
        })
        .collect();
    files.sort();
    let mut size: u64 = files.iter().map(|(_, size, _)| size).sum();
    for (_, of_this, path) in files {
        if size <= most {
            break;
        }
        let _ = fs::remove_file(path); // Another process may have been first.
        size -= of_this;
    }
    Ok(())
}

async fn fetch(images: &Images, mut url: String) -> laravel::Result<Bytes> {
    for _ in 0..=3 {
        refuse_local(&url).await?;
        let request = client::get(&url)
            .timeout(Duration::from_secs(7))
            .configure_transport(|transport| {
                transport.redirect(client::reqwest::redirect::Policy::none())
            });
        let response = request.stream().await?;
        let status = response.status();
        if status.is_redirection() {
            let to = response.headers().get(header::LOCATION);
            let to = to.and_then(|to| to.to_str().ok()).unwrap_or_default();
            // It has to be allowed as well.
            if !images.is_allowed(to) {
                return Err(laravel::abort_with(
                    400,
                    "the picture is at an address that is not allowed",
                ));
            }
            url = to.to_owned();
            continue;
        }
        if !status.is_success() {
            return Err(laravel::abort(if status == 404 { 404 } else { 502 }));
        }
        let mut chunks = response.chunks();
        let mut bytes = Vec::new();
        while let Some(chunk) = chunks.next().await {
            bytes.extend_from_slice(&chunk?);
            if bytes.len() > LARGEST_FILE {
                return Err(too_large());
            }
        }
        return Ok(bytes.into());
    }
    Err(laravel::abort_with(502, "the picture moves too often"))
}

/// The name of an allowed site must not lead into the network that this server is in.
async fn refuse_local(url: &str) -> laravel::Result<()> {
    let uri: Uri = url.parse()?;
    let host = uri.host().unwrap_or_default().trim_matches(['[', ']']);
    let port = uri.port_u16().unwrap_or(443);
    let mut found = tokio::net::lookup_host((host, port)).await?.peekable();
    if found.peek().is_none() || found.any(|address| !is_public(address.ip())) {
        return Err(laravel::abort_with(
            400,
            "the picture is not on a public address",
        ));
    }
    Ok(())
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || ip.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (18..20).contains(&b)))
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => is_public(ip.into()),
            None => {
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local()
                    // Ways to write an IPv4 address.
                    || matches!(ip.segments()[0], 0x64 | 0x2002)
                    || ip.segments()[..6] == [0; 6])
            }
        },
    }
}

fn read(bytes: &[u8]) -> image::ImageResult<(DynamicImage, ImageFormat)> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    reader.limits(limits);
    let format = reader.format().unwrap_or(ImageFormat::Png);
    let mut decoder = reader.into_decoder()?;
    // Phones note how the camera was held. The smaller picture does not have that note.
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turned);
    Ok((picture, format))
}

fn make(
    bytes: &Bytes,
    width: u32,
    quality: u8,
    webp: bool,
) -> image::ImageResult<(ImageFormat, Bytes)> {
    // It may move, and only its first picture would be left.
    if bytes.starts_with(b"GIF8") || is_animated_webp(bytes) {
        let kind = if bytes.starts_with(b"GIF8") {
            ImageFormat::Gif
        } else {
            ImageFormat::WebP
        };
        return Ok((kind, bytes.clone()));
    }
    let (picture, format) = read(bytes)?;
    let alpha = picture.color().has_alpha();
    let picture = smaller(picture, width, alpha)?;
    let mut out = Vec::new();
    let kind = if webp {
        let (w, h) = (picture.width(), picture.height());
        let encoded = match &picture {
            DynamicImage::ImageRgba8(pixels) => webp::Encoder::from_rgba(pixels, w, h),
            other => {
                let DynamicImage::ImageRgb8(pixels) = other else {
                    unreachable!("`smaller` makes one of the two")
                };
                webp::Encoder::from_rgb(pixels, w, h)
            }
        }
        .encode(f32::from(quality));
        out.extend_from_slice(&encoded);
        ImageFormat::WebP
    } else if alpha || format == ImageFormat::Png {
        picture.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)?;
        ImageFormat::Png
    } else {
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
        picture.write_with_encoder(encoder)?;
        ImageFormat::Jpeg
    };
    Ok((kind, out.into()))
}

fn is_animated_webp(bytes: &[u8]) -> bool {
    bytes.starts_with(b"RIFF")
        && bytes.get(12..16) == Some(b"VP8X")
        && bytes.get(20).is_some_and(|flags| flags & 2 != 0)
}

/// Never larger than it was.
fn smaller(picture: DynamicImage, width: u32, alpha: bool) -> image::ImageResult<DynamicImage> {
    let picture = if alpha {
        DynamicImage::ImageRgba8(picture.into_rgba8())
    } else {
        DynamicImage::ImageRgb8(picture.into_rgb8())
    };
    if width >= picture.width() {
        return Ok(picture);
    }
    let height = u64::from(picture.height()) * u64::from(width) / u64::from(picture.width());
    let height = u32::try_from(height).unwrap_or(u32::MAX).max(1);
    let kind = picture.pixel_type().unwrap_or(PixelType::U8x4);
    let mut pixels = Pixels::new(width, height, kind);
    let failed = |error: fast_image_resize::ResizeError| {
        image::ImageError::IoError(std::io::Error::other(error.to_string()))
    };
    Resizer::new()
        .resize(&picture, &mut pixels, None)
        .map_err(failed)?;
    let pixels = pixels.into_vec();
    let made = if alpha {
        image::RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
    } else {
        image::RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
    };
    Ok(made.expect("as many bytes as the size needs"))
}

/// What `<Image>` needs to know of a picture in the `public` folder, from [`picture`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picture {
    /// Its address, which is another one when the file changes.
    pub src: String,
    pub width: u32,
    pub height: u32,
    /// A tiny copy, to show while the picture is on its way.
    pub blur_data_url: String,
}

/// Reads the size of a picture in `public`, like importing one in Next.js:
///
/// ```ignore
/// let photo = picture("photos/dunes.jpg")?;
/// <Image src={&photo.src} width={photo.width} height={photo.height} alt="Dunes"
///     placeholder="blur" blurDataURL={&photo.blur_data_url} />
/// ```
///
/// It is read once, and again when the file has changed.
///
/// # Errors
///
/// Fails when there is no such picture.
pub fn picture(path: &str) -> laravel::Result<Picture> {
    type Known = Mutex<HashMap<PathBuf, (Option<SystemTime>, Picture)>>;
    static KNOWN: LazyLock<Known> = LazyLock::new(Mutex::default);
    let url = format!("/{}", path.trim_start_matches('/'));
    let missing = || {
        laravel::Error::msg(format!(
            "there is no picture `{path}` in the `public` folder"
        ))
    };
    let file = public_file(&url).ok_or_else(missing)?;
    let changed = file.metadata().map_err(|_| missing())?.modified().ok();
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((of, picture)) = known().get(&file) {
        if *of == changed {
            return Ok(picture.clone());
        }
    }
    let (pixels, _) = read(&fs::read(&file)?)?;
    let (width, height) = (pixels.width(), pixels.height());
    let small = smaller(pixels, 8, false)?;
    let mut blur = Vec::new();
    small.write_to(&mut Cursor::new(&mut blur), ImageFormat::Png)?;
    let mut hash = DefaultHasher::new();
    changed.hash(&mut hash);
    let picture = Picture {
        src: format!("{url}?v={:08x}", hash.finish() >> 32),
        width,
        height,
        blur_data_url: format!("data:image/png;base64,{}", base64(&blur)),
    };
    known().insert(file, (changed, picture.clone()));
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, alpha: bool) -> Bytes {
        let mut out = Vec::new();
        let picture = if alpha {
            DynamicImage::new_rgba8(width, height)
        } else {
            DynamicImage::new_rgb8(width, height)
        };
        picture
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out.into()
    }

    #[test]
    fn pictures_get_smaller_and_never_larger() {
        for (webp, alpha, expected) in [
            (true, true, ImageFormat::WebP),
            (true, false, ImageFormat::WebP),
            (false, true, ImageFormat::Png),
        ] {
            let (kind, made) = make(&png(400, 200, alpha), 128, 75, webp).unwrap();
            assert_eq!(kind, expected);
            let (made, _) = read(&made).unwrap();
            assert_eq!((made.width(), made.height()), (128, 64));
        }
        let (_, made) = make(&png(40, 20, false), 640, 75, true).unwrap();
        assert_eq!(read(&made).unwrap().0.width(), 40);
        // A line is not nothing.
        let (_, made) = make(&png(4000, 1, false), 16, 75, true).unwrap();
        assert_eq!(read(&made).unwrap().0.height(), 1);
    }

    #[test]
    fn what_moves_is_left_as_it_is_and_what_is_no_picture_is_refused() {
        let gif = Bytes::from_static(b"GIF89a...");
        assert_eq!(
            make(&gif, 64, 75, true).unwrap(),
            (ImageFormat::Gif, gif.clone())
        );
        assert!(make(&Bytes::from_static(b"<svg onload='x()'>"), 64, 75, true).is_err());
    }

    #[test]
    fn only_allowed_addresses() {
        let images = Images::new()
            .allow("https://cdn.example.com")
            .allow("https://a.net/photos/");
        for good in [
            "https://cdn.example.com/a.jpg?x=1",
            "https://a.net/photos/b..c.jpg",
        ] {
            assert!(images.is_allowed(good), "{good}");
        }
        for bad in [
            "https://cdn.example.com.evil.net/a.jpg",
            "https://cdn.example.com@evil.net/a.jpg",
            "http://cdn.example.com/a.jpg",
            "https://a.net/private.jpg",
            "https://a.net/photos/../private.jpg",
            "https://a.net/photos/%2E%2e/private.jpg",
            "https://a.net/photos/..%2fprivate.jpg",
            "//a.net/photos/b.jpg",
            "file:///etc/passwd",
        ] {
            assert!(!images.is_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn local_networks_are_not_public() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "169.254.169.254",
            "192.168.0.1",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "::ffff:10.0.0.1",
            "fd00::1",
            "fe80::1",
            "64:ff9b::a00:1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn the_oldest_pictures_go_first() {
        let folder = std::env::temp_dir().join(format!("inertia-rsc-{}", laravel::str::random(8)));
        fs::create_dir(&folder).unwrap();
        for (at, name) in ["old", "middle", "new"].into_iter().enumerate() {
            let path = folder.join(name);
            fs::write(&path, [0; 10]).unwrap();
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1000 + at as u64);
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(time)
                .unwrap();
        }
        tidy(&folder, 20).unwrap();
        assert_eq!(
            ["old", "middle", "new"].map(|name| folder.join(name).exists()),
            [false, true, true]
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
