# wordle

An information-theoretic Wordle solver in Rust, plus a [ratatui](https://github.com/ratatui/ratatui)
terminal UI for playing alongside it.

## Binaries

| Binary  | What it does |
| ------- | ------------ |
| `wordle` | Runs the Greedy solver across all 2309 answers in `answers.txt` and prints the average score. |
| `tui`    | Interactive TUI: you play Wordle, the solver shows you its top picks and your current uncertainty in bits. |

## Running

Build/run in release — the entropy loop is much faster with optimizations:

```sh
cargo run --bin tui --release       # play with the solver alongside
cargo run --bin wordle --release    # benchmark the solver
```

The TUI prints `Computing initial entropies...` on first launch — this is the
one-time scoring of the full dictionary for the opener. The result is cached in
a `OnceCell`, so `r` (reset) and subsequent runs are instant.

## TUI layout

```
┌ Wordle ──────────────────────────────────────────────────────────────────┐
│  Uncertainty          │       Board        │   Top picks (E[info])     │
│  H = 5.21 bits        │   T A R E S        │     word   E[bits]  p(ans)│
│  (from 13.66 bits)    │   _ _ _ _ _        │   ▶ CRANE   5.87     1.2% │
│  ▓▓▓▓░░░░░░  38%      │   ...              │     SLATE   5.66     0.8% │
│  Candidates: 247      │                    │     CRATE   5.61     0.9% │
│  Info gained: 8.45    │                    │     ...                   │
│  Guess 1/6            │                    │                           │
└─────────────────────────────── footer (keys) ─────────────────────────────┘
```

- **Left** – current uncertainty `H = -Σ pᵢ log₂ pᵢ` over the remaining
  answer distribution, plus a remaining-fraction gauge and an info-gained
  counter.
- **Center** – the 6×5 board. Color coded: green = correct, yellow =
  misplaced, gray = wrong.
- **Right** – top 10 guesses ranked by `E[info] + p(answer)`. The first column
  is the expected bits the solver would learn if it guessed that word; the
  second is how likely the word is to be the answer (weighted by corpus
  frequency).

### Keys

| Key            | Action |
| -------------- | ------ |
| `a`–`z`        | type a letter |
| `Backspace`    | delete a letter |
| `Enter`        | submit a guess (must be in `dictionary_sigmoid.txt`) |
| `Tab`          | reveal / hide the answer |
| `r`            | new game *(only when the current one is finished)* |
| `q` / `Esc`    | quit |

Invalid guesses are rejected and the input is cleared.

## How the solver works

`Greedy` (`src/algorithms/greedy.rs`) ranks each candidate word by:

```
score(w) = H(pattern | w) + p(w is the answer)
```

For every word `w` in the remaining set, it bins all remaining answers by the
color pattern they would produce against `w` (one of `3^5 = 243` patterns),
then computes the Shannon entropy of that distribution. The entropy is the
expected number of bits the guess would reveal; the `p(w)` term is a tie
breaker that prefers guesses that could themselves be the answer.

After each turn `refine()` filters the remaining set down to words that are
consistent with the latest color pattern, using an incremental
`Cow<'static, Vec<...>>` so the first filter clones from a shared dictionary
and subsequent filters mutate in place.

## Files

```
src/
  lib.rs               core: Wordle game, Correctness, Guess, is_valid_guess
  main.rs              benchmark binary
  bin/tui.rs           ratatui interactive UI
  algorithms/
    mod.rs
    greedy.rs          entropy-based solver
answers.txt            2309 official Wordle answers
dictionary_sigmoid.txt valid-guess dictionary with frequency weights
```
