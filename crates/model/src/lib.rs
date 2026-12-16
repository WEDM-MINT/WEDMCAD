//! BRYLY - model parametryczny: format tekstowy `.bryla`, historia cech, przebudowa z kontrola poprawnosci.
//!
//! Glowne API:
//! - [`Model::z_tekstu`] / [`Model::z_pliku`] - wczytanie modelu,
//! - [`przebuduj`] - przebudowa (cechy po kolei; kontrola BRepCheck po kazdej),
//! - [`Model::parametry`], [`Model::ustaw_parametr`] - parametry,
//! - [`Wynik`] - bryly (z siatka dla okna podgladu), raport cech, bledy.

pub mod foremka;
pub mod linie;
pub mod przebudowa;
pub mod skladnia;
pub mod straznik;
pub mod tylko;
pub mod wektor;
pub mod wybor;
pub mod wyr;

pub use occt;

/// Siatka do druku (eksport STL): największe odejście od prawdziwej powierzchni w mm
/// i największy kąt między sąsiednimi ściankami siatki w radianach (0,05 rad ~ 3°, łuk 90° = ok. 32 ścianki).
pub const DRUK_DOKLADNOSC: f64 = 0.01;
pub const DRUK_KAT: f64 = 0.05;
pub use przebudowa::{Bryla, BladPrzebudowy, OpisElementu, Opcje, ParametrWart, RaportCechy, Wynik};
pub use skladnia::BladSkladni;

use przebudowa::Silnik;
use skladnia::Instr;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

static BLOKADA: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
pub struct Model {
    pub zrodlo: String,
    pub instr: Vec<Instr>,
    pub bledy_skladni: Vec<BladSkladni>,
}

impl Model {
    pub fn z_tekstu(src: &str) -> Model {
        let (instr, bledy_skladni) = skladnia::parsuj(src);
        Model { zrodlo: src.to_string(), instr, bledy_skladni }
    }
    pub fn z_pliku(sciezka: &Path) -> Result<Model, String> {
        let s = std::fs::read(sciezka).map_err(|e| format!("nie można czytać pliku '{}': {}", sciezka.display(), e))?;
        let s = String::from_utf8(s).map_err(|_| format!("plik '{}' nie jest w UTF-8", sciezka.display()))?;
        Ok(Model::z_tekstu(&s))
    }

    /// Wartosci parametrow (bez geometrii). Bledy: nieznany parametr, dzielenie przez zero itd.
    pub fn parametry(&self, nadpisania: &[(String, f64)]) -> Result<Vec<ParametrWart>, BladPrzebudowy> {
        let opc = Opcje { nadpisania: nadpisania.to_vec(), ..Opcje::default() };
        let mut s = Silnik::nowy(&opc, 0);
        let tylko: Vec<Instr> = self.instr.iter().filter(|i| matches!(i, Instr::Param { .. })).cloned().collect();
        s.wykonaj(&tylko, &mut vec![])?;
        Ok(s.parametry)
    }

    /// Zmienia wyrazenie parametru w tekscie zrodlowym (zachowuje komentarz i reszte pliku).
    /// `wyrazenie` np. "30 m" albo "L/2".
    pub fn ustaw_parametr(&mut self, nazwa: &str, wyrazenie: &str) -> Result<(), String> {
        wyr::wyr_z_napisu(wyrazenie).map_err(|e| format!("niepoprawne wyrażenie '{}': {}", wyrazenie, e))?;
        let linia = self
            .instr
            .iter()
            .find_map(|i| match i {
                Instr::Param { linia, nazwa: n, .. } if n == nazwa => Some(*linia),
                _ => None,
            })
            .ok_or_else(|| {
                let lista: Vec<String> = self.instr.iter().filter_map(|i| if let Instr::Param { nazwa, .. } = i { Some(nazwa.clone()) } else { None }).collect();
                format!("nie ma parametru '{}'. Parametry modelu: {}", nazwa, lista.join(", "))
            })?;
        let mut linie: Vec<String> = self.zrodlo.lines().map(|s| s.to_string()).collect();
        let l = &mut linie[linia - 1];
        let (kod, kom) = match l.find('#') {
            Some(i) => (l[..i].to_string(), l[i..].to_string()),
            None => (l.clone(), String::new()),
        };
        let eq = kod.find('=').ok_or("wewnętrzny błąd: brak znaku = w linii parametru")?;
        let nowa = format!("{}= {}{}", &kod[..eq], wyrazenie, if kom.is_empty() { String::new() } else { format!("   {}", kom) });
        *l = nowa;
        let mut tekst = linie.join("\n");
        if self.zrodlo.ends_with('\n') {
            tekst.push('\n');
        }
        *self = Model::z_tekstu(&tekst);
        Ok(())
    }
}

/// Przebudowuje model. Zatrzymuje sie na pierwszej cesze z bledem; bryly sprzed bledu pozostaja w wyniku.
pub fn przebuduj(m: &Model, opc: &Opcje) -> Wynik {
    let _g = BLOKADA.lock().unwrap_or_else(|e| e.into_inner());
    let t0 = Instant::now();
    let mut s = Silnik::nowy(opc, 0);
    let limit = m.bledy_skladni.iter().map(|b| b.linia).min().unwrap_or(usize::MAX);
    let n = m.instr.iter().take_while(|i| i.linia() < limit).count();
    let mut cechy = vec![];
    let mut bledy: Vec<BladPrzebudowy> = m.bledy_skladni.iter().map(|b| BladPrzebudowy { linia: b.linia, cecha: None, komunikat: format!("składnia: {}", b.tekst) }).collect();
    if let Err(e) = s.wykonaj(&m.instr[..n], &mut cechy) {
        bledy.push(e);
    }
    bledy.sort_by_key(|b| b.linia);
    let mut bryly = vec![];
    let mut ksztalty = vec![];
    match s.koncowe() {
        Ok(v) => {
            for (nazwa, k) in v {
                let mut b = Bryla { nazwa: nazwa.clone(), ..Default::default() };
                match k.kontrola() {
                    Ok(c) => {
                        b.objetosc = c.objetosc;
                        b.pole = c.pole;
                        b.srodek_masy = c.srodek_masy;
                        b.obwiednia_min = c.obwiednia_min;
                        b.obwiednia_max = c.obwiednia_max;
                        b.liczba_scian = c.liczba_scian;
                        b.liczba_bryl = c.liczba_bryl;
                    }
                    Err(e) => bledy.push(BladPrzebudowy { linia: 0, cecha: Some(nazwa.clone()), komunikat: e }),
                }
                if let Some((lin, kat)) = opc.siatka {
                    match k.siatka(lin, kat) {
                        Ok(si) => {
                            b.wierzcholki = si.wierzcholki;
                            b.normalne = si.normalne;
                            b.trojkaty = si.trojkaty;
                            b.krawedzie_punkty = si.punkty_krawedzi;
                            b.krawedzie_poczatki = si.poczatki_krawedzi;
                            b.trojkaty_sciany = si.sciany_trojkatow;
                            b.krawedzie_numery = si.numery_krawedzi;
                            let typ = |t: String| t.to_lowercase();
                            b.sciany = k.sciany().unwrap_or_default().iter().map(|f| OpisElementu {
                                typ: typ(format!("{:?}", f.typ)), srodek: f.srodek, kierunek: f.normalna, promien: f.promien, miara: f.pole, min: f.min, max: f.max,
                            }).collect();
                            b.krawedzie = k.krawedzie().unwrap_or_default().iter().map(|e| OpisElementu {
                                typ: typ(format!("{:?}", e.typ)), srodek: e.srodek, kierunek: e.kierunek, promien: e.promien, miara: e.dlugosc, min: e.min, max: e.max,
                            }).collect();
                        }
                        Err(e) => bledy.push(BladPrzebudowy { linia: 0, cecha: Some(nazwa.clone()), komunikat: format!("siatka: {}", e) }),
                    }
                }
                bryly.push(b);
                ksztalty.push((nazwa, k));
            }
        }
        Err(e) => bledy.push(BladPrzebudowy { linia: 0, cecha: None, komunikat: e }),
    }
    Wynik { bryly, cechy, bledy, parametry: s.parametry.clone(), czas_ms: t0.elapsed().as_secs_f64() * 1000.0, ksztalty, szkice: s.linie_szkicow(), uwagi: s.uwagi.clone() }
}

/// Skrot: przebudowa z tekstu (do testow).
pub fn przebuduj_tekst(src: &str, opc: &Opcje) -> Wynik {
    przebuduj(&Model::z_tekstu(src), opc)
}
