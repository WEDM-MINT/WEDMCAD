//! Wlasny pasek tytulu okna (prosba uzytkownika 2026-11-29: ikony na pasku okna, obok ikony programu).
//! Systemowy pasek jest wylaczony (`with_decorations(false)` w lib.rs), wiec tu sa tez: przeciaganie okna,
//! dwuklik = maksymalizacja, przyciski minimalizacji/maksymalizacji/zamkniecia i zmiana rozmiaru za brzegi.
//! Ikony: dyskietka = Zapisz jako, drukarka = Do OrcaSlicera, obrazek = wstaw obraz/PDF (`obrazy.rs`),
//! strzalka na plyte = upusc zaznaczona bryle na plyte.
use super::plik::Praca;
use super::*;

const WYS: f32 = 30.0;
// jasniejsza niz reszta okna (prosba 29.11: "zupelnie ciemny, malo kontrastuje, ciezko kliknac")
const TLO_BELKI: Color32 = Color32::from_rgb(58, 62, 76);
const KOL: Color32 = Color32::from_rgb(200, 204, 214);
const KOL_WYL: Color32 = Color32::from_rgb(90, 94, 104);
/// szerokosc pasa przy brzegu okna, ktory zmienia rozmiar
const BRZEG: f32 = 5.0;

fn s(w: f32) -> Stroke { Stroke::new(w, KOL) }

/// Dyskietka: obrys z sciętym rogiem, migawka u gory, etykieta u dolu.
fn dyskietka(p: &egui::Painter, r: egui::Rect, k: Color32) {
    let st = Stroke::new(1.6f32, k);
    let (a, b) = (r.min + Vec2::splat(3.0), r.max - Vec2::splat(3.0));
    p.add(egui::Shape::closed_line(vec![a, Pos2::new(b.x - 4.0, a.y), Pos2::new(b.x, a.y + 4.0), b, Pos2::new(a.x, b.y)], st));
    p.rect_stroke(egui::Rect::from_min_max(Pos2::new(a.x + 3.5, a.y), Pos2::new(b.x - 5.0, a.y + 5.0)), 0.0, st);
    p.rect_stroke(egui::Rect::from_min_max(Pos2::new(a.x + 3.0, b.y - 6.0), Pos2::new(b.x - 3.0, b.y)), 0.0, st);
}

/// Drukarka: korpus, papier u gory i wydruk u dolu.
fn drukarka(p: &egui::Painter, r: egui::Rect, k: Color32) {
    let st = Stroke::new(1.6f32, k);
    let c = r.center();
    p.rect_stroke(egui::Rect::from_center_size(c + Vec2::new(0.0, 0.5), Vec2::new(16.0, 7.0)), 1.5, st);
    p.rect_stroke(egui::Rect::from_min_max(c + Vec2::new(-5.0, -8.0), c + Vec2::new(5.0, -3.0)), 0.0, st);
    p.rect_stroke(egui::Rect::from_min_max(c + Vec2::new(-5.0, 4.0), c + Vec2::new(5.0, 8.5)), 0.0, st);
}

/// Upusc na plyte: strzalka w dol nad pozioma kreska.
fn upusc(p: &egui::Painter, r: egui::Rect, k: Color32) {
    let st = Stroke::new(1.8f32, k);
    let c = r.center();
    p.line_segment([c + Vec2::new(0.0, -8.0), c + Vec2::new(0.0, 3.0)], st);
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(0.0, 5.0), c + Vec2::new(-4.5, -0.5), c + Vec2::new(4.5, -0.5)], k, Stroke::NONE));
    p.line_segment([c + Vec2::new(-8.0, 8.0), c + Vec2::new(8.0, 8.0)], Stroke::new(2.2f32, k));
}

/// Wstaw obraz: ramka z gorami i sloncem.
fn obrazek(p: &egui::Painter, r: egui::Rect, k: Color32) {
    let st = Stroke::new(1.6f32, k);
    let c = r.center();
    p.rect_stroke(egui::Rect::from_center_size(c, Vec2::new(18.0, 14.0)), 1.5, st);
    p.add(egui::Shape::line(vec![c + Vec2::new(-8.0, 6.0), c + Vec2::new(-3.0, 0.0), c + Vec2::new(0.5, 3.5), c + Vec2::new(3.5, 0.5), c + Vec2::new(8.0, 6.0)], st));
    p.circle_filled(c + Vec2::new(4.0, -3.5), 1.8, k);
}

impl App {
    /// Przycisk-ikona 26x26; zwraca true po kliknieciu.
    fn ikona(&self, ui: &mut egui::Ui, wlaczona: bool, rysuj: fn(&egui::Painter, egui::Rect, Color32), podpowiedz: &str) -> bool {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), if wlaczona { Sense::click() } else { Sense::hover() });
        if wlaczona && resp.hovered() { ui.painter().rect_filled(r, 4.0, Color32::from_rgb(84, 90, 108)); }
        rysuj(ui.painter(), r, if wlaczona { KOL } else { KOL_WYL });
        // dymek takze na wylaczonej ikonie: wtedy z powodem
        let resp = resp.on_hover_text(podpowiedz);
        wlaczona && resp.clicked()
    }

    pub(super) fn belka(&mut self, ctx: &egui::Context, dopasuj_co: &mut Option<&'static str>) {
        self.odbierz_prace(ctx);
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if !max { self.zmiana_rozmiaru(ctx); }
        let ikona_prog = self.ikona_programu.get_or_insert_with(|| {
            let img = image::load_from_memory(include_bytes!("../../assets/ikona.png")).map(|i| i.to_rgba8()).ok();
            let ci = img.map(|i| egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())).unwrap_or_default();
            ctx.load_texture("ikona programu", ci, egui::TextureOptions::LINEAR)
        }).clone();
        let model = self.sciezka.is_some();
        let wolne = self.zadanie_pliku.is_none();
        let (mut zapisz, mut druk, mut upusc_b, mut obraz) = (false, false, false, false);
        egui::TopBottomPanel::top("belka").exact_height(WYS).frame(egui::Frame::none().fill(TLO_BELKI).inner_margin(egui::Margin::symmetric(6.0, 0.0))).show(ctx, |ui| {
            // tlo belki: przeciaganie okna i dwuklik = maksymalizacja (pod przyciskami, ktore sa dodawane pozniej)
            let tlo = ui.interact(ui.max_rect(), ui.id().with("belka_tlo"), Sense::click_and_drag());
            if tlo.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
            if tlo.double_clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max)); }
            ui.horizontal_centered(|ui| {
                ui.add(egui::Image::new(&ikona_prog).fit_to_exact_size(Vec2::splat(18.0)));
                ui.label(egui::RichText::new("WEDMCAD").color(KOL));
                ui.add_space(10.0);
                if model {
                    let zajete = if wolne { "" } else { "\n(poczekaj, aż skończy się bieżąca praca)" };
                    zapisz = self.ikona(ui, wolne, dyskietka, &format!("Zapisz jako\nKopia modelu pod nową nazwą (razem z obrazami).{zajete}"));
                    druk = self.ikona(ui, wolne && self.model_obw.is_some(), drukarka, &format!("Drukuj w OrcaSlicerze\n{}{zajete}", if self.zaznaczone_bryly().is_empty() { "Wyśle cały model (zaznacz bryły, żeby wysłać tylko je)." } else { "Wyśle tylko zaznaczone bryły." }));
                    obraz = self.ikona(ui, wolne, obrazek, &format!("Wstaw obraz lub PDF\nMożesz też przeciągnąć plik na okno.{zajete}"));
                    upusc_b = self.ikona(ui, self.bryla_zazn.is_some() && self.proba.as_ref().map(|p| p.rx.is_none()).unwrap_or(true), upusc, if self.bryla_zazn.is_some() { "Upuść na płytę\nOpuszcza zaznaczoną bryłę na płaszczyznę roboczą." } else { "Upuść na płytę\nOpuszcza zaznaczoną bryłę na płaszczyznę roboczą.\n(najpierw zaznacz bryłę)" });
                }
                if self.model_obw.is_some() && self.podklad.is_some() {
                    ui.separator();
                    if ui.button("Model").on_hover_text("Dopasuj widok do modelu").clicked() { *dopasuj_co = Some("model"); }
                    if ui.button("Podkład").on_hover_text("Dopasuj widok do podkładu").clicked() { *dopasuj_co = Some("podklad"); }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let przycisk = |ui: &mut egui::Ui, rysuj: &dyn Fn(&egui::Painter, Pos2), czerwony: bool, dymek: &str| -> bool {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(40.0, WYS), Sense::click());
                        let resp = resp.on_hover_text(dymek);
                        if resp.hovered() { ui.painter().rect_filled(r, 0.0, if czerwony { Color32::from_rgb(196, 43, 28) } else { Color32::from_rgb(84, 90, 108) }); }
                        rysuj(ui.painter(), r.center());
                        resp.clicked()
                    };
                    if przycisk(ui, &|p, c| { p.line_segment([c + Vec2::splat(-5.0), c + Vec2::splat(5.0)], s(1.4)); p.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], s(1.4)); }, true, "Zamknij") {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if przycisk(ui, &|p, c| { p.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(10.0)), 0.0, s(1.2)); }, false, if max { "Przywróć" } else { "Maksymalizuj" }) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                    }
                    if przycisk(ui, &|p, c| { p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], s(1.2)); }, false, "Minimalizuj") {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                });
            });
        });
        if zapisz { self.zacznij_prace(ctx, Praca::ZapiszJako); }
        if druk { self.zacznij_prace(ctx, Praca::DoSlicera); }
        if upusc_b { self.upusc_na_plyte(); }
        if obraz { self.zacznij_prace(ctx, Praca::WstawObraz); }
    }

    /// Zaznaczona bryla na plyte (najnizszy punkt na z=0), jak "Upusc" w Tinkercadzie: krok `przesun`.
    pub(super) fn upusc_na_plyte(&mut self) {
        let Some(b) = self.bryla_zazn.clone() else { return };
        let Some((mn, _)) = self.obwiednia_bryly(&b) else { return };
        if mn[2].abs() > 1e-4 { self.zapisz_ruch(&b, super::bryla::Ruch::Przesun([0.0, 0.0, -mn[2]])); }
    }

    /// Okno bez systemowej ramki: zmiana rozmiaru za brzegi (kursor i poczatek zmiany).
    fn zmiana_rozmiaru(&self, ctx: &egui::Context) {
        use egui::{CursorIcon as K, ResizeDirection as R};
        let ekr = ctx.screen_rect();
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let (l, r, g, d) = (p.x - ekr.left() < BRZEG, ekr.right() - p.x < BRZEG, p.y - ekr.top() < BRZEG, ekr.bottom() - p.y < BRZEG);
        let kier = match (l, r, g, d) {
            (true, _, true, _) => Some((R::NorthWest, K::ResizeNorthWest)),
            (_, true, true, _) => Some((R::NorthEast, K::ResizeNorthEast)),
            (true, _, _, true) => Some((R::SouthWest, K::ResizeSouthWest)),
            (_, true, _, true) => Some((R::SouthEast, K::ResizeSouthEast)),
            (true, ..) => Some((R::West, K::ResizeWest)),
            (_, true, ..) => Some((R::East, K::ResizeEast)),
            (_, _, true, _) => Some((R::North, K::ResizeNorth)),
            (.., true) => Some((R::South, K::ResizeSouth)),
            _ => None,
        };
        if let Some((kier, kursor)) = kier {
            ctx.set_cursor_icon(kursor);
            if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(kier)); }
        }
    }
}
