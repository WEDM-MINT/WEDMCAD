//! Ciagniecie krawedzi jak w Plasticity (prosba uzytkownika 2026-11-29): przy zaznaczonych krawedziach kropka-uchwyt
//! na dwusiecznej scian. Ciagniecie na zewnatrz bryly = zaokraglenie (promien), do srodka bryly = faza (wymiar).
//! W trakcie: podglad nakladka (linie styku na obu scianach i profil luku/fazy) + wartosc przy kursorze.
//! Po puszczeniu jeden krok `zaokraglij`/`fazuj` przez probe (`narzedzia.rs` -> `dopisz_krok`).
use super::narzedzia::Narzedzie;
use super::*;
use crate::wektor::{cross, dot, nrm, sub};
use projekt::elementy::Rodzaj;

/// Ciagniecie w toku: punkt startu myszy i wartosc ze znakiem [mm] (+ zaokraglenie, - faza).
pub(super) struct Ciagniecie {
    pub(super) start: Pos2,
    pub(super) wartosc: f64,
}

/// Odcinek krawedzi z kierunkami obu scian: u1/u2 - w scianie, od krawedzi w glab sciany; w - dwusieczna na zewnatrz.
#[derive(Clone, Copy, Debug)]
pub(super) struct Odc {
    pub(super) a: [f64; 3],
    pub(super) b: [f64; 3],
    pub(super) u1: [f64; 3],
    pub(super) u2: [f64; 3],
    pub(super) w: [f64; 3],
}

const ZOLTY: Color32 = Color32::from_rgb(255, 215, 0);
/// Odstep kropki od krawedzi [px], zeby nie zaslaniala klikania w krawedz.
const ODSTEP_PX: f64 = 26.0;

fn f64v(p: [f32; 3]) -> [f64; 3] { [p[0] as f64, p[1] as f64, p[2] as f64] }
fn dodaj(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }

fn odl_od_odcinka(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 < 1e-24 { 0.0 } else { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) };
    let q = dodaj(a, ab, t);
    dot(sub(p, q), sub(p, q)).sqrt()
}

/// Kierunki scian przy odcinku (a, b): trojkaty, na ktorych bokach lezy srodek odcinka, pogrupowane po scianach.
/// `trojkaty` - (wierzcholki, numer sciany). Zwraca None, gdy przy odcinku nie ma dwoch roznych scian.
pub(super) fn odcinek(a: [f64; 3], b: [f64; 3], trojkaty: &[([[f64; 3]; 3], u32)], eps: f64) -> Option<Odc> {
    let m = dodaj(a, sub(b, a), 0.5);
    let t = nrm(sub(b, a));
    let mut sciany: Vec<(u32, [f64; 3], [f64; 3])> = vec![]; // (numer, suma normalnych, suma kierunkow w glab)
    for (p, nr) in trojkaty {
        if !(0..3).any(|i| odl_od_odcinka(m, p[i], p[(i + 1) % 3]) < eps) { continue; }
        let n = nrm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        let c = [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
        let mut v = sub(c, m);
        v = dodaj(v, t, -dot(v, t));
        v = dodaj(v, n, -dot(v, n));
        match sciany.iter_mut().find(|s| s.0 == *nr) {
            Some(s) => { s.1 = dodaj(s.1, n, 1.0); s.2 = dodaj(s.2, nrm(v), 1.0); }
            None => sciany.push((*nr, n, nrm(v))),
        }
    }
    if sciany.len() < 2 { return None; }
    let (n1, n2) = (nrm(sciany[0].1), nrm(sciany[1].1));
    let (u1, u2) = (nrm(sciany[0].2), nrm(sciany[1].2));
    let s = dodaj(n1, n2, 1.0);
    if dot(s, s) < 1e-12 { return None; }
    Some(Odc { a, b, u1, u2, w: nrm(s) })
}

/// Profil w punkcie p krawedzi dla wartosci v (+ promien zaokraglenia, - wymiar fazy): punkty od sciany 1 do sciany 2.
pub(super) fn profil(o: &Odc, p: [f64; 3], v: f64) -> Vec<[f64; 3]> {
    let r = v.abs();
    let cos_a = dot(o.u1, o.u2).clamp(-0.999, 0.999);
    let alfa = cos_a.acos(); // kat miedzy scianami (od strony materialu albo powietrza - profil i tak lezy miedzy u1 i u2)
    if v < 0.0 { return vec![dodaj(p, o.u1, r), dodaj(p, o.u2, r)]; }
    let s = r / (alfa / 2.0).tan();
    let (t1, t2) = (dodaj(p, o.u1, s), dodaj(p, o.u2, s));
    let dw = nrm(dodaj(o.u1, o.u2, 1.0));
    let c = dodaj(p, dw, r / (alfa / 2.0).sin());
    let (x, y) = (sub(t1, c), sub(t2, c));
    let beta = std::f64::consts::PI - alfa;
    let n = 12;
    (0..=n).map(|k| {
        // slerp miedzy x i y (oba dlugosci r)
        let t = k as f64 / n as f64;
        let (sa, sb) = (((1.0 - t) * beta).sin(), (t * beta).sin());
        let sb0 = beta.sin().max(1e-9);
        [0, 1, 2].map(|i| c[i] + (x[i] * sa + y[i] * sb) / sb0)
    }).collect()
}

impl App {
    /// Odcinki zaznaczonych krawedzi z kierunkami scian (tylko gdy zaznaczone same krawedzie jednej bryly).
    fn odcinki_zaznaczonych(&self) -> Vec<Odc> {
        if self.zazn.is_empty() || !self.zazn.iter().all(|e| e.rodzaj == Rodzaj::Krawedz && e.bryla == self.zazn[0].bryla) { return vec![]; }
        let mut out = vec![];
        for s in self.siatki.iter().filter(|s| s.nazwa == self.zazn[0].bryla) {
            let tr: Vec<([[f64; 3]; 3], u32)> = s.trojkaty.iter().zip(&s.sciana_trojkata).map(|(t, n)| (t.map(f64v), *n)).collect();
            let eps0 = s.obwiednia().map(|(a, b)| (0..3).map(|i| b[i] - a[i]).fold(0.0, f64::max) * 1e-4).unwrap_or(1e-3).max(1e-4);
            for (o, k) in s.krawedzie.iter().zip(&s.krawedz_odcinka) {
                if !self.zazn.iter().any(|e| e.numer == *k) { continue; }
                // krawedz krzywa: jej odcinki i brzeg siatki scian dzielone osobno, rozjezdzaja sie o strzalke luku
                let (a, b) = (f64v(o[0]), f64v(o[1]));
                let dl = dot(sub(b, a), sub(b, a)).sqrt();
                let eps = eps0 + if self.zazn.iter().any(|e| e.numer == *k && e.opis.typ != "linia") { 0.06 + 0.05 * dl } else { 0.0 };
                if let Some(od) = odcinek(a, b, &tr, eps) { out.push(od); }
            }
        }
        out
    }

    /// Kropka przy zaznaczonych krawedziach, ciagniecie i podglad. Wywolywane w widoku po rysowaniu zaznaczenia.
    pub(super) fn obsluz_krawedz(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let pracuje = self.przetwarza();
        let odc = self.odcinki_zaznaczonych();
        let Some(k) = self.kotwica.clone() else { self.ciag_kraw = None; return };
        if odc.is_empty() || self.miniatura { self.ciag_kraw = None; return; }
        // odcinek najblizej miejsca klikniecia: tam kropka
        let o0 = *odc.iter().min_by(|x, y| odl_od_odcinka(k.punkt, x.a, x.b).total_cmp(&odl_od_odcinka(k.punkt, y.a, y.b))).unwrap();
        let p0 = { let ab = sub(o0.b, o0.a); let l2 = dot(ab, ab).max(1e-24); dodaj(o0.a, ab, (dot(sub(k.punkt, o0.a), ab) / l2).clamp(0.0, 1.0)) };
        let (Some(sp), Some(sw)) = (self.ekran(rect, p0), self.ekran(rect, dodaj(p0, o0.w, 1.0))) else { return };
        let px_mm = (sw - sp).length() as f64; // piksele na 1 mm wzdluz dwusiecznej (na ekranie)
        let kier = if px_mm > 1e-3 { (sw - sp) / px_mm as f32 } else { Vec2::new(0.0, -1.0) };
        let px_mm = px_mm.max(1e-3);
        let v = self.ciag_kraw.as_ref().map(|c| c.wartosc).unwrap_or(0.0);
        let odstep = ODSTEP_PX / px_mm.max(ODSTEP_PX / 40.0).min(1e6);
        let kropka = self.ekran(rect, dodaj(p0, o0.w, odstep + v)).unwrap_or(sp + kier * ODSTEP_PX as f32);
        let painter = ui.painter_at(rect);
        // podglad
        if v != 0.0 {
            let st = Stroke::new(2.0f32, ZOLTY);
            let co = (odc.len() / 8).max(1);
            for (i, o) in odc.iter().enumerate() {
                let (pa, pb) = (profil(o, o.a, v), profil(o, o.b, v));
                for (x, y) in [(pa[0], pb[0]), (pa[pa.len() - 1], pb[pb.len() - 1])] {
                    if let (Some(x), Some(y)) = (self.ekran(rect, x), self.ekran(rect, y)) { painter.line_segment([x, y], st); }
                }
                let rysuj = |pr: &[[f64; 3]]| {
                    let e: Vec<Pos2> = pr.iter().filter_map(|q| self.ekran(rect, *q)).collect();
                    if e.len() >= 2 { painter.add(egui::Shape::line(e, st)); }
                };
                if i % co == 0 { rysuj(&pa); }
                if i + 1 == odc.len() { rysuj(&pb); }
            }
        }
        // kropka z kreska do krawedzi
        let id = ui.id().with("kropka_krawedzi");
        let r = ui.interact(egui::Rect::from_center_size(kropka, Vec2::splat(20.0)), id, Sense::click_and_drag());
        let aktywny = r.hovered() || r.dragged() || self.ciag_kraw.is_some();
        painter.line_segment([sp, kropka], Stroke::new(1.5f32, Color32::from_rgba_unmultiplied(255, 215, 0, 170)));
        painter.circle(kropka, if aktywny { 7.0 } else { 5.5 }, if aktywny { ZOLTY } else { Color32::from_rgb(230, 200, 60) }, Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54)));
        // pisanie liczby przy zaznaczonych krawedziach otwiera pole: dodatnia = zaokraglenie, ujemna = faza (jak w Shapr3D)
        if !pracuje && self.ciag_kraw.is_none() && self.pole.is_none() && ui.ctx().memory(|m| m.focused().is_none()) {
            let znak = ui.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Text(t) if t.chars().all(|c| c.is_ascii_digit() || c == '-' || c == ',' || c == '.') => Some(t.clone()),
                _ => None,
            }));
            if let Some(t) = znak { self.pole = Some((Narzedzie::Zaokraglij, t, false)); }
        }
        if !pracuje && r.drag_started() { self.ciag_kraw = Some(Ciagniecie { start: r.interact_pointer_pos().unwrap_or(kropka), wartosc: 0.0 }); }
        let Some(c) = &self.ciag_kraw else { return };
        // wartosc przy kursorze
        let t = if c.wartosc > 0.0 { format!("R {} mm", projekt::reguly::liczba(c.wartosc)) } else if c.wartosc < 0.0 { format!("faza {} mm", projekt::reguly::liczba(-c.wartosc)) } else { "0".into() };
        let (wcisniety, mysz, shift) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.modifiers.shift));
        let poz = if self.zrzut.is_some() { kropka } else { mysz.unwrap_or(kropka) } + Vec2::new(16.0, -18.0);
        let g = painter.layout_no_wrap(t, egui::FontId::proportional(13.0), Color32::WHITE);
        painter.rect_filled(egui::Rect::from_min_size(poz - Vec2::new(4.0, 2.0), g.size() + Vec2::new(8.0, 4.0)), 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
        painter.galley(poz, g, Color32::WHITE);
        if self.zrzut.is_some() { return; } // zrzut testowy: wartosc z --wykonaj, bez myszy
        let Some(m) = mysz else { return };
        let krok = if shift { 0.1 } else { 0.5 };
        let nowa = ((m - c.start).dot(kier) as f64 / px_mm / krok).round() * krok;
        ui.ctx().request_repaint();
        if wcisniety {
            if let Some(c) = &mut self.ciag_kraw { c.wartosc = nowa; }
            return;
        }
        let c = self.ciag_kraw.take().unwrap();
        if c.wartosc > 0.0 { self.dopisz_krok(Narzedzie::Zaokraglij, c.wartosc); }
        else if c.wartosc < 0.0 { self.dopisz_krok(Narzedzie::Fazuj, -c.wartosc); }
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    /// Gorna krawedz kostki x=10 (sciana gora z=10 i bok x=10).
    fn kostka_krawedz() -> Option<Odc> {
        let tr = vec![
            ([[0.0, 0.0, 10.0], [10.0, 0.0, 10.0], [10.0, 10.0, 10.0]], 1), // gora, normalna +Z
            ([[10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [10.0, 10.0, 10.0]], 2), // bok, normalna +X
            ([[10.0, 0.0, 0.0], [10.0, 10.0, 10.0], [10.0, 0.0, 10.0]], 2),
        ];
        odcinek([10.0, 0.0, 10.0], [10.0, 10.0, 10.0], &tr, 1e-4)
    }

    #[test]
    fn kierunki_na_kostce() {
        let o = kostka_krawedz().expect("dwie sciany");
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert!((o.w[0] - s).abs() < 1e-9 && (o.w[2] - s).abs() < 1e-9, "{:?}", o.w);
        let (a, b) = if o.u1[0] < -0.5 { (o.u1, o.u2) } else { (o.u2, o.u1) };
        assert!((a[0] + 1.0).abs() < 1e-9, "gora w glab -X: {a:?}");
        assert!((b[2] + 1.0).abs() < 1e-9, "bok w glab -Z: {b:?}");
    }

    #[test]
    fn profil_zaokraglenia_i_fazy() {
        let o = kostka_krawedz().unwrap();
        let p = [10.0, 5.0, 10.0];
        let f = profil(&o, p, -2.0);
        assert_eq!(f.len(), 2);
        let z = profil(&o, p, 2.0);
        // styczne o 2 mm od krawedzi, srodek luku w (8, 5, 8): wszystkie punkty w odleglosci 2
        for q in &z { let d = sub(*q, [8.0, 5.0, 8.0]); assert!((dot(d, d).sqrt() - 2.0).abs() < 1e-9, "{q:?}"); }
        let k = z[z.len() / 2];
        assert!(k[0] > 9.0 && k[2] > 9.0, "luk wypukly w strone krawedzi: {k:?}");
    }
}
