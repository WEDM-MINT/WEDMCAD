//! Przyciaganie przy rysowaniu jak w AutoCADzie (prosba uzytkownika 2026-11-29): do punktow charakterystycznych
//! (koniec, srodek odcinka, centrum, kwadrant okregu) krawedzi bryl, szkicow i rysowanego ksztaltu, potem do krawedzi
//! (najblizszy punkt), na koncu do siatki. Tylko punkty lezace na plaszczyznie rysowania. Znacznik przy kursorze
//! jak w AutoCADzie: kwadrat = koniec, trojkat = srodek, kolo = centrum, romb = kwadrant, klepsydra = na krawedzi.
use super::rysowanie::Plaszcz;
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Rodzaj {
    Koniec,
    Srodek,
    Centrum,
    Kwadrant,
    Na,
}

/// Promienie przyciagania na ekranie [px].
const PX_PUNKT: f32 = 12.0;
const PX_KRAWEDZ: f32 = 8.0;
const ZIELONY: Color32 = Color32::from_rgb(90, 235, 120);

fn rodzaj_z(k: u8) -> Rodzaj { match k { 0 => Rodzaj::Koniec, 1 => Rodzaj::Srodek, 2 => Rodzaj::Centrum, _ => Rodzaj::Kwadrant } }
fn f64v(p: [f32; 3]) -> [f64; 3] { [p[0] as f64, p[1] as f64, p[2] as f64] }

/// Rzut punktu 2D na odcinek 2D.
pub(super) fn na_odcinku(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-18 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
    [a[0] + dx * t, a[1] + dy * t]
}

impl App {
    /// Punkty charakterystyczne na plaszczyznie: krawedzie bryl (konce, srodki prostych, centra i kwadranty okregow),
    /// szkice (z rdzenia) i punkty rysowanego ksztaltu.
    fn punkty_char(&self, pl: &Plaszcz) -> Vec<([f64; 2], Rodzaj)> {
        let mut v = vec![];
        for s in &self.siatki {
            if s.szkic {
                v.extend(s.punkty.iter().filter_map(|(p, k)| pl.na(*p).map(|q| (q, rodzaj_z(*k)))));
                // srodek geometryczny szkicu (np. srodek prostokata) - prosba 29.11
                if let Some((a, b)) = s.obwiednia() { if let Some(q) = pl.na([0, 1, 2].map(|i| (a[i] + b[i]) / 2.0)) { v.push((q, Rodzaj::Centrum)); } }
                continue;
            }
            // srodek geometryczny scian plaskich lezacych na plaszczyznie rysowania (srodek obwiedni sciany)
            for o in s.opisy_scian.iter().filter(|o| o.typ == "plaszczyzna" && pl.prostopadly(o.kierunek)) {
                if let Some(q) = pl.na([0, 1, 2].map(|i| (o.min[i] + o.max[i]) / 2.0)) { v.push((q, Rodzaj::Centrum)); }
            }
            // konce krawedzi: poczatek i koniec kazdej ciaglej lamanej o jednym numerze
            let mut j = 0;
            while j < s.krawedzie.len() {
                let nr = s.krawedz_odcinka.get(j).copied().unwrap_or(0);
                let mut k = j;
                while k + 1 < s.krawedzie.len() && s.krawedz_odcinka.get(k + 1).copied().unwrap_or(0) == nr && s.krawedzie[k + 1][0] == s.krawedzie[k][1] { k += 1; }
                for p in [s.krawedzie[j][0], s.krawedzie[k][1]] { if let Some(q) = pl.na(f64v(p)) { v.push((q, Rodzaj::Koniec)); } }
                j = k + 1;
            }
            for o in &s.opisy_krawedzi {
                match o.typ.as_str() {
                    "linia" => if let Some(q) = pl.na(o.srodek) { v.push((q, Rodzaj::Srodek)); },
                    "okrag" | "luk" => if let Some(c) = pl.na(o.srodek) {
                        v.push((c, Rodzaj::Centrum));
                        // kwadranty tylko pelnego okregu lezacego w plaszczyznie
                        if o.typ == "okrag" && pl.prostopadly(o.kierunek) {
                            for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] { v.push(([c[0] + x * o.promien, c[1] + y * o.promien], Rodzaj::Kwadrant)); }
                        }
                    },
                    _ => {}
                }
            }
        }
        if let Some(r) = &self.rys { v.extend(r.punkty.iter().map(|p| (*p, Rodzaj::Koniec))); }
        v
    }

    /// Odcinki krawedzi bryl i szkicow lezace na plaszczyznie (wspolrzedne szkicu).
    fn odcinki_na(&self, pl: &Plaszcz) -> Vec<([f64; 2], [f64; 2])> {
        let mut v = vec![];
        for s in &self.siatki {
            for e in &s.krawedzie {
                if let (Some(a), Some(b)) = (pl.na(f64v(e[0])), pl.na(f64v(e[1]))) { v.push((a, b)); }
            }
        }
        if let Some(r) = &self.rys { v.extend(r.punkty.windows(2).map(|w| (w[0], w[1]))); }
        v
    }

    /// Punkt rysowania dla myszy `m` (ekran) i punktu `surowy` na plaszczyznie: (punkt, czym przyciagniety).
    /// Bez trafienia - siatka co `krok`.
    pub(super) fn przyciagnij(&self, rect: egui::Rect, pl: &Plaszcz, m: Pos2, surowy: [f64; 2], krok: f64) -> ([f64; 2], Option<Rodzaj>) {
        let ekr = |p: [f64; 2]| self.ekran(rect, pl.swiat(p));
        let mut naj: Option<(f32, [f64; 2], Rodzaj)> = None;
        for (p, r) in self.punkty_char(pl) {
            let Some(s) = ekr(p) else { continue };
            let d = s.distance(m);
            // przy remisie (ten sam punkt) wygrywa koniec przed srodkiem itd. - kolejnosc w enum
            if d <= PX_PUNKT && naj.map(|n| d < n.0 - 0.5 || (d < n.0 + 0.5 && (r as u8) < (n.2 as u8))).unwrap_or(true) { naj = Some((d, p, r)); }
        }
        if let Some((_, p, r)) = naj { return (p, Some(r)); }
        let mut naj: Option<(f32, [f64; 2])> = None;
        for (a, b) in self.odcinki_na(pl) {
            let q = na_odcinku(surowy, a, b);
            let Some(s) = ekr(q) else { continue };
            let d = s.distance(m);
            if d <= PX_KRAWEDZ && naj.map(|n| d < n.0).unwrap_or(true) { naj = Some((d, q)); }
        }
        if let Some((_, q)) = naj { return (q, Some(Rodzaj::Na)); }
        ([(surowy[0] / krok).round() * krok, (surowy[1] / krok).round() * krok], None)
    }
}

/// Znacznik przyciagania przy punkcie `s` (ekran).
pub(super) fn znacznik(p: &egui::Painter, s: Pos2, r: Rodzaj) {
    let st = Stroke::new(2.0f32, ZIELONY);
    let a = 7.0;
    match r {
        Rodzaj::Koniec => { p.rect_stroke(egui::Rect::from_center_size(s, Vec2::splat(2.0 * a)), 0.0, st); }
        Rodzaj::Srodek => { p.add(egui::Shape::closed_line(vec![s + Vec2::new(0.0, -a), s + Vec2::new(a, a * 0.75), s + Vec2::new(-a, a * 0.75)], st)); }
        Rodzaj::Centrum => { p.circle_stroke(s, a, st); }
        Rodzaj::Kwadrant => { p.add(egui::Shape::closed_line(vec![s + Vec2::new(0.0, -a), s + Vec2::new(a, 0.0), s + Vec2::new(0.0, a), s + Vec2::new(-a, 0.0)], st)); }
        Rodzaj::Na => { p.add(egui::Shape::closed_line(vec![s + Vec2::new(-a, -a), s + Vec2::new(a, -a), s + Vec2::new(-a, a), s + Vec2::new(a, a)], st)); }
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn rzut_na_odcinek() {
        assert_eq!(na_odcinku([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), [5.0, 0.0]);
        assert_eq!(na_odcinku([-5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), [0.0, 0.0]);
    }
}
