//! Files of the app's `public` folder.
#[cfg(any(feature = "images", feature = "og"))]
use {
    bytes::Bytes,
    futures_util::StreamExt,
    laravel::axum::http::{header, Uri},
    laravel::http::client,
    std::net::{IpAddr, SocketAddr},
    std::path::PathBuf,
    std::time::Duration,
};

/// The file in `public` that this address is of.
#[cfg(any(feature = "images", feature = "og"))]
pub(crate) fn public_file(url: &str) -> Option<PathBuf> {
    let path = url.split(['?', '#']).next()?;
    let path = decoded(path)?;
    // `x../private` has to be refused too, so nothing before the first `/` is passed over.
    let path = path.strip_prefix('/')?;
    // Also no hidden files.
    let plain = path.split('/').all(|part| {
        !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', '\0', ':'])
    });
    plain.then(|| laravel::config().app.public_path(path))
}

pub(crate) fn decoded(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(if byte == b'%' {
            let digits = [rest.next()?, rest.next()?];
            u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?
        } else {
            byte
        });
    }
    String::from_utf8(bytes).ok()
}

/// This path as browsers and libraries write it. `/ab` has many other spellings, such as `/%61b`,
/// which the router reads as another address. `/a%40b` and `/a@b` both stay, because one function of
/// JavaScript escapes that and another does not.
pub(crate) fn as_usual(path: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, after @ ..] = rest {
        let digits = after.get(..2).filter(|_| *first == b'%');
        let digits = digits.filter(|digits| digits.iter().all(u8::is_ascii_hexdigit));
        let escaped = digits
            .and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok());
        let byte = escaped.unwrap_or(*first);
        let as_it_is = if escaped.is_some() {
            rest = &after[2..];
            byte.is_ascii_alphanumeric() || b"-._~".contains(&byte)
        } else {
            rest = after;
            byte.is_ascii_graphic() && !b"%\"<>^`{}".contains(&byte)
        };
        if as_it_is {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(any(feature = "images", feature = "og"))]
pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let bits = three.iter().enumerate().fold(0, |bits, (at, byte)| {
            bits | u32::from(*byte) << (16 - 8 * at)
        });
        for at in 0..4 {
            out.push(if at <= three.len() {
                char::from(LETTERS[(bits >> (18 - 6 * at)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

/// A picture of another site, whose address, and each one it redirects to, `is_allowed`.
#[cfg(any(feature = "images", feature = "og"))]
pub(crate) async fn fetch(
    mut url: String,
    largest: usize,
    is_allowed: impl Fn(&str) -> bool,
) -> laravel::Result<Bytes> {
    for _ in 0..=3 {
        let (host, addresses) = public_addresses(&url).await?;
        let request = client::get(&url)
            .timeout(Duration::from_secs(7))
            .configure_transport(move |transport| {
                transport
                    .redirect(client::reqwest::redirect::Policy::none())
                    // The name could have another address when it is looked up again.
                    .resolve_to_addrs(&host, &addresses)
            });
        let response = request.stream().await?;
        let status = response.status();
        if status.is_redirection() {
            let to = response.headers().get(header::LOCATION);
            let to = to.and_then(|to| to.to_str().ok()).unwrap_or_default();
            let to = redirected(&url, to);
            // It has to be allowed as well.
            url = to.filter(|to| is_allowed(to)).ok_or_else(|| {
                laravel::abort_with(400, "the picture is at an address that is not allowed")
            })?;
            continue;
        }
        if !status.is_success() {
            return Err(laravel::abort(if status == 404 { 404 } else { 502 }));
        }
        let mut chunks = response.chunks();
        let mut bytes = Vec::new();
        while let Some(chunk) = chunks.next().await {
            bytes.extend_from_slice(&chunk?);
            if bytes.len() > largest {
                return Err(too_large());
            }
        }
        return Ok(bytes.into());
    }
    Err(laravel::abort_with(502, "the picture moves too often"))
}

/// `to` can be only a path.
#[cfg(any(feature = "images", feature = "og"))]
fn redirected(from: &str, to: &str) -> Option<String> {
    let from = client::reqwest::Url::parse(from).ok()?;
    from.join(to).ok().map(String::from)
}

#[cfg(any(feature = "images", feature = "og"))]
pub(crate) fn too_large() -> laravel::Error {
    laravel::abort_with(413, "the picture is too large")
}

#[cfg(any(feature = "images", feature = "og"))]
/// The name of an allowed site must not lead into the network that this server is in.
async fn public_addresses(url: &str) -> laravel::Result<(String, Vec<SocketAddr>)> {
    let uri: Uri = url.parse()?;
    let host = uri.host().unwrap_or_default().trim_matches(['[', ']']);
    let usual = if uri.scheme_str() == Some("http") {
        80
    } else {
        443
    };
    let port = uri.port_u16().unwrap_or(usual);
    let found: Vec<_> = tokio::net::lookup_host((host, port)).await?.collect();
    if found.is_empty() || found.iter().any(|address| !is_public(address.ip())) {
        return Err(laravel::abort_with(
            400,
            "the picture is not on a public address",
        ));
    }
    Ok((host.to_owned(), found))
}

#[cfg(any(feature = "images", feature = "og"))]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(feature = "images", feature = "og"))]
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

    #[cfg(any(feature = "images", feature = "og"))]
    #[test]
    fn a_picture_that_moved_is_found_from_where_it_was() {
        let to = |to| redirected("https://a.net/photos/a.jpg?x=1", to).unwrap();
        assert_eq!(to("/b.jpg"), "https://a.net/b.jpg");
        assert_eq!(to("b.jpg"), "https://a.net/photos/b.jpg");
        assert_eq!(to("//b.net/c.jpg"), "https://b.net/c.jpg");
        assert_eq!(to("http://b.net/c.jpg"), "http://b.net/c.jpg");
    }

    #[cfg(any(feature = "images", feature = "og"))]
    #[test]
    fn base64_as_everyone_writes_it() {
        assert_eq!(
            ["", "f", "fo", "foo", "foob"].map(|text| base64(text.as_bytes())),
            ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]
        );
    }

    #[test]
    fn an_address_has_a_usual_spelling() {
        for path in [
            "/",
            "/a/b",
            "/a%2Fb",
            "/o'neil(1)!",
            "/a@b",
            "/a%40b",
            "/%C3%A9",
            "/%252F",
        ] {
            assert_eq!(as_usual(path), path);
        }
        for (path, usual) in [
            ("/%61", "/a"),
            ("/%c3%a9", "/%C3%A9"),
            ("/é", "/%C3%A9"),
            ("/%7E", "/~"),
            ("/a b", "/a%20b"),
            ("/%zz%+1%", "/%25zz%25+1%25"),
            ("/a\"b", "/a%22b"),
        ] {
            assert_eq!(as_usual(path), usual);
        }
    }

    #[test]
    fn addresses_are_read_as_a_server_does() {
        assert_eq!(decoded("/a%20b%C3%A9.jpg").as_deref(), Some("/a bé.jpg"));
        assert_eq!(decoded("/%zz"), None);
        assert_eq!(decoded("/%f"), None);
    }
}
