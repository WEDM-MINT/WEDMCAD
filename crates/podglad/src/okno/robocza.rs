//! Dodatkowa plaszczyzna robocza (prosba uzytkownika 2026-11-29): zaznaczona plaska sciana + Spacja = wlasna siatka
//! na tej scianie (glowna plyta zostaje na z=0), widok prosto na nia; na niej rysuje pasek rysowania.
//! Spacja bez zaznaczenia = koniec plaszczyzny roboczej (rysowanie wraca na plyte).
use super::*;
use crate::wektor::{cross, nrm};
use projekt::elementy::Rodzaj;

/// Uklad plaszczyzny roboczej: srodek, osie w plaszczyznie (ex, ey) i normalna na zewnatrz.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Robocza {
    pub(super) srodek: [f64; 3],
    pub(super) ex: [f64; 3],
    pub(super) ey: [f64; 3],
    pub(super) n: [f64; 3],
    /// bryla, z ktorej sciany powstala (rysunek na niej sie odciska)
    pub(super) bryla: Option<String>,
    /// sciana ukosna (nie prostopadla do osi): tekst `BRYLA.sciana(regula)` i punkt na niej - szkic `na` tej scianie
    pub(super) sciana: Option<(String, [f64; 3])>,
    /// polowa rozmiaru siatki [mm] (sciana z zapasem, w pelnych 10 mm)
    pub(super) zasieg: f64,
    /// polowa rozmiaru siatki wzdluz ey (siatka prostokatna na wymiar sciany)
    pub(super) zasieg_y: f64,
}

impl Robocza {
    /// Osie w plaszczyznie: ex poziomo (dla scian poziomych = X), ey = n x ex.
    pub(super) fn z_normalnej(srodek: [f64; 3], n: [f64; 3]) -> Robocza {
        let n = nrm(n);
        let ex = if n[2].abs() > 0.999 { [1.0, 0.0, 0.0] } else { nrm(cross([0.0, 0.0, 1.0], n)) };
        Robocza { srodek, ex, ey: cross(n, ex), n, bryla: None, sciana: None, zasieg: 30.0, zasieg_y: 30.0 }
    }
}

impl App {
    /// Spacja nad widokiem (gdy zadne pole nie ma fokusu).
    pub(super) fn spacja(&mut self, ui: &egui::Ui, aspekt: f64) {
        if self.zrzut.is_some() || !ui.ctx().memory(|m| m.focused().is_none()) || !ui.input(|i| i.key_pressed(egui::Key::Space)) { return; }
        if self.zazn.len() == 1 && self.zazn[0].rodzaj == Rodzaj::Sciana && self.zazn[0].opis.typ == "plaszczyzna" {
            self.ustaw_robocza(aspekt);
        } else if self.zazn.is_empty() && self.bryla_zazn.is_none() && self.robocza.is_some() {
            self.robocza = None;
        }
    }

    /// Zaznaczona plaska sciana staje sie plaszczyzna robocza; widok prosto na nia, dopasowany do sciany.
    pub(super) fn ustaw_robocza(&mut self, aspekt: f64) { self.ustaw_robocza_z(aspekt, true) }

    /// `obroc_widok` = false: plaszczyzna robocza bez obracania widoku (wybor narzedzia rysowania przy zaznaczonej scianie).
    pub(super) fn ustaw_robocza_z(&mut self, aspekt: f64, obroc_widok: bool) {
        let Some(e) = self.zazn.first().cloned() else { return };
        let o = &e.opis;
        // srodek w pelnych mm w plaszczyznie, zeby siatka lezala na wspolrzednych przyciagania przy rysowaniu
        let os = (0..3).find(|&i| o.kierunek[i].abs() > 0.999);
        let srodek = [0, 1, 2].map(|i| { let c = (o.min[i] + o.max[i]) / 2.0; if os.is_some() && os != Some(i) { c.round() } else { c } });
        let mut r = Robocza::z_normalnej(srodek, o.kierunek);
        r.bryla = Some(e.bryla.clone());
        if os.is_none() {
            let wszystkie = self.siatki.iter().find(|s| s.nazwa == e.bryla).map(|s| s.opisy_scian.clone()).unwrap_or_default();
            let reg = projekt::reguly::regula_k(std::slice::from_ref(&e), &wszystkie, &self.kontekst_regul(&e.bryla));
            r.sciana = Some((format!("{}.sciana({reg})", e.bryla), o.srodek));
        }
        // siatka tylko troche wieksza od sciany (mniej przyslania bryle)
        // siatka prostokatna na wymiar sciany + 2 mm (mniej przyslania bryle)
        let roz = |e: [f64; 3]| (0..3).map(|i| e[i].abs() * (o.max[i] - o.min[i])).sum::<f64>() / 2.0 + 2.0;
        r.zasieg = roz(r.ex).ceil();
        r.zasieg_y = roz(r.ey).ceil();
        self.robocza = Some(r.clone());
        self.zazn.clear();
        self.kotwica = None;
        if !obroc_widok { return; }
        // widok wzdluz normalnej: oko po stronie normalnej
        let n = r.n;
        let pitch = n[2].clamp(-1.0, 1.0).asin();
        let yaw = if n[0].abs() < 1e-6 && n[1].abs() < 1e-6 {
            let c = std::f64::consts::FRAC_PI_2;
            (self.kamera.yaw / c).round() * c
        } else { n[1].atan2(n[0]) };
        // obszar: sciana z zapasem, nie mniej niz 40 mm
        let rozm = (0..3).map(|i| o.max[i] - o.min[i]).fold(40.0, f64::max) * 0.5;
        let s = r.srodek;
        let (mn, mx) = ([s[0] - rozm, s[1] - rozm, s[2] - rozm], [s[0] + rozm, s[1] + rozm, s[2] + rozm]);
        self.animuj_do_obw(yaw, pitch, Some((mn, mx)), aspekt);
    }
}

impl App {
    /// Siatka plaszczyzny roboczej nakladka na widok: co 1 mm (gdy linie nie zlewaja sie), mocniej co 10 mm, osie przez srodek.
    pub(super) fn rysuj_robocza(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(r) = &self.robocza else { return };
        // plaszczyzna na scianie bryly: zamiast kratki odcien sciany (`zaznaczenie.rs`) - prosba 29.11
        if r.bryla.is_some() { return; }
        let (zx, zy) = (r.zasieg, r.zasieg_y);
        let pkt = |x: f64, y: f64| [0, 1, 2].map(|i| r.srodek[i] + r.ex[i] * x + r.ey[i] * y);
        let (Some(a), Some(b)) = (self.ekran(rect, pkt(0.0, 0.0)), self.ekran(rect, pkt(1.0, 0.0))) else { return };
        let gesta = (b - a).length() >= 7.0;
        let linia = |k: i64| -> Option<(Color32, f32)> {
            if k == 0 { Some((Color32::from_rgba_unmultiplied(150, 200, 255, 110), 1.2)) }
            else if k % 10 == 0 { Some((Color32::from_rgba_unmultiplied(150, 190, 240, 55), 1.0)) }
            else if gesta { Some((Color32::from_rgba_unmultiplied(150, 190, 240, 16), 1.0)) } else { None }
        };
        for k in -(zx as i64)..=(zx as i64) {
            let Some((kol, gr)) = linia(k) else { continue };
            if let (Some(p), Some(q)) = (self.ekran(rect, pkt(k as f64, -zy)), self.ekran(rect, pkt(k as f64, zy))) { painter.line_segment([p, q], Stroke::new(gr, kol)); }
        }
        for k in -(zy as i64)..=(zy as i64) {
            let Some((kol, gr)) = linia(k) else { continue };
            if let (Some(p), Some(q)) = (self.ekran(rect, pkt(-zx, k as f64)), self.ekran(rect, pkt(zx, k as f64))) { painter.line_segment([p, q], Stroke::new(gr, kol)); }
        }
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn osie_plaszczyzny() {
        let r = Robocza::z_normalnej([0.0; 3], [1.0, 0.0, 0.0]);
        assert_eq!(r.ex, [0.0, 1.0, 0.0]);
        assert!((r.ey[2] - 1.0).abs() < 1e-12, "{:?}", r.ey); // na scianie bocznej y plaszczyzny = w gore
        let g = Robocza::z_normalnej([0.0; 3], [0.0, 0.0, 1.0]);
        assert_eq!(g.ex, [1.0, 0.0, 0.0]);
        assert!((g.ey[1] - 1.0).abs() < 1e-12);
    }
}
