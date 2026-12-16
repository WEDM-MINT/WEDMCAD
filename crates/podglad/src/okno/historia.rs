//! Kolumna historii: kroki modelu z pliku `.bryla` (zmien, usun, przeciagnij).
//! Zmiana trafia do pliku tylko wtedy, gdy model sie przebuduje; inaczej czeka (`Proba`) na naprawe przez agenta.
//! Wyglad (prosba 2026-11-29: "nieczytelne, kroki wskakuja w srodek"): parametry na gorze, pod nimi kroki
//! w kolejnosci pliku z numerem, ikona dzialania (`ikony_krokow.rs`), nazwa bryly/szkicu i pola wartosci do klikniecia
//! (`projekt::opis_kroku`). Klik w nazwe = edycja calego tekstu kroku. Krok nowy albo zmieniony podswietla sie na chwile.
use super::*;

/// Zmiana z kolumny historii, ktora psuje model: plik zostaje bez zmian, zmiana czeka na naprawe przez agenta.
pub(super) struct Proba {
    pub(super) tekst: String,
    pub(super) opis: String,
    pub(super) rx: Option<Receiver<Wynik>>,
    pub(super) bledy: Vec<(usize, String)>,
    pub(super) naprawa: bool,
    /// Tekst pliku, na ktorym oparto zmiane (#11): przed zapisem sprawdzamy, czy agent nie zapisal w miedzyczasie swojej wersji.
    pub(super) baza: String,
}

/// Przebudowa probna tekstu `tekst` w watku w tle; wynik przychodzi kanalem.
/// Wlasny plik dla kazdej proby (#15, 2026-12-08): poprzednia proba moze jeszcze trwac w swoim watku, a wspolny plik
/// dawal jej nadpisanie/skasowanie pliku nowej proby w trakcie przebudowy (poprawna zmiana odrzucona jako bledna).
fn uruchom_probe(silnik: crate::Silnik, sc: &std::path::Path, tekst: String) -> Receiver<Wynik> {
    let proba = projekt::zapis::plik_proby(sc, "proba_okno");
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let w = match std::fs::write(&proba, &tekst) {
            Ok(()) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| silnik(&proba)))
                .unwrap_or_else(|_| Wynik { bledy: vec!["przebudowa zakończyła się awarią".into()], linie_bledow: vec![(0, "przebudowa zakończyła się awarią".into())], ..Default::default() }),
            Err(e) => Wynik { bledy: vec![e.to_string()], linie_bledow: vec![(0, format!("nie można zapisać próby: {e}"))], ..Default::default() },
        };
        let _ = std::fs::remove_file(&proba);
        let _ = tx.send(w);
    });
    rx
}

impl App {
    /// Zmiana z kolumny historii: najpierw proba przebudowy w tle, plik zmienia sie tylko, gdy model jest poprawny.
    pub(super) fn zmien_historie(&mut self, nowy: String, opis: String) {
        let sc = match self.sciezka.clone() { Some(s) => s, None => return };
        let opis = match &self.proba { Some(p) if !p.opis.is_empty() => format!("{}; {}", p.opis, opis), _ => opis };
        // kolejna zmiana na nieudanej probie dalej opiera sie na tym samym pliku
        let baza = self.proba.as_ref().map(|p| p.baza.clone()).unwrap_or_else(|| self.tekst_modelu.clone());
        let rx = uruchom_probe(self.silnik.clone(), &sc, nowy.clone());
        self.proba = Some(Proba { tekst: nowy, opis, rx: Some(rx), bledy: vec![], naprawa: false, baza });
    }

    pub(super) fn sprawdz_probe(&mut self) {
        let sc = match self.sciezka.clone() { Some(s) => s, None => return };
        let w = match self.proba.as_ref().and_then(|p| p.rx.as_ref()).map(|rx| rx.try_recv()) {
            Some(Ok(w)) => w,
            Some(Err(TryRecvError::Disconnected)) => Wynik { linie_bledow: vec![(0, "próba przerwana".into())], ..Default::default() },
            _ => return,
        };
        let p = self.proba.as_mut().unwrap();
        p.rx = None;
        if w.bledy.is_empty() {
            projekt::wersje::do_historii(&sc);
            // przez plik tymczasowy i tylko gdy nikt nie zmienil pliku w czasie proby (#11, 2026-12-06)
            match projekt::zapis::zapisz_jesli_bez_zmian(&sc, &p.baza, &p.tekst) {
                Ok(()) => { self.proba = None; self.uruchom_model(); }
                Err(e) => p.bledy = vec![(0, e)],
            }
        } else {
            // zmiana nie przeszla: bryla wraca na miejsce
            if self.ruch_zalegly.take().is_some() { self.podsw.0 = vec![("".into(), u32::MAX, false)]; }
            let p = self.proba.as_mut().unwrap();
            p.bledy = if w.linie_bledow.is_empty() { w.bledy.iter().map(|b| (0, b.clone())).collect() } else { w.linie_bledow };
        }
    }

    pub(super) fn panel_historii(&mut self, ctx: &egui::Context) {
        let pracuje = self.agent().pracuje;
        if self.proba.as_ref().map(|p| p.naprawa).unwrap_or(false) && !pracuje && !self.agent_pracowal {
            self.proba = None; // agent skonczyl naprawe - obowiazuje plik
        }
        let sc = match self.sciezka.clone() { Some(s) => s, None => return };
        let (tekst, bledy, sprawdzam) = match &self.proba {
            Some(p) => (p.tekst.clone(), p.bledy.clone(), p.rx.is_some()),
            None => (self.tekst_modelu.clone(), self.linie_bledow.clone(), self.rx_model.is_some()),
        };
        let kroki = projekt::kroki::kroki(&tekst);
        let opisy: Vec<projekt::opis_kroku::OpisKroku> = kroki.iter().map(|k| projekt::opis_kroku::opisz(&k.tekst)).collect();
        let parametr = |i: usize| opisy[i].ikona == projekt::opis_kroku::Ikona::Parametr;
        // kolejnosc na ekranie: parametry, potem reszta w kolejnosci pliku
        let kolejnosc: Vec<usize> = (0..kroki.len()).filter(|&i| parametr(i)).chain((0..kroki.len()).filter(|&i| !parametr(i))).collect();
        // nowe/zmienione kroki od poprzednio pokazanego tekstu
        let mut przewin_do: Option<usize> = None;
        if tekst != self.hist_znane.0 {
            let teksty: Vec<String> = kroki.iter().map(|k| k.tekst.clone()).collect();
            if !self.hist_znane.0.is_empty() {
                let mut stare = self.hist_znane.1.clone();
                let nowe: Vec<usize> = teksty.iter().enumerate().filter(|(_, t)| match stare.iter().position(|s| s == *t) { Some(j) => { stare.remove(j); false } None => true }).map(|(i, _)| i).collect();
                if !nowe.is_empty() { przewin_do = kolejnosc.iter().copied().find(|i| nowe.contains(i)); self.hist_nowe = Some((nowe, Instant::now())); }
            }
            self.hist_znane = (tekst.clone(), teksty);
        }
        let jasnosc: Vec<f32> = (0..kroki.len()).map(|i| match &self.hist_nowe {
            Some((n, t)) if n.contains(&i) => (1.0 - t.elapsed().as_secs_f32() / 4.0).max(0.0),
            _ => 0.0,
        }).collect();
        let mut zakoncz_pole = false;
        if self.hist_nowe.as_ref().map(|(_, t)| t.elapsed().as_secs_f32() < 4.0).unwrap_or(false) { ctx.request_repaint_after(Duration::from_millis(40)); }
        let pierwszy_blad = bledy.iter().map(|b| b.0).filter(|l| *l > 0).min();
        let mut zmiana: Option<(String, String)> = None;
        let mut cofnij = false;
        let mut porzuc = false;
        let mut napraw = false;
        let mut zacznij_edycje: Option<usize> = None;
        let mut koniec_edycji = false;
        // klawiatura: strzalki = wybor kroku, Enter = edycja (gdy zaden inny element nie ma fokusu)
        let mut przewin = false;
        if self.hist_edycja.is_none() && !kroki.is_empty() && ctx.memory(|m| m.focused().is_none()) {
            if let Some(z) = self.hist_zaznaczony {
                let (gora, dol, enter, esc) = ctx.input_mut(|i| (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                ));
                let z = z.min(kroki.len() - 1);
                let poz = kolejnosc.iter().position(|&x| x == z).unwrap_or(0);
                if gora { self.hist_zaznaczony = Some(kolejnosc[poz.saturating_sub(1)]); przewin = true; }
                if dol { self.hist_zaznaczony = Some(kolejnosc[(poz + 1).min(kolejnosc.len() - 1)]); przewin = true; }
                if enter && !pracuje && !sprawdzam { zacznij_edycje = Some(z); }
                if esc { self.hist_zaznaczony = None; }
            }
        }
        let panel = egui::SidePanel::left("historia").default_width(290.0).width_range(200.0..=560.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let wersje = projekt::wersje::liczba_wersji(&sc);
                    if self.proba.is_none() && ui.add_enabled(wersje > 0 && !pracuje, egui::Button::new("Cofnij").small()).clicked() { cofnij = true; }
                });
            });
            if let Some(p) = &self.proba {
                ui.add_space(4.0);
                if p.rx.is_some() {
                    ui.weak("Sprawdzam zmianę...");
                } else if p.naprawa {
                    ui.colored_label(Color32::from_rgb(150, 190, 240), "Agent naprawia model...");
                } else {
                    let opis = p.bledy.first().map(|b| if b.0 > 0 { format!("linia {}: {}", b.0, b.1) } else { b.1.clone() }).unwrap_or_default();
                    ui.colored_label(Color32::from_rgb(255, 120, 100), "Ta zmiana psuje model, więc plik zostaje bez zmian:");
                    ui.label(egui::RichText::new(opis).color(Color32::from_rgb(255, 170, 150)));
                    ui.horizontal(|ui| {
                        let b = egui::Button::new(egui::RichText::new("Napraw z agentem").strong().color(Color32::from_rgb(40, 20, 60))).fill(Color32::from_rgb(255, 215, 0));
                        if ui.add_enabled(!pracuje, b).clicked() { napraw = true; }
                        if ui.button("Porzuć zmianę").clicked() { porzuc = true; }
                    });
                }
            }
            ui.separator();
            let blokada = pracuje || sprawdzam || self.proba.as_ref().map(|p| p.naprawa).unwrap_or(false);
            egui::ScrollArea::vertical().id_salt("kroki").auto_shrink([false, false]).show(ui, |ui| {
                let mut cel_upuszczenia: Option<(usize, usize)> = None;
                let mut nr = 0;
                for (poz, &i) in kolejnosc.iter().enumerate() {
                    let k = &kroki[i];
                    let o = &opisy[i];
                    if poz > 0 && parametr(kolejnosc[poz - 1]) && !parametr(i) { ui.separator(); }
                    if !parametr(i) { nr += 1; }
                    let (od, do_) = (k.od + 1, k.do_);
                    let blad = bledy.iter().find(|b| b.0 >= od && b.0 <= do_);
                    let uwaga = if self.proba.is_none() { self.linie_uwag.iter().find(|b| b.0 >= od && b.0 <= do_).cloned() } else { None };
                    let niezrobiony = pierwszy_blad.map(|l| od > l).unwrap_or(false);
                    if let Some((enr, tx, fokus)) = &mut self.hist_edycja {
                        if *enr == i {
                            // Enter (bez Shift) zatwierdza - zabrany, zanim pole wstawi nowa linie; Shift+Enter = nowa linia
                            let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                            let r = ui.add(egui::TextEdit::multiline(tx).font(egui::TextStyle::Monospace).desired_rows(1).desired_width(f32::INFINITY));
                            let mial_fokus = *fokus; // fokus nadany w poprzedniej klatce (prosba dziala od nastepnej)
                            if !*fokus { r.request_focus(); *fokus = true; }
                            if enter {
                                let nowy = tx.trim_end_matches('\n').to_string();
                                if nowy.trim() != k.tekst.trim() {
                                    zmiana = Some((projekt::kroki::zmien(&tekst, i, &nowy), format!("zmienił krok '{}' na '{}'", k.tekst.trim(), nowy.trim())));
                                }
                                koniec_edycji = true;
                            } else if mial_fokus && !r.has_focus() {
                                // klik gdzie indziej albo Esc = anulowanie, bez zmian w pliku
                                koniec_edycji = true;
                            }
                            continue;
                        }
                    }
                    let kolor = if blad.is_some() { Color32::from_rgb(255, 120, 100) }
                        else if uwaga.is_some() { Color32::from_rgb(255, 205, 90) }
                        else if niezrobiony { Color32::from_gray(110) }
                        else { Color32::from_rgb(230, 230, 235) };
                    let kol_ikony = if blad.is_some() || niezrobiony { kolor } else { super::ikony_krokow::kolor(o.ikona) };
                    let zaznaczony = self.hist_zaznaczony == Some(i);
                    let wiersz = ui.horizontal(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        if !blokada {
                            ui.dnd_drag_source(ui.id().with(("krok", i)), i, |ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 18.0), Sense::hover());
                                for (dx, dy) in [(2.0, 5.0), (6.0, 5.0), (2.0, 9.0), (6.0, 9.0), (2.0, 13.0), (6.0, 13.0)] {
                                    ui.painter().circle_filled(r.min + Vec2::new(dx, dy), 1.2, Color32::from_gray(120));
                                }
                            });
                        }
                        let numer = if parametr(i) { String::new() } else { nr.to_string() };
                        ui.add_sized([18.0, 18.0], egui::Label::new(egui::RichText::new(numer).small().color(Color32::from_gray(120))));
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        super::ikony_krokow::rysuj(ui.painter(), r, o.ikona, kol_ikony);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !blokada && ui.small_button("x").on_hover_text("Usuń ten krok").clicked() {
                                zmiana = Some((projekt::kroki::usun(&tekst, i), format!("usunął krok '{}'", k.tekst.trim())));
                            }
                            // pola wartosci (od prawej): przedrostek, liczba, jednostka
                            for (j, p) in o.pola.iter().enumerate().rev() {
                                if !p.jedn.is_empty() { ui.label(egui::RichText::new(p.jedn).small().color(Color32::from_gray(140))); }
                                match &mut self.hist_pole {
                                    Some((pk, pj, buf, fokus)) if *pk == i && *pj == j => {
                                        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                                        let r = ui.add(egui::TextEdit::singleline(buf).desired_width(56.0).font(egui::TextStyle::Monospace));
                                        let mial = *fokus;
                                        if !*fokus { r.request_focus(); *fokus = true; }
                                        if enter {
                                            let nowy = buf.trim().replace(',', ".");
                                            if !nowy.is_empty() && nowy != p.tekst.trim() {
                                                let t = projekt::opis_kroku::podmien(&k.tekst, p, &nowy);
                                                zmiana = Some((projekt::kroki::zmien(&tekst, i, &t), format!("zmienił w kroku '{}' wartość {} na {}", k.tekst.trim(), p.tekst.trim(), nowy)));
                                            }
                                            zakoncz_pole = true;
                                        } else if mial && !r.has_focus() { zakoncz_pole = true; }
                                    }
                                    _ => {
                                        let b = egui::Button::new(egui::RichText::new(p.tekst.trim()).monospace().color(kolor)).small().fill(Color32::from_rgb(40, 44, 54));
                                        if ui.add_enabled(!blokada, b).clicked() { self.hist_pole = Some((i, j, p.tekst.trim().to_string(), false)); self.hist_edycja = None; }
                                    }
                                }
                                if !p.przed.is_empty() { ui.label(egui::RichText::new(p.przed).small().color(Color32::from_gray(160))); }
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let mut t = egui::RichText::new(&o.nazwa).color(kolor);
                                if niezrobiony { t = t.italics(); }
                                let r = ui.add(egui::Label::new(t).sense(Sense::click()));
                                let mut pomoc = String::new();
                                if !k.komentarz.is_empty() { pomoc.push_str(&k.komentarz); pomoc.push_str("\n\n"); }
                                pomoc.push_str(&k.tekst);
                                if let Some(b) = blad { pomoc.push_str(&format!("\n\nBłąd: {}", b.1)); }
                                if niezrobiony { pomoc.push_str("\n\nNie przeliczony (wcześniejszy krok ma błąd)."); }
                                let r = r.on_hover_text(pomoc);
                                if r.clicked() && !blokada { zacznij_edycje = Some(i); }
                            });
                        });
                    }).response;
                    // krok nowy albo zmieniony: zolte tlo gasnace przez 4 s
                    let sw = jasnosc[i];
                    if sw > 0.0 { ui.painter().rect_filled(wiersz.rect.expand(1.0), 3.0, Color32::from_rgba_unmultiplied(255, 215, 0, (60.0 * sw) as u8)); }
                    if przewin_do == Some(i) { wiersz.scroll_to_me(None); }
                    // uwaga: krok wykonany inaczej niz zapisano (np. mniejszy promien) - jedna linia pod krokiem
                    if let Some(u) = &uwaga { ui.label(egui::RichText::new(&u.1).small().color(Color32::from_rgb(255, 205, 90))); }
                    if zaznaczony {
                        ui.painter().rect_stroke(wiersz.rect.expand(1.0), 3.0, Stroke::new(1.5f32, Color32::from_rgb(96, 156, 235)));
                        if przewin { wiersz.scroll_to_me(None); }
                    }
                    // upuszczenie przeciaganego kroku: nad albo pod tym wierszem
                    if let (Some(z), Some(m)) = (wiersz.dnd_hover_payload::<usize>(), ui.input(|i| i.pointer.hover_pos())) {
                        let gora = m.y < wiersz.rect.center().y;
                        let y = if gora { wiersz.rect.top() } else { wiersz.rect.bottom() };
                        if *z != i { ui.painter().hline(wiersz.rect.x_range(), y, Stroke::new(2.0f32, Color32::from_rgb(255, 215, 0))); }
                        if let Some(z) = wiersz.dnd_release_payload::<usize>() {
                            cel_upuszczenia = Some((*z, if gora { i } else { i + 1 }));
                        }
                    }
                }
                if let Some((z, przed)) = cel_upuszczenia {
                    let n = projekt::kroki::przenies(&tekst, z, przed);
                    if n != tekst {
                        let gdzie = if przed >= kroki.len() { "na koniec".to_string() } else { format!("przed '{}'", kroki[przed].tekst.lines().next().unwrap_or("").trim()) };
                        zmiana = Some((n, format!("przesunął krok '{}' {}", kroki[z].tekst.lines().next().unwrap_or("").trim(), gdzie)));
                    }
                }
            });
        });
        // klik poza kolumna konczy wybieranie strzalkami
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                if !panel.response.rect.contains(p) { self.hist_zaznaczony = None; }
            }
        }
        // najpierw zamkniecie starej edycji, potem otwarcie nowej (klik w inny krok robi oba naraz)
        if koniec_edycji { self.hist_edycja = None; }
        if zakoncz_pole { self.hist_pole = None; }
        if zacznij_edycje.is_some() || zmiana.is_some() { self.hist_pole = None; }
        if let Some(i) = zacznij_edycje { self.hist_edycja = Some((i, kroki[i].tekst.clone(), false)); self.hist_zaznaczony = Some(i); }
        if let Some((nowy, opis)) = zmiana { self.hist_edycja = None; self.zmien_historie(nowy, opis); }
        if porzuc { self.proba = None; }
        if cofnij {
            if let Err(e) = projekt::wersje::cofnij(&sc) { self.bledy = vec![e]; } else { self.uruchom_model(); }
        }
        if napraw {
            if let Some(p) = &mut self.proba {
                p.naprawa = true;
                let bl: Vec<String> = p.bledy.iter().map(|b| if b.0 > 0 { format!("linia {}: {}", b.0, b.1) } else { b.1.clone() }).collect();
                let wiad = format!(
                    "Użytkownik zmienił historię modelu w kolumnie historii: {}. Ta wersja się nie przebudowuje, więc plik na dysku jest jeszcze stary (poprawny). \
Zrób tak, żeby model był spójny i zgodny z zamiarem użytkownika: zachowaj jego zmianę, a popraw kroki, które od niej zależą (nazwy, kolejność, odwołania). \
Zapisz wynik narzędziem zapisz i krótko powiedz, co poprawiłeś. Jeśli zamiar jest niejasny, zapytaj.\n\nBłędy przebudowy:\n{}\n\nWersja użytkownika (z błędem):\n{}",
                    p.opis, bl.join("\n"), p.tekst);
                let exe = projekt::miejsca::program();
                agent::uruchom(&self.agent, &sc, &exe, Some(wiad));
                self.agent_pracowal = true;
            }
        }
        if sprawdzam { ctx.request_repaint_after(Duration::from_millis(50)); }
    }

}

#[cfg(test)]
mod testy {
    use super::*;
    use std::time::Duration;

    /// #15: druga zmiana z historii startuje, gdy pierwsza jeszcze sie buduje. Kazda proba musi przebudowac
    /// swoj tekst, a pliki probne nie moga zostac w folderze modelu.
    #[test]
    fn dwie_rownoczesne_proby_nie_psuja_sie_nawzajem() {
        let k = std::env::temp_dir().join(format!("wedmcad_proby_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        let sc = k.join("m.bryla");
        // udawany silnik: czyta plik, czeka (jak dluga przebudowa) i czyta jeszcze raz - blad, gdy plik zniknal lub sie zmienil
        let silnik: crate::Silnik = std::sync::Arc::new(|p: &std::path::Path| {
            let przed = std::fs::read_to_string(p).unwrap_or_default();
            std::thread::sleep(Duration::from_millis(150));
            let po = std::fs::read_to_string(p).unwrap_or_default();
            let bledy = if przed == po && !po.is_empty() { vec![] } else { vec![format!("plik próby zmieniony: {przed:?} -> {po:?}")] };
            Wynik { bledy, ..Default::default() }
        });
        let rx1 = uruchom_probe(silnik.clone(), &sc, "pierwsza\n".into());
        std::thread::sleep(Duration::from_millis(50));
        let rx2 = uruchom_probe(silnik, &sc, "druga\n".into());
        for rx in [rx1, rx2] {
            let w = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(w.bledy.is_empty(), "{:?}", w.bledy);
        }
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 0, "pliki próbne zostały w folderze modelu");
        let _ = std::fs::remove_dir_all(&k);
    }
}
