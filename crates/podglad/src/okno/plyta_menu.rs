//! Menu plyty roboczej (prosba uzytkownika 2026-12-01: "dodaj do plaszczyzny roboczej funkcje ukrywania; menu
//! wywolywane dwuklikiem w krawedz obszaru roboczego"). Dwuklik w obrys plyty (nie w bryle) = menu przy kursorze.
//! Ukrycie dotyczy tylko widoku w tym oknie (plik `.bryla` bez zmian); pokazanie z paska "Ukryte" (`ukryte.rs`).
use super::*;

/// Jak blisko obrysu plyty [px] liczy sie dwuklik.
const TOL_PX: f32 = 8.0;

/// Odleglosc punktu od odcinka na ekranie [px].
fn odl_od_odcinka(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (p - (a + ab * t)).length()
}

impl App {
    /// Czy punkt ekranu lezy na obrysie plyty (z tolerancja `TOL_PX`).
    fn na_obrysie_plyty(&self, rect: egui::Rect, p: Pos2) -> bool {
        let h = crate::plyta::ROZMIAR_MM / 2.0;
        let rogi = [[-h, -h, 0.0], [h, -h, 0.0], [h, h, 0.0], [-h, h, 0.0]];
        (0..4).any(|i| match (self.ekran(rect, rogi[i]), self.ekran(rect, rogi[(i + 1) % 4])) {
            (Some(a), Some(b)) => odl_od_odcinka(p, a, b) <= TOL_PX,
            _ => false,
        })
    }

    /// Dwuklik w puste miejsce widoku: na obrysie widocznej plyty otwiera menu. true = dwuklik obsluzony.
    pub(super) fn dwuklik_plyty(&mut self, rect: egui::Rect, p: Pos2) -> bool {
        if self.plyta_ukryta || self.miniatura || !self.na_obrysie_plyty(rect, p) { return false; }
        self.menu_plyty = Some(p);
        true
    }

    pub(super) fn ustaw_plyte(&mut self, ukryta: bool) {
        self.plyta_ukryta = ukryta;
        self.menu_plyty = None;
        let dane = if ukryta { None } else { Some(crate::plyta::plyta(crate::plyta::ROZMIAR_MM)) };
        scal(&self.pending, Scena { model: None, podklad: None, plyta: Some(dane), ..Default::default() });
    }

    /// Menu przy kursorze; znika po wyborze, kliknieciu obok albo Esc.
    pub(super) fn menu_plyty(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        // sprawdzanie zrzutem: --wykonaj plyta=1 (menu przy srodku przedniej krawedzi), plyta=0 (ukryj)
        if self.dopasowano && matches!(self.wykonaj_start.as_ref(), Some((n, _)) if n == "plyta") {
            let (_, v) = self.wykonaj_start.take().unwrap_or_default();
            if v == 0.0 { self.ustaw_plyte(true); } else { self.menu_plyty = self.ekran(rect, [0.0, -crate::plyta::ROZMIAR_MM / 2.0, 0.0]); }
        }
        let Some(p) = self.menu_plyty else { return };
        let mut ukryj = false;
        let r = egui::Area::new(egui::Id::new("menu_plyty")).fixed_pos(p + Vec2::new(4.0, 4.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                if ui.button("Ukryj płaszczyznę roboczą").clicked() { ukryj = true; }
            });
        });
        if ukryj { self.ustaw_plyte(true); return; }
        let obok = ctx.input(|i| i.pointer.any_pressed()) && !ctx.input(|i| i.pointer.interact_pos().map(|q| r.response.rect.contains(q)).unwrap_or(false));
        // dwuklik, ktory otworzyl menu, nie zamyka go od razu
        let dwuklik = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        if (obok && !dwuklik) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.menu_plyty = None; }
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn odleglosc_od_odcinka() {
        let (a, b) = (Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0));
        assert_eq!(odl_od_odcinka(Pos2::new(5.0, 3.0), a, b), 3.0);
        assert_eq!(odl_od_odcinka(Pos2::new(14.0, 3.0), a, b), 5.0);
        assert_eq!(odl_od_odcinka(Pos2::new(1.0, 1.0), a, a), 2f32.sqrt());
    }
}
