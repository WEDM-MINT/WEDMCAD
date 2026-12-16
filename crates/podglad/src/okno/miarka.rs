//! Miarka (prosba uzytkownika 2026-11-30: "wymierzyc na konkretnym kierunku"): ikona w kolumnie narzedzi albo klawisz M.
//! Klik = pierwszy punkt, drugi klik = drugi punkt; punkty przyciagaja sie do koncow □ i srodkow △ krawedzi prostych,
//! srodkow okregow/lukow ○ i punktow szkicow, inaczej punkt na scianie/krawedzi pod kursorem albo na plaszczyznie roboczej.
//! Wynik: odleglosc w linii prostej (bialy) i jej skladowe wzdluz osi (X czerwony, Y zielony, Z niebieski; na plaszczyznie
//! roboczej na scianie - jej osie X', Y' i normalna N). Klawisze X / Y / Z = tylko ten kierunek (drugi raz - wszystkie).
//! Esc = nowy pomiar, drugi Esc = koniec miarki. Tylko widok: plik modelu sie nie zmienia.
use super::wybor::{widoczny, wskaz};
use super::*;
use crate::wektor::{dot, sub};

#[derive(Clone, Debug, Default)]
pub(super) struct Miarka {
    a: Option<[f64; 3]>,
    b: Option<[f64; 3]>,
    /// tylko ten kierunek (0, 1, 2)
    os: Option<usize>,
}

const PRZYCIAGANIE_PX: f32 = 10.0;
const KOLORY: [Color32; 3] = [Color32::from_rgb(235, 85, 85), Color32::from_rgb(110, 205, 90), Color32::from_rgb(95, 150, 255)];

fn ln(v: f64) -> String { projekt::reguly::liczba((v * 100.0).round() / 100.0) }

/// Skladowe wektora `d` wzdluz osi `osie`.
pub(super) fn skladowe(d: [f64; 3], osie: &[[f64; 3]; 3]) -> [f64; 3] { [dot(d, osie[0]), dot(d, osie[1]), dot(d, osie[2])] }

/// Ikona miarki (kolumna narzedzi): linijka z podzialka.
pub(super) fn ikona(p: &egui::Painter, r: egui::Rect, kol: Color32) {
    let c = r.center();
    let s = r.width() * 0.34;
    let (d, n) = (Vec2::new(1.0, -1.0).normalized(), Vec2::new(1.0, 1.0).normalized());
    let w = s * 0.42;
    let rog = [c - d * s - n * w, c + d * s - n * w, c + d * s + n * w, c - d * s + n * w];
    let st = Stroke::new(1.5f32, kol);
    for i in 0..4 { p.line_segment([rog[i], rog[(i + 1) % 4]], st); }
    for k in 1..6 {
        let t = k as f32 / 6.0;
        let q = rog[0] + (rog[1] - rog[0]) * t;
        p.line_segment([q, q + n * w * if k % 2 == 0 { 1.0 } else { 0.6 }], Stroke::new(1.0f32, kol));
    }
}

/// Linia wymiarowa na ekranie: odcinek z grotami i liczba w ramce obok.
fn linia(painter: &egui::Painter, a: Pos2, b: Pos2, kol: Color32, tekst: &str, gruba: bool) {
    let st = Stroke::new(if gruba { 2.0f32 } else { 1.4f32 }, kol);
    painter.line_segment([a, b], st);
    let l = (b - a).length();
    if l < 2.0 { return; }
    let d = (b - a) / l;
    let bok = Vec2::new(-d.y, d.x);
    if l > 20.0 {
        for (p, k) in [(a, d), (b, -d)] {
            painter.add(egui::Shape::convex_polygon(vec![p, p + k * 8.0 + bok * 3.0, p + k * 8.0 - bok * 3.0], kol, Stroke::NONE));
        }
    }
    let g = painter.layout_no_wrap(tekst.to_string(), egui::FontId::proportional(if gruba { 14.0 } else { 13.0 }), Color32::WHITE);
    let r = egui::Rect::from_center_size(a + (b - a) * 0.5 + bok * 14.0, g.size() + Vec2::new(8.0, 4.0));
    painter.rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 225));
    painter.rect_stroke(r, 3.0, Stroke::new(1.0f32, kol));
    painter.galley(r.min + Vec2::new(4.0, 2.0), g, Color32::WHITE);
}

impl App {
    /// Wlacza albo wylacza miarke (zaznaczenie i rysowanie koncza sie).
    pub(super) fn przelacz_miarke(&mut self) {
        if self.miarka.take().is_some() { return; }
        self.miarka = Some(Miarka::default());
        self.rys = None;
        self.zazn.clear();
        self.bryla_zazn = None;
        self.kotwica = None;
        self.szkic_zazn.clear();
    }

    /// Osie pomiaru i ich nazwy: plaszczyzny roboczej na scianie albo X, Y, Z.
    fn osie_miarki(&self) -> ([[f64; 3]; 3], [&'static str; 3]) {
        match &self.robocza {
            // plaszczyzna osiowa ma osie swiata - zostaja X, Y, Z
            Some(r) if (0..3).all(|i| r.n[i].abs() < 0.999) =>([r.ex, r.ey, r.n], ["X'", "Y'", "N"]),
            _ => ([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ["X", "Y", "Z"]),
        }
    }

    /// Punkt pod kursorem: (punkt, rodzaj przyciagania: 0 koniec, 1 srodek, 2 centrum, 3 kwadrant, 8 plaszczyzna, 9 element).
    fn punkt_miarki(&self, rect: egui::Rect, m: Pos2, aspekt: f64) -> Option<([f64; 3], u8)> {
        let mut naj: Option<(f32, [f64; 3], u8)> = None;
        let mut sprawdz = |p: [f64; 3], r: u8, wid: bool| {
            let Some(e) = self.ekran(rect, p) else { return };
            let odl = (e - m).length();
            if odl > PRZYCIAGANIE_PX || naj.map(|n| odl >= n.0).unwrap_or(false) { return; }
            if wid && !widoczny(&self.siatki, &self.kamera, p) { return; }
            naj = Some((odl, p, r));
        };
        for s in self.siatki.iter().filter(|s| !s.ukryta) {
            for (p, r) in &s.punkty { sprawdz(*p, *r, false); }
            for o in &s.opisy_krawedzi {
                match o.typ.as_str() {
                    "linia" => {
                        let h = o.miara / 2.0;
                        sprawdz([0, 1, 2].map(|i| o.srodek[i] - o.kierunek[i] * h), 0, true);
                        sprawdz([0, 1, 2].map(|i| o.srodek[i] + o.kierunek[i] * h), 0, true);
                        sprawdz(o.srodek, 1, true);
                    }
                    "okrag" | "luk" => sprawdz(o.srodek, 2, false),
                    _ => {}
                }
            }
        }
        if let Some((_, p, r)) = naj { return Some((p, r)); }
        let ndc = ((m.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((m.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        if let Some(t) = wskaz(&self.siatki, &self.kamera, ndc, aspekt, rect.width() as f64, rect.height() as f64) { return Some((t.punkt, 9)); }
        let pl = self.plaszczyzna_rys()?;
        let (o, d) = self.kamera.promien(ndc, aspekt);
        Some((pl.swiat(pl.przeciecie(o, d)?), 8))
    }

    /// Mysz i klawisze w trybie miarki oraz rysowanie pomiaru. Wywolywane w widoku po zaznaczaniu.
    pub(super) fn obsluz_miarke(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, aspekt: f64) {
        // sprawdzanie zrzutem: --wykonaj miarka=OS (od rogu do rogu modelu; OS < 0 = wszystkie kierunki)
        if self.dopasowano && matches!(self.wykonaj_start.as_ref(), Some((n, _)) if n == "miarka") {
            if let Some((mn, mx)) = self.model_obw {
                let (_, v) = self.wykonaj_start.take().unwrap_or_default();
                self.miarka = Some(Miarka { a: Some(mn), b: Some(mx), os: (v >= 0.0).then_some(v as usize % 3) });
            }
        }
        let Some(mi) = self.miarka.clone() else { return };
        let wolne = ui.ctx().memory(|m| m.focused().is_none());
        if wolne && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.miarka = if mi.a.is_some() { Some(Miarka { os: mi.os, ..Default::default() }) } else { None };
            return;
        }
        let mut mi = mi;
        if wolne {
            for (k, i) in [(egui::Key::X, 0), (egui::Key::Y, 1), (egui::Key::Z, 2)] {
                if ui.input_mut(|x| x.consume_key(egui::Modifiers::NONE, k)) { mi.os = if mi.os == Some(i) { None } else { Some(i) }; }
            }
        }
        let pod = resp.hover_pos().and_then(|m| self.punkt_miarki(rect, m, aspekt));
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); }
        if resp.clicked_by(egui::PointerButton::Primary) {
            if let Some((p, _)) = pod { if mi.a.is_none() || mi.b.is_some() { mi.a = Some(p); mi.b = None; } else { mi.b = Some(p); } }
        }
        let painter = ui.painter_at(rect);
        // znacznik przyciagania
        if let Some((p, r)) = pod {
            if let Some(s) = self.ekran(rect, p) {
                let k = Color32::from_rgb(255, 215, 0);
                let st = Stroke::new(1.6f32, k);
                match r {
                    0 => { painter.rect_stroke(egui::Rect::from_center_size(s, Vec2::splat(10.0)), 0.0, st); }
                    1 => { for i in 0..3 { let a = |j: usize| { let t = std::f32::consts::TAU * j as f32 / 3.0 - std::f32::consts::FRAC_PI_2; s + Vec2::new(t.cos(), t.sin()) * 7.0 }; painter.line_segment([a(i), a(i + 1)], st); } }
                    2 | 3 => { painter.circle_stroke(s, 6.0, st); }
                    _ => { painter.circle_filled(s, 2.5, k); }
                }
            }
        }
        let koniec = mi.b.or_else(|| mi.a.and(pod.map(|p| p.0)));
        if let (Some(a), Some(b)) = (mi.a, koniec) {
            let (osie, nazwy) = self.osie_miarki();
            let c = skladowe(sub(b, a), &osie);
            let ek = |p: [f64; 3]| self.ekran(rect, p);
            let calk = dot(sub(b, a), sub(b, a)).sqrt();
            match mi.os {
                Some(i) => {
                    // tylko jeden kierunek: skladowa od punktu a, przerywana linia do b
                    let q = [0, 1, 2].map(|j| a[j] + osie[i][j] * c[i]);
                    if let (Some(pa), Some(pq), Some(pb)) = (ek(a), ek(q), ek(b)) {
                        painter.add(egui::Shape::dashed_line(&[pq, pb], Stroke::new(1.0f32, Color32::from_gray(170)), 4.0, 4.0));
                        linia(&painter, pa, pq, KOLORY[i], &format!("{} {} mm", nazwy[i], ln(c[i].abs())), true);
                    }
                }
                None => {
                    let mut p = a;
                    for i in 0..3 {
                        if c[i].abs() < 0.005 { continue; }
                        let q = [0, 1, 2].map(|j| p[j] + osie[i][j] * c[i]);
                        if let (Some(pp), Some(pq)) = (ek(p), ek(q)) { linia(&painter, pp, pq, KOLORY[i], &format!("{} {}", nazwy[i], ln(c[i].abs())), false); }
                        p = q;
                    }
                    if let (Some(pa), Some(pb)) = (ek(a), ek(b)) { linia(&painter, pa, pb, Color32::WHITE, &format!("{} mm", ln(calk)), true); }
                }
            }
            for p in [Some(a), mi.b].into_iter().flatten() { if let Some(s) = ek(p) { painter.circle_filled(s, 3.5, Color32::from_rgb(255, 215, 0)); } }
        }
        self.miarka = Some(mi);
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn skladowe_w_osiach() {
        let osie = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(skladowe([3.0, -4.0, 12.0], &osie), [3.0, -4.0, 12.0]);
        // osie obrocone o 90 stopni wokol Z
        let o2 = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(skladowe([3.0, -4.0, 0.0], &o2), [-4.0, -3.0, 0.0]);
    }
}
