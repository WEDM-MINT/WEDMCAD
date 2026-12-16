//! Linie szkicow do pokazania w oknie (lamane 3D): rysowanie w oknie dopisuje szkic, a ten musi byc widoczny,
//! zanim stanie sie bryla. Luki i okregi zamieniane na odcinki.
use occt::{Element, Kontur};

use crate::wektor::{cross, dot, normalizuj, sub, P};

/// Punkty okregu (srodek, os, promien) albo luku od kata 0 do `kat` w ukladzie (u, v).
fn luk_pkt(c: P, u: P, v: P, r: f64, kat: f64, n: usize) -> Vec<P> {
    (0..=n).map(|k| {
        let (s, co) = (kat * k as f64 / n as f64).sin_cos();
        [0, 1, 2].map(|i| c[i] + r * (co * u[i] + s * v[i]))
    }).collect()
}

/// Srodek okregu przez trzy punkty i normalna (am x ab); None, gdy punkty na prostej.
fn srodek3(a: P, m: P, b: P) -> Option<(P, P)> {
    let (ab, am) = (sub(b, a), sub(m, a));
    let n = cross(am, ab);
    let nn = dot(n, n);
    if nn < 1e-18 { return None; }
    let t1 = cross(n, am);
    let t2 = cross(ab, n);
    Some(([0, 1, 2].map(|i| a[i] + (dot(ab, ab) * t1[i] + dot(am, am) * t2[i]) / (2.0 * nn)), n))
}

/// Rodzaje punktow charakterystycznych (do przyciagania przy rysowaniu w oknie).
pub const KONIEC: u8 = 0;
pub const SRODEK: u8 = 1;
pub const CENTRUM: u8 = 2;
pub const KWADRANT: u8 = 3;

/// Punkty charakterystyczne konturu: konce i srodki odcinkow, konce i centra lukow, centra i kwadranty okregow.
pub fn punkty(k: &Kontur) -> Vec<(P, u8)> {
    let mut v = vec![];
    let domk = domkniecie(k).map(|(a, b)| Element::Linia(a, b));
    for e in k.elementy.iter().chain(domk.iter()) {
        match e {
            Element::Linia(a, b) => { v.push((*a, KONIEC)); v.push((*b, KONIEC)); v.push(([0, 1, 2].map(|i| (a[i] + b[i]) / 2.0), SRODEK)); }
            Element::Luk(a, m, b) => { v.push((*a, KONIEC)); v.push((*b, KONIEC)); if let Some((c, _)) = srodek3(*a, *m, *b) { v.push((c, CENTRUM)); } }
            Element::Okrag { srodek, normalna, r } => {
                v.push((*srodek, CENTRUM));
                let (u, w) = baza(*normalna);
                for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
                    v.push(([0, 1, 2].map(|i| srodek[i] + r * (x * u[i] + y * w[i])), KWADRANT));
                }
            }
        }
    }
    v.dedup_by(|a, b| a.1 == b.1 && dot(sub(a.0, b.0), sub(a.0, b.0)) < 1e-12);
    v
}

/// Osie w plaszczyznie okregu: dla okregow prostopadlych do osi - osie ukladu (kwadranty jak w CAD).
fn baza(n: P) -> (P, P) {
    let n = normalizuj(n);
    let u = if n[2].abs() > 0.999 { [1.0, 0.0, 0.0] } else if n[1].abs() > 0.999 { [1.0, 0.0, 0.0] } else if n[0].abs() > 0.999 { [0.0, 1.0, 0.0] }
        else { normalizuj(if n[2].abs() < 0.9 { cross([0.0, 0.0, 1.0], n) } else { cross([1.0, 0.0, 0.0], n) }) };
    (u, cross(n, u))
}

/// Luk przez trzy punkty (poczatek, posredni, koniec) jako lamana.
pub fn luk3(a: P, m: P, b: P) -> Vec<P> {
    let Some((c, n)) = srodek3(a, m, b) else { return vec![a, b] };
    let r = dot(sub(a, c), sub(a, c)).sqrt();
    let u = normalizuj(sub(a, c));
    let v = cross(normalizuj(n), u);
    let kat = |p: P| { let d = sub(p, c); let k = dot(d, v).atan2(dot(d, u)); if k < 0.0 { k + std::f64::consts::TAU } else { k } };
    let kb = kat(b);
    luk_pkt(c, u, v, r, kb, ((kb.to_degrees() / 7.5).ceil() as usize).max(4))
}

/// Odcinek domykajacy kontur `zamknieta` (rdzen dodaje go dopiero przy budowie drutu) - None, gdy kontur juz sie domyka.
fn domkniecie(k: &Kontur) -> Option<(P, P)> {
    if !k.zamkniety { return None; }
    let pocz = match k.elementy.first()? { Element::Linia(a, _) | Element::Luk(a, _, _) => *a, Element::Okrag { .. } => return None };
    let kon = match k.elementy.last()? { Element::Linia(_, b) | Element::Luk(_, _, b) => *b, Element::Okrag { .. } => return None };
    (dot(sub(pocz, kon), sub(pocz, kon)) > 1e-18).then_some((kon, pocz))
}

/// Kontur jako jedna lub kilka lamanych (z odcinkiem domykajacym konturu `zamknieta`).
pub fn kontur(k: &Kontur) -> Vec<Vec<P>> {
    if let Some((a, b)) = domkniecie(k) {
        let mut k2 = k.clone();
        k2.elementy.push(Element::Linia(a, b));
        k2.zamkniety = false;
        return kontur(&k2);
    }
    let mut out: Vec<Vec<P>> = vec![];
    let mut biez: Vec<P> = vec![];
    for e in &k.elementy {
        let pkt = match e {
            Element::Linia(a, b) => vec![*a, *b],
            Element::Luk(a, m, b) => luk3(*a, *m, *b),
            Element::Okrag { srodek, normalna, r } => {
                let (u, w) = baza(*normalna);
                out.push(luk_pkt(*srodek, u, w, *r, std::f64::consts::TAU, 64));
                continue;
            }
        };
        if biez.last().map(|l| dot(sub(*l, pkt[0]), sub(*l, pkt[0])) < 1e-12).unwrap_or(false) { biez.extend_from_slice(&pkt[1..]); }
        else { if biez.len() > 1 { out.push(std::mem::take(&mut biez)); } biez = pkt; }
    }
    if biez.len() > 1 { out.push(biez); }
    out
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn luk_polokrag() {
        let p = luk3([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
        for q in &p { assert!((dot(*q, *q).sqrt() - 1.0).abs() < 1e-9); }
        assert!(p.iter().all(|q| q[1] >= -1e-9), "polokrag przez gore");
        let l = p.last().unwrap();
        assert!((l[0] + 1.0).abs() < 1e-9);
    }
    #[test]
    fn punkty_okregu_i_odcinka() {
        let k = Kontur { elementy: vec![Element::Okrag { srodek: [5.0, 5.0, 0.0], normalna: [0.0, 0.0, 1.0], r: 2.0 }], zamkniety: true };
        let p = punkty(&k);
        assert_eq!(p.len(), 5);
        assert!(p.iter().any(|(q, r)| *r == KWADRANT && (q[0] - 7.0).abs() < 1e-12 && (q[1] - 5.0).abs() < 1e-12));
        let l = Kontur { elementy: vec![Element::Linia([0.0; 3], [4.0, 0.0, 0.0])], zamkniety: false };
        assert!(punkty(&l).iter().any(|(q, r)| *r == SRODEK && q[0] == 2.0));
    }
    #[test]
    fn polilinia_zamknieta_ma_odcinek_domykajacy() {
        let p = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0]];
        let k = Kontur { elementy: vec![Element::Linia(p[0], p[1]), Element::Linia(p[1], p[2])], zamkniety: true };
        let l = kontur(&k);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].len(), 4, "trzy odcinki, ostatni wraca do poczatku");
        assert_eq!(l[0][3], p[0]);
        assert!(punkty(&k).iter().any(|(q, r)| *r == SRODEK && q[0] == 2.0 && q[1] == 1.5), "srodek odcinka domykajacego");
    }

    #[test]
    fn prostokat_jedna_lamana() {
        let pts = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
        let k = Kontur { elementy: (0..4).map(|i| Element::Linia(pts[i], pts[(i + 1) % 4])).collect(), zamkniety: true };
        let l = kontur(&k);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].len(), 5);
    }
}
