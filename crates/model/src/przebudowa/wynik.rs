//! Wynik przebudowy: opcje, bryly, raport cech, bledy, parametry; zapis do JSON.

use occt::Ksztalt;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Opcje {
    /// limit czasu jednej cechy, sekundy (0 = bez limitu)
    pub limit_s: f64,
    /// jesli Some((dokladnosc_mm, kat_rad)) - w `Wynik.bryly` beda trojkaty i krawedzie
    pub siatka: Option<(f64, f64)>,
    /// katalog bazowy dla sciezek w `wstaw`
    pub katalog: PathBuf,
    /// nadpisanie parametrow (nazwa, wartosc w jednostkach wewnetrznych: mm / stopnie)
    pub nadpisania: Vec<(String, f64)>,
}
impl Default for Opcje {
    fn default() -> Self {
        Opcje { limit_s: 30.0, siatka: None, katalog: PathBuf::from("."), nadpisania: vec![] }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RaportCechy {
    pub linia: usize,
    pub nazwa: String,
    pub rodzaj: String,
    pub ok: bool,
    pub komunikat: Option<String>,
    pub czas_ms: f64,
    pub bryla: Option<String>,
    pub objetosc: Option<f64>,
    pub pole: Option<f64>,
    pub srodek_masy: Option<[f64; 3]>,
    pub obwiednia_min: Option<[f64; 3]>,
    pub obwiednia_max: Option<[f64; 3]>,
    pub liczba_scian: Option<usize>,
    pub liczba_bryl: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BladPrzebudowy {
    pub linia: usize,
    pub cecha: Option<String>,
    pub komunikat: String,
}
impl std::fmt::Display for BladPrzebudowy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.cecha {
            Some(c) => write!(f, "linia {} (cecha '{}'): {}", self.linia, c, self.komunikat),
            None => write!(f, "linia {}: {}", self.linia, self.komunikat),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ParametrWart {
    pub nazwa: String,
    pub wyrazenie: String,
    pub wartosc: f64,
    pub linia: usize,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Bryla {
    pub nazwa: String,
    pub objetosc: f64,
    pub pole: f64,
    pub srodek_masy: [f64; 3],
    pub obwiednia_min: [f64; 3],
    pub obwiednia_max: [f64; 3],
    pub liczba_scian: usize,
    pub liczba_bryl: usize,
    /// wierzcholki (x,y,z) plasko; tylko gdy zazadano siatki
    pub wierzcholki: Vec<f32>,
    pub normalne: Vec<f32>,
    /// trojkaty: trojki indeksow do `wierzcholki`/3
    pub trojkaty: Vec<u32>,
    /// polilinie krawedzi (plasko x,y,z); `krawedzie_poczatki` = indeksy punktow (n+1 wpisow)
    pub krawedzie_punkty: Vec<f32>,
    pub krawedzie_poczatki: Vec<u32>,
    /// numer sciany (od 1, jak w `sciany`) kazdego trojkata - do wskazywania myszą
    pub trojkaty_sciany: Vec<u32>,
    /// numer krawedzi (od 1, jak w `krawedzie`) kazdej polilinii
    pub krawedzie_numery: Vec<u32>,
    /// opisy scian i krawedzi (indeks = numer - 1); tylko gdy zazadano siatki
    pub sciany: Vec<OpisElementu>,
    pub krawedzie: Vec<OpisElementu>,
}

/// Opis sciany albo krawedzi dla okna i agenta (do notatek i do ukladania regul wyboru).
#[derive(Clone, Debug, Serialize, Default, PartialEq)]
pub struct OpisElementu {
    /// sciana: plaszczyzna, walec, stozek, kula, inna; krawedz: linia, okrag, luk, inna
    pub typ: String,
    pub srodek: [f64; 3],
    /// sciana plaska: normalna na zewnatrz; walec: os; krawedz prosta: kierunek; okrag: os
    pub kierunek: [f64; 3],
    pub promien: f64,
    /// sciana: pole [mm2]; krawedz: dlugosc [mm]
    pub miara: f64,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

pub struct Wynik {
    pub bryly: Vec<Bryla>,
    pub cechy: Vec<RaportCechy>,
    pub bledy: Vec<BladPrzebudowy>,
    pub parametry: Vec<ParametrWart>,
    pub czas_ms: f64,
    pub ksztalty: Vec<(String, Ksztalt)>,
    /// uwagi do krokow wykonanych inaczej niz zapisano (linia, tekst) - model jest poprawny
    pub uwagi: Vec<(usize, String)>,
    /// szkice nieuzyte przez zadna ceche: (nazwa, lamane 3D, punkty charakterystyczne `linie::KONIEC`...) - do okna
    pub szkice: Vec<(String, Vec<Vec<[f64; 3]>>, Vec<([f64; 3], u8)>)>,
}

impl Wynik {
    pub fn ok(&self) -> bool {
        self.bledy.is_empty()
    }
    /// Wszystkie bryly wynikowe jako jeden ksztalt (do eksportu).
    pub fn zloz(&self) -> Result<Ksztalt, String> {
        if self.ksztalty.is_empty() {
            return Err("model nie zawiera żadnej bryły do wyeksportowania".into());
        }
        let v: Vec<&Ksztalt> = self.ksztalty.iter().map(|x| &x.1).collect();
        Ksztalt::zloz(&v, 0)
    }
    pub fn zapisz_step(&self, sciezka: &str) -> Result<(), String> {
        self.zloz()?.zapisz_step(sciezka)
    }
    pub fn zapisz_stl(&self, sciezka: &str, dokladnosc: f64) -> Result<(), String> {
        self.zloz()?.zapisz_stl(sciezka, dokladnosc, crate::DRUK_KAT)
    }
}

impl Wynik {
    /// Wynik jako JSON (dla agentow i okna). `z_siatka=false` pomija trojkaty i krawedzie.
    pub fn do_json(&self, z_siatka: bool) -> serde_json::Value {
        let bryly: Vec<serde_json::Value> = self
            .bryly
            .iter()
            .map(|b| {
                let mut v = serde_json::to_value(b).unwrap_or(serde_json::Value::Null);
                if !z_siatka {
                    if let Some(o) = v.as_object_mut() {
                        for k in ["wierzcholki", "normalne", "trojkaty", "krawedzie_punkty", "krawedzie_poczatki"] {
                            o.remove(k);
                        }
                    }
                }
                v
            })
            .collect();
        serde_json::json!({
            "ok": self.ok(),
            "czas_ms": self.czas_ms,
            "parametry": self.parametry,
            "cechy": self.cechy,
            "bryly": bryly,
            "bledy": self.bledy,
        })
    }
}
