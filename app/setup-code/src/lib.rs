//! The share code: a setup as one short text for a chat, and back. "DLP", the number of the format, then letters and
//! digits only: no chat turns those into a link or bold text, and a double-click selects all of it.
//!
//! A pick stands in it as a hash of its name and a hash of its value, never as a place in a list, so a code keeps its
//! meaning when a pack adds, removes or moves mods and choices. Every pick is carried, also a recommended one, because
//! what is recommended changes. What belongs to the player or the PC is left out: [`OWN`], their own values and their
//! own mods.
//!
//! A row may stand on a number of the player's own, a place on its track. The row itself then says the nearest
//! named choice, and two more rows, `<id>.10` and `<id>.1`, say the place in digits. An app from before takes the
//! named choice and counts two things it does not have.
//!
//! The bits, from the front: a 1, the pack's version (3 x 6), the field of view x 100 (10, 0 = not in it), how many
//! mods (7), each mod (16 its name, 1 on or off), each row (16 its id, 8 its value) up to the check sum (20). Written
//! in base 58.
//!
//! NEVER change any of this, nor [`hash`], without a new number: there are codes in chats, and other versions of the
//! app read them. `tests/replay.rs` holds it to what the first versions, which were JavaScript, wrote and read.

mod big;

use big::Big;

const VERSION: u16 = 1;
const LETTERS: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
// No text, however odd, keeps the window waiting: the letters of one code, how much of a text is looked at, and how
// many beginnings and pieces are tried.
const LONGEST: usize = 700;
const LOOK: usize = 20000;
const TRIES: usize = 60;
/// Rows that belong to the player or the PC. The keybind is one of them: it takes the mouse wheel away from whatever
/// the player has on it.
const OWN: [&str; 3] = ["res", "cpu", "bind"];
/// The preset is its three rows, the field of view a number.
const APART: [&str; 2] = ["preset", "fov"];

/// What the share code has to know about a pack.
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    /// "6.6.1"
    pub version: String,
    /// Every row of the settings, in the window's order: also those that are never shared.
    pub rows: Vec<Row>,
    /// Every mod, in the window's order.
    pub mods: Vec<Mod>,
}

/// A setting with choices.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    /// What the player reads.
    pub name: String,
    /// The ids of the choices. A number is written the way JavaScript writes it: "4", "2.5", "-1".
    pub choices: Vec<String>,
    /// The row is only there with another row's choice (`only` in the page: the rows of Project Sol).
    pub only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mod {
    pub name: String,
    /// The mod is one of the rows (`asChoice` in the page), so it isn't shared as a switch.
    pub is_row: bool,
    /// The mod goes with the shape of the picture (`at` in the page), so it stays with the player's own resolution.
    pub by_shape: bool,
}

/// The picks of a player, whatever they are kept in.
pub trait Setup: Clone {
    /// The id of the row's pick, written as in [`Row::choices`].
    fn value(&self, row: &str) -> String;
    /// `value` is one of the row's choices, or what [`Setup::value`] said of this setup before.
    fn put(&mut self, row: &str, value: &str);
    /// Whether the row counts for anything with the other picks as they are.
    fn usable(&self, row: &str) -> bool;
    /// Whether a mod is on. One that isn't known is off.
    fn is_on(&self, name: &str) -> bool;
    fn switch(&mut self, name: &str, on: bool);
    fn fov(&self) -> f64;
    fn set_fov(&mut self, fov: f64);
    /// The place on the row's track, 0 to 99, while the row stands on a number of the player's own.
    /// [`Setup::value`] then says the nearest named choice.
    fn place(&self, _row: &str) -> Option<usize> {
        None
    }
    /// Puts the row on a place of its track. False where the row has no track or the place is not on it.
    fn put_place(&mut self, _row: &str, _place: usize) -> bool {
        false
    }
}

/// What a code says, by hashes. In the order they stand in it; a hash that comes twice counts once, with the last word.
#[derive(Debug, Clone, PartialEq)]
pub struct Code {
    pub pack: [u8; 3],
    /// 0 = not in it
    pub fov: f64,
    pub mods: Vec<(u16, bool)>,
    pub rows: Vec<(u16, u8)>,
}

/// Why a text has no setup for this app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Nothing in it looks like a code ("none" in the page).
    Missing,
    /// A letter is wrong or the end is missing.
    Broken,
    /// It has a number this app doesn't know.
    Newer,
}

/// What a setup would be with the picks of a code.
#[derive(Debug, Clone, PartialEq)]
pub struct Used<S> {
    pub next: S,
    /// How many of the picks this pack doesn't have.
    pub unknown: usize,
    /// The code was made with a later pack.
    pub newer: bool,
    /// The pack it was made with.
    pub version: String,
    /// The names of what the code says nothing about, so it stays.
    pub kept: Vec<String>,
    /// It wants Project Sol, which can't be picked here.
    pub no_sol: bool,
}

/// The names of the two rows that carry a row's place: its tens and its ones.
pub fn digit_rows(row: &str) -> [String; 2] {
    [format!("{row}.10"), format!("{row}.1")]
}

/// The first `bits` bits of a hash over the 16-bit units of a text, which is how JavaScript counts letters.
fn hash(text: &str, bits: u32) -> u32 {
    let mut h = text.encode_utf16().fold(0x811c_9dc5, |h: u32, c| {
        (h ^ u32::from(c)).wrapping_mul(0x0100_0193)
    });
    h = (h ^ h >> 16).wrapping_mul(0x85eb_ca6b);
    h = (h ^ h >> 13).wrapping_mul(0xc2b2_ae35);
    (h ^ h >> 16) >> (32 - bits)
}

/// The hash a mod's name or a row's id has in a code. For the check that no two of a pack share one.
pub fn name_of(name: &str) -> u16 {
    hash(name, 16) as u16
}

/// The hash a choice's id has in a code.
pub fn value_of(value: &str) -> u8 {
    hash(value, 8) as u8
}

fn check_sum(body: &Big) -> u32 {
    hash(&body.to_string(), 20)
}

/// "As you have it": means nothing on another PC.
fn is_yours(value: &str) -> bool {
    matches!(value, "keep" | "yours" | "-1")
}

/// The things with their hashes. Two with the same hash are both left out: such a pick isn't shared, but never taken
/// for the other one.
fn known<T, H: PartialEq>(things: impl Iterator<Item = T>, key: impl Fn(&T) -> H) -> Vec<(H, T)> {
    let all: Vec<_> = things.map(|t| (key(&t), t)).collect();
    let once: Vec<_> = all
        .iter()
        .map(|(h, _)| all.iter().filter(|(x, _)| x == h).count() == 1)
        .collect();
    all.into_iter()
        .zip(once)
        .filter_map(|(x, once)| once.then_some(x))
        .collect()
}

fn find<T, H: PartialEq>(list: &[(H, T)], hash: H) -> Option<&T> {
    list.iter().find(|(h, _)| *h == hash).map(|(_, t)| t)
}

impl Pack {
    fn shared_mods(&self) -> impl Iterator<Item = &Mod> {
        self.mods.iter().filter(|m| !m.is_row && !m.by_shape)
    }

    fn shared_rows(&self) -> impl Iterator<Item = &Row> {
        self.rows
            .iter()
            .filter(|r| !OWN.contains(&&*r.id) && !APART.contains(&&*r.id))
    }

    fn mods_by_hash(&self) -> Vec<(u16, &Mod)> {
        known(self.shared_mods(), |m| name_of(&m.name))
    }

    fn rows_by_hash(&self) -> Vec<(u16, &Row)> {
        known(self.shared_rows(), |r| name_of(&r.id))
    }

    /// The three numbers a version starts with, as far as they fit. Anything else is 0.0.0.
    fn numbers(&self) -> [u8; 3] {
        let mut parts = self.version.splitn(3, '.');
        let mut number = |last: bool| {
            let part = parts.next()?;
            let end = part.find(|c: char| !c.is_ascii_digit()).unwrap_or(part.len());
            let digits = &part[..end];
            if digits.is_empty() || !last && end < part.len() {
                return None;
            }
            Some(
                digits
                    .bytes()
                    .fold(0, |n, c| (n * 10 + u32::from(c - b'0')).min(63)) as u8,
            )
        };
        (|| Some([number(false)?, number(false)?, number(true)?]))().unwrap_or_default()
    }
}

impl Row {
    fn choice(&self, hash: u8) -> Option<&str> {
        let choices = self.choices.iter().map(String::as_str).filter(|c| !is_yours(c));
        find(&known(choices, |c| value_of(c)), hash).copied()
    }
}

/// The field of view x 100, a half always up as JavaScript rounds it.
fn hundredths(fov: f64) -> u32 {
    let (x, whole) = (fov * 100.0, (fov * 100.0).floor());
    (if x - whole >= 0.5 { whole + 1.0 } else { whole }) as u32
}

fn inside(fov: f64, (from, to): (f64, f64)) -> bool {
    fov >= from && fov <= to
}

/// The setup as a text. `fov` = what the field of view may be, from and to (up to 10.23 fits into a code).
pub fn write(pack: &Pack, setup: &impl Setup, fov: (f64, f64)) -> String {
    let mut n = Big::one();
    for x in pack.numbers() {
        n.push(x.into(), 6);
    }
    n.push(
        if inside(setup.fov(), fov) {
            hundredths(setup.fov())
        } else {
            0
        },
        10,
    );
    let mut mods = pack.mods_by_hash();
    mods.truncate(127);
    n.push(mods.len() as u32, 7);
    for (hash, m) in mods {
        n.push(hash.into(), 16);
        n.push(setup.is_on(&m.name).into(), 1);
    }
    for (hash, row) in pack.rows_by_hash() {
        let value = setup.value(&row.id);
        // a row that counts for nothing in this setup says nothing about it
        if row.choice(value_of(&value)) == Some(&*value) && setup.usable(&row.id) {
            n.push(hash.into(), 16);
            n.push(value_of(&value).into(), 8);
            if let Some(place) = setup.place(&row.id).filter(|p| *p < 100) {
                for (name, digit) in digit_rows(&row.id).iter().zip([place / 10, place % 10]) {
                    n.push(name_of(name).into(), 16);
                    n.push(value_of(&digit.to_string()).into(), 8);
                }
            }
        }
    }
    n.push(check_sum(&n), 20);
    let mut letters = Vec::new();
    while !n.is_zero() {
        letters.push(char::from(LETTERS[n.divide(58) as usize]));
    }
    format!("DLP{VERSION}{}", letters.iter().rev().collect::<String>())
}

/// Takes the bits of a number from the front. Behind the end there are only zeros, and `left` is below zero.
struct Bits<'a> {
    of: &'a Big,
    left: i64,
}

impl Bits<'_> {
    fn take(&mut self, bits: i64) -> u16 {
        self.left -= bits;
        if self.left < 0 {
            0
        } else {
            (0..bits)
                .rev()
                .fold(0, |n, i| n << 1 | u16::from(self.of.bit(self.left + i)))
        }
    }
}

/// What came last counts, at the place where it came first.
fn note<T>(list: &mut Vec<(u16, T)>, hash: u16, value: T) {
    match list.iter_mut().find(|(h, _)| *h == hash) {
        Some(old) => old.1 = value,
        None => list.push((hash, value)),
    }
}

/// `letters` are places in [`LETTERS`]. None when it isn't whole.
fn decode(letters: &[u8]) -> Option<Code> {
    let mut body = Big::zero();
    for &letter in letters {
        body.multiply_add(58, letter.into());
    }
    let sum = body.divide(1 << 20);
    if body.is_zero() || check_sum(&body) != sum {
        return None;
    }
    let mut bits = Bits {
        left: body.bits() - 1,
        of: &body,
    };
    let pack = [(); 3].map(|()| bits.take(6) as u8);
    let mut code = Code {
        pack,
        fov: f64::from(bits.take(10)) / 100.0,
        mods: Vec::new(),
        rows: Vec::new(),
    };
    for _ in 0..bits.take(7) {
        let hash = bits.take(16);
        note(&mut code.mods, hash, bits.take(1) == 1);
    }
    if bits.left < 0 || bits.left % 24 != 0 {
        return None;
    }
    while bits.left > 0 {
        let hash = bits.take(16);
        note(&mut code.rows, hash, bits.take(8) as u8);
    }
    Some(code)
}

fn is_letter_or_digit(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_alphanumeric())
}

/// The number of the format when a code may start here: "DLP" and a digit, and somewhere behind it, before any other
/// letter or digit, four of them in a row.
fn start(text: &[u16]) -> Option<u16> {
    let [d, l, p, number @ 0x31..=0x39, rest @ ..] = text else {
        return None;
    };
    let next = rest.iter().position(|&c| is_letter_or_digit(c))?;
    let four = rest[next..]
        .iter()
        .take_while(|&&c| is_letter_or_digit(c))
        .take(4)
        .count()
        == 4;
    ([*d, *l, *p] == [0x44, 0x4c, 0x50] && four).then_some(number - 0x30)
}

/// The first whole code anywhere in a text. A chat may have broken it into lines or put quote marks into it, and there
/// may be words right behind it: piece after piece is added until the check sum is right.
///
/// Half a character of a text from Windows (a lone surrogate) may be given as U+FFFD: both only part two pieces.
pub fn read(text: &str) -> Result<Code, Problem> {
    let text: Vec<u16> = text.encode_utf16().take(LOOK).collect();
    let (mut problem, mut starts, mut at) = (Problem::Missing, 0, 0);
    while at < text.len() {
        let Some(number) = start(&text[at..]) else {
            at += 1;
            continue;
        };
        at += 4;
        if number != VERSION {
            problem = Problem::Newer;
            continue;
        }
        if problem == Problem::Missing {
            problem = Problem::Broken;
        }
        starts += 1;
        if starts > TRIES {
            break;
        }
        let letters: Vec<Option<u8>> = text[at..].iter().take(2 * LONGEST).map(|&c| place(c)).collect();
        let mut all = Vec::new();
        for piece in letters
            .split(Option::is_none)
            .filter(|p| !p.is_empty())
            .take(TRIES)
        {
            all.extend(piece.iter().flatten());
            if all.len() > LONGEST {
                break;
            }
            if all.len() > 20
                && let Some(code) = decode(&all)
            {
                return Ok(code);
            }
        }
    }
    Err(problem)
}

/// The place of a letter in [`LETTERS`].
fn place(c: u16) -> Option<u8> {
    LETTERS.iter().position(|&l| u16::from(l) == c).map(|i| i as u8)
}

/// What `setup` would be with the picks of a code. The setup itself stays as it is. `fov` as in [`write`].
pub fn apply<S: Setup>(pack: &Pack, setup: &S, code: &Code, fov: (f64, f64)) -> Used<S> {
    let (mods, rows) = (pack.mods_by_hash(), pack.rows_by_hash());
    let (mut next, mut unknown) = (setup.clone(), 0);
    // ids of rows and names of mods in one list, as in the page
    let mut set = Vec::new();

    for &(hash, on) in &code.mods {
        if let Some(m) = find(&mods, hash) {
            next.switch(&m.name, on);
            set.push(&*m.name);
        } else if on && !pack.mods.iter().any(|m| m.by_shape && name_of(&m.name) == hash) {
            // one that is off is no loss
            unknown += 1;
        }
    }

    let (light, sol) = (name_of("light"), value_of("sol"));
    let has_sol = pack
        .rows
        .iter()
        .any(|r| r.id == "light" && r.choice(sol).is_some());
    let no_sol = find(&code.rows, light) == Some(&sol) && !has_sol;
    // a place counts over the named choice beside it, so it comes last: what of it was taken is known
    let mut places = Vec::new();
    for (_, row) in &rows {
        let [tens, ones] = digit_rows(&row.id).map(|name| name_of(&name));
        let digit = |hash| {
            let said = find(&code.rows, hash)?;
            (0..10).find(|d: &usize| value_of(&d.to_string()) == *said)
        };
        if let (Some(a), Some(b)) = (digit(tens), digit(ones)) {
            places.push((*row, 10 * a + b, [tens, ones]));
        }
    }
    let paired: Vec<u16> = places.iter().flat_map(|p| p.2).collect();
    let mut single = Vec::new();
    for &(hash, value) in &code.rows {
        let row = find(&rows, hash);
        if let Some((row, choice)) = row.and_then(|r| Some((r, r.choice(value)?))) {
            next.put(&row.id, choice);
            set.push(&*row.id);
            continue;
        }
        let own = OWN.iter().any(|id| name_of(id) == hash);
        let goes_with_sol = no_sol && row.is_some_and(|r| hash == light || r.only);
        if !own && !goes_with_sol && (row.is_some() || value != value_of("off")) {
            if paired.contains(&hash) {
                single.push(hash);
            } else {
                unknown += 1;
            }
        }
    }
    for (row, place, hashes) in places {
        if next.put_place(&row.id, place) {
            set.push(&*row.id);
        } else {
            unknown += hashes.iter().filter(|h| single.contains(h)).count();
        }
    }

    if inside(code.fov, fov) {
        set.push("fov");
        // two digits behind the point, as an install writes it
        if hundredths(setup.fov()) != hundredths(code.fov) {
            next.set_fov(code.fov);
        }
    }
    // nothing changes that isn't seen
    for row in pack.shared_rows() {
        if !next.usable(&row.id) {
            next.put(&row.id, &setup.value(&row.id));
            if let Some(place) = setup.place(&row.id) {
                next.put_place(&row.id, place);
            }
        }
    }

    let stays =
        |r: &&Row| !OWN.contains(&&*r.id) && r.id != "preset" && !set.contains(&&*r.id) && next.usable(&r.id);
    let kept_rows = pack.rows.iter().filter(stays).map(|r| r.name.clone());
    let kept_mods = pack
        .shared_mods()
        .filter(|m| !set.contains(&&*m.name))
        .map(|m| m.name.clone());
    let kept = kept_rows.chain(kept_mods).collect();
    let [a, b, c] = code.pack;
    Used {
        next,
        unknown,
        newer: code.pack > pack.numbers(),
        version: format!("{a}.{b}.{c}"),
        kept,
        no_sol,
    }
}
