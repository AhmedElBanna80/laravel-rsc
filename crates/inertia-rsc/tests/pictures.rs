//! The route of `<Image>`, and pictures in an `ImageResponse`.
#![cfg(all(feature = "images", feature = "og"))]
use std::path::PathBuf;

use inertia_rsc::rust_rsc::el;
use inertia_rsc::{ImageResponse, Images};
use laravel::testing::prelude::*;

/// A folder for this test, with one picture in `public`.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("inertia-rsc-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("public")).unwrap();
    std::fs::write(folder.join("public/a.png"), png(40)).unwrap();
    folder
}

fn png(width: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, 10)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

fn app_in(folder: PathBuf) -> Application {
    Application::configure()
        .for_testing(folder)
        .with_envs([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ])
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| Images::new().routes(route));
        })
        .create()
}

#[tokio::test]
async fn an_address_with_a_query_is_the_same_picture() {
    let folder = folder("query");
    let app = app_in(folder.clone());
    for query in ["", "?v=1", "?v=2"] {
        let url = format!("/a.png{query}").replace('?', "%3F");
        app.get(format!("/_image?url={url}&w=16")).await.assert_ok();
    }
    let kept = std::fs::read_dir(folder.join("storage/framework/cache/images")).unwrap();
    assert_eq!(kept.count(), 1);

    let first = app.get("/_image?url=/a.png&w=16").await;
    let tag = first.header("etag").unwrap().to_owned();
    let again = app.get("/_image?url=/a.png&w=16");
    again.header("If-None-Match", &tag).await.assert_status(304);
    std::fs::remove_dir_all(folder).unwrap();
}

/// The address of an avatar may come from a visitor.
#[tokio::test]
async fn a_picture_of_markup_has_nothing_outside_public() {
    let folder = folder("outside");
    std::fs::create_dir_all(folder.join("private")).unwrap();
    std::fs::write(folder.join("private/id.png"), png(8)).unwrap();
    let app = app_in(folder.clone());
    app.scope(async || {
        for src in [
            "x../private/id.png",
            "/../private/id.png",
            "../private/id.png",
            "x%2e%2e/private/id.png",
            "",
            "/",
        ] {
            let picture = el("img", vec![("src", src)], ());
            let error = ImageResponse::new(picture).png().await.unwrap_err();
            assert!(
                error.to_string().contains("`public` folder"),
                "{src}: {error}"
            );
        }
    })
    .await;
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
async fn a_picture_of_markup_has_none_of_the_servers_own_network() {
    let app = app_in(folder("network"));
    let error = app
        .scope(async || {
            let picture = el("img", vec![("src", "http://127.0.0.1:9/a.png")], ());
            ImageResponse::new(picture).png().await.unwrap_err()
        })
        .await;
    assert!(
        error.to_string().contains("not on a public address"),
        "{error}"
    );
}
