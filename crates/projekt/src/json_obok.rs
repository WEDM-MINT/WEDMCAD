//! Odczyt i zapis malych plikow JSON programu: notatki, obrazy, wyglad (obok modelu) i ustawienia (#22, 2026-12-15).
//! Dlaczego wspolnie: kazdy z nich czytal uszkodzony plik (literowka po recznej poprawce, uciety zapis) jako pusty,
//! a nastepny zapis kasowal po cichu dane uzytkownika. Notatki naprawiono w #16, reszta miala ten sam blad.
//! Tu jedna zasada dla wszystkich: uszkodzony plik = blad z przyczyna, a przed nadpisaniem kopia obok.
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

/// Brak pliku = wartosc domyslna. Plik jest, ale nie da sie go odczytac = blad z przyczyna (linia i kolumna, do recznej poprawki).
/// `co` - czego to plik, w dopelniaczu: "notatek", "ustawień".
pub fn odczytaj<T: DeserializeOwned + Default>(p: &Path, co: &str) -> Result<T, String> {
    let s = match std::fs::read_to_string(p) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(format!("nie można odczytać pliku {co} {}: {e}", p.display())),
    };
    serde_json::from_str(&s).map_err(|e| format!("plik {co} {} jest uszkodzony (linia {}, kolumna {}); przy następnym zapisie {co} zostanie odłożony obok jako kopia", p.display(), e.line(), e.column()))
}

/// Zapis przez podmiane (`projekt::zapis`). Nieczytelny dotychczasowy plik najpierw odkladany jako kopia;
/// gdy kopii nie da sie zrobic, nic nie zapisujemy.
pub fn zapisz<T: Serialize + DeserializeOwned + Default>(p: &Path, co: &str, dane: &T) -> Result<(), String> {
    if p.exists() && odczytaj::<T>(p, co).is_err() {
        std::fs::copy(p, kopia_uszkodzonego(p)).map_err(|e| format!("plik {co} {} jest uszkodzony, a kopii nie udało się zrobić ({e}) - zmiany NIE zostały zapisane", p.display()))?;
    }
    let s = serde_json::to_string_pretty(dane).map_err(|e| e.to_string())?;
    crate::zapis::zapisz(p, s).map_err(|e| format!("zapis {co}: {e}"))
}

/// Wolna nazwa kopii: `m.notatki.uszkodzone.json`, potem `...uszkodzone-2.json` itd. (starej kopii nie nadpisujemy).
fn kopia_uszkodzonego(p: &Path) -> PathBuf {
    let baza = p.file_name().map(|n| n.to_string_lossy().trim_end_matches(".json").to_string()).unwrap_or_default();
    (1..).map(|i| p.with_file_name(if i == 1 { format!("{baza}.uszkodzone.json") } else { format!("{baza}.uszkodzone-{i}.json") }))
        .find(|k| !k.exists()).unwrap()
}
