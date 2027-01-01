use std::collections::HashSet;

use laravel::testing::prelude::*;

use inertia_rsc::{testing, Heading};

use crate::chapters::CHAPTERS;
use crate::search::find;
use crate::site;

fn app() -> Application {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("SESSION_DRIVER", "memory"),
        ])
        .create()
}

#[laravel::test(app = app)]
async fn every_chapter_has_a_page(app: Application) {
    for (at, chapter) in CHAPTERS.iter().enumerate() {
        app.get(chapter.address()).await.assert_ok();
        let page = testing::show(site::chapter(at)).await.unwrap();
        assert_eq!(page.find("h1").text(), chapter.title);
        for Heading { id, text, .. } in chapter.headings {
            assert_eq!(page.find("article").find(&format!("#{id}")).text(), *text);
        }
    }
    app.get("/nothing").await.assert_not_found();
}

/// `check_links!` cannot do this: it reads addresses in the markup, and here they depend on `SITE_PATH`.
#[laravel::test(app = app)]
async fn links_lead_somewhere(app: Application) {
    let mut seen = HashSet::new();
    for at in 0..CHAPTERS.len() {
        let page = testing::show(site::chapter(at)).await.unwrap();
        for link in page.find_all("a").iter().chain(&page.find_all("Link")) {
            let address = link.prop("href").as_str().unwrap_or_default();
            let path = address.split('#').next().unwrap_or_default();
            if path.starts_with('/') && seen.insert(path.to_owned()) {
                app.get(path).await.assert_ok();
            }
        }
    }
    assert!(seen.len() >= CHAPTERS.len(), "{seen:?}");
}

#[test]
fn the_search_finds_sections() {
    let found = find("NEOVIM");
    assert!(
        found
            .iter()
            .any(|found| found.address.ends_with("#in-your-editor")),
        "in its text"
    );
    assert_eq!(found[0].around.1.to_lowercase(), "neovim");
    assert_eq!(
        find("work after the response")[0].heading,
        "Work after the response",
        "in its heading"
    );
    assert!(find("neovim zyxw").is_empty(), "every word");
    assert!(find("  ").is_empty());
}
