//! Przycinanie szkicow (prosba uzytkownika 2026-11-29): elementy szkicow na tej samej plaszczyznie dziela sie
//! w punktach przeciec na kawalki; Ctrl+klik w oknie zaznacza kawalek, Delete usuwa - reszta zapisuje sie jako polilinie
//! (z lukami). Szkic, ktoremu zostaly kontury zamkniete i otwarte, dzieli sie na dwa (rdzen nie miesza ich w jednym).
use crate::szkice::{self, El, Seg, Szkic};
use std::f64::consts::TAU;

type P = [f64; 2];
const EPS: f64 = 1e-7;

fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
fn dl(a: P) -> f64 { a[0].hypot(a[1]) }
fn blisko(a: P, b: P) -> bool { dl(sub(a, b)) < 1e-6 }

/// Krzywa elementarna: odcinek albo luk (srodek, promien, kat poczatku, kat rozwarcia ze znakiem; okrag = TAU).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prym {
    Odc(P, P),
    Luk { c: P, r: f64, a0: f64, kat: f64 },
}

impl Prym {
    pub fn punkt(&self, t: f64) -> P {
        match *self {
            Prym::Odc(a, b) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            Prym::Luk { c, r, a0, kat } => { let f = a0 + kat * t; [c[0] + r * f.cos(), c[1] + r * f.sin()] }
        }
    }
    fn pelny(&self) -> bool { matches!(self, Prym::Luk { kat, .. } if (kat.abs() - TAU).abs() < 1e-9) }
    /// Parametr punktu lezacego na luku (None poza rozwarciem).
    fn t_luku(&self, p: P) -> Option<f64> {
        let Prym::Luk { c, a0, kat, .. } = *self else { return None };
        let mut d = (p[1] - c[1]).atan2(p[0] - c[0]) - a0;
        if kat < 0.0 { d = -d; }
        let d = d.rem_euclid(TAU);
        let t = d / kat.abs();
        if t <= 1.0 + 1e-9 { Some(t.min(1.0)) } else if (TAU - d) < 1e-9 { Some(0.0) } else { None }
    }
}

/// Luk przez trzy punkty.
fn luk3(a: P, m: P, b: P) -> Prym {
    let d = 2.0 * (a[0] * (m[1] - b[1]) + m[0] * (b[1] - a[1]) + b[0] * (a[1] - m[1]));
    if d.abs() < 1e-12 { return Prym::Odc(a, b); }
    let s = |p: P| p[0] * p[0] + p[1] * p[1];
    let c = [(s(a) * (m[1] - b[1]) + s(m) * (b[1] - a[1]) + s(b) * (a[1] - m[1])) / d, (s(a) * (b[0] - m[0]) + s(m) * (a[0] - b[0]) + s(b) * (m[0] - a[0])) / d];
    let kat = |p: P| (p[1] - c[1]).atan2(p[0] - c[0]);
    let (fa, fm, fb) = (kat(a), kat(m), kat(b));
    let (dm, db) = ((fm - fa).rem_euclid(TAU), (fb - fa).rem_euclid(TAU));
    Prym::Luk { c, r: dl(sub(a, c)), a0: fa, kat: if dm < db { db } else { db - TAU } }
}

/// Krzywe elementarne elementu szkicu.
pub fn prymitywy(e: &El) -> Vec<Prym> {
    match e {
        El::Okrag { c, r } => vec![Prym::Luk { c: *c, r: *r, a0: 0.0, kat: TAU }],
        El::Prostokat { a, b } => {
            let q = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
            (0..4).map(|i| Prym::Odc(q[i], q[(i + 1) % 4])).collect()
        }
        El::Polilinia { start, seg, zamknieta } => {
            let mut v = vec![];
            let mut p = *start;
            for s in seg {
                match s { Seg::Linia(k) => v.push(Prym::Odc(p, *k)), Seg::Luk(m, k) => v.push(luk3(p, *m, *k)) }
                p = s.koniec();
            }
            if *zamknieta && !blisko(p, *start) { v.push(Prym::Odc(p, *start)); }
            v
        }
    }
}

/// Parametry przeciec dwoch krzywych: (t na pierwszej, t na drugiej).
fn przeciecia(p: &Prym, q: &Prym) -> Vec<(f64, f64)> {
    let mut out = vec![];
    match (*p, *q) {
        (Prym::Odc(a, b), Prym::Odc(c, d)) => {
            let (r, s) = (sub(b, a), sub(d, c));
            let den = r[0] * s[1] - r[1] * s[0];
            if den.abs() > 1e-12 {
                let ac = sub(c, a);
                let (t, u) = ((ac[0] * s[1] - ac[1] * s[0]) / den, (ac[0] * r[1] - ac[1] * r[0]) / den);
                if (-EPS..=1.0 + EPS).contains(&t) && (-EPS..=1.0 + EPS).contains(&u) { out.push((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0))); }
            }
        }
        (Prym::Odc(a, b), Prym::Luk { c, r, .. }) => {
            let d = sub(b, a);
            let f = sub(a, c);
            let (qa, qb, qc) = (d[0] * d[0] + d[1] * d[1], 2.0 * (f[0] * d[0] + f[1] * d[1]), f[0] * f[0] + f[1] * f[1] - r * r);
            let delta = qb * qb - 4.0 * qa * qc;
            if qa > 1e-18 && delta >= -1e-12 {
                let sd = delta.max(0.0).sqrt();
                for t in [(-qb - sd) / (2.0 * qa), (-qb + sd) / (2.0 * qa)] {
                    if (-EPS..=1.0 + EPS).contains(&t) {
                        let t = t.clamp(0.0, 1.0);
                        if let Some(u) = q.t_luku(p.punkt(t)) { if !out.iter().any(|x: &(f64, f64)| (x.0 - t).abs() < 1e-9) { out.push((t, u)); } }
                    }
                }
            }
        }
        (Prym::Luk { .. }, Prym::Odc(..)) => out = przeciecia(q, p).into_iter().map(|(a, b)| (b, a)).collect(),
        (Prym::Luk { c: c1, r: r1, .. }, Prym::Luk { c: c2, r: r2, .. }) => {
            let d = dl(sub(c2, c1));
            if d > 1e-12 && d <= r1 + r2 + 1e-9 && d >= (r1 - r2).abs() - 1e-9 {
                let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
                let h = (r1 * r1 - a * a).max(0.0).sqrt();
                let e = [(c2[0] - c1[0]) / d, (c2[1] - c1[1]) / d];
                let m = [c1[0] + a * e[0], c1[1] + a * e[1]];
                for s in [-1.0, 1.0] {
                    let x = [m[0] - s * h * e[1], m[1] + s * h * e[0]];
                    if let (Some(t), Some(u)) = (p.t_luku(x), q.t_luku(x)) { if !out.iter().any(|y: &(f64, f64)| (y.0 - t).abs() < 1e-9) { out.push((t, u)); } }
                }
            }
        }
    }
    out
}

/// Kawalek krzywej miedzy kolejnymi przecieciami; `punkty` - do rysowania i wskazywania w oknie.
#[derive(Clone, Debug, PartialEq)]
pub struct Kawalek {
    pub szkic: String,
    /// numer krzywej elementarnej w szkicu (kolejno po elementach)
    pub prym: usize,
    pub t0: f64,
    pub t1: f64,
    pub punkty: Vec<P>,
}

impl Kawalek {
    pub fn ten_sam(&self, o: &Kawalek) -> bool { self.szkic == o.szkic && self.prym == o.prym && (self.t0 - o.t0).abs() < 1e-6 && (self.t1 - o.t1).abs() < 1e-6 }
}

fn prymy(s: &Szkic) -> Vec<Prym> { s.els.iter().flat_map(prymitywy).collect() }

/// Kawalki wszystkich szkicow; przeciecia liczone miedzy szkicami na tej samej plaszczyznie (i w obrebie szkicu).
pub fn kawalki(szk: &[Szkic]) -> Vec<Kawalek> {
    let wszystkie: Vec<(usize, usize, Prym)> = szk.iter().enumerate().flat_map(|(i, s)| prymy(s).into_iter().enumerate().map(move |(j, p)| (i, j, p))).collect();
    let mut out = vec![];
    for (k, &(i, j, p)) in wszystkie.iter().enumerate() {
        let mut ts = vec![];
        for (l, &(i2, _, q)) in wszystkie.iter().enumerate() {
            if l == k || szk[i2].n != szk[i].n || (szk[i2].wart - szk[i].wart).abs() > 1e-9 { continue; }
            ts.extend(przeciecia(&p, &q).into_iter().map(|x| x.0));
        }
        ts.sort_by(|a, b| a.total_cmp(b));
        ts.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        let pary: Vec<(f64, f64)> = if p.pelny() {
            // okrag: kawalki miedzy kolejnymi cieciami, ostatni zawija przez 0
            let ts: Vec<f64> = ts.into_iter().map(|t| if t >= 1.0 - 1e-9 { 0.0 } else { t }).collect::<Vec<_>>();
            let mut ts = ts; ts.sort_by(|a, b| a.total_cmp(b)); ts.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
            if ts.len() < 2 { let t = ts.first().copied().unwrap_or(0.0); vec![(t, t + 1.0)] }
            else { (0..ts.len()).map(|m| (ts[m], if m + 1 < ts.len() { ts[m + 1] } else { ts[0] + 1.0 })).collect() }
        } else {
            let mut c = vec![0.0];
            c.extend(ts.into_iter().filter(|t| *t > 1e-7 && *t < 1.0 - 1e-7));
            c.push(1.0);
            c.windows(2).map(|w| (w[0], w[1])).collect()
        };
        for (t0, t1) in pary {
            let n = if matches!(p, Prym::Odc(..)) { 1 } else { 24 };
            let punkty = (0..=n).map(|m| p.punkt(t0 + (t1 - t0) * m as f64 / n as f64)).collect();
            out.push(Kawalek { szkic: szk[i].nazwa.clone(), prym: j, t0, t1, punkty });
        }
    }
    out
}

/// Kontury zamkniete szkicu jako lamane (do sprawdzania, czy punkt lezy w szkicu, i podgladu wyciagniecia).
pub fn obrys(s: &Szkic) -> Vec<Vec<P>> {
    let mut out = vec![];
    for e in &s.els {
        let zam = match e { El::Polilinia { start, seg, zamknieta } => *zamknieta || seg.last().map(|x| blisko(x.koniec(), *start)).unwrap_or(false), _ => true };
        if !zam { continue; }
        let mut v = vec![];
        for p in prymitywy(e) {
            let n = if matches!(p, Prym::Odc(..)) { 1 } else { 32 };
            for m in 0..n { v.push(p.punkt(m as f64 / n as f64)); }
        }
        if v.len() >= 3 { out.push(v); }
    }
    out
}

/// Punkt wewnatrz szkicu (parzysta/nieparzysta liczba przeciec - kontur w konturze = otwor).
pub fn wewnatrz(s: &Szkic, p: P) -> bool {
    let mut w = false;
    for k in obrys(s) {
        for i in 0..k.len() {
            let (a, b) = (k[i], k[(i + 1) % k.len()]);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) { w = !w; }
        }
    }
    w
}

/// Krzywa kawalka: odcinek albo luk przez trzy punkty.
#[derive(Clone, Copy, Debug)]
enum Krzywa { Odc(P, P), Luk(P, P, P) }
impl Krzywa {
    fn a(&self) -> P { match *self { Krzywa::Odc(a, _) | Krzywa::Luk(a, _, _) => a } }
    fn b(&self) -> P { match *self { Krzywa::Odc(_, b) | Krzywa::Luk(_, _, b) => b } }
    fn odwroc(self) -> Krzywa { match self { Krzywa::Odc(a, b) => Krzywa::Odc(b, a), Krzywa::Luk(a, m, b) => Krzywa::Luk(b, m, a) } }
}

/// Sasiednie luki tego samego okregu - jeden luk (prosba 29.11: fragment okregu ma zostac jednym lukiem).
/// Luk przez 3 punkty: punkt posredni moze byc dowolnym punktem wewnatrz, wiec bierzemy styk lukow. Pelny okrag zostaje w dwoch.
fn scal_luki(start: P, seg: Vec<Seg>) -> Vec<Seg> {
    let mut out: Vec<Seg> = vec![];
    let mut pocz = start; // poczatek ostatniego segmentu w `out`
    let mut p = start;
    for s in seg {
        if let (Some(Seg::Luk(m1, e1)), Seg::Luk(m2, e2)) = (out.last().copied(), s) {
            let (l1, l2) = (luk3(pocz, m1, e1), luk3(e1, m2, e2));
            if let (Prym::Luk { c: c1, r: r1, kat: k1, .. }, Prym::Luk { c: c2, r: r2, kat: k2, .. }) = (l1, l2) {
                if blisko(c1, c2) && (r1 - r2).abs() < 1e-6 && k1.signum() == k2.signum() && !blisko(e2, pocz) && (k1 + k2).abs() < TAU - 1e-6 {
                    *out.last_mut().unwrap() = Seg::Luk(e1, e2);
                    p = e2;
                    continue;
                }
            }
        }
        pocz = p;
        p = s.koniec();
        out.push(s);
    }
    out
}

/// Zlozenie krzywych w polilinie (zamkniete, gdy koniec wraca do poczatku).
fn lancuchy(mut k: Vec<Krzywa>) -> Vec<El> {
    let mut out = vec![];
    while let Some(pierwsza) = k.pop() {
        let mut l = vec![pierwsza];
        loop {
            let kon = l.last().unwrap().b();
            if blisko(kon, l[0].a()) && l.len() > 1 { break; }
            match k.iter().position(|x| blisko(x.a(), kon) || blisko(x.b(), kon)) {
                Some(i) => { let x = k.remove(i); l.push(if blisko(x.a(), kon) { x } else { x.odwroc() }); }
                None => break,
            }
        }
        loop {
            let pocz = l[0].a();
            if blisko(pocz, l.last().unwrap().b()) && l.len() > 1 { break; }
            match k.iter().position(|x| blisko(x.b(), pocz) || blisko(x.a(), pocz)) {
                Some(i) => { let x = k.remove(i); l.insert(0, if blisko(x.b(), pocz) { x } else { x.odwroc() }); }
                None => break,
            }
        }
        let zamknieta = l.len() > 1 && blisko(l.last().unwrap().b(), l[0].a());
        let seg = l.iter().map(|x| match *x { Krzywa::Odc(_, b) => Seg::Linia(b), Krzywa::Luk(_, m, b) => Seg::Luk(m, b) }).collect();
        out.push(El::Polilinia { start: l[0].a(), seg: scal_luki(l[0].a(), seg), zamknieta });
    }
    out.reverse();
    out
}

/// Krzywe calego szkicu (pelny okrag w dwoch polowkach).
fn krzywe(s: &Szkic) -> Vec<Krzywa> {
    let mut v = vec![];
    for p in prymy(s) {
        match p {
            Prym::Odc(a, b) => v.push(Krzywa::Odc(a, b)),
            Prym::Luk { .. } => {
                let n = if p.pelny() { 2 } else { 1 };
                for m in 0..n {
                    let (a, b) = (m as f64 / n as f64, (m + 1) as f64 / n as f64);
                    v.push(Krzywa::Luk(p.punkt(a), p.punkt((a + b) / 2.0), p.punkt(b)));
                }
            }
        }
    }
    v
}

/// Szkice na jednej plaszczyznie zlozone w jeden (krzywe stykajace sie koncami - w lancuchy). Nazwa i plaszczyzna pierwszego.
pub fn scal(szk: &[Szkic]) -> Option<Szkic> {
    let s0 = szk.first()?;
    if szk.iter().any(|s| s.n != s0.n || (s.wart - s0.wart).abs() > 1e-9) { return None; }
    let mut s = s0.clone();
    s.els = lancuchy(szk.iter().flat_map(krzywe).collect());
    Some(s)
}

/// Czy szkic ma kontur zamkniety.
pub fn zamkniety(s: &Szkic) -> bool { !obrys(s).is_empty() }

/// Polaczenie szkicow `nazwy` w pierwszy z nich (pozostale znikaja razem z odcisnieciem). None, gdy nie leza na jednej plaszczyznie.
pub fn polacz(tekst: &str, nazwy: &[String]) -> Option<(String, String)> {
    let mut szk: Vec<Szkic> = szkice::wszystkie(tekst).into_iter().filter(|s| nazwy.contains(&s.nazwa)).collect();
    szk.sort_by_key(|s| s.linia);
    let s = scal(&szk)?;
    let mut t = szkice::podmien(tekst, &s);
    for x in &szk[1..] { t = szkice::usun(&t, &x.nazwa); }
    Some((t, s.nazwa))
}

/// Tekst modelu po usunieciu kawalkow `usun` (szkice bez zmian zostaja w swojej postaci).
pub fn przytnij(tekst: &str, usun: &[Kawalek]) -> String {
    let szk = szkice::wszystkie(tekst);
    let wszystkie = kawalki(&szk);
    let mut zmienione: Vec<Szkic> = vec![];
    let mut dodatkowe: Vec<(usize, String)> = vec![];
    for s in szk.iter().filter(|s| usun.iter().any(|u| u.szkic == s.nazwa)) {
        let pr = prymy(s);
        let mut krzywe = vec![];
        for k in wszystkie.iter().filter(|k| k.szkic == s.nazwa && !usun.iter().any(|u| u.ten_sam(k))) {
            let p = pr[k.prym];
            match p {
                Prym::Odc(..) => krzywe.push(Krzywa::Odc(p.punkt(k.t0), p.punkt(k.t1))),
                Prym::Luk { .. } => {
                    // pelny okrag (poczatek = koniec) w dwoch polowkach - luk przez 3 punkty musi miec rozne konce
                    let n = if (k.t1 - k.t0) > 1.0 - 1e-9 { 2 } else { 1 };
                    for m in 0..n {
                        let (a, b) = (k.t0 + (k.t1 - k.t0) * m as f64 / n as f64, k.t0 + (k.t1 - k.t0) * (m + 1) as f64 / n as f64);
                        krzywe.push(Krzywa::Luk(p.punkt(a), p.punkt((a + b) / 2.0), p.punkt(b)));
                    }
                }
            }
        }
        let els = lancuchy(krzywe);
        let (zam, otw): (Vec<El>, Vec<El>) = els.into_iter().partition(|e| matches!(e, El::Polilinia { zamknieta: true, .. }));
        let mut s2 = s.clone();
        if !zam.is_empty() && !otw.is_empty() {
            s2.els = zam;
            let s3 = Szkic { els: otw, ..s.clone() };
            let glowa = s.glowa.replacen(&format!("szkic {} ", s.nazwa), &format!("szkic {}_l ", s.nazwa), 1);
            dodatkowe.push((s.linia, format!("{glowa} {}", s3.tekst_el())));
        } else {
            s2.els = if zam.is_empty() { otw } else { zam };
        }
        zmienione.push(s2);
    }
    let mut t = szkice::podmien_wiele(tekst, &zmienione);
    // kawalki roznych szkicow, ktore razem tworza zamkniety obrys (np. luk okregu + reszta prostokata) - jeden szkic
    let otwarte: Vec<Szkic> = szkice::wszystkie(&t).into_iter().filter(|s| zmienione.iter().any(|z| z.nazwa == s.nazwa) && !zamkniety(s)).collect();
    if otwarte.len() >= 2 && dodatkowe.is_empty() {
        if let Some(s) = scal(&otwarte) {
            if zamkniety(&s) { if let Some((t2, _)) = polacz(&t, &otwarte.iter().map(|s| s.nazwa.clone()).collect::<Vec<_>>()) { t = t2; } }
        }
    }
    if dodatkowe.is_empty() { return t; }
    // dodatkowe szkice (kontury otwarte) zaraz za swoim szkicem
    let mut linie: Vec<String> = t.lines().map(|l| l.to_string()).collect();
    for (_, l) in dodatkowe.into_iter().rev() {
        let nazwa = l.split_whitespace().nth(1).unwrap_or("").trim_end_matches("_l").to_string();
        let i = linie.iter().position(|x| x.trim_start().starts_with(&format!("szkic {nazwa} "))).map(|i| i + 1).unwrap_or(linie.len());
        linie.insert(i, l);
    }
    let mut t = linie.join("\n");
    t.push('\n');
    t
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn punkt_w_szkicu_z_otworem() {
        let s = &szkice::wszystkie("szkic a na XY: prostokat 0,0 10,10 okrag 5,5 r=2\n")[0];
        assert!(wewnatrz(s, [1.0, 1.0]));
        assert!(!wewnatrz(s, [5.0, 5.0]), "w otworze");
        assert!(!wewnatrz(s, [11.0, 5.0]));
    }

    #[test]
    fn obrot_prostokata() {
        let mut e = El::Prostokat { a: [0.0, 0.0], b: [2.0, 1.0] };
        e.mapuj(&|p: P| [-p[1], p[0]]);
        assert!(matches!(e, El::Prostokat { .. }), "90 stopni - dalej prostokat");
        e.mapuj(&|p: P| { let (s, c) = 0.5f64.sin_cos(); [c * p[0] - s * p[1], s * p[0] + c * p[1]] });
        assert!(matches!(e, El::Polilinia { zamknieta: true, .. }));
    }

    #[test]
    fn luk_przez_trzy_punkty() {
        let l = luk3([1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]);
        let p = l.punkt(0.5);
        assert!((p[1] - 1.0).abs() < 1e-9, "{p:?}");
    }

    #[test]
    fn krzyzujace_odcinki_cztery_kawalki() {
        let t = "szkic a na XY: polilinia 0,0 10,10\nszkic b na XY: polilinia 0,10 10,0\n";
        let k = kawalki(&szkice::wszystkie(t));
        assert_eq!(k.len(), 4);
        // usuniecie jednego ramienia: zostaje 3/4 krzyza
        let u: Vec<Kawalek> = k.iter().filter(|x| x.szkic == "a" && x.t0 == 0.0).cloned().collect();
        let n = przytnij(t, &u);
        assert!(n.contains("szkic a na XY: polilinia 5,5 10,10"), "{n}");
    }

    #[test]
    fn okrag_przeciety_prostokatem() {
        let t = "szkic p na XY: prostokat 0,0 10,10\nszkic o na XY: okrag 10,5 r=3\n";
        let k = kawalki(&szkice::wszystkie(t));
        assert_eq!(k.iter().filter(|x| x.szkic == "o").count(), 2, "okrag w dwoch kawalkach");
        assert_eq!(k.iter().filter(|x| x.szkic == "p").count(), 6, "prawy bok w trzech kawalkach");
        // usun luk okregu wewnatrz prostokata -> zostaje luk na zewnatrz (otwarty)
        let wewn: Vec<Kawalek> = k.iter().filter(|x| x.szkic == "o" && x.punkty.iter().all(|p| p[0] <= 10.0 + 1e-9)).cloned().collect();
        assert_eq!(wewn.len(), 1);
        let n = przytnij(t, &wewn);
        assert!(n.contains("szkic o na XY: polilinia") && n.contains(" luk "), "{n}");
        assert!(!n.contains("zamknieta\nszkic o"), "{n}");
    }

    #[test]
    fn przyciecie_okregu_i_prostokata_daje_jeden_zamkniety() {
        let t = "szkic p na XY: prostokat 0,0 10,10\nszkic o na XY: okrag 10,5 r=3\n";
        let szk = szkice::wszystkie(t);
        let k = kawalki(&szk);
        // usun luk okregu wewnatrz prostokata i kawalek prawego boku wewnatrz okregu
        let u: Vec<Kawalek> = k.iter().filter(|x| (x.szkic == "o" && x.punkty.iter().all(|p| p[0] <= 10.0 + 1e-9))
            || (x.szkic == "p" && x.punkty.iter().all(|p| (p[0] - 10.0).abs() < 1e-9 && p[1] > 2.0 - 1e-9 && p[1] < 8.0 + 1e-9))).cloned().collect();
        assert_eq!(u.len(), 2);
        let n = przytnij(t, &u);
        let s = szkice::wszystkie(&n);
        assert_eq!(s.len(), 1, "{n}");
        assert!(zamkniety(&s[0]), "{n}");
        assert!(wewnatrz(&s[0], [11.0, 5.0]) && wewnatrz(&s[0], [5.0, 5.0]));
    }

    #[test]
    fn polaczenie_dwoch_otwartych() {
        let t = "szkic szkic1 na XY: polilinia 30,18 30,20 0,20 0,0 30,0 30,2\nszkic szkic2 na XY: polilinia 30,2 luk 38,10 30,18\n";
        let (n, nazwa) = polacz(t, &["szkic1".into(), "szkic2".into()]).unwrap();
        assert_eq!(nazwa, "szkic1");
        println!("WYNIK_POLACZENIA:{n}");
        let s = szkice::wszystkie(&n);
        assert_eq!(s.len(), 1, "{n}");
        assert!(zamkniety(&s[0]) && wewnatrz(&s[0], [35.0, 10.0]), "{n}");
    }

    #[test]
    fn fragment_okregu_jednym_lukiem() {
        // maly prostokat zjada kawalek okregu: zostaje luk ok. 300 stopni - jeden `luk`, nie dwa
        let t = "szkic o na XY: okrag 0,0 r=10\nszkic p na XY: prostokat 8,-2 14,2\n";
        let k = kawalki(&szkice::wszystkie(t));
        let u: Vec<Kawalek> = k.iter().filter(|x| x.szkic == "o" && x.punkty.iter().all(|p| p[0] > 9.0)).cloned().collect();
        assert_eq!(u.len(), 1);
        let n = przytnij(t, &u);
        let l = n.lines().find(|l| l.starts_with("szkic o ")).unwrap();
        assert_eq!(l.matches(" luk ").count(), 1, "{l}");
        let s = scal_luki([1.0, 0.0], vec![Seg::Luk([0.7071067811865476, 0.7071067811865476], [0.0, 1.0]), Seg::Luk([-0.7071067811865476, 0.7071067811865476], [-1.0, 0.0])]);
        assert_eq!(s.len(), 1, "dwie cwiartki = jeden luk");
    }

    #[test]
    fn mieszane_kontury_w_dwoch_szkicach() {
        let t = "szkic a na XY: prostokat 0,0 10,10 polilinia 20,0 30,0\nszkic c na XY: polilinia 25,-5 25,5\n";
        let k = kawalki(&szkice::wszystkie(t));
        let u: Vec<Kawalek> = k.iter().filter(|x| x.szkic == "a" && x.punkty[0] == [20.0, 0.0]).cloned().collect();
        let n = przytnij(t, &u);
        assert!(n.contains("szkic a na XY: polilinia") && n.contains("zamknieta"), "{n}");
        assert!(n.contains("szkic a_l na XY: polilinia 25,0 30,0"), "{n}");
    }
}
