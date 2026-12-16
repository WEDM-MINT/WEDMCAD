//! Obrazy i strony PDF jako podklad w widoku 3D (prosba uzytkownika 29.11 i 01.12; wzor: "Reference Image" w Tinkercadzie).
//! Wstawienie: ikona obrazka na pasku tytulu (okno wyboru pliku) albo przeciagniecie pliku na okno.
//! Klik w obraz = zaznaczenie: panel (rozmiar, proporcje, skala PDF, strona, krycie, ulozenie, obrot, polozenie,
//! "na wierzchu", Usun); przeciaganie lewym przyciskiem przesuwa obraz w jego plaszczyznie. Esc = odznacz, Delete = usun.
//! Dane: `MODEL.obrazy.json` + kopie plikow w `MODEL.obrazy/` (`projekt::obrazy`); plik `.bryla` bez zmian.
use super::*;
use crate::gl::ObrazRys;
use projekt::obrazy::{Obraz, Obrazy, Ulozenie};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

/// Dluzszy bok tekstury [px] (PDF ma juz tyle z `pdftoppm`).
const MAKS_PX: u32 = 4096;
const ZOLTY: Color32 = Color32::from_rgb(255, 215, 0);

type Wczytany = (String, Result<Arc<image::RgbaImage>, String>);

pub(super) struct StanObrazow {
    pub(super) lista: Obrazy,
    mtime: Option<SystemTime>,
    /// klucze tekstur na GPU i wczytywanych w tle
    wgrane: HashSet<String>,
    w_toku: HashSet<String>,
    tx: Sender<Wczytany>,
    rx: Receiver<Wczytany>,
    pub(super) zazn: Option<usize>,
    /// przesuwanie: (obraz, punkt startu na plaszczyznie obrazu, srodek na starcie)
    ciag: Option<(usize, [f64; 3], [f64; 3])>,
    /// zamkniete obszary rysunkow (`obszary.rs`), liczone w tle po wczytaniu
    pub(super) obszary: HashMap<String, Arc<projekt::kontury::Obszary>>,
    obsz_w_toku: HashSet<String>,
    obsz_tx: Sender<(String, Arc<projekt::kontury::Obszary>)>,
    obsz_rx: Receiver<(String, Arc<projekt::kontury::Obszary>)>,
    /// najmniejsza grubosc kresek przy "Linie jako powierzchnia" [mm]
    pub(super) linie_mm: f64,
}

impl Default for StanObrazow {
    fn default() -> Self {
        let (tx, rx) = channel();
        let (obsz_tx, obsz_rx) = channel();
        StanObrazow { lista: Obrazy::default(), mtime: None, wgrane: HashSet::new(), w_toku: HashSet::new(), tx, rx, zazn: None, ciag: None,
            obszary: HashMap::new(), obsz_w_toku: HashSet::new(), obsz_tx, obsz_rx, linie_mm: 0.8 }
    }
}

impl StanObrazow {
    /// Obraz przesuwany myszą (inne narzedzia myszy czekaja).
    pub(super) fn przesuwany(&self) -> bool { self.ciag.is_some() }
    /// Trwa wczytywanie (zrzut czeka).
    pub(super) fn wczytuje(&self) -> bool { !self.w_toku.is_empty() || !self.obsz_w_toku.is_empty() }
}

pub(super) fn klucz(model: &Path, o: &Obraz) -> String {
    format!("{}#{}", projekt::obrazy::folder(model).join(&o.plik).display(), o.strona)
}

/// Wczytuje obraz albo strone PDF i zmniejsza do `MAKS_PX`.
fn wczytaj(plik: &Path, pdf: bool, strona: u32) -> Result<Arc<image::RgbaImage>, String> {
    let zrodlo = if pdf { projekt::obrazy::strona_png(plik, strona)? } else { plik.to_path_buf() };
    let img = image::open(&zrodlo).map_err(|e| format!("{}: {e}", plik.display()))?;
    let img = if img.width().max(img.height()) > MAKS_PX { img.thumbnail(MAKS_PX, MAKS_PX) } else { img };
    Ok(Arc::new(img.to_rgba8()))
}

impl App {
    /// Co 250 ms: wczytanie listy obrazow, gdy plik obok modelu sie zmienil.
    pub(super) fn sprawdz_obrazy(&mut self, sc: &Path) {
        let m = std::fs::metadata(projekt::obrazy::sciezka(sc)).and_then(|m| m.modified()).ok();
        if m != self.obrazy.mtime {
            self.obrazy.mtime = m;
            self.obrazy.lista = self.bledy_plikow.odczyt(super::pliki_obok::OBRAZY, Obrazy::odczytaj(sc));
            if self.obrazy.zazn.map(|i| i >= self.obrazy.lista.obrazy.len()).unwrap_or(false) { self.obrazy.zazn = None; }
        }
    }

    fn zapisz_obrazy(&mut self) {
        let Some(sc) = self.sciezka.clone() else { return };
        self.bledy_plikow.zapis(super::pliki_obok::OBRAZY, self.obrazy.lista.zapisz(&sc));
        self.obrazy.mtime = std::fs::metadata(projekt::obrazy::sciezka(&sc)).and_then(|m| m.modified()).ok();
    }

    /// Wstawia plik (obraz albo PDF) na srodek plyty i zaznacza go.
    pub(super) fn wstaw_obraz(&mut self, plik: &Path) {
        let Some(sc) = self.sciezka.clone() else { return };
        match self.obrazy.lista.wstaw(&sc, plik) {
            Ok(i) => { self.obrazy.zazn = Some(i); self.zapisz_obrazy(); }
            Err(e) => self.bledy = vec![e],
        }
    }

    /// Co klatke: pliki upuszczone na okno, tekstury wczytane w tle, nowe do wczytania, nieuzywane do usuniecia.
    pub(super) fn obrazy_klatka(&mut self, ctx: &egui::Context) {
        let Some(sc) = self.sciezka.clone() else { return };
        let upuszczone: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in upuszczone {
            if projekt::obrazy::obslugiwany(&p) { self.wstaw_obraz(&p); } else { self.bledy = vec![format!("{}: można wstawić obraz (PNG, JPG, WebP, BMP, GIF) albo PDF", p.display())]; }
        }
        let mut nowe = vec![];
        while let Ok((k, r)) = self.obrazy.rx.try_recv() {
            self.obrazy.w_toku.remove(&k);
            match r {
                Ok(img) => {
                    self.obrazy.wgrane.insert(k.clone());
                    if !self.obrazy.obszary.contains_key(&k) && self.obrazy.obsz_w_toku.insert(k.clone()) {
                        let (tx, ctx2, k2, img2) = (self.obrazy.obsz_tx.clone(), ctx.clone(), k.clone(), img.clone());
                        std::thread::spawn(move || { let _ = tx.send((k2, Arc::new(super::obszary::wykryj(&img2)))); ctx2.request_repaint(); });
                    }
                    nowe.push((k, img));
                }
                Err(e) => self.bledy = vec![e],
            }
        }
        while let Ok((k, o)) = self.obrazy.obsz_rx.try_recv() { self.obrazy.obsz_w_toku.remove(&k); self.obrazy.obszary.insert(k, o); }
        self.obszar_z_opcji();
        let uzywane: HashSet<String> = self.obrazy.lista.obrazy.iter().map(|o| klucz(&sc, o)).collect();
        for o in &self.obrazy.lista.obrazy {
            let k = klucz(&sc, o);
            if self.obrazy.wgrane.contains(&k) || self.obrazy.w_toku.contains(&k) { continue; }
            self.obrazy.w_toku.insert(k.clone());
            let (tx, ctx2, plik, pdf, strona) = (self.obrazy.tx.clone(), ctx.clone(), projekt::obrazy::folder(&sc).join(&o.plik), o.pdf(), o.strona);
            std::thread::spawn(move || { let _ = tx.send((k, wczytaj(&plik, pdf, strona))); ctx2.request_repaint(); });
        }
        let usun: Vec<String> = self.obrazy.wgrane.iter().filter(|k| !uzywane.contains(*k)).cloned().collect();
        for k in &usun { self.obrazy.wgrane.remove(k); self.obrazy.obszary.remove(k); }
        if !nowe.is_empty() || !usun.is_empty() {
            scal(&self.pending, Scena { tekstury: nowe, usun_tekstury: usun, ..Default::default() });
            ctx.request_repaint();
        }
        if self.obrazy.wczytuje() { ctx.request_repaint_after(Duration::from_millis(100)); }
        // sprawdzanie zrzutem: --wykonaj obraz=N zaznacza obraz N
        if self.dopasowano && matches!(self.wykonaj_start.as_ref(), Some((n, _)) if n == "obraz") {
            let (_, v) = self.wykonaj_start.take().unwrap_or_default();
            self.obrazy.zazn = Some(v as usize).filter(|i| *i < self.obrazy.lista.obrazy.len());
        }
    }

    pub(super) fn obrazy_do_rysowania(&self) -> Vec<ObrazRys> {
        let Some(sc) = &self.sciezka else { return vec![] };
        self.obrazy.lista.obrazy.iter().map(|o| ObrazRys { klucz: klucz(sc, o), rogi: o.rogi(), krycie: o.krycie.clamp(0.05, 1.0), na_wierzchu: o.na_wierzchu }).collect()
    }

    /// Obraz pod punktem ekranu (najblizszy kamerze).
    pub(super) fn obraz_pod(&self, rect: egui::Rect, p: Pos2) -> Option<usize> {
        let ndc = ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let (o, d) = self.kamera.promien(ndc, self.aspekt);
        self.obrazy.lista.obrazy.iter().enumerate().filter_map(|(i, ob)| ob.traf(o, d).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }

    /// Klik w widoku: zaznacza obraz pod kursorem (gdy nie trafiono bryly) albo czysci zaznaczenie obrazu.
    pub(super) fn klik_obrazu(&mut self, rect: egui::Rect, p: Option<Pos2>, bryla: bool, ctrl: bool) -> bool {
        // zamkniety obszar rysunku = szkic gotowy do wyciagniecia (`obszary.rs`, Ctrl = cala postac); obraz zaznacza
        // klik poza obszarami
        if let Some((i, k)) = p.filter(|_| !bryla).and_then(|p| self.obszar_pod(rect, p, ctrl)) {
            self.obrazy.zazn = None;
            self.szkic_z_obszaru(i, k);
            return true;
        }
        self.obrazy.zazn = if bryla { None } else { p.and_then(|p| self.obraz_pod(rect, p)) };
        self.obrazy.zazn.is_some()
    }

    /// Punkt na plaszczyznie obrazu pod kursorem.
    pub(super) fn na_plaszczyznie_obrazu(&self, rect: egui::Rect, p: Pos2, ob: &Obraz) -> Option<[f64; 3]> {
        let ndc = ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let (o, d) = self.kamera.promien(ndc, self.aspekt);
        let n = ob.normalna();
        let dn = crate::wektor::dot(d, n);
        if dn.abs() < 1e-9 { return None; }
        let t = crate::wektor::dot(crate::wektor::sub(ob.srodek, o), n) / dn;
        Some([0, 1, 2].map(|i| o[i] + d[i] * t))
    }

    /// Przesuwanie zaznaczonego obrazu myszą, obrys zaznaczonego, klawisze Esc/Delete i panel.
    pub(super) fn obsluz_obrazy(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect) {
        if let Some(i) = self.obrazy.zazn {
            if self.obrazy.ciag.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
                let start = ui.input(|i| i.pointer.press_origin());
                if let Some(p) = start.filter(|p| self.obraz_pod(rect, *p) == Some(i)) {
                    let ob = self.obrazy.lista.obrazy[i].clone();
                    if let Some(w) = self.na_plaszczyznie_obrazu(rect, p, &ob) { self.obrazy.ciag = Some((i, w, ob.srodek)); }
                }
            }
        }
        if let Some((i, w0, s0)) = self.obrazy.ciag {
            if let (Some(p), Some(ob)) = (ui.input(|i| i.pointer.latest_pos()), self.obrazy.lista.obrazy.get(i).cloned()) {
                if let Some(w) = self.na_plaszczyznie_obrazu(rect, p, &ob) {
                    self.obrazy.lista.obrazy[i].srodek = [0, 1, 2].map(|k| s0[k] + w[k] - w0[k]);
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) { self.obrazy.ciag = None; self.zapisz_obrazy(); }
        }
        let Some(i) = self.obrazy.zazn else { return };
        let Some(ob) = self.obrazy.lista.obrazy.get(i).cloned() else { self.obrazy.zazn = None; return };
        let rogi: Vec<Pos2> = ob.rogi().iter().filter_map(|r| self.ekran(rect, *r)).collect();
        if rogi.len() == 4 { ui.painter_at(rect).add(egui::Shape::closed_line(rogi, Stroke::new(2.0f32, ZOLTY))); }
        let wolne = ui.ctx().memory(|m| m.focused().is_none());
        if wolne && ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.obrazy.zazn = None; return; }
        if wolne && ui.input(|i| i.key_pressed(egui::Key::Delete)) { self.usun_obraz(i); return; }
        self.panel_obrazu(ui.ctx(), rect, i);
    }

    fn usun_obraz(&mut self, i: usize) {
        self.obrazy.lista.obrazy.remove(i);
        self.obrazy.zazn = None;
        self.zapisz_obrazy();
    }

    /// Panel zaznaczonego obrazu (jak "Reference Image" w Tinkercadzie).
    fn panel_obrazu(&mut self, ctx: &egui::Context, rect: egui::Rect, i: usize) {
        let mut ob = self.obrazy.lista.obrazy[i].clone();
        let stary = ob.clone();
        let mut usun = false;
        let mut linie = false;
        egui::Area::new(egui::Id::new("panel_obrazu")).fixed_pos(rect.left_top() + Vec2::new(10.0, 56.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(260.0);
                ui.label(egui::RichText::new(&ob.plik).strong());
                egui::Grid::new("pola_obrazu").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    let proporcja = ob.wys / ob.szer.max(1e-9);
                    ui.label("Szerokość");
                    if ui.add(egui::DragValue::new(&mut ob.szer).range(1.0..=100000.0).speed(0.5).suffix(" mm")).changed() && ob.proporcje { ob.wys = ob.szer * proporcja; }
                    ui.end_row();
                    ui.label("Wysokość");
                    if ui.add(egui::DragValue::new(&mut ob.wys).range(1.0..=100000.0).speed(0.5).suffix(" mm")).changed() && ob.proporcje { ob.szer = ob.wys / proporcja; }
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut ob.proporcje, "Zachowaj proporcje");
                    ui.end_row();
                    if let Some(mm) = ob.strona_mm {
                        // skala rysunku: 1:N = rozmiar kartki razy N
                        let mut n = ob.szer / mm[0];
                        ui.label("Skala 1:");
                        if ui.add(egui::DragValue::new(&mut n).range(0.01..=10000.0).speed(0.1).max_decimals(2)).changed() { ob.szer = mm[0] * n; ob.wys = mm[1] * n; }
                        ui.end_row();
                        if ob.stron > 1 {
                            ui.label("Strona");
                            ui.add(egui::DragValue::new(&mut ob.strona).range(1..=ob.stron).suffix(format!(" z {}", ob.stron)));
                            ui.end_row();
                        }
                    }
                    ui.label("Krycie");
                    ui.add(egui::Slider::new(&mut ob.krycie, 0.05..=1.0).show_value(false));
                    ui.end_row();
                    ui.label("Ułożenie");
                    egui::ComboBox::from_id_salt("ulozenie_obrazu").selected_text(ob.ulozenie.nazwa()).show_ui(ui, |ui| {
                        for u in Ulozenie::WSZYSTKIE { ui.selectable_value(&mut ob.ulozenie, u, u.nazwa()); }
                    });
                    ui.end_row();
                    ui.label("Obrót");
                    ui.add(egui::DragValue::new(&mut ob.obrot).range(-360.0..=360.0).speed(1.0).suffix("°"));
                    ui.end_row();
                    ui.label("Położenie");
                    ui.horizontal(|ui| {
                        for (k, os) in ["X", "Y", "Z"].iter().enumerate() {
                            ui.add(egui::DragValue::new(&mut ob.srodek[k]).speed(0.5).prefix(format!("{os} ")).max_decimals(2));
                        }
                    });
                    ui.end_row();
                });
                ui.checkbox(&mut ob.na_wierzchu, "Na wierzchu (widać przez bryły)");
                ui.separator();
                // kreski rysunku jako powierzchnia do wyciagniecia (relief, stempel) - `obszary.rs`
                ui.horizontal(|ui| {
                    if ui.button("Linie jako powierzchnia").on_hover_text("Wszystkie kreski rysunku jako jeden szkic do wyciągnięcia (relief, stempel).\nCieńsze kreski są pogrubiane do podanej grubości.").clicked() { linie = true; }
                    ui.label("min.");
                    ui.add(egui::DragValue::new(&mut self.obrazy.linie_mm).range(0.0..=10.0).speed(0.05).suffix(" mm")).on_hover_text("Najmniejsza grubość kreski (do druku zwykle 0,8 mm)");
                });
                ui.separator();
                if ui.button("Usuń obraz").clicked() { usun = true; }
            });
        });
        if usun { self.usun_obraz(i); return; }
        if linie { self.linie_obrazu(i); return; }
        if ob != stary {
            if ob.strona != stary.strona {
                if let Some(sc) = &self.sciezka {
                    // inna strona PDF moze miec inny rozmiar kartki: zachowaj skale
                    if let (Ok((mm, _)), Some(st)) = (projekt::obrazy::info_pdf(&projekt::obrazy::folder(sc).join(&ob.plik), ob.strona), stary.strona_mm) {
                        let n = ob.szer / st[0];
                        ob.strona_mm = Some(mm);
                        (ob.szer, ob.wys) = (mm[0] * n, mm[1] * n);
                    }
                }
            }
            self.obrazy.lista.obrazy[i] = ob;
            self.zapisz_obrazy();
        }
    }
}
