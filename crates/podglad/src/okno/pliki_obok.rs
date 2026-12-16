//! Bledy malych plikow JSON (ustawienia, notatki, obrazy, wyglad) w dolnym pasku (#22, 2026-12-15).
//! Dlaczego osobno od `App::bledy`: tamta lista jest podmieniana po kazdej przebudowie modelu, wiec komunikat
//! o uszkodzonym pliku znikal po ulamku sekundy. Ten zostaje, dopoki plik nie da sie odczytac albo nie zapiszemy nowego.
use super::App;
use eframe::egui::{self, Color32};
use std::collections::BTreeMap;

pub(super) const USTAWIENIA: &str = "ustawienia";
pub(super) const NOTATKI: &str = "notatki";
pub(super) const OBRAZY: &str = "obrazy";
pub(super) const WYGLAD: &str = "wyglad";

/// Plik -> komunikat. Jeden wpis na plik, wiec ponowne czytanie co 250 ms nie mnozy komunikatow.
#[derive(Default)]
pub(super) struct BledyPlikow(BTreeMap<&'static str, String>);

impl BledyPlikow {
    /// Wynik odczytu: dane (przy bledzie domyslne) i zapamietany albo skasowany komunikat.
    pub(super) fn odczyt<T: Default>(&mut self, plik: &'static str, r: Result<T, String>) -> T {
        match r {
            Ok(t) => { self.0.remove(plik); t }
            Err(e) => { self.0.insert(plik, e); T::default() }
        }
    }
    /// Wynik zapisu: po udanym plik jest juz dobry.
    pub(super) fn zapis(&mut self, plik: &'static str, r: Result<(), String>) { self.odczyt(plik, r) }
    /// Inny model: komunikaty o plikach poprzedniego juz nie dotycza; ustawienia sa wspolne.
    pub(super) fn nowy_model(&mut self) { self.0.retain(|p, _| *p == USTAWIENIA); }
    pub(super) fn pusto(&self) -> bool { self.0.is_empty() }
    pub(super) fn pokaz(&self, ui: &mut egui::Ui) {
        for b in self.0.values() { ui.colored_label(Color32::from_rgb(255, 120, 100), b); }
    }
}

impl App {
    /// Czy pasek ma pokazac te bledy: nie na miniaturach i zrzutach samego modelu (ogladaja je ekran startowy i agent).
    pub(super) fn pokaz_bledy_plikow(&self) -> bool { !self.bledy_plikow.pusto() && (self.zrzut.is_none() || self.panele) }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn komunikat_zostaje_do_naprawy_pliku() {
        let mut b = BledyPlikow::default();
        assert_eq!(b.odczyt::<u8>(NOTATKI, Err("uszkodzony".into())), 0);
        b.odczyt::<u8>(USTAWIENIA, Err("uszkodzone".into()));
        assert_eq!(b.odczyt(OBRAZY, Ok(5)), 5);
        assert_eq!(b.0.len(), 2);
        b.nowy_model();
        assert_eq!(b.0.keys().copied().collect::<Vec<_>>(), [USTAWIENIA]);
        b.zapis(USTAWIENIA, Ok(()));
        assert!(b.pusto());
    }
}
