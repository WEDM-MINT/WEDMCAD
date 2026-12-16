//! Ciagniecie sciany jak w Plasticity (prosba uzytkownika 2026-11-29): przy zaznaczonych plaskich scianach strzalka
//! wzdluz normalnej. Ciagniecie na zewnatrz = dodaje material, do srodka = zabiera (krok `wyciagnij BRYLA.sciana(...) o D`).
//! W trakcie: obrys scian przesuniety o D + wartosc przy kursorze. Po puszczeniu krok przez probe (`narzedzia.rs`).
//! Sciany walcowe (prosba 2026-11-29: "odsuwanie powierzchni cylindrycznych"): strzalka wzdluz promienia w punkcie
//! klikniecia, obrys odsuwany promieniowo - walek grubszy/cienszy, otwor wezszy/szerszy (ten sam krok `wyciagnij`).
//! Przyciaganie do licowania z innymi scianami: `licowanie.rs` (sciana docelowa podswietlona na turkusowo).
use super::narzedzia::Narzedzie;
use super::*;
use crate::wektor::{cross, dot, sub};
use projekt::elementy::Rodzaj;
use std::collections::HashMap;

/// Ciagniecie w toku: punkt startu myszy i odleglosc [mm] (+ na zewnatrz).
pub(super) struct Pchniecie {
    pub(super) start: Pos2,
    pub(super) wartosc: f64,
    /// sciana, z ktora ciagnieta sie licuje (przyciagnieta wartosc)
    pub(super) lic: Option<super::licowanie::Lico>,
}

const ZOLTY: Color32 = Color32::from_rgb(255, 215, 0);
const DLUGOSC_PX: f32 = 46.0;
const TURKUS: Color32 = Color32::from_rgb(64, 224, 208);
/// Odleglosc na ekranie, z ktorej strzalka przyciaga do licowania [px].
const PROG_LICA_PX: f64 = 8.0;

fn f64v(p: [f32; 3]) -> [f64; 3] { [p[0] as f64, p[1] as f64, p[2] as f64] }
fn przes(p: [f64; 3], n: [f64; 3], d: f64) -> [f64; 3] { [p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d] }
fn jedn(v: [f64; 3]) -> Option<[f64; 3]> { let l = dot(v, v).sqrt(); (l > 1e-12).then(|| v.map(|x| x / l)) }
/// Skladowa wektora prostopadla do osi `a` (jednostkowej).
fn prost(v: [f64; 3], a: [f64; 3]) -> [f64; 3] { przes(v, a, -dot(v, a)) }

/// Kierunek odsuwania sciany: plaska - stala normalna; walec - promieniowo od osi (znak 1 = na zewnatrz bryly od osi, -1 = do osi, np. otwor).
#[derive(Clone, Copy)]
pub(super) enum Kier { Stala([f64; 3]), Walec { srodek: [f64; 3], os: [f64; 3], r: f64, znak: f64 } }

impl Kier {
    /// Kierunek (na zewnatrz bryly) w punkcie sciany.
    fn w(&self, p: [f64; 3]) -> [f64; 3] {
        match *self {
            Kier::Stala(n) => n,
            Kier::Walec { srodek, os, znak, .. } => jedn(prost(sub(p, srodek), os)).unwrap_or(os).map(|x| x * znak),
        }
    }
    /// Czy punkt lezy na powierzchni tej sciany.
    fn lezy(&self, p: [f64; 3], na: [f64; 3]) -> bool {
        match *self {
            Kier::Stala(n) => dot(sub(p, na), n).abs() < 1e-3,
            Kier::Walec { srodek, os, r, .. } => { let q = prost(sub(p, srodek), os); (dot(q, q).sqrt() - r).abs() < 0.02 * r.max(1.0) }
        }
    }
    /// Os walca z trojkatow sciany: srodek = okrag przez trzy odlegle wierzcholki (w plaszczyznie prostopadlej do osi),
    /// znak z obrotu trojkatow (zwrot = na zewnatrz bryly): od osi = walek, do osi = otwor.
    pub(super) fn walec(os: [f64; 3], r: f64, tr: &[[[f64; 3]; 3]]) -> Option<Kier> {
        let os = jedn(os)?;
        let w: Vec<[f64; 3]> = tr.iter().flatten().map(|v| prost(*v, os)).collect();
        let a = *w.first()?;
        let odl = |p: [f64; 3], q: [f64; 3]| { let d = sub(p, q); dot(d, d) };
        let b = *w.iter().max_by(|p, q| odl(**p, a).total_cmp(&odl(**q, a)))?;
        let pole = |p: [f64; 3]| { let c = cross(sub(b, a), sub(p, a)); dot(c, c) };
        let c = *w.iter().max_by(|p, q| pole(**p).total_cmp(&pole(**q)))?;
        // srodek okregu przez a, b, c (wzor z iloczynow wektorowych)
        let (u, v) = (sub(b, a), sub(c, a));
        let n = cross(u, v);
        let nn = dot(n, n);
        let srodek = if nn > 1e-12 {
            let t = cross(przes(v.map(|x| x * dot(u, u)), u, -dot(v, v)), n).map(|x| x / (2.0 * nn));
            [a[0] + t[0], a[1] + t[1], a[2] + t[2]]
        } else {
            // za malo punktow (bardzo waski pas) - srodek z normalnej trojkata
            let t = tr.iter().find(|t| jedn(cross(sub(t[1], t[0]), sub(t[2], t[0]))).is_some())?;
            przes(prost(t[0], os), jedn(prost(jedn(cross(sub(t[1], t[0]), sub(t[2], t[0])))?, os))?, -r)
        };
        // srodek w plaszczyznie przez poczatek ukladu (rzut) - wystarczy, bo kierunek liczony prostopadle do osi
        let t = tr.iter().find(|t| jedn(cross(sub(t[1], t[0]), sub(t[2], t[0]))).is_some())?;
        let nt = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let g = [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0);
        let znak = if dot(nt, prost(sub(g, srodek), os)) >= 0.0 { 1.0 } else { -1.0 };
        Some(Kier::Walec { srodek, os, r, znak })
    }
}

/// Brzeg zbioru trojkatow: boki, ktore wystepuja tylko raz.
pub(super) fn brzeg(trojkaty: &[[[f64; 3]; 3]]) -> Vec<([f64; 3], [f64; 3])> {
    let klucz = |p: [f64; 3]| p.map(|x| (x * 1e4).round() as i64);
    let mut boki: HashMap<([i64; 3], [i64; 3]), (usize, [f64; 3], [f64; 3])> = HashMap::new();
    for t in trojkaty {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (ka, kb) = (klucz(a), klucz(b));
            let k = if ka < kb { (ka, kb) } else { (kb, ka) };
            boki.entry(k).or_insert((0, a, b)).0 += 1;
        }
    }
    boki.into_values().filter(|(n, ..)| *n == 1).map(|(_, a, b)| (a, b)).collect()
}

impl App {
    /// Zaznaczone same plaskie lub walcowe sciany jednej bryly: (kierunek odsuwania, punkt na scianie, brzeg) kazdej.
    pub(super) fn sciany_zaznaczone(&self) -> Vec<(Kier, [f64; 3], Vec<([f64; 3], [f64; 3])>)> {
        if self.zazn.is_empty() || !self.zazn.iter().all(|e| e.rodzaj == Rodzaj::Sciana && odsuwalna(&e.opis.typ) && e.bryla == self.zazn[0].bryla) { return vec![]; }
        let mut w = vec![];
        for e in &self.zazn {
            let tr: Vec<[[f64; 3]; 3]> = self.siatki.iter().filter(|s| s.nazwa == e.bryla)
                .flat_map(|s| s.trojkaty.iter().zip(&s.sciana_trojkata).filter(|(_, n)| **n == e.numer).map(|(t, _)| t.map(f64v)))
                .collect();
            let k = if e.opis.typ == "walec" { match Kier::walec(e.opis.kierunek, e.opis.promien, &tr) { Some(k) => k, None => return vec![] } } else { Kier::Stala(e.opis.kierunek) };
            w.push((k, e.opis.srodek, brzeg(&tr)));
        }
        w
    }

    /// Strzalka przy zaznaczonych scianach, ciagniecie i podglad. Wywolywane w widoku po rysowaniu zaznaczenia.
    pub(super) fn obsluz_sciane(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let pracuje = self.przetwarza();
        let sc = self.sciany_zaznaczone();
        let Some(k) = self.kotwica.clone() else { self.ciag_sciany = None; return };
        if sc.is_empty() || self.miniatura || self.rys.is_some() { self.ciag_sciany = None; return; }
        // sciana, na ktorej kliknieto (kotwica lezy w jej plaszczyznie)
        let i0 = sc.iter().position(|(kr, na, _)| kr.lezy(k.punkt, *na)).unwrap_or(0);
        let n = sc[i0].0.w(k.punkt);
        let v = self.ciag_sciany.as_ref().map(|c| c.wartosc).unwrap_or(0.0);
        let p0 = przes(k.punkt, n, v);
        let (Some(sp), Some(sn)) = (self.ekran(rect, p0), self.ekran(rect, przes(p0, n, 1.0))) else { return };
        let px_mm = (sn - sp).length() as f64;
        let kier = if px_mm > 1e-3 { (sn - sp) / px_mm as f32 } else { Vec2::new(0.0, -1.0) };
        let px_mm = px_mm.max(1e-3);
        let painter = ui.painter_at(rect);
        // podglad: obrys scian przesuniety o v i laczniki w narozach
        if v != 0.0 {
            let st = Stroke::new(2.0f32, ZOLTY);
            for (kr, _, b) in &sc {
                let co = (b.len() / 16).max(1);
                for (j, (a, c)) in b.iter().enumerate() {
                    let (pa, pc) = (przes(*a, kr.w(*a), v), przes(*c, kr.w(*c), v));
                    if let (Some(x), Some(y)) = (self.ekran(rect, pa), self.ekran(rect, pc)) { painter.line_segment([x, y], st); }
                    if j % co == 0 { if let (Some(x), Some(y)) = (self.ekran(rect, *a), self.ekran(rect, pa)) { painter.line_segment([x, y], Stroke::new(1.0f32, ZOLTY)); } }
                }
            }
        }
        // strzalka: trzon od sciany, grot do chwytania
        let koniec = sp + kier * DLUGOSC_PX;
        let id = ui.id().with("strzalka_sciany");
        let r = ui.interact(egui::Rect::from_center_size(koniec, Vec2::splat(24.0)), id, Sense::click_and_drag());
        let aktywny = r.hovered() || r.dragged() || self.ciag_sciany.is_some();
        let kol = if aktywny { ZOLTY } else { Color32::from_rgb(230, 200, 60) };
        painter.line_segment([sp, koniec], Stroke::new(3.0f32, kol));
        let bok = Vec2::new(-kier.y, kier.x);
        painter.add(egui::Shape::convex_polygon(vec![koniec + kier * 12.0, koniec + bok * 7.0, koniec - bok * 7.0], kol, Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54))));
        if !pracuje && r.drag_started() { self.ciag_sciany = Some(Pchniecie { start: r.interact_pointer_pos().unwrap_or(koniec), wartosc: 0.0, lic: None }); }
        let Some(c) = &self.ciag_sciany else { return };
        let pomin: Vec<(String, u32)> = self.zazn.iter().map(|e| (e.bryla.clone(), e.numer)).collect();
        let lica = super::licowanie::kandydaci(&sc[i0].0, sc[i0].1, &self.siatki, &pomin);
        // sciana docelowa licowania: turkusowy obrys
        let lic = if self.zrzut.is_some() { lica.iter().find(|l| (l.d - c.wartosc).abs() < 1e-6).cloned() } else { c.lic.clone() };
        if let Some(l) = &lic {
            if let Some(s) = self.siatki.iter().find(|s| s.nazwa == l.bryla) {
                for (a, b) in brzeg(&super::licowanie::trojkaty(s, l.numer)) {
                    if let (Some(x), Some(y)) = (self.ekran(rect, a), self.ekran(rect, b)) { painter.line_segment([x, y], Stroke::new(2.5f32, TURKUS)); }
                }
            }
        }
        let t = format!("{}{} mm", if c.wartosc > 0.0 { "+" } else { "" }, projekt::reguly::liczba(c.wartosc));
        let (wcisniety, mysz, shift) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.modifiers.shift));
        let poz = if self.zrzut.is_some() { koniec } else { mysz.unwrap_or(koniec) } + Vec2::new(16.0, -18.0);
        let g = painter.layout_no_wrap(t, egui::FontId::proportional(13.0), Color32::WHITE);
        painter.rect_filled(egui::Rect::from_min_size(poz - Vec2::new(4.0, 2.0), g.size() + Vec2::new(8.0, 4.0)), 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
        painter.galley(poz, g, Color32::WHITE);
        if self.zrzut.is_some() { return; } // zrzut testowy: wartosc z --wykonaj, bez myszy
        let Some(m) = mysz else { return };
        let krok = if shift { 0.1 } else { 0.5 };
        let surowa = (m - c.start).dot(kier) as f64 / px_mm;
        let lic = super::licowanie::najblizsze(surowa, &lica, PROG_LICA_PX / px_mm).cloned();
        let nowa = lic.as_ref().map(|l| l.d).unwrap_or((surowa / krok).round() * krok);
        ui.ctx().request_repaint();
        if wcisniety {
            if let Some(c) = &mut self.ciag_sciany { c.wartosc = nowa; c.lic = lic; }
            return;
        }
        let c = self.ciag_sciany.take().unwrap();
        if c.wartosc != 0.0 { self.dopisz_krok(Narzedzie::Wyciagnij, c.wartosc); }
    }
}

/// Rodzaje scian, ktore da sie odsuwac strzalka (`wyciagnij BRYLA.sciana(...) o D`).
pub(super) fn odsuwalna(typ: &str) -> bool { typ == "plaszczyzna" || typ == "walec" }

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn brzeg_kwadratu() {
        let t = [[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]], [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]];
        assert_eq!(brzeg(&t).len(), 4); // przekatna wewnatrz odpada
    }
    /// pas walca r=5 wokol Z: trojkaty zwrocone na zewnatrz = walek, do srodka = otwor
    fn pas(na_zew: bool) -> Vec<[[f64; 3]; 3]> {
        let p = |k: f64, z: f64| { let a = k * 0.3; [5.0 * a.cos() + 10.0, 5.0 * a.sin(), z] };
        (0..6).map(|k| { let k = k as f64; let t = [p(k, 0.0), p(k + 1.0, 0.0), p(k + 1.0, 3.0)]; if na_zew { t } else { [t[0], t[2], t[1]] } }).collect()
    }
    #[test]
    fn walec_walek_i_otwor() {
        for (na_zew, znak_ok) in [(true, 1.0), (false, -1.0)] {
            let Some(Kier::Walec { srodek, znak, .. }) = Kier::walec([0.0, 0.0, 1.0], 5.0, &pas(na_zew)) else { panic!() };
            assert!((srodek[0] - 10.0).abs() < 1e-9 && srodek[1].abs() < 1e-9, "{srodek:?}");
            assert_eq!(znak, znak_ok);
        }
    }
}
