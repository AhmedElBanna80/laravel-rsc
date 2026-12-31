//! Lists that grow while the visitor scrolls.

use std::convert::Infallible;

use laravel::axum::extract::{FromRequestParts, OriginalUri};
use laravel::axum::http::request::Parts;

use crate::stored::{as_file, refuses};

/// In the address. The same name is in js/src/long-list.ts.
const NAME: &str = "rows";

/// How many rows of a long list the visitor has by now, from `?rows=40` in the address. It starts with `STEP`, and each
/// time adds as many. In a handler:
///
/// ```ignore
/// async fn feed(rsc: Rsc, list: LongList<20>) -> laravel::Result<Page> {
///     let posts = Post::query().latest(Post::created_at).simple_paginate(list.rows()).page(1).await?;
///     let more = list.more(posts.has_more_pages());
///     let content = rsc.render(pages::feed(&posts, more)).await?;
/// ```
///
/// And in the `.rsx` file, after the rows:
///
/// ```ignore
/// {more.map(|more| <Link href={more} whenVisible>Show more</Link>)}
/// ```
///
/// The page is asked for again with more rows, so all of them are as they are now, also after an action. There are at most
/// `MOST` rows, whatever the address says.
#[derive(Clone, Debug)]
pub struct LongList<const STEP: u64, const MOST: u64 = 1000> {
    rows: u64,
    path: String,
    query: String,
}

impl<const STEP: u64, const MOST: u64> LongList<STEP, MOST> {
    const RIGHT: () = assert!(
        STEP > 0 && MOST >= STEP,
        "LongList<STEP, MOST> needs 0 < STEP <= MOST"
    );

    fn new(path: &str, query: &str) -> Self {
        let () = Self::RIGHT;
        let mut asked = 0;
        let mut others = Vec::new();
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            match pair.split_once('=').unwrap_or((pair, "")) {
                (NAME, rows) => asked = rows.parse().unwrap_or(0),
                // Laravel's own pages. This list always starts at the first row.
                ("page" | "cursor", _) => {}
                _ => others.push(pair),
            }
        }
        // Whole steps: each other number would be one more address, and one more entry in a cache.
        let rows = asked.min(MOST).div_ceil(STEP).max(1) * STEP;
        LongList {
            rows: rows.min(MOST),
            path: path.to_owned(),
            query: others.join("&"),
        }
    }

    /// How many to read, for a `limit`, or for Laravel's `simple_paginate` with `.page(1)`: that one reads `?page=2` itself.
    pub fn rows(&self) -> u64 {
        self.rows
    }

    /// The address of this page with the next rows, when `there_are_more` and this is not yet the most.
    pub fn more(&self, there_are_more: bool) -> Option<String> {
        if !there_are_more || self.rows >= MOST {
            return None;
        }
        if as_file() {
            refuses(&format!(
                "the page {} cannot be a file, because a `LongList` in it asks this app for more rows",
                self.path
            ));
        }
        let rows = (self.rows + STEP).min(MOST);
        let and = if self.query.is_empty() { "" } else { "&" };
        Some(format!("{}?{}{and}{NAME}={rows}", self.path, self.query))
    }
}

impl<S: Send + Sync, const STEP: u64, const MOST: u64> FromRequestParts<S>
    for LongList<STEP, MOST>
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        // A group of routes with a prefix sees only the rest of the path.
        let uri = parts
            .extensions
            .get::<OriginalUri>()
            .map_or(&parts.uri, |uri| &uri.0);
        Ok(Self::new(uri.path(), uri.query().unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(query: &str) -> LongList<20, 50> {
        LongList::new("/feed", query)
    }

    #[test]
    fn it_grows_by_whole_steps_up_to_the_most() {
        let rows = |query| list(query).rows();
        assert_eq!(
            [rows(""), rows("rows=20"), rows("rows=21"), rows("rows=40")],
            [20, 20, 40, 40]
        );
        assert_eq!(
            [
                rows("rows=50"),
                rows("rows=99999999999"),
                rows("rows=0"),
                rows("rows=-1"),
                rows("rows")
            ],
            [50, 50, 20, 20, 20]
        );
        // More than a number can hold is no number.
        assert_eq!(rows("rows=99999999999999999999999999"), 20);
    }

    #[test]
    fn the_next_address_keeps_the_rest_of_the_query() {
        assert_eq!(list("").more(true).unwrap(), "/feed?rows=40");
        assert_eq!(
            list("q=a%20b&rows=20&page=3&tag").more(true).unwrap(),
            "/feed?q=a%20b&tag&rows=40"
        );
        assert_eq!(list("rows=40").more(true).unwrap(), "/feed?rows=50");
        assert_eq!(list("rows=50").more(true), None);
        assert_eq!(list("").more(false), None);
    }
}
