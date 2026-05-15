use crate::{Correctness, DICTIONARY, Guess, Guesser, Word};
use once_cell::sync::OnceCell;
use std::borrow::Cow;

static INITIAL: OnceCell<Vec<(&'static Word, usize)>> = OnceCell::new();

pub struct Naive {
    remaining: Cow<'static, Vec<(&'static Word, usize)>>,
}

impl Naive {
    pub fn new() -> Self {
        Naive {
            remaining: Cow::Borrowed(INITIAL.get_or_init(|| {
                Vec::from_iter(DICTIONARY.lines().map(|line| {
                    let (word, count) = line.split_once(' ').expect("no space");
                    let count: usize = count.parse().expect("count is not num");
                    let byt = word.as_bytes().try_into().expect("more than 5 words");
                    (byt, count)
                }))
            })),
        }
    }
}

struct Candidate {
    word: &'static Word,
    score: f64,
}

impl Guesser for Naive {
    fn guess(&mut self, history: &[Guess]) -> Word {
        if history.is_empty() {
            return *b"tares";
        }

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

        let remaining_count: usize = self.remaining.iter().map(|&(_, c)| c).sum();

        let mut best: Option<Candidate> = None;
        for &(word, _) in &*self.remaining {
            let mut sum = 0.0;
            for pattern in Correctness::patterns() {
                let mut in_pattern_total = 0;

                for (candidate, count) in &*self.remaining {
                    let g = Guess {
                        word: Cow::Borrowed(word),
                        mask: pattern,
                    };

                    if g.matches(candidate) {
                        in_pattern_total += count;
                    }
                }

                if in_pattern_total == 0 {
                    continue;
                }

                let p_of_pattern = in_pattern_total as f64 / remaining_count as f64;
                sum += p_of_pattern * p_of_pattern.log2();
            }

            let score = -sum;
            if let Some(ref c) = best {
                if score > c.score {
                    best = Some(Candidate { word, score })
                }
            } else {
                best = Some(Candidate { word, score });
            }
        }
        *best.unwrap().word
    }
}
