use std::{borrow::Cow, collections::HashSet};
use itertools::iproduct;
use once_cell::sync::OnceCell;

pub mod algorithms;

pub(crate) const DICTIONARY: &str = include_str!("../dictionary_sigmoid.txt");

pub type Word = [u8; 5];

static DICT_SET: OnceCell<HashSet<&'static Word>> = OnceCell::new();

pub fn is_valid_guess(word: &Word) -> bool {
    DICT_SET
        .get_or_init(|| {
            HashSet::from_iter(DICTIONARY.lines().map(|line| {
                line.split_once(' ')
                    .expect("no space")
                    .0
                    .as_bytes()
                    .try_into()
                    .expect("more than 5 chars")
            }))
        })
        .contains(word)
}

pub struct Wordle {
    _dictionary: HashSet<&'static Word>,
}

impl Wordle {
    pub fn new() -> Self {
        Self {
            _dictionary: HashSet::from_iter(DICTIONARY.lines().map(|line| {
                line.split_once(" ")
                    .expect("no space")
                    .0
                    .as_bytes()
                    .try_into()
                    .expect("more than 5 chars")
            })),
        }
    }

    pub fn play<G: Guesser>(&self, answer: &'static Word, mut guesser: G) -> Option<usize> {
        let mut history = Vec::new();
        for i in 1..=32 {
            let guess = guesser.guess(&history[..]);
            if guess == *answer {
                return Some(i);
            }
            let correctness = Correctness::compute(answer, &guess);
            history.push(Guess {
                word: Cow::Owned(guess),
                mask: correctness,
            });
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Copy, Hash)]
pub enum Correctness {
    //Green
    Correct,
    //Yellow
    Misplaced,
    //Gray
    Wrong,
}

impl Correctness {
    pub fn compute(answer: &Word, guess: &Word) -> [Self; 5] {
        assert_eq!(answer.len(), 5);
        assert_eq!(guess.len(), 5);

        let mut c = [Correctness::Wrong; 5];
        let mut used = [false; 5];

        for i in 0..5 {
            if answer[i] == guess[i] {
                c[i] = Correctness::Correct;
                used[i] = true;
            }
        }

        for i in 0..5 {
            if c[i] == Correctness::Correct {
                continue;
            }
            for j in 0..5 {
                if !used[j] && answer[j] == guess[i] {
                    c[i] = Correctness::Misplaced;
                    used[j] = true;
                    break;
                }
            }
        }
        c
    }

    pub fn patterns() -> impl Iterator<Item = [Self; 5]> {
        iproduct!(
            [Self::Correct, Self::Misplaced, Self::Wrong],
            [Self::Correct, Self::Misplaced, Self::Wrong],
            [Self::Correct, Self::Misplaced, Self::Wrong],
            [Self::Correct, Self::Misplaced, Self::Wrong],
            [Self::Correct, Self::Misplaced, Self::Wrong]
        )
        .map(|(a, b, c, d, e)| [a, b, c, d, e])
    }
}

pub struct Guess<'a> {
    pub word: Cow<'a, Word>,
    pub mask: [Correctness; 5],
}

impl Guess<'_> {
    pub fn matches(&self, word: &Word) -> bool {
        Correctness::compute(word, &self.word) == self.mask
    }
}

pub trait Guesser {
    fn guess(&mut self, history: &[Guess]) -> Word;
}

impl Guesser for fn(history: &[Guess]) -> Word {
    fn guess(&mut self, history: &[Guess]) -> Word {
        (*self)(history)
    }
}

#[cfg(test)]
macro_rules! guesser {
    (|$history:ident| $impl:block) => {{
        struct G;
        impl $crate::Guesser for G {
            fn guess(&mut self, $history: &[Guess]) -> $crate::Word {
                $impl
            }
        }
        G
    }};
}

#[cfg(test)]
macro_rules! mask {
    (C) => {$crate::Correctness::Correct};
    (M) => {$crate::Correctness::Misplaced};
    (W) => {$crate::Correctness::Wrong};
    ($($c:tt)+) => {[
        $(mask!($c)),+
    ]}
}

#[cfg(test)]
mod tests {
    mod guess_matcher {
        use crate::Guess;

        macro_rules! check {
            ($word:literal + [$($mask:tt)+] allows $candidate:literal) => {
                assert!(Guess {
                    word: $crate::Cow::Borrowed($word),
                    mask: mask![$($mask)+],
                }
                .matches($candidate))
            };
            ($word:literal + [$($mask:tt)+] disallows $candidate:literal) => {
                assert!(!Guess {
                    word: $crate::Cow::Borrowed($word),
                    mask: mask![$($mask)+],
                }
                .matches($candidate))
            };
        }

        #[test]
        fn matches() {
            check!(b"abcde" + [C C C C C] allows b"abcde");
            check!(b"abcdf" + [C C C C C] disallows b"abcde");
            check!(b"baaaa" + [W C M W W] disallows b"aaccc");
        }
    }

    mod game {
        use crate::{Guess, Wordle};

        #[test]
        fn genius() {
            let w = Wordle::new();
            let guesser = guesser!(|_history| { *b"right" });
            assert_eq!(w.play(b"right", guesser), Some(1));
        }

        #[test]
        fn magnificant() {
            let w = Wordle::new();
            let guesser = guesser!(|history| {
                if history.len() == 1 {
                    return *b"right";
                }
                *b"wrong"
            });
            assert_eq!(w.play(b"right", guesser), Some(2));
        }

        #[test]
        fn impressive() {
            let w = Wordle::new();
            let guesser = guesser!(|history| {
                if history.len() == 2 {
                    return *b"right";
                }
                *b"wrong"
            });
            assert_eq!(w.play(b"right", guesser), Some(3));
        }

        #[test]
        fn splendid() {
            let w = Wordle::new();
            let guesser = guesser!(|history| {
                if history.len() == 3 {
                    return *b"right";
                }
                *b"wrong"
            });
            assert_eq!(w.play(b"right", guesser), Some(4));
        }

        #[test]
        fn great() {
            let w = Wordle::new();
            let guesser = guesser!(|history| {
                if history.len() == 4 {
                    return *b"right";
                }
                *b"wrong"
            });
            assert_eq!(w.play(b"right", guesser), Some(5));
        }

        #[test]
        fn phew() {
            let w = Wordle::new();
            let guesser = guesser!(|history| {
                if history.len() == 5 {
                    return *b"right";
                }
                *b"wrong"
            });
            assert_eq!(w.play(b"right", guesser), Some(6));
        }
    }

    mod compute {
        use crate::Correctness;

        #[test]
        fn all_yellow() {
            assert_eq!(Correctness::compute(b"bacde", b"bbdea"), mask![C W M M M]);
        }

        #[test]
        fn test2() {
            assert_eq!(Correctness::compute(b"baccc", b"aaddd"), mask![W C W W W]);
        }

        #[test]
        fn test3() {
            assert_eq!(Correctness::compute(b"abcde", b"aacde"), mask![C W C C C]);
        }
    }
}
