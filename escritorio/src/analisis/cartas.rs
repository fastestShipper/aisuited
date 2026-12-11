//! Cartas y evaluación de manos de poker.
//!
//! Una carta es `(rango, palo)`: rango 0..12 = 2..A, palo 0..3 = h d c s. `valor()` da un
//! número comparable de la mejor mano de 5 entre 5 a 7 cartas (más alto = mejor):
//! `categoría << 20 | r1 << 16 | r2 << 12 | r3 << 8 | r4 << 4 | r5`, con categorías
//! 0 carta alta, 1 par, 2 doble par, 3 trío, 4 escalera, 5 color, 6 full, 7 poker,
//! 8 escalera de color. Se calcula con máscaras de bits, sin asignar memoria.

pub type Card = (u8, u8);

pub const CARTA_ALTA: u32 = 0;
pub const PAR: u32 = 1;
pub const DOBLE_PAR: u32 = 2;
pub const TRIO: u32 = 3;
pub const ESCALERA: u32 = 4;
pub const COLOR: u32 = 5;
pub const FULL: u32 = 6;
pub const POKER: u32 = 7;
pub const ESCALERA_COLOR: u32 = 8;

/// "Ah" -> (12, 0). Acepta también "10h" para el diez.
#[inline]
pub fn parse_card(s: &str) -> Option<Card> {
    let b = s.trim().as_bytes();
    let (rb, sb) = match b.len() {
        2 => (b[0], b[1]),
        3 if b[0] == b'1' && b[1] == b'0' => (b'T', b[2]),
        _ => return None,
    };
    let r = match rb {
        b'2'..=b'9' => rb - b'2',
        b'T' | b't' => 8,
        b'J' | b'j' => 9,
        b'Q' | b'q' => 10,
        b'K' | b'k' => 11,
        b'A' | b'a' => 12,
        _ => return None,
    };
    let s = match sb {
        b'h' | b'H' => 0,
        b'd' | b'D' => 1,
        b'c' | b'C' => 2,
        b's' | b'S' => 3,
        _ => return None,
    };
    Some((r, s))
}

pub fn parse_cards(v: &[String]) -> Option<Vec<Card>> {
    v.iter().map(|c| parse_card(c)).collect()
}

/// (rango, palo) -> "Ah".
pub fn card_str(c: Card) -> String {
    let r = b"23456789TJQKA"[c.0 as usize] as char;
    let s = b"hdcs"[c.1 as usize] as char;
    format!("{r}{s}")
}

/// Índice 0..51 de una carta.
#[inline]
pub fn index(c: Card) -> u8 {
    c.0 * 4 + c.1
}

#[inline]
pub fn from_index(i: u8) -> Card {
    (i / 4, i % 4)
}

/// Rango más alto de una escalera en la máscara de rangos (el as también vale 1), o -1.
#[inline]
fn straight_high(mask: u16) -> i32 {
    let m = ((mask as u32) << 1) | ((mask as u32 >> 12) & 1);
    let mut top = 12i32;
    while top >= 3 {
        let need = 0b11111u32 << (top - 3);
        if m & need == need {
            return top;
        }
        top -= 1;
    }
    -1
}

/// Los `k` rangos más altos de la máscara, empaquetados en 4 bits cada uno desde el bit 16.
#[inline]
fn top_ranks(mut mask: u16, k: usize) -> u32 {
    let mut v = 0u32;
    for i in 0..k {
        if mask == 0 {
            break;
        }
        let r = 15 - mask.leading_zeros();
        v |= r << (16 - 4 * i as u32);
        mask &= !(1 << r);
    }
    v
}

/// Valor de la mejor mano de 5 entre `cards` (5 a 7 cartas).
pub fn valor(cards: &[Card]) -> u32 {
    let mut suits = [0u16; 4];
    let mut counts = [0u8; 13];
    for &(r, s) in cards {
        suits[s as usize] |= 1 << r;
        counts[r as usize] += 1;
    }
    let all = suits[0] | suits[1] | suits[2] | suits[3];
    // color (con 7 cartas a lo sumo un palo puede tener 5)
    let mut flush = 0u32;
    for &m in &suits {
        if m.count_ones() >= 5 {
            let sh = straight_high(m);
            if sh >= 0 {
                return ESCALERA_COLOR << 20 | (sh as u32) << 16;
            }
            flush = COLOR << 20 | top_ranks(m, 5);
        }
    }
    let (mut quad, mut trips, mut pairs) = (0u16, 0u16, 0u16);
    for r in 0..13 {
        match counts[r] {
            4 => quad |= 1 << r,
            3 => trips |= 1 << r,
            2 => pairs |= 1 << r,
            _ => {}
        }
    }
    if quad != 0 {
        let q = 15 - quad.leading_zeros();
        let rest = all & !(1 << q);
        return POKER << 20 | q << 16 | (top_ranks(rest, 1) >> 4);
    }
    if trips != 0 {
        let t = 15 - trips.leading_zeros();
        let others = (trips & !(1 << t)) | pairs;
        if others != 0 {
            let p = 15 - others.leading_zeros();
            return FULL << 20 | t << 16 | p << 12;
        }
    }
    if flush != 0 {
        return flush;
    }
    let sh = straight_high(all);
    if sh >= 0 {
        return ESCALERA << 20 | (sh as u32) << 16;
    }
    if trips != 0 {
        let t = 15 - trips.leading_zeros();
        return TRIO << 20 | t << 16 | (top_ranks(all & !(1 << t), 2) >> 4);
    }
    if pairs.count_ones() >= 2 {
        let p1 = 15 - pairs.leading_zeros();
        let p2 = 15 - (pairs & !(1 << p1)).leading_zeros();
        let rest = all & !(1 << p1) & !(1 << p2);
        return DOBLE_PAR << 20 | p1 << 16 | p2 << 12 | (top_ranks(rest, 1) >> 8);
    }
    if pairs != 0 {
        let p = 15 - pairs.leading_zeros();
        return PAR << 20 | p << 16 | (top_ranks(all & !(1 << p), 3) >> 4);
    }
    CARTA_ALTA << 20 | top_ranks(all, 5)
}

/// Categoría (0..8) de un valor.
#[inline]
pub fn categoria(v: u32) -> u32 {
    v >> 20
}

/// Valor de Omaha: exactamente 2 cartas propias y 3 de la mesa (mesa de 3 a 5 cartas; con
/// menos de 3 en la mesa se usan todas las disponibles).
pub fn valor_omaha(hole: &[Card], board: &[Card]) -> u32 {
    let mut best = 0u32;
    let nb = board.len();
    if nb < 3 {
        return 0;
    }
    for a in 0..hole.len() {
        for b in a + 1..hole.len() {
            for x in 0..nb {
                for y in x + 1..nb {
                    for z in y + 1..nb {
                        let v = valor(&[hole[a], hole[b], board[x], board[y], board[z]]);
                        if v > best {
                            best = v;
                        }
                    }
                }
            }
        }
    }
    best
}

/// Clase de dos cartas al estilo "AKs", "T9o", "QQ".
pub fn clase(c: &[Card]) -> String {
    if c.len() != 2 {
        return String::new();
    }
    let (a, b) = if c[0].0 >= c[1].0 { (c[0], c[1]) } else { (c[1], c[0]) };
    let ra = b"23456789TJQKA"[a.0 as usize] as char;
    let rb = b"23456789TJQKA"[b.0 as usize] as char;
    if a.0 == b.0 {
        format!("{ra}{rb}")
    } else {
        format!("{ra}{rb}{}", if a.1 == b.1 { 's' } else { 'o' })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> u32 {
        let cs: Vec<Card> = s.split_whitespace().map(|x| parse_card(x).unwrap()).collect();
        valor(&cs)
    }

    #[test]
    fn categorias_y_orden() {
        assert_eq!(categoria(v("Ah Kh Qh Jh Th 2c 3d")), ESCALERA_COLOR);
        assert_eq!(categoria(v("5h 4h 3h 2h Ah Kc Kd")), ESCALERA_COLOR);
        assert_eq!(categoria(v("9c 9d 9h 9s 2c 3d 4h")), POKER);
        assert_eq!(categoria(v("9c 9d 9h 2s 2c 3d 4h")), FULL);
        assert_eq!(categoria(v("9c 9d 9h 2s 2c 2d 4h")), FULL);
        assert_eq!(categoria(v("Ac 9c 7c 4c 2c Kd Kh")), COLOR);
        assert_eq!(categoria(v("Ac 2d 3h 4s 5c Kd Kh")), ESCALERA);
        assert_eq!(categoria(v("7c 7d 7h As 2c 3d Jh")), TRIO);
        assert_eq!(categoria(v("7c 7d 2h 2s Ac 3d 3h")), DOBLE_PAR);
        assert_eq!(categoria(v("7c 7d 2h 4s Ac 9d Jh")), PAR);
        assert_eq!(categoria(v("7c 8d 2h 4s Ac 9d Jh")), CARTA_ALTA);
        // desempates
        assert!(v("Ac Ad Kh 4s 2c") > v("Ac Ad Qh Js Tc"));
        assert!(v("7c 7d 2h 2s Ac 3d 3h") > v("7c 7d 2h 2s Kc 3d 3h"));
        assert!(v("Ac 2d 3h 4s 5c") < v("2c 3d 4h 5s 6c"));
        assert_eq!(v("Ah Kd 9c 5s 3h 2d 2c"), v("Ad Kc 9h 5c 3s 2h 2s"));
        assert!(v("Kc Kd Kh 2s 2c Ah Ad") > v("Qc Qd Qh As Ac Kh Kd"));
        assert!(v("9c 9d 9h 9s Ac") > v("9c 9d 9h 9s Kc"));
        // Omaha: hay que usar dos propias
        let h: Vec<Card> = ["Ah", "Kh", "2c", "3d"].iter().map(|x| parse_card(x).unwrap()).collect();
        let b: Vec<Card> = ["Qh", "Jh", "Th", "9h", "8h"].iter().map(|x| parse_card(x).unwrap()).collect();
        assert_eq!(categoria(valor_omaha(&h, &b)), ESCALERA_COLOR);
        let h2: Vec<Card> = ["7c", "6d", "2s", "3c"].iter().map(|x| parse_card(x).unwrap()).collect();
        assert_eq!(categoria(valor_omaha(&h2, &b)), ESCALERA); // no puede usar el color de la mesa
        assert_eq!(clase(&[parse_card("Td").unwrap(), parse_card("Ad").unwrap()]), "ATs");
        assert_eq!(card_str((8, 3)), "Ts");
    }
}
