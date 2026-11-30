//@ milestone: M6
// WORKAROUND COPY of tests/ports/aoc_cards.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P23 = G60, P35 = G72, ICE2 = G88.
// Remove it when tests/ports/aoc_cards.rs passes as written.
// aoc_cards: an Advent-of-Code-style "camel cards" puzzle. Parse lines
// ("32T3K 765") into structs, classify each hand by counting cards in a
// HashMap, sort by (kind, cards) through derived Ord on enums and tuples,
// and score. Part 2 makes J a joker that takes the best kind and ranks
// lowest. Ends with a sort_by_key/group summary.
use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind {
    HighCard,
    OnePair,
    TwoPair,
    Three,
    FullHouse,
    Four,
    Five,
}

#[derive(Debug, Clone)]
struct Hand {
    cards: [u8; 5],
    text: String,
    bid: u64,
}

fn card_value(c: char, jokers: bool) -> u8 {
    match c {
        'A' => 14,
        'K' => 13,
        'Q' => 12,
        'J' if jokers => 1,
        'J' => 11,
        'T' => 10,
        d => d.to_digit(10).expect("card") as u8,
    }
}

impl Hand {
    fn parse(line: &str) -> Option<Hand> {
        let (cards, bid) = line.split_once(' ')?;
        if cards.len() != 5 {
            return None;
        }
        let mut arr = [0u8; 5];
        for (slot, c) in arr.iter_mut().zip(cards.chars()) {
            *slot = card_value(c, false);
        }
        Some(Hand { cards: arr, text: cards.to_string(), bid: bid.trim().parse().ok()? })
    }

    fn kind(&self, jokers: bool) -> Kind {
        let mut counts: HashMap<u8, usize> = HashMap::new();
        let mut wild = 0;
        for &c in &self.cards {
            if jokers && c == 11 {
                wild += 1;
            } else {
                *counts.entry(c).or_insert(0) += 1;
            }
        }
        let mut sizes: Vec<usize> = counts.into_values().collect();
        sizes.sort_by(|a, b| b.cmp(a));
        if sizes.is_empty() {
            sizes.push(0);
        }
        sizes[0] += wild;
        match (sizes[0], sizes.get(1).copied().unwrap_or(0)) {
            (5, _) => Kind::Five,
            (4, _) => Kind::Four,
            (3, 2) => Kind::FullHouse,
            (3, _) => Kind::Three,
            (2, 2) => Kind::TwoPair,
            (2, _) => Kind::OnePair,
            _ => Kind::HighCard,
        }
    }

    fn key(&self, jokers: bool) -> (Kind, [u8; 5]) {
        let mut cards = self.cards;
        if jokers {
            for c in cards.iter_mut().filter(|c| **c == 11) {
                *c = 1;
            }
        }
        (self.kind(jokers), cards)
    }
}

fn winnings(hands: &[Hand], jokers: bool) -> (u64, Vec<String>) {
    let mut ranked: Vec<&Hand> = hands.iter().collect();
    ranked.sort_by(|a, b| a.key(jokers).cmp(&b.key(jokers)));
    let total = ranked.iter().enumerate().map(|(i, h)| (i as u64 + 1) * h.bid).sum();
    let order = ranked.iter().map(|h| format!("{}:{:?}", h.text, h.kind(jokers))).collect();
    (total, order)
}

fn main() {
    let mut hands = Vec::new();
    let mut bad = 0;
    for line in io::stdin().lock().lines().map(|l| l.unwrap()) {
        match Hand::parse(&line) {
            Some(h) => hands.push(h),
            None if line.trim().is_empty() => {}
            None => bad += 1,
        }
    }
    println!("{} hands, {} unparsable", hands.len(), bad);

    for (part, jokers) in [(1, false), (2, true)] {
        let (total, order) = winnings(&hands, jokers);
        println!("part {}: {}", part, total);
        let mut i = 0;
        while i < order.len() {
            let end = (i + 4).min(order.len());
            println!("  {}", join(&order[i..end], "  "));
            i = end;
        }
    }

    // How many hands of each kind, most common first, ties by kind.
    let mut by_kind: HashMap<Kind, Vec<&str>> = HashMap::new();
    for h in &hands {
        by_kind.entry(h.kind(true)).or_default().push(&h.text);
    }
    let mut groups: Vec<(Kind, Vec<&str>)> = by_kind.into_iter().collect();
    groups.sort_by(|a, b| match b.1.len().cmp(&a.1.len()) {
        Ordering::Equal => b.0.cmp(&a.0),
        other => other,
    });
    for (kind, mut texts) in groups {
        texts.sort();
        println!("{:<10} {} {:?}", format!("{:?}", kind), texts.len(), texts);
    }
    let best = hands.iter().max_by_key(|h| h.key(true)).unwrap();
    let worst = hands.iter().min_by_key(|h| h.key(false)).unwrap();
    println!("best with jokers {} ({:?}), worst without {} ({:?})", best.text, best.kind(true), worst.text, worst.kind(false));
    println!("Kind::Four > Kind::FullHouse: {}, max kind {:?}", Kind::Four > Kind::FullHouse, [Kind::TwoPair, Kind::Five, Kind::Three].iter().max());
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
