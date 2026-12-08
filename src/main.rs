use adventure::*;
use std::io::{self, BufRead};

fn main() {
    let mut w = World {
        rooms: Default::default(),
        items: Default::default(),
        player_room: String::new(),
        inventory: vec![],
    };
    // demo world if no script arg
    if let Some(path) = std::env::args().nth(1) {
        if let Ok(t) = std::fs::read_to_string(&path) {
            w = parse(&t);
        }
    } else {
        w = parse(include_str!("demo.ad"));
    }
    println!("{}", w.look());
    println!("(type 'help' for commands, 'quit' to exit)");
    for line in io::stdin().lock().lines() {
        let Ok(l) = line else { break };
        let out = w.cmd(l.trim());
        println!("{out}");
        if out == "Goodbye." {
            break;
        }
    }
}
