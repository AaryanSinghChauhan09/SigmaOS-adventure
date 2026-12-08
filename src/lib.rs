//! SigmaOS-adventure — text-adventure world model.
//!
//! Parses a simple adventure script format:
//!   [room] Name / desc / exits: north=forest ...
//!   [item] Name / desc / in: room / takeable
//!   [start] room-id
//! Command interpreter: look/go/take/drop/inventory.

use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub exits: BTreeMap<String, String>, // direction -> room id
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub location: String, // room id or "inventory:<player>"
    pub takeable: bool,
}

#[derive(Debug, Clone)]
pub struct World {
    pub rooms: BTreeMap<String, Room>,
    pub items: BTreeMap<String, Item>,
    pub player_room: String,
    pub inventory: Vec<String>,
}

/// Parse adventure script text.
pub fn parse(text: &str) -> World {
    let mut rooms = BTreeMap::new();
    let mut items = BTreeMap::new();
    let mut start = String::new();
    let mut section = String::new();
    let mut cur_id = String::new();
    for raw in text.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') {
            let Some(close) = l.find(']') else { continue };
            let inner = &l[1..close];
            let rest = l[close + 1..].trim();
            section = inner.trim().to_string();
            cur_id = rest.to_string();
            match section.as_str() {
                "room" => {
                    rooms.insert(
                        cur_id.clone(),
                        Room {
                            id: cur_id.clone(),
                            name: String::new(),
                            desc: String::new(),
                            exits: BTreeMap::new(),
                        },
                    );
                }
                "item" => {
                    items.insert(
                        cur_id.clone(),
                        Item {
                            id: cur_id.clone(),
                            name: String::new(),
                            desc: String::new(),
                            location: String::new(),
                            takeable: false,
                        },
                    );
                }
                "start" => {
                    start = cur_id.clone();
                }
                _ => {}
            }
            continue;
        }
        let Some((k, v)) = l.split_once(':').or_else(|| l.split_once('=')) else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match section.as_str() {
            "room" => {
                if let Some(r) = rooms.get_mut(&cur_id) {
                    match k {
                        "name" | "Name" => r.name = v.to_string(),
                        "desc" | "description" => r.desc = v.to_string(),
                        "exits" => {
                            for pair in v.split(',') {
                                if let Some((d, t)) = pair.split_once('=') {
                                    r.exits.insert(d.trim().to_string(), t.trim().to_string());
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            "item" => {
                if let Some(it) = items.get_mut(&cur_id) {
                    match k {
                        "name" | "Name" => it.name = v.to_string(),
                        "desc" | "description" => it.desc = v.to_string(),
                        "in" | "location" => it.location = v.to_string(),
                        "takeable" => it.takeable = v == "true" || v == "yes",
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if start.is_empty() {
        start = rooms.keys().next().cloned().unwrap_or_default();
    }
    World {
        rooms,
        items,
        player_room: start,
        inventory: Vec::new(),
    }
}

impl World {
    pub fn look(&self) -> String {
        let Some(r) = self.rooms.get(&self.player_room) else {
            return "You are nowhere.".into();
        };
        let mut s = format!("{} — {}\n{}", r.name, r.id, r.desc);
        let here: Vec<&Item> = self
            .items
            .values()
            .filter(|i| i.location == self.player_room)
            .collect();
        if !here.is_empty() {
            s.push_str("\nYou see:");
            for i in here {
                s.push_str(&format!("\n  {} ({})", i.name, i.id));
            }
        }
        if !r.exits.is_empty() {
            s.push_str("\nExits:");
            for (d, t) in &r.exits {
                s.push_str(&format!(
                    " {d}→{}",
                    self.rooms.get(t).map(|r| r.name.as_str()).unwrap_or(t)
                ));
            }
        }
        s
    }

    fn go_dir(&mut self, dir: &str) -> String {
        let Some(r) = self.rooms.get(&self.player_room) else {
            return "lost".into();
        };
        match r.exits.get(dir) {
            Some(t) => {
                self.player_room = t.clone();
                self.look()
            }
            None => format!("No exit '{dir}'."),
        }
    }

    /// Execute a command; returns response text.
    pub fn cmd(&mut self, input: &str) -> String {
        let mut it = input.split_whitespace();
        let verb = it.next().unwrap_or("").to_lowercase();
        let arg = it.next().unwrap_or("");
        match verb.as_str() {
            "look" | "l" => self.look(),
            "go" | "move" => self.go_dir(arg),
            _ if is_dir(&verb) => self.go_dir(&verb),
            "take" | "get" | "grab" => {
                let id = resolve(arg, &self.items);
                let Some(iid) = id else {
                    return format!("No such thing '{arg}'.");
                };
                let Some(item) = self.items.get_mut(&iid) else {
                    return "gone".into();
                };
                if item.location != self.player_room {
                    return format!("{} is not here.", item.name);
                }
                if !item.takeable {
                    return format!("{} is fixed in place.", item.name);
                }
                item.location = format!("inventory:{}", self.player_room);
                self.inventory.push(iid.clone());
                format!("Taken: {}.", self.items[&iid].name)
            }
            "drop" => {
                let Some(iid) = resolve(arg, &self.items) else {
                    return format!("No such thing '{arg}'.");
                };
                if !self.inventory.contains(&iid) {
                    return "Not carrying that.".into();
                }
                self.inventory.retain(|x| x != &iid);
                self.items.get_mut(&iid).unwrap().location = self.player_room.clone();
                format!("Dropped: {}.", self.items[&iid].name)
            }
            "inventory" | "i" => {
                if self.inventory.is_empty() {
                    "You carry nothing.".into()
                } else {
                    let names: Vec<String> = self
                        .inventory
                        .iter()
                        .filter_map(|id| self.items.get(id).map(|i| i.name.clone()))
                        .collect();
                    format!("You carry: {}.", names.join(", "))
                }
            }
            "help" | "?" => {
                "Commands: look, go <dir>|<dir>, take <item>, drop <item>, inventory, quit".into()
            }
            "quit" | "exit" => "Goodbye.".into(),
            _ => format!("Unknown command '{verb}'. Try 'help'."),
        }
    }
}

fn is_dir(s: &str) -> bool {
    matches!(
        s,
        "north" | "south" | "east" | "west" | "up" | "down" | "n" | "s" | "e" | "w"
    )
}

/// Resolve an item arg (id or name substring, case-insensitive).
fn resolve(arg: &str, items: &BTreeMap<String, Item>) -> Option<String> {
    let a = arg.to_lowercase();
    items
        .iter()
        .find(|(id, i)| id.to_lowercase() == a || i.name.to_lowercase() == a)
        .map(|(id, _)| id.clone())
        .or_else(|| {
            items
                .iter()
                .find(|(_, i)| i.name.to_lowercase().contains(&a))
                .map(|(id, _)| id.clone())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "
[start] hall
[room] hall
name: Entrance Hall
desc: A dusty hall.
exits: north=library, east=cave
[room] library
name: Library
desc: Books everywhere.
exits: south=hall
[room] cave
name: Cave
desc: Dark.
exits: west=hall
[item] lamp
name: Brass Lamp
desc: Still works.
in: hall
takeable: yes
";

    #[test]
    fn parses_world() {
        let w = parse(SCRIPT);
        assert_eq!(w.rooms.len(), 3);
        assert_eq!(w.player_room, "hall");
        assert_eq!(w.rooms["hall"].exits["north"], "library");
        assert!(w.items["lamp"].takeable);
    }

    #[test]
    fn moves_and_takes() {
        let mut w = parse(SCRIPT);
        let out = w.cmd("take lamp");
        assert!(out.contains("Taken"));
        assert_eq!(w.cmd("go north"), w.look());
        assert!(w.cmd("take lamp").contains("not here"));
        assert!(w.cmd("go south").contains("Entrance Hall"));
    }

    #[test]
    fn bad_moves() {
        let mut w = parse(SCRIPT);
        assert!(w.cmd("go up").contains("No exit"));
        assert!(w.cmd("fly").contains("Unknown"));
    }
}
