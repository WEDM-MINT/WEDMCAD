//! Ukrywanie bryl (prosba uzytkownika 2026-11-29: "wylaczanie bryl, zeby zobaczyc pewne elementy, nie ruszajac bryl").
//! Tylko widok: stan w `MODEL.wyglad.json` (pole `ukryta`), plik `.bryla` bez zmian, eksport bez zmian.
//! Ukryj: przycisk "Ukryj" przy zaznaczonej bryle albo klawisz H (bryla zaznaczona albo jej sciana/krawedz).
//! Plyta robocza ukryta z jej menu (`plyta_menu.rs`) tez trafia na ten pasek.
//! Pokaz: pasek w lewym gornym rogu widoku - pojawia sie tylko, gdy cos jest ukryte; klik w nazwe = pokaz.
use super::*;

impl App {
    fn ustaw_ukryta(&mut self, b: &str, ukryta: bool) {
        let mut w = self.wyglad.0.get(b).copied().unwrap_or(projekt::wyglad::WygladBryly { kolor: [0, 0, 0], alfa: 1.0, ukryta: false });
        if self.wyglad.0.get(b).is_none() {
            // bez wlasnego koloru: zostaje kolor z palety
            let i = self.siatki.iter().position(|s| s.nazwa == b).unwrap_or(0);
            w.kolor = self.siatki.get(i).and_then(|s| s.kolor).unwrap_or(PALETA[i % PALETA.len()]);
        }
        w.ukryta = ukryta;
        self.ustaw_wyglad(b, w);
    }

    /// Klawisz H: ukrywa zaznaczona bryle (albo bryle zaznaczonej sciany/krawedzi).
    pub(super) fn ukryj_zaznaczona(&mut self) {
        let b = self.bryla_zazn.clone().or_else(|| self.zazn.first().map(|e| e.bryla.clone()));
        let Some(b) = b else { return };
        self.bryla_zazn = None;
        self.zazn.clear();
        self.kotwica = None;
        self.ustaw_ukryta(&b, true);
    }

    /// Pasek ukrytych bryl w lewym gornym rogu widoku.
    pub(super) fn pasek_ukrytych(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        if self.miniatura { return; }
        let ukryte: Vec<String> = self.siatki.iter().filter(|s| s.ukryta && !s.szkic).map(|s| s.nazwa.clone()).collect();
        if ukryte.is_empty() && !self.plyta_ukryta { return; }
        let mut pokaz: Vec<String> = vec![];
        let mut pokaz_plyte = false;
        egui::Area::new(egui::Id::new("ukryte_bryly")).fixed_pos(rect.left_top() + Vec2::new(10.0, 10.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(rect.width() * 0.6);
                    ui.label("Ukryte:");
                    for b in &ukryte {
                        if ui.button(format!("👁 {b}")).on_hover_text("Pokaż tę bryłę").clicked() { pokaz.push(b.clone()); }
                    }
                    if self.plyta_ukryta && ui.button("👁 płaszczyzna robocza").on_hover_text("Pokaż płaszczyznę roboczą").clicked() { pokaz_plyte = true; }
                    if ukryte.len() + self.plyta_ukryta as usize > 1 && ui.button("Pokaż wszystkie").clicked() { pokaz = ukryte.clone(); pokaz_plyte = self.plyta_ukryta; }
                });
            });
        });
        for b in pokaz { self.ustaw_ukryta(&b, false); }
        if pokaz_plyte { self.ustaw_plyte(false); }
    }
}
