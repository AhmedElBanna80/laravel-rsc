//! Pictures from markup, like `ImageResponse` of Next.js, for links that are shared. Without
//! a browser: takumi does the layout and the drawing.
use std::fmt::Write;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bytes::Bytes;
use laravel::axum::body::Body;
use laravel::axum::http::{header, Response as HttpResponse};
use laravel::http::Response;
use takumi::prelude::{
    FontResource, Fonts, FromHtmlOptions, OutputFormat, RenderOptions, Viewport,
};

use crate::cache::CacheValue;
use crate::files::{base64, fetch, public_file};
use crate::rust_rsc::{ElementType, IntoNode, Node, Props, Value};

/// A picture of another site that is larger than this is not read.
const LARGEST_FILE: usize = 50 << 20;

/// A picture made of markup, for `og:image`:
///
/// ```ignore
/// async fn share_picture(Params(id): Params<u32>) -> laravel::Result<Response> {
///     let photo = data::photo(id)?;
///     ImageResponse::new(pages::card(&photo)).response().await
/// }
/// ```
///
/// `style` is a text here: `style="display: flex; font-size: 64px"`, and `tw` has classes of
/// Tailwind. Layout is flexbox, grid or blocks. Components are Rust functions, async ones too.
/// `<img>` and `<Image>` show files of the `public` folder and addresses of other sites. There
/// are no scripts, so there are no client components. Pictures of sites that are not on a public
/// address, such as `http://localhost`, are refused.
///
/// It has one font, Geist, with Latin letters. Add others with [`font`](Self::font), also for emoji.
#[must_use = "call `response` to get the answer"]
pub struct ImageResponse {
    node: Node,
    size: (u32, u32),
    fonts: Vec<Bytes>,
    keep: Duration,
}

impl ImageResponse {
    /// 1200 by 630 pixels, which is what most sites ask for.
    pub fn new(node: impl IntoNode) -> Self {
        Self {
            node: node.into_node(),
            size: (1200, 630),
            fonts: Vec::new(),
            keep: Duration::ZERO,
        }
    }

    /// Another size, in pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = (width, height);
        self
    }

    /// A font, as TTF, OTF, WOFF or WOFF2: `font(include_bytes!("../fonts/Inter.ttf").as_slice())`.
    /// Its name for `font-family` is the one in the file.
    pub fn font(mut self, font: impl Into<Bytes>) -> Self {
        self.fonts.push(font.into());
        self
    }

    /// How long browsers and other sites may keep it without asking again. Without this they
    /// always ask.
    pub fn keep(mut self, time: Duration) -> Self {
        self.keep = time;
        self
    }

    /// The picture as a PNG file.
    ///
    /// # Errors
    ///
    /// Fails when a component or a picture in it does, and when a font cannot be read.
    pub async fn png(mut self) -> laravel::Result<Bytes> {
        self.node.settle().await?;
        let mut html = String::new();
        write(&self.node, &mut html)?;
        let html = with_pictures(html).await?;
        let made = tokio::task::spawn_blocking(move || draw(&html, self.size, &self.fonts));
        made.await?
    }

    /// The picture as an answer.
    ///
    /// # Errors
    ///
    /// Fails as [`png`](Self::png) does.
    pub async fn response(self) -> laravel::Result<Response> {
        let keep = self.keep.as_secs();
        let png = self.png().await?;
        let answer = HttpResponse::builder()
            .header(header::CONTENT_TYPE, "image/png")
            .header(
                header::CACHE_CONTROL,
                format!("public, max-age={keep}, must-revalidate"),
            )
            .body(Body::from(png))?;
        Ok(Response::from_http(answer))
    }
}

fn failed(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(format!("a picture could not be made: {error}"))
}

fn draw(html: &str, (width, height): (u32, u32), more: &[Bytes]) -> laravel::Result<Bytes> {
    static GEIST: LazyLock<Result<Arc<Fonts>, String>> = LazyLock::new(|| {
        let mut fonts = Fonts::default();
        for file in [
            include_bytes!("../assets/geist/geist-latin-wght-normal.woff2").as_slice(),
            include_bytes!("../assets/geist/geist-latin-ext-wght-normal.woff2").as_slice(),
        ] {
            let added = fonts.register(FontResource::new(file));
            added.map_err(|error| error.to_string())?;
        }
        Ok(Arc::new(fonts))
    });
    let mut fonts = GEIST.as_ref().map_err(failed)?.clone();
    if !more.is_empty() {
        // The app's own go first.
        let mut own = Fonts::default();
        for file in more {
            own.register(FontResource::new(file.to_vec()))
                .map_err(failed)?;
        }
        for file in [
            include_bytes!("../assets/geist/geist-latin-wght-normal.woff2").as_slice(),
            include_bytes!("../assets/geist/geist-latin-ext-wght-normal.woff2").as_slice(),
        ] {
            own.register(FontResource::new(file)).map_err(failed)?;
        }
        fonts = Arc::new(own);
    }
    let node = takumi::from_html(html, FromHtmlOptions::default()).map_err(failed)?;
    let options = RenderOptions::builder()
        .viewport(Viewport::new((width, height)))
        .node(node)
        .fonts(&fonts)
        .build();
    let picture = takumi::render(options).map_err(failed)?;
    let mut png = Vec::new();
    takumi::write_image(&picture, &mut png, OutputFormat::Png).map_err(failed)?;
    Ok(png.into())
}

const VOID: [&str; 7] = ["br", "hr", "img", "input", "link", "meta", "wbr"];

fn write(node: &Node, out: &mut String) -> laravel::Result<()> {
    match node {
        Node::Empty => {}
        Node::Text(text) => escape(text, out),
        Node::Number(number) => out.push_str(&number.to_string()),
        Node::Fragment(nodes) | Node::List(nodes) => {
            nodes.iter().try_for_each(|node| write(node, out))?;
        }
        Node::Suspense(boundary) => write(&boundary.content, out)?,
        Node::Element(element) => {
            let tag = match &element.kind {
                ElementType::Host(tag) if tag == crate::render::FRAGMENT => {
                    return element
                        .children
                        .iter()
                        .try_for_each(|node| write(node, out));
                }
                ElementType::Host(tag) => tag.as_ref(),
                ElementType::Client(client) if client.id == "Image" => "img",
                ElementType::Client(client) => {
                    return Err(failed(format!(
                        "<{}> is a client component, and a picture has no scripts",
                        client.id
                    )));
                }
            };
            out.push('<');
            out.push_str(tag);
            let mut raw = None;
            for (name, value) in element.props.iter() {
                attribute(name, value, out, &mut raw);
            }
            out.push('>');
            if VOID.contains(&tag) {
                return Ok(());
            }
            if let Some(html) = raw {
                out.push_str(html);
            }
            element
                .children
                .iter()
                .try_for_each(|node| write(node, out))?;
            let _ = write!(out, "</{tag}>");
        }
        Node::Lazy(_) | Node::Data(_) | Node::Passed(_) => {
            return Err(failed("it has something in it that cannot be shown"));
        }
    }
    Ok(())
}

fn attribute<'a>(name: &str, value: &'a Value, out: &mut String, raw: &mut Option<&'a str>) {
    let text = match value {
        Value::Object(props) if name == "dangerouslySetInnerHTML" => {
            if let Some(Value::String(html)) = props.get("__html") {
                *raw = Some(html);
            }
            return;
        }
        Value::Object(props) if name == "style" => css(props),
        Value::String(text) => text.clone(),
        Value::Int(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Bool(true) => String::new(),
        _ => return,
    };
    let name = if name == "className" { "class" } else { name };
    let _ = write!(out, " {name}=\"");
    escape(&text, out);
    out.push('"');
}

/// React's form of a style: `{"fontSize": 64}`.
fn css(props: &Props) -> String {
    const PLAIN: [&str; 8] = [
        "flex",
        "flex-grow",
        "flex-shrink",
        "font-weight",
        "line-height",
        "opacity",
        "order",
        "z-index",
    ];
    let mut out = String::new();
    for (name, value) in props.iter() {
        let mut property = String::new();
        for letter in name.chars() {
            if letter.is_ascii_uppercase() {
                property.push('-');
            }
            property.push(letter.to_ascii_lowercase());
        }
        let unit = if PLAIN.contains(&property.as_str()) {
            ""
        } else {
            "px"
        };
        let _ = match value {
            Value::String(text) => write!(out, "{property}:{text};"),
            Value::Int(number) => write!(out, "{property}:{number}{unit};"),
            Value::Float(number) => write!(out, "{property}:{number}{unit};"),
            _ => Ok(()),
        };
    }
    out
}

fn escape(text: &str, out: &mut String) {
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

/// Puts each picture in the place of its address.
async fn with_pictures(html: String) -> laravel::Result<String> {
    const START: &str = " src=\"";
    let (mut out, mut rest) = (String::with_capacity(html.len()), html.as_str());
    while let Some(at) = rest.find(START) {
        let (before, after) = rest.split_at(at + START.len());
        out.push_str(before);
        let end = after.find('"').unwrap_or(after.len());
        let url = after[..end].replace("&amp;", "&");
        if url.starts_with("data:") {
            out.push_str(&url);
        } else {
            let bytes = load(&url).await?;
            let _ = write!(out, "data:{};base64,{}", kind(&bytes), base64(&bytes));
        }
        rest = &after[end..];
    }
    Ok(out + rest)
}

fn kind(bytes: &[u8]) -> &'static str {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', ..] => "image/webp",
        _ => "image/svg+xml",
    }
}

async fn load(url: &str) -> laravel::Result<Bytes> {
    if url.starts_with("https://") || url.starts_with("http://") {
        // The address may have come from a visitor. Not one in the network of this server.
        let web = |url: &str| url.starts_with("https://") || url.starts_with("http://");
        let picture = fetch(url.to_owned(), LARGEST_FILE, web).await;
        return picture.map_err(|error| failed(format!("{url}: {error}")));
    }
    let missing = || failed(format!("there is no `{url}` in the `public` folder"));
    let path = public_file(url).ok_or_else(missing)?;
    let read = tokio::task::spawn_blocking(move || std::fs::read(path)).await?;
    Ok(read.map_err(|_| missing())?.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rust_rsc::{client, el, lazy, suspense};

    #[tokio::test]
    async fn markup_becomes_html() {
        let mut node = el(
            "div",
            Props::new().with("className", "a \"b\"").with(
                "style",
                Value::Object(
                    Props::new()
                        .with("fontSize", 64)
                        .with("opacity", 0.5)
                        .with("color", "red"),
                ),
            ),
            (
                "1 < 2 & 3",
                el("br", (), ()),
                suspense("wait", async { el("p", (), "slow") }),
                lazy(async { "later" }),
            ),
        );
        node.settle().await.unwrap();
        let mut html = String::new();
        write(&node, &mut html).unwrap();
        assert_eq!(html, "<div class=\"a &quot;b&quot;\" style=\"font-size:64px;opacity:0.5;color:red;\">1 &lt; 2 &amp; 3<br><p>slow</p>later</div>");
        let error = write(&client("Chart", ()), &mut html).unwrap_err();
        assert!(
            error.to_string().contains("<Chart> is a client component"),
            "{error}"
        );
    }

    /// The size is in the header of a PNG file.
    #[tokio::test]
    async fn a_picture_of_the_size_that_was_asked_for() {
        let text = |text: &'static str| {
            el(
                "div",
                Props::new().with(
                    "style",
                    "width: 100%; height: 100%; background: #fff; font-size: 60px",
                ),
                text,
            )
        };
        let png = ImageResponse::new(text("Hello"))
            .size(300, 200)
            .png()
            .await
            .unwrap();
        assert_eq!(&png[..4], b"\x89PNG");
        assert_eq!(png[16..24], [0, 0, 1, 44, 0, 0, 0, 200]);
        let empty = ImageResponse::new(text(""))
            .size(300, 200)
            .png()
            .await
            .unwrap();
        assert_ne!(png, empty, "the text is drawn");
    }
}
