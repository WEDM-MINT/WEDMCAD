//! Notatki na elementach modelu: uzytkownik wskazuje miejsce w oknie i opisuje zmiane, agent czyta je przez MCP.
//! Plik obok modelu: `model.bryla` -> `model.notatki.json`. Okno i serwer MCP czytaja/zapisuja ten sam plik.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Stan {
    /// zapisana przez uzytkownika, jeszcze nie wyslana
    #[serde(rename = "otwarta")]
    Otwarta,
    /// wyslana do agenta
    #[serde(rename = "w_toku")]
    WToku,
    #[serde(rename = "zrobione")]
    Zrobione,
    /// agent pyta - uzytkownik poprawia tekst notatki i wysyla ponownie
    #[serde(rename = "pytanie")]
    Pytanie,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Notatka {
    pub nr: u32,
    pub tekst: String,
    /// bryla, w ktora kliknieto (nazwa z modelu)
    #[serde(default)]
    pub bryla: String,
    /// wskazany punkt na powierzchni [mm]
    pub punkt: [f64; 3],
    /// normalna powierzchni w tym punkcie (na zewnatrz)
    pub normalna: [f64; 3],
    /// kierunek patrzenia uzytkownika: [yaw, pitch] w stopniach
    pub widok: [f64; 2],
    pub stan: Stan,
    #[serde(default)]
    pub odpowiedz: String,
    /// sciany i krawedzie zaznaczone przy pisaniu notatki (puste = sam punkt)
    #[serde(default)]
    pub elementy: Vec<crate::elementy::Element>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Notatki {
    pub notatki: Vec<Notatka>,
}

pub fn sciezka(model: &Path) -> PathBuf {
    let nazwa = model.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    model.with_file_name(format!("{nazwa}.notatki.json"))
}

impl Notatki {
    /// Do wyswietlania: brak albo uszkodzony plik = pusta lista. Gdzie wynik jest potem zapisywany, uzyj `odczytaj`
    /// (tam pusta lista z uszkodzonego pliku skasowalaby notatki; `zapisz` i tak robi wtedy kopie - #16).
    pub fn wczytaj(model: &Path) -> Notatki {
        Self::odczytaj(model).unwrap_or_default()
    }
    /// Brak pliku = brak notatek (Ok, pusta lista). Plik jest, ale nie da sie go odczytac = blad z przyczyna.
    pub fn odczytaj(model: &Path) -> Result<Notatki, String> {
        crate::json_obok::odczytaj(&sciezka(model), "notatek")
    }
    /// Zapis przez `projekt::zapis` (#16, 2026-12-09). Dawniej: staly plik `.json.tmp` - okno i serwer MCP (dwa procesy)
    /// pisaly do niego naraz, wiec jeden mogl podmienic plik notatek trescia drugiego albo dostac blad zmiany nazwy.
    /// Uszkodzony plik (np. poprawiony recznie z bledem) najpierw odkladamy jako kopie: `wczytaj` dalo z niego pusta
    /// liste, wiec zwykly zapis skasowalby po cichu wszystkie notatki uzytkownika.
    pub fn zapisz(&self, model: &Path) -> Result<(), String> {
        crate::json_obok::zapisz(&sciezka(model), "notatek", self)
    }
    pub fn nastepny_nr(&self) -> u32 {
        self.notatki.iter().map(|n| n.nr).max().unwrap_or(0) + 1
    }
}

impl Stan {
    pub fn opis(&self) -> &'static str {
        match self { Stan::Otwarta => "otwarta", Stan::WToku => "w toku", Stan::Zrobione => "zrobione", Stan::Pytanie => "pytanie agenta" }
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    fn folder(nazwa: &str) -> PathBuf {
        let k = std::env::temp_dir().join(format!("wedmcad_notatki_{nazwa}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        k
    }

    fn notatka(nr: u32, tekst: &str) -> Notatka {
        Notatka { nr, tekst: tekst.into(), bryla: String::new(), punkt: [0.0; 3], normalna: [0.0, 0.0, 1.0], widok: [0.0; 2], stan: Stan::Otwarta, odpowiedz: String::new(), elementy: vec![] }
    }

    #[test]
    fn brak_pliku_to_pusta_lista_a_zapis_i_odczyt_sie_zgadzaja() {
        let k = folder("zapis");
        let m = k.join("m.bryla");
        assert!(Notatki::odczytaj(&m).unwrap().notatki.is_empty());
        Notatki { notatki: vec![notatka(1, "pogrubić ściankę")] }.zapisz(&m).unwrap();
        let n = Notatki::odczytaj(&m).unwrap();
        assert_eq!(n.notatki.len(), 1);
        assert_eq!(n.notatki[0].tekst, "pogrubić ściankę");
        // tylko plik notatek - zaden plik tymczasowy nie zostal
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&k);
    }

    /// #16: uszkodzony plik nie moze zniknac po cichu przy nastepnym zapisie.
    #[test]
    fn zapis_na_uszkodzony_plik_zostawia_jego_kopie() {
        let k = folder("uszkodzony");
        let m = k.join("m.bryla");
        let zepsuty = "{\"notatki\": [ {\"nr\": 1, \"tekst\": \"ważna uwaga\" ";
        std::fs::write(sciezka(&m), zepsuty).unwrap();
        let blad = Notatki::odczytaj(&m).unwrap_err();
        assert!(blad.contains("uszkodzony"), "{blad}");
        assert!(Notatki::wczytaj(&m).notatki.is_empty(), "do wyswietlania pusta lista");
        let mut n = Notatki::wczytaj(&m);
        n.notatki.push(notatka(n.nastepny_nr(), "nowa"));
        n.zapisz(&m).unwrap();
        assert_eq!(std::fs::read_to_string(k.join("m.notatki.uszkodzone.json")).unwrap(), zepsuty);
        assert_eq!(Notatki::odczytaj(&m).unwrap().notatki[0].tekst, "nowa");
        // drugi raz uszkodzony - druga kopia, pierwsza zostaje
        std::fs::write(sciezka(&m), "zepsute 2").unwrap();
        n.zapisz(&m).unwrap();
        assert_eq!(std::fs::read_to_string(k.join("m.notatki.uszkodzone-2.json")).unwrap(), "zepsute 2");
        assert_eq!(std::fs::read_to_string(k.join("m.notatki.uszkodzone.json")).unwrap(), zepsuty);
        let _ = std::fs::remove_dir_all(&k);
    }

    /// #16: dwa procesy (okno i MCP) zapisuja naraz - dawniej wspolny `.json.tmp`. Tu watki: kazdy zapis musi sie udac,
    /// a plik na koncu musi byc caly (jedna z zapisanych wersji).
    #[test]
    fn rownoczesne_zapisy_nie_psuja_pliku() {
        let k = folder("naraz");
        let m = k.join("m.bryla");
        let watki: Vec<_> = (0..8).map(|i| {
            let m = m.clone();
            std::thread::spawn(move || {
                let n = Notatki { notatki: (0..50).map(|j| notatka(j, &format!("wątek {i}"))).collect() };
                for _ in 0..20 { n.zapisz(&m).unwrap(); }
            })
        }).collect();
        for w in watki { w.join().unwrap(); }
        let n = Notatki::odczytaj(&m).unwrap();
        assert_eq!(n.notatki.len(), 50);
        let _ = std::fs::remove_dir_all(&k);
    }
}
