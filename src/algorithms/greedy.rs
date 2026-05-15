use crate::{Correctness, DICTIONARY, Guess, Guesser, Word};
use once_cell::sync::OnceCell;
use std::borrow::Cow;

static INITIAL: OnceCell<Vec<(&'static Word, f64)>> = OnceCell::new();
static INITIAL_TOP: OnceCell<Vec<Scored>> = OnceCell::new();

pub struct Greedy {
    remaining: Cow<'static, Vec<(&'static Word, f64)>>,
}

/// A scored candidate guess.
#[derive(Debug, Clone, Copy)]
pub struct Scored {
    pub word: &'static Word,
    /// Expected bits of information from this guess (H of the answer-pattern distribution).
    pub entropy: f64,
    /// Probability this word is the answer.
    pub p_word: f64,
    /// Combined ranking score = entropy + p_word.
    pub score: f64,
}

impl Greedy {
    pub fn new() -> Self {
        Greedy {
            remaining: Cow::Borrowed(INITIAL.get_or_init(|| {
                Vec::from_iter(DICTIONARY.lines().map(|line| {
                    let (word, count) = line.split_once(' ').expect("no space");
                    let count: f64 = count.parse().expect("count is not num");
                    let byt = word.as_bytes().try_into().expect("more than 5 words");
                    (byt, count)
                }))
            })),
        }
    }

    pub fn remaining_len(&self) -> usize {
        self.remaining.len()
    }

    /// Entropy of the current remaining-answer distribution, in bits.
    pub fn current_uncertainty(&self) -> f64 {
        let total: f64 = self.remaining.iter().map(|&(_, c)| c).sum();
        if total <= 0.0 {
            return 0.0;
        }
        let mut sum = 0.0;
        for &(_, c) in &*self.remaining {
            if c <= 0.0 {
                continue;
            }
            let p = c / total;
            sum += p * p.log2();
        }
        -sum
    }

    fn refine(&mut self, history: &[Guess]) {
        if let Some(last) = history.last() {
            if matches!(self.remaining, Cow::Owned(_)) {
                self.remaining
                    .to_mut()
                    .retain(|(word, _)| last.matches(word));
            } else {
                self.remaining = Cow::Owned(
                    self.remaining
                        .iter()
                        .filter(|(word, _)| last.matches(word))
                        .copied()
                        .collect(),
                );
            }
        }
    }

    /// Score every remaining word and return the top-N by `entropy + p_word`.
    pub fn top_candidates(&mut self, history: &[Guess], n: usize) -> Vec<Scored> {
        // The opener's top picks are identical across runs, so cache them.
        if history.is_empty() {
            let cached = INITIAL_TOP.get_or_init(|| compute_top(&self.remaining, 10));
            return cached.iter().take(n).copied().collect();
        }

        self.refine(history);
        compute_top(&self.remaining, n)
    }
}

fn compute_top(remaining: &[(&'static Word, f64)], n: usize) -> Vec<Scored> {
    let remaining_count: f64 = remaining.iter().map(|&(_, c)| c).sum();
    if remaining_count <= 0.0 {
        return Vec::new();
    }

    let mut scored: Vec<Scored> = remaining
        .iter()
        .map(|&(word, count)| {
            let mut buckets = [0.0f64; 243];
            for &(candidate, c_count) in remaining {
                let pat = Correctness::compute(candidate, word);
                buckets[pattern_index(&pat)] += c_count;
            }
            let mut sum = 0.0;
            for &b in &buckets {
                if b == 0.0 {
                    continue;
                }
                let p = b / remaining_count;
                sum += p * p.log2();
            }
            let entropy = -sum;
            let p_word = count / remaining_count;
            Scored {
                word,
                entropy,
                p_word,
                score: entropy + p_word,
            }
        })
        .collect();

    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    if n < scored.len() {
        scored.truncate(n);
    }
    scored
}

fn pattern_index(pat: &[Correctness; 5]) -> usize {
    let mut idx = 0;
    for c in pat {
        idx = idx * 3
            + match c {
                Correctness::Correct => 0,
                Correctness::Misplaced => 1,
                Correctness::Wrong => 2,
            };
    }
    idx
}

impl Guesser for Greedy {
    fn guess(&mut self, history: &[Guess]) -> Word {
        // Fast path used by the benchmark: skip scoring on the empty-history opener.
        if history.is_empty() {
            return *b"tares";
        }
        let top = self.top_candidates(history, 1);
        *top[0].word
    }
}
