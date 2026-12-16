//! Kopie poprzednich wersji modelu (do cofania): `.historia/<plik.bryla>/NNNNN.bryla` obok modelu.
//! Wspolne dla okna (kolumna historii, "Cofnij") i serwera MCP (`zapisz`, `cofnij`).
use std::path::{Path, PathBuf};

pub fn katalog_historii(p: &Path) -> PathBuf {
    let stem = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    p.parent().unwrap_or(Path::new(".")).join(".historia").join(stem)
}

/// Odklada obecna zawartosc pliku jako kolejna wersje.
pub fn do_historii(p: &Path) {
    if let Ok(stary) = std::fs::read(p) {
        let k = katalog_historii(p);
        let _ = std::fs::create_dir_all(&k);
        let n = std::fs::read_dir(&k)
            .map(|d| d.filter_map(|e| e.ok()?.path().file_stem()?.to_str()?.parse::<u32>().ok()).max().unwrap_or(0))
            .unwrap_or(0);
        let _ = std::fs::write(k.join(format!("{:05}.bryla", n + 1)), stary);
    }
}

pub fn liczba_wersji(p: &Path) -> usize {
    std::fs::read_dir(katalog_historii(p)).map(|d| d.filter_map(|e| e.ok()).filter(|e| e.path().extension().map(|x| x == "bryla").unwrap_or(false)).count()).unwrap_or(0)
}

/// Przywraca ostatnia odlozona wersje; zwraca, ile wersji zostalo.
pub fn cofnij(p: &Path) -> Result<usize, String> {
    let k = katalog_historii(p);
    let mut v: Vec<PathBuf> = std::fs::read_dir(&k).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    v.retain(|x| x.extension().map(|e| e == "bryla").unwrap_or(false));
    v.sort();
    let ost = v.pop().ok_or("brak wcześniejszych wersji do przywrócenia")?;
    let b = std::fs::read(&ost).map_err(|e| format!("nie można przywrócić: {e}"))?;
    crate::zapis::zapisz(p, b)?;
    let _ = std::fs::remove_file(&ost);
    Ok(v.len())
}
