//! The GT2 game codes: one record in `GTL` mapping each car's content ID to the 5-character code GT2's engine
//! names it by. GT2 saves hold a garage car by this code, so a code is its car's for good: rows are never removed,
//! a removed car's row stays.

use crate::format::codec::Codec;

/// The characters a code is made of.
pub(crate) const CODE_CHARS: &str = "-0123456789abcdefghijklmnopqrstuvwxyz";
/// Every given code sorts after this one (the last of GT2's own).
pub const AFTER: &str = "x2wsr";

/// How a code was given.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Assigned {
    /// At import.
    Import = 0,
    /// Carried over from an older install.
    Migration = 1,
}

/// A race body (the car's second or later model) and its code.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct Body {
    /// The body's own code (`zz02r`).
    pub own: String,
    /// Its game code: the car's first four characters and a last letter of its own.
    pub game: String,
    /// The body's own record ID when it is a record of its own (GT1).
    pub record: Option<String>,
}

/// One car's codes.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct CarCodes {
    /// The car's content ID.
    pub id: String,
    /// Its game code (`None`: never offered to the game, no code held).
    pub game: Option<String>,
    /// The own code whose last letter the game code keeps (`zz01n`, `zz01r`, ...).
    pub own: String,
    /// How the code was given.
    pub assigned: Assigned,
    /// Its race bodies.
    pub bodies: Vec<Body>,
}

/// Every car's codes, sorted by content ID.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct Codes {
    /// The rows, sorted by content ID, one per ID.
    pub cars: Vec<CarCodes>,
}

/// A valid game code: five code characters, after GT2's own.
pub fn valid(c: &str) -> bool {
    c.len() == 5 && c.chars().all(|x| CODE_CHARS.contains(x)) && c > AFTER
}

/// A code as GT2's number: up to 5 [`CODE_CHARS`], 6 bits each, the first in the top bits, packed as written (no
/// padding: `ab` is `0x2CC`, not `ab---`). None: empty, longer than 5, or another character.
pub fn pack_code(code: &str) -> Option<u32> {
    if code.is_empty() || code.len() > 5 {
        return None;
    }
    code.bytes().try_fold(0u32, |c, b| {
        CODE_CHARS.bytes().position(|x| x == b).map(|p| (c << 6) | p as u32)
    })
}

/// [`pack_code`] of a code padded with `-` at the end to 5 characters (`ab` is `ab---`), as GT2 pads a short code.
pub fn pack_code_padded(code: &str) -> Option<u32> {
    if code.is_empty() || code.len() > 5 {
        return None;
    }
    pack_code(&format!("{code:-<5}"))
}

/// The 5 characters of a packed code, a group that is no code character as `?` (the top two bits are not read).
pub fn code_text(n: u32) -> String {
    (0..5)
        .rev()
        .map(|k| {
            CODE_CHARS
                .as_bytes()
                .get(((n >> (6 * k)) & 63) as usize)
                .map_or('?', |c| char::from(*c))
        })
        .collect()
}

/// The 5 characters of a packed code, or None when a group is no code character (the top two bits are not read).
pub fn code_chars(n: u32) -> Option<String> {
    (0..5)
        .rev()
        .map(|k| {
            CODE_CHARS
                .as_bytes()
                .get(((n >> (6 * k)) & 63) as usize)
                .map(|&c| char::from(c))
        })
        .collect()
}

/// GT2's course key: the hash of a course's stem (`h = rotl32(h, 6) + c` over its bytes; resident `80082F14`), as
/// a set-up holds it and as GT2 finds the course's `.crsinfo` row by.
pub fn course_key(stem: &str) -> u32 {
    stem.bytes()
        .fold(0u32, |h, c| h.rotate_left(6).wrapping_add(u32::from(c)))
}

impl Codes {
    /// The row of `id`.
    pub fn get(&self, id: &str) -> Option<&CarCodes> {
        self.cars
            .binary_search_by(|r| r.id.as_str().cmp(id))
            .ok()
            .map(|i| &self.cars[i])
    }

    /// Every problem, empty when none: rows sorted with one per ID; every game code valid and held once (cars
    /// and bodies together); a car's game code keeps its own code's last letter; a body's game code starts with
    /// its car's first four characters. (Not here: the player's disc's own codes, which the title's install code
    /// checks.)
    pub fn check(&self) -> Vec<String> {
        let mut bad = Vec::new();
        if !self.cars.windows(2).all(|w| w[0].id < w[1].id) {
            bad.push("rows not sorted by content ID, or an ID twice".to_string());
        }
        let mut owned: Vec<(&str, &str)> = Vec::new(); // (code, content ID)
        for r in &self.cars {
            let Some(g) = r.game.as_deref() else {
                continue;
            };
            owned.push((g, &r.id));
            if g.chars().last() != r.own.chars().last() {
                bad.push(format!("{}: code {g} does not keep {}'s last letter", r.id, r.own));
            }
            for b in &r.bodies {
                owned.push((&b.game, &r.id));
                if b.game.get(..4) != g.get(..4) {
                    bad.push(format!(
                        "{}: body code {} does not start with {}",
                        r.id,
                        b.game,
                        g.get(..4).unwrap_or(g)
                    ));
                }
            }
        }
        let mut held = std::collections::BTreeMap::<&str, &str>::new();
        for (code, who) in owned {
            if !valid(code) {
                bad.push(format!("{who}: code {code:?} not valid"));
            }
            if let Some(other) = held.insert(code, who) {
                bad.push(format!("{who}: code {code} also held by {other}"));
            }
        }
        bad
    }
}

#[cfg(test)]
mod tests;
