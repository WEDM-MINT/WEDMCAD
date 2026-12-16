//! Wskazywanie elementow modelu myszą: krawedz w promieniu kilku pikseli od kursora (gdy nie jest zaslonieta),
//! inaczej sciana pod kursorem (promien z kamery -> najblizszy trojkat, Moller-Trumbore).
use crate::kamera::Kamera;
use crate::siatka::Siatka;
use crate::wektor::{cross, dot, sub};
use projekt::elementy::{Element, Rodzaj};

/// Ile pikseli od krawedzi jeszcze ja wskazuje.
const PROMIEN_KRAWEDZI_PX: f64 = 6.0;

pub(super) struct Trafienie {
    /// punkt na modelu (dla krawedzi: najblizszy punkt krawedzi)
    pub punkt: [f64; 3],
    /// normalna sciany zwrocona do patrzacego (dla krawedzi: kierunek do oka)
    pub normalna: [f64; 3],
    pub element: Element,
}

fn sciana(s: &Siatka, nr: u32) -> Element {
    Element { rodzaj: Rodzaj::Sciana, bryla: s.nazwa.clone(), numer: nr, opis: s.opisy_scian.get(nr as usize - 1).cloned().unwrap_or_default() }
}

fn krawedz(s: &Siatka, nr: u32) -> Element {
    Element { rodzaj: Rodzaj::Krawedz, bryla: s.nazwa.clone(), numer: nr, opis: s.opisy_krawedzi.get(nr as usize - 1).cloned().unwrap_or_default() }
}

/// Najblizszy trojkat na promieniu: (glebokosc t, normalna do patrzacego, indeks siatki, indeks trojkata).
/// Przekroj w oknie (n, d): wskazywanie pomija czesc n·p > d (jej nie widac). Ustawiane co klatke w `widok.rs`.
static CIECIE: std::sync::Mutex<Option<([f64; 3], f64)>> = std::sync::Mutex::new(None);
pub(super) fn ustaw_ciecie(c: Option<([f64; 3], f64)>) { *CIECIE.lock().unwrap_or_else(|e| e.into_inner()) = c; }
fn odciety(p: [f64; 3]) -> bool { CIECIE.lock().unwrap_or_else(|e| e.into_inner()).map(|(n, d)| dot(n, p) > d + 1e-6).unwrap_or(false) }

fn trojkat(siatki: &[Siatka], o: [f64; 3], d: [f64; 3]) -> Option<(f64, [f64; 3], usize, usize)> { trojkat_bez(siatki, o, d, &|_| false) }

/// Jak `trojkat`, z pominieciem siatek, dla ktorych `pomin` (np. bryly przezroczyste).
fn trojkat_bez(siatki: &[Siatka], o: [f64; 3], d: [f64; 3], pomin: &dyn Fn(&Siatka) -> bool) -> Option<(f64, [f64; 3], usize, usize)> {
    let mut naj: Option<(f64, [f64; 3], usize, usize)> = None;
    for (si, s) in siatki.iter().enumerate() {
        if pomin(s) || s.ukryta { continue; }
        for (ti, t) in s.trojkaty.iter().enumerate() {
            let p = t.map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]);
            let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
            let h = cross(d, e2);
            let a = dot(e1, h);
            if a.abs() < 1e-12 { continue; }
            let f = 1.0 / a;
            let q = sub(o, p[0]);
            let u = f * dot(q, h);
            if !(0.0..=1.0).contains(&u) { continue; }
            let qq = cross(q, e1);
            let v = f * dot(d, qq);
            if v < 0.0 || u + v > 1.0 { continue; }
            let tt = f * dot(e2, qq);
            if odciety([o[0] + d[0] * tt, o[1] + d[1] * tt, o[2] + d[2] * tt]) { continue; }
            if naj.as_ref().map(|n| tt < n.0).unwrap_or(true) {
                let mut n = cross(e1, e2);
                if dot(n, d) > 0.0 { n = [-n[0], -n[1], -n[2]]; }
                let l = dot(n, n).sqrt().max(1e-30);
                naj = Some((tt, [n[0] / l, n[1] / l, n[2] / l], si, ti));
            }
        }
    }
    naj
}

/// Element pod kursorem. `ndc` - polozenie kursora (-1..1), `w`, `h` - rozmiar widoku w pikselach.
pub(super) fn wskaz(siatki: &[Siatka], k: &Kamera, ndc: (f64, f64), aspekt: f64, w: f64, h: f64) -> Option<Trafienie> {
    let (o, d) = k.promien(ndc, aspekt);
    let sc = trojkat(siatki, o, d);
    // glebokosc trafionej sciany w tej samej mierze co `rzutuj` (odleglosc od oka wzdluz kierunku patrzenia)
    let oko = k.oko();
    let gl_sciany = sc.map(|(t, ..)| dot(sub([o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t], oko), d));
    let tol = k.odl * 0.004;
    let px = |n: (f64, f64)| (n.0 * w / 2.0, n.1 * h / 2.0);
    let kur = px(ndc);
    let mut naj: Option<(f64, usize, u32, [f64; 3])> = None; // (odleglosc px, siatka, numer krawedzi, punkt)
    for (si, s) in siatki.iter().enumerate().filter(|(_, s)| !s.ukryta) {
        for (j, e) in s.krawedzie.iter().enumerate() {
            let nr = s.krawedz_odcinka.get(j).copied().unwrap_or(0);
            if nr == 0 { continue; }
            let a = [e[0][0] as f64, e[0][1] as f64, e[0][2] as f64];
            let b = [e[1][0] as f64, e[1][1] as f64, e[1][2] as f64];
            let (Some(pa), Some(pb)) = (k.rzutuj(a, aspekt), k.rzutuj(b, aspekt)) else { continue };
            let (ax, ay) = px((pa.0, pa.1));
            let (bx, by) = px((pb.0, pb.1));
            let (dx, dy) = (bx - ax, by - ay);
            let l2 = dx * dx + dy * dy;
            let t = if l2 < 1e-12 { 0.0 } else { (((kur.0 - ax) * dx + (kur.1 - ay) * dy) / l2).clamp(0.0, 1.0) };
            let odl = ((ax + dx * t - kur.0).powi(2) + (ay + dy * t - kur.1).powi(2)).sqrt();
            if odl > PROMIEN_KRAWEDZI_PX { continue; }
            if odciety([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]) { continue; }
            let glebokosc = pa.2 + (pb.2 - pa.2) * t;
            if let Some(g) = gl_sciany { if glebokosc > g + tol { continue; } } // zaslonieta przez sciane
            if naj.map(|n| odl < n.0).unwrap_or(true) {
                naj = Some((odl, si, nr, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]));
            }
        }
    }
    if let Some((_, si, nr, punkt)) = naj {
        return Some(Trafienie { punkt, normalna: [-d[0], -d[1], -d[2]], element: krawedz(&siatki[si], nr) });
    }
    let (t, n, si, ti) = sc?;
    let s = &siatki[si];
    let nr = s.sciana_trojkata.get(ti).copied().unwrap_or(0);
    if nr == 0 { return None; }
    Some(Trafienie { punkt: [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t], normalna: n, element: sciana(s, nr) })
}

/// Czy punkt modelu widac z kamery (nic go nie zaslania) - do rysowania podswietlonych krawedzi.
pub(super) fn widoczny(siatki: &[Siatka], k: &Kamera, p: [f64; 3]) -> bool { widoczny_bez(siatki, k, p, &|_| false) }

/// Jak `widoczny`, ale siatki z `pomin` nie zaslaniaja (np. bryly przezroczyste - przez nie mozna wskazywac).
pub(super) fn widoczny_bez(siatki: &[Siatka], k: &Kamera, p: [f64; 3], pomin: &dyn Fn(&Siatka) -> bool) -> bool {
    let (_, _, f) = k.baza();
    let cofniecie = k.odl * 4.0 + 1.0;
    let o = [p[0] - f[0] * cofniecie, p[1] - f[1] * cofniecie, p[2] - f[2] * cofniecie];
    match trojkat_bez(siatki, o, f, pomin) {
        Some((t, ..)) => t >= cofniecie - k.odl * 0.004,
        None => true,
    }
}
