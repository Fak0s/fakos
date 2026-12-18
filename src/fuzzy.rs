use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};

#[derive(Clone, Debug)]
pub struct FuzzyHit {
    pub index: usize,
    pub score: u32,
    pub indices: Vec<u32>,
}

#[derive(Debug)]
pub struct FuzzyFinder {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Default for FuzzyFinder {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzyFinder {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::default(),
            buf: Vec::new(),
        }
    }

    pub fn rank(&mut self, query: &str, items: &[String]) -> Vec<FuzzyHit> {
        if query.is_empty() {
            return (0..items.len())
                .map(|index| FuzzyHit {
                    index,
                    score: 0,
                    indices: Vec::new(),
                })
                .collect();
        }
        let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
        let mut hits = Vec::new();
        for (index, item) in items.iter().enumerate() {
            self.buf.clear();
            let haystack = Utf32Str::new(item, &mut self.buf);
            let mut indices = Vec::new();
            if let Some(score) = pattern.indices(haystack, &mut self.matcher, &mut indices) {
                indices.sort_unstable();
                indices.dedup();
                hits.push(FuzzyHit {
                    index,
                    score,
                    indices,
                });
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
        hits
    }
}
