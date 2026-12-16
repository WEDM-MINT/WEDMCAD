//! `wedmcad importuj PLIK`: otwarcie pliku z innego programu (.step/.stp, .stl, .brep, .fmk Foremki).
//! Zakłada w katalogu modeli `NAZWA.bryla` z krokami `wstaw "ścieżka"` (oryginał zostaje na miejscu i jest źródłem
//! bryły; plik `.bryla` pozostaje jedynym źródłem prawdy modelu). Model jest najpierw przebudowany na próbę,
//! zapisywany tylko poprawny. Wypisuje ścieżkę modelu. `.bryla` podana wprost: wypisuje ją bez zmian.
use model::{przebuduj, Model, Opcje};
use std::path::{Path, PathBuf};

pub const OBSLUGIWANE: &[&str] = &["bryla", "step", "stp", "stl", "brep", "fmk"];

/// Nazwa bryły w języku `.bryla`: litery, cyfry i `_`, małe litery, nie od cyfry.
fn nazwa_bryly(s: &str) -> String {
    let n: String = s.trim().chars().map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { '_' }).collect();
    let n = n.trim_matches('_').to_string();
    if n.is_empty() { "bryla".into() } else if n.starts_with(|c: char| c.is_ascii_digit()) { format!("b_{n}") } else { n }
}

/// Treść modelu z kroków `wstaw` dla pliku źródłowego.
pub fn tresc(zrodlo: &Path) -> Result<String, String> {
    let ext = zrodlo.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let sc = zrodlo.display().to_string();
    let mut t = format!("# Otwarte z pliku {} - bryła czytana z oryginału przy każdej przebudowie\n", zrodlo.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let stem = zrodlo.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    match ext.as_str() {
        "fmk" => {
            let mut uzyte: Vec<String> = vec![];
            for (etykieta, _) in model::foremka::bryly(zrodlo)? {
                let mut n = nazwa_bryly(&etykieta);
                let baza = n.clone();
                let mut k = 2;
                while uzyte.contains(&n) { n = format!("{baza}_{k}"); k += 1; }
                t += &format!("{n} = wstaw \"{sc}#{etykieta}\"\n");
                uzyte.push(n);
            }
        }
        "step" | "stp" | "stl" | "brep" => t += &format!("{} = wstaw \"{sc}\"\n", nazwa_bryly(&stem)),
        _ => return Err(format!("nieobsługiwany typ pliku (obsługiwane: {})", OBSLUGIWANE.join(", "))),
    }
    Ok(t)
}

/// Wolna ścieżka `NAZWA.bryla` w katalogu modeli (NAZWA_2, NAZWA_3... gdy zajęta).
fn wolna_sciezka(stem: &str) -> PathBuf {
    let k = projekt::miejsca::katalog_modeli();
    let stem: String = stem.chars().map(|c| if c.is_whitespace() || c == '/' { '_' } else { c }).collect();
    let mut p = k.join(format!("{stem}.bryla"));
    let mut i = 2;
    while p.exists() { p = k.join(format!("{stem}_{i}.bryla")); i += 1; }
    p
}

pub fn importuj(zrodlo: &Path) -> Result<PathBuf, String> {
    let zrodlo = zrodlo.canonicalize().map_err(|e| format!("nie ma pliku '{}': {e}", zrodlo.display()))?;
    let zrodlo = projekt::system::pelna(&zrodlo); // Windows: canonicalize dokleja \\?\, OpenCASCADE tego nie czyta
    if zrodlo.extension().map(|e| e.to_string_lossy().to_lowercase()) == Some("bryla".into()) { return Ok(zrodlo); }
    let t = tresc(&zrodlo)?;
    let w = przebuduj(&Model::z_tekstu(&t), &Opcje::default());
    if let Some(b) = w.bledy.first() { return Err(format!("nie udało się wczytać: {}", b.komunikat)); }
    let cel = wolna_sciezka(&zrodlo.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or("model".into()));
    if let Some(k) = cel.parent() { std::fs::create_dir_all(k).map_err(|e| e.to_string())?; }
    projekt::zapis::zapisz(&cel, t)?;
    Ok(cel)
}

#[cfg(test)]
mod testy {
    #[test]
    fn nazwy_bryl() {
        assert_eq!(super::nazwa_bryly("Obudowa"), "obudowa");
        assert_eq!(super::nazwa_bryly("Płytka 46 R6"), "płytka_46_r6");
        assert_eq!(super::nazwa_bryly("3D druk"), "b_3d_druk");
        assert_eq!(super::nazwa_bryly("--"), "bryla");
    }
}
