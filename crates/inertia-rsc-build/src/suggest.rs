//! Finds what a misspelled tag probably meant.

use crate::manifest::Manifest;
use crate::parse::Piece;

/// `Suspense`, `Link` or the client component whose name is almost `name`, unless the file's own Rust
/// code has a word `name`: then it is a function defined or imported there.
pub fn tag<'a>(name: &str, file: &[Piece], clients: &'a Manifest) -> Option<&'a str> {
    let (known, _) = clients
        .components
        .keys()
        .map(String::as_str)
        .chain(["Suspense", "Link"])
        .map(|known| (known, distance(name, known)))
        // Short names are often close to each other: `Map` and `Nav`.
        .filter(|(known, distance)| *distance <= if known.len() < 6 { 1 } else { 2 })
        .min_by_key(|(_, distance)| *distance)?;
    (!is_named(name, file)).then_some(known)
}

/// Does the file's own Rust code have a word `name`?
pub fn is_named(name: &str, file: &[Piece]) -> bool {
    file.iter().any(|piece| names(piece, name))
}

fn names(piece: &Piece, name: &str) -> bool {
    match piece {
        Piece::Rust { code, .. } => words(code).any(|word| word == name),
        Piece::Jsx(_) => false,
    }
}

/// The words of Rust code, without comments and strings.
fn words(code: &str) -> impl Iterator<Item = &str> {
    let mut rest = code;
    let parts = std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let skipped = [("//", "\n"), ("/*", "*/"), ("\"", "\"")]
            .into_iter()
            .filter_map(|(start, end)| Some((rest.find(start)?, start, end)))
            .min();
        let Some((at, start, end)) = skipped else {
            return Some(std::mem::take(&mut rest));
        };
        let (part, after) = (&rest[..at], &rest[at + start.len()..]);
        rest = after.find(end).map_or("", |to| &after[to + end.len()..]);
        Some(part)
    });
    parts.flat_map(|part| part.split(|c: char| !c.is_alphanumeric() && c != '_'))
}

/// How many letters were added, left out, replaced, or swapped with the next one.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows: Vec<Vec<usize>> = vec![(0..=b.len()).collect()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let replaced = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = replaced.min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}
