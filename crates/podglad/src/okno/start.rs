//! Ekran startowy: ostatnio uzywane modele jako miniatury ze sciezka i data zmiany; klik (albo strzalki i Enter)
//! otwiera model w tym oknie. Nad nimi jeden wiersz kafelkow: "Nowy projekt" (plus; nazwa + Enter, Esc/klik obok = anuluj),
//! "Otwórz" (folder; model albo plik innego programu - `plik.rs`) i "Ustawienia" (kolo zebate).
//! Miniatury: PNG w `~/.cache/wedmcad/miniatury/`, robione ukrytym oknem (`wedmcad okno M --zrzut ... --miniatura`)
//! i odswiezane, gdy model jest nowszy od miniatury.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Miniatury {
    gotowe: HashMap<PathBuf, egui::TextureHandle>,
    w_toku: HashSet<PathBuf>,
    kanal: Option<(std::sync::mpsc::Sender<(PathBuf, Option<egui::ColorImage>)>, Receiver<(PathBuf, Option<egui::ColorImage>)>)>,
}

fn plik_miniatury(p: &Path) -> PathBuf {
    // FNV-1a ze sciezki: stala nazwa pliku dla modelu
    let mut h: u64 = 0xcbf29ce484222325;
    for b in p.to_string_lossy().bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(format!(".cache/wedmcad/miniatury/{h:016x}.png"))
}

fn wczytaj_obraz(p: &Path) -> Option<egui::ColorImage> {
    let img = image::open(p).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()))
}

/// Miniatura modelu: z pamieci podrecznej albo nowa (ukryte okno). Dziala w osobnym watku.
fn zrob_miniature(model: &Path) -> Option<egui::ColorImage> {
    let m = plik_miniatury(model);
    let nowsza = |a: &Path, b: &Path| -> bool {
        let t = |p: &Path| std::fs::metadata(p).and_then(|x| x.modified()).ok();
        matches!((t(a), t(b)), (Some(x), Some(y)) if x >= y)
    };
    if !nowsza(&m, model) {
        if let Some(k) = m.parent() { let _ = std::fs::create_dir_all(k); }
        let _ = std::process::Command::new(projekt::miejsca::program())
            .arg("okno").arg(model).arg("--zrzut").arg(&m).args(["--ukryte", "--miniatura", "--po-ms", "300"])
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    }
    wczytaj_obraz(&m)
}

impl Miniatury {
    /// Tekstura miniatury albo None (wtedy zleca jej zrobienie).
    fn daj(&mut self, ctx: &egui::Context, p: &Path) -> Option<egui::TextureHandle> {
        let (tx, rx) = self.kanal.get_or_insert_with(channel);
        while let Ok((sc, obraz)) = rx.try_recv() {
            self.w_toku.remove(&sc);
            if let Some(o) = obraz { let t = ctx.load_texture(format!("miniatura {}", sc.display()), o, egui::TextureOptions::LINEAR); self.gotowe.insert(sc, t); }
        }
        if let Some(t) = self.gotowe.get(p) { return Some(t.clone()); }
        if self.w_toku.insert(p.to_path_buf()) {
            let (tx, p, ctx) = (tx.clone(), p.to_path_buf(), ctx.clone());
            std::thread::spawn(move || { let o = zrob_miniature(&p); let _ = tx.send((p, o)); ctx.request_repaint(); });
        }
        None
    }
}

/// Data zmiany pliku po polsku: "dziś 08:31", "wczoraj 17:02" albo "27.11.2026".
fn kiedy(p: &Path) -> String {
    let Ok(t) = std::fs::metadata(p).and_then(|m| m.modified()) else { return String::new() };
    let Ok(od) = t.duration_since(std::time::UNIX_EPOCH) else { return String::new() };
    let sek = od.as_secs() as i64;
    let teraz = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(sek);
    // czas lokalny: przesuniecie strefy z `date +%z` (raz na uruchomienie)
    let strefa = strefa_s();
    let (d, dzis) = ((sek + strefa).div_euclid(86400), (teraz + strefa).div_euclid(86400));
    let s = (sek + strefa).rem_euclid(86400);
    let godz = format!("{:02}:{:02}", s / 3600, (s % 3600) / 60);
    match dzis - d {
        0 => format!("dziś {godz}"),
        1 => format!("wczoraj {godz}"),
        _ => { let (r, m, dz) = data(d); format!("{dz:02}.{m:02}.{r}") }
    }
}

fn strefa_s() -> i64 {
    static STREFA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *STREFA.get_or_init(strefa_systemu)
}

fn strefa_systemu() -> i64 {
    std::process::Command::new("date").arg("+%z").output().ok()
        .and_then(|o| { let t = String::from_utf8_lossy(&o.stdout).trim().to_string(); let z = if t.starts_with('-') { -1 } else { 1 }; let h: i64 = t.get(1..3)?.parse().ok()?; let m: i64 = t.get(3..5)?.parse().ok()?; Some(z * (h * 3600 + m * 60)) })
        .unwrap_or(3600)
}

/// Dzien od 1970-01-01 -> (rok, miesiac, dzien) (algorytm H. Hinnanta).
fn data(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

fn ramka_kafla(aktywny: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(if aktywny { Color32::from_rgb(52, 58, 74) } else { Color32::from_rgb(40, 43, 52) })
        .stroke(Stroke::new(1.0f32, if aktywny { Color32::from_rgb(96, 156, 235) } else { Color32::from_rgb(58, 62, 74) }))
        .rounding(6.0).inner_margin(egui::Margin::same(8.0))
}

const SZARE_POLE: Color32 = Color32::from_rgb(62, 66, 76);
const KOLOR_IKONY: Color32 = Color32::from_rgb(170, 175, 188);

/// Szare pole 80x60 z ikona (trzy kafelki w wierszu).
fn ikona(ui: &mut egui::Ui, rysuj: fn(&egui::Painter, Pos2)) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(80.0, 60.0), Sense::hover());
    ui.painter().rect_filled(r, 4.0, SZARE_POLE);
    rysuj(ui.painter(), r.center());
}

fn ikona_plus(p: &egui::Painter, c: Pos2) {
    let (d, g) = (22.0, 4.0);
    p.rect_filled(egui::Rect::from_center_size(c, Vec2::new(2.0 * d, 2.0 * g)), 2.0, KOLOR_IKONY);
    p.rect_filled(egui::Rect::from_center_size(c, Vec2::new(2.0 * g, 2.0 * d)), 2.0, KOLOR_IKONY);
}

/// Folder: grzbiet z zakladka i otwarta przednia czesc.
fn ikona_folderu(p: &egui::Painter, c: Pos2) {
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| egui::Rect::from_min_max(c + Vec2::new(x0, y0), c + Vec2::new(x1, y1));
    p.rect_filled(r(-22.0, -16.0, -6.0, -10.0), 2.0, KOLOR_IKONY);
    p.rect_filled(r(-22.0, -12.0, 22.0, 16.0), 2.0, KOLOR_IKONY);
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-18.0, -4.0), c + Vec2::new(26.0, -4.0), c + Vec2::new(20.0, 16.0), c + Vec2::new(-22.0, 16.0)], SZARE_POLE, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-16.0, -1.0), c + Vec2::new(23.0, -1.0), c + Vec2::new(18.5, 14.0), c + Vec2::new(-20.0, 14.0)], KOLOR_IKONY, Stroke::NONE));
}

/// Kolo zebate: tarcza, 8 zebow (wypukle czworokaty), otwor w srodku.
fn ikona_kola(p: &egui::Painter, c: Pos2) {
    let (r_tarczy, r_zeba, r_otworu) = (15.0f32, 22.0f32, 6.0f32);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::TAU / 8.0;
        let (u, v) = (Vec2::new(a.cos(), a.sin()), Vec2::new(-a.sin(), a.cos()));
        let (w_dol, w_gora) = (5.0, 3.6);
        p.add(egui::Shape::convex_polygon(vec![
            c + u * (r_tarczy - 2.0) - v * w_dol, c + u * r_zeba - v * w_gora, c + u * r_zeba + v * w_gora, c + u * (r_tarczy - 2.0) + v * w_dol,
        ], KOLOR_IKONY, Stroke::NONE));
    }
    p.circle_filled(c, r_tarczy, KOLOR_IKONY);
    p.circle_filled(c, r_otworu, SZARE_POLE);
}

impl App {
    pub(super) fn ekran_startowy(&mut self, ctx: &egui::Context) {
        let lista = projekt::miejsca::ostatnie();
        if !lista.is_empty() {
            let (gora, dol, enter) = if self.nowy_projekt.is_some() { (false, false, false) } else { ctx.input_mut(|i| (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )) };
            let z = if self.start_wybor >= usize::MAX - 2 { 0 } else { self.start_wybor.min(lista.len() - 1) };
            if gora { self.start_wybor = z.saturating_sub(1); }
            if dol { self.start_wybor = (z + 1).min(lista.len() - 1); }
            if enter && self.nowy_projekt.is_none() { self.otworz_model(lista[z].clone()); return; }
        }
        let mut otworz: Option<PathBuf> = None;
        let mut ustawienia = false;
        let mut otworz_plik = false;
        let mut anuluj_nowy = false;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(TLO).inner_margin(egui::Margin::same(16.0))).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.06);
                if lista.is_empty() { ui.weak("Brak ostatnio używanych modeli."); }
                let szer = 620.0f32.min(ui.available_width() - 32.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // gorny wiersz: kafelki "Nowy projekt" (plus), "Otwórz" (folder) i "Ustawienia" (kolo zebate), jak wiersze modeli
                    let w = (szer - 66.0) / 3.0; // 3 ramki po 17 px i 2 odstepy po 16 px = szerokosc wiersza modelu
                    let mut klik_nowy = false;
                    ui.vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(Vec2::new(szer + 16.0, 0.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                            let aktywny = self.nowy_projekt.is_some() || self.start_wybor == usize::MAX;
                            let r = ramka_kafla(aktywny).show(ui, |ui| {
                                ui.set_width(w);
                                ui.horizontal(|ui| {
                                    ikona(ui, ikona_plus);
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.add_space(20.0);
                                        match &mut self.nowy_projekt {
                                            None => { ui.label(egui::RichText::new("Nowy projekt").size(14.0)); }
                                            Some((nazwa, fokus, blad)) => {
                                                let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                                                let r = ui.add(egui::TextEdit::singleline(nazwa).desired_width(ui.available_width() - 4.0));
                                                let mial = *fokus;
                                                if !*fokus { r.request_focus(); *fokus = true; }
                                                if let Some(b) = blad { ui.colored_label(Color32::from_rgb(255, 120, 100), b.as_str()); }
                                                if enter {
                                                    match projekt::miejsca::nowy_model(nazwa) { Ok(p) => otworz = Some(p), Err(e) => *blad = Some(e) }
                                                } else if mial && !r.has_focus() { anuluj_nowy = true; }
                                            }
                                        }
                                    });
                                });
                            }).response;
                            // gdy pole nazwy jest otwarte, kafelek nie przechwytuje klikniec (pole tracilo by fokus)
                            if self.nowy_projekt.is_none() {
                                let r = r.interact(Sense::click());
                                if r.hovered() { self.start_wybor = usize::MAX; }
                                if r.clicked() { klik_nowy = true; }
                            }
                            ui.add_space(8.0);
                            let nad = self.start_wybor == usize::MAX - 2;
                            let r = ramka_kafla(nad || self.zadanie_pliku.is_some()).show(ui, |ui| {
                                ui.set_width(w);
                                ui.horizontal(|ui| {
                                    ikona(ui, ikona_folderu);
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| { ui.add_space(20.0); ui.label(egui::RichText::new("Otwórz").size(14.0)); });
                                });
                            }).response.interact(Sense::click());
                            if r.hovered() { self.start_wybor = usize::MAX - 2; }
                            if r.clicked() { otworz_plik = true; }
                            ui.add_space(8.0);
                            let nad = self.start_wybor == usize::MAX - 1;
                            let r = ramka_kafla(nad).show(ui, |ui| {
                                ui.set_width(w);
                                ui.horizontal(|ui| {
                                    ikona(ui, ikona_kola);
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| { ui.add_space(20.0); ui.label(egui::RichText::new("Ustawienia").size(14.0)); });
                                });
                            }).response.interact(Sense::click());
                            if r.hovered() { self.start_wybor = usize::MAX - 1; }
                            if r.clicked() { ustawienia = true; }
                        });
                    });
                    if klik_nowy { self.nowy_projekt = Some((String::new(), false, None)); }
                    // blad otwierania pliku (np. siatka STL nie jest zamknieta)
                    self.bledy_plikow.pokaz(ui);
                    if let Some(b) = self.bledy.first() { ui.add_space(6.0); ui.colored_label(Color32::from_rgb(255, 120, 100), b.as_str()); }
                    ui.add_space(8.0);
                    for (i, p) in lista.iter().enumerate() {
                        let sciezka = p.display().to_string().replace(&std::env::var("HOME").unwrap_or_default(), "~");
                        let wybrany = i == self.start_wybor;
                        let mini = self.miniatury.daj(ctx, p);
                        let ramka = egui::Frame::none()
                            .fill(if wybrany { Color32::from_rgb(52, 58, 74) } else { Color32::from_rgb(40, 43, 52) })
                            .stroke(Stroke::new(1.0f32, if wybrany { Color32::from_rgb(96, 156, 235) } else { Color32::from_rgb(58, 62, 74) }))
                            .rounding(6.0).inner_margin(egui::Margin::same(8.0));
                        let r = ui.vertical_centered(|ui| ramka.show(ui, |ui| {
                            ui.set_width(szer);
                            ui.horizontal(|ui| {
                                let rozm = Vec2::new(160.0, 120.0);
                                match mini {
                                    Some(t) => { ui.add(egui::Image::new(&t).fit_to_exact_size(rozm).rounding(4.0)); }
                                    None => { let (r, _) = ui.allocate_exact_size(rozm, Sense::hover()); ui.painter().rect_filled(r, 4.0, TLO); }
                                }
                                ui.add_space(10.0);
                                ui.vertical(|ui| {
                                    ui.add_space(30.0);
                                    ui.label(egui::RichText::new(&sciezka).size(14.0));
                                    ui.weak(kiedy(p));
                                });
                            });
                        }).response.interact(Sense::click())).inner;
                        if r.hovered() { self.start_wybor = i; }
                        if r.clicked() { otworz = Some(p.clone()); }
                        ui.add_space(8.0);
                    }
                });
            });
        });
        if ustawienia { self.w_ustawieniach = true; }
        if otworz_plik { self.zacznij_otwieranie(ctx); }
        if anuluj_nowy || otworz.is_some() { self.nowy_projekt = None; }
        if let Some(p) = otworz { self.otworz_model(p); }
    }

    /// Otwiera model w tym oknie (z ekranu startowego).
    pub(super) fn otworz_model(&mut self, p: PathBuf) {
        let p = p.canonicalize().unwrap_or(p);
        projekt::miejsca::zapamietaj_ostatni(&p);
        self._znacznik = Some(projekt::miejsca::ZnacznikOkna::zaloz(&p));
        self.sciezka = Some(p);
        self.mtime = None;
        self.notatki_mtime = None;
        // model bez pliku notatek: mtime zostaje None i lista nie bylaby odswiezona - zostalyby notatki poprzedniego (#22)
        self.notatki = Default::default();
        self.bledy_plikow.nowy_model();
        self.dopasowano = false;
        self.model_gotowy = false;
        self.uruchom_model();
    }
}

#[cfg(test)]
mod testy {
    #[test]
    fn data_z_dni() {
        assert_eq!(super::data(0), (1970, 1, 1));
        assert_eq!(super::data(20786), (2026, 11, 29));
    }
}
