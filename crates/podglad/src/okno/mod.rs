//! Okno programu (stan i kolejnosc rysowania). Czesci okna sa w osobnych plikach:
//! - `widok`    - widok 3D: mysz, manipulator, kostka, rysowanie GL, znaczniki,
//! - `historia` - kolumna historii (kroki modelu),
//! - `notatki`  - notatki dla agenta i rozmowa z nim,
//! - `start`    - ekran startowy z ostatnio uzywanymi modelami (miniatury),
//! - `ustawienia` - ekran ustawien (przyciski manipulatora),
//! - `wybor_agenta` - agent i model nad polem wiadomosci,
//! - `rysunek`  - podklad 2D (PDF/DWG/DXF): siatka linii, teksty, panel warstw,
//! - `wybor`    - wskazywanie elementow modelu myszą (krawedz albo sciana pod kursorem),
//! - `belka`    - wlasny pasek tytulu: ikona, WEDMCAD, dyskietka/drukarka/upusc, min/max/zamknij,
//! - `plik`     - Zapisz jako i Do OrcaSlicera (praca w tle),
//! - `narzedzia` - pasek narzedzi przy zaznaczeniu (Notatka, Zaokraglij, Fazuj, Wyciagnij, wymiary),
//! - `bryla`    - cala bryla: ramka, uchwyty, przesuwanie i obracanie (jak w Tinkercadzie),
//! - `zaznaczenie` - zaznaczone sciany/krawedzie, podswietlenie, pasek narzedzi (m.in. notatka),
//! - `odleglosci` - linie odleglosci przy zaznaczeniu (do plaszczyzny roboczej, miedzy brylami/scianami),
//! - `miarka`   - pomiar miedzy dwoma punktami ze skladowymi X/Y/Z,
//! - `obrazy`   - obrazy i strony PDF wstawione jako podklad (ikona na pasku tytulu, przeciagniecie pliku na okno).
//! Model jest w pliku `.bryla`: okno przeladowuje go po kazdym zapisie (agent, terminal, kolumna historii).
mod belka;
mod bryla;
mod historia;
mod ikony_krokow;
mod krawedz;
mod narzedzia;
mod notatki;
mod obrazy;
mod obszary;
mod pasek_dolny;
mod plik;
mod pliki_obok;
mod plyta_menu;
mod ukryte;
mod przekroj;
mod przyciaganie;
mod ramka;
mod robocza;
mod rysowanie;
mod sciana;
mod licowanie;
mod miarka;
mod odleglosci;
mod skroty;
mod szkic_uchwyty;
mod szkice;
mod rysunek;
mod start;
mod ustawienia;
mod wybor_agenta;
mod widok;
mod wybor;
mod wymiary;
mod zaznaczenie;

use historia::Proba;
use notatki::Szkic;
use rysunek::{Plaszcz, TekstGl};
use crate::gl::{DaneObiektu, Gpu, Scena};
use crate::kamera::Kamera;
use crate::kostka::{kostka, Akcja, Kierunek};
use projekt::agent;
use projekt::notatki::{Notatka, Notatki, Stan};
use crate::siatka::{wierzcholki_trojkatow, Siatka, Wierz, Wynik};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Sense, Stroke, Vec2};
use eframe::egui_glow;
use podklad::{Ksztalt, OpcjePdf, Podklad, Zrodlo};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub type Silnik = Arc<dyn Fn(&Path) -> Wynik + Send + Sync>;

#[derive(Clone, Debug, Default)]
pub struct Opcje {
    /// Skala 1:N dla podkladu PDF.
    pub skala_pdf: Option<f64>,
    /// Zapisz zrzut okna do PNG i zamknij.
    pub zrzut: Option<PathBuf>,
    /// Czekanie przed zrzutem (ms).
    pub po_ms: u64,
    /// Zrzut razem z panelami (historia, notatki) - do sprawdzania wygladu okna.
    pub panele: bool,
    /// Do sprawdzania zrzutem: zaznacz elementy pod tymi punktami widoku (x,y w -1..1) po wczytaniu modelu.
    pub zaznacz: Vec<(f64, f64)>,
    /// Miniatura na ekran startowy: sam model (bez kostki i plyty), male okno.
    pub miniatura: bool,
    /// Start od ekranu ustawien (do sprawdzania zrzutem).
    pub ustawienia: bool,
    /// Do sprawdzania: po `zaznacz` wykonaj narzedzie (zaokraglij|fazuj|wyciagnij, wartosc).
    pub wykonaj: Option<(String, f64)>,
    /// gora, dol, przod, tyl, lewy, prawy, izo
    pub widok: Option<String>,
    /// xy, xz, yz
    pub plaszczyzna: Option<String>,
    /// Rzut rownolegly zamiast perspektywy.
    pub rownolegly: bool,
    /// Po pierwszym dopasowaniu: cel (x,y,z w ukladzie swiata) i odleglosc kamery.
    pub kamera: Option<[f64; 4]>,
    /// Okno poza ekranem (do zrzutu dla agenta, bez migania na pulpicie).
    pub ukryte: bool,
    /// Kierunek patrzenia [yaw, pitch] w stopniach (np. widok z notatki).
    pub kat: Option<[f64; 2]>,
}

const PALETA: [[u8; 3]; 6] = [[150, 172, 205], [208, 168, 120], [140, 192, 150], [196, 146, 176], [204, 204, 132], [132, 192, 204]];
const TLO: Color32 = Color32::from_rgb(32, 34, 40);

/// Model w GL bez podswietlen (do podswietlania i podgladu przesuwania/obracania bryly).
pub(super) struct ModelGl {
    pub(super) tr: Vec<Wierz>,
    pub(super) li: Vec<Wierz>,
    pub(super) origin: [f64; 3],
    /// (indeks siatki, numer sciany) kazdego trojkata
    pub(super) zr_tr: Vec<(usize, u32)>,
    /// indeks siatki kazdego odcinka (para wierzcholkow w `li`)
    pub(super) zr_li: Vec<usize>,
    /// bryly przezroczyste: (indeks siatki, pierwszy wierzcholek, liczba wierzcholkow) w `tr` - `gl.rs` rysuje je osobno
    pub(super) przezr: Vec<(usize, i32, i32)>,
}

pub struct App {
    sciezka: Option<PathBuf>,
    mtime: Option<SystemTime>,
    ostatnie_sprawdzenie: Instant,
    silnik: Silnik,
    rx_model: Option<Receiver<Wynik>>,
    ponow_model: bool,
    bledy: Vec<String>,
    /// uszkodzone pliki ustawien, notatek, obrazow, wygladu (`pliki_obok.rs`)
    bledy_plikow: pliki_obok::BledyPlikow,
    info: String,
    model_obw: Option<([f64; 3], [f64; 3])>,
    model_gotowy: bool,

    podklad: Option<Podklad>,
    podklad_nazwa: String,
    rx_podklad: Option<Receiver<Result<Podklad, String>>>,
    podklad_blad: Option<String>,
    plaszcz: Plaszcz,
    teksty: Vec<TekstGl>,
    skala_txt: String,
    skala_n: Option<f64>,

    pending: Arc<Mutex<Scena>>,
    gpu: Arc<Mutex<Option<Gpu>>>,
    blad_gl: Arc<Mutex<Option<String>>>,
    kamera: Kamera,
    dopasowano: bool,
    kursor: Option<[f64; 2]>,

    kamera_start: Option<[f64; 4]>,
    /// obrot widoku do wykonania (piksele myszy) - wygladzanie, patrz `widok.rs`
    obrot_zalegly: (f64, f64),
    /// animacja widoku: (start yaw, pitch, cel, odl), (koniec ...), chwila startu
    anim: Option<([f64; 6], [f64; 6], Instant)>,

    /// siatki modelu (wspolrzedne swiata) - do wskazywania myszą
    siatki: Vec<Siatka>,
    notatki: Notatki,
    notatki_mtime: Option<SystemTime>,
    szkic: Option<Szkic>,
    /// zaznaczone sciany i krawedzie, najechany element, miejsce ostatniego klikniecia
    zazn: Vec<projekt::elementy::Element>,
    wskazany: Option<projekt::elementy::Element>,
    kotwica: Option<zaznaczenie::Kotwica>,
    rect_widoku: Option<egui::Rect>,
    /// pole narzedzia albo wymiaru w trakcie wpisywania
    pole: Option<narzedzia::Pole>,
    /// wiersz wybrany na ekranie startowym
    start_wybor: usize,
    /// nowy projekt w trakcie nazywania: (nazwa, fokus nadany, blad)
    nowy_projekt: Option<(String, bool, Option<String>)>,
    ustawienia: projekt::ustawienia::Ustawienia,
    /// ekran ustawien otwarty (z ekranu startowego)
    w_ustawieniach: bool,
    /// miniatury modeli na ekranie startowym
    miniatury: start::Miniatury,
    /// model w GL bez podswietlen: trojkaty, linie, srodek, (siatka, numer sciany) kazdego trojkata
    model_gl: Option<ModelGl>,
    /// sciany podswietlone w GL w ostatniej klatce (zeby nie wgrywac bez zmian)
    podsw: (Vec<(String, u32, bool)>, Option<bryla::Ruch>),
    /// zaznaczona cala bryla (klik) i przeciaganie jej uchwytu
    bryla_zazn: Option<String>,
    /// bryly dodane do zaznaczenia Ctrl/Shift+klikiem (odleglosci miedzy nimi, `odleglosci.rs`)
    bryly_dod: Vec<String>,
    /// miarka (klawisz M): punkty pomiaru
    miarka: Option<miarka::Miarka>,
    przeciaganie: Option<bryla::Przeciaganie>,
    /// kursor nad uchwytem bryly (z poprzedniej klatki) - klik nie zmienia wtedy zaznaczenia
    nad_uchwytem: bool,
    /// ruch po puszczeniu uchwytu: podglad zostaje, az przyjdzie przeliczony model (bez mrugniecia stara wersja)
    ruch_zalegly: Option<(String, bryla::Ruch)>,
    /// sprawdzanie zrzutem (`--wykonaj nad=OS`): kursor udawany nad strzalka obrotu
    nad_test: Option<usize>,
    /// ciagniecie kropki przy zaznaczonych krawedziach (zaokraglenie / faza)
    ciag_kraw: Option<krawedz::Ciagniecie>,
    /// plaszczyzna robocza (Spacja na scianie); None = plyta na z=0
    robocza: Option<robocza::Robocza>,
    /// przekroj plaszczyzna (tylko widok) i kursor nad jego strzalka (z poprzedniej klatki)
    przekroj: Option<przekroj::Przekroj>,
    nad_przekroju: bool,
    /// ciagniecie strzalki zaznaczonej sciany (wyciagnij)
    ciag_sciany: Option<sciana::Pchniecie>,
    /// narzedzie rysowania i punkty w toku
    rys: Option<rysowanie::Rysowanie>,
    /// zaznaczony narysowany szkic, jego przesuwanie i pole wymiaru w toku
    szkic_zazn: Vec<String>,
    /// zaznaczone kawalki szkicow miedzy przecieciami (Ctrl+klik) - do przyciecia
    kawalki_zazn: Vec<projekt::przycinanie::Kawalek>,
    szkic_ciag: Option<szkice::Przesuw>,
    /// ciagniety uchwyt zaznaczonego szkicu (kwadracik, strzalka, obrot) i kursor nad nim (z poprzedniej klatki)
    szkic_uch: Option<szkic_uchwyty::Ciag>,
    nad_uch_szkicu: bool,
    /// skopiowane (Ctrl+C) i skrot zmieniany na ekranie Ustawien
    schowek: Option<skroty::Schowek>,
    skrot_zmiana: Option<String>,
    /// pole wymiaru na modelu (Tab/klik): numer wymiaru, tekst, czy dostalo fokus
    wym_pole: Option<(usize, String, bool)>,
    /// zaznaczanie oknem: punkt startu (ekran)
    ramka: Option<Pos2>,
    /// ostatnie narzedzie rysowania (prawy klik bez narzedzia powtarza je, jak w AutoCADzie)
    ostatnie_narz: Option<rysowanie::NarzRys>,
    /// kolor i przezroczystosc bryl (`MODEL.wyglad.json`)
    wyglad: projekt::wyglad::Wyglad,
    /// ostatni wynik przebudowy (do przerysowania po zmianie wygladu)
    ostatni_wynik: Option<Wynik>,
    /// zaokraglanie/fazowanie z krawedziami stycznymi (przelacznik "+ styczne")
    styczne: bool,
    /// sciany plaszczyzny roboczej podswietlone w ostatniej klatce
    podsw_rob: Vec<(String, u32)>,
    szkic_pole: Option<(usize, String, bool)>,
    agent: agent::Wspolny,
    /// modele dostepne na koncie uzytkownika, osobno dla kazdego agenta
    modele_agenta: wybor_agenta::ModeleAgenta,
    /// Ustawienia: (zainstalowany, podlaczony) dla `projekt::agenci::ZNANI`; None = przeczytac
    agenci_stan: Option<Vec<(bool, bool)>>,
    agent_pracowal: bool,
    aspekt: f64,
    tekst_modelu: String,
    linie_bledow: Vec<(usize, String)>,
    linie_uwag: Vec<(usize, String)>,
    /// edytowany krok: (numer, tekst w polu, czy pole dostalo juz fokus)
    hist_edycja: Option<(usize, String, bool)>,
    /// krok wybrany strzalkami / ostatnio edytowany (ramka w kolumnie historii)
    hist_zaznaczony: Option<usize>,
    /// pole wartosci kroku w edycji: (krok, pole, tekst, fokus nadany)
    hist_pole: Option<(usize, usize, String, bool)>,
    /// ostatnio pokazany tekst modelu i jego kroki - do wykrycia nowych/zmienionych krokow
    hist_znane: (String, Vec<String>),
    /// kroki nowe lub zmienione od poprzedniej wersji (podswietlane przez chwile) i chwila zmiany
    hist_nowe: Option<(Vec<usize>, Instant)>,
    proba: Option<Proba>,
    manip: Option<crate::manipulator::Wspolny>,
    ruch_m: Option<crate::manipulator_ruch::Ruch>,
    odpis: String,
    /// zapis/eksport w tle (gorny pasek)
    zadanie_pliku: Option<plik::Zadanie>,
    ikona_programu: Option<egui::TextureHandle>,
    /// wiadomosci do agenta wpisane, gdy jeszcze pracowal - wysylane po jego zakonczeniu
    kolejka: Vec<String>,
    /// zaznaczenie do wiadomosci z kolejki
    kolejka_zazn: Option<(String, String)>,
    zrzut: Option<PathBuf>,
    panele: bool,
    zaznacz_start: Vec<(f64, f64)>,
    miniatura: bool,
    wykonaj_start: Option<(String, f64)>,
    /// plyta robocza ukryta (menu dwuklikiem w jej obrys, `plyta_menu.rs`) i polozenie otwartego menu
    plyta_ukryta: bool,
    menu_plyty: Option<Pos2>,
    /// obrazy i PDF jako podklad (`MODEL.obrazy.json`, `obrazy.rs`)
    obrazy: obrazy::StanObrazow,
    po_ms: u64,
    start: Instant,
    zrzut_zazadany: bool,
    ramki: u32,
    /// `.model.okno` obok modelu: serwer MCP wie, ze okno juz jest (znika przy zamknieciu)
    _znacznik: Option<projekt::miejsca::ZnacznikOkna>,
}

pub(super) fn wl(poz: [f32; 3], k: [u8; 3]) -> Wierz { Wierz { poz, nrm: [0.0; 3], kol: [k[0], k[1], k[2], 255] } }

pub(super) fn scal(pend: &Arc<Mutex<Scena>>, s: Scena) {
    let mut p = pend.lock().unwrap_or_else(|e| e.into_inner());
    if s.model.is_some() { p.model = s.model; }
    if s.podklad.is_some() { p.podklad = s.podklad; }
    if s.plyta.is_some() { p.plyta = s.plyta; }
    p.tekstury.extend(s.tekstury);
    p.usun_tekstury.extend(s.usun_tekstury);
}

impl App {
    pub fn nowy(sciezka: Option<PathBuf>, podklad: Option<PathBuf>, opcje: Opcje, silnik: Silnik) -> App {
        let mut kamera = Kamera::nowa();
        if let Some(w) = &opcje.widok { kamera.widok(w); }
        if let Some(k) = opcje.kat { kamera.yaw = k[0].to_radians(); kamera.pitch = k[1].to_radians(); }
        kamera.persp = false; // uzytkownik: perspektywa niepotrzebna (2026-11-29)
        let plaszcz = match opcje.plaszczyzna.as_deref() { Some("xz") => Plaszcz::XZ, Some("yz") => Plaszcz::YZ, _ => Plaszcz::XY };
        let (ustawienia, blad_ustawien) = projekt::ustawienia::Ustawienia::wczytaj();
        let mut bledy_plikow = pliki_obok::BledyPlikow::default();
        bledy_plikow.zapis(pliki_obok::USTAWIENIA, blad_ustawien.map_or(Ok(()), Err));
        let mut a = App {
            sciezka, mtime: None, ostatnie_sprawdzenie: Instant::now() - Duration::from_secs(10), silnik,
            rx_model: None, ponow_model: false, bledy: vec![], bledy_plikow, info: String::new(), model_obw: None, model_gotowy: false,
            podklad: None, podklad_nazwa: String::new(), rx_podklad: None, podklad_blad: None, plaszcz, teksty: vec![],
            skala_txt: opcje.skala_pdf.map(|s| format!("{s}")).unwrap_or_default(), skala_n: opcje.skala_pdf,
            pending: Arc::new(Mutex::new(Scena::default())), gpu: Arc::new(Mutex::new(None)), blad_gl: Arc::new(Mutex::new(None)),
            kamera, dopasowano: false, kursor: None,
            kamera_start: opcje.kamera, anim: None, obrot_zalegly: (0.0, 0.0),
            siatki: vec![], notatki: Notatki::default(), notatki_mtime: None, szkic: None, zazn: vec![], wskazany: None, kotwica: None, rect_widoku: None, pole: None, start_wybor: 0, nowy_projekt: None, ustawienia, w_ustawieniach: opcje.ustawienia, miniatury: Default::default(), model_gl: None, podsw: (vec![], None), bryla_zazn: None, bryly_dod: vec![], miarka: None, przeciaganie: None, nad_uchwytem: false, ruch_zalegly: None, nad_test: None, ciag_kraw: None, robocza: None, ciag_sciany: None, przekroj: None, nad_przekroju: false, rys: None, szkic_zazn: vec![], kawalki_zazn: vec![], szkic_ciag: None, szkic_uch: None, nad_uch_szkicu: false, schowek: None, skrot_zmiana: None, wym_pole: None, ramka: None, ostatnie_narz: None, wyglad: Default::default(), ostatni_wynik: None, styczne: false, podsw_rob: vec![], szkic_pole: None, agent: Default::default(), agenci_stan: None, modele_agenta: Default::default(), agent_pracowal: false, aspekt: 1.6, tekst_modelu: String::new(), linie_bledow: vec![], linie_uwag: vec![], hist_edycja: None, hist_zaznaczony: None, hist_pole: None, hist_znane: Default::default(), hist_nowe: None, proba: None, manip: None, ruch_m: None, odpis: String::new(), zadanie_pliku: None, ikona_programu: None, kolejka: vec![], kolejka_zazn: None, panele: opcje.panele, zaznacz_start: opcje.zaznacz.clone(), miniatura: opcje.miniatura, wykonaj_start: opcje.wykonaj.clone(), plyta_ukryta: false, menu_plyty: None, obrazy: Default::default(), zrzut: opcje.zrzut, po_ms: opcje.po_ms, start: Instant::now(), zrzut_zazadany: false, ramki: 0, _znacznik: None,
        };
        a.agent().wybor = a.ustawienia.agent.clone();
        if !a.miniatura { scal(&a.pending, Scena { model: None, podklad: None, plyta: Some(Some(crate::plyta::plyta(crate::plyta::ROZMIAR_MM))), ..Default::default() }); }
        a.model_gotowy = a.sciezka.is_none();
        if a.zrzut.is_none() { a._znacznik = a.sciezka.as_deref().map(projekt::miejsca::ZnacznikOkna::zaloz); }
        if let Some(p) = podklad {
            a.podklad_nazwa = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let (tx, rx) = channel();
            let o = OpcjePdf { skala_n: opcje.skala_pdf, ..Default::default() };
            std::thread::spawn(move || { let _ = tx.send(podklad::wczytaj(&p, &o)); });
            a.rx_podklad = Some(rx);
        }
        a.uruchom_model();
        a
    }

    fn uruchom_model(&mut self) {
        let sc = match &self.sciezka { Some(s) => s.clone(), None => return };
        if self.rx_model.is_some() { self.ponow_model = true; return; }
        self.mtime = std::fs::metadata(&sc).and_then(|m| m.modified()).ok();
        self.tekst_modelu = std::fs::read_to_string(&sc).unwrap_or_default();
        self.wyglad = self.bledy_plikow.odczyt(pliki_obok::WYGLAD, projekt::wyglad::Wyglad::odczytaj(&sc));
        let (tx, rx) = channel();
        let silnik = self.silnik.clone();
        std::thread::spawn(move || {
            let w = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| silnik(&sc)))
                .unwrap_or_else(|_| Wynik { bledy: vec!["przebudowa modelu zakonczyla sie awaria (panic)".into()], ..Default::default() });
            let _ = tx.send(w);
        });
        self.rx_model = Some(rx);
    }

    fn przyjmij_model(&mut self, w: Wynik) {
        self.ruch_zalegly = None;
        self.ostatni_wynik = Some(w.clone());
        // numery scian/krawedzi zmieniaja sie po przebudowie - zaznaczenie przestaje byc wazne
        self.zazn.clear();
        self.wskazany = None;
        self.kotwica = None;
        self.linie_bledow = w.linie_bledow.clone();
        self.linie_uwag = w.linie_uwag.clone();
        self.bledy = w.bledy;
        if !w.siatki.is_empty() || self.bledy.is_empty() { self.siatki = w.siatki.clone(); }
        for s in &mut self.siatki { s.ukryta = self.wyglad.ukryta(&s.nazwa); }
        let mut mn = [f64::INFINITY; 3];
        let mut mx = [f64::NEG_INFINITY; 3];
        for s in &w.siatki {
            if let Some((a, b)) = s.obwiednia() { for i in 0..3 { mn[i] = mn[i].min(a[i]); mx[i] = mx[i].max(b[i]); } }
        }
        if !mn[0].is_finite() {
            // pusty model: zachowaj poprzedni widok, jesli byl
            if self.bledy.is_empty() { self.info = "model pusty".into(); }
            if self.model_obw.is_some() && !self.bledy.is_empty() { self.model_gotowy = true; return; }
            self.model_obw = None;
            scal(&self.pending, Scena { model: Some(None), podklad: None, plyta: None, ..Default::default() });
            self.model_gotowy = true;
            return;
        }
        let origin = [(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, (mn[2] + mx[2]) / 2.0];
        let mut tr: Vec<Wierz> = vec![];
        let mut zrodla: Vec<(usize, u32)> = vec![];
        let mut zr_li: Vec<usize> = vec![];
        let mut li: Vec<Wierz> = vec![];
        let mut przezr: Vec<(usize, i32, i32)> = vec![];
        let (mut n_tr, mut n_br) = (0usize, 0usize);
        // bryly przezroczyste na koncu bufora: GL miesza je z narysowanymi wczesniej (`gl.rs`)
        let alfa = |s: &crate::siatka::Siatka| self.wyglad.0.get(&s.nazwa).map(|w| w.alfa).unwrap_or(1.0);
        let mut kolejnosc: Vec<usize> = (0..w.siatki.len()).collect();
        kolejnosc.sort_by(|a, b| (alfa(&w.siatki[*a]) < 1.0).cmp(&(alfa(&w.siatki[*b]) < 1.0)));
        for i in kolejnosc {
            let s = &w.siatki[i];
            if self.wyglad.ukryta(&s.nazwa) { continue; } // ukryta: poza GL (kolory innych bez zmian - indeks palety zostaje)
            let wg = self.wyglad.0.get(&s.nazwa).copied();
            let k = wg.map(|w| w.kolor).or(s.kolor).unwrap_or(PALETA[i % PALETA.len()]);
            let a = (wg.map(|w| w.alfa).unwrap_or(1.0).clamp(0.05, 1.0) * 255.0) as u8;
            if a < 255 && !s.trojkaty.is_empty() { przezr.push((i, tr.len() as i32, 3 * s.trojkaty.len() as i32)); }
            tr.extend(wierzcholki_trojkatow(s, origin, k).into_iter().map(|mut v| { v.kol[3] = a; v }));
            zrodla.extend((0..s.trojkaty.len()).map(|j| (i, s.sciana_trojkata.get(j).copied().unwrap_or(0))));
            n_tr += s.trojkaty.len();
            if !s.szkic { n_br += 1; }
            let kol_li = if s.szkic { [235, 238, 245] } else { [12, 12, 16] };
            // szkic odcisniety na bryle: jego linie to juz krawedzie bryly (dwie linie w tym samym miejscu migocza);
            // zostaje do zaznaczania, podswietlenie rysuje `szkice.rs`
            let odcisniety = s.szkic && self.tekst_modelu.lines().any(|l| l.trim_start().starts_with(&format!("odcisnij {} ", s.nazwa)));
            // szkice rysuje nakladka w `szkice.rs` (na wierzchu - linie w plaszczyznie plyty migotaly)
            let _ = odcisniety;
            for e in s.krawedzie.iter().filter(|_| !s.szkic) {
                zr_li.push(i);
                for p in e {
                    li.push(wl([(p[0] as f64 - origin[0]) as f32, (p[1] as f64 - origin[1]) as f32, (p[2] as f64 - origin[2]) as f32], kol_li));
                }
            }
        }
        self.info = format!("{} {}, {} trójkątów", n_br, if n_br == 1 { "bryła" } else if (2..=4).contains(&(n_br % 10)) && !(12..=14).contains(&(n_br % 100)) { "bryły" } else { "brył" }, n_tr);
        self.model_obw = Some((mn, mx));
        self.model_gl = Some(ModelGl { tr: tr.clone(), li: li.clone(), origin, zr_tr: zrodla, zr_li, przezr: przezr.clone() });
        self.podsw = (vec![], None);
        scal(&self.pending, Scena { model: Some(Some(DaneObiektu { origin, trojkaty: tr, linie: li, zakresy: przezr })), podklad: None, plyta: None, ..Default::default() });
        self.model_gotowy = true;
    }

    fn dopasuj(&mut self, co: &str, aspekt: f64) {
        let m = if co != "podklad" { self.model_obw } else { None };
        let p = if co != "model" { self.obw_podkladu() } else { None };
        let (mn, mx) = match (m, p) {
            (Some(a), Some(b)) => {
                // gdy rysunek lezy daleko od modelu (inne uklady wspolrzednych), przy "wszystko" pokaz sam model
                let rozm = |o: &([f64; 3], [f64; 3])| (0..3).map(|i| o.1[i] - o.0[i]).fold(0.0, f64::max);
                let blisko = (0..2).all(|i| a.1[i] + rozm(&b) >= b.0[i] && b.1[i] + rozm(&b) >= a.0[i]);
                if co == "wszystko" && !blisko && rozm(&b) > 20.0 * rozm(&a) { a } else {
                    ([a.0[0].min(b.0[0]), a.0[1].min(b.0[1]), a.0[2].min(b.0[2])], [a.1[0].max(b.1[0]), a.1[1].max(b.1[1]), a.1[2].max(b.1[2])])
                }
            }
            (Some(a), None) | (None, Some(a)) => a,
            // pusty model: cala plyta robocza
            _ => { let h = crate::plyta::ROZMIAR_MM / 2.0; ([-h, -h, 0.0], [h, h, 0.0]) }
        };
        self.kamera.dopasuj(mn, mx, aspekt);
    }

    fn przerysuj_zrodla(&mut self, ctx: &egui::Context) {
        // model
        if let Some(rx) = &self.rx_model {
            match rx.try_recv() {
                Ok(w) => {
                    self.rx_model = None;
                    self.przyjmij_model(w);
                    if self.ponow_model { self.ponow_model = false; self.uruchom_model(); }
                }
                Err(TryRecvError::Disconnected) => { self.rx_model = None; self.bledy = vec!["przebudowa modelu przerwana".into()]; self.model_gotowy = true; }
                Err(TryRecvError::Empty) => {}
            }
        }
        // podklad
        if let Some(rx) = &self.rx_podklad {
            match rx.try_recv() {
                Ok(r) => {
                    self.rx_podklad = None;
                    match r {
                        Ok(p) => {
                            self.podklad_blad = None;
                            self.podklad = Some(p);
                            self.przebuduj_podklad();
                            self.dopasowano = false;
                        }
                        Err(e) => self.podklad_blad = Some(e),
                    }
                }
                Err(TryRecvError::Disconnected) => { self.rx_podklad = None; self.podklad_blad = Some("wczytanie podkładu przerwane".into()); }
                Err(TryRecvError::Empty) => {}
            }
        }
        // zmiana pliku
        if self.ostatnie_sprawdzenie.elapsed() > Duration::from_millis(250) {
            self.ostatnie_sprawdzenie = Instant::now();
            if let Some(sc) = self.sciezka.clone() {
                let m = std::fs::metadata(&sc).and_then(|m| m.modified()).ok();
                if m != self.mtime {
                    if m.is_none() { self.mtime = None; if self.bledy.is_empty() { self.bledy = vec![format!("brak pliku {}", sc.display())]; } }
                    else { self.uruchom_model(); }
                }
                let n = std::fs::metadata(projekt::notatki::sciezka(&sc)).and_then(|m| m.modified()).ok();
                if n != self.notatki_mtime {
                    self.notatki_mtime = n;
                    // uszkodzony plik notatek: komunikat zamiast cichej pustej listy (#16)
                    self.notatki = self.bledy_plikow.odczyt(pliki_obok::NOTATKI, Notatki::odczytaj(&sc));
                }
                self.sprawdz_obrazy(&sc);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

impl eframe::App for App {
    /// Tylko zrzuty testowe: WEDMCAD_KURSOR="x,y" ustawia wirtualny kursor w oknie (np. do sprawdzenia dymkow ikon)
    /// bez ruszania myszy uzytkownika.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, ri: &mut egui::RawInput) {
        if self.zrzut.is_none() { return; }
        let Some((x, y)) = std::env::var("WEDMCAD_KURSOR").ok().and_then(|t| { let (a, b) = t.split_once(',')?; Some((a.trim().parse().ok()?, b.trim().parse().ok()?)) }) else { return };
        ri.events.push(egui::Event::PointerMoved(Pos2::new(x, y)));
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ramki += 1;
        self.przerysuj_zrodla(ctx);
        // manipulator dziala na kazdym ekranie (w ustawieniach widac wcisniete przyciski)
        if self.zrzut.is_none() && self.manip.is_none() { self.manip = Some(crate::manipulator::uruchom(ctx.clone())); }
        // wlasny pasek tytulu (systemowy wylaczony) - na kazdym ekranie
        let mut dopasuj_co: Option<&'static str> = None;
        if self.zrzut.is_none() || self.panele { self.belka(ctx, &mut dopasuj_co); }
        if self.sciezka.is_none() && self.podklad.is_none() && self.rx_podklad.is_none() {
            if self.w_ustawieniach { self.ekran_ustawien(ctx); } else { self.ekran_startowy(ctx); }
            self.zrzut_do_pliku(ctx);
            return;
        }

        // ---- pasek stanu: tylko komunikaty o bledach
        let blad_gl = self.blad_gl.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if self.podklad_blad.is_some() || self.rx_podklad.is_some() || !self.bledy.is_empty() || self.pokaz_bledy_plikow() || blad_gl.is_some() {
            egui::TopBottomPanel::bottom("stan").show(ctx, |ui| {
                if let Some(e) = &self.podklad_blad { ui.colored_label(Color32::from_rgb(255, 120, 100), format!("Podkład: {e}")); }
                if self.rx_podklad.is_some() { ui.label("Wczytuję podkład..."); }
                for b in self.bledy.iter().take(6) { ui.colored_label(Color32::from_rgb(255, 120, 100), b); }
                if self.bledy.len() > 6 { ui.colored_label(Color32::from_rgb(255, 120, 100), format!("... i jeszcze {}", self.bledy.len() - 6)); }
                if self.pokaz_bledy_plikow() { self.bledy_plikow.pokaz(ui); }
                if let Some(e) = blad_gl { ui.colored_label(Color32::from_rgb(255, 120, 100), format!("Grafika: {e}")); }
            });
        }

        // wynik probnej przebudowy (kolumna historii, narzedzia, uchwyty bryly) - niezaleznie od widocznosci paneli
        self.sprawdz_probe();
        if self.proba.as_ref().map(|p| p.rx.is_some()).unwrap_or(false) { ctx.request_repaint_after(Duration::from_millis(50)); }

        // ---- panele (kolejnosc = uklad: lewe panele od krawedzi okna)
        let dop_po_skali = self.panel_podkladu(ctx);
        if (self.zrzut.is_none() || self.panele) && self.sciezka.as_ref().map(|p| p.extension().map(|e| e == "bryla").unwrap_or(false)).unwrap_or(false) {
            self.panel_historii(ctx);
        }
        // kolumna notatek i rozmowy z agentem: zawsze otwarta, stala szerokosc (prosba 2026-11-29)
        if self.zrzut.is_none() || self.panele { self.panel_notatek(ctx); self.pasek_rysowania(ctx); }
        if self.zrzut.is_none() { self.okienko_szkicu(ctx); }
        if self.zrzut.is_none() || self.panele { self.pasek_narzedzi(ctx); }
        self.po_agencie(ctx);

        self.obsluz_skroty(ctx);
        // ---- widok 3D
        self.widok_3d(ctx, dopasuj_co, dop_po_skali);

        // ---- zrzut
        self.zrzut_do_pliku(ctx);
    }
}

impl App {
    /// Stan agenta (blokada odporna na awarie watku agenta - okno nie pada razem z nim).
    pub(super) fn agent(&self) -> std::sync::MutexGuard<'_, projekt::agent::Przebieg> {
        self.agent.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Agent pracuje albo trwa proba/naprawa zmiany - narzedzia zmieniajace model sa wtedy nieczynne.
    pub(super) fn przetwarza(&self) -> bool {
        self.agent().pracuje || self.proba.as_ref().map(|p| p.rx.is_some() || p.naprawa).unwrap_or(false)
    }

    /// Plynny obrot do widoku (yaw, pitch) z dopasowaniem do calego modelu.
    fn animuj_do(&mut self, yaw: f64, pitch: f64, aspekt: f64) { self.animuj_do_obw(yaw, pitch, None, aspekt) }

    /// Jak `animuj_do`, ale z dopasowaniem do podanej obwiedni (None = caly model).
    fn animuj_do_obw(&mut self, yaw: f64, pitch: f64, obw: Option<([f64; 3], [f64; 3])>, aspekt: f64) {
        self.obrot_zalegly = (0.0, 0.0);
        let stara = self.kamera.clone();
        let mut dy = (yaw - stara.yaw) % std::f64::consts::TAU;
        if dy > std::f64::consts::PI { dy -= std::f64::consts::TAU; }
        if dy < -std::f64::consts::PI { dy += std::f64::consts::TAU; }
        let pitch = pitch.clamp(-89.99f64.to_radians(), 89.99f64.to_radians());
        self.kamera.yaw = stara.yaw + dy;
        self.kamera.pitch = pitch;
        match obw { Some((mn, mx)) => self.kamera.dopasuj(mn, mx, aspekt), None => self.dopasuj("wszystko", aspekt) }
        let k = &self.kamera;
        let b = [k.yaw, k.pitch, k.cel[0], k.cel[1], k.cel[2], k.odl];
        let a = [stara.yaw, stara.pitch.clamp(-89.99f64.to_radians(), 89.99f64.to_radians()), stara.cel[0], stara.cel[1], stara.cel[2], stara.odl];
        self.kamera = stara;
        self.anim = Some((a, b, Instant::now()));
    }

    fn zrzut_do_pliku(&mut self, ctx: &egui::Context) {
        let sciezka = match &self.zrzut { Some(s) => s.clone(), None => return };
        let gotowe = self.model_gotowy && self.rx_podklad.is_none() && self.rx_model.is_none() && self.proba.as_ref().map(|p| p.rx.is_none()).unwrap_or(true) && self.wykonaj_start.is_none() && !self.obrazy.wczytuje() && self.ramki > 4 && self.start.elapsed() >= Duration::from_millis(self.po_ms);
        if gotowe && !self.zrzut_zazadany { self.zrzut_zazadany = true; ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot); }
        let obrazy: Vec<Arc<egui::ColorImage>> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }).collect());
        if let Some(img) = obrazy.first() {
            let (w, h) = (img.size[0] as u32, img.size[1] as u32);
            let mut bufor = Vec::with_capacity((w * h * 4) as usize);
            for p in &img.pixels { bufor.extend_from_slice(&[p.r(), p.g(), p.b(), p.a()]); }
            match image::RgbaImage::from_raw(w, h, bufor) {
                Some(im) => match im.save(&sciezka) { Ok(_) => eprintln!("zrzut: {}", sciezka.display()), Err(e) => eprintln!("zrzut nie zapisany: {e}") },
                None => eprintln!("zrzut: zly rozmiar obrazu"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.start.elapsed() > Duration::from_secs(40) {
            eprintln!("zrzut: przekroczono czas");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}


