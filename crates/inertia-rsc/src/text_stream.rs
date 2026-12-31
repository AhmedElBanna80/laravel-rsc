//! Text that is shown while it is still being written.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use futures_util::stream::{Stream, StreamExt};
use tokio::sync::oneshot;
use tokio::time::{timeout_at, Instant};

use crate::rust_rsc::{failure, fragment, lazy, suspense, RenderError};
use crate::Node;

/// Texts that follow each other faster than this go together. React shows what has arrived every 300 ms, so less than this
/// would only make more pieces.
const PACE: Duration = Duration::from_millis(100);

/// React has one boundary inside the other for the texts of a group, and one more for each group. Without groups, a long
/// answer would be thousands deep.
const GROUP: usize = 50;

/// A text that is still being written, such as the answer of a language model. The page shows what is there and goes on:
///
/// ```ignore
/// async fn Answer(props: AnswerProps) -> Node {
///     let answer = laravel::ai::agent("You know about films.").prompt(props.question).stream();
///     <p className="answer">{text_stream(answer)}</p>
/// }
/// ```
///
/// It takes any stream of `Result<String, _>`, and with the feature `ai` what Laravel's AI streams. The nearest `<Suspense>` shows its fallback
/// until the first text is there. When the visitor leaves, the stream is dropped, and Laravel then stops the request to the
/// model.
///
/// An error reaches the nearest `ErrorBoundary`, which takes the place of the text from before it too.
#[track_caller]
pub fn text_stream<S, T, E>(texts: S) -> Node
where
    S: Stream<Item = Result<T, E>> + Send + 'static,
    T: StreamedText,
    E: fmt::Display + Send + 'static,
{
    let texts = texts.map(|text| text.map(T::part).map_err(|error| failure(&error)));
    lazy(group(Texts {
        parts: Box::pin(texts.fuse()),
        begun: false,
        failed: None,
        next: Instant::now(),
    }))
}

/// What the stream for [`text_stream`] can consist of: a `String`, or with the feature `ai` an event of
/// Laravel's AI.
pub trait StreamedText {
    #[doc(hidden)]
    fn part(self) -> Part;
}

#[doc(hidden)]
#[derive(Debug)]
pub enum Part {
    Text(String),
    /// What follows is a text of its own: a model writes one before it uses a tool, and one after.
    Another,
    Nothing,
}

impl StreamedText for String {
    fn part(self) -> Part {
        Part::Text(self)
    }
}

#[cfg(feature = "ai")]
impl<T> StreamedText for laravel::ai::Event<T> {
    fn part(self) -> Part {
        use laravel::ai::Event;
        match self {
            Event::TextDelta { delta, .. } => Part::Text(delta),
            Event::TextStart { .. } => Part::Another,
            _ => Part::Nothing,
        }
    }
}

struct Texts {
    parts: Pin<Box<dyn Stream<Item = Result<Part, RenderError>> + Send>>,
    /// Was there any text?
    begun: bool,
    /// It comes after the text from before it.
    failed: Option<RenderError>,
    /// When the next text may be shown.
    next: Instant,
}

impl Texts {
    /// What came since the last time. It waits for some text, or for the end.
    async fn piece(&mut self) -> Result<Option<String>, RenderError> {
        if let Some(failed) = self.failed.take() {
            return Err(failed);
        }
        let mut piece = String::new();
        while piece.trim_ascii().is_empty() {
            match self.parts.next().await {
                Some(part) => self.add(&mut piece, part?),
                None => return Ok(None),
            }
        }
        let until = self.next.max(Instant::now());
        while let Ok(Some(part)) = timeout_at(until, self.parts.next()).await {
            match part {
                Ok(part) => self.add(&mut piece, part),
                Err(failed) => {
                    self.failed = Some(failed);
                    break;
                }
            }
            // For a stream that never makes anyone wait. The page is sent once something in it waits.
            if Instant::now() > until + PACE {
                tokio::task::yield_now().await;
                break;
            }
        }
        self.next = Instant::now() + PACE;
        Ok(Some(piece))
    }

    fn add(&mut self, piece: &mut String, part: Part) {
        match part {
            Part::Text(text) => {
                self.begun |= !text.is_empty();
                piece.push_str(&text);
            }
            Part::Another if self.begun => piece.push_str("\n\n"),
            Part::Another | Part::Nothing => {}
        }
    }
}

/// Boxed, since each group contains the next one.
type Group = Pin<Box<dyn Future<Output = Result<Node, RenderError>> + Send>>;

/// `GROUP` texts, one inside the other, and beside them the next group.
fn group(mut texts: Texts) -> Group {
    Box::pin(async move {
        let Some(piece) = texts.piece().await? else {
            return Ok(Node::Empty);
        };
        let (send, rest) = oneshot::channel();
        let next = suspense(Node::Empty, async move {
            match rest.await {
                Ok(texts) => group(texts).await,
                Err(_) => Ok(Node::Empty), // That was all.
            }
        });
        Ok(fragment((piece, after(texts, 1, send), next)))
    })
}

fn after(mut texts: Texts, number: usize, send: oneshot::Sender<Texts>) -> Node {
    if number == GROUP {
        let _ = send.send(texts);
        return Node::Empty;
    }
    suspense(Node::Empty, async move {
        Ok::<_, RenderError>(match texts.piece().await? {
            Some(piece) => fragment((piece, after(texts, number + 1, send))),
            None => Node::Empty,
        })
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use futures_util::{stream, FutureExt};

    use super::*;
    use crate::rust_rsc::render;
    use crate::testing::show;

    fn said(texts: &[&str]) -> impl Stream<Item = Result<String, RenderError>> + Send + 'static {
        let texts: Vec<_> = texts.iter().map(|text| Ok((*text).to_owned())).collect();
        stream::iter(texts)
    }

    /// `count` words, `apart` from each other. It counts those that it was asked for.
    fn words(
        count: usize,
        apart: Duration,
        asked: Arc<AtomicUsize>,
    ) -> impl Stream<Item = laravel::Result<String>> + Send + 'static {
        stream::unfold(0, move |number| {
            let asked = asked.clone();
            async move {
                if number == count {
                    return None;
                }
                asked.fetch_add(1, Ordering::Relaxed);
                tokio::time::sleep(apart).await;
                Some((Ok(format!("w{number} ")), number + 1))
            }
        })
    }

    #[tokio::test(start_paused = true)]
    async fn all_of_a_long_text_arrives_in_order() {
        for count in [0, 1, 2, 49, 50, 51, 330] {
            let texts = words(count, PACE * 2, Arc::default());
            let shown = show(text_stream(texts)).await.unwrap();
            let expected: String = (0..count).map(|number| format!("w{number} ")).collect();
            assert_eq!(shown.text(), expected.trim_end(), "{count}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn each_text_is_sent_when_it_is_there_and_fast_ones_together() {
        let start = Instant::now();
        let mut rows = render(text_stream(words(100, PACE * 3, Arc::default())));
        let mut at = Vec::new();
        while let Some(row) = rows.next().await {
            if String::from_utf8_lossy(row.as_ref()).contains("w5 ") {
                at.push(start.elapsed());
            }
        }
        assert_eq!(at, [PACE * 18]);

        let rows = |apart| async move {
            let rows = render(text_stream(words(100, apart, Arc::default())));
            rows.collect::<Vec<_>>().await.len()
        };
        let (slow, fast) = (rows(PACE * 2).await, rows(PACE / 10).await);
        assert!(slow > 100 && fast < 20, "{slow} {fast}");
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_is_asked_for_after_the_reader_has_gone() {
        let asked = Arc::new(AtomicUsize::new(0));
        let mut rows = render(text_stream(words(100, PACE * 2, asked.clone())));
        for _ in 0..6 {
            rows.next().await;
        }
        drop(rows);
        let before = asked.load(Ordering::Relaxed);
        tokio::time::sleep(PACE * 50).await;
        assert!(before < 10);
        assert_eq!(asked.load(Ordering::Relaxed), before);
        assert_eq!(Arc::strong_count(&asked), 1, "the stream is dropped");
    }

    #[tokio::test]
    async fn an_error_comes_after_the_text_from_before_it() {
        let texts = said(&["Once ", "upon"]).chain(stream::iter([Err(RenderError::new("gone"))]));
        let rows: Vec<_> = render(text_stream(texts)).collect().await;
        let rows = String::from_utf8(rows.concat()).unwrap();
        assert!(rows.contains("Once upon"), "{rows}");
        assert!(rows.contains(":E{"), "{rows}");
        // A test sees the error.
        assert!(show(text_stream(stream::iter([Err::<String, _>(
            RenderError::new("gone")
        )])))
        .await
        .is_err());
    }

    #[tokio::test]
    async fn a_stream_that_never_waits_is_shown_too() {
        let texts = stream::repeat_with(|| Ok::<_, RenderError>("on ".to_owned()));
        let mut rows = render(text_stream(texts));
        // As `Rsc::render` does: what is ready belongs to the first piece.
        let first = std::iter::from_fn(|| rows.next().now_or_never());
        assert!(first.take(10).count() < 10, "the page is never sent");
        let row = rows.next().await.unwrap();
        assert!(String::from_utf8_lossy(row.as_ref()).contains("on on"));
    }

    #[cfg(feature = "ai")]
    #[tokio::test]
    async fn the_answer_of_a_model_without_the_rest_of_its_events() {
        use laravel::ai::Event;
        let delta = |delta: &str| Event::<String>::TextDelta {
            id: "1".into(),
            delta: delta.into(),
        };
        let start = || Event::TextStart { id: "1".into() };
        let events = [
            start(),
            delta("Let me look."),
            Event::TextEnd { id: "1".into() },
            Event::ReasoningDelta {
                id: "2".into(),
                delta: "Hm".into(),
            },
            start(),
            delta(""),
            delta("It is "),
            delta("Jaws."),
        ];
        let events = stream::iter(events.map(Ok::<_, laravel::Error>));
        let rows: Vec<_> = render(text_stream(events)).collect().await;
        let rows = String::from_utf8(rows.concat()).unwrap();
        assert!(rows.contains(r"Let me look.\n\nIt is Jaws."), "{rows}");
        assert!(!rows.contains("Hm"), "{rows}");
    }
}
