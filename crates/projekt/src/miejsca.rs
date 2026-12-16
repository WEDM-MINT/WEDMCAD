//! Gdzie leza pliki WEDMCAD: katalog modeli, ostatnio otwarty model, znacznik otwartego okna.
use std::path::{Path, PathBuf};

fn dom() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())) }

/// Sciezka programu wedmcad do uruchamiania podprocesow (przebudowa, zrzut, serwer MCP, zadanie agenta).
/// Po przebudowie programu dzialajacy proces widzi swoj plik jako "... (deleted)" - wtedy bierzemy nowa wersje spod tej samej sciezki.
pub fn program() -> PathBuf {
    let p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("wedmcad"));
    match p.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
        Some(s) => PathBuf::from(s),
        None => p,
    }
}

/// Domyslny katalog modeli uzytkownika (sciezki wzgledne w MCP): zmienna `WEDMCAD_MODELE` albo `~/WEDMCAD_MODELE`.
/// Istniejacy `~/WEDM/WEDMCAD_MODELE` (uklad komputera, na ktorym program powstal) ma pierwszenstwo przed domyslnym (2026-12-16).
pub fn katalog_modeli() -> PathBuf {
    if let Some(k) = std::env::var_os("WEDMCAD_MODELE").filter(|k| !k.is_empty()) { return PathBuf::from(k); }
    let dawny = dom().join("WEDM/WEDMCAD_MODELE");
    if dawny.is_dir() { dawny } else { dom().join("WEDMCAD_MODELE") }
}

const ILE_OSTATNICH: usize = 12;

fn plik_ostatnich() -> PathBuf { dom().join(".config/wedmcad/ostatnie") }

/// Dopisuje model na poczatek listy ostatnio uzywanych (bez powtorzen, najwyzej 12).
pub fn zapamietaj_ostatni(p: &Path) {
    let k = dom().join(".config/wedmcad");
    let _ = std::fs::create_dir_all(&k);
    let mut lista = vec![p.to_path_buf()];
    lista.extend(ostatnie().into_iter().filter(|x| x != p));
    lista.truncate(ILE_OSTATNICH);
    let tekst: String = lista.iter().map(|x| format!("{}\n", x.display())).collect();
    let _ = std::fs::write(plik_ostatnich(), tekst);
    let _ = std::fs::write(k.join("ostatni"), p.to_string_lossy().as_bytes());
}

/// Ostatnio uzywane modele, ktore nadal istnieja (najnowszy pierwszy).
pub fn ostatnie() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_to_string(plik_ostatnich()).unwrap_or_default().lines().map(|l| PathBuf::from(l.trim())).filter(|p| !p.as_os_str().is_empty()).collect();
    // dawny zapis jednego modelu (przed lista)
    if let Ok(s) = std::fs::read_to_string(dom().join(".config/wedmcad/ostatni")) {
        let p = PathBuf::from(s.trim());
        if !v.contains(&p) { v.push(p); }
    }
    v.retain(|p| p.exists());
    v
}

pub fn ostatni() -> Option<PathBuf> { ostatnie().into_iter().next() }

/// Zaklada pusty model `NAZWA.bryla` w katalogu modeli (spacje -> `_`). Istniejacego nie nadpisuje.
pub fn nowy_model(nazwa: &str) -> Result<PathBuf, String> {
    let n: String = nazwa.trim().chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
    let n = n.trim_end_matches(".bryla").to_string();
    if n.is_empty() || n.contains('/') || n.starts_with('.') { return Err("podaj nazwę (bez / i bez kropki na początku)".into()); }
    let k = katalog_modeli();
    std::fs::create_dir_all(&k).map_err(|e| e.to_string())?;
    let p = k.join(format!("{n}.bryla"));
    if p.exists() { return Err("taki model już jest".into()); }
    std::fs::write(&p, format!("# {}\n", nazwa.trim())).map_err(|e| format!("nie można założyć modelu: {e}"))?;
    Ok(p)
}

/// Plik `.<model>.okno` obok modelu z PID okna, ktore go pokazuje (serwer MCP nie otwiera wtedy drugiego).
fn znacznik_okna(model: &Path) -> PathBuf {
    model.with_file_name(format!(".{}.okno", model.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
}

/// Okno zaznacza, ze pokazuje model; znacznik znika przy zamknieciu (Drop).
pub struct ZnacznikOkna(PathBuf);

impl ZnacznikOkna {
    pub fn zaloz(model: &Path) -> ZnacznikOkna {
        let p = znacznik_okna(model);
        let _ = std::fs::write(&p, std::process::id().to_string());
        ZnacznikOkna(p)
    }
}

impl Drop for ZnacznikOkna {
    fn drop(&mut self) {
        // usuwa tylko wlasny znacznik (inne okno moglo go juz nadpisac)
        if std::fs::read_to_string(&self.0).map(|s| s.trim() == std::process::id().to_string()).unwrap_or(false) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

/// Czy jakies okno pokazuje ten model (znacznik istnieje, a proces o tym PID zyje).
pub fn okno_otwarte(model: &Path) -> bool {
    std::fs::read_to_string(znacznik_okna(model))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .map(|pid| Path::new(&format!("/proc/{pid}")).exists())
        .unwrap_or(false)
}
