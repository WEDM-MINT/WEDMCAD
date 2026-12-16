//! Wyglad bryl (prosba uzytkownika 2026-11-29): kolor i przezroczystosc wybierane po kliknieciu bryly. To nie geometria,
//! wiec osobny plik obok modelu `MODEL.wyglad.json` (jak notatki; decyzja 29.11: podklad i wyglad poza `.bryla`).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WygladBryly {
    pub kolor: [u8; 3],
    /// nieprzezroczystosc 0..1 (1 = pelna)
    pub alfa: f32,
    /// bryla schowana w oknie (prosba 2026-11-29: zobaczyc inne elementy bez ruszania bryl) - tylko widok
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ukryta: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Wyglad(pub BTreeMap<String, WygladBryly>);

pub fn sciezka(model: &Path) -> PathBuf {
    let nazwa = model.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    model.with_file_name(format!("{nazwa}.wyglad.json"))
}

impl Wyglad {
    pub fn ukryta(&self, b: &str) -> bool { self.0.get(b).map(|w| w.ukryta).unwrap_or(false) }
    /// Brak pliku = domyslny wyglad; uszkodzony plik = blad z przyczyna (#22).
    pub fn odczytaj(model: &Path) -> Result<Wyglad, String> { crate::json_obok::odczytaj(&sciezka(model), "wyglądu") }
    pub fn zapisz(&self, model: &Path) -> Result<(), String> {
        crate::json_obok::zapisz(&sciezka(model), "wyglądu", self)
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn zapis_i_odczyt() {
        let d = std::env::temp_dir().join(format!("wyglad_test_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let m = d.join("a.bryla");
        let mut w = Wyglad::default();
        w.0.insert("k".into(), WygladBryly { kolor: [200, 30, 30], alfa: 0.5, ukryta: true });
        w.zapisz(&m).unwrap();
        assert_eq!(Wyglad::odczytaj(&m).unwrap(), w);
        // #22: uszkodzony plik to blad, a zapis zostawia jego kopie
        std::fs::write(sciezka(&m), "{\"k\": ").unwrap();
        assert!(Wyglad::odczytaj(&m).unwrap_err().contains("uszkodzony"));
        w.zapisz(&m).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("a.wyglad.uszkodzone.json")).unwrap(), "{\"k\": ");
        assert_eq!(Wyglad::odczytaj(&m).unwrap(), w);
        let _ = std::fs::remove_dir_all(&d);
    }
}
