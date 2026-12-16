//! Zaznaczanie oknem jak w AutoCADzie (prosba uzytkownika 2026-11-29): przeciagniecie lewym przyciskiem od pustego miejsca.
//! W prawo = okno (niebieskie, ciagla linia): szkice w calosci w oknie; w lewo = przecinanie (zielone, przerywana):
//! szkice, ktore okna dotykaja. Shift = dodaj do zaznaczonych.
use super::*;

/// Punkt w prostokacie.
fn w(r: egui::Rect, p: Pos2) -> bool { r.contains(p) }

/// Odcinek przecina prostokat (albo lezy w nim).
pub(super) fn odcinek_w_prostokacie(r: egui::Rect, a: Pos2, b: Pos2) -> bool {
    if w(r, a) || w(r, b) { return true; }
    let rogi = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let krzyz = |o: Pos2, p: Pos2, q: Pos2| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    (0..4).any(|i| {
        let (c, d) = (rogi[i], rogi[(i + 1) % 4]);
        let (d1, d2, d3, d4) = (krzyz(c, d, a), krzyz(c, d, b), krzyz(a, b, c), krzyz(a, b, d));
        d1 * d2 < 0.0 && d3 * d4 < 0.0
    })
}

impl App {
    pub(super) fn obsluz_ramke(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, aspekt: f64) {
        let mozna = self.zrzut.is_none() && self.rys.is_none() && self.przeciaganie.is_none() && self.szkic_uch.is_none() && self.szkic_ciag.is_none()
            && self.ciag_kraw.is_none() && self.ciag_sciany.is_none() && !self.nad_uchwytem && !self.nad_uch_szkicu && !self.nad_przekroju && self.miarka.is_none() && !self.obrazy.przesuwany();
        // poczatek: przeciagniecie lewym od pustego miejsca (bez bryly i bez linii szkicu pod kursorem)
        if mozna && self.ramka.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                let ndc = ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
                let bryla = super::wybor::wskaz(&self.siatki, &self.kamera, ndc, aspekt, rect.width() as f64, rect.height() as f64).is_some();
                let linia = self.siatki.iter().filter(|s| s.szkic).flat_map(|s| s.krawedzie.iter()).any(|e| {
                    match (self.ekran(rect, e[0].map(|x| x as f64)), self.ekran(rect, e[1].map(|x| x as f64))) { (Some(a), Some(b)) => super::szkice::odl_px(p, a, b) <= 6.0, _ => false }
                });
                if !bryla && !linia { self.ramka = Some(p); }
            }
        }
        let Some(start) = self.ramka else { return };
        let Some(m) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let r = egui::Rect::from_two_pos(start, m);
        let okno = m.x >= start.x; // w prawo = okno, w lewo = przecinanie
        let painter = ui.painter_at(rect);
        if okno {
            painter.rect(r, 0.0, Color32::from_rgba_unmultiplied(60, 120, 230, 40), Stroke::new(1.0f32, Color32::from_rgb(90, 150, 255)));
        } else {
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(60, 200, 90, 40));
            let k = Stroke::new(1.0f32, Color32::from_rgb(90, 220, 120));
            for (a, b) in [(r.left_top(), r.right_top()), (r.right_top(), r.right_bottom()), (r.right_bottom(), r.left_bottom()), (r.left_bottom(), r.left_top())] {
                painter.extend(egui::Shape::dashed_line(&[a, b], k, 6.0, 4.0));
            }
        }
        ui.ctx().request_repaint();
        if ui.input(|i| i.pointer.primary_down()) { return; }
        // puszczenie: zaznacz szkice
        self.ramka = None;
        if r.width() < 3.0 && r.height() < 3.0 { return; }
        let shift = ui.input(|i| i.modifiers.shift);
        self.zaznacz_ramka(rect, r, okno, shift);
    }

    /// Zaznaczenie szkicow prostokatem `r` (ekran): okno - w calosci, inaczej - dotykajace.
    pub(super) fn zaznacz_ramka(&mut self, rect: egui::Rect, r: egui::Rect, okno: bool, shift: bool) {
        let mut wybrane: Vec<String> = vec![];
        for s in self.siatki.iter().filter(|s| s.szkic) {
            let odc: Vec<(Pos2, Pos2)> = s.krawedzie.iter().filter_map(|e| Some((self.ekran(rect, e[0].map(|x| x as f64))?, self.ekran(rect, e[1].map(|x| x as f64))?))).collect();
            if odc.is_empty() { continue; }
            let trafiony = if okno { odc.iter().all(|(a, b)| w(r, *a) && w(r, *b)) } else { odc.iter().any(|(a, b)| odcinek_w_prostokacie(r, *a, *b)) };
            if trafiony && !wybrane.contains(&s.nazwa) { wybrane.push(s.nazwa.clone()); }
        }
        if !shift { self.szkic_zazn.clear(); }
        for n in wybrane { if !self.szkic_zazn.contains(&n) { self.szkic_zazn.push(n); } }
        self.kawalki_zazn.clear();
        self.zazn.clear();
        self.bryla_zazn = None;
        self.kotwica = None;
        self.szkic_pole = None;
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn odcinek_przez_prostokat() {
        let r = egui::Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(10.0, 10.0));
        assert!(odcinek_w_prostokacie(r, Pos2::new(-5.0, 5.0), Pos2::new(15.0, 5.0)), "na wylot");
        assert!(!odcinek_w_prostokacie(r, Pos2::new(-5.0, -5.0), Pos2::new(-1.0, 20.0)), "obok");
        assert!(odcinek_w_prostokacie(r, Pos2::new(5.0, 5.0), Pos2::new(50.0, 50.0)), "koniec w srodku");
    }
}
