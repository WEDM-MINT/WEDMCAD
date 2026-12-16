//! Narysowane szkice w tekscie `.bryla` (edycja z okna, prosba uzytkownika 2026-11-29): odczyt linii
//! `szkic NAZWA na XY|XZ|YZ [x|y|z=W]: element element ...` (okrag, prostokat, polilinia z lukami `luk xm,ym xk,yk`),
//! przesuniecie, zmiana wymiarow, usuniecie (razem z `odcisnij NAZWA na ...`). Tylko liczby - szkic ze wzorami zmienia agent.
//! Przycinanie w miejscach przeciec: `przycinanie.rs`.
use crate::reguly::liczba;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Linia([f64; 2]),
    /// luk przez punkt posredni do koncowego
    Luk([f64; 2], [f64; 2]),
}

#[derive(Clone, Debug, PartialEq)]
pub enum El {
    Okrag { c: [f64; 2], r: f64 },
    Prostokat { a: [f64; 2], b: [f64; 2] },
    Polilinia { start: [f64; 2], seg: Vec<Seg>, zamknieta: bool },
}

/// Szkic: numer linii, poczatek linii do dwukropka wlacznie, plaszczyzna, elementy.
#[derive(Clone, Debug, PartialEq)]
pub struct Szkic {
    pub nazwa: String,
    pub linia: usize,
    pub glowa: String,
    /// os normalnej (0 x, 1 y, 2 z), osie wspolrzednych szkicu, polozenie plaszczyzny
    pub n: usize,
    pub a: usize,
    pub b: usize,
    pub wart: f64,
    pub els: Vec<El>,
}

fn pt(s: &str) -> Option<[f64; 2]> {
    let (x, y) = s.split_once(',')?;
    Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
}

const SLOWA: [&str; 3] = ["okrag", "prostokat", "polilinia"];

/// Elementy z tekstu po dwukropku; None, gdy jest cos, czego okno nie umie (wzory, szyk, `wyb`).
pub fn elementy(t: &str) -> Option<Vec<El>> {
    let w: Vec<&str> = t.split_whitespace().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < w.len() {
        match w[i] {
            "okrag" => {
                let c = pt(w.get(i + 1)?)?;
                let x = w.get(i + 2)?;
                let r = if let Some(v) = x.strip_prefix("r=") { v.parse().ok()? } else { x.strip_prefix("d=")?.parse::<f64>().ok()? / 2.0 };
                out.push(El::Okrag { c, r });
                i += 3;
            }
            "prostokat" => { out.push(El::Prostokat { a: pt(w.get(i + 1)?)?, b: pt(w.get(i + 2)?)? }); i += 3; }
            "polilinia" => {
                let start = pt(w.get(i + 1)?)?;
                let mut seg = vec![];
                let mut zamknieta = false;
                i += 2;
                while i < w.len() && !SLOWA.contains(&w[i]) {
                    match w[i] {
                        "zamknieta" => { zamknieta = true; i += 1; }
                        "luk" => { seg.push(Seg::Luk(pt(w.get(i + 1)?)?, pt(w.get(i + 2)?)?)); i += 3; }
                        x => { seg.push(Seg::Linia(pt(x)?)); i += 1; }
                    }
                }
                out.push(El::Polilinia { start, seg, zamknieta });
            }
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

fn p(v: [f64; 2]) -> String { format!("{},{}", liczba(v[0]), liczba(v[1])) }

impl Seg {
    pub fn koniec(&self) -> [f64; 2] { match self { Seg::Linia(k) | Seg::Luk(_, k) => *k } }
}

impl El {
    pub fn tekst(&self) -> String {
        match self {
            El::Okrag { c, r } => format!("okrag {} r={}", p(*c), liczba(*r)),
            El::Prostokat { a, b } => format!("prostokat {} {}", p(*a), p(*b)),
            El::Polilinia { start, seg, zamknieta } => {
                let mut t = format!("polilinia {}", p(*start));
                for s in seg {
                    match s { Seg::Linia(k) => t.push_str(&format!(" {}", p(*k))), Seg::Luk(m, k) => t.push_str(&format!(" luk {} {}", p(*m), p(*k))) }
                }
                if *zamknieta { t.push_str(" zamknieta"); }
                t
            }
        }
    }
    pub fn przesun(&mut self, d: [f64; 2]) {
        let m = |q: &mut [f64; 2]| { q[0] += d[0]; q[1] += d[1]; };
        match self {
            El::Okrag { c, .. } => m(c),
            El::Prostokat { a, b } => { m(a); m(b); }
            El::Polilinia { start, seg, .. } => {
                m(start);
                for s in seg { match s { Seg::Linia(k) => m(k), Seg::Luk(a, k) => { m(a); m(k); } } }
            }
        }
    }
    /// Przeksztalcenie punktow (obrot): prostokat, ktory przestaje byc rownolegly do osi, staje sie polilinia.
    pub fn mapuj(&mut self, f: &dyn Fn([f64; 2]) -> [f64; 2]) {
        match self {
            El::Okrag { c, .. } => *c = f(*c),
            El::Prostokat { a, b } => {
                let q = [*a, [b[0], a[1]], *b, [a[0], b[1]]].map(f);
                let os = (q[0][0] - q[1][0]).abs() < 1e-9 || (q[0][1] - q[1][1]).abs() < 1e-9;
                if os { *a = q[0]; *b = q[2]; }
                else { *self = El::Polilinia { start: q[0], seg: vec![Seg::Linia(q[1]), Seg::Linia(q[2]), Seg::Linia(q[3])], zamknieta: true }; }
            }
            El::Polilinia { start, seg, .. } => {
                *start = f(*start);
                for s in seg { match s { Seg::Linia(k) => *k = f(*k), Seg::Luk(m, k) => { *m = f(*m); *k = f(*k); } } }
            }
        }
    }
    /// Wymiary do pokazania i zmiany: (nazwa, wartosc).
    pub fn wymiary(&self) -> Vec<(&'static str, f64)> {
        match self {
            El::Okrag { r, .. } => vec![("średnica", 2.0 * r)],
            El::Prostokat { a, b } => vec![("szerokość", (b[0] - a[0]).abs()), ("wysokość", (b[1] - a[1]).abs())],
            El::Polilinia { .. } => vec![],
        }
    }
    /// Zmiana wymiaru nr `i`: okrag od srodka, prostokat od lewego dolnego naroznika.
    pub fn ustaw(&mut self, i: usize, v: f64) {
        match self {
            El::Okrag { r, .. } => *r = v / 2.0,
            El::Prostokat { a, b } => {
                let (x0, y0) = (a[0].min(b[0]), a[1].min(b[1]));
                let (w, h) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
                let (w, h) = if i == 0 { (v, h) } else { (w, v) };
                *a = [x0, y0];
                *b = [x0 + w, y0 + h];
            }
            El::Polilinia { .. } => {}
        }
    }
}

impl Szkic {
    pub fn tekst_el(&self) -> String { self.els.iter().map(|e| e.tekst()).collect::<Vec<_>>().join(" ") }
    pub fn przesun(&mut self, d: [f64; 2]) { self.els.iter_mut().for_each(|e| e.przesun(d)); }
    /// Normalna plaszczyzny jak w `docs/FORMAT.md`: XY +Z, XZ -Y, YZ +X.
    pub fn normalna(&self) -> [f64; 3] { match self.n { 2 => [0.0, 0.0, 1.0], 1 => [0.0, -1.0, 0.0], _ => [1.0, 0.0, 0.0] } }
}

/// Wszystkie szkice z plaszczyzna osiowa i elementami, ktore okno umie czytac.
pub fn wszystkie(tekst: &str) -> Vec<Szkic> {
    tekst.lines().enumerate().filter_map(|(i, l)| {
        let t = l.trim();
        let r = t.strip_prefix("szkic ")?;
        let (glowa, el) = r.split_once(':')?;
        let mut w = glowa.split_whitespace();
        let nazwa = w.next()?.to_string();
        if w.next() != Some("na") { return None; }
        let (n, a, b) = match w.next()? { "XY" => (2, 0, 1), "XZ" => (1, 0, 2), "YZ" => (0, 1, 2), _ => return None };
        let wart = match w.next() { None => 0.0, Some(x) => x.strip_prefix(["x=", "y=", "z="][n])?.parse().ok()? };
        if w.next().is_some() { return None; }
        let els = elementy(el)?;
        Some(Szkic { nazwa, linia: i, glowa: l[..l.find(':')? + 1].to_string(), n, a, b, wart, els })
    }).collect()
}

/// Szkic o nazwie `nazwa`.
pub fn znajdz(tekst: &str, nazwa: &str) -> Option<Szkic> { wszystkie(tekst).into_iter().find(|s| s.nazwa == nazwa) }

/// Tekst modelu z podmienionymi liniami szkicow (szkic bez elementow - linia usunieta razem z odcisnieciem).
pub fn podmien_wiele(tekst: &str, szk: &[Szkic]) -> String {
    let mut v: Vec<Option<String>> = tekst.lines().map(|x| Some(x.to_string())).collect();
    let mut puste = vec![];
    for s in szk {
        if s.els.is_empty() { puste.push(s.nazwa.clone()); if let Some(l) = v.get_mut(s.linia) { *l = None; } }
        else if let Some(l) = v.get_mut(s.linia) { *l = Some(format!("{} {}", s.glowa, s.tekst_el())); }
    }
    let mut t: String = v.into_iter().flatten().collect::<Vec<_>>().join("\n");
    t.push('\n');
    for n in puste { t = usun(&t, &n); }
    t
}

pub fn podmien(tekst: &str, s: &Szkic) -> String { podmien_wiele(tekst, std::slice::from_ref(s)) }

/// Tekst modelu bez szkicu `nazwa` i bez krokow `odcisnij nazwa na ...`.
pub fn usun(tekst: &str, nazwa: &str) -> String {
    let szk = format!("szkic {nazwa} ");
    let odc = format!("odcisnij {nazwa} ");
    let mut t: String = tekst.lines().filter(|l| { let x = l.trim_start(); !x.starts_with(&szk) && !x.starts_with(&odc) }).collect::<Vec<_>>().join("\n");
    t.push('\n');
    t
}

#[cfg(test)]
mod testy {
    use super::*;
    const M: &str = "a = 1\nszkic szkic1 na XZ y=5: okrag 2,3 r=4\nodcisnij szkic1 na k\nszkic szkic2 na XY: prostokat 0,0 10,4\n";

    #[test]
    fn odczyt_i_zapis() {
        let s = znajdz(M, "szkic1").unwrap();
        assert_eq!((s.n, s.a, s.b, s.wart), (1, 0, 2, 5.0));
        assert_eq!(s.els, vec![El::Okrag { c: [2.0, 3.0], r: 4.0 }]);
        let mut s2 = znajdz(M, "szkic2").unwrap();
        s2.els[0].ustaw(0, 6.0);
        s2.przesun([1.0, 1.0]);
        assert!(podmien(M, &s2).contains("szkic szkic2 na XY: prostokat 1,1 7,5\n"));
    }

    #[test]
    fn usuniecie_z_odcisnieciem() {
        let t = usun(M, "szkic1");
        assert!(!t.contains("szkic1"));
        assert!(t.contains("szkic2"));
        let mut s = znajdz(M, "szkic1").unwrap();
        s.els.clear();
        assert!(!podmien(M, &s).contains("szkic1"));
    }

    #[test]
    fn polilinia_z_lukiem_i_kilka_elementow() {
        let t = "polilinia 0,0 1.5,0 luk 2,1 1.5,2 zamknieta okrag 5,5 r=1";
        let e = elementy(t).unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(e.iter().map(|x| x.tekst()).collect::<Vec<_>>().join(" "), t);
        assert!(elementy("okrag a,b r=2").is_none(), "wzory - nie dla okna");
    }
}
