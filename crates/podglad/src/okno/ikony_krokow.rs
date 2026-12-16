//! Ikony rodzajow krokow w kolumnie historii (prosba uzytkownika 2026-11-29: ikona jednoznacznie pokazuje
//! dzialanie zamiast tekstu `wyciagnij obudowa.sciana(...)`). Rysowane wektorowo w kwadracie, jeden kolor.
//! Rodzaj kroku: `projekt::opis_kroku::Ikona`; uzywa `historia.rs`.
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use projekt::opis_kroku::Ikona;

/// Kolor ikony wg grupy: szkice niebieskie, parametry szare, bryly jasne.
pub(super) fn kolor(i: Ikona) -> Color32 {
    match i {
        Ikona::Parametr => Color32::from_rgb(170, 176, 190),
        Ikona::SzkicProstokat | Ikona::SzkicOkrag | Ikona::SzkicPolilinia | Ikona::Szkic | Ikona::Sciezka | Ikona::Odcisnij => Color32::from_rgb(150, 190, 240),
        Ikona::Zaokraglij | Ikona::Fazuj => Color32::from_rgb(255, 205, 90),
        Ikona::Wytnij | Ikona::Roznica => Color32::from_rgb(240, 150, 130),
        _ => Color32::from_rgb(230, 230, 235),
    }
}

pub(super) fn rysuj(p: &Painter, r: Rect, i: Ikona, kol: Color32) {
    let st = Stroke::new(1.5f32, kol);
    let cienka = Stroke::new(1.0f32, kol);
    let c = r.center();
    let s = r.width() * 0.42;
    let q = |x: f32, y: f32| c + Vec2::new(x, y) * s;
    let linia = |pk: Vec<Pos2>, st: Stroke| { p.add(Shape::line(pk, st)); };
    let grot = |a: Pos2, b: Pos2| {
        let d = (b - a).normalized();
        let n = Vec2::new(-d.y, d.x);
        p.add(Shape::convex_polygon(vec![b, b - d * 4.5 + n * 3.0, b - d * 4.5 - n * 3.0], kol, Stroke::NONE));
    };
    // prostopadloscian w rzucie (podstawa w dol): uzywany przez kilka ikon
    let klocek = |h: f32| {
        let (a, b, cc, d) = (q(-0.9, 0.9), q(0.5, 0.9), q(0.9, 0.55), q(-0.5, 0.55));
        let g = |x: Pos2| x - Vec2::new(0.0, h * s);
        linia(vec![a, b, cc, d, a], cienka);
        linia(vec![g(a), g(b), g(cc), g(d), g(a)], st);
        for x in [a, b, cc] { linia(vec![x, g(x)], cienka); }
    };
    match i {
        Ikona::Parametr => {
            let t = p.layout_no_wrap("x=".into(), egui::FontId::monospace(r.height() * 0.62), kol);
            p.galley(c - t.size() / 2.0, t, kol);
        }
        Ikona::SzkicProstokat => { p.rect_stroke(Rect::from_two_pos(q(-0.9, -0.6), q(0.9, 0.6)), 0.0, st); }
        Ikona::SzkicOkrag => { p.circle_stroke(c, s * 0.85, st); p.circle_filled(c, 1.5, kol); }
        Ikona::SzkicPolilinia => {
            let pk = vec![q(-0.9, 0.7), q(-0.3, -0.6), q(0.35, 0.35), q(0.9, -0.8)];
            linia(pk.clone(), st);
            for x in pk { p.circle_filled(x, 1.8, kol); }
        }
        Ikona::Szkic => { p.rect_stroke(Rect::from_two_pos(q(-0.9, -0.2), q(0.2, 0.8)), 0.0, st); p.circle_stroke(q(0.35, -0.3), s * 0.5, st); }
        Ikona::Sciezka => { linia(vec![q(-0.9, 0.8), q(-0.4, 0.8), q(0.1, 0.5), q(0.4, 0.0), q(0.6, -0.6), q(0.9, -0.85)], st); }
        Ikona::Wyciagnij => {
            // plaski profil i strzalka do gory
            linia(vec![q(-0.9, 0.9), q(0.5, 0.9), q(0.9, 0.55), q(-0.5, 0.55), q(-0.9, 0.9)], st);
            linia(vec![q(0.0, 0.7), q(0.0, -0.75)], st);
            grot(q(0.0, 0.0), q(0.0, -0.95));
        }
        Ikona::WyciagnijSciane => {
            // klocek, gorna sciana wypelniona i strzalka
            klocek(0.6);
            let g = |x: f32, y: f32| q(x, y - 0.6);
            p.add(Shape::convex_polygon(vec![g(-0.9, 0.9), g(0.5, 0.9), g(0.9, 0.55), g(-0.5, 0.55)], kol.gamma_multiply(0.5), Stroke::NONE));
            linia(vec![q(0.0, 0.1), q(0.0, -0.75)], st);
            grot(q(0.0, 0.0), q(0.0, -0.98));
        }
        Ikona::Wytnij => {
            klocek(0.9);
            p.circle_filled(q(0.0, -0.17), s * 0.28, kol);
        }
        Ikona::Zaokraglij | Ikona::Fazuj => {
            // naroze: dwie krawedzie i luk/skos w rogu
            let (a, b) = (q(-0.85, 0.85), q(0.85, -0.85));
            let (n1, n2) = (q(-0.85, -0.15), q(0.15, -0.85));
            linia(vec![a, n1], st);
            linia(vec![n2, b], st);
            if i == Ikona::Fazuj {
                linia(vec![n1, n2], Stroke::new(2.0f32, kol));
            } else {
                let o = q(0.15, -0.15);
                let r0 = s;
                let pk: Vec<Pos2> = (0..=10).map(|k| { let t = std::f32::consts::PI + k as f32 * std::f32::consts::FRAC_PI_2 / 10.0; o + Vec2::new(t.cos(), t.sin()) * r0 }).collect();
                linia(pk, Stroke::new(2.0f32, kol));
            }
            linia(vec![q(-0.85, 0.85), q(0.85, 0.85), q(0.85, -0.85)], cienka);
        }
        Ikona::Skorupa => {
            p.rect_stroke(Rect::from_two_pos(q(-0.9, -0.8), q(0.9, 0.8)), 1.0, st);
            p.rect_stroke(Rect::from_two_pos(q(-0.55, -0.8), q(0.55, 0.45)), 0.0, cienka);
        }
        Ikona::Odcisnij => {
            linia(vec![q(-0.95, 0.9), q(0.55, 0.9), q(0.95, 0.4), q(-0.55, 0.4), q(-0.95, 0.9)], cienka);
            p.circle_stroke(q(0.0, 0.65), s * 0.22, st);
            linia(vec![q(0.0, -0.95), q(0.0, 0.25)], st);
            grot(q(0.0, -0.3), q(0.0, 0.35));
        }
        Ikona::Ujednolic => {
            p.rect_stroke(Rect::from_two_pos(q(-0.9, -0.7), q(0.9, 0.7)), 0.0, st);
            for k in 0..4 { let y = -0.7 + k as f32 * 0.4; linia(vec![q(0.0, y), q(0.0, y + 0.2)], cienka); }
        }
        Ikona::Suma | Ikona::Roznica | Ikona::Wspolna => {
            let (a, b) = (q(-0.35, 0.0), q(0.35, 0.0));
            let rr = s * 0.62;
            match i {
                Ikona::Suma => { p.circle_filled(a, rr, kol.gamma_multiply(0.6)); p.circle_filled(b, rr, kol.gamma_multiply(0.6)); }
                Ikona::Roznica => { p.circle_filled(a, rr, kol.gamma_multiply(0.6)); p.circle_filled(b, rr, Color32::from_rgb(27, 27, 27)); p.circle_stroke(b, rr, cienka); }
                _ => { p.circle_stroke(a, rr, cienka); p.circle_stroke(b, rr, cienka); p.circle_filled(c, rr * 0.45, kol); }
            }
            if i != Ikona::Roznica { p.circle_stroke(a, rr, st); p.circle_stroke(b, rr, st); }
        }
        Ikona::Szyk => { for x in [-0.6, 0.0, 0.6] { for y in [-0.45, 0.45] { p.rect_filled(Rect::from_center_size(q(x, y), Vec2::splat(s * 0.38)), 1.0, kol); } } }
        Ikona::Lustro => {
            linia(vec![q(0.0, -0.95), q(0.0, 0.95)], Stroke::new(1.0f32, kol));
            p.add(Shape::convex_polygon(vec![q(-0.15, -0.6), q(-0.15, 0.6), q(-0.9, 0.6)], kol, Stroke::NONE));
            p.add(Shape::closed_line(vec![q(0.15, -0.6), q(0.15, 0.6), q(0.9, 0.6)], st));
        }
        Ikona::Wstaw => {
            p.rect_stroke(Rect::from_two_pos(q(-0.9, -0.1), q(0.9, 0.9)), 0.0, st);
            linia(vec![q(0.0, -0.95), q(0.0, 0.35)], st);
            grot(q(0.0, -0.2), q(0.0, 0.45));
        }
        Ikona::Kopia => {
            p.rect_stroke(Rect::from_two_pos(q(-0.9, -0.3), q(0.3, 0.9)), 0.0, st);
            p.rect_stroke(Rect::from_two_pos(q(-0.3, -0.9), q(0.9, 0.3)), 0.0, cienka);
        }
        Ikona::Przesun => {
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                linia(vec![c, q(x * 0.95, y * 0.95)], st);
                grot(c, q(x * 0.98, y * 0.98));
            }
        }
        Ikona::Obroc | Ikona::ObrocProfil => {
            let pk: Vec<Pos2> = (0..=16).map(|k| { let t = 0.3 + k as f32 * 5.0 / 16.0; c + Vec2::new(t.cos(), t.sin()) * s * 0.8 }).collect();
            let (a, b) = (pk[pk.len() - 2], pk[pk.len() - 1]);
            linia(pk, st);
            grot(a, b + (b - a) * 1.5);
            if i == Ikona::ObrocProfil { linia(vec![q(0.0, -1.0), q(0.0, 1.0)], Stroke::new(1.0f32, kol.gamma_multiply(0.6))); }
        }
        Ikona::Przeciagnij | Ikona::Przejscie => {
            p.rect_stroke(Rect::from_center_size(q(-0.6, 0.55), Vec2::splat(s * 0.6)), 0.0, st);
            let kon = if i == Ikona::Przejscie { s * 0.4 } else { s * 0.6 };
            p.rect_stroke(Rect::from_center_size(q(0.6, -0.55), Vec2::splat(kon)), 0.0, st);
            linia(vec![q(-0.3, 0.3), q(0.35, -0.35)], cienka);
        }
        Ikona::Wynik => { linia(vec![q(-0.8, 0.0), q(-0.2, 0.6), q(0.85, -0.6)], Stroke::new(2.0f32, kol)); }
        Ikona::Inne => { p.circle_filled(c, 2.0, kol); }
    }
}
