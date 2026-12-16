//! Wybor krawedzi i scian WYLACZNIE regulami geometrycznymi (nigdy numerem).

use crate::przebudowa::Silnik;
use crate::skladnia::*;
use crate::wektor::dot;
use crate::wyr::oblicz;
use occt::{InfoKrawedzi, InfoSciany, Ksztalt, TypKrawedzi, TypSciany};

pub const TOL: f64 = 1e-4;
const TOL_KAT: f64 = 1e-6;

fn koncowki(e: &InfoKrawedzi) -> Option<[[f64; 3]; 2]> {
    if e.typ != TypKrawedzi::Linia {
        return None;
    }
    let h = e.dlugosc / 2.0;
    let m = e.srodek;
    let d = e.kierunek;
    Some([[m[0] - d[0] * h, m[1] - d[1] * h, m[2] - d[2] * h], [m[0] + d[0] * h, m[1] + d[1] * h, m[2] + d[2] * h]])
}
fn w_pudelku(p: [f64; 3], min: [f64; 3], max: [f64; 3]) -> bool {
    (0..3).all(|i| p[i] >= min[i] - TOL && p[i] <= max[i] + TOL)
}

fn porownaj(min: f64, max: f64, por: Por, v: f64) -> bool {
    match por {
        Por::Rowne => (min - v).abs() <= TOL && (max - v).abs() <= TOL,
        Por::Wieksze => min > v + TOL * 0.5,
        Por::Mniejsze => max < v - TOL * 0.5,
        Por::WiekszeRowne => min >= v - TOL,
        Por::MniejszeRowne => max <= v + TOL,
    }
}

/// krawedz lezy na plaszczyznie sciany `f` albo dotyka jej (jeden koniec odcinka na sciance)
pub fn krawedz_na_scianie(e: &InfoKrawedzi, f: &InfoSciany) -> bool {
    if f.typ != TypSciany::Plaszczyzna {
        return false;
    }
    let n = f.normalna;
    let d = dot(n, f.srodek);
    let odl = |p: [f64; 3]| dot(n, p) - d;
    if let Some(k) = koncowki(e) {
        let a = odl(k[0]).abs() <= TOL && w_pudelku(k[0], f.min, f.max);
        let b = odl(k[1]).abs() <= TOL && w_pudelku(k[1], f.min, f.max);
        return a || b;
    }
    match e.typ {
        TypKrawedzi::Okrag | TypKrawedzi::Luk => dot(n, e.kierunek).abs() > 1.0 - TOL_KAT && odl(e.srodek).abs() <= TOL && w_pudelku(e.srodek, f.min, f.max),
        _ => {
            // inna krzywa: caly lezy w plaszczyznie (bbox plaski wzdluz normalnej)
            let w = (0..3).map(|i| (e.max[i] - e.min[i]) * n[i].abs()).sum::<f64>();
            w <= TOL && odl(e.srodek).abs() <= TOL && w_pudelku(e.srodek, f.min, f.max)
        }
    }
}

fn nazwa_kier(k: Kier) -> &'static str {
    match k {
        Kier::Gora => "gora",
        Kier::Dol => "dol",
        Kier::Lewa => "lewa",
        Kier::Prawa => "prawa",
        Kier::Przod => "przod",
        Kier::Tyl => "tyl",
    }
}

impl Silnik<'_> {
    /// numery (1..) scian wskazanych odwolaniem `bryla.gora` / `bryla.sciana(...)`
    pub(crate) fn sciany_odn(&self, o: &Odn) -> Result<Vec<usize>, String> {
        let b = self.bryla(&o.bryla)?;
        match &o.wybor {
            Wybor::Kier(k) => self.sciany_kierunkowe(b, *k, &o.bryla),
            Wybor::Reguly(r) => self.wybierz_sciany(b, r, Some(&o.bryla)),
        }
    }

    pub(crate) fn sciany_kierunkowe(&self, b: &Ksztalt, k: Kier, nazwa: &str) -> Result<Vec<usize>, String> {
        let (os, znak) = k.os_znak();
        let i = os.idx();
        let sc = b.sciany()?;
        let mut kand: Vec<(usize, f64)> = vec![];
        for (j, s) in sc.iter().enumerate() {
            if s.typ == TypSciany::Plaszczyzna && s.normalna[i] * znak > 1.0 - TOL_KAT {
                kand.push((j + 1, s.srodek[i]));
            }
        }
        if kand.is_empty() {
            return Err(format!("bryła '{}' nie ma ściany płaskiej o normalnej skierowanej '{}'", nazwa, nazwa_kier(k)));
        }
        let ekstrem = kand.iter().map(|x| x.1 * znak).fold(f64::NEG_INFINITY, f64::max);
        Ok(kand.into_iter().filter(|x| (x.1 * znak - ekstrem).abs() <= TOL).map(|x| x.0).collect())
    }

    pub(crate) fn wybierz_sciany(&self, b: &Ksztalt, reguly: &[Regula], nazwa_b: Option<&str>) -> Result<Vec<usize>, String> {
        if let [Regula::Lub(grupy)] = reguly {
            let mut w: Vec<usize> = vec![];
            for (i, g) in grupy.iter().enumerate() {
                let x = self.wybierz_sciany(b, g, nazwa_b).map_err(|e| format!("grupa {} reguł (po średniku): {e}", i + 1))?;
                for k in x { if !w.contains(&k) { w.push(k); } }
            }
            w.sort();
            return Ok(w);
        }
        let sc = b.sciany()?;
        let mut wynik = vec![];
        // wstepnie rozwiaz odwolania "na"
        let mut na_zbiory: Vec<(usize, Vec<usize>)> = vec![];
        for (ri, r) in reguly.iter().enumerate() {
            if let Regula::Na(o) = r {
                na_zbiory.push((ri, self.sciany_odn(o)?));
            }
        }
        for (j, s) in sc.iter().enumerate() {
            let mut ok = true;
            for (ri, r) in reguly.iter().enumerate() {
                ok = ok
                    && match r {
                        Regula::Wszystkie => true,
                        Regula::Na(o) => {
                            let zb = &na_zbiory.iter().find(|x| x.0 == ri).unwrap().1;
                            if Some(o.bryla.as_str()) == nazwa_b {
                                zb.contains(&(j + 1))
                            } else {
                                let cel = self.bryla(&o.bryla)?.sciany()?;
                                zb.iter().any(|&k| {
                                    let c = &cel[k - 1];
                                    c.typ == TypSciany::Plaszczyzna && s.typ == TypSciany::Plaszczyzna && dot(c.normalna, s.normalna).abs() > 1.0 - TOL_KAT && (dot(c.normalna, c.srodek) - dot(c.normalna, s.srodek) * dot(c.normalna, s.normalna).signum()).abs() <= TOL
                                })
                            }
                        }
                        Regula::Normalna(os, znak) => {
                            s.typ == TypSciany::Plaszczyzna && {
                                let d = s.normalna[os.idx()];
                                match znak {
                                    None => d.abs() > 1.0 - TOL_KAT,
                                    Some(z) => d * z > 1.0 - TOL_KAT,
                                }
                            }
                        }
                        Regula::Wsp(os, por, w) => porownaj(s.min[os.idx()], s.max[os.idx()], *por, self.liczba(w)?),
                        Regula::ZCechy(n) => {
                            let id = self.id_cechy(n)?;
                            s.tagi.contains(&id)
                        }
                        Regula::Plaskie => s.typ == TypSciany::Plaszczyzna,
                        Regula::Walcowe => s.typ == TypSciany::Walec,
                        Regula::Promien(w) => {
                            let r = self.liczba(w)?;
                            matches!(s.typ, TypSciany::Walec | TypSciany::Kula) && (s.promien - r).abs() <= TOL
                        }
                        Regula::Wewnatrz(a, c) => {
                            let (a, c) = (self.pkt3(a)?, self.pkt3(c)?);
                            (0..3).all(|i| s.min[i] >= a[i].min(c[i]) - TOL && s.max[i] <= a[i].max(c[i]) + TOL)
                        }
                        Regula::Zawiera(p) => b.sciana_zawiera(j + 1, self.pkt3(p)?),
                        Regula::Lub(_) => return Err("średnik (albo) tylko między całymi grupami reguł".into()),
                        Regula::Rownolegle(_) | Regula::Prostopadle(_) | Regula::Okragle | Regula::Proste | Regula::Luki => {
                            return Err("ta reguła dotyczy krawędzi, nie ścian (dla ścian użyj: normalna, płaskie, walcowe, na, z=..., z cechy)".into())
                        }
                    };
                if !ok {
                    break;
                }
            }
            if ok {
                wynik.push(j + 1);
            }
        }
        if wynik.is_empty() {
            return Err("reguły nie wybrały żadnej ściany".into());
        }
        Ok(wynik)
    }

    pub(crate) fn wybierz_krawedzie(&self, b: &Ksztalt, nazwa_b: &str, reguly: &[Regula]) -> Result<Vec<i32>, String> {
        if let [Regula::Lub(grupy)] = reguly {
            let mut w: Vec<i32> = vec![];
            for (i, g) in grupy.iter().enumerate() {
                let x = self.wybierz_krawedzie(b, nazwa_b, g).map_err(|e| format!("grupa {} reguł (po średniku): {e}", i + 1))?;
                for k in x { if !w.contains(&k) { w.push(k); } }
            }
            w.sort();
            return Ok(w);
        }
        let kr = b.krawedzie()?;
        let mut na_zbiory: Vec<(usize, Vec<InfoSciany>)> = vec![];
        for (ri, r) in reguly.iter().enumerate() {
            if let Regula::Na(o) = r {
                let idx = self.sciany_odn(o)?;
                let wszystkie = self.bryla(&o.bryla)?.sciany()?;
                na_zbiory.push((ri, idx.iter().map(|&k| wszystkie[k - 1].clone()).collect()));
            }
        }
        let _ = nazwa_b;
        let mut wynik = vec![];
        for (j, e) in kr.iter().enumerate() {
            let mut ok = true;
            for (ri, r) in reguly.iter().enumerate() {
                ok = ok
                    && match r {
                        Regula::Wszystkie => true,
                        Regula::Rownolegle(os) => e.typ == TypKrawedzi::Linia && e.kierunek[os.idx()].abs() > 1.0 - TOL_KAT,
                        Regula::Prostopadle(os) => e.typ == TypKrawedzi::Linia && e.kierunek[os.idx()].abs() < TOL_KAT,
                        Regula::Na(_) => {
                            let zb = &na_zbiory.iter().find(|x| x.0 == ri).unwrap().1;
                            zb.iter().any(|f| krawedz_na_scianie(e, f))
                        }
                        Regula::Wsp(os, por, w) => porownaj(e.min[os.idx()], e.max[os.idx()], *por, self.liczba(w)?),
                        Regula::ZCechy(n) => {
                            let id = self.id_cechy(n)?;
                            e.tagi.contains(&id)
                        }
                        Regula::Okragle => matches!(e.typ, TypKrawedzi::Okrag | TypKrawedzi::Luk),
                        Regula::Proste => e.typ == TypKrawedzi::Linia,
                        Regula::Luki => e.typ == TypKrawedzi::Luk,
                        Regula::Promien(w) => {
                            let r = self.liczba(w)?;
                            matches!(e.typ, TypKrawedzi::Okrag | TypKrawedzi::Luk) && (e.promien - r).abs() <= TOL
                        }
                        Regula::Wewnatrz(a, c) => {
                            let (a, c) = (self.pkt3(a)?, self.pkt3(c)?);
                            (0..3).all(|i| e.min[i] >= a[i].min(c[i]) - TOL && e.max[i] <= a[i].max(c[i]) + TOL)
                        }
                        Regula::Lub(_) => return Err("średnik (albo) tylko między całymi grupami reguł".into()),
                        Regula::Normalna(..) | Regula::Plaskie | Regula::Walcowe | Regula::Zawiera(_) => return Err("ta reguła dotyczy ścian, nie krawędzi (dla krawędzi użyj: równolegle, prostopadle, okrągłe, proste, na, z=..., z cechy)".into()),
                    };
                if !ok {
                    break;
                }
            }
            if ok {
                wynik.push(j as i32 + 1);
            }
        }
        if wynik.is_empty() {
            return Err("reguły nie wybrały żadnej krawędzi - nie zaokrąglam 'cokolwiek'. Sprawdź reguły (np. położenie, kierunek, nazwa cechy)".into());
        }
        Ok(wynik)
    }
}

#[allow(dead_code)]
fn _uzyj() {
    let _ = oblicz;
}
