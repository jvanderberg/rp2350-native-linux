//@ milestone: M6
//@ expect: accept
// The borrow-heavy core of P's adventure port (rsc6/ports
// tests/ports/adventure.rs): a generic struct holding two closures that
// mutably capture locals used again after the struct's block, calls of a
// closure field through `&mut self` (`(self.out)(..)`), an
// `entry().or_insert` inside a stored closure, a `&mut` into
// `self.rooms[i].items` held across a method call on `self`, and match
// guards that call `&self` methods. (The struct's bounds sit on the impl;
// the parser is replaced by constructed commands.)

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Dir { North, South, East, West }

#[derive(Debug, Clone, PartialEq)]
enum Command { Go(Dir), Take(String), Drop(String), Look, Unknown(String) }

struct Room {
    name: &'static str,
    exits: HashMap<Dir, usize>,
    items: Vec<String>,
    dark: bool,
}

struct Game<O, H> {
    rooms: Vec<Room>,
    here: usize,
    inventory: Vec<String>,
    lamp_lit: bool,
    turns: usize,
    out: O,
    on_turn: H,
}

impl<O: FnMut(String), H: FnMut(usize, &'static str)> Game<O, H> {
    fn say(&mut self, s: String) {
        (self.out)(s);
    }

    fn can_see(&self) -> bool {
        !self.rooms[self.here].dark || self.lamp_lit
    }

    fn look(&mut self) {
        if !self.can_see() {
            self.say(String::from("dark"));
            return;
        }
        let room = &self.rooms[self.here];
        let mut text = format!("== {} ==", room.name);
        for i in &room.items {
            text.push(' ');
            text.push_str(i);
        }
        self.say(text);
    }

    fn step(&mut self, cmd: Command) {
        self.turns += 1;
        let name = self.rooms[self.here].name;
        (self.on_turn)(self.turns, name);
        match cmd {
            Command::Go(d) => match self.rooms[self.here].exits.get(&d).copied() {
                Some(to) => {
                    self.here = to;
                    self.look();
                }
                None => self.say(format!("You can't go {:?}.", d)),
            },
            Command::Take(item) if !self.can_see() => self.say(format!("You fumble for the {}.", item)),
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
                    self.say(String::from("Dropped."));
                }
                None => self.say(format!("You don't have a {}.", item)),
            },
            Command::Look => self.look(),
            Command::Unknown(s) if s.is_empty() => self.turns -= 1,
            Command::Unknown(s) => self.say(format!("I don't understand {:?}.", s)),
        }
    }
}

fn world() -> Vec<Room> {
    let mut rooms = vec![
        Room { name: "Entrance", exits: HashMap::new(), items: vec![String::from("lamp")], dark: false },
        Room { name: "Library", exits: HashMap::new(), items: vec![String::from("book")], dark: false },
        Room { name: "Cellar", exits: HashMap::new(), items: vec![String::from("key")], dark: true },
    ];
    let links = [(0, Dir::East, 1), (0, Dir::South, 2)];
    for &(a, d, b) in &links {
        let back = match d {
            Dir::North => Dir::South,
            Dir::South => Dir::North,
            Dir::East => Dir::West,
            Dir::West => Dir::East,
        };
        rooms[a].exits.insert(d, b);
        rooms[b].exits.insert(back, a);
    }
    rooms
}

fn main() {
    let mut transcript: Vec<String> = Vec::new();
    let mut visits: HashMap<&'static str, usize> = HashMap::new();
    let script = vec![
        Command::Take(String::from("lamp")),
        Command::Go(Dir::East),
        Command::Take(String::from("book")),
        Command::Drop(String::from("lamp")),
        Command::Go(Dir::West),
        Command::Go(Dir::South),
        Command::Take(String::from("key")),
        Command::Unknown(String::new()),
        Command::Unknown(String::from("xyzzy")),
        Command::Look,
    ];
    let (turns, inv) = {
        let mut game = Game {
            rooms: world(),
            here: 0,
            inventory: Vec::new(),
            lamp_lit: false,
            turns: 0,
            out: |s: String| transcript.push(s),
            on_turn: |_turn: usize, room: &'static str| *visits.entry(room).or_insert(0) += 1,
        };
        game.look();
        for cmd in script {
            game.say(format!("> {:?}", cmd));
            game.step(cmd);
        }
        (game.turns, game.inventory.len())
    };
    for t in &transcript {
        println!("{}", t);
    }
    let mut v: Vec<(&&str, &usize)> = visits.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1));
    println!("{} turns, {} items, {:?}", turns, inv, v.len());
}
