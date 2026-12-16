//! Odleglosci przy zaznaczeniu jak w Tinkercadzie (prosba uzytkownika 2026-11-30): pomaranczowe linie wymiarowe
//! pojawiaja sie same, bez osobnego narzedzia.
//! - zaznaczona bryla (i kazda dodana Ctrl/Shift+klikiem): odleglosc od plaszczyzny roboczej (plyta z=0 albo Spacja na scianie);
//! - kilka brył: odstep miedzy pierwsza a kazda kolejna w osiach X, Y, Z (tylko tam, gdzie sie nie nachodza);
//! - zaznaczone sciany plaskie (dwuklik, Ctrl+dwuklik): odleglosc kazdej od plaszczyzny roboczej i miedzy scianami
//!   rownoleglymi (prostopadle do nich).
//! Liczbe bryly mozna zmienic (klik/Tab, jak wymiary w `wymiary.rs`) - bryla przesuwa sie krokiem `przesun`.
//! Odleglosci scian sa tylko do odczytu.
use super::wymiary::{Cel, Wym};
use super::*;
use crate::wektor::{dot, sub};
use projekt::elementy::Rodzaj;

/// Ponizej tej odleglosci [mm] elementy uznajemy za stykajace sie (bez linii).
const STYK: f64 = 0.005;

/// Plaszczyzna odniesienia: punkt, normalna, czy to plyta z=0.
pub(super) struct Odniesienie {
    pub(super) p0: [f64; 3],
    pub(super) n: [f64; 3],
    plyta: bool,
}

/// Polozenie bryly wzgledem plaszczyzny: (najnizszy, najwyzszy) punkt `n·(p - p0)` i punkty, w ktorych wypadaja.
fn zakres(punkty: &[[f64; 3]], o: &Odniesienie) -> Option<((f64, [f64; 3]), (f64, [f64; 3]))> {
    let mut lo: Option<(f64, [f64; 3])> = None;
    let mut hi: Option<(f64, [f64; 3])> = None;
    for p in punkty {
        let v = dot(o.n, sub(*p, o.p0));
        if lo.map(|l| v < l.0 - 1e-9).unwrap_or(true) { lo = Some((v, *p)); }
        if hi.map(|h| v > h.0 + 1e-9).unwrap_or(true) { hi = Some((v, *p)); }
    }
    Some((lo?, hi?))
}

/// Odleglosc bryly od plaszczyzny (ze znakiem) i punkt bryly najblizszy plaszczyznie. Nad plaszczyzna: dol bryly;
/// pod nia: wierzch (ujemna). Bryla przecieta plaszczyzna robocza na scianie - brak (np. bryla, na ktorej scianie lezy);
/// przecieta plyta z=0 - dol bryly (ujemny, jak "Elevation" w Tinkercadzie).
pub(super) fn od_plaszczyzny(punkty: &[[f64; 3]], o: &Odniesienie) -> Option<(f64, [f64; 3])> {
    let (lo, hi) = zakres(punkty, o)?;
    let w = if lo.0 >= -STYK { lo } else if hi.0 <= STYK { hi } else if o.plyta { lo } else { return None };
    (w.0.abs() > STYK).then_some(w)
}

/// Odstepy miedzy obwiedniami `a` i `b` w osiach X, Y, Z: (os, odstep, punkt na a, punkt na b, kierunek ruchu b
/// zwiekszajacy odstep). Os, w ktorej obwiednie sie nachodza, pominieta.
pub(super) fn odstepy(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> Vec<(usize, f64, [f64; 3], [f64; 3], [f64; 3])> {
    let mut v = vec![];
    // pozostale wspolrzedne: srodek czesci wspolnej (albo przerwy) obu obwiedni
    let c = [0, 1, 2].map(|j| (a.0[j].max(b.0[j]) + a.1[j].min(b.1[j])) / 2.0);
    for i in 0..3 {
        let (od, pa, pb, zn) = if b.0[i] >= a.1[i] + STYK { (b.0[i] - a.1[i], a.1[i], b.0[i], 1.0) }
            else if a.0[i] >= b.1[i] + STYK { (a.0[i] - b.1[i], a.0[i], b.1[i], -1.0) } else { continue };
        let (mut p, mut q, mut k) = (c, c, [0.0; 3]);
        p[i] = pa;
        q[i] = pb;
        k[i] = zn;
        v.push((i, od, p, q, k));
    }
    v
}

impl App {
    /// Plaszczyzna robocza: Spacja na scianie albo plyta z=0.
    pub(super) fn odniesienie(&self) -> Odniesienie {
        match &self.robocza {
            Some(r) => Odniesienie { p0: r.srodek, n: r.n, plyta: false },
            None => Odniesienie { p0: [0.0; 3], n: [0.0, 0.0, 1.0], plyta: true },
        }
    }

    /// Wierzcholki widocznej bryly (bez szkicow).
    fn punkty_bryly(&self, nazwa: &str) -> Vec<[f64; 3]> {
        self.siatki.iter().filter(|s| s.nazwa == nazwa && !s.szkic && !s.ukryta)
            .flat_map(|s| s.trojkaty.iter().flatten().map(|v| [v[0] as f64, v[1] as f64, v[2] as f64])).collect()
    }

    /// Zaznaczone bryly: pierwsza (`bryla_zazn`) i dodane Ctrl/Shift+klikiem.
    pub(super) fn bryly_zaznaczone(&self) -> Vec<String> {
        let Some(b) = &self.bryla_zazn else { return vec![] };
        let mut v = vec![b.clone()];
        for d in &self.bryly_dod { if !v.contains(d) && self.siatki.iter().any(|s| &s.nazwa == d) { v.push(d.clone()); } }
        v
    }

    /// Linie odleglosci biezacego zaznaczenia (dolaczane do wymiarow w `wymiary.rs`).
    pub(super) fn odleglosci(&self) -> Vec<Wym> {
        let mut v = vec![];
        if self.przeciaganie.is_some() || self.ruch_zalegly.is_some() || self.miarka.is_some() { return v; }
        let o = self.odniesienie();
        let bryly = self.bryly_zaznaczone();
        for b in &bryly {
            let pk = self.punkty_bryly(b);
            if let Some((w, q)) = od_plaszczyzny(&pk, &o) {
                let p = [0, 1, 2].map(|i| q[i] - o.n[i] * w);
                v.push(Wym { p1: p, p2: q, off: [0.0; 3], wartosc: w, cel: Cel::Odstep { nazwa: b.clone(), kier: o.n } });
            }
        }
        if let Some(a) = bryly.first().and_then(|a| self.obwiednia_bryly(a)) {
            for b in bryly.iter().skip(1) {
                let Some(ob) = self.obwiednia_bryly(b) else { continue };
                for (_, od, p, q, k) in odstepy(a, ob) {
                    v.push(Wym { p1: p, p2: q, off: [0.0; 3], wartosc: od, cel: Cel::Odstep { nazwa: b.clone(), kier: k } });
                }
            }
        }
        // sciany plaskie
        let sc: Vec<&projekt::elementy::Opis> = self.zazn.iter().filter(|e| e.rodzaj == Rodzaj::Sciana && e.opis.typ == "plaszczyzna").map(|e| &e.opis).collect();
        for s in &sc {
            if dot(s.kierunek, o.n).abs() < 0.9999 { continue; }
            let w = dot(o.n, sub(s.srodek, o.p0));
            if w.abs() <= STYK { continue; }
            v.push(Wym { p1: [0, 1, 2].map(|i| s.srodek[i] - o.n[i] * w), p2: s.srodek, off: [0.0; 3], wartosc: w.abs(), cel: Cel::Tylko });
        }
        if let Some(a) = sc.first() {
            for b in sc.iter().skip(1) {
                if dot(a.kierunek, b.kierunek).abs() < 0.9999 { continue; }
                let n = a.kierunek;
                let w = dot(n, sub(b.srodek, a.srodek));
                if w.abs() <= STYK { continue; }
                // linia w polowie miedzy srodkami scian, prostopadle do nich
                let m = [0, 1, 2].map(|i| (a.srodek[i] + b.srodek[i]) / 2.0);
                let na_a = [0, 1, 2].map(|i| m[i] - n[i] * w / 2.0);
                let na_b = [0, 1, 2].map(|i| m[i] + n[i] * w / 2.0);
                v.push(Wym { p1: na_a, p2: na_b, off: [0.0; 3], wartosc: w.abs(), cel: Cel::Tylko });
            }
        }
        v
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    const PLYTA: Odniesienie = Odniesienie { p0: [0.0; 3], n: [0.0, 0.0, 1.0], plyta: true };

    #[test]
    fn bryla_nad_plyta_i_na_plycie() {
        let nad = [[0.0, 0.0, 5.0], [10.0, 10.0, 15.0]];
        assert_eq!(od_plaszczyzny(&nad, &PLYTA).map(|w| w.0), Some(5.0));
        let na = [[0.0, 0.0, 0.0], [10.0, 10.0, 15.0]];
        assert_eq!(od_plaszczyzny(&na, &PLYTA), None);
        // wpuszczona w plyte: dol ujemny
        let wp = [[0.0, 0.0, -3.0], [10.0, 10.0, 15.0]];
        assert_eq!(od_plaszczyzny(&wp, &PLYTA).map(|w| w.0), Some(-3.0));
    }

    #[test]
    fn plaszczyzna_na_scianie() {
        // plaszczyzna robocza na scianie x=10, normalna +X
        let o = Odniesienie { p0: [10.0, 0.0, 0.0], n: [1.0, 0.0, 0.0], plyta: false };
        // bryla, na ktorej scianie lezy plaszczyzna - brak linii
        assert_eq!(od_plaszczyzny(&[[0.0, 0.0, 0.0], [10.0, 5.0, 5.0]], &o), None);
        assert_eq!(od_plaszczyzny(&[[14.0, 0.0, 0.0], [20.0, 5.0, 5.0]], &o).map(|w| w.0), Some(4.0));
        assert_eq!(od_plaszczyzny(&[[-8.0, 0.0, 0.0], [-2.0, 5.0, 5.0]], &o).map(|w| w.0), Some(-12.0));
        // przecieta plaszczyzna robocza - brak
        assert_eq!(od_plaszczyzny(&[[5.0, 0.0, 0.0], [15.0, 5.0, 5.0]], &o), None);
    }

    #[test]
    fn odstepy_miedzy_bryłami() {
        let a = ([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let b = ([15.0, 2.0, 0.0], [20.0, 8.0, 10.0]);
        let v = odstepy(a, b);
        assert_eq!(v.len(), 1);
        let (os, od, p, q, k) = v[0];
        assert_eq!((os, od), (0, 5.0));
        assert_eq!(p, [10.0, 5.0, 5.0]);
        assert_eq!(q, [15.0, 5.0, 5.0]);
        assert_eq!(k, [1.0, 0.0, 0.0]);
        // b z lewej i wyzej: dwa odstepy, ruch b w strone ujemna zwieksza odstep X
        let c = ([-8.0, 0.0, 12.0], [-3.0, 10.0, 20.0]);
        let v = odstepy(a, c);
        assert_eq!(v.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(0, 3.0), (2, 2.0)]);
        assert_eq!(v[0].4, [-1.0, 0.0, 0.0]);
        // nachodzace sie - nic
        assert!(odstepy(a, ([5.0, 5.0, 5.0], [15.0, 15.0, 15.0])).is_empty());
    }
}
