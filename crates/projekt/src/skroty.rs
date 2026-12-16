//! Skroty klawiszowe (prosba uzytkownika 2026-11-29): zapisane w pliku ustawien (`ustawienia.json`, pole `skroty`),
//! zmieniane na ekranie Ustawien. Na poczatek: Ctrl+C, Ctrl+V, Ctrl+Z i narzedzia rysowania; kolejne dzialania dochodza tu.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Dzialania, ktore mozna wywolac skrotem: (klucz w pliku, opis na ekranie Ustawien, skrot domyslny).
pub const DZIALANIA: [(&str, &str, &str); 9] = [
    ("cofnij", "Cofnij", "Ctrl+Z"),
    ("kopiuj", "Kopiuj zaznaczone", "Ctrl+C"),
    ("wklej", "Wklej", "Ctrl+V"),
    ("polilinia", "Rysuj polilinię", "L"),
    ("prostokat", "Rysuj prostokąt", "R"),
    ("okrag", "Rysuj okrąg", "C"),
    ("przekroj", "Przekrój (włącz/wyłącz)", "P"),
    ("ukryj", "Ukryj zaznaczoną bryłę", "H"),
    ("miarka", "Miarka (pomiar odległości)", "M"),
];

/// Skrot rozlozony na modyfikatory i nazwe klawisza (jak w egui: "A", "Z", "Delete", "F2").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Klawisz {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub klawisz: String,
}

impl Klawisz {
    pub fn z_tekstu(t: &str) -> Option<Klawisz> {
        let mut k = Klawisz { ctrl: false, shift: false, alt: false, klawisz: String::new() };
        for c in t.split('+').map(|x| x.trim()) {
            match c.to_lowercase().as_str() {
                "ctrl" => k.ctrl = true,
                "shift" => k.shift = true,
                "alt" => k.alt = true,
                "" => return None,
                _ => k.klawisz = c.to_string(),
            }
        }
        (!k.klawisz.is_empty()).then_some(k)
    }
    pub fn tekst(&self) -> String {
        let mut v = vec![];
        if self.ctrl { v.push("Ctrl"); }
        if self.shift { v.push("Shift"); }
        if self.alt { v.push("Alt"); }
        v.push(&self.klawisz);
        v.join("+")
    }
}

/// Skroty: dzialanie -> skrot (tekst). Brak wpisu = skrot domyslny, pusty tekst = bez skrotu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Skroty(pub BTreeMap<String, String>);

impl Skroty {
    /// Dopisuje brakujace dzialania z ich skrotem domyslnym, zeby w pliku byla pelna lista do recznej zmiany.
    /// Zwraca true, gdy cos dopisano.
    pub fn uzupelnij(&mut self) -> bool {
        let mut zm = false;
        for (d, _, k) in DZIALANIA { if !self.0.contains_key(d) { self.0.insert(d.to_string(), k.to_string()); zm = true; } }
        zm
    }
    pub fn skrot(&self, dzialanie: &str) -> Option<Klawisz> {
        let t = match self.0.get(dzialanie) { Some(t) => t.as_str(), None => DZIALANIA.iter().find(|d| d.0 == dzialanie)?.2 };
        Klawisz::z_tekstu(t)
    }
    pub fn ustaw(&mut self, dzialanie: &str, k: Option<&Klawisz>) {
        self.0.insert(dzialanie.to_string(), k.map(|k| k.tekst()).unwrap_or_default());
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn domyslne_i_zmiana() {
        let mut s = Skroty::default();
        assert_eq!(s.skrot("cofnij").unwrap(), Klawisz { ctrl: true, shift: false, alt: false, klawisz: "Z".into() });
        s.ustaw("okrag", Klawisz::z_tekstu("Shift+O").as_ref());
        assert_eq!(s.skrot("okrag").unwrap().tekst(), "Shift+O");
        s.ustaw("wklej", None);
        assert!(s.skrot("wklej").is_none());
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"okrag":"Shift+O","wklej":""}"#);
    }
}
