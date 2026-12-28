//! Bound arguments of actions that the visitor can neither read nor change.
use std::cell::RefCell;

use serde::de::{DeserializeOwned, Error as _};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

/// An argument of an action that a component gives it, encrypted with the key of the app. As in
/// Next.js, where an action that is written in a component captures its variables:
///
/// ```ignore
/// pub fn Note(props: NoteProps) -> Node {
///     #[action]
///     async fn remove(cx: ActionContext, Sealed(id): Sealed<u32>) -> laravel::Result<()> {
///         Note::find_or_fail(id).await?.delete().await?;
///         update_tag("notes").await
///     }
///     <form action={remove.bind(Sealed(props.note.id))}><button>Remove</button></form>
/// }
/// ```
///
/// A plain bound argument is visible, and a caller can send another one. A sealed one comes
/// from a page that the server has made, for this very argument of this very action. That says
/// nothing about who sends it, or when: **still check what the visitor may do.**
///
/// It has other bytes each time, so an action with one is no use as an argument of a
/// [`use_cache`](crate::use_cache) function: write the form in that function, or pass it in as `children`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sealed<T>(pub T);

/// What the browser has of it.
impl<T> TS for Sealed<T> {
    type WithoutGenerics = String;
    type OptionInnerType = Self;

    fn name(cfg: &ts_rs::Config) -> String {
        String::name(cfg)
    }
    fn inline(cfg: &ts_rs::Config) -> String {
        String::inline(cfg)
    }
}

thread_local! {
    /// The action, and the number of the argument, that is being written or read.
    static PLACE: RefCell<Option<(String, usize)>> = const { RefCell::new(None) };
}

/// `work` writes or reads this argument.
pub(crate) fn in_place<T>(action: &str, argument: usize, work: impl FnOnce() -> T) -> T {
    /// Also when `work` panics.
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            PLACE.set(None);
        }
    }
    PLACE.set(Some((action.to_owned(), argument)));
    let _clear = Clear;
    work()
}

impl<T: Serialize> Serialize for Sealed<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let place = PLACE.with_borrow(Clone::clone);
        let place = place.ok_or_else(|| {
            S::Error::custom("`Sealed` is for an argument of an action: `remove.bind(Sealed(id))`")
        })?;
        let sealed = laravel::crypt::encrypt((place, &self.0)).map_err(S::Error::custom)?;
        serializer.serialize_str(&sealed)
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for Sealed<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The same words for each reason: a caller learns nothing from them.
        let refused = || D::Error::custom("this value was not made for it");
        let sealed = String::deserialize(deserializer)?;
        let (place, value) =
            laravel::crypt::decrypt::<((String, usize), T)>(&sealed).map_err(|_| refused())?;
        if PLACE.with_borrow(|now| now.as_ref() != Some(&place)) {
            return Err(refused());
        }
        Ok(Self(value))
    }
}
