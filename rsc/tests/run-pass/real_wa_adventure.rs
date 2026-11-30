//@ milestone: M6
// WORKAROUND COPY of tests/ports/adventure.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P3 = G39, P7 = G38.
// Remove it when tests/ports/adventure.rs passes as written.
// adventure: a tiny text adventure driven by stdin. Rooms and exits in a
// HashMap, items that move between rooms and the inventory, a verb/noun
// parser with aliases, match guards and nested enums, a game state machine,
// closures stored in a generic struct (an output sink and a turn hook),
// and a score summary at the end.
use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Dir {
    North,
    South,
    East,
    West,
    Up,
    Down,
}

impl Dir {
    fn parse(s: &str) -> Option<Dir> {
        Some(match s {
            "n" | "north" => Dir::North,
            "s" | "south" => Dir::South,
            "e" | "east" => Dir::East,
            "w" | "west" => Dir::West,
            "u" | "up" => Dir::Up,
            "d" | "down" => Dir::Down,
            _ => return None,
        })
    }
}

impl fmt::Display for Dir {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = format!("{:?}", self).to_ascii_lowercase();
        f.write_str(&s)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Command {
    Go(Dir),
    Take(String),
    Drop(String),
    Use { item: String, on: Option<String> },
    Look,
    Inventory,
    Quit,
    Unknown(String),
}

fn parse(line: &str) -> Command {
    let words: Vec<String> = line
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| !matches!(w.as_str(), "the" | "a" | "an" | "to"))
        .collect();
    let w: Vec<&str> = words.iter().map(|s| s.as_str()).collect();
    match w.as_slice() {
        [] => Command::Unknown(String::new()),
        ["go" | "walk", d] | [d] if Dir::parse(d).is_some() => Command::Go(Dir::parse(d).unwrap()),
        ["take" | "get" | "grab", item] => Command::Take(item.to_string()),
        ["drop", item] => Command::Drop(item.to_string()),
        ["use", item] => Command::Use { item: item.to_string(), on: None },
        ["use", item, "on" | "with", target] => Command::Use { item: item.to_string(), on: Some(target.to_string()) },
        ["look" | "l"] => Command::Look,
        ["inventory" | "inv" | "i"] => Command::Inventory,
        ["quit" | "q"] => Command::Quit,
        _ => Command::Unknown(line.trim().to_string()),
    }
}

struct Room {
    name: &'static str,
    desc: &'static str,
    exits: HashMap<Dir, usize>,
    items: Vec<String>,
    dark: bool,
}

#[derive(Debug, PartialEq)]
enum State {
    Playing,
    Won,
    Quit,
}

struct Game<O: FnMut(String), H: FnMut(usize, &'static str)> {
    rooms: Vec<Room>,
    here: usize,
    inventory: Vec<String>,
    lamp_lit: bool,
    door_open: bool,
    state: State,
    turns: usize,
    out: O,
    on_turn: H,
}

impl<O: FnMut(String), H: FnMut(usize, &'static str)> Game<O, H> {
    fn say(&mut self, s: impl Into<String>) {
        (self.out)(s.into());
    }

    fn can_see(&self) -> bool {
        !self.rooms[self.here].dark || self.lamp_lit
    }

    fn look(&mut self) {
        if !self.can_see() {
            self.say("It is pitch dark. You might be eaten by something.");
            return;
        }
        let room = &self.rooms[self.here];
        let mut exits: Vec<Dir> = room.exits.keys().copied().collect();
        exits.sort();
        let exits: Vec<String> = exits.iter().map(|d| d.to_string()).collect();
        let mut text = format!("== {} ==\n{}\nExits: {}", room.name, room.desc, join(&exits, ", "));
        if !room.items.is_empty() {
            text += &format!("\nYou see: {}", join(&room.items, ", "));
        }
        self.say(text);
    }

    fn step(&mut self, cmd: Command) {
        self.turns += 1;
        let name = self.rooms[self.here].name;
        (self.on_turn)(self.turns, name);
        match cmd {
            Command::Go(d) => match self.rooms[self.here].exits.get(&d).copied() {
                Some(5) if !self.door_open => self.say("The vault door is locked."),
                Some(to) => {
                    self.here = to;
                    self.look();
                    if to == 5 {
                        self.state = State::Won;
                        self.say("You found the treasure vault!");
                    }
                }
                None => self.say(format!("You can't go {} from here.", d)),
            },
            Command::Take(item) if !self.can_see() => self.say(format!("You fumble for the {} in the dark.", item)),
            Command::Take(item) => {
                let items = &mut self.rooms[self.here].items;
                match items.iter().position(|i| *i == item) {
                    Some(p) => {
                        let it = items.remove(p);
                        self.say(format!("Taken: {}.", it));
                        self.inventory.push(it);
                    }
                    None => self.say(format!("There is no {} here.", item)),
                }
            }
            Command::Drop(item) => match self.inventory.iter().position(|i| *i == item) {
                Some(p) => {
                    let it = self.inventory.swap_remove(p);
                    self.rooms[self.here].items.push(it);
                    self.say("Dropped.");
                }
                None => self.say(format!("You don't have a {}.", item)),
            },
            Command::Use { item, on } => {
                let has = self.inventory.contains(&item);
                match (item.as_str(), on.as_ref().map(|s| s.as_str())) {
                    _ if !has => self.say(format!("You don't have a {}.", item)),
                    ("lamp", None) => {
                        self.lamp_lit = !self.lamp_lit;
                        let s = if self.lamp_lit { "The lamp glows." } else { "The lamp goes out." };
                        self.say(s);
                    }
                    ("key", Some("door")) if self.here == 4 => {
                        self.door_open = true;
                        self.say("The key turns. The vault door swings open.");
                    }
                    ("key", Some(t)) => self.say(format!("The key doesn't fit the {}.", t)),
                    (i, t) => self.say(format!("Nothing happens when you use the {}{}.", i, t.map(|t| format!(" on the {}", t)).unwrap_or_default())),
                }
            }
            Command::Look => self.look(),
            Command::Inventory if self.inventory.is_empty() => self.say("You are empty-handed."),
            Command::Inventory => {
                let mut inv = self.inventory.clone();
                inv.sort();
                self.say(format!("You carry: {}", join(&inv, ", ")));
            }
            Command::Quit => self.state = State::Quit,
            Command::Unknown(s) if s.is_empty() => self.turns -= 1,
            Command::Unknown(s) => self.say(format!("I don't understand {:?}.", s)),
        }
    }
}

fn world() -> Vec<Room> {
    let mut rooms = vec![
        Room { name: "Entrance", desc: "A draughty hall. Stairs lead down.", exits: HashMap::new(), items: vec!["lamp".into()], dark: false },
        Room { name: "Library", desc: "Shelves of mouldering books.", exits: HashMap::new(), items: vec!["book".into(), "candle".into()], dark: false },
        Room { name: "Cellar", desc: "Damp stone, and a smell of earth.", exits: HashMap::new(), items: vec!["key".into()], dark: true },
        Room { name: "Tunnel", desc: "A low tunnel running east.", exits: HashMap::new(), items: vec![], dark: true },
        Room { name: "Antechamber", desc: "A heavy vault door fills the east wall.", exits: HashMap::new(), items: vec![], dark: false },
        Room { name: "Vault", desc: "Gold glitters everywhere.", exits: HashMap::new(), items: vec!["crown".into()], dark: false },
    ];
    let links = [(0, Dir::East, 1), (0, Dir::Down, 2), (2, Dir::East, 3), (3, Dir::East, 4), (4, Dir::East, 5)];
    for &(a, d, b) in &links {
        let back = match d {
            Dir::North => Dir::South,
            Dir::South => Dir::North,
            Dir::East => Dir::West,
            Dir::West => Dir::East,
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
        };
        rooms[a].exits.insert(d, b);
        rooms[b].exits.insert(back, a);
    }
    rooms
}

fn main() {
    let mut transcript: Vec<String> = Vec::new();
    let mut visits: HashMap<&'static str, usize> = HashMap::new();
    let lines: Vec<String> = io::stdin().lock().lines().map(|l| l.unwrap()).collect();
    let (state, turns, inv) = {
        let mut game = Game {
            rooms: world(),
            here: 0,
            inventory: Vec::new(),
            lamp_lit: false,
            door_open: false,
            state: State::Playing,
            turns: 0,
            out: |s: String| transcript.push(s),
            on_turn: |_turn: usize, room: &'static str| *visits.entry(room).or_insert(0) += 1,
        };
        game.look();
        for line in &lines {
            if game.state != State::Playing {
                break;
            }
            let cmd = parse(line);
            game.say(format!("> {}", line));
            game.step(cmd);
        }
        (game.state, game.turns, game.inventory.len())
    };
    for t in &transcript {
        println!("{}", t);
    }
    let mut v: Vec<(&&str, &usize)> = visits.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!("--\n{:?} after {} turns carrying {} items; turns per room: {:?}", state, turns, inv, v);
    let sample = ["go north", "N", "take the lamp", "use key on the door", "use lamp", "xyzzy", "walk to west", "  "];
    for s in sample {
        println!("{:<20} => {:?}", format!("{:?}", s), parse(s));
    }
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
