//! Licowanie przy ciagnieciu sciany (prosba uzytkownika 2026-11-29): oprocz skoku 0,5 / 0,1 mm strzalka przyciaga
//! do polozen, w ktorych ciagnieta sciana licuje sie z inna, juz istniejaca:
//! - sciana plaska: kazda inna plaska sciana rownolegla (dowolnej bryly) - ta sama plaszczyzna po odsunieciu;
//! - sciana walcowa: walec wspolosiowy (ten sam promien) albo plaska sciana rownolegla do osi (walec styczny do niej).
//! Uzywa `sciana.rs` (ciagniecie i podswietlenie sciany docelowej).
use super::sciana::Kier;
use crate::siatka::Siatka;
use crate::wektor::{dot, sub};

/// Polozenie licowania: odleglosc odsuniecia [mm] (jak wartosc strzalki) i sciana docelowa (bryla, numer).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lico {
    pub(super) d: f64,
    pub(super) bryla: String,
    pub(super) numer: u32,
}

fn f64v(p: [f32; 3]) -> [f64; 3] { [p[0] as f64, p[1] as f64, p[2] as f64] }
fn prost(v: [f64; 3], a: [f64; 3]) -> [f64; 3] { let k = dot(v, a); [v[0] - a[0] * k, v[1] - a[1] * k, v[2] - a[2] * k] }

/// Trojkaty sciany `numer` z siatki.
pub(super) fn trojkaty(s: &Siatka, numer: u32) -> Vec<[[f64; 3]; 3]> {
    s.trojkaty.iter().zip(&s.sciana_trojkata).filter(|(_, n)| **n == numer).map(|(t, _)| t.map(f64v)).collect()
}

/// Polozenia licowania dla ciagnietej sciany o kierunku `kier`, przechodzacej przez punkt `na`.
/// `pomin` - ciagniete sciany (bryla, numer), z nimi sie nie licuje.
pub(super) fn kandydaci(kier: &Kier, na: [f64; 3], siatki: &[Siatka], pomin: &[(String, u32)]) -> Vec<Lico> {
    let mut w = vec![];
    for s in siatki.iter().filter(|s| !s.szkic) {
        for (i, o) in s.opisy_scian.iter().enumerate() {
            let numer = i as u32 + 1;
            if pomin.iter().any(|(b, n)| *b == s.nazwa && *n == numer) { continue; }
            let d = match (*kier, o.typ.as_str()) {
                // ta sama plaszczyzna (normalna zgodna albo przeciwna)
                (Kier::Stala(n), "plaszczyzna") if dot(o.kierunek, n).abs() > 1.0 - 1e-6 => Some(dot(sub(o.srodek, na), n)),
                // walec styczny do plaskiej sciany rownoleglej do osi
                (Kier::Walec { srodek, os, r, znak }, "plaszczyzna") if dot(o.kierunek, os).abs() < 1e-6 => {
                    Some((dot(sub(o.srodek, srodek), o.kierunek).abs() - r) * znak)
                }
                // walec wspolosiowy
                (Kier::Walec { srodek, os, r, znak }, "walec") if dot(o.kierunek, os).abs() > 1.0 - 1e-6 => {
                    match Kier::walec(o.kierunek, o.promien, &trojkaty(s, numer)) {
                        Some(Kier::Walec { srodek: s2, .. }) if dot(prost(sub(s2, srodek), os), prost(sub(s2, srodek), os)).sqrt() < 1e-3 => Some((o.promien - r) * znak),
                        _ => None,
                    }
                }
                _ => None,
            };
            let Some(d) = d else { continue };
            if d.abs() < 1e-6 { continue; }
            if let Kier::Walec { r, znak, .. } = *kier { if r + znak * d <= 1e-6 { continue; } } // promien musi zostac dodatni
            w.push(Lico { d, bryla: s.nazwa.clone(), numer });
        }
    }
    w
}

/// Najblizsze polozenie licowania do surowej wartosci `v`, gdy blizej niz `prog` [mm].
pub(super) fn najblizsze(v: f64, lica: &[Lico], prog: f64) -> Option<&Lico> {
    lica.iter().filter(|l| (l.d - v).abs() <= prog).min_by(|a, b| (a.d - v).abs().total_cmp(&(b.d - v).abs()))
}

#[cfg(test)]
mod testy {
    use super::*;
    use projekt::elementy::Opis;

    fn sciana(typ: &str, srodek: [f64; 3], kierunek: [f64; 3], promien: f64) -> Opis {
        Opis { typ: typ.into(), srodek, kierunek, promien, miara: 1.0, min: srodek, max: srodek }
    }
    fn siatka(nazwa: &str, opisy: Vec<Opis>, trojkaty: Vec<[[f32; 3]; 3]>, sciana_trojkata: Vec<u32>) -> Siatka {
        Siatka { nazwa: nazwa.into(), trojkaty, sciana_trojkata, opisy_scian: opisy, ..Default::default() }
    }

    #[test]
    fn plaskie_rownolegle() {
        // ciagniemy gore bryly a (z=10); bryla b ma gore na z=25 i spod na z=5; sciana pionowa sie nie liczy
        let a = siatka("a", vec![sciana("plaszczyzna", [0.0, 0.0, 10.0], [0.0, 0.0, 1.0], 0.0)], vec![], vec![]);
        let b = siatka("b", vec![
            sciana("plaszczyzna", [5.0, 5.0, 25.0], [0.0, 0.0, 1.0], 0.0),
            sciana("plaszczyzna", [5.0, 5.0, 5.0], [0.0, 0.0, -1.0], 0.0),
            sciana("plaszczyzna", [9.0, 5.0, 15.0], [1.0, 0.0, 0.0], 0.0),
        ], vec![], vec![]);
        let l = kandydaci(&Kier::Stala([0.0, 0.0, 1.0]), [0.0, 0.0, 10.0], &[a, b], &[("a".into(), 1)]);
        let d: Vec<f64> = l.iter().map(|x| x.d).collect();
        assert_eq!(d, vec![15.0, -5.0]);
        assert_eq!(najblizsze(14.2, &l, 1.0).map(|x| x.numer), Some(1));
        assert!(najblizsze(12.0, &l, 1.0).is_none());
    }

    #[test]
    fn walec_wspolosiowy_i_styczny() {
        // walek r=5 wokol osi Z przez (10,0); otwor wspolosiowy r=8 w innej bryle; plaska sciana x=17 (normalna +X)
        let p = |k: f64, r: f64, z: f32| { let a = k * 0.3; [(r * a.cos() + 10.0) as f32, (r * a.sin()) as f32, z] };
        let tr: Vec<[[f32; 3]; 3]> = (0..6).map(|k| { let k = k as f64; [p(k, 8.0, 0.0), p(k + 1.0, 8.0, 0.0), p(k + 1.0, 8.0, 3.0)] }).collect();
        let n = tr.len();
        let b = siatka("b", vec![sciana("walec", [10.0, 0.0, 1.5], [0.0, 0.0, 1.0], 8.0), sciana("plaszczyzna", [17.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0)], tr, vec![1; n]);
        let kier = Kier::Walec { srodek: [10.0, 0.0, 0.0], os: [0.0, 0.0, 1.0], r: 5.0, znak: 1.0 };
        let d: Vec<f64> = kandydaci(&kier, [15.0, 0.0, 0.0], &[b], &[]).iter().map(|x| x.d).collect();
        assert_eq!(d.len(), 2);
        assert!((d[0] - 3.0).abs() < 1e-9 && (d[1] - 2.0).abs() < 1e-9, "{d:?}");
    }
}
