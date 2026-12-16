//! Przebudowa modelu: wykonanie cech po kolei z kontrola poprawnosci po kazdej.
//!
//! Podzial: `wynik` (typy wyniku, JSON), `szkic` (szkice i ramki), `cechy_*` (wykonanie cech wg rodzaju), `wstaw` (pliki).

mod cechy_boole;
mod cechy_krawedzie;
mod cechy_przeksztalcenia;
mod cechy_szkice;
mod szkic;
mod wstaw;
mod wynik;

pub use wynik::{BladPrzebudowy, Bryla, OpisElementu, Opcje, ParametrWart, RaportCechy, Wynik};

use crate::skladnia::*;
use crate::wyr::*;
use occt::{Kontrola, Ksztalt};
use std::collections::HashMap;
use std::time::Instant;
use szkic::Szkic;

struct Wpis {
    nazwa: String,
    k: Ksztalt,
    wiele: bool,
}

pub struct Silnik<'a> {
    opc: &'a Opcje,
    env: Srodowisko,
    nadpis: HashMap<String, f64>,
    uzyte_nadpis: Vec<String>,
    pub parametry: Vec<ParametrWart>,
    szkice: HashMap<String, Szkic>,
    /// uwaga do biezacej cechy (wykonana inaczej niz w kroku, np. mniejszym promieniem) i zebrane uwagi (linia, tekst)
    uwaga: Option<String>,
    pub uwagi: Vec<(usize, String)>,
    /// szkice uzyte przez cechy (pozostale okno pokazuje jako linie)
    uzyte_szkice: std::cell::RefCell<std::collections::HashSet<String>>,
    sciezki: HashMap<String, Ksztalt>,
    bryly: Vec<Wpis>,
    zajete: HashMap<String, usize>,
    zuzyte: HashMap<String, String>,
    cechy_id: HashMap<String, i32>,
    nast_id: i32,
    biezacy_id: i32,
    wynik_lista: Option<Vec<String>>,
    glebokosc: usize,
    ost_kontrola: Option<Kontrola>,
    ost_bryla: Option<String>,
}

fn opis_rodzaju(r: &Rodzaj) -> &'static str {
    match r {
        Rodzaj::Szkic { .. } => "szkic",
        Rodzaj::Sciezka { .. } => "sciezka",
        Rodzaj::Wyciagnij { .. } => "wyciagnij",
        Rodzaj::WyciagnijSciane { .. } => "wyciagnij ścianę",
        Rodzaj::Obrot { .. } => "obroc",
        Rodzaj::Przeciagnij { .. } => "przeciagnij",
        Rodzaj::Przejscie { .. } => "przejscie",
        Rodzaj::Wytnij { .. } => "wytnij",
        Rodzaj::Logika { op: Op::Suma, .. } => "suma",
        Rodzaj::Logika { op: Op::Roznica, .. } => "roznica",
        Rodzaj::Logika { op: Op::Wspolna, .. } => "wspolna",
        Rodzaj::Zaokr { faz: false, .. } => "zaokraglij",
        Rodzaj::Zaokr { faz: true, .. } => "fazuj",
        Rodzaj::Skorupa { .. } => "skorupa",
        Rodzaj::SzykLin { .. } => "szyk liniowy",
        Rodzaj::SzykKol { .. } => "szyk kołowy",
        Rodzaj::Lustro { .. } => "lustro",
        Rodzaj::Przesun { .. } => "przesun",
        Rodzaj::Kopia { .. } => "kopia",
        Rodzaj::Ujednolic { .. } => "ujednolic",
        Rodzaj::Odcisnij { .. } => "odcisnij",
        Rodzaj::Wstaw { .. } => "wstaw",
        Rodzaj::Wynik(_) => "wynik",
    }
}

impl<'a> Silnik<'a> {
    pub fn nowy(opc: &'a Opcje, glebokosc: usize) -> Self {
        Silnik {
            opc,
            env: Srodowisko::new(),
            nadpis: opc.nadpisania.iter().cloned().collect(),
            uzyte_nadpis: vec![],
            parametry: vec![],
            szkice: HashMap::new(),
            uwaga: None,
            uwagi: vec![],
            uzyte_szkice: Default::default(),
            sciezki: HashMap::new(),
            bryly: vec![],
            zajete: HashMap::new(),
            zuzyte: HashMap::new(),
            cechy_id: HashMap::new(),
            nast_id: 0,
            biezacy_id: 0,
            wynik_lista: None,
            glebokosc,
            ost_kontrola: None,
            ost_bryla: None,
        }
    }

    // ---------- pomocnicze (uzywane tez przez wybor.rs) ----------
    pub(crate) fn liczba(&self, w: &Wyr) -> Result<f64, String> {
        oblicz(w, &self.env)
    }
    pub(crate) fn pkt3(&self, p: &Pt) -> Result<[f64; 3], String> {
        if p.len() != 3 {
            return Err("oczekiwano punktu o 3 współrzędnych".into());
        }
        Ok([self.liczba(&p[0])?, self.liczba(&p[1])?, self.liczba(&p[2])?])
    }
    fn pkt2(&self, p: &Pt) -> Result<[f64; 2], String> {
        if p.len() != 2 {
            return Err("oczekiwano punktu o 2 współrzędnych".into());
        }
        Ok([self.liczba(&p[0])?, self.liczba(&p[1])?])
    }
    fn dodatnia(&self, w: &Wyr, co: &str) -> Result<f64, String> {
        let v = self.liczba(w)?;
        if !(v > 0.0) {
            return Err(format!("{} - wartość musi być większa od zera (jest {})", co, v));
        }
        Ok(v)
    }
    pub(crate) fn id_cechy(&self, n: &str) -> Result<i32, String> {
        self.cechy_id.get(n).copied().ok_or_else(|| format!("nieznana cecha '{}' w regule 'z cechy' (cecha musi być zdefiniowana wcześniej)", n))
    }
    pub(crate) fn bryla(&self, n: &str) -> Result<&Ksztalt, String> {
        if let Some(w) = self.bryly.iter().find(|w| w.nazwa == n) {
            return Ok(&w.k);
        }
        if let Some(kto) = self.zuzyte.get(n) {
            return Err(format!("bryła '{}' została zużyta przez cechy '{}' (użyj słowa 'zachowaj' albo nazwy wyniku)", n, kto));
        }
        Err(format!("nie ma bryły o nazwie '{}'", n))
    }
    fn bryla_wiele(&self, n: &str) -> bool {
        self.bryly.iter().find(|w| w.nazwa == n).map(|w| w.wiele).unwrap_or(false)
    }
    fn rezerwuj(&mut self, n: &str, linia: usize) -> Result<(), String> {
        if let Some(l) = self.zajete.get(n) {
            return Err(format!("nazwa '{}' jest już użyta (linia {})", n, l));
        }
        self.zajete.insert(n.to_string(), linia);
        Ok(())
    }
    fn dodaj_bryle(&mut self, n: &str, k: Ksztalt, wiele: bool) {
        self.bryly.push(Wpis { nazwa: n.to_string(), k, wiele });
        self.ost_bryla = Some(n.to_string());
    }
    fn podmien(&mut self, n: &str, k: Ksztalt, wiele: bool) {
        if let Some(w) = self.bryly.iter_mut().find(|w| w.nazwa == n) {
            w.k = k;
            w.wiele = wiele;
        }
        self.ost_bryla = Some(n.to_string());
    }
    fn zuzyj(&mut self, n: &str, przez: &str) {
        self.bryly.retain(|w| w.nazwa != n);
        self.zuzyte.insert(n.to_string(), przez.to_string());
    }

    /// kontrola po cesze: poprawnosc, zamkniecie, niepustosc, liczba bryl
    fn sprawdz(&mut self, k: &Ksztalt, wiele: bool) -> Result<Kontrola, String> {
        let c = k.kontrola()?;
        if c.liczba_bryl == 0 {
            return Err("wynik jest pusty (żadnej bryły) - narzędzie pokrywa cała bryłę albo część wspólna jest pusta".into());
        }
        if !c.poprawny {
            return Err("wynik cechy jest uszkodzoną bryłą (kontrola BRepCheck nie przeszła) - najczęściej zbyt duży promień zaokrąglenia/skorupy albo kształt samoprzecinający się; wynik odrzucony".into());
        }
        if !c.powloki_zamkniete {
            return Err("wynik nie jest zamkniętą bryłą (otwarta powłoka) - wynik odrzucony".into());
        }
        if !(c.objetosc > 0.0) {
            return Err(format!("wynik ma niedodatnią objętość ({}) - wynik odrzucony", c.objetosc));
        }
        if c.liczba_bryl > 1 && !wiele {
            return Err(format!("wynik składa się z {} rozłącznych brył (styk tylko krawędzią lub punktem, albo cięcie rozdzieliło bryłę); jeśli to zamierzone, dodaj słowo 'rozłączne' w tej cesze", c.liczba_bryl));
        }
        self.ost_kontrola = Some(c.clone());
        Ok(c)
    }

    // ---------- glowna petla ----------
    pub fn wykonaj(&mut self, instr: &[Instr], rap: &mut Vec<RaportCechy>) -> Result<(), BladPrzebudowy> {
        for i in instr {
            match i {
                Instr::Param { linia, nazwa, wyr, tekst } => {
                    let w = if let Some(v) = self.nadpis.get(nazwa).copied() {
                        self.uzyte_nadpis.push(nazwa.clone());
                        v
                    } else {
                        oblicz(wyr, &self.env).map_err(|e| BladPrzebudowy { linia: *linia, cecha: Some(nazwa.clone()), komunikat: format!("parametr: {}", e) })?
                    };
                    self.env.insert(nazwa.clone(), w);
                    self.parametry.push(ParametrWart { nazwa: nazwa.clone(), wyrazenie: tekst.clone(), wartosc: w, linia: *linia });
                }
                Instr::Cecha(c) => {
                    let start = Instant::now();
                    self.nast_id += 1;
                    self.biezacy_id = self.nast_id;
                    let nazwa = c.nazwa.clone().unwrap_or_else(|| format!("{}#{}", opis_rodzaju(&c.rodzaj), self.nast_id));
                    self.ost_kontrola = None;
                    self.ost_bryla = None;
                    occt::ustaw_limit(self.opc.limit_s);
                    crate::straznik::start(&nazwa, c.linia);
                    let wyn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.cecha(c, &nazwa)));
                    crate::straznik::koniec();
                    occt::ustaw_limit(0.0);
                    let wyn = match wyn {
                        Ok(r) => r,
                        Err(_) => Err("wewnętrzny błąd programu (panika) podczas tej cechy".to_string()),
                    };
                    let ms = start.elapsed().as_secs_f64() * 1000.0;
                    let mut r = RaportCechy {
                        linia: c.linia,
                        nazwa: nazwa.clone(),
                        rodzaj: opis_rodzaju(&c.rodzaj).to_string(),
                        ok: wyn.is_ok(),
                        komunikat: None,
                        czas_ms: ms,
                        bryla: None,
                        objetosc: None,
                        pole: None,
                        srodek_masy: None,
                        obwiednia_min: None,
                        obwiednia_max: None,
                        liczba_scian: None,
                        liczba_bryl: None,
                    };
                    match wyn {
                        Ok(()) => {
                            if let Some(k) = &self.ost_kontrola {
                                r.bryla = self.ost_bryla.clone();
                                r.objetosc = Some(k.objetosc);
                                r.pole = Some(k.pole);
                                r.srodek_masy = Some(k.srodek_masy);
                                r.obwiednia_min = Some(k.obwiednia_min);
                                r.obwiednia_max = Some(k.obwiednia_max);
                                r.liczba_scian = Some(k.liczba_scian);
                                r.liczba_bryl = Some(k.liczba_bryl);
                            }
                            if let Some(u) = self.uwaga.take() { r.komunikat = Some(format!("uwaga: {u}")); self.uwagi.push((c.linia, u)); }
                            rap.push(r);
                        }
                        Err(m) => {
                            r.komunikat = Some(m.clone());
                            rap.push(r);
                            return Err(BladPrzebudowy { linia: c.linia, cecha: Some(nazwa), komunikat: m });
                        }
                    }
                }
            }
        }
        for n in self.nadpis.keys() {
            if !self.uzyte_nadpis.contains(n) {
                return Err(BladPrzebudowy { linia: 0, cecha: None, komunikat: format!("nie ma parametru '{}' do nadpisania", n) });
            }
        }
        Ok(())
    }

    fn nazwa_wyniku(&self, nazwa: &str) -> String {
        nazwa.to_string()
    }

    fn cecha(&mut self, c: &Cecha, nazwa: &str) -> Result<(), String> {
        let fid = self.biezacy_id;
        self.cechy_id.insert(nazwa.to_string(), fid);
        let nazwa = self.nazwa_wyniku(nazwa);
        let nazwa = nazwa.as_str();
        match &c.rodzaj {
            Rodzaj::Szkic { .. } | Rodzaj::Sciezka { .. } | Rodzaj::Wyciagnij { .. } | Rodzaj::Obrot { .. } | Rodzaj::Przeciagnij { .. } | Rodzaj::Przejscie { .. } | Rodzaj::Odcisnij { .. } => self.cecha_szkice(c, nazwa, fid),
            Rodzaj::Wytnij { .. } | Rodzaj::Logika { .. } | Rodzaj::WyciagnijSciane { .. } => self.cecha_boole(c, nazwa, fid),
            Rodzaj::Zaokr { .. } | Rodzaj::Skorupa { .. } | Rodzaj::Ujednolic { .. } => self.cecha_krawedzie(c, nazwa, fid),
            Rodzaj::SzykLin { .. } | Rodzaj::SzykKol { .. } | Rodzaj::Lustro { .. } | Rodzaj::Kopia { .. } | Rodzaj::Przesun { .. } => self.cecha_przeksztalcenia(c, nazwa, fid),
            Rodzaj::Wstaw { .. } => self.cecha_wstaw(c, nazwa, fid),
            Rodzaj::Wynik(v) => {
                for n in v {
                    self.bryla(n)?;
                }
                self.wynik_lista = Some(v.clone());
                Ok(())
            }
        }
    }

    /// bryly koncowe (wedlug `wynik` albo wszystkie)
    pub fn koncowe(&self) -> Result<Vec<(String, Ksztalt)>, String> {
        let mut v = vec![];
        match &self.wynik_lista {
            Some(l) => {
                for n in l {
                    v.push((n.clone(), self.bryla(n)?.clone()));
                }
            }
            None => {
                for w in &self.bryly {
                    v.push((w.nazwa.clone(), w.k.clone()));
                }
            }
        }
        Ok(v)
    }
}
