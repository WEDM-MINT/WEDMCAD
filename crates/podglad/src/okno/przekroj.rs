//! Przekroj (prosba uzytkownika 2026-11-29: "bardzo szybko przekroj plaszczyzna przez model"). Tylko widok - plik
//! modelu sie nie zmienia. Ikona w kolumnie narzedzi albo klawisz P wlacza/wylacza. Plaszczyzna: rownolegla do
//! zaznaczonej plaskiej sciany, a bez zaznaczenia prostopadla do osi najblizszej kierunkowi patrzenia; zawsze przez
//! srodek modelu, odcieta polowa od strony patrzacego. Strzalka = przesuwanie (0,5 mm, Shift 0,1), dwuklik strzalki
//! = druga strona. Ciecie robi GPU (`gl.rs`: discard + kreskowane tylne sciany = przekroj); wskazywanie myszą
//! pomija odcieta czesc (`wybor.rs`).
use super::*;
use crate::wektor::{cross, dot, nrm, sub};

/// Plaszczyzna przekroju: zostaje material, dla ktorego n·p <= d.
pub(super) struct Przekroj {
    pub(super) n: [f64; 3],
    pub(super) d: f64,
    /// ciagniecie strzalki: (punkt startu myszy, d na starcie)
    ciag: Option<(Pos2, f64)>,
}

const KOL: Color32 = Color32::from_rgb(255, 140, 60);
const DLUGOSC_PX: f32 = 46.0;
const OSIE: [&str; 3] = ["X", "Y", "Z"];

fn przes(p: [f64; 3], n: [f64; 3], d: f64) -> [f64; 3] { [p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d] }

/// Rysowanie ikony przekroju (kolumna narzedzi): kostka z odcieta polowa i kreskami w miejscu ciecia.
pub(super) fn ikona(p: &egui::Painter, r: egui::Rect, kol: Color32) {
    let c = r.center();
    let s = r.width() * 0.3;
    let st = Stroke::new(1.5f32, kol);
    let a = c + Vec2::new(-s, -s * 0.2);
    let b = c + Vec2::new(s * 0.2, -s);
    let pr = egui::Rect::from_min_max(c + Vec2::new(-s, -s * 0.2), c + Vec2::new(s * 0.2, s));
    p.rect_stroke(pr, 0.0, st);
    p.line_segment([a, b], st);
    p.line_segment([b, b + Vec2::new(0.0, s * 1.2)], st);
    p.line_segment([pr.right_bottom(), b + Vec2::new(0.0, s * 1.2)], st);
    for i in 1..4 {
        let t = i as f32 / 4.0;
        p.line_segment([pr.left_bottom() + Vec2::new(pr.width() * t, 0.0), pr.left_top() + Vec2::new(0.0, pr.height() * (1.0 - t))], Stroke::new(1.0f32, kol));
    }
    p.line_segment([c + Vec2::new(s * 0.5, -s * 1.15), c + Vec2::new(s * 0.5, s * 1.15)], Stroke::new(2.0f32, KOL));
}

impl App {
    /// Wlacza (plaszczyzna przez srodek modelu) albo wylacza przekroj.
    pub(super) fn przelacz_przekroj(&mut self) {
        if self.przekroj.take().is_some() { return; }
        let Some((mn, mx)) = self.model_obw else { return };
        let c = [0, 1, 2].map(|i| (mn[i] + mx[i]) / 2.0);
        let ze_sciany = self.sciany_zaznaczone().iter().find_map(|(k, ..)| match k { super::sciana::Kier::Stala(n) => Some(*n), _ => None });
        let n = ze_sciany.unwrap_or_else(|| {
            // os najblizsza kierunkowi patrzenia, zwrot do patrzacego: odcieta polowa blizsza oku
            let (_, _, f) = self.kamera.baza();
            let i = (0..3).max_by(|&a, &b| f[a].abs().total_cmp(&f[b].abs())).unwrap_or(0);
            let mut n = [0.0; 3];
            n[i] = if f[i] > 0.0 { -1.0 } else { 1.0 };
            n
        });
        // polozenie w pelnych 0,5 mm (latwiej czytac i wpisywac w model)
        self.przekroj = Some(Przekroj { n, d: (dot(n, c) * 2.0).round() / 2.0, ciag: None });
    }

    /// Plaszczyzna dla GL (n, d) - `None`, gdy przekroj wylaczony.
    pub(super) fn ciecie(&self) -> Option<([f64; 3], f64)> { self.przekroj.as_ref().map(|p| (p.n, p.d)) }

    /// Obrys plaszczyzny, strzalka, ciagniecie. Wywolywane w widoku po innych uchwytach.
    pub(super) fn obsluz_przekroj(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        self.nad_przekroju = false;
        // sprawdzanie zrzutem: --wykonaj przekroj=D (wlacz i przesun o D)
        if self.dopasowano && self.model_obw.is_some() && matches!(self.wykonaj_start.as_ref(), Some((n, _)) if n == "przekroj") {
            let (_, v) = self.wykonaj_start.take().unwrap();
            if self.przekroj.is_none() { self.przelacz_przekroj(); }
            if let Some(p) = &mut self.przekroj { p.d += v; }
        }
        let (Some(p), Some((mn, mx))) = (self.przekroj.as_ref(), self.model_obw) else { return };
        let (n, d) = (p.n, p.d);
        // srodek i obrys: obwiednia modelu rzutowana na plaszczyzne
        let c = [0, 1, 2].map(|i| (mn[i] + mx[i]) / 2.0);
        let p0 = przes(c, n, d - dot(n, c));
        let pom = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let u = nrm(cross(n, pom));
        let v = cross(n, u);
        let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for k in 0..8 {
            let q = [if k & 1 == 0 { mn[0] } else { mx[0] }, if k & 2 == 0 { mn[1] } else { mx[1] }, if k & 4 == 0 { mn[2] } else { mx[2] }];
            let (a, b) = (dot(sub(q, p0), u), dot(sub(q, p0), v));
            u0 = u0.min(a); u1 = u1.max(a); v0 = v0.min(b); v1 = v1.max(b);
        }
        let zapas = 0.06 * ((u1 - u0).max(v1 - v0)).max(1.0);
        let rogi = [(u0 - zapas, v0 - zapas), (u1 + zapas, v0 - zapas), (u1 + zapas, v1 + zapas), (u0 - zapas, v1 + zapas)]
            .map(|(a, b)| przes(przes(p0, u, a), v, b));
        let painter = ui.painter_at(rect);
        let ekr: Vec<Option<Pos2>> = rogi.iter().map(|q| self.ekran(rect, *q)).collect();
        for i in 0..4 {
            if let (Some(a), Some(b)) = (ekr[i], ekr[(i + 1) % 4]) { painter.line_segment([a, b], Stroke::new(1.5f32, KOL)); }
        }
        // strzalka wzdluz normalnej (do odcietej strony)
        let (Some(sp), Some(sn)) = (self.ekran(rect, p0), self.ekran(rect, przes(p0, n, 1.0))) else { return };
        let mut px_mm = (sn - sp).length() as f64;
        let kier = if px_mm > 0.05 { (sn - sp) / px_mm as f32 } else { Vec2::new(0.0, -1.0) };
        if px_mm < 0.05 {
            // patrzymy wzdluz normalnej: ciagniecie w gore/dol, skala widoku
            px_mm = rect.height() as f64 / self.kamera.wys_widoku().max(1e-6);
        }
        let koniec = sp + kier * DLUGOSC_PX;
        let id = ui.id().with("strzalka_przekroju");
        let r = ui.interact(egui::Rect::from_center_size(koniec, Vec2::splat(26.0)), id, Sense::click_and_drag());
        let ciag = self.przekroj.as_ref().and_then(|p| p.ciag);
        self.nad_przekroju = r.hovered() || r.dragged() || ciag.is_some();
        let kol = if self.nad_przekroju { Color32::from_rgb(255, 200, 120) } else { KOL };
        painter.line_segment([sp, koniec], Stroke::new(3.0f32, kol));
        painter.circle_filled(sp, 3.5, kol);
        let bok = Vec2::new(-kier.y, kier.x);
        painter.add(egui::Shape::convex_polygon(vec![koniec + kier * 12.0, koniec + bok * 7.0, koniec - bok * 7.0], kol, Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54))));
        // polozenie: wspolrzedna osi (plaszczyzna osiowa) albo odleglosc od srodka modelu
        let os = (0..3).find(|&i| n[i].abs() > 0.999_999);
        let t = match os {
            Some(i) => format!("{} = {} mm", OSIE[i], projekt::reguly::liczba((p0[i] * 1000.0).round() / 1000.0)),
            None => format!("{} mm", projekt::reguly::liczba(((d - dot(n, c)) * 1000.0).round() / 1000.0)),
        };
        let g = painter.layout_no_wrap(t, egui::FontId::proportional(13.0), Color32::WHITE);
        // podpis za podstawa strzalki (po drugiej stronie niz grot), zeby nie zaslanial uchwytu
        let za = sp - kier * 14.0;
        let poz = za - Vec2::new(if kier.x > 0.0 { g.size().x } else { 0.0 }, if kier.y > 0.0 { g.size().y } else { 0.0 });
        painter.rect_filled(egui::Rect::from_min_size(poz - Vec2::new(4.0, 2.0), g.size() + Vec2::new(8.0, 4.0)), 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
        painter.galley(poz, g, Color32::WHITE);
        if r.double_clicked() {
            if let Some(p) = &mut self.przekroj { p.n = p.n.map(|x| -x); p.d = -p.d; p.ciag = None; }
            return;
        }
        if r.drag_started() {
            let start = r.interact_pointer_pos().unwrap_or(koniec);
            if let Some(p) = &mut self.przekroj { p.ciag = Some((start, p.d)); }
        }
        let Some((start, d0)) = ciag.or_else(|| self.przekroj.as_ref().and_then(|p| p.ciag)) else { return };
        let (wcisniety, mysz, shift) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.modifiers.shift));
        let krok = if shift { 0.1 } else { 0.5 };
        if let (Some(m), Some(p)) = (mysz, self.przekroj.as_mut()) {
            let surowa = (m - start).dot(kier) as f64 / px_mm;
            p.d = d0 + (surowa / krok).round() * krok;
            if !wcisniety { p.ciag = None; }
        }
        ui.ctx().request_repaint();
    }
}
