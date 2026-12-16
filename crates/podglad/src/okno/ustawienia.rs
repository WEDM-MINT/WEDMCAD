//! Ekran ustawien (wejscie z ekranu startowego): przyciski manipulatora 3D i skroty klawiszowe (klik w skrot, potem
//! nacisnij nowy; Backspace = bez skrotu, Esc = bez zmiany).
//! Wcisniety przycisk podswietla swoj wiersz, zeby bylo widac, ktory jest ktory.
//! Agenci AI (prosba 29.11): znane programy agentow, stan i "Podlacz" (`wedmcad podlacz NAZWA` w tle: serwer MCP
//! w konfiguracji agenta + instrukcja AGENTS.md w katalogu modeli).
use super::*;
use projekt::ustawienia::Akcja;

fn nazwa_przycisku(n: usize) -> String {
    match n { 0 => "Lewy przycisk".into(), 1 => "Prawy przycisk".into(), n => format!("Przycisk {}", n + 1) }
}

impl App {
    pub(super) fn ekran_ustawien(&mut self, ctx: &egui::Context) {
        let (podlaczony, wcisniete) = self.manip.as_ref().map(|m| { let s = m.lock().unwrap_or_else(|e| e.into_inner()); (s.podlaczony, s.wcisniete) }).unwrap_or((false, 0));
        // przyciski wcisniete na tym ekranie tylko podswietlaja wiersz (nie wykonuja dzialan)
        if let Some(m) = &self.manip { m.lock().unwrap_or_else(|e| e.into_inner()).nowe.clear(); }
        let mut zmiana = false;
        let najwyzszy = (0..48).filter(|n| wcisniete & (1u64 << n) != 0).max().map(|n| n + 1).unwrap_or(0);
        if najwyzszy > self.ustawienia.manipulator.przyciski.len() { self.ustawienia.manipulator.przyciski.resize(najwyzszy, Akcja::Brak); }
        let mut wroc = self.skrot_zmiana.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // zmiana skrotu: pierwszy wcisniety klawisz
        if let Some(d) = self.skrot_zmiana.clone() {
            let nowy = ctx.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            }));
            if let Some((k, m)) = nowy {
                match k {
                    egui::Key::Escape => {}
                    egui::Key::Backspace => { self.ustawienia.skroty.ustaw(&d, None); zmiana = true; }
                    _ => {
                        let kl = projekt::skroty::Klawisz { ctrl: m.ctrl || m.command, shift: m.shift, alt: m.alt, klawisz: k.name().to_string() };
                        self.ustawienia.skroty.ustaw(&d, Some(&kl));
                        zmiana = true;
                    }
                }
                self.skrot_zmiana = None;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::none().fill(TLO).inner_margin(egui::Margin::same(24.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Wróć").clicked() { wroc = true; }
            });
            ui.add_space(18.0);
            ui.label(egui::RichText::new("Manipulator 3D").size(16.0).strong());
            if !podlaczony { ui.weak("nie wykryto manipulatora"); }
            ui.add_space(8.0);
            let n = self.ustawienia.manipulator.przyciski.len().max(2);
            self.ustawienia.manipulator.przyciski.resize(n, Akcja::Brak);
            egui::Grid::new("przyciski_manipulatora").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                for i in 0..n {
                    let trzymany = wcisniete & (1u64 << i) != 0;
                    let napis = egui::RichText::new(nazwa_przycisku(i));
                    ui.label(if trzymany { napis.color(Color32::from_rgb(255, 215, 0)).strong() } else { napis });
                    let a = &mut self.ustawienia.manipulator.przyciski[i];
                    egui::ComboBox::from_id_salt(("przycisk", i)).width(260.0).selected_text(a.opis()).show_ui(ui, |ui| {
                        for x in Akcja::WSZYSTKIE { zmiana |= ui.selectable_value(a, x, x.opis()).changed(); }
                    });
                    ui.end_row();
                }
            });
            ui.add_space(24.0);
            ui.label(egui::RichText::new("Agent w oknie rozmowy").size(16.0).strong());
            ui.add_space(8.0);
            ui.allocate_ui(Vec2::new(320.0, 24.0), |ui| self.wybor_agenta(ui));
            ui.add_space(24.0);
            self.ustawienia_agentow(ui);
            ui.add_space(24.0);
            ui.label(egui::RichText::new("Skróty klawiszowe").size(16.0).strong());
            ui.add_space(8.0);
            egui::Grid::new("skroty").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                for (d, opis, _) in projekt::skroty::DZIALANIA {
                    ui.label(opis);
                    let czeka = self.skrot_zmiana.as_deref() == Some(d);
                    let t = if czeka { "naciśnij klawisz...".to_string() } else { self.ustawienia.skroty.skrot(d).map(|k| k.tekst()).unwrap_or_else(|| "-".into()) };
                    if ui.add(egui::Button::new(t).min_size(Vec2::new(160.0, 0.0)).selected(czeka)).clicked() { self.skrot_zmiana = Some(d.to_string()); }
                    ui.end_row();
                }
            });
        });
        if zmiana {
            self.bledy_plikow.zapis(super::pliki_obok::USTAWIENIA, self.ustawienia.zapisz());
        }
        if wroc { self.w_ustawieniach = false; self.agenci_stan = None; }
    }

    /// Wiersz na kazdego znanego agenta: nazwa, stan, "Podlacz" (gdy zainstalowany i jeszcze nie podlaczony).
    fn ustawienia_agentow(&mut self, ui: &mut egui::Ui) {
        use projekt::agenci;
        // stan czytany raz (pliki konfiguracji bywaja duze), odswiezany po podlaczeniu
        let stan = self.agenci_stan.get_or_insert_with(|| agenci::ZNANI.iter().map(|a| (agenci::zainstalowany(a).is_some(), agenci::podlaczony(a))).collect()).clone();
        // osobny naglowek (#23, 2026-12-16): "Podlacz" mylilo sie z wyborem agenta do rozmowy w oknie
        ui.label(egui::RichText::new("Praca z zewnętrznej konsoli").size(16.0).strong());
        ui.add_space(8.0);
        let mut podlacz: Option<&'static str> = None;
        egui::Grid::new("agenci").num_columns(3).spacing([16.0, 10.0]).show(ui, |ui| {
            for (a, (jest, podl)) in agenci::ZNANI.iter().zip(stan) {
                ui.label(a.nazwa);
                if !jest { ui.weak("nie zainstalowany"); } else if podl { ui.colored_label(Color32::from_rgb(120, 200, 120), "podłączony"); } else { ui.label("zainstalowany"); }
                if jest && !podl && ui.button("Podłącz").clicked() { podlacz = Some(a.polecenie); }
                ui.end_row();
            }
        });
        if let Some(p) = podlacz {
            let o = projekt::system::polecenie(projekt::miejsca::program()).args(["podlacz", p]).stdin(std::process::Stdio::null()).output();
            match o {
                Ok(o) if o.status.success() => {}
                Ok(o) => self.bledy = vec![String::from_utf8_lossy(&o.stderr).trim().to_string()],
                Err(e) => self.bledy = vec![e.to_string()],
            }
            self.agenci_stan = None;
        }
        self.bledy_plikow.pokaz(ui);
        if let Some(b) = self.bledy.first() { ui.colored_label(Color32::from_rgb(255, 120, 100), b.as_str()); }
    }
}
