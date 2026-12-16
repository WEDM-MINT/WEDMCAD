//! Pasek narzedzi zaznaczenia (prosba uzytkownika 2026-11-29; od 2026-12-16 w rogu widoku, ikony zamiast napisow - #24):
//! Notatka; krawedzie: Zaokraglij, Fazuj; sciany plaskie: Wyciagnij. Obok wymiary zaznaczonego elementu
//! (dlugosc, promien, srednica, wymiary sciany) - wpisanie innej wartosci prosi agenta o zmiane parametrow.
//! Narzedzie dopisuje krok na koncu pliku z regula wyboru (`projekt::reguly`) przez probe (`historia.rs`):
//! zmiana, ktora psuje model, czeka w kolumnie historii na "Napraw z agentem".
use super::notatki::Szkic;
use super::pasek_dolny::{ikona, Znak};
use super::*;
use projekt::elementy::{Element, Rodzaj};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Narzedzie {
    Zaokraglij,
    Fazuj,
    Wyciagnij,
    /// pole wymiaru o numerze n (z `wymiary`)
    Wymiar(usize),
}

impl Narzedzie {
    fn nazwa(self) -> &'static str {
        match self { Narzedzie::Zaokraglij => "Zaokrąglij", Narzedzie::Fazuj => "Fazuj", Narzedzie::Wyciagnij => "Wyciągnij", Narzedzie::Wymiar(_) => "" }
    }
}

/// Pole w trakcie wpisywania: narzedzie, tekst, czy dostalo juz fokus.
pub(super) type Pole = (Narzedzie, String, bool);

/// Wymiary jednego elementu do pokazania i zmiany: (nazwa, wartosc w mm).
fn wymiary(e: &Element) -> Vec<(String, f64)> {
    let o = &e.opis;
    let rozp = |i: usize| o.max[i] - o.min[i];
    let os = (0..3).find(|&i| o.kierunek[i].abs() > 1.0 - 1e-6);
    match (e.rodzaj, o.typ.as_str()) {
        (Rodzaj::Krawedz, "linia") => vec![("długość".into(), o.miara)],
        (Rodzaj::Krawedz, "okrag") => vec![("średnica".into(), 2.0 * o.promien)],
        (Rodzaj::Krawedz, "luk") => vec![("promień".into(), o.promien), ("długość".into(), o.miara)],
        (Rodzaj::Krawedz, _) => vec![("długość".into(), o.miara)],
        (Rodzaj::Sciana, "plaszczyzna") => match os {
            Some(n) => (0..3).filter(|&i| i != n).map(|i| (["X", "Y", "Z"][i].to_string(), rozp(i))).collect(),
            None => vec![],
        },
        (Rodzaj::Sciana, "walec") => {
            let mut v = vec![("średnica".to_string(), 2.0 * o.promien)];
            if let Some(n) = os { v.push(("wysokość".into(), rozp(n))); }
            v
        }
        (Rodzaj::Sciana, "kula") => vec![("średnica".into(), 2.0 * o.promien)],
        _ => vec![],
    }
}

fn liczba_z_pola(t: &str) -> Option<f64> { t.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()) }

impl App {
    pub(super) fn pasek_narzedzi(&mut self, ctx: &egui::Context) {
        if (self.zazn.is_empty() && self.bryla_zazn.is_none()) || self.przeciaganie.is_some() || self.ciag_kraw.is_some() || self.ciag_sciany.is_some() || self.rys.is_some() || self.szkic.is_some() || (self.zrzut.is_some() && !self.panele) { self.pole = None; return; }
        let Some(k) = self.kotwica.clone() else { return };
        let Some(rect) = self.rect_widoku else { return };
        let poz = self.na_ekranie(k.punkt).unwrap_or(rect.center()); // tu otworzy sie notatka
        let pracuje = self.przetwarza();
        let jedna_bryla = !self.zazn.is_empty() && self.zazn.iter().all(|e| e.bryla == self.zazn[0].bryla);
        let krawedzie = jedna_bryla && self.zazn.iter().all(|e| e.rodzaj == Rodzaj::Krawedz);
        let plaskie = jedna_bryla && self.zazn.iter().all(|e| e.rodzaj == Rodzaj::Sciana && super::sciana::odsuwalna(&e.opis.typ));
        let wym = if self.zazn.len() == 1 { wymiary(&self.zazn[0]) } else { vec![] };
        let mut notatka = false;
        let mut wykonaj: Option<(Narzedzie, f64)> = None;
        let mut otworz: Option<(Narzedzie, String)> = None;
        let mut zamknij = false;
        let mut wyglad_zm: Option<(String, projekt::wyglad::WygladBryly)> = None;
        let mut usun_kr = krawedzie && !pracuje && self.pole.is_none() && ctx.memory(|m| m.focused().is_none()) && ctx.input(|i| i.key_pressed(egui::Key::Delete));
        super::pasek_dolny::pokaz(ctx, "narzedzia", rect, |ui| {
                if ikona(ui, Znak::Notatka, false, true, "Notatka\nOpisz agentowi, co zmienić w tym miejscu.") { notatka = true; }
                let mut przycisk = |ui: &mut egui::Ui, n: Narzedzie, z: Znak, opis: &str| {
                    let wl = matches!(&self.pole, Some((x, ..)) if *x == n);
                    if ikona(ui, z, wl, !pracuje, &format!("{}\n{opis}", n.nazwa())) { otworz = Some((n, String::new())); }
                };
                if krawedzie {
                    przycisk(ui, Narzedzie::Zaokraglij, Znak::Zaokraglij, "Wpisz promień zaokrąglenia krawędzi.");
                    przycisk(ui, Narzedzie::Fazuj, Znak::Fazuj, "Wpisz wymiar ścięcia krawędzi.");
                    // jak "tangent edges" w Plasticity: wlaczone - zaokraglenie idzie gladko dalej po krawedziach stycznych
                    // (bez schodkow w narozach), wylaczone - tylko wskazane krawedzie (decyzja 29.11)
                    if ikona(ui, Znak::Styczne, self.styczne, true, "Razem ze stycznymi (włącz / wyłącz)\nZaokrąglenie obejmie też krawędzie, które gładko przechodzą w zaznaczoną.") { self.styczne = !self.styczne; }
                    // krawedz dzielaca jedna powierzchnie (rozne kroki) - usun (prosba 29.11); Delete robi to samo
                    if ikona(ui, Znak::UsunKrawedz, false, !pracuje, "Usuń krawędź   [Delete]\nScala powierzchnię podzieloną tą krawędzią.") { usun_kr = true; }
                }
                if plaskie { przycisk(ui, Narzedzie::Wyciagnij, Znak::Wyciagnij, "Wpisz, o ile wysunąć ścianę."); }
                // cala bryla: kolor i przezroczystosc (prosba 29.11)
                if let Some(b) = self.bryla_zazn.clone() {
                    let mut w = self.wyglad.0.get(&b).copied().unwrap_or(projekt::wyglad::WygladBryly { kolor: self.kolor_bryly(&b), alfa: 1.0, ukryta: false });
                    let przed = w;
                    ui.color_edit_button_srgb(&mut w.kolor).on_hover_text("Kolor bryły");
                    ui.spacing_mut().slider_width = 70.0;
                    ui.add(egui::Slider::new(&mut w.alfa, 0.1..=1.0).show_value(false)).on_hover_text(format!("Krycie: {:.0}%", przed.alfa * 100.0));
                    if ikona(ui, Znak::Ukryj, false, true, &self.dymek("ukryj", "Ukryj bryłę", None)) { w.ukryta = true; }
                    if w != przed { wyglad_zm = Some((b, w)); }
                }
                // pole aktywnego narzedzia
                if let Some((n, tx, fokus)) = &mut self.pole {
                    if !matches!(n, Narzedzie::Wymiar(_)) {
                        ui.horizontal(|ui| {
                            // Zaokraglij: liczba ujemna = faza (jak w Shapr3D i Plasticity)
                            ui.label(match n { Narzedzie::Zaokraglij if tx.trim_start().starts_with('-') => "faza", Narzedzie::Zaokraglij => "promień", Narzedzie::Fazuj => "wymiar", _ => "odległość" });
                            let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                            let r = ui.add(egui::TextEdit::singleline(tx).desired_width(70.0));
                            ui.label("mm");
                            let mial = *fokus;
                            if !*fokus {
                                r.request_focus();
                                *fokus = true;
                                // tekst wpisany zanim pole powstalo: kursor na koniec
                                if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), r.id) {
                                    let cc = egui::text::CCursor::new(tx.chars().count());
                                    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(cc)));
                                    st.store(ui.ctx(), r.id);
                                }
                            }
                            if enter { if let Some(v) = liczba_z_pola(tx) { wykonaj = Some((*n, v)); } }
                            else if mial && !r.has_focus() { zamknij = true; }
                        });
                    }
                }
                // wymiary zaznaczonego elementu (jednego)
                for (i, (nazwa, wartosc)) in wym.iter().enumerate() {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(nazwa);
                        let teraz = projekt::reguly::liczba((wartosc * 100.0).round() / 100.0);
                        match &mut self.pole {
                            Some((Narzedzie::Wymiar(j), tx, fokus)) if *j == i => {
                                let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                                let r = ui.add(egui::TextEdit::singleline(tx).desired_width(70.0));
                                let mial = *fokus;
                                if !*fokus { r.request_focus(); *fokus = true; }
                                if enter { match liczba_z_pola(tx) { Some(v) if (v - wartosc).abs() > 1e-6 => wykonaj = Some((Narzedzie::Wymiar(i), v)), _ => zamknij = true } }
                                else if mial && !r.has_focus() { zamknij = true; }
                            }
                            _ => {
                                if ui.add_enabled(!pracuje, egui::Button::new(&teraz).min_size(Vec2::new(40.0, 0.0))).clicked() { otworz = Some((Narzedzie::Wymiar(i), teraz.clone())); }
                            }
                        }
                        ui.label("mm");
                    });
                }
        });
        if zamknij { self.pole = None; }
        if let Some((b, w)) = wyglad_zm {
            if w.ukryta { self.bryla_zazn = None; self.zazn.clear(); self.kotwica = None; }
            self.ustaw_wyglad(&b, w);
        }
        if usun_kr { self.usun_krawedzie(); }
        if let Some((n, t)) = otworz { self.pole = Some((n, t, false)); }
        if notatka {
            self.pole = None;
            self.szkic = Some(Szkic { punkt: k.punkt, normalna: k.normalna, bryla: k.bryla, tekst: String::new(), ekran: poz, elementy: self.zazn.clone() });
        }
        if let Some((n, v)) = wykonaj {
            self.pole = None;
            match n {
                Narzedzie::Wymiar(i) => self.popros_o_wymiar(&wym[i].0, wym[i].1, v),
                _ if v == 0.0 => {}
                _ => self.dopisz_krok(n, v),
            }
        }
    }

    /// Usuniecie zaznaczonych krawedzi miedzy scianami jednej powierzchni: krok `ujednolic` (przez probe).
    fn usun_krawedzie(&mut self) {
        let e0 = self.zazn[0].clone();
        let Some(s) = self.siatki.iter().find(|s| s.nazwa == e0.bryla) else { return };
        let reg = projekt::reguly::regula_k(&self.zazn, &s.opisy_krawedzi, &self.kontekst_regul(&e0.bryla));
        let baza = self.proba.as_ref().map(|p| p.tekst.clone()).unwrap_or_else(|| self.tekst_modelu.clone());
        let mut nowy = baza.trim_end_matches('\n').to_string();
        nowy.push_str(&format!("\nujednolic {} krawedzie({reg})\n", e0.bryla));
        let n = self.zazn.len();
        self.zazn.clear();
        self.kotwica = None;
        self.zmien_historie(nowy, format!("usunął {n} krawędzi dzielących powierzchnię"));
    }

    /// Kontekst regul dla bryly `b`: parametry modelu i skrajne sciany plaskie (`na b.gora` itd.) - reguly odporne
    /// na zmiany wczesniejszych krokow (prosba 29.11).
    pub(super) fn kontekst_regul(&self, b: &str) -> projekt::reguly::Kontekst {
        let pl: Vec<([f64; 3], [f64; 3])> = self.siatki.iter().filter(|s| s.nazwa == b).flat_map(|s| s.opisy_scian.iter()).filter(|o| o.typ == "plaszczyzna").map(|o| (o.kierunek, o.srodek)).collect();
        let skrajne = projekt::reguly::skrajne(b, &pl);
        let parametry = self.ostatni_wynik.as_ref().map(|w| w.parametry.clone()).unwrap_or_default();
        let brzegi = projekt::reguly::brzegi_z_tekstu(&self.tekst_biezacy(), &parametry);
        // punkt wewnatrz kazdej zaznaczonej sciany: srodek najwiekszego jej trojkata (na pewno w scianie)
        let mut punkty = vec![];
        for e in self.zazn.iter().filter(|e| e.bryla == b && e.rodzaj == projekt::elementy::Rodzaj::Sciana) {
            let naj = self.siatki.iter().filter(|s| s.nazwa == b).flat_map(|s| s.trojkaty.iter().zip(&s.sciana_trojkata)).filter(|(_, n)| **n == e.numer)
                .map(|(t, _)| { let p = t.map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]); let (u, w) = ([0, 1, 2].map(|i| p[1][i] - p[0][i]), [0, 1, 2].map(|i| p[2][i] - p[0][i]));
                    let c = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]; ((c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(), [0, 1, 2].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.0)) })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, c)) = naj { punkty.push((b.to_string(), e.numer, c)); }
        }
        projekt::reguly::Kontekst { parametry, skrajne, brzegi, punkty }
    }

    /// Kolor bryly z palety (gdy nie ma wlasnego).
    fn kolor_bryly(&self, b: &str) -> [u8; 3] {
        let i = self.siatki.iter().position(|s| s.nazwa == b).unwrap_or(0);
        self.siatki.get(i).and_then(|s| s.kolor).unwrap_or(super::PALETA[i % super::PALETA.len()])
    }

    /// Nowy wyglad bryly: zapis obok modelu i przerysowanie (bez przebudowy).
    pub(super) fn ustaw_wyglad(&mut self, b: &str, w: projekt::wyglad::WygladBryly) {
        self.wyglad.0.insert(b.to_string(), w);
        if let Some(sc) = &self.sciezka { self.bledy_plikow.zapis(super::pliki_obok::WYGLAD, self.wyglad.zapisz(sc)); }
        if let Some(wyn) = self.ostatni_wynik.clone() {
            let (zazn, kotw, bryla) = (self.zazn.clone(), self.kotwica.clone(), self.bryla_zazn.clone());
            self.przyjmij_model(wyn);
            self.zazn = zazn;
            self.kotwica = kotw;
            self.bryla_zazn = bryla;
        }
    }

    /// Opcja `--wykonaj` (sprawdzanie): narzedzie na elementach z `--zaznacz`.
    pub(super) fn wykonaj_z_opcji(&mut self) {
        // rysowanie na plycie: bez zaznaczenia
        if let Some((n, v)) = self.wykonaj_start.clone() {
            // sprawdzanie zrzutem podgladu pracy agenta: postep=ZNAKI (udawany agent w trakcie pisania modelu)
            if n == "postep" && self.zrzut.is_some() {
                self.wykonaj_start = None;
                let mut a = self.agent.lock().unwrap_or_else(|e| e.into_inner());
                a.pracuje = true;
                a.start = Some(Instant::now() - Duration::from_secs(135));
                a.sygnal = Some(Instant::now());
                a.kroki = 4;
                a.czynnosc = "pisze nową wersję modelu".into();
                a.znaki = v as usize;
                a.dziennik = vec!["Agent zaczyna pracę…".into(), "· ogląda model".into(), "· zmienia model".into()];
                return;
            }
            // sprawdzanie szkicow: szkic=I (zaznacz I-ty widoczny), kawalek=K (zaznacz K-ty kawalek), szkicwyc=D (strzalka pociagnieta o D)
            if self.dopasowano && !self.siatki.is_empty() && n == "ramka" {
                // sprawdzanie: okno (1) albo przecinanie (-1) na lewej polowie widoku
                self.wykonaj_start = None;
                if let Some(r) = self.rect_widoku { self.zaznacz_ramka(r, egui::Rect::from_min_max(r.min, Pos2::new(r.center().x, r.max.y)), v > 0.0, false); }
                return;
            }
            if self.dopasowano && !self.siatki.is_empty() && matches!(n.as_str(), "szkic" | "kawalek" | "szkicwyc") {
                self.wykonaj_start = None;
                let szk = self.szkice_widoczne();
                match n.as_str() {
                    "kawalek" => if let Some(k) = projekt::przycinanie::kawalki(&szk).get(v as usize) { self.kawalki_zazn = vec![k.clone()]; },
                    "szkicwyc" => { if !szk.is_empty() { self.szkic_zazn = szk.iter().map(|s| s.nazwa.clone()).collect(); self.szkic_uch = Some(super::szkic_uchwyty::Ciag::test_wyciag(v)); } }
                    _ => if let Some(s) = szk.get(v as usize) { self.szkic_zazn = vec![s.nazwa.clone()]; },
                }
                return;
            }
            if self.dopasowano && self.zaznacz_start.is_empty() && matches!(n.as_str(), "polilinia" | "prostokat" | "okrag") {
                self.wykonaj_start = None;
                self.rysuj_z_opcji(&n, v);
                return;
            }
        }
        if (self.zazn.is_empty() && self.bryla_zazn.is_none()) || !self.zaznacz_start.is_empty() { return; }
        let Some((n, v)) = self.wykonaj_start.take() else { return };
        // sprawdzanie: co dostanie agent o zaznaczeniu
        if n == "opis" { eprintln!("{}", self.opis_zaznaczenia().map(|z| format!("[{}]\n{}", z.0, z.1)).unwrap_or_default()); return; }
        if let Some(b) = self.bryla_zazn.clone() {
            match n.as_str() {
                "upusc" => self.upusc_na_plyte(),
                "katomierz" => {
                    // sprawdzanie zrzutem: obrot w toku wokol Z o v stopni (bez zapisu)
                    let (mn, mx) = self.obwiednia_bryly(&b).unwrap_or(([0.0; 3], [0.0; 3]));
                    let c = [0, 1, 2].map(|i| (mn[i] + mx[i]) / 2.0);
                    let rozm = (0..3).map(|i| mx[i] - mn[i]).fold(0.0, f64::max);
                    self.przeciaganie = Some(super::bryla::Przeciaganie { chwyt: super::bryla::Chwyt::Obroc(2), bryla: b.clone(), punkt: c, start: Pos2::ZERO,
                        ruch: Some(super::bryla::Ruch::Obroc { os: 2, srodek: c, kat: v }), kat0: Some(-30.0), katomierz: 0.6 * rozm + 3.0, strefa: 1, a_strz: -45.0 });
                }
                "nad" => self.nad_test = Some(v as usize),
                "krycie" => self.ustaw_wyglad(&b, projekt::wyglad::WygladBryly { kolor: [220, 70, 70], alfa: v as f32, ukryta: false }),
                "przesun" => self.zapisz_ruch(&b, super::bryla::Ruch::Przesun([v, 0.0, 0.0])),
                "obroc" => {
                    let (mn, mx) = self.obwiednia_bryly(&b).unwrap_or(([0.0; 3], [0.0; 3]));
                    // ta sama droga co puszczenie uchwytu: podglad zostaje do przyjscia modelu
                    let r = super::bryla::Ruch::Obroc { os: 2, srodek: [0, 1, 2].map(|i| (mn[i] + mx[i]) / 2.0), kat: v };
                    self.ruch_zalegly = Some((b.clone(), r));
                    self.zapisz_ruch(&b, r);
                }
                _ => {}
            }
            return;
        }
        if self.rysuj_z_opcji(&n, v) { return; }
        if n == "pchnij" { self.ciag_sciany = Some(super::sciana::Pchniecie { start: Pos2::ZERO, wartosc: v, lic: None }); return; }
        if n == "usunkr" { self.usun_krawedzie(); return; }
        if n == "naścianie" || n == "nasciane" { self.plaszczyzna_ze_sciany(); self.rysuj_z_opcji("okrag", v); return; }
        if n == "robocza" { self.ustaw_robocza(self.aspekt); if v > 0.0 { self.rysuj_z_opcji("okrag", v); } return; }
        if n == "ciagnij" { self.ciag_kraw = Some(super::krawedz::Ciagniecie { start: Pos2::ZERO, wartosc: v }); return; }
        let n = match n.as_str() { "zaokraglij" => Narzedzie::Zaokraglij, "fazuj" => Narzedzie::Fazuj, _ => Narzedzie::Wyciagnij };
        self.dopisz_krok(n, v);
    }

    /// Zaokraglij / Fazuj / Wyciagnij: nowy krok na koncu pliku (przez probe przebudowy).
    pub(super) fn dopisz_krok(&mut self, n: Narzedzie, v: f64) {
        // zaokraglenie o wartosci ujemnej = faza (jak w Shapr3D i Plasticity)
        let (n, v) = if n == Narzedzie::Zaokraglij && v < 0.0 { (Narzedzie::Fazuj, -v) } else { (n, v) };
        let e0 = self.zazn[0].clone();
        let Some(s) = self.siatki.iter().find(|s| s.nazwa == e0.bryla) else { return };
        let wszystkie = if e0.rodzaj == Rodzaj::Krawedz { &s.opisy_krawedzi } else { &s.opisy_scian };
        let reg = projekt::reguly::regula_k(&self.zazn, wszystkie, &self.kontekst_regul(&e0.bryla));
        let w = projekt::reguly::liczba(v);
        let (linia, opis) = match n {
            Narzedzie::Zaokraglij => (format!("zaokraglij {} krawedzie({reg}) r={w}{}", e0.bryla, if self.styczne { "" } else { " tylko" }), format!("zaokrąglił {} krawędzi promieniem {w} mm", self.zazn.len())),
            Narzedzie::Fazuj => (format!("fazuj {} krawedzie({reg}) d={w}{}", e0.bryla, if self.styczne { "" } else { " tylko" }), format!("sfazował {} krawędzi na {w} mm", self.zazn.len())),
            Narzedzie::Wyciagnij => (format!("wyciagnij {}.sciana({reg}) o {w}", e0.bryla), format!("wyciągnął {} ścian o {w} mm", self.zazn.len())),
            Narzedzie::Wymiar(_) => return,
        };
        let baza = self.proba.as_ref().map(|p| p.tekst.clone()).unwrap_or_else(|| self.tekst_modelu.clone());
        let mut nowy = baza.trim_end_matches('\n').to_string();
        nowy.push('\n');
        nowy.push_str(&linia);
        nowy.push('\n');
        self.zazn.clear();
        self.kotwica = None;
        self.zmien_historie(nowy, opis);
    }

    /// Wpisany wymiar: agent zmienia model (parametry), bo okno nie wie, ktory parametr go wyznacza.
    fn popros_o_wymiar(&mut self, nazwa: &str, teraz: f64, chce: f64) {
        let Some(sc) = self.sciezka.clone() else { return };
        let el: Vec<String> = self.zazn.iter().map(|e| e.tekst()).collect();
        let wiad = format!(
            "Użytkownik zaznaczył w oknie: {}. Chce, żeby {} wynosiła {} mm (teraz {} mm). Zmień model tak, żeby to uzyskać, \
najlepiej przez parametry, tak żeby reszta modelu pozostała spójna. Krótko powiedz, co zmieniłeś.",
            el.join("; "), nazwa, projekt::reguly::liczba(chce), projekt::reguly::liczba(teraz));
        agent::uruchom(&self.agent, &sc, &projekt::miejsca::program(), Some(wiad));
        self.agent_pracowal = true;
    }
}
