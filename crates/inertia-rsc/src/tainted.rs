use std::fmt;

/// A value that must not reach a browser, like Next.js's `taint`: a password, a key, a record
/// with private fields. It is no prop, no text and no data for the cache, so sending it is an
/// error of the compiler, also when it is a field of something else that is sent.
///
/// ```
/// use inertia_rsc::Tainted;
///
/// struct Customer {
///     name: String,
///     card: Tainted<String>,
/// }
/// let customer = Customer { name: "Ann".into(), card: Tainted::new("4242".into()) };
/// // On purpose, and easy to find in a review:
/// assert_eq!(customer.card.reveal().len(), 4);
/// assert_eq!(format!("{:?}", customer.card), "Tainted(..)");
/// ```
///
/// ```compile_fail,E0277
/// #[derive(serde::Serialize)]
/// struct Customer {
///     card: inertia_rsc::Tainted<String>,
/// }
/// ```
///
/// ```compile_fail,E0277
/// let card = inertia_rsc::Tainted::new("4242");
/// inertia_rsc::Props::new().with("card", card);
/// ```
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(transparent)]
pub struct Tainted<T>(T);

impl<T> Tainted<T> {
    /// From here on it stays on the server.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The value, for use on the server. What you make of it is not tainted.
    pub const fn reveal(&self) -> &T {
        &self.0
    }

    /// The value itself.
    pub fn into_revealed(self) -> T {
        self.0
    }
}

impl<T> From<T> for Tainted<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

/// Not in a log either.
impl<T> fmt::Debug for Tainted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tainted(..)")
    }
}
