//! Ustawienia programu (`~/.config/wedmcad/ustawienia.json`): na razie przyciski manipulatora 3D.
//! Kolejne grupy (skroty klawiszowe itd.) dochodza tu jako nowe pola z `#[serde(default)]`, zeby stary plik dalej sie wczytywal.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Dzialanie przypisane do przycisku.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Akcja {
    #[default]
    #[serde(rename = "brak")]
    Brak,
    #[serde(rename = "dopasuj")]
    Dopasuj,
    #[serde(rename = "widok_poczatkowy")]
    WidokPoczatkowy,
    #[serde(rename = "gora")]
    Gora,
    #[serde(rename = "dol")]
    Dol,
    #[serde(rename = "przod")]
    Przod,
    #[serde(rename = "tyl")]
    Tyl,
    #[serde(rename = "lewo")]
    Lewo,
    #[serde(rename = "prawo")]
    Prawo,
}

impl Akcja {
    pub const WSZYSTKIE: [Akcja; 9] = [Akcja::Brak, Akcja::Dopasuj, Akcja::WidokPoczatkowy, Akcja::Gora, Akcja::Dol, Akcja::Przod, Akcja::Tyl, Akcja::Lewo, Akcja::Prawo];
    pub fn opis(self) -> &'static str {
        match self {
            Akcja::Brak => "nic",
            Akcja::Dopasuj => "Dopasuj widok do modelu",
            Akcja::WidokPoczatkowy => "Widok początkowy (izometryczny)",
            Akcja::Gora => "Widok z góry",
            Akcja::Dol => "Widok z dołu",
            Akcja::Przod => "Widok z przodu",
            Akcja::Tyl => "Widok z tyłu",
            Akcja::Lewo => "Widok z lewej",
            Akcja::Prawo => "Widok z prawej",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manipulator {
    /// przyciski po kolei, jak je zglasza urzadzenie (0 = lewy, 1 = prawy w SpaceMouse z dwoma przyciskami)
    pub przyciski: Vec<Akcja>,
}

impl Default for Manipulator {
    // jak w Foremce prawy przycisk dopasowuje widok; lewy (tam: menu) - widok poczatkowy
    fn default() -> Self { Manipulator { przyciski: vec![Akcja::WidokPoczatkowy, Akcja::Dopasuj] } }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ustawienia {
    pub manipulator: Manipulator,
    /// skroty klawiszowe (`skroty.rs`)
    pub skroty: crate::skroty::Skroty,
    pub agent: WyborAgenta,
}

/// Agent AI w oknie rozmowy (#23). Haslo ani klucz nigdy tu nie trafia - loguje sie program agenta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WyborAgenta {
    /// polecenie z `agenci::ZNANI`
    pub program: String,
    /// model wedlug nazw agenta; pusty = domyslny agenta
    pub model: String,
}

impl Default for WyborAgenta {
    fn default() -> Self { WyborAgenta { program: crate::agenci::CLAUDE.into(), model: String::new() } }
}

fn plik() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".config/wedmcad/ustawienia.json") }

impl Ustawienia {
    /// Wczytanie; brakujace skroty dopisane do pliku (pelna lista do recznej zmiany).
    /// Drugi wynik: blad uszkodzonego pliku - program dziala wtedy na ustawieniach domyslnych.
    pub fn wczytaj() -> (Ustawienia, Option<String>) { Self::wczytaj_z(&plik()) }
    pub fn zapisz(&self) -> Result<(), String> { self.zapisz_do(&plik()) }

    /// Uszkodzonego pliku przy wczytaniu NIE ruszamy (#22, 2026-12-15): skroty poprawia sie w nim recznie, a dawniej jedna
    /// literowka dawala ustawienia domyslne i dopisanie skrotow od razu zapisywalo je na miejsce ustawien uzytkownika.
    fn wczytaj_z(p: &Path) -> (Ustawienia, Option<String>) {
        let (mut u, blad) = match crate::json_obok::odczytaj::<Ustawienia>(p, "ustawień") { Ok(u) => (u, None), Err(e) => (Ustawienia::default(), Some(e)) };
        if u.skroty.uzupelnij() && blad.is_none() { let _ = u.zapisz_do(p); }
        (u, blad)
    }
    fn zapisz_do(&self, p: &Path) -> Result<(), String> {
        if let Some(k) = p.parent() { let _ = std::fs::create_dir_all(k); }
        crate::json_obok::zapisz(p, "ustawień", self)
    }
    /// Dzialanie przycisku manipulatora o numerze `n` (brak wpisu = nic).
    pub fn przycisk(&self, n: usize) -> Akcja { self.manipulator.przyciski.get(n).copied().unwrap_or(Akcja::Brak) }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn domyslne_i_stary_plik() {
        let u = Ustawienia::default();
        assert_eq!(u.przycisk(1), Akcja::Dopasuj);
        assert_eq!(u.przycisk(5), Akcja::Brak);
        let z: Ustawienia = serde_json::from_str("{}").unwrap();
        assert_eq!(z, u);
        let s = serde_json::to_string(&u).unwrap();
        assert!(s.contains("\"dopasuj\""));
    }

    /// #22: literowka w recznie poprawianym pliku nie moze skasowac skrotow uzytkownika.
    #[test]
    fn literowka_nie_kasuje_ustawien() {
        let d = std::env::temp_dir().join(format!("wedmcad_ustawienia_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("ustawienia.json");
        // pierwszy start: plik powstaje z pelna lista skrotow
        let (u, blad) = Ustawienia::wczytaj_z(&p);
        assert!(blad.is_none());
        assert_eq!(serde_json::from_str::<Ustawienia>(&std::fs::read_to_string(&p).unwrap()).unwrap(), u);
        // brak przecinka
        let zepsuty = r#"{"skroty": {"okrag": "Shift+O" "wklej": ""}}"#;
        std::fs::write(&p, zepsuty).unwrap();
        let (mut u, blad) = Ustawienia::wczytaj_z(&p);
        assert!(blad.unwrap().contains("linia 1"), "komunikat ma wskazywac miejsce bledu");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), zepsuty, "samo wczytanie nie zmienia uszkodzonego pliku");
        // zmiana w oknie: zapis, ale z kopia
        u.manipulator.przyciski = vec![Akcja::Gora];
        u.zapisz_do(&p).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("ustawienia.uszkodzone.json")).unwrap(), zepsuty);
        assert_eq!(Ustawienia::wczytaj_z(&p), (u, None));
        let _ = std::fs::remove_dir_all(&d);
    }
}
