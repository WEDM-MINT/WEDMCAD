//! Izolinie na rastrze z dokladnoscia do ulamka piksela (marching squares z interpolacja liniowa) - obrysy z rysunkow
//! (`kontury.rs`, `linie.rs`). Po uwadze uzytkownika 01.12 ("dokladnosc poprzedniej metody mocno dyskusyjna" - obrys
//! oka po krawedziach pikseli byl kanciasty): kontur idzie tam, gdzie jasnosc przechodzi przez prog, wiec luki sa gladkie,
//! a kontury roznych progow/obszarow nigdy sie nie stykaja (szkic z nich jest poprawny dla modelu).
//! Wspolrzedne jak w reszcie modulow: piksel (x, y) zajmuje [x, x+1] x [y, y+1], jego probka lezy w srodku.

use std::collections::HashMap;

/// Zamkniete izolinie pola `f` (w x h, wiersz po wierszu) na poziomie `prog`; wnetrze = f >= prog.
/// Poza obrazem pole = -inf, wiec kazda petla jest zamknieta.
pub fn izolinie(f: &[f32], w: usize, h: usize, prog: f32) -> Vec<Vec<[f64; 2]>> {
    let v = |x: i64, y: i64| -> f32 { if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 { f32::NEG_INFINITY } else { f[y as usize * w + x as usize] } };
    // krawedz siatki probek: (x, y, 0) = pozioma (x,y)-(x+1,y), (x, y, 1) = pionowa (x,y)-(x,y+1)
    let punkt = |e: (i64, i64, u8)| -> [f64; 2] {
        let (x, y, k) = e;
        let (a, b) = if k == 0 { (v(x, y), v(x + 1, y)) } else { (v(x, y), v(x, y + 1)) };
        let t = if a.is_infinite() { 1.0 } else if b.is_infinite() { 0.0 } else { ((prog - a) / (b - a)).clamp(0.0, 1.0) as f64 };
        let t = if a.is_infinite() && b.is_infinite() { 0.5 } else if a.is_infinite() { 1.0 - 1e-3 } else if b.is_infinite() { 1e-3 } else { t };
        // probka (x, y) w srodku piksela
        if k == 0 { [x as f64 + 0.5 + t, y as f64 + 0.5] } else { [x as f64 + 0.5, y as f64 + 0.5 + t] }
    };
    let mut nast: HashMap<(i64, i64, u8), (i64, i64, u8)> = HashMap::new();
    for y in -1..h as i64 {
        for x in -1..w as i64 {
            let (a, b, c, d) = (v(x, y) >= prog, v(x + 1, y) >= prog, v(x + 1, y + 1) >= prog, v(x, y + 1) >= prog);
            let kod = (a as u8) | (b as u8) << 1 | (c as u8) << 2 | (d as u8) << 3;
            let (g, p, dl, l) = ((x, y, 0u8), (x + 1, y, 1u8), (x, y + 1, 0u8), (x, y, 1u8)); // gora, prawo, dol, lewo
            // odcinki skierowane: wnetrze po lewej (przy y w dol: zgodnie z ruchem wskazowek dookola wnetrza)
            let mut dodaj = |s: (i64, i64, u8), k: (i64, i64, u8)| { nast.insert(s, k); };
            match kod {
                0 | 15 => {}
                1 => dodaj(l, g), 2 => dodaj(g, p), 3 => dodaj(l, p), 4 => dodaj(p, dl), 6 => dodaj(g, dl), 7 => dodaj(l, dl),
                8 => dodaj(dl, l), 9 => dodaj(dl, g), 11 => dodaj(dl, p), 12 => dodaj(p, l), 13 => dodaj(p, g), 14 => dodaj(g, l),
                5 | 10 => {
                    // siodlo: srednia ze srodka rozstrzyga, czy przekatne wnetrza sie lacza
                    let s = [v(x, y), v(x + 1, y), v(x + 1, y + 1), v(x, y + 1)].iter().map(|q| if q.is_infinite() { 0.0 } else { *q }).sum::<f32>() / 4.0 >= prog;
                    match (kod, s) {
                        (5, true) => { dodaj(l, dl); dodaj(p, g); }
                        (5, false) => { dodaj(l, g); dodaj(p, dl); }
                        (10, true) => { dodaj(g, l); dodaj(dl, p); }
                        _ => { dodaj(g, p); dodaj(dl, l); }
                    }
                }
                _ => {}
            }
        }
    }
    let mut wynik = vec![];
    // Klucze po kolei (#19, 2026-12-11): kolejnosc HashMap jest losowa przy kazdym uruchomieniu, a od niej zalezy,
    // gdzie zaczyna sie petla i ktora petla jest pierwsza - ten sam rysunek dawal raz rozne obrysy.
    let mut klucze: Vec<_> = nast.keys().copied().collect();
    klucze.sort_unstable_by_key(|&(x, y, k)| (y, x, k));
    let mut uzyte = std::collections::HashSet::new();
    for s in klucze {
        if uzyte.contains(&s) { continue; }
        let mut petla = vec![];
        let mut e = s;
        while uzyte.insert(e) {
            petla.push(punkt(e));
            match nast.get(&e) { Some(&n) => e = n, None => break }
        }
        if petla.len() >= 3 { wynik.push(petla); }
    }
    wynik
}

/// Odsuniecie zamknietej petli o `d[i]` w wierzcholku i (dodatnie = na zewnatrz pola petli), z ograniczeniem ostrych naroznikow.
pub fn odsun(p: &[[f64; 2]], d: &[f64]) -> Vec<[f64; 2]> {
    let n = p.len();
    if n < 3 { return p.to_vec(); }
    let znak = if crate::kontury::pole(p) >= 0.0 { 1.0 } else { -1.0 };
    let norm = |a: [f64; 2], b: [f64; 2]| { let (x, y) = (b[0] - a[0], b[1] - a[1]); let l = (x * x + y * y).sqrt().max(1e-12); [y / l * znak, -x / l * znak] };
    (0..n).map(|i| {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (n1, n2) = (norm(a, b), norm(b, c));
        let s = [n1[0] + n2[0], n1[1] + n2[1]];
        let l2 = s[0] * s[0] + s[1] * s[1];
        if l2 < 1e-9 { return b; }
        // dlugosc wektora kata (miter) = d / cos(pol kata), najwyzej 3 d
        let k = (2.0 / l2).min(9.0);
        [b[0] + s[0] * k * d[i], b[1] + s[1] * k * d[i]]
    }).collect()
}

/// Minimum w kole o promieniu r (pogrubienie ciemnych kresek w odcieniach szarosci - brzegi zostaja okragle i wygladzone).
pub fn minimum(f: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 { return f.to_vec(); }
    // poziome minima o polszerokosci k = 0..r, potem dla kazdego wiersza okna polszerokosc z rownania kola
    let poziome: Vec<Vec<f32>> = (0..=r).map(|k| {
        let mut a = vec![0f32; w * h];
        for y in 0..h { for x in 0..w {
            let (x0, x1) = (x.saturating_sub(k), (x + k).min(w - 1));
            a[y * w + x] = f[y * w + x0..=y * w + x1].iter().copied().fold(f32::MAX, f32::min);
        } }
        a
    }).collect();
    let szer: Vec<usize> = (0..=r).map(|dy| (((r * r) as f64 + 0.25 - (dy * dy) as f64).max(0.0).sqrt()) as usize).collect();
    let mut b = vec![f32::MAX; w * h];
    for y in 0..h { for x in 0..w {
        let mut m = f32::MAX;
        for dy in 0..=r {
            let k = szer[dy];
            if y >= dy { m = m.min(poziome[k][(y - dy) * w + x]); }
            if dy > 0 && y + dy < h { m = m.min(poziome[k][(y + dy) * w + x]); }
        }
        b[y * w + x] = m;
    } }
    b
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn kolo_gladkie() {
        // kolo r=20 z antyaliasingiem (pokrycie piksela)
        let (w, h) = (60usize, 60usize);
        let f: Vec<f32> = (0..w * h).map(|i| {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let d = ((x - 30.0).powi(2) + (y - 30.0).powi(2)).sqrt();
            (20.5 - d).clamp(0.0, 1.0) * 255.0
        }).collect();
        let p = izolinie(&f, w, h, 127.5);
        assert_eq!(p.len(), 1);
        for q in &p[0] {
            let r = ((q[0] - 30.0).powi(2) + (q[1] - 30.0).powi(2)).sqrt();
            assert!((r - 20.0).abs() < 0.15, "{q:?} r={r}");
        }
        // odsuniecie o 2 na zewnatrz
        let o = odsun(&p[0], &vec![2.0; p[0].len()]);
        let r = o.iter().map(|q| ((q[0] - 30.0).powi(2) + (q[1] - 30.0).powi(2)).sqrt()).sum::<f64>() / o.len() as f64;
        assert!((r - 22.0).abs() < 0.2, "{r}");
    }

    #[test]
    fn dwa_ksztalty_osobno() {
        // dwa kwadraty stykajace sie naroznikiem: dwie osobne petle (siodlo), bez wspolnego punktu
        let (w, h) = (10usize, 10usize);
        let f: Vec<f32> = (0..w * h).map(|i| { let (x, y) = (i % w, i / w); if (2..5).contains(&x) && (2..5).contains(&y) || (5..8).contains(&x) && (5..8).contains(&y) { 200.0 } else { 0.0 } }).collect();
        let p = izolinie(&f, w, h, 127.5);
        assert_eq!(p.len(), 2);
    }
}
