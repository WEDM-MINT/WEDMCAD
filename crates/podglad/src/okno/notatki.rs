//! Notatki dla agenta: narzedzie "Notatka" przy zaznaczeniu -> okienko notatki, panel z lista notatek, rozmowa z agentem, przycisk "Wprowadź zmiany".
use super::*;

/// Notatka w trakcie pisania (narzedzie "Notatka" przy zaznaczonych elementach).
pub(super) struct Szkic {
    pub(super) punkt: [f64; 3],
    pub(super) normalna: [f64; 3],
    pub(super) bryla: String,
    pub(super) tekst: String,
    pub(super) ekran: Pos2,
    pub(super) elementy: Vec<projekt::elementy::Element>,
}

impl App {
    pub(super) fn zapisz_notatki(&mut self) {
        if let Some(sc) = &self.sciezka {
            self.bledy_plikow.zapis(super::pliki_obok::NOTATKI, self.notatki.zapisz(sc));
            self.notatki_mtime = std::fs::metadata(projekt::notatki::sciezka(sc)).and_then(|m| m.modified()).ok();
        }
    }

    pub(super) fn okienko_szkicu(&mut self, ctx: &egui::Context) {
        let mut dodaj = false;
        let mut anuluj = false;
        if let Some(sz) = &mut self.szkic {
            egui::Area::new(egui::Id::new("szkic_notatki")).fixed_pos(sz.ekran + Vec2::new(16.0, 10.0)).order(egui::Order::Foreground).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(300.0);
                    let r = ui.add(egui::TextEdit::multiline(&mut sz.tekst).desired_rows(3).desired_width(f32::INFINITY));
                    r.request_focus();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                    if enter { sz.tekst = sz.tekst.trim_end_matches('\n').to_string(); dodaj = true; }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) { anuluj = true; }
                    ui.horizontal(|ui| {
                        if ui.button("Dodaj").clicked() { dodaj = true; }
                        if ui.button("Anuluj").clicked() { anuluj = true; }
                    });
                });
            });
        }
        if anuluj { self.szkic = None; }
        if dodaj {
            if let Some(sz) = self.szkic.take() {
                if !sz.tekst.trim().is_empty() {
                    if let Some(sc) = &self.sciezka { self.notatki = Notatki::wczytaj(sc); }
                    self.notatki.notatki.push(Notatka {
                        nr: self.notatki.nastepny_nr(), tekst: sz.tekst.trim().to_string(), bryla: sz.bryla, punkt: sz.punkt, normalna: sz.normalna,
                        widok: [self.kamera.yaw.to_degrees(), self.kamera.pitch.to_degrees()], stan: Stan::Otwarta, odpowiedz: String::new(), elementy: sz.elementy,
                    });
                    self.zapisz_notatki();
                    self.zazn.clear();
                    self.kotwica = None;
                }
            }
        }
    }

    pub(super) fn panel_notatek(&mut self, ctx: &egui::Context) {
        let pracuje = self.agent().pracuje;
        let mut usun: Option<u32> = None;
        let mut idz: Option<[f64; 2]> = None;
        let mut zmiana = false;
        let mut wyslij = false;
        let mut odpis: Option<String> = None;
        egui::SidePanel::right("notatki").exact_width(320.0).resizable(false).show(ctx, |ui| {
            let otwarte = self.notatki.notatki.iter().filter(|n| n.stan == Stan::Otwarta).count();
            // dol: odpowiedz agentowi i przycisk
            egui::TopBottomPanel::bottom("notatki_dol").show_inside(ui, |ui| {
                ui.add_space(4.0);
                let czeka = self.agent().czeka_na_odpowiedz() || self.notatki.notatki.iter().any(|n| n.stan == Stan::Pytanie);
                if czeka {
                    ui.label(egui::RichText::new("Agent czeka na Twoją odpowiedź").strong().color(Color32::from_rgb(255, 215, 0)));
                }
                self.wybor_agenta(ui);
                ui.add_space(4.0);
                // pole ok. 10 wierszy (dyktowany tekst miesci sie w calosci); Enter = wyslij, Shift+Enter = nowa linia.
                // Czynne takze, gdy agent pracuje: wiadomosc czeka w kolejce (mozna dyktowac z wyprzedzeniem).
                let id_pola = egui::Id::new("odpis_agentowi");
                let enter = ui.memory(|m| m.has_focus(id_pola)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                ui.add(egui::TextEdit::multiline(&mut self.odpis).id(id_pola).desired_rows(10).desired_width(f32::INFINITY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if (ui.add_enabled(!self.odpis.trim().is_empty(), egui::Button::new("Wyślij")).clicked() || enter) && !self.odpis.trim().is_empty() {
                        odpis = Some(self.odpis.trim().to_string());
                    }
                });
                ui.add_space(4.0);
                if pracuje { self.postep_agenta(ui); }
                let napis = if pracuje { "Agent pracuje...".to_string() } else { format!("Wprowadź zmiany ({otwarte})") };
                let aktywny = otwarte > 0 && !pracuje;
                let mut przycisk = egui::Button::new(egui::RichText::new(napis).strong().color(if aktywny { Color32::from_rgb(40, 20, 60) } else { Color32::GRAY })).min_size(Vec2::new(ui.available_width(), 32.0));
                if aktywny { przycisk = przycisk.fill(Color32::from_rgb(255, 215, 0)); }
                if ui.add_enabled(aktywny, przycisk).clicked() { wyslij = true; }
                ui.add_space(4.0);
            });
            let wys = ui.available_height();
            let a = self.agent();
            let jest_rozmowa = !a.dziennik.is_empty() || a.blad.is_some() || !self.kolejka.is_empty();
            drop(a);
            egui::ScrollArea::vertical().id_salt("lista_notatek").max_height(if jest_rozmowa { wys * 0.45 } else { wys }).auto_shrink([false, true]).show(ui, |ui| {
                for n in &mut self.notatki.notatki {
                    ui.horizontal(|ui| {
                        let k = kolor_stanu(&n.stan);
                        if ui.add(egui::Button::new(egui::RichText::new(format!(" {} ", n.nr)).color(Color32::BLACK).strong()).fill(k)).on_hover_text("Pokaż widok, w którym dodano notatkę").clicked() { idz = Some(n.widok); }
                        ui.weak(n.stan.opis());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !pracuje && ui.small_button("x").on_hover_text("Usuń notatkę").clicked() { usun = Some(n.nr); }
                        });
                    });
                    if !pracuje && matches!(n.stan, Stan::Otwarta | Stan::Pytanie) {
                        if ui.add(egui::TextEdit::multiline(&mut n.tekst).desired_rows(2).desired_width(f32::INFINITY)).changed() {
                            if n.stan == Stan::Pytanie { n.stan = Stan::Otwarta; }
                            zmiana = true;
                        }
                    } else {
                        ui.label(&n.tekst);
                    }
                    if !n.odpowiedz.is_empty() {
                        ui.label(egui::RichText::new(format!("Agent: {}", n.odpowiedz)).color(Color32::from_rgb(150, 190, 240)));
                    }
                    ui.separator();
                }
            });
            if jest_rozmowa {
                ui.add_space(6.0);
                ui.separator();
                let a = self.agent();
                egui::ScrollArea::vertical().id_salt("rozmowa").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                    for w in &a.dziennik {
                        if w.starts_with('·') { ui.weak(w); }
                        else if w.starts_with("Ty:") { ui.label(egui::RichText::new(w).color(Color32::from_rgb(240, 170, 100))); }
                        else { ui.label(egui::RichText::new(w).color(Color32::from_rgb(150, 190, 240))); }
                        ui.add_space(2.0);
                    }
                    // (#25) pod rozmowa, nie nad nia: lista stoi na dole, wiec blad na gorze przy dluzszej rozmowie byl niewidoczny
                    if let Some(b) = &a.blad { ui.colored_label(Color32::from_rgb(255, 120, 100), b); }
                    // wiadomosci czekajace, az agent skonczy
                    for w in &self.kolejka {
                        ui.label(egui::RichText::new(format!("Ty: {w}")).color(Color32::from_rgb(240, 170, 100)).italics());
                        ui.add_space(2.0);
                    }
                });
            }
        });
        if let Some(nr) = usun { self.notatki.notatki.retain(|n| n.nr != nr); zmiana = true; }
        if zmiana { self.zapisz_notatki(); }
        if let Some(w) = idz { self.animuj_do(w[0].to_radians(), w[1].to_radians(), self.aspekt); }
        if wyslij {
            if let Some(sc) = self.sciezka.clone() {
                for n in &mut self.notatki.notatki { if n.stan == Stan::Otwarta { n.stan = Stan::WToku; n.odpowiedz.clear(); } }
                self.zapisz_notatki();
                let exe = projekt::miejsca::program();
                agent::uruchom_z(&self.agent, &sc, &exe, None, self.opis_zaznaczenia());
            }
        }
        if let Some(w) = odpis {
            self.odpis.clear();
            // zaznaczenie z chwili wyslania (wiadomosc z kolejki niesie zaznaczenie z chwili wpisania)
            if pracuje { if let Some(z) = self.opis_zaznaczenia() { self.kolejka_zazn = Some(z); } self.kolejka.push(w); }
            else { let z = self.opis_zaznaczenia(); self.wyslij_agentowi(w, z); }
        }
    }


    /// Agent skonczyl: notatki, ktorych nie zamknal, wracaja do otwartych.
    pub(super) fn po_agencie(&mut self, ctx: &egui::Context) {
        let pracuje = self.agent().pracuje;
        if self.agent_pracowal && !pracuje {
            // agent skonczyl: niezamkniete notatki wracaja do otwartych
            if let Some(sc) = self.sciezka.clone() {
                self.notatki = Notatki::wczytaj(&sc);
                let mut zm = false;
                for n in &mut self.notatki.notatki { if n.stan == Stan::WToku { n.stan = Stan::Otwarta; zm = true; } }
                if zm { let _ = self.notatki.zapisz(&sc); }
            }
        }
        self.agent_pracowal = pracuje;
        // agent wolny: wiadomosci z kolejki ida razem jako jedna
        if !pracuje && !self.kolejka.is_empty() {
            let w = std::mem::take(&mut self.kolejka).join("\n");
            let z = self.kolejka_zazn.take();
            self.wyslij_agentowi(w, z);
        }
        if pracuje { ctx.request_repaint_after(Duration::from_millis(300)); }
    }

    fn wyslij_agentowi(&mut self, w: String, zazn: Option<(String, String)>) {
        if let Some(sc) = self.sciezka.clone() {
            agent::uruchom_z(&self.agent, &sc, &projekt::miejsca::program(), Some(w), zazn);
            self.agent_pracowal = true;
        }
    }
}

pub(super) fn kolor_stanu(s: &Stan) -> Color32 {
    match s {
        Stan::Otwarta => Color32::from_rgb(240, 150, 60),
        Stan::WToku => Color32::from_rgb(96, 156, 235),
        Stan::Zrobione => Color32::from_rgb(110, 200, 120),
        Stan::Pytanie => Color32::from_rgb(235, 215, 80),
    }
}

pub(super) fn znacznik(p: &egui::Painter, s: Pos2, napis: &str, kol: Color32) {
    p.circle_filled(s, 3.0, kol);
    let c = s + Vec2::new(12.0, -12.0);
    p.line_segment([s, c], Stroke::new(1.5f32, kol));
    p.circle_filled(c, 10.0, kol);
    p.text(c, Align2::CENTER_CENTER, napis, FontId::proportional(12.0), Color32::BLACK);
}


/// Liczba z odstepem co tysiac (3 200).
fn tys(n: usize) -> String {
    let t = n.to_string();
    let mut w = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 { w.push(' '); }
        w.push(c);
    }
    w
}

impl App {
    /// Podglad pracy agenta (prosba 2026-11-29: przy dlugim zadaniu nie bylo widac, ze pracuje): krecace sie kolko,
    /// czas pracy, liczba wykonanych krokow, co robi teraz i ile znakow juz napisal (rosnie na zywo).
    fn postep_agenta(&self, ui: &mut egui::Ui) {
        let a = self.agent();
        let czas = a.start.map(|s| s.elapsed().as_secs()).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(16.0).color(Color32::from_rgb(255, 215, 0)));
            ui.label(egui::RichText::new(format!("{}:{:02}  ·  wykonane kroki: {}", czas / 60, czas % 60, a.kroki)).strong());
        });
        let mut t = format!("teraz: {}", a.czynnosc);
        if a.znaki > 0 { t.push_str(&format!(" ({} znaków)", tys(a.znaki))); }
        ui.label(egui::RichText::new(t).color(Color32::from_rgb(150, 190, 240)));
        let cisza = a.sygnal.map(|s| s.elapsed().as_secs()).unwrap_or(0);
        if cisza >= 30 {
            ui.label(egui::RichText::new(format!("{cisza} s bez nowego sygnału od agenta - zwykle to dłuższy krok")).color(Color32::from_rgb(255, 200, 90)));
        }
        ui.add_space(4.0);
    }
}
