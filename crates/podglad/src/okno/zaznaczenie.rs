//! Zaznaczanie: klik = cala bryla (uchwyty w `bryla.rs`), dwuklik = sciana/krawedz, Shift/Ctrl + klik = dodaj/odejmij
//! sciany/krawedzie, klik w tlo albo Esc = wyczysc.
//! Podswietlenie (najechany element na niebiesko, zaznaczone na zolto). Pasek narzedzi: `narzedzia.rs`.
use super::wybor::wskaz;
use super::*;
use projekt::elementy::{Element, Rodzaj};

/// Miejsce ostatniego klikniecia w zaznaczony element (tam pojawia sie pasek narzedzi i znacznik notatki).
#[derive(Clone)]
pub(super) struct Kotwica {
    pub(super) punkt: [f64; 3],
    pub(super) normalna: [f64; 3],
    pub(super) bryla: String,
}

const ZOLTY: Color32 = Color32::from_rgb(255, 215, 0);
const NIEBIESKI: Color32 = Color32::from_rgb(96, 156, 235);

impl App {
    /// Obsluga myszy nad widokiem: klik = cala bryla, dwuklik = sciana/krawedz, Ctrl/Shift+klik przy zaznaczonych
    /// scianach/krawedziach = dodaj/odejmij (decyzja uzytkownika 2026-11-29). Klik w tlo albo Esc = wyczysc.
    pub(super) fn zaznacz_mysza(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, aspekt: f64) {
        let ndc = |p: Pos2| ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let (w, h) = (rect.width() as f64, rect.height() as f64);
        // zaznaczanie czynne takze, gdy agent pracuje (prosba 29.11: wtedy chce ukrywac bryly i zmieniac krycie, zeby
        // obejrzec obiekt); narzedzia zmieniajace model blokuje osobno `przetwarza()`
        let mozna = self.zrzut.is_none() && self.przeciaganie.is_none() && self.ciag_kraw.is_none() && self.ciag_sciany.is_none() && self.rys.is_none() && self.szkic_ciag.is_none() && !self.nad_uchwytem && !self.nad_uch_szkicu && !self.nad_przekroju && self.szkic_uch.is_none() && self.miarka.is_none() && !self.obrazy.przesuwany();
        self.wskazany = if mozna && !resp.dragged() {
            resp.hover_pos().and_then(|p| wskaz(&self.siatki, &self.kamera, ndc(p), aspekt, w, h)).map(|t| t.element)
        } else { None };
        if mozna && self.szkic_dwuklik(resp, rect) { self.wskazany = None; return; }
        if mozna && self.szkic_klik(ui, resp, rect) { self.wskazany = None; return; }
        let dwuklik = resp.double_clicked_by(egui::PointerButton::Primary);
        if mozna && (resp.clicked_by(egui::PointerButton::Primary) || dwuklik) {
            let dodaj = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command);
            let traf = resp.interact_pointer_pos().and_then(|p| wskaz(&self.siatki, &self.kamera, ndc(p), aspekt, w, h));
            // dwuklik w obrys plyty roboczej (poza bryla) = menu plyty
            if dwuklik && traf.is_none() && resp.interact_pointer_pos().map(|p| self.dwuklik_plyty(rect, p)).unwrap_or(false) { return; }
            self.szkic = None;
            // Ctrl+klik na rysunku (poza bryla) = sylwetka postaci jako szkic
            let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command) && !ui.input(|i| i.modifiers.shift);
            if (!dodaj || (ctrl && traf.is_none())) && self.klik_obrazu(rect, resp.interact_pointer_pos(), traf.is_some(), ctrl) {
                self.zazn.clear(); self.bryla_zazn = None; self.kotwica = None;
                return;
            }
            match traf {
                Some(t) if dwuklik || (dodaj && !self.zazn.is_empty()) => {
                    // sciana/krawedz
                    if dodaj && !dwuklik {
                        if let Some(i) = self.zazn.iter().position(|e| *e == t.element) { self.zazn.remove(i); } else { self.zazn.push(t.element.clone()); }
                    } else {
                        self.zazn = vec![t.element.clone()];
                    }
                    self.bryla_zazn = None;
                    self.kotwica = Some(Kotwica { punkt: t.punkt, normalna: t.normalna, bryla: t.element.bryla.clone() });
                }
                Some(t) if dodaj && self.bryla_zazn.is_some() => {
                    // Ctrl/Shift+klik przy zaznaczonej bryle: dodaj/odejmij bryle (odleglosci miedzy nimi)
                    let b = t.element.bryla.clone();
                    if let Some(i) = self.bryly_dod.iter().position(|x| *x == b) { self.bryly_dod.remove(i); }
                    else if self.bryla_zazn.as_ref() != Some(&b) { self.bryly_dod.push(b); }
                }
                Some(t) => {
                    // cala bryla
                    self.bryly_dod.clear();
                    self.zazn.clear();
                    self.bryla_zazn = Some(t.element.bryla.clone());
                    self.kotwica = Some(Kotwica { punkt: t.punkt, normalna: t.normalna, bryla: t.element.bryla.clone() });
                }
                None => if !dodaj { self.zazn.clear(); self.bryla_zazn = None; }
            }
            if self.zazn.is_empty() && self.bryla_zazn.is_none() { self.kotwica = None; }
        }
        if self.bryla_zazn.is_none() { self.bryly_dod.clear(); }
        if (!self.zazn.is_empty() || self.bryla_zazn.is_some()) && ui.ctx().memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.zazn.clear();
            self.bryla_zazn = None;
            self.kotwica = None;
        }
    }

    /// Zaznaczenie z opcji `--zaznacz` (sprawdzanie zrzutem): po pierwszym dopasowaniu widoku.
    pub(super) fn zaznacz_z_opcji(&mut self, rect: egui::Rect, aspekt: f64) {
        if self.zaznacz_start.is_empty() || !self.dopasowano || self.siatki.is_empty() { return; }
        for p in std::mem::take(&mut self.zaznacz_start) {
            if let Some(t) = wskaz(&self.siatki, &self.kamera, p, aspekt, rect.width() as f64, rect.height() as f64) {
                // --wykonaj bryla|przesun|obroc: zaznaczenie calej bryly
                if matches!(self.wykonaj_start.as_ref().map(|w| w.0.as_str()), Some("bryly")) {
                    if self.bryla_zazn.is_none() { self.bryla_zazn = Some(t.element.bryla.clone()); } else { self.bryly_dod.push(t.element.bryla.clone()); }
                    continue;
                }
                if matches!(self.wykonaj_start.as_ref().map(|w| w.0.as_str()), Some("bryla" | "przesun" | "obroc" | "upusc" | "katomierz" | "nad" | "krycie")) {
                    self.bryla_zazn = Some(t.element.bryla.clone());
                    self.kotwica = Some(Kotwica { punkt: t.punkt, normalna: t.normalna, bryla: t.element.bryla.clone() });
                    continue;
                }
                if !self.zazn.contains(&t.element) { self.zazn.push(t.element.clone()); }
                self.kotwica = Some(Kotwica { punkt: t.punkt, normalna: t.normalna, bryla: t.element.bryla.clone() });
            }
        }
    }

    /// Podswietlenie: sciany przez kolory trojkatow w GL (z zaslanianiem), krawedzie nakladka tylko tam, gdzie je widac.
    pub(super) fn rysuj_zaznaczenie(&mut self, painter: &egui::Painter, rect: egui::Rect, aspekt: f64) {
        // sciany: (bryla, numer, zaznaczona?)
        // numer u32::MAX = cala bryla (zaznaczona albo najechana, gdy nie ma zaznaczonych scian/krawedzi)
        let mut sc: Vec<(String, u32, bool)> = self.zazn.iter().filter(|e| e.rodzaj == Rodzaj::Sciana).map(|e| (e.bryla.clone(), e.numer, true)).collect();
        if let Some(b) = &self.bryla_zazn { sc.push((b.clone(), u32::MAX, true)); }
        for b in &self.bryly_dod { sc.push((b.clone(), u32::MAX, true)); }
        if let Some(e) = &self.wskazany {
            if self.zazn.is_empty() {
                if self.bryla_zazn.as_ref() != Some(&e.bryla) { sc.push((e.bryla.clone(), u32::MAX, false)); }
            } else if e.rodzaj == Rodzaj::Sciana && !self.zazn.contains(e) { sc.push((e.bryla.clone(), e.numer, false)); }
        }
        let ruch = self.ruch_podgladu().map(|r| r.1);
        // sciany plaszczyzny roboczej (wszystkie kawalki w tej plaszczyznie) - lekki odcien zamiast kratki (prosba 29.11)
        let rob: Vec<(String, u32)> = match &self.robocza {
            Some(r) => match &r.bryla {
                Some(b) => self.siatki.iter().filter(|s| &s.nazwa == b).flat_map(|s| s.opisy_scian.iter().enumerate()).filter(|(_, o)| {
                    o.typ == "plaszczyzna" && crate::wektor::dot(o.kierunek, r.n) > 0.999 && crate::wektor::dot(crate::wektor::sub(o.srodek, r.srodek), r.n).abs() < 1e-3
                }).map(|(i, _)| (b.clone(), i as u32 + 1)).collect(),
                None => vec![],
            },
            None => vec![],
        };
        if sc != self.podsw.0 || ruch != self.podsw.1 || rob != self.podsw_rob {
            if let Some(m) = &self.model_gl {
                let mut tr = m.tr.clone();
                for (j, (si, f)) in m.zr_tr.iter().enumerate() {
                    let nazwa = &self.siatki.get(*si).map(|s| s.nazwa.as_str()).unwrap_or("");
                    if rob.iter().any(|(b, n)| b == nazwa && n == f) {
                        for v in &mut tr[3 * j..3 * j + 3] { v.kol = [160, 174, 240, v.kol[3]]; }
                    }
                    if let Some((_, n, z)) = sc.iter().find(|(b, n, _)| b == nazwa && (n == f || *n == u32::MAX)) {
                        // cala bryla zaznaczona: kolor bez zmian, turkusowe krawedzie jak w Tinkercadzie (`linie_z_podgladem`)
                        if *n == u32::MAX && *z { continue; }
                        // cala bryla: lekki odcien; sciana: pelny kolor
                        let k = match (*n == u32::MAX, *z) { (true, true) => [150u8, 190, 245], (true, false) => [165, 185, 215], (false, true) => [255, 205, 40], (false, false) => [120, 170, 240] };
                        for v in &mut tr[3 * j..3 * j + 3] { v.kol = [k[0], k[1], k[2], v.kol[3]]; }
                    }
                }
                let tr = self.dane_z_podgladem(tr);
                let li = self.linie_z_podgladem();
                scal(&self.pending, Scena { model: Some(Some(DaneObiektu { origin: m.origin, trojkaty: tr, linie: li, zakresy: m.przezr.clone() })), podklad: None, plyta: None, ..Default::default() });
            }
            self.podsw = (sc, ruch);
            self.podsw_rob = rob;
        }
        let ekran = |p: [f64; 3]| -> Option<Pos2> {
            let (nx, ny, _) = self.kamera.rzutuj(p, aspekt)?;
            Some(Pos2::new(rect.center().x + (nx * rect.width() as f64 / 2.0) as f32, rect.center().y - (ny * rect.height() as f64 / 2.0) as f32))
        };
        let rysuj = |e: &Element, kol: Color32| {
            if e.rodzaj != Rodzaj::Krawedz { return; }
            for s in self.siatki.iter().filter(|s| s.nazwa == e.bryla) {
                for (o, k) in s.krawedzie.iter().zip(&s.krawedz_odcinka) {
                    if *k != e.numer { continue; }
                    let (a, b) = (o[0].map(|x| x as f64), o[1].map(|x| x as f64));
                    if !super::wybor::widoczny(&self.siatki, &self.kamera, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0]) { continue; }
                    if let (Some(a), Some(b)) = (ekran(a), ekran(b)) { painter.line_segment([a, b], Stroke::new(3.0f32, kol)); }
                }
            }
        };
        if let Some(e) = &self.wskazany { if !self.zazn.contains(e) { rysuj(e, NIEBIESKI); } }
        for e in &self.zazn { rysuj(e, ZOLTY); }
    }

    /// Punkt swiata na ekranie (w ostatnim prostokacie widoku).
    pub(super) fn na_ekranie(&self, p: [f64; 3]) -> Option<Pos2> {
        let r = self.rect_widoku?;
        let (nx, ny, _) = self.kamera.rzutuj(p, self.aspekt)?;
        Some(Pos2::new(r.center().x + (nx * r.width() as f64 / 2.0) as f32, r.center().y - (ny * r.height() as f64 / 2.0) as f32))
    }

    /// Opis zaznaczenia dla agenta: (krotko - do rozmowy w oknie, pelny). Sciany/krawedzie z polozeniem i gotowa regula
    /// wyboru do pliku (ta sama co w narzedziach okna), cala bryla, szkic, plaszczyzna robocza. None - nic nie zaznaczono.
    pub(super) fn opis_zaznaczenia(&self) -> Option<(String, String)> {
        let mut krotko: Vec<String> = vec![];
        let mut pelny: Vec<String> = vec![];
        let mut grupy: Vec<(String, Rodzaj)> = vec![];
        for e in &self.zazn { if !grupy.contains(&(e.bryla.clone(), e.rodzaj)) { grupy.push((e.bryla.clone(), e.rodzaj)); } }
        for (b, r) in &grupy {
            let el: Vec<Element> = self.zazn.iter().filter(|e| &e.bryla == b && e.rodzaj == *r).cloned().collect();
            let wszystkie: Vec<projekt::elementy::Opis> = self.siatki.iter().filter(|s| &s.nazwa == b)
                .flat_map(|s| if *r == Rodzaj::Krawedz { s.opisy_krawedzi.clone() } else { s.opisy_scian.clone() }).collect();
            let reg = projekt::reguly::regula_k(&el, &wszystkie, &self.kontekst_regul(b));
            let n = el.len();
            let kilka = (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100));
            let (co, wybor) = match r {
                Rodzaj::Krawedz => (if n == 1 { "krawędź".to_string() } else { format!("{n} {}", if kilka { "krawędzie" } else { "krawędzi" }) }, format!("{b} krawedzie({reg})")),
                Rodzaj::Sciana => (if n == 1 { "ściana".to_string() } else { format!("{n} {}", if kilka { "ściany" } else { "ścian" }) }, format!("{b}.sciana({reg})")),
            };
            krotko.push(format!("{co} bryły {b}"));
            pelny.push(format!("- bryła {b}: {co}; wybór do pliku: `{wybor}`"));
            for e in &el { pelny.push(format!("  - {}", e.tekst())); }
        }
        if let Some(b) = &self.bryla_zazn {
            krotko.push(format!("bryła {b}"));
            pelny.push(format!("- cała bryła {b}"));
        }
        for n in &self.szkic_zazn {
            krotko.push(format!("szkic {n}"));
            let l = self.tekst_modelu.lines().find(|l| l.trim_start().starts_with(&format!("szkic {n} "))).unwrap_or("").trim().to_string();
            pelny.push(format!("- narysowany szkic {n}: `{l}`"));
        }
        if let Some(r) = &self.robocza {
            let pl = self.plaszczyzna_rys().map(|p| format!(" (rysunek na niej: `na {}`)", p.na)).unwrap_or_default();
            pelny.push(format!("- płaszczyzna robocza na ścianie bryły {}, normalna ({}, {}, {}){pl}", r.bryla.clone().unwrap_or_default(),
                projekt::reguly::liczba(r.n[0]), projekt::reguly::liczba(r.n[1]), projekt::reguly::liczba(r.n[2])));
        }
        if let Some(i) = self.obrazy.zazn {
            if let Some(o) = self.obrazy.lista.obrazy.get(i) {
                krotko.push(format!("rysunek {}", o.plik));
                pelny.push(format!("- wstawiony rysunek {} ({}; narzędzie rysunek, nr={})", i + 1, o.plik, i + 1));
            }
        }
        if pelny.is_empty() { return None; }
        Some((krotko.join(", "), format!("Zaznaczenie w oknie w chwili wysłania wiadomości (gdy użytkownik pisze 'wybrane', 'zaznaczone', 'te krawędzie/ściany' - chodzi o te elementy; zaokrąglając lub fazując wybrane krawędzie dopisz na końcu kroku `tylko`, żeby nie objąć innych):\n{}", pelny.join("\n"))))
    }
}
