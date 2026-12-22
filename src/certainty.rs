//! How sure the engine is of each word.
//!
//! It draws many readings of the whole message, likely ones more often, and
//! counts how many of them agree with the best reading on each word.

use crate::decode::{Engine, Run, Segment, Suggestion, Token};

const DRAWS: usize = 100;

/// A word or syllable in one or more of the readings of a run.
struct Node {
    token: Token,
    start: usize,
    /// ln of the total weight of the readings up to and including this.
    total: f32,
}

/// (first letter, last letter + 1, what it was read as)
type Path = Vec<(usize, usize, Token)>;

impl Engine {
    /// The best reading of `input` and, for each of its segments, the chance
    /// from 0 to 1 that it is right.
    pub fn check(&self, input: &str) -> Option<(Suggestion, Vec<f32>)> {
        let (readings, sure) = self.check_around(input, &[], 1);
        Some((readings.into_iter().next()?, sure))
    }

    /// The same as `suggest_around`, with the chance that each segment of the
    /// first reading is right.
    pub fn check_around(
        &self,
        input: &str,
        fixed: &[Segment],
        limit: usize,
    ) -> (Vec<Suggestion>, Vec<f32>) {
        let parts = self.parts(input, fixed);
        let mut sure = Vec::new();
        for (_, run) in &parts {
            let Some(run) = run else {
                sure.push(1.0);
                continue;
            };
            let path = best_path(run);
            let mut agree = vec![0usize; path.len()];
            for draw in self.draws(run) {
                for (word, n) in path.iter().zip(&mut agree) {
                    *n += usize::from(self.agree(run, &path, &draw, *word));
                }
            }
            sure.extend(agree.iter().map(|&n| n as f32 / DRAWS as f32));
        }
        (self.join(input, &parts, limit), sure)
    }

    fn draws(&self, run: &Run) -> Vec<Path> {
        let n = run.letters.len();
        let mut nodes: Vec<Vec<Node>> = Vec::with_capacity(n + 1);
        for hyps in &run.chart {
            let mut here: Vec<Node> = Vec::new();
            for h in hyps {
                if here
                    .iter()
                    .any(|x| (x.token, x.start) == (h.token, h.start))
                {
                    continue;
                }
                let before = match h.start {
                    0 => self.language_score(run.starts, h.token),
                    s => ln_sum(&self.weights(&nodes[s], h.token)),
                };
                here.push(Node {
                    token: h.token,
                    start: h.start,
                    total: before - h.cost,
                });
            }
            nodes.push(here);
        }
        let last: Vec<f32> = nodes[n]
            .iter()
            .map(|x| x.total + self.ending_score(x.token, run.ends))
            .collect();
        // A fixed seed, so that the same message always gets the same answer.
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut chance = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        (0..DRAWS)
            .map(|_| {
                let mut path = Path::new();
                let (mut end, mut pick) = (n, choose(&last, chance()));
                loop {
                    let node = &nodes[end][pick];
                    path.push((node.start, end, node.token));
                    if node.start == 0 {
                        break;
                    }
                    end = node.start;
                    pick = choose(&self.weights(&nodes[end], node.token), chance());
                }
                path.reverse();
                path
            })
            .collect()
    }

    /// ln weight of reaching `next` through each of `nodes`.
    fn weights(&self, nodes: &[Node], next: Token) -> Vec<f32> {
        nodes
            .iter()
            .map(|x| x.total + self.language_score(Some(x.token), next))
            .collect()
    }

    /// Whether two readings write the same thing for `word`. They may divide
    /// the letters differently, so this compares the shortest stretch around it
    /// that both begin and end together.
    fn agree(&self, run: &Run, a: &Path, b: &Path, word: (usize, usize, Token)) -> bool {
        let starts = |p: &Path, i: usize| p.iter().any(|x| x.0 == i);
        let ends = |p: &Path, i: usize| p.iter().any(|x| x.1 == i);
        let from = (0..=word.0).rev().find(|&i| starts(a, i) && starts(b, i));
        let to = (word.1..=run.letters.len()).find(|&i| ends(a, i) && ends(b, i));
        let (Some(from), Some(to)) = (from, to) else {
            return false;
        };
        let text = |p: &Path| -> String {
            p.iter()
                .filter(|x| x.0 >= from && x.1 <= to)
                .map(|x| self.text(x.2, &run.letters[x.0..x.1]))
                .collect()
        };
        text(a) == text(b)
    }
}

fn best_path(run: &Run) -> Path {
    let mut path = Path::new();
    let mut end = run.letters.len();
    let mut next = run.chart[end].first();
    while let Some(h) = next {
        path.push((h.start, end, h.token));
        next = h.prev.map(|(at, i)| &run.chart[at][i]);
        end = h.start;
    }
    path.reverse();
    path
}

fn ln_sum(weights: &[f32]) -> f32 {
    let most = weights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    most + weights.iter().map(|w| (w - most).exp()).sum::<f32>().ln()
}

/// Picks an index with a chance in proportion to exp(weight).
fn choose(weights: &[f32], chance: f32) -> usize {
    let total = ln_sum(weights);
    let mut left = chance;
    for (i, w) in weights.iter().enumerate() {
        left -= (w - total).exp();
        if left <= 0.0 {
            return i;
        }
    }
    weights.len() - 1
}
