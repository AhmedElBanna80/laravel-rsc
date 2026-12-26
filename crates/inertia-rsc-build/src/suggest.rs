//! Finds what a misspelled tag probably meant.

use crate::manifest::Manifest;
use crate::parse::Piece;

/// `Suspense` or the client component whose name is almost `name`, unless the file's own Rust
/// code has a word `name`: then it is a function defined or imported there.
pub fn tag<'a>(name: &str, file: &[Piece], clients: &'a Manifest) -> Option<&'a str> {
    let (known, _) = clients
        .components
        .keys()
        .map(String::as_str)
        .chain(["Suspense"])
        .map(|known| (known, distance(name, known)))
        // Short names are often close to each other: `Map` and `Nav`.
        .filter(|(known, distance)| *distance <= if known.len() < 6 { 1 } else { 2 })
        .min_by_key(|(_, distance)| *distance)?;
    let named = file.iter().any(|piece| names(piece, name));
    (!named).then_some(known)
}

fn names(piece: &Piece, name: &str) -> bool {
    match piece {
        Piece::Rust { code, .. } => code
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == name),
        Piece::Jsx(_) => false,
    }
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
