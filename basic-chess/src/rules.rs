// Regras do xadrez. Casas: 0 = a8 ... 63 = h1. Maiúsculas são as brancas.
#[derive(Clone)]
pub struct Pos { pub b: [u8; 64], pub white: bool, castle: String, ep: Option<usize>, half: u32, full: u32 }

#[derive(Clone, Copy)]
pub struct Move { from: usize, to: usize, promo: u8 }

const KNIGHT: [(i32, i32); 8] = [(1,2),(2,1),(-1,2),(-2,1),(1,-2),(2,-1),(-1,-2),(-2,-1)];
const DIAG: [(i32, i32); 4] = [(1,1),(1,-1),(-1,1),(-1,-1)];
const LINE: [(i32, i32); 4] = [(1,0),(-1,0),(0,1),(0,-1)];

pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn step(s: usize, d: (i32, i32)) -> Option<usize> {
    let (x, y) = ((s % 8) as i32 + d.0, (s / 8) as i32 + d.1);
    ((0..8).contains(&x) && (0..8).contains(&y)).then(|| (y * 8 + x) as usize)
}
fn name(s: usize) -> String { format!("{}{}", (b'a' + (s % 8) as u8) as char, 8 - s / 8) }
fn square(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    (b.len() == 2 && (b'a'..=b'h').contains(&b[0]) && (b'1'..=b'8').contains(&b[1]))
        .then(|| (b'8' - b[1]) as usize * 8 + (b[0] - b'a') as usize)
}
impl Move {
    pub fn text(&self) -> String {
        let mut t = name(self.from) + &name(self.to);
        if self.promo != 0 { t.push(self.promo as char); }
        t
    }
}

impl Pos {
    pub fn from_fen(fen: &str) -> Option<Pos> {
        let f: Vec<&str> = fen.split_whitespace().collect();
        if f.len() != 6 { return None; }
        let mut b = [b'.'; 64];
        let rows: Vec<&str> = f[0].split('/').collect();
        if rows.len() != 8 { return None; }
        for (y, row) in rows.iter().enumerate() {
            let mut x = 0;
            for c in row.chars() {
                if let Some(n) = c.to_digit(10) { x += n as usize; }
                else if "pnbrqkPNBRQK".contains(c) && x < 8 { b[y * 8 + x] = c as u8; x += 1; }
                else { return None; }
            }
            if x != 8 { return None; }
        }
        let count = |k| b.iter().filter(|&&p| p == k).count();
        if count(b'K') != 1 || count(b'k') != 1 || !["w", "b"].contains(&f[1]) { return None; }
        Some(Pos { b, white: f[1] == "w", castle: f[2].into(), ep: square(f[3]),
                   half: f[4].parse().ok()?, full: f[5].parse().ok()? })
    }

    pub fn fen(&self) -> String {
        let rows: Vec<String> = self.b.chunks(8).map(|row| {
            let (mut out, mut empty) = (String::new(), 0);
            for &p in row {
                if p == b'.' { empty += 1; continue; }
                if empty > 0 { out += &empty.to_string(); empty = 0; }
                out.push(p as char);
            }
            if empty > 0 { out += &empty.to_string(); }
            out
        }).collect();
        format!("{} {} {} {} {} {}", rows.join("/"), if self.white { "w" } else { "b" },
            if self.castle.is_empty() { "-" } else { &self.castle },
            self.ep.map_or("-".into(), name), self.half, self.full)
    }

    fn own(&self, p: u8, white: bool) -> bool { p != b'.' && p.is_ascii_uppercase() == white }

    fn attacked(&self, s: usize, by_white: bool) -> bool {
        let is = |t: Option<usize>, kind: u8| t.is_some_and(|t| {
            self.own(self.b[t], by_white) && self.b[t].to_ascii_lowercase() == kind
        });
        let dy = if by_white { 1 } else { -1 };
        if is(step(s, (1, dy)), b'p') || is(step(s, (-1, dy)), b'p') { return true; }
        if KNIGHT.iter().any(|&d| is(step(s, d), b'n')) { return true; }
        if DIAG.iter().chain(&LINE).any(|&d| is(step(s, d), b'k')) { return true; }
        for (dirs, kind) in [(DIAG, b'b'), (LINE, b'r')] {
            for d in dirs {
                let mut t = step(s, d);
                while let Some(i) = t {
                    if self.b[i] != b'.' {
                        if is(t, kind) || is(t, b'q') { return true; }
                        break;
                    }
                    t = step(i, d);
                }
            }
        }
        false
    }

    pub fn in_check(&self, white: bool) -> bool {
        let king = if white { b'K' } else { b'k' };
        self.b.iter().position(|&p| p == king).is_some_and(|k| self.attacked(k, !white))
    }

    fn pseudo(&self) -> Vec<Move> {
        let mut out = Vec::new();
        for from in 0..64 {
            let p = self.b[from];
            if !self.own(p, self.white) { continue; }
            let mut add = |to: usize| out.push(Move { from, to, promo: 0 });
            match p.to_ascii_lowercase() {
                b'p' => {
                    let dy = if self.white { -1 } else { 1 };
                    let start = if self.white { 6 } else { 1 };
                    let mut to = Vec::new();
                    if let Some(a) = step(from, (0, dy)).filter(|&a| self.b[a] == b'.') {
                        to.push(a);
                        if from / 8 == start {
                            if let Some(c) = step(a, (0, dy)).filter(|&c| self.b[c] == b'.') { to.push(c); }
                        }
                    }
                    for dx in [-1, 1] {
                        if let Some(c) = step(from, (dx, dy)) {
                            if self.own(self.b[c], !self.white) || self.ep == Some(c) { to.push(c); }
                        }
                    }
                    for t in to {
                        if t / 8 == 0 || t / 8 == 7 {
                            for promo in *b"qrbn" { out.push(Move { from, to: t, promo }); }
                        } else { out.push(Move { from, to: t, promo: 0 }); }
                    }
                }
                b'n' | b'k' => {
                    let dirs: Vec<(i32, i32)> = if p.to_ascii_lowercase() == b'n' { KNIGHT.to_vec() }
                        else { DIAG.iter().chain(&LINE).copied().collect() };
                    for d in dirs {
                        if let Some(t) = step(from, d).filter(|&t| !self.own(self.b[t], self.white)) { add(t); }
                    }
                    // roque
                    let (home, rook, k, q) = if self.white { (60, b'R', 'K', 'Q') } else { (4, b'r', 'k', 'q') };
                    if p.to_ascii_lowercase() == b'k' && from == home && !self.in_check(self.white) {
                        let free = |s: usize| self.b[s] == b'.';
                        let safe = |s: usize| !self.attacked(s, !self.white);
                        if self.castle.contains(k) && self.b[home + 3] == rook && free(home + 1) && free(home + 2)
                            && safe(home + 1) && safe(home + 2) { add(home + 2); }
                        if self.castle.contains(q) && self.b[home - 4] == rook && free(home - 1) && free(home - 2)
                            && free(home - 3) && safe(home - 1) && safe(home - 2) { add(home - 2); }
                    }
                }
                kind => {
                    let dirs: Vec<(i32, i32)> = match kind {
                        b'b' => DIAG.to_vec(), b'r' => LINE.to_vec(),
                        _ => DIAG.iter().chain(&LINE).copied().collect(),
                    };
                    for d in dirs {
                        let mut t = step(from, d);
                        while let Some(i) = t {
                            if self.own(self.b[i], self.white) { break; }
                            add(i);
                            if self.b[i] != b'.' { break; }
                            t = step(i, d);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn apply(&self, m: Move) -> Pos {
        let mut n = self.clone();
        let p = self.b[m.from];
        let pawn = p.to_ascii_lowercase() == b'p';
        n.half = if pawn || self.b[m.to] != b'.' { 0 } else { self.half + 1 };
        n.b[m.to] = if m.promo == 0 { p } else if self.white { m.promo.to_ascii_uppercase() } else { m.promo };
        n.b[m.from] = b'.';
        if pawn && self.ep == Some(m.to) { n.b[m.from / 8 * 8 + m.to % 8] = b'.'; }
        if p.to_ascii_lowercase() == b'k' {
            if m.to == m.from + 2 { n.b[m.from + 1] = n.b[m.from + 3]; n.b[m.from + 3] = b'.'; }
            if m.from == m.to + 2 { n.b[m.from - 1] = n.b[m.from - 4]; n.b[m.from - 4] = b'.'; }
        }
        n.ep = (pawn && m.from.abs_diff(m.to) == 16).then(|| (m.from + m.to) / 2);
        for (s, rights) in [(60, "KQ"), (4, "kq"), (63, "K"), (56, "Q"), (7, "k"), (0, "q")] {
            if m.from == s || m.to == s { n.castle.retain(|c| c != '-' && !rights.contains(c)); }
        }
        if !self.white { n.full += 1; }
        n.white = !self.white;
        n
    }

    pub fn legal(&self) -> Vec<Move> {
        self.pseudo().into_iter().filter(|&m| !self.apply(m).in_check(self.white)).collect()
    }

    pub fn status(&self) -> &'static str {
        let check = self.in_check(self.white);
        if self.legal().is_empty() { return if check { "xeque-mate" } else { "afogamento" }; }
        if self.half >= 100 { return "empate"; }
        if check { "xeque" } else { "jogando" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn perft(p: &Pos, d: u32) -> u64 {
        if d == 0 { return 1; }
        p.legal().into_iter().map(|m| perft(&p.apply(m), d - 1)).sum()
    }
    // Contagens de referência conhecidas: pegam erros de roque, en passant e promoção.
    #[test]
    fn perft_reference_positions() {
        let check = |fen, d, n| assert_eq!(perft(&Pos::from_fen(fen).unwrap(), d), n, "{fen}");
        check(START, 4, 197_281);
        check("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 3, 97_862);
        check("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4, 43_238);
        check("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 3, 62_379);
    }
}
