//! Edycja narysowanych szkicow (prosby uzytkownika 2026-11-29): klik w linie szkicu = zaznacz (na zolto),
//! Shift+klik = dodaj/odejmij caly szkic, Ctrl+klik = dodaj/odejmij kawalek miedzy przecieciami (przycinanie),
//! przeciagniecie = przesun zaznaczone (co 1 mm, Shift 0,1), Delete albo "Usuń" = usun zaznaczone szkice i kawalki,
//! pola wymiarow jednego elementu (okrag: srednica; prostokat: szerokosc, wysokosc). Tekst: `projekt::szkice`, `projekt::przycinanie`.
use super::*;
use projekt::przycinanie::{self, Kawalek};
use projekt::szkice::{self, Szkic};

/// Przeciaganie szkicow: punkt chwycenia na plaszczyznie i przesuniecie.
pub(super) struct Przesuw {
    start: [f64; 2],
    d: [f64; 2],
}

const ZOLTY: Color32 = Color32::from_rgb(255, 215, 0);
const POMARANCZ: Color32 = Color32::from_rgb(255, 140, 40);
const NIEBIESKI: Color32 = Color32::from_rgb(96, 156, 235);
const PX: f32 = 6.0;

pub(super) fn odl_px(m: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((m - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
    (a + ab * t).distance(m)
}

/// Punkt szkicu (2D) w swiecie.
pub(super) fn swiat(s: &Szkic, p: [f64; 2]) -> [f64; 3] {
    let mut w = [0.0; 3];
    w[s.a] = p[0];
    w[s.b] = p[1];
    w[s.n] = s.wart;
    w
}

/// Napis w ciemnym prostokacie (wartosc przy kursorze).
pub(super) fn napis(p: &egui::Painter, poz: Pos2, t: String) {
    let g = p.layout_no_wrap(t, egui::FontId::proportional(13.0), Color32::WHITE);
    p.rect_filled(egui::Rect::from_min_size(poz - Vec2::new(4.0, 2.0), g.size() + Vec2::new(8.0, 4.0)), 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
    p.galley(poz, g, Color32::WHITE);
}

impl App {
    /// Szkic pod kursorem (najblizsza linia w promieniu kilku pikseli).
    /// Punkt szkicu nie jest zasloniety nieprzezroczysta bryla (przez bryly przezroczyste mozna wskazywac) - prosba 29.11.
    pub(super) fn nie_zasloniety(&self, p: [f64; 3]) -> bool {
        super::wybor::widoczny_bez(&self.siatki, &self.kamera, p, &|s| s.szkic || self.wyglad.0.get(&s.nazwa).map(|w| w.alfa < 0.999).unwrap_or(false))
    }

    fn szkic_pod(&self, rect: egui::Rect, m: Pos2) -> Option<String> {
        // kandydaci od najblizszego; pierwszy niezasloniety
        let mut kand: Vec<(f32, &str, [f64; 3])> = vec![];
        for s in self.siatki.iter().filter(|s| s.szkic) {
            for e in &s.krawedzie {
                let (pa, pb) = (e[0].map(|x| x as f64), e[1].map(|x| x as f64));
                let (Some(a), Some(b)) = (self.ekran(rect, pa), self.ekran(rect, pb)) else { continue };
                let d = odl_px(m, a, b);
                if d > PX { continue; }
                let ab = b - a;
                let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((m - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) as f64 };
                kand.push((d, &s.nazwa, [0, 1, 2].map(|i| pa[i] + (pb[i] - pa[i]) * t)));
            }
        }
        kand.sort_by(|a, b| a.0.total_cmp(&b.0));
        kand.into_iter().find(|k| self.nie_zasloniety(k.2)).map(|k| k.1.to_string())
    }

    pub(super) fn tekst_biezacy(&self) -> String { self.proba.as_ref().map(|p| p.tekst.clone()).unwrap_or_else(|| self.tekst_modelu.clone()) }

    /// Szkice widoczne w oknie (nieuzyte), ktore okno umie czytac.
    pub(super) fn szkice_widoczne(&self) -> Vec<Szkic> {
        szkice::wszystkie(&self.tekst_biezacy()).into_iter().filter(|s| self.siatki.iter().any(|x| x.szkic && x.nazwa == s.nazwa)).collect()
    }

    /// Kawalek pod kursorem (przeciecia liczone miedzy widocznymi szkicami).
    fn kawalek_pod(&self, rect: egui::Rect, m: Pos2) -> Option<Kawalek> {
        let szk = self.szkice_widoczne();
        let mut kand: Vec<(f32, Kawalek, [f64; 3])> = vec![];
        for k in przycinanie::kawalki(&szk) {
            let Some(s) = szk.iter().find(|s| s.nazwa == k.szkic) else { continue };
            let w: Vec<[f64; 3]> = k.punkty.iter().map(|p| swiat(s, *p)).collect();
            let e: Vec<Pos2> = w.iter().filter_map(|p| self.ekran(rect, *p)).collect();
            if e.len() != w.len() { continue; }
            // najblizszy punkt probki - do sprawdzenia zasloniecia
            let (d, i) = e.windows(2).enumerate().map(|(i, x)| (odl_px(m, x[0], x[1]), i)).fold((f32::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a });
            if d <= PX + 2.0 { kand.push((d, k, w[i])); }
        }
        kand.sort_by(|a, b| a.0.total_cmp(&b.0));
        kand.into_iter().find(|k| self.nie_zasloniety(k.2)).map(|k| k.1)
    }

    /// Klik w widoku: szkic albo kawalek pod kursorem (zwraca true - zwykle zaznaczanie pomija ten klik).
    pub(super) fn szkic_klik(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect) -> bool {
        // dwuklik zostaje dla scian/krawedzi bryly i wyciagania szkicu
        if resp.double_clicked_by(egui::PointerButton::Primary) { return false; }
        if !resp.clicked_by(egui::PointerButton::Primary) { return false; }
        let Some(m) = resp.interact_pointer_pos() else { return false };
        let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift));
        let wyczysc_inne = |a: &mut App| { a.zazn.clear(); a.bryla_zazn = None; a.kotwica = None; a.szkic_pole = None; };
        if ctrl {
            if let Some(k) = self.kawalek_pod(rect, m) {
                match self.kawalki_zazn.iter().position(|x| x.ten_sam(&k)) { Some(i) => { self.kawalki_zazn.remove(i); } None => self.kawalki_zazn.push(k) }
                wyczysc_inne(self);
                return true;
            }
            return false;
        }
        match self.szkic_pod(rect, m) {
            Some(n) => {
                if shift {
                    match self.szkic_zazn.iter().position(|x| *x == n) { Some(i) => { self.szkic_zazn.remove(i); } None => self.szkic_zazn.push(n) }
                } else {
                    self.szkic_zazn = vec![n];
                    self.kawalki_zazn.clear();
                }
                wyczysc_inne(self);
                true
            }
            None => {
                if !shift { self.szkic_zazn.clear(); self.kawalki_zazn.clear(); self.szkic_pole = None; }
                false
            }
        }
    }

    /// Zaznaczone szkice i kawalki: podswietlenie, przeciaganie, Delete, pasek z wymiarami.
    pub(super) fn obsluz_szkic(&mut self, ctx: &egui::Context, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, aspekt: f64) {
        let painter = ui.painter_at(rect);
        // linie szkicow na wierzchu (szkic odcisniety na bryle - tylko gdy zaznaczony, inaczej widac krawedz bryly)
        let tekst_m = self.tekst_biezacy();
        // odcinki zasloniete nieprzezroczysta bryla nie sa rysowane (przy bardzo wielu odcinkach bez sprawdzania - wydajnosc)
        let ile: usize = self.siatki.iter().filter(|s| s.szkic).map(|s| s.krawedzie.len()).sum();
        for s in self.siatki.iter().filter(|s| s.szkic) {
            if tekst_m.lines().any(|l| l.trim_start().starts_with(&format!("odcisnij {} ", s.nazwa))) { continue; }
            for e in &s.krawedzie {
                let (pa, pb) = (e[0].map(|x| x as f64), e[1].map(|x| x as f64));
                if ile <= 3000 && !self.nie_zasloniety([0, 1, 2].map(|i| (pa[i] + pb[i]) / 2.0)) { continue; }
                if let (Some(a), Some(b)) = (self.ekran(rect, pa), self.ekran(rect, pb)) { painter.line_segment([a, b], Stroke::new(1.3f32, Color32::from_rgb(235, 238, 245))); }
            }
        }
        // Ctrl nad szkicem: kawalek pod kursorem na niebiesko
        if self.rys.is_none() && ui.input(|i| i.modifiers.ctrl || i.modifiers.command) {
            if let Some(m) = resp.hover_pos() {
                if let Some(k) = self.kawalek_pod(rect, m) { self.rysuj_kawalek(&painter, rect, &k, NIEBIESKI); }
            }
        }
        let szk_wid = self.szkice_widoczne();
        self.szkic_zazn.retain(|n| szk_wid.iter().any(|s| &s.nazwa == n));
        self.kawalki_zazn.retain(|k| szk_wid.iter().any(|s| s.nazwa == k.szkic));
        for k in self.kawalki_zazn.clone() { self.rysuj_kawalek(&painter, rect, &k, POMARANCZ); }
        if self.szkic_zazn.is_empty() && self.kawalki_zazn.is_empty() { return; }
        let pracuje = self.przetwarza();
        let wolne = ui.ctx().memory(|m| m.focused().is_none());
        if self.szkic_pole.is_none() && self.szkic_ciag.is_none() && wolne && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.szkic_zazn.clear();
            self.kawalki_zazn.clear();
            return;
        }
        let tekst = self.tekst_biezacy();
        let zazn: Vec<Szkic> = szk_wid.iter().filter(|s| self.szkic_zazn.contains(&s.nazwa)).cloned().collect();
        // przeciaganie zaznaczonych szkicow (chwyt za ktorys z nich)
        let krok = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
        let na_plaszcz = |s: &Szkic, m: Pos2| -> Option<[f64; 2]> {
            let ndc = ((m.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((m.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
            let (o, d) = self.kamera.promien(ndc, aspekt);
            if d[s.n].abs() < 1e-6 { return None; }
            let t = (s.wart - o[s.n]) / d[s.n];
            Some([o[s.a] + d[s.a] * t, o[s.b] + d[s.b] * t])
        };
        if !pracuje && !zazn.is_empty() {
            if resp.drag_started_by(egui::PointerButton::Primary) && self.szkic_ciag.is_none() && !self.nad_uch_szkicu && self.szkic_uch.is_none() {
                if let Some(m) = ui.input(|i| i.pointer.press_origin()) {
                    if let Some(s) = self.szkic_pod(rect, m).and_then(|n| zazn.iter().find(|s| s.nazwa == n)) {
                        if let Some(p) = na_plaszcz(s, m) { self.szkic_ciag = Some(Przesuw { start: p, d: [0.0; 2] }); }
                    }
                }
            }
            if let Some(c) = &mut self.szkic_ciag {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()).and_then(|m| na_plaszcz(&zazn[0], m)) {
                    c.d = [((p[0] - c.start[0]) / krok).round() * krok, ((p[1] - c.start[1]) / krok).round() * krok];
                }
                ui.ctx().request_repaint();
                if !ui.input(|i| i.pointer.primary_down()) {
                    let c = self.szkic_ciag.take().unwrap();
                    if c.d != [0.0, 0.0] {
                        let zm: Vec<Szkic> = zazn.iter().map(|s| { let mut s2 = s.clone(); s2.przesun(c.d); s2 }).collect();
                        let nazwy = zm.iter().map(|s| s.nazwa.as_str()).collect::<Vec<_>>().join(", ");
                        self.kawalki_zazn.clear();
                        self.zmien_historie(szkice::podmien_wiele(&tekst, &zm), format!("przesunął {nazwy} o {}, {} mm", projekt::reguly::liczba(c.d[0]), projekt::reguly::liczba(c.d[1])));
                        return;
                    }
                }
            }
        }
        // podswietlenie zaznaczonych szkicow (z przesunieciem w trakcie)
        let d = self.szkic_ciag.as_ref().map(|c| c.d).unwrap_or([0.0; 2]);
        for n in &self.szkic_zazn {
            let s2 = zazn.iter().find(|s| &s.nazwa == n);
            let przes = |p: [f32; 3]| -> [f64; 3] { let mut q = p.map(|x| x as f64); if let Some(s) = s2 { q[s.a] += d[0]; q[s.b] += d[1]; } q };
            for s in self.siatki.iter().filter(|s| s.szkic && &s.nazwa == n) {
                for e in &s.krawedzie {
                    if let (Some(a), Some(b)) = (self.ekran(rect, przes(e[0])), self.ekran(rect, przes(e[1]))) { painter.line_segment([a, b], Stroke::new(3.0f32, ZOLTY)); }
                }
            }
        }
        if self.szkic_ciag.is_some() {
            super::pasek_dolny::napis(&painter, rect, &format!("{}, {} mm", projekt::reguly::liczba(d[0]), projekt::reguly::liczba(d[1])));
            return;
        }
        let mut usun = !pracuje && self.szkic_pole.is_none() && wolne && ui.input(|i| i.key_pressed(egui::Key::Delete));
        // pasek przy zaznaczeniu: Usun + wymiary (jeden szkic z jednym elementem)
        let jest_zazn = self.siatki.iter().any(|s| s.szkic && self.szkic_zazn.contains(&s.nazwa)) || !self.kawalki_zazn.is_empty();
        let jeden = if zazn.len() == 1 && self.kawalki_zazn.is_empty() && zazn[0].els.len() == 1 { Some(zazn[0].clone()) } else { None };
        // wymiary pokazuje teraz model (linie wymiarowe, `wymiary.rs`); w pasku zostaje "Usuń"
        let wym: Vec<(&str, f64)> = jeden.as_ref().filter(|_| false).map(|s| s.els[0].wymiary()).unwrap_or_default();
        let mut zmiana: Option<(usize, f64)> = None;
        let mut zamknij = false;
        if jest_zazn {
            // razem z zaznaczona bryla: pasek szkicu nad paskiem bryly
            let rog = if self.zazn.is_empty() && self.bryla_zazn.is_none() { rect } else { rect.translate(Vec2::new(0.0, -34.0)) };
            super::pasek_dolny::pokaz(ctx, "szkic_pasek", rog, |ui| {
                    if super::pasek_dolny::ikona(ui, super::pasek_dolny::Znak::Kosz, false, !pracuje, "Usuń   [Delete]") { usun = true; }
                    for (i, (n, v)) in wym.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(*n);
                            let teraz = projekt::reguly::liczba(*v);
                            match &mut self.szkic_pole {
                                Some((j, tx, fokus)) if *j == i => {
                                    let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                                    let r = ui.add(egui::TextEdit::singleline(tx).desired_width(70.0));
                                    let mial = *fokus;
                                    if !*fokus { r.request_focus(); *fokus = true; }
                                    if enter {
                                        match tx.trim().replace(',', ".").parse::<f64>() { Ok(x) if x > 0.0 && (x - v).abs() > 1e-9 => zmiana = Some((i, x)), _ => zamknij = true }
                                    } else if mial && !r.has_focus() { zamknij = true; }
                                }
                                _ => { if ui.add_enabled(!pracuje, egui::Button::new(&teraz).min_size(Vec2::new(70.0, 0.0))).clicked() { self.szkic_pole = Some((i, teraz.clone(), false)); } }
                            }
                            ui.label("mm");
                        });
                    }
            });
        }
        if zamknij { self.szkic_pole = None; }
        if usun {
            // najpierw przyciecie kawalkow, potem cale szkice
            let mut t = if self.kawalki_zazn.is_empty() { tekst.clone() } else { przycinanie::przytnij(&tekst, &self.kawalki_zazn) };
            for n in &self.szkic_zazn { t = szkice::usun(&t, n); }
            let opis = match (self.szkic_zazn.len(), self.kawalki_zazn.len()) {
                (0, k) => format!("przyciął szkic ({k} kawałków)"),
                (_, 0) => format!("usunął {}", self.szkic_zazn.join(", ")),
                (_, k) => format!("usunął {} i {k} kawałków", self.szkic_zazn.join(", ")),
            };
            self.szkic_zazn.clear();
            self.kawalki_zazn.clear();
            self.szkic_pole = None;
            self.zmien_historie(t, opis);
            return;
        }
        if let (Some((i, v)), Some(s)) = (zmiana, &jeden) {
            self.szkic_pole = None;
            let mut s2 = s.clone();
            s2.els[0].ustaw(i, v);
            self.zmien_historie(szkice::podmien(&tekst, &s2), format!("zmienił {} {} na {} mm", wym[i].0, s.nazwa, projekt::reguly::liczba(v)));
        }
    }

    fn rysuj_kawalek(&self, painter: &egui::Painter, rect: egui::Rect, k: &Kawalek, kol: Color32) {
        let Some(s) = szkice::znajdz(&self.tekst_biezacy(), &k.szkic) else { return };
        let e: Vec<Pos2> = k.punkty.iter().filter_map(|p| self.ekran(rect, swiat(&s, *p))).collect();
        if e.len() >= 2 { painter.add(egui::Shape::line(e, Stroke::new(4.0f32, kol))); }
    }
}
