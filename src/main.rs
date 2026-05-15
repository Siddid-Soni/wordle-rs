use wordle::Wordle;
const GAMES: &str = include_str!("../answers.txt");

fn main() {
    let w = Wordle::new();
    for answer in GAMES.split_whitespace() {
        let guesser = wordle::algorithms::Naive::new();
        if let Some(score) = w.play(answer.as_bytes().try_into().expect("more than 5 words"), guesser) {
            println!("guess: {}, score: {}", answer, score);
        } else {
            println!("failed to guess");
        }
    }
}

