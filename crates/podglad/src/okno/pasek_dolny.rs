//! Pasek w lewym dolnym rogu widoku (#24, prosba uzytkownika 2026-12-16: "elementy z napisami do funkcji zajmuja sporo
//! miejsca na ekranie, napis z wspolrzednymi jest zbyt na srodku"). Wczesniej okienko stalo przy kliknietym miejscu
//! i zaslanialo model; teraz wszystko, co nie musi byc przy kursorze, lezy w rogu, a funkcje to ikony z nazwa w dymku.
use super::*;

const IKONA: Vec2 = Vec2::new(28.0, 24.0);
const KOL: Color32 = Color32::from_gray(215);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Znak { Notatka, Zaokraglij, Fazuj, Wyciagnij, Styczne, UsunKrawedz, Ukryj, Kosz }

/// Jednorzedowy pasek przypiety do lewego dolnego rogu widoku.
pub(super) fn pokaz(ctx: &egui::Context, id: &str, rect: egui::Rect, tresc: impl FnOnce(&mut egui::Ui)) {
    egui::Area::new(egui::Id::new(id.to_string())).pivot(Align2::LEFT_BOTTOM).fixed_pos(rect.left_bottom() + Vec2::new(8.0, -8.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::none().fill(Color32::from_rgba_unmultiplied(20, 22, 28, 220)).rounding(4.0).inner_margin(egui::Margin::symmetric(4.0, 2.0)).show(ui, |ui| {
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; tresc(ui) });
        });
    });
}

/// Sam napis w tym samym rogu (przesuniecie w toku, co zrobi klik w rysunek).
pub(super) fn napis(p: &egui::Painter, rect: egui::Rect, t: &str) {
    let g = p.layout_no_wrap(t.to_string(), FontId::proportional(13.0), Color32::from_gray(220));
    let r = egui::Rect::from_min_size(rect.left_bottom() + Vec2::new(8.0, -12.0 - g.size().y), g.size() + Vec2::new(8.0, 4.0));
    p.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
    p.galley(r.min + Vec2::new(4.0, 2.0), g, KOL);
}

/// Ikona z dymkiem; `wl` = narzedzie wlaczone. Zwraca true po kliknieciu.
pub(super) fn ikona(ui: &mut egui::Ui, z: Znak, wl: bool, czynna: bool, dymek: &str) -> bool {
    let (r, odp) = ui.allocate_exact_size(IKONA, if czynna { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if wl || czynna && odp.hovered() { p.rect_filled(r, 4.0, if wl { Color32::from_rgb(75, 40, 110) } else { Color32::from_gray(60) }); }
    rysuj(p, r, z, if !czynna { Color32::from_gray(90) } else if wl { Color32::from_rgb(255, 215, 0) } else { KOL });
    odp.on_hover_text(dymek).clicked() && czynna
}

fn rysuj(p: &egui::Painter, r: egui::Rect, z: Znak, kol: Color32) {
    use projekt::opis_kroku::Ikona;
    let c = r.center();
    let q = |x: f32, y: f32| c + Vec2::new(x, y);
    let st = Stroke::new(1.5f32, kol);
    let kw = egui::Rect::from_center_size(c, Vec2::splat(20.0));
    let linia = |pk: Vec<Pos2>| { p.add(egui::Shape::line(pk, st)); };
    match z {
        Znak::Zaokraglij => super::ikony_krokow::rysuj(p, kw, Ikona::Zaokraglij, kol),
        Znak::Fazuj => super::ikony_krokow::rysuj(p, kw, Ikona::Fazuj, kol),
        Znak::Wyciagnij => super::ikony_krokow::rysuj(p, kw, Ikona::WyciagnijSciane, kol),
        // dymek rozmowy z dwiema linijkami tekstu
        Znak::Notatka => {
            linia(vec![q(-8.0, -7.0), q(8.0, -7.0), q(8.0, 4.0), q(-1.0, 4.0), q(-5.0, 8.0), q(-5.0, 4.0), q(-8.0, 4.0), q(-8.0, -7.0)]);
            for (y, x) in [(-3.5, 5.0), (0.0, 2.0)] { p.line_segment([q(-5.0, y), q(x, y)], Stroke::new(1.0f32, kol)); }
        }
        // prosta przechodzaca gladko w luk
        Znak::Styczne => {
            let luk: Vec<Pos2> = (0..=10).map(|k| { let t = std::f32::consts::FRAC_PI_2 * (1.0 - k as f32 / 10.0); q(8.0 * t.cos(), 5.0 - 10.0 + 8.0 - 8.0 * t.sin()) }).collect();
            linia([vec![q(-9.0, -5.0)], luk, vec![q(8.0, 8.0)]].concat());
            p.circle_filled(q(0.0, -5.0), 2.2, kol);
        }
        // krawedz miedzy dwiema powierzchniami przekreslona
        Znak::UsunKrawedz => {
            p.rect_stroke(egui::Rect::from_center_size(c, Vec2::new(18.0, 13.0)), 0.0, Stroke::new(1.0f32, kol));
            for y in [-6.0, -1.5, 3.0] { p.line_segment([q(0.0, y), q(0.0, y + 2.5)], st); }
            p.line_segment([q(-5.0, 5.0), q(5.0, -5.0)], Stroke::new(2.0f32, kol));
        }
        // przekreslone oko
        Znak::Ukryj => {
            for s in [-1.0, 1.0] { linia((0..=12).map(|k| { let t = k as f32 / 12.0; q(-9.0 + 18.0 * t, s * 5.5 * (t * std::f32::consts::PI).sin()) }).collect()); }
            p.circle_filled(c, 2.4, kol);
            p.line_segment([q(-6.0, 7.0), q(6.0, -7.0)], st);
        }
        Znak::Kosz => {
            linia(vec![q(-5.5, -4.0), q(-4.5, 8.0), q(4.5, 8.0), q(5.5, -4.0)]);
            p.line_segment([q(-7.5, -4.5), q(7.5, -4.5)], st);
            linia(vec![q(-2.5, -5.0), q(-2.5, -7.5), q(2.5, -7.5), q(2.5, -5.0)]);
            for x in [-1.7, 1.7] { p.line_segment([q(x, -1.0), q(x, 5.0)], Stroke::new(1.0f32, kol)); }
        }
    }
}
