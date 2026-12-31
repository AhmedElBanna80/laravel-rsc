//! Why has a page no HTML? Inertia keeps to itself whether a page wanted any, and only logs what went wrong. So for a page
//! that becomes a file its log is read too.
use std::fmt::{Debug, Write};
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

use tracing::field::{Field, Visit};
use tracing::instrument::WithSubscriber;
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::Interest;
use tracing::{dispatcher, Dispatch, Event, Metadata, Subscriber};
use tracing_core::span::Current;

/// The module of Inertia's gateway to Node. It logs nothing but failures.
const GATEWAY: &str = "inertia::ssr";

/// The result of `work`, and what Inertia said meanwhile about HTML that it did not get. Not what happens in a task that
/// `work` spawns: Inertia asks Node in the request itself.
pub(crate) async fn watch<T>(work: impl Future<Output = T>) -> (T, Option<String>) {
    let heard = Arc::new(Mutex::new(None));
    let listener = Listener {
        log: dispatcher::get_default(Clone::clone),
        heard: heard.clone(),
    };
    let result = work.with_subscriber(listener).await;
    let heard = heard.lock().unwrap_or_else(PoisonError::into_inner).take();
    (result, heard)
}

/// Gives everything on to the app's own log.
struct Listener {
    log: Dispatch,
    heard: Arc<Mutex<Option<String>>>,
}

fn is_of_gateway(metadata: &Metadata<'_>) -> bool {
    metadata.is_event() && metadata.target() == GATEWAY
}

impl Subscriber for Listener {
    fn register_callsite(&self, _: &'static Metadata<'static>) -> Interest {
        Interest::sometimes()
    }

    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.log.enabled(metadata) || is_of_gateway(metadata)
    }

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        if is_of_gateway(metadata) {
            let mut said = Said::default();
            event.record(&mut said);
            *self.heard.lock().unwrap_or_else(PoisonError::into_inner) = Some(said.reason());
            // The app's log may leave it out.
            if !self.log.enabled(metadata) {
                return;
            }
        }
        self.log.event(event);
    }

    fn new_span(&self, span: &Attributes<'_>) -> Id {
        self.log.new_span(span)
    }

    fn record(&self, span: &Id, values: &Record<'_>) {
        self.log.record(span, values);
    }

    fn record_follows_from(&self, span: &Id, follows: &Id) {
        self.log.record_follows_from(span, follows);
    }

    fn enter(&self, span: &Id) {
        self.log.enter(span);
    }

    fn exit(&self, span: &Id) {
        self.log.exit(span);
    }

    fn clone_span(&self, span: &Id) -> Id {
        self.log.clone_span(span)
    }

    fn try_close(&self, span: Id) -> bool {
        self.log.try_close(span)
    }

    fn current_span(&self) -> Current {
        self.log.current_span()
    }
}

#[derive(Default)]
struct Said {
    message: String,
    error: String,
}

impl Visit for Said {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let text = match field.name() {
            "message" => &mut self.message,
            "error" => &mut self.error,
            _ => return,
        };
        let _ = write!(text, "{value:?}");
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.record_debug(field, &format_args!("{value}"));
    }
}

impl Said {
    /// Node's own words, which are in JSON, or else those of Inertia.
    fn reason(self) -> String {
        let answer: Option<serde_json::Value> = serde_json::from_str(&self.error).ok();
        match answer.as_ref().and_then(|answer| answer["error"].as_str()) {
            Some(error) => error.to_owned(),
            None if self.error.is_empty() => self.message,
            None => format!("{} ({})", self.message, self.error),
        }
    }
}
