//! A search in all texts. They are small enough to look through for each question.
use crate::chapters::CHAPTERS;

pub struct Found {
    pub address: String,
    pub chapter: &'static str,
    pub heading: &'static str,
    /// The text around the first word, in three pieces: before it, the word, and after it.
    pub around: (String, String, String),
}

/// Sections with every word, those with a word in their heading first.
pub fn find(question: &str) -> Vec<Found> {
    let words: Vec<String> = question.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for chapter in CHAPTERS {
        for &(id, heading, text) in chapter.sections {
            let (in_heading, in_text) = (heading.to_lowercase(), text.to_lowercase());
            if !words
                .iter()
                .all(|word| in_heading.contains(word) || in_text.contains(word))
            {
                continue;
            }
            let anchor = if id.is_empty() {
                String::new()
            } else {
                format!("#{id}")
            };
            let hits = words
                .iter()
                .filter(|word| in_heading.contains(*word))
                .count();
            found.push((
                hits,
                Found {
                    address: format!("{}{anchor}", chapter.address()),
                    chapter: chapter.title,
                    heading,
                    around: around(text, &words),
                },
            ));
        }
    }
    found.sort_by_key(|(hits, _)| std::cmp::Reverse(*hits));
    found.into_iter().map(|(_, found)| found).take(30).collect()
}

fn around(text: &str, words: &[String]) -> (String, String, String) {
    let letters: Vec<char> = text.chars().collect();
    // Letter by letter: a small letter can have another length in bytes than its capital.
    let same = |at: usize, word: &str| {
        let mut own = letters[at..]
            .iter()
            .flat_map(|letter| letter.to_lowercase());
        word.chars().all(|letter| own.next() == Some(letter))
    };
    let first = (0..letters.len()).find_map(|at| {
        let word = words.iter().find(|word| same(at, word))?;
        Some((at, word.chars().count()))
    });
    let (at, length) = first.unwrap_or_default();
    // Whole words, with a sign where something is left out.
    let from = match at.saturating_sub(60) {
        0 => 0,
        from => (from..at).find(|&at| letters[at] == ' ').unwrap_or(at),
    };
    let to = match at + length + 120 {
        to if to >= letters.len() => letters.len(),
        to => (at + length..to)
            .rev()
            .find(|&at| letters[at] == ' ')
            .unwrap_or(to),
    };
    let piece = |from: usize, to: usize| letters[from..to].iter().collect::<String>();
    let before = if from > 0 { "…" } else { "" };
    let after = if to < letters.len() { "…" } else { "" };
    (
        format!("{before}{}", piece(from, at)),
        piece(at, at + length),
        format!("{}{after}", piece(at + length, to)),
    )
}
