//! Pasek rysowania (prosba uzytkownika 2026-11-29): waska pionowa kolumna ikon obok rozmowy z agentem.
//! Polilinia, prostokat, okrag - rysowane myszą na plaszczyznie roboczej (`robocza.rs`) albo na plycie z=0,
//! punkty przyciagane co 1 mm (Shift = co 0,1 mm). Gotowy ksztalt = nowy `szkic` na koncu pliku (przez probe).
//! Polilinia: klik = punkt, klik w pierwszy punkt = zamknij, dwuklik/Enter = zakoncz otwarta. Esc = przerwij / wyjdz z narzedzia.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum NarzRys {
    Polilinia,
    Prostokat,
    Okrag,
}

/// Rysowanie w toku: narzedzie i wskazane punkty (wspolrzedne szkicu).
pub(super) struct Rysowanie {
    pub(super) narz: NarzRys,
    pub(super) punkty: Vec<[f64; 2]>,
}

/// Plaszczyzna szkicu: tekst po `na` w `.bryla` i uklad wspolrzednych szkicu (poczatek, osie x/y, normalna).
/// Osiowa (`XY`/`XZ`/`YZ` z przesunieciem): wspolrzedne szkicu = globalne. Ukosna (`na BRYLA.sciana(...)`):
/// uklad liczony tym samym wzorem co w modelu (`model::przebudowa` `ramka`), zeby rysunek trafial w sciane.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Plaszcz {
    pub(super) na: String,
    pub(super) o: [f64; 3],
    pub(super) x: [f64; 3],
    pub(super) y: [f64; 3],
    pub(super) n: [f64; 3],
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }

impl Plaszcz {
    /// Plaszczyzna osiowa: `os` = numer osi normalnej (0 = YZ, 1 = XZ, 2 = XY), `wart` = polozenie na tej osi.
    pub(super) fn osiowa(os: usize, wart: f64) -> Plaszcz {
        let e = |i: usize| { let mut v = [0.0; 3]; v[i] = 1.0; v };
        let (nazwa, a, b) = match os { 2 => ("XY", 0, 1), 1 => ("XZ", 0, 2), _ => ("YZ", 1, 2) };
        let przes = if wart != 0.0 { format!(" {}={}", ["x", "y", "z"][os], ln(wart)) } else { String::new() };
        Plaszcz { na: format!("{nazwa}{przes}"), o: { let mut o = [0.0; 3]; o[os] = wart; o }, x: e(a), y: e(b), n: e(os) }
    }
    /// Plaszczyzna na scianie ukosnej `na` (np. `b1.sciana(zawiera 1,2,3)`) o normalnej `nn` przez punkt `c`.
    pub(super) fn ukosna(na: String, nn: [f64; 3], c: [f64; 3]) -> Plaszcz {
        let mut x = [1.0 - nn[0] * nn[0], -nn[0] * nn[1], -nn[0] * nn[2]];
        if dot(x, x).sqrt() < 1e-6 { x = [0.0, 1.0, 0.0]; }
        let l = dot(x, x).sqrt();
        let x = [x[0] / l, x[1] / l, x[2] / l];
        let y = [nn[1] * x[2] - nn[2] * x[1], nn[2] * x[0] - nn[0] * x[2], nn[0] * x[1] - nn[1] * x[0]];
        let d = dot(nn, c);
        Plaszcz { na, o: [nn[0] * d, nn[1] * d, nn[2] * d], x, y, n: nn }
    }
    pub(super) fn swiat(&self, p: [f64; 2]) -> [f64; 3] {
        [0, 1, 2].map(|i| self.o[i] + p[0] * self.x[i] + p[1] * self.y[i])
    }
    pub(super) fn lokal(&self, w: [f64; 3]) -> [f64; 2] {
        let d = [w[0] - self.o[0], w[1] - self.o[1], w[2] - self.o[2]];
        [dot(d, self.x), dot(d, self.y)]
    }
    /// Punkt lezy na plaszczyznie -> wspolrzedne szkicu.
    pub(super) fn na(&self, w: [f64; 3]) -> Option<[f64; 2]> {
        let d = [w[0] - self.o[0], w[1] - self.o[1], w[2] - self.o[2]];
        (dot(d, self.n).abs() < 1e-3).then(|| self.lokal(w))
    }
    /// Promien (poczatek, kierunek) przecina plaszczyzne -> wspolrzedne szkicu.
    pub(super) fn przeciecie(&self, o: [f64; 3], d: [f64; 3]) -> Option<[f64; 2]> {
        let dn = dot(d, self.n);
        if dn.abs() < 1e-6 { return None; }
        let t = dot([self.o[0] - o[0], self.o[1] - o[1], self.o[2] - o[2]], self.n) / dn;
        Some(self.lokal([0, 1, 2].map(|i| o[i] + d[i] * t)))
    }
    /// Kierunek `k` prostopadly do plaszczyzny (np. normalna sciany lezacej na niej, os okregu w niej).
    pub(super) fn prostopadly(&self, k: [f64; 3]) -> bool { dot(k, self.n).abs() > 0.999 }
}

fn ln(v: f64) -> String { projekt::reguly::liczba((v * 1000.0).round() / 1000.0) }
fn pt(p: [f64; 2]) -> String { format!("{},{}", ln(p[0]), ln(p[1])) }
fn odl(a: [f64; 2], b: [f64; 2]) -> f64 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() }

/// Linia szkicu w `.bryla`.
pub(super) fn tekst_szkicu(nazwa: &str, pl: &Plaszcz, narz: NarzRys, p: &[[f64; 2]], zamknieta: bool) -> String {
    let el = match narz {
        NarzRys::Polilinia => format!("polilinia {}{}", p.iter().map(|q| pt(*q)).collect::<Vec<_>>().join(" "), if zamknieta { " zamknieta" } else { "" }),
        NarzRys::Prostokat => format!("prostokat {} {}", pt([p[0][0].min(p[1][0]), p[0][1].min(p[1][1])]), pt([p[0][0].max(p[1][0]), p[0][1].max(p[1][1])])),
        NarzRys::Okrag => format!("okrag {} r={}", pt(p[0]), ln(odl(p[0], p[1]))),
    };
    format!("szkic {nazwa} na {}: {el}", pl.na)
}

/// Ikona narzedzia w kwadracie `r`.
fn ikona(p: &egui::Painter, r: egui::Rect, n: NarzRys, kol: Color32) {
    let st = Stroke::new(1.8f32, kol);
    let c = r.center();
    let q = |x: f32, y: f32| c + Vec2::new(x, y) * (r.width() * 0.32);
    match n {
        NarzRys::Polilinia => {
            let pk = vec![q(-1.0, 0.8), q(-0.3, -0.7), q(0.4, 0.4), q(1.0, -0.9)];
            p.add(egui::Shape::line(pk.clone(), st));
            for x in pk { p.circle_filled(x, 2.2, kol); }
        }
        NarzRys::Prostokat => { p.rect_stroke(egui::Rect::from_two_pos(q(-1.0, -0.7), q(1.0, 0.7)), 0.0, st); }
        NarzRys::Okrag => { p.circle_stroke(c, r.width() * 0.32, st); p.circle_filled(c, 1.8, kol); }
    }
}

impl App {
    /// Tekst dymka ikony: nazwa ze skrotem klawiszowym z ustawien (pierwsza linia `opis`), reszta opisu, powod wylaczenia.
    pub(super) fn dymek(&self, dzialanie: &str, opis: &str, wylaczona: Option<&str>) -> String {
        let (nazwa, reszta) = opis.split_once('\n').map(|(a, b)| (a, Some(b))).unwrap_or((opis, None));
        let mut t = match self.ustawienia.skroty.skrot(dzialanie) { Some(k) => format!("{nazwa}   [{}]", k.tekst()), None => nazwa.to_string() };
        if let Some(r) = reszta { t.push('\n'); t.push_str(r); }
        if let Some(w) = wylaczona { t.push_str(&format!("\n({w})")); }
        t
    }

    /// Zaznaczona (dwuklikiem) plaska sciana bryly staje sie plaszczyzna robocza przy wyborze narzedzia rysowania
    /// (prosba 29.11) - rysunek na niej odciska sie w bryle i da sie go wyciagac. Widok zostaje.
    pub(super) fn plaszczyzna_ze_sciany(&mut self) {
        if self.zazn.len() == 1 && self.zazn[0].rodzaj == projekt::elementy::Rodzaj::Sciana && self.zazn[0].opis.typ == "plaszczyzna" {
            let a = self.aspekt;
            self.ustaw_robocza_z(a, false);
        }
    }

    /// Plaszczyzna, na ktorej sie rysuje: robocza (sciana osiowa: `XY`/`XZ`/`YZ` z przesunieciem; ukosna: `na BRYLA.sciana(...)`)
    /// albo plyta z=0.
    pub(super) fn plaszczyzna_rys(&self) -> Option<Plaszcz> {
        let Some(r) = &self.robocza else { return Some(Plaszcz::osiowa(2, 0.0)) };
        match (0..3).find(|&i| r.n[i].abs() > 0.999) {
            Some(n) => Some(Plaszcz::osiowa(n, r.srodek[n])),
            None => r.sciana.as_ref().map(|(na, c)| Plaszcz::ukosna(na.clone(), r.n, *c)),
        }
    }

    /// Waska kolumna ikon obok rozmowy z agentem (wywolac po `panel_notatek`, wtedy staje po jej lewej).
    pub(super) fn pasek_rysowania(&mut self, ctx: &egui::Context) {
        let mozna = self.plaszczyzna_rys().is_some();
        egui::SidePanel::right("rysowanie").exact_width(38.0).resizable(false).show(ctx, |ui| {
            ui.add_space(6.0);
            for n in [NarzRys::Polilinia, NarzRys::Prostokat, NarzRys::Okrag] {
                let (r, p) = ui.allocate_painter(Vec2::splat(30.0), if mozna { Sense::click() } else { Sense::hover() });
                let wl = self.rys.as_ref().map(|x| x.narz == n).unwrap_or(false);
                if wl || r.hovered() { p.rect_filled(r.rect, 4.0, if wl { Color32::from_rgb(75, 40, 110) } else { Color32::from_gray(55) }); }
                let kol = if !mozna { Color32::from_gray(90) } else if wl { Color32::from_rgb(255, 215, 0) } else { Color32::from_gray(215) };
                ikona(&p, r.rect, n, kol);
                let (dz, opis) = match n {
                    NarzRys::Polilinia => ("polilinia", "Polilinia\nKlikaj kolejne punkty; prawy klik kończy, Esc przerywa."),
                    NarzRys::Prostokat => ("prostokat", "Prostokąt\nKliknij dwa przeciwległe rogi."),
                    NarzRys::Okrag => ("okrag", "Okrąg\nKliknij środek, potem punkt na obwodzie."),
                };
                let r = r.on_hover_text(self.dymek(dz, opis, if mozna { None } else { Some("niedostępne na tej płaszczyźnie roboczej") }));
                if r.clicked() {
                    self.plaszczyzna_ze_sciany();
                    self.rys = if wl { None } else { Some(Rysowanie { narz: n, punkty: vec![] }) };
                    self.miarka = None;
                    self.zazn.clear();
                    self.bryla_zazn = None;
                    self.kotwica = None;
                }
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
            let jest = self.model_obw.is_some();
            let (r, p) = ui.allocate_painter(Vec2::splat(30.0), if jest { Sense::click() } else { Sense::hover() });
            let wl = self.przekroj.is_some();
            if wl || r.hovered() { p.rect_filled(r.rect, 4.0, if wl { Color32::from_rgb(75, 40, 110) } else { Color32::from_gray(55) }); }
            let kol = if !jest { Color32::from_gray(90) } else if wl { Color32::from_rgb(255, 215, 0) } else { Color32::from_gray(215) };
            super::przekroj::ikona(&p, r.rect, kol);
            let r = r.on_hover_text(self.dymek("przekroj", "Przekrój (włącz / wyłącz)\nPrzecina model płaszczyzną, żeby zajrzeć do środka.", if jest { None } else { Some("najpierw otwórz model") }));
            if r.clicked() { self.przelacz_przekroj(); }
            ui.add_space(4.0);
            let (r, p) = ui.allocate_painter(Vec2::splat(30.0), if jest { Sense::click() } else { Sense::hover() });
            let wl = self.miarka.is_some();
            if wl || r.hovered() { p.rect_filled(r.rect, 4.0, if wl { Color32::from_rgb(75, 40, 110) } else { Color32::from_gray(55) }); }
            let kol = if !jest { Color32::from_gray(90) } else if wl { Color32::from_rgb(255, 215, 0) } else { Color32::from_gray(215) };
            super::miarka::ikona(&p, r.rect, kol);
            let r = r.on_hover_text(self.dymek("miarka", "Miarka\nPomiar odległości między dwoma punktami.", if jest { None } else { Some("najpierw otwórz model") }));
            if r.clicked() { self.przelacz_miarke(); }
        });
        if !mozna { self.rys = None; }
    }

    /// Mysz nad widokiem w trybie rysowania: punkty, podglad, zakonczenie ksztaltu.
    pub(super) fn rysuj_mysza(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, aspekt: f64) {
        // prawy klik (bez przeciagania) jak w AutoCADzie: bez narzedzia - powtorz ostatnie
        let prawy = resp.clicked_by(egui::PointerButton::Secondary);
        if prawy && self.rys.is_none() && self.zrzut.is_none() {
            if let Some(n) = self.ostatnie_narz { if self.plaszczyzna_rys().is_some() { self.rys = Some(Rysowanie { narz: n, punkty: vec![] }); self.zazn.clear(); self.bryla_zazn = None; self.kotwica = None; self.szkic_zazn.clear(); } }
            return;
        }
        let (Some(pl), Some(rys)) = (self.plaszczyzna_rys(), &self.rys) else { return };
        let narz = rys.narz;
        self.ostatnie_narz = Some(narz);
        // prawy klik w trakcie = Enter: polilinia sie konczy; bez punktow w toku - koniec narzedzia; inaczej przerwij ksztalt
        if prawy && narz != NarzRys::Polilinia || prawy && rys.punkty.len() < 2 {
            if rys.punkty.is_empty() { self.rys = None; } else if let Some(r) = &mut self.rys { r.punkty.clear(); }
            return;
        }
        if ui.ctx().memory(|m| m.focused().is_none()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if rys.punkty.is_empty() { self.rys = None; } else if let Some(r) = &mut self.rys { r.punkty.clear(); }
            return;
        }
        let ndc = |p: Pos2| ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let shift = ui.input(|i| i.modifiers.shift);
        let krok = if shift { 0.1 } else { 1.0 };
        // kursor na plaszczyznie: przyciagniety do punktow charakterystycznych, krawedzi albo siatki (`przyciaganie.rs`)
        let mut chwyt = None;
        let kursor = resp.hover_pos().and_then(|m| {
            let (o, d) = self.kamera.promien(ndc(m), aspekt);
            let w = pl.przeciecie(o, d)?;
            let (p, r) = self.przyciagnij(rect, &pl, m, w, krok);
            chwyt = r;
            Some(p)
        });
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); }
        let painter = ui.painter_at(rect);
        let ekr = |p: [f64; 2]| self.ekran(rect, pl.swiat(p));
        let st = Stroke::new(2.0f32, Color32::from_rgb(255, 215, 0));
        let pk = rys.punkty.clone();
        // podglad
        let mut ksztalt: Vec<[f64; 2]> = pk.clone();
        let mut opis = String::new();
        if let Some(k) = kursor {
            match (narz, pk.first()) {
                (NarzRys::Polilinia, _) => { if let Some(l) = pk.last() { opis = format!("{} mm", ln(odl(*l, k))); } ksztalt.push(k); }
                (NarzRys::Prostokat, Some(a)) => { ksztalt = vec![*a, [k[0], a[1]], k, [a[0], k[1]], *a]; opis = format!("{} x {} mm", ln((k[0] - a[0]).abs()), ln((k[1] - a[1]).abs())); }
                (NarzRys::Okrag, Some(a)) => {
                    let r = odl(*a, k);
                    ksztalt = (0..=64).map(|j| { let f = j as f64 / 64.0 * std::f64::consts::TAU; [a[0] + r * f.cos(), a[1] + r * f.sin()] }).collect();
                    opis = format!("R {} mm", ln(r));
                }
                _ => {}
            }
        }
        let e: Vec<Pos2> = ksztalt.iter().filter_map(|p| ekr(*p)).collect();
        if e.len() >= 2 { painter.add(egui::Shape::line(e, st)); }
        for p in &pk { if let Some(s) = ekr(*p) { painter.circle_filled(s, 3.5, Color32::from_rgb(255, 215, 0)); } }
        if let Some(s) = kursor.and_then(ekr) {
            match chwyt {
                Some(r) => super::przyciaganie::znacznik(&painter, s, r),
                None => { painter.circle_filled(s, 2.5, Color32::WHITE); }
            }
            if !opis.is_empty() {
                let g = painter.layout_no_wrap(opis, egui::FontId::proportional(13.0), Color32::WHITE);
                let poz = s + Vec2::new(14.0, -20.0);
                painter.rect_filled(egui::Rect::from_min_size(poz - Vec2::new(4.0, 2.0), g.size() + Vec2::new(8.0, 4.0)), 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
                painter.galley(poz, g, Color32::WHITE);
            }
        }
        ui.ctx().request_repaint();
        // klikniecia
        let enter = ui.ctx().memory(|m| m.focused().is_none()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let dwuklik = resp.double_clicked_by(egui::PointerButton::Primary);
        let mut gotowe: Option<(Vec<[f64; 2]>, bool)> = None;
        if narz == NarzRys::Polilinia && (enter || dwuklik || prawy) {
            let mut p = pk.clone();
            p.dedup();
            if p.len() >= 2 { gotowe = Some((p, false)); }
        } else if resp.clicked_by(egui::PointerButton::Primary) {
            if let Some(k) = kursor {
                let mut p = pk.clone();
                match narz {
                    NarzRys::Polilinia if p.len() >= 3 && p[0] == k => gotowe = Some((p.clone(), true)),
                    NarzRys::Polilinia => { if p.last() != Some(&k) { p.push(k); } }
                    _ if p.is_empty() => p.push(k),
                    NarzRys::Prostokat if (k[0] - p[0][0]).abs() > 1e-9 && (k[1] - p[0][1]).abs() > 1e-9 => { p.push(k); gotowe = Some((p.clone(), true)); }
                    NarzRys::Okrag if odl(p[0], k) > 1e-9 => { p.push(k); gotowe = Some((p.clone(), true)); }
                    _ => {}
                }
                if gotowe.is_none() { if let Some(r) = &mut self.rys { r.punkty = p; } }
            }
        }
        if let Some((p, zam)) = gotowe {
            if let Some(r) = &mut self.rys { r.punkty.clear(); }
            self.zapisz_szkic(&pl, narz, &p, zam);
        }
    }

    /// Nowy szkic na koncu pliku (nazwa `szkicN`, pierwsza wolna).
    pub(super) fn zapisz_szkic(&mut self, pl: &Plaszcz, narz: NarzRys, p: &[[f64; 2]], zamknieta: bool) {
        let baza = self.proba.as_ref().map(|p| p.tekst.clone()).unwrap_or_else(|| self.tekst_modelu.clone());
        let zajete = |n: &str| baza.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == n);
        let nazwa = (1..).map(|i| format!("szkic{i}")).find(|n| !zajete(n)).unwrap();
        let mut nowy = baza.trim_end_matches('\n').to_string();
        if !nowy.is_empty() { nowy.push('\n'); }
        nowy.push_str(&tekst_szkicu(&nazwa, pl, narz, p, zamknieta));
        nowy.push('\n');
        // rysunek na scianie dzieli ja na kawalki (jak w Plasticity) - kawalek zaznacza sie i wyciaga osobno
        if let Some(b) = self.robocza.as_ref().and_then(|r| r.bryla.clone()) {
            nowy.push_str(&format!("odcisnij {nazwa} na {b}\n"));
        }
        let co = match narz { NarzRys::Polilinia => "polilinię", NarzRys::Prostokat => "prostokąt", NarzRys::Okrag => "okrąg" };
        self.zmien_historie(nowy, format!("narysował {co} ({nazwa})"));
    }

    /// Opcja `--wykonaj polilinia|prostokat|okrag=V` (sprawdzanie): ksztalt o rozmiarze V na plaszczyznie rysowania.
    pub(super) fn rysuj_z_opcji(&mut self, n: &str, v: f64) -> bool {
        let narz = match n { "polilinia" => NarzRys::Polilinia, "prostokat" => NarzRys::Prostokat, "okrag" => NarzRys::Okrag, _ => return false };
        let Some(pl) = self.plaszczyzna_rys() else { return true };
        let [cx, cy] = self.robocza.as_ref().map(|r| pl.lokal(r.srodek)).unwrap_or([0.0, 0.0]);
        let p = match narz {
            NarzRys::Polilinia => vec![[cx - v, cy - v / 2.0], [cx + v, cy - v / 2.0], [cx, cy + v]],
            _ => vec![[cx, cy], [cx + v, cy + v / 2.0]],
        };
        self.zapisz_szkic(&pl, narz, &p, true);
        true
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn tekst() {
        let xy = Plaszcz::osiowa(2, 0.0);
        assert_eq!(tekst_szkicu("s", &xy, NarzRys::Okrag, &[[1.0, 2.0], [4.0, 6.0]], true), "szkic s na XY: okrag 1,2 r=5");
        assert_eq!(tekst_szkicu("s", &xy, NarzRys::Prostokat, &[[5.0, 2.0], [1.0, 6.0]], true), "szkic s na XY: prostokat 1,2 5,6");
        let xz = Plaszcz::osiowa(1, 30.0);
        assert_eq!(tekst_szkicu("s", &xz, NarzRys::Polilinia, &[[0.0, 0.0], [1.5, 0.0], [1.5, 2.0]], false), "szkic s na XZ y=30: polilinia 0,0 1.5,0 1.5,2");
        assert_eq!(xz.swiat([1.0, 2.0]), [1.0, 30.0, 2.0]);
        // sciana ukosna 45 st. (normalna w XZ): punkt szkicu wraca z ukladu globalnego bez zmian
        let s2 = std::f64::consts::FRAC_1_SQRT_2;
        let u = Plaszcz::ukosna("b.sciana(zawiera 0,0,10)".into(), [s2, 0.0, s2], [0.0, 0.0, 10.0]);
        let w = u.swiat([3.0, 4.0]);
        assert!(u.na(w).map(|q| (q[0] - 3.0).abs() < 1e-9 && (q[1] - 4.0).abs() < 1e-9).unwrap_or(false), "{w:?}");
        assert!((dot(w, u.n) - dot([0.0, 0.0, 10.0], u.n)).abs() < 1e-9);
        assert_eq!(tekst_szkicu("s", &u, NarzRys::Okrag, &[[1.0, 2.0], [4.0, 6.0]], true), "szkic s na b.sciana(zawiera 0,0,10): okrag 1,2 r=5");
    }
}
