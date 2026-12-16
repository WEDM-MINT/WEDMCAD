//! Podklad 2D (rysunek PDF/DWG/DXF na plaszczyznie XY/XZ/YZ): linie dla GL, teksty, panel warstw i skali.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Plaszcz { XY, XZ, YZ }

impl Plaszcz {
    pub(super) fn mapuj(self, p: [f64; 3]) -> [f64; 3] {
        match self { Plaszcz::XY => p, Plaszcz::XZ => [p[0], p[2], p[1]], Plaszcz::YZ => [p[2], p[0], p[1]] }
    }
    pub(super) fn nazwa(self) -> &'static str { match self { Plaszcz::XY => "XY", Plaszcz::XZ => "XZ", Plaszcz::YZ => "YZ" } }
}

pub(super) struct TekstGl {
    pub(super) warstwa: usize,
    pub(super) poz: [f64; 3],
    pub(super) kier: [f64; 3],
    pub(super) wys: f64,
    pub(super) tekst: String,
    pub(super) kolor: [u8; 3],
    pub(super) wyr: u8,
}

fn jasnosc(c: [u8; 3]) -> f32 { 0.30 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32 }
/// Kolor czytelny na ciemnym tle (czarne linie z PDF/CAD stają się jasne).
pub(super) fn na_ciemne(c: [u8; 3]) -> [u8; 3] {
    let l = jasnosc(c);
    if l < 60.0 { [225, 225, 225] }
    else if l < 120.0 {
        let k = 120.0 / l.max(1.0);
        [(c[0] as f32 * k).min(255.0) as u8, (c[1] as f32 * k).min(255.0) as u8, (c[2] as f32 * k).min(255.0) as u8]
    } else { c }
}


impl App {
    pub(super) fn przebuduj_podklad(&mut self) {
        let p = match &self.podklad { Some(p) => p, None => return };
        let pl = self.plaszcz;
        let (mn, mx) = match p.obwiednia { Some(o) => o, None => {
            scal(&self.pending, Scena { model: None, podklad: Some(None), plyta: None, ..Default::default() });
            self.teksty.clear();
            return;
        } };
        let a = pl.mapuj(mn);
        let b = pl.mapuj(mx);
        let origin = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
        let rel = |q: [f64; 3]| -> [f32; 3] { let m = pl.mapuj(q); [(m[0] - origin[0]) as f32, (m[1] - origin[1]) as f32, (m[2] - origin[2]) as f32] };
        let mut grupy: Vec<Vec<usize>> = vec![vec![]; p.warstwy.len()];
        for (i, e) in p.elementy.iter().enumerate() { grupy[e.warstwa].push(i); }
        let mut linie: Vec<Wierz> = Vec::new();
        let mut zakresy = vec![];
        let mut teksty = vec![];
        for (w, idx) in grupy.iter().enumerate() {
            let start = linie.len();
            for &i in idx {
                let e = &p.elementy[i];
                let k = na_ciemne(e.kolor.unwrap_or(p.warstwy[w].kolor));
                match &e.ksztalt {
                    Ksztalt::Linia { a, b } => { linie.push(wl(rel(*a), k)); linie.push(wl(rel(*b), k)); }
                    Ksztalt::Okrag { srodek, promien } => {
                        let n = 96;
                        let pt = |t: f64| rel([srodek[0] + promien * t.cos(), srodek[1] + promien * t.sin(), srodek[2]]);
                        for j in 0..n {
                            let (t0, t1) = (std::f64::consts::TAU * j as f64 / n as f64, std::f64::consts::TAU * (j + 1) as f64 / n as f64);
                            linie.push(wl(pt(t0), k)); linie.push(wl(pt(t1), k));
                        }
                    }
                    Ksztalt::Luk { srodek, promien, od, do_ } => {
                        let mut kon = *do_;
                        while kon <= *od { kon += std::f64::consts::TAU; }
                        let n = (((kon - od) / (std::f64::consts::PI / 36.0)).ceil() as usize).clamp(4, 120);
                        let pt = |t: f64| rel([srodek[0] + promien * t.cos(), srodek[1] + promien * t.sin(), srodek[2]]);
                        for j in 0..n {
                            let (t0, t1) = (od + (kon - od) * j as f64 / n as f64, od + (kon - od) * (j + 1) as f64 / n as f64);
                            linie.push(wl(pt(t0), k)); linie.push(wl(pt(t1), k));
                        }
                    }
                    Ksztalt::Polilinia { punkty, zamknieta } => {
                        for pr in punkty.windows(2) { linie.push(wl(rel(pr[0]), k)); linie.push(wl(rel(pr[1]), k)); }
                        if *zamknieta && punkty.len() > 2 { linie.push(wl(rel(punkty[punkty.len() - 1]), k)); linie.push(wl(rel(punkty[0]), k)); }
                    }
                    Ksztalt::Krzywa { punkty } => {
                        for pr in punkty.windows(2) { linie.push(wl(rel(pr[0]), k)); linie.push(wl(rel(pr[1]), k)); }
                    }
                    Ksztalt::Tekst { pozycja, wysokosc, obrot, tekst, wyr } => {
                        let kier2 = [obrot.cos(), obrot.sin(), 0.0];
                        teksty.push(TekstGl {
                            warstwa: w, poz: pl.mapuj(*pozycja), kier: { let m = pl.mapuj(kier2); m }, wys: *wysokosc,
                            tekst: tekst.clone(), kolor: k, wyr: *wyr,
                        });
                    }
                }
            }
            let ile = linie.len() - start;
            if ile > 0 { zakresy.push((w, start as i32, ile as i32)); }
        }
        self.teksty = teksty;
        scal(&self.pending, Scena { model: None, podklad: Some(Some(DaneObiektu { origin, trojkaty: vec![], linie, zakresy })), plyta: None, ..Default::default() });
    }

    pub(super) fn obw_podkladu(&self) -> Option<([f64; 3], [f64; 3])> {
        let (mn, mx) = self.podklad.as_ref()?.obwiednia?;
        let (a, b) = (self.plaszcz.mapuj(mn), self.plaszcz.mapuj(mx));
        Some(([a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])], [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]))
    }

    /// Panel warstw i skali podkladu; zwraca true, gdy zmiana skali wymaga dopasowania widoku.
    pub(super) fn panel_podkladu(&mut self, ctx: &egui::Context) -> bool {
        let mut przebuduj = false;
        let mut dop_po_skali = false;
        if self.podklad.is_some() {
            egui::SidePanel::left("podklad").default_width(250.0).width_range(180.0..=420.0).show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                let p = self.podklad.as_mut().unwrap();
                ui.strong(&self.podklad_nazwa);
                ui.label(format!("{} elementów, jednostki: {}", p.elementy.len(), p.jednostki.nazwa()));
                if !p.ostrzezenia.is_empty() {
                    egui::CollapsingHeader::new(format!("Ostrzeżenia ({})", p.ostrzezenia.len())).show(ui, |ui| {
                        for o in &p.ostrzezenia { ui.label(o); }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("Płaszczyzna");
                    let mut zm = false;
                    egui::ComboBox::from_id_salt("plaszcz").selected_text(self.plaszcz.nazwa()).show_ui(ui, |ui| {
                        for pl in [Plaszcz::XY, Plaszcz::XZ, Plaszcz::YZ] { zm |= ui.selectable_value(&mut self.plaszcz, pl, pl.nazwa()).changed(); }
                    });
                    if zm { przebuduj = true; }
                });
                if p.zrodlo == Zrodlo::Pdf {
                    ui.horizontal(|ui| {
                        ui.label("Skala 1:");
                        let r = ui.add(egui::TextEdit::singleline(&mut self.skala_txt).desired_width(60.0));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) || r.lost_focus() {
                            if let Some(n) = podklad::parsuj_skale(&self.skala_txt) {
                                let stara = self.skala_n.unwrap_or(1.0);
                                if (n - stara).abs() > 1e-12 {
                                    p.skaluj(n / stara);
                                    self.skala_n = Some(n);
                                    przebuduj = true;
                                    dop_po_skali = true;
                                }
                            }
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.small_button("Wszystkie").clicked() { for w in &mut p.warstwy { w.widoczna = true; } }
                    if ui.small_button("Żadne").clicked() { for w in &mut p.warstwy { w.widoczna = false; } }
                });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for w in &mut p.warstwy {
                        ui.horizontal(|ui| {
                            let c = na_ciemne(w.kolor);
                            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                            ui.checkbox(&mut w.widoczna, &w.nazwa);
                        });
                    }
                });
            });
        }
        if przebuduj { self.przebuduj_podklad(); }
        dop_po_skali
    }
}

pub(super) fn kursor_na_plaszczyznie(k: &Kamera, ndc: (f64, f64), aspekt: f64, pl: Plaszcz) -> Option<[f64; 3]> {
    let (o, d) = k.promien(ndc, aspekt);
    // plaszczyzna rysunku: XY -> z=0 ; XZ -> y=0 ; YZ -> x=0
    let os = match pl { Plaszcz::XY => 2, Plaszcz::XZ => 1, Plaszcz::YZ => 0 };
    if d[os].abs() < 1e-9 { return None; }
    let t = -o[os] / d[os];
    if t <= 0.0 { return None; }
    Some([o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t])
}

pub(super) fn wspolrzedne_rysunku(pl: Plaszcz, w: [f64; 3]) -> [f64; 2] {
    match pl { Plaszcz::XY => [w[0], w[1]], Plaszcz::XZ => [w[0], w[2]], Plaszcz::YZ => [w[1], w[2]] }
}
