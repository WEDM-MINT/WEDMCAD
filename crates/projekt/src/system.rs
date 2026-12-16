//! (#25, 2026-12-16, wzor: WEDMPCB) Wszystko, co zalezy od systemu: foldery uzytkownika, okna wyboru pliku, programy
//! pomocnicze (PDF, OrcaSlicer), czy proces dziala. Reszta programu nie pyta, czy to Linux, czy Windows.
use std::path::{Path, PathBuf};
use std::process::Command;

/// Folder domowy uzytkownika. Windows: USERPROFILE (HOME bywa tam ustawione przez Gita na inny folder).
pub fn dom() -> PathBuf {
    let zmienna = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    PathBuf::from(std::env::var_os(zmienna).unwrap_or_default())
}

/// Folder ustawien programu.
pub fn ustawienia() -> PathBuf {
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") { return PathBuf::from(a).join("WEDMCAD"); }
    }
    dom().join(".config/wedmcad")
}

/// Folder plikow podrecznych (miniatury, STL do druku) - mozna go skasowac bez szkody.
pub fn podreczne() -> PathBuf {
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("LOCALAPPDATA") { return PathBuf::from(a).join("WEDMCAD"); }
    }
    dom().join(".cache/wedmcad")
}

/// Pelna sciezka. Windows dokleja przy tym `\\?\`, a cmd, OpenCASCADE i Claude Code takich sciezek nie rozumieja.
pub fn pelna(p: &Path) -> PathBuf {
    match p.canonicalize() { Ok(c) => bez_przedrostka(c), Err(_) => p.to_path_buf() }
}

fn bez_przedrostka(p: PathBuf) -> PathBuf {
    let t = p.to_string_lossy();
    if let Some(r) = t.strip_prefix(r"\\?\UNC\") { return PathBuf::from(format!(r"\\{r}")); }
    match t.strip_prefix(r"\\?\") { Some(r) => PathBuf::from(r), None => p }
}

/// Polecenie w tle. Windows: bez migajacego czarnego okna konsoli.
pub fn polecenie(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Szuka programu w PATH (pierwsza pasujaca nazwa z listy).
pub fn w_path(nazwy: &[&str]) -> Option<PathBuf> {
    let sciezki = std::env::var_os("PATH").unwrap_or_default();
    nazwy.iter().find_map(|n| std::env::split_paths(&sciezki).map(|d| d.join(n)).find(|p| p.is_file()))
}

/// Program z poppler-utils (pdfinfo, pdftoppm, pdftotext). Windows: folder `poppler` obok programu
/// (rozpakowany ZIP z github.com/oschwartz10612/poppler-windows, takze z podfolderem), potem PATH.
pub fn poppler(nazwa: &str) -> Command {
    if cfg!(windows) {
        let obok = crate::miejsca::program().with_file_name("poppler");
        let mut miejsca = vec![obok.clone()];
        miejsca.extend(std::fs::read_dir(&obok).into_iter().flatten().flatten().map(|e| e.path()));
        for m in miejsca {
            for k in ["", "bin", "Library/bin"] {
                let p = m.join(k).join(format!("{nazwa}.exe"));
                if p.is_file() { return polecenie(p); }
            }
        }
    }
    polecenie(nazwa)
}

/// Komunikat, gdy programu do PDF nie da sie uruchomic: co zrobic, zamiast samego "nie znaleziono pliku".
pub fn brak_poppler(e: &std::io::Error) -> String {
    if e.kind() != std::io::ErrorKind::NotFound { return format!("program do PDF nie uruchomił się: {e}"); }
    if cfg!(windows) { "do plików PDF potrzebny jest Poppler: rozpakuj go do folderu poppler obok wedmcad.exe (opis w CZYTAJ.txt)".into() }
    else { "do plików PDF potrzebny jest pakiet poppler-utils (sudo apt install poppler-utils)".into() }
}

/// OrcaSlicer: Linux - polecenie `orcaslicer`, Windows - zwykle miejsce instalacji (nie ma go w PATH).
pub fn orcaslicer() -> Command {
    if cfg!(windows) {
        if let Some(p) = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("OrcaSlicer").join("orca-slicer.exe")).filter(|p| p.is_file()) {
            return polecenie(p);
        }
        return polecenie("orca-slicer.exe");
    }
    polecenie("orcaslicer")
}

/// Przesuniecie czasu lokalnego wzgledem UTC w sekundach.
#[cfg(not(windows))]
pub fn strefa_s() -> Option<i64> {
    let o = Command::new("date").arg("+%z").output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
    let z = if t.starts_with('-') { -1 } else { 1 };
    let h: i64 = t.get(1..3)?.parse().ok()?;
    let m: i64 = t.get(3..5)?.parse().ok()?;
    Some(z * (h * 3600 + m * 60))
}
#[cfg(windows)]
pub fn strefa_s() -> Option<i64> {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    // SAFETY: struktura wyzerowana, wypelnia ja system
    let (kod, z) = unsafe { let mut z: TIME_ZONE_INFORMATION = std::mem::zeroed(); (GetTimeZoneInformation(&mut z), z) };
    // 2 = czas letni; Bias w minutach, ze znakiem odwrotnym niz zwykle (Polska zima: -60)
    let min = z.Bias + if kod == 2 { z.DaylightBias } else { z.StandardBias };
    (kod != u32::MAX).then_some(-(min as i64) * 60)
}

/// Czy proces o tym numerze jeszcze dziala.
#[cfg(not(windows))]
pub fn proces_dziala(pid: u32) -> bool { Path::new(&format!("/proc/{pid}")).exists() }
#[cfg(windows)]
pub fn proces_dziala(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: uchwyt sprawdzony przed uzyciem i zamkniety; kod wyjscia trafia do lokalnej zmiennej
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return false; }
        let mut kod = 0u32;
        let ok = GetExitCodeProcess(h, &mut kod) != 0;
        CloseHandle(h);
        ok && kod == STILL_ACTIVE as u32
    }
}

/// Rodzaj plikow w oknie wyboru: opis i wzorce ("*.bryla").
pub type Filtr<'a> = (&'a str, &'a [&'a str]);

/// Systemowe okno wyboru pliku. `start` = folder (otwieranie) albo proponowany plik (zapis). Ok(None) = uzytkownik zrezygnowal.
#[cfg(not(windows))]
pub fn wybierz_plik(tytul: &str, start: &Path, filtry: &[Filtr], zapis: bool) -> Result<Option<PathBuf>, String> {
    let mut c = Command::new("zenity");
    c.args(["--file-selection", &format!("--title={tytul}")]);
    if zapis { c.args(["--save", "--confirm-overwrite"]); }
    c.arg(format!("--filename={}{}", start.display(), if zapis { "" } else { "/" }));
    for (n, w) in filtry {
        // zenity rozroznia wielkosc liter, a pliki z Windowsa maja czesto rozszerzenia wielkimi
        let w: Vec<String> = w.iter().flat_map(|x| if *x == x.to_uppercase() { vec![x.to_string()] } else { vec![x.to_string(), x.to_uppercase()] }).collect();
        c.arg(format!("--file-filter={n} | {}", w.join(" ")));
    }
    let o = c.stdin(std::process::Stdio::null()).output().map_err(|e| format!("nie można otworzyć okna wyboru pliku (zenity): {e}"))?;
    let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
    Ok((o.status.success() && !t.is_empty()).then(|| PathBuf::from(t)))
}
#[cfg(windows)]
pub fn wybierz_plik(tytul: &str, start: &Path, filtry: &[Filtr], zapis: bool) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut f = String::new();
    for (n, w) in filtry { f += &format!("{n}\0{}\0", w.join(";")); }
    let (filtr, tytul) = (szeroki(&f), szeroki(tytul));
    let folder = if zapis { start.parent().unwrap_or(start) } else { start };
    let folder: Vec<u16> = folder.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut bufor = vec![0u16; 32768];
    if zapis { if let Some(n) = start.file_name() { for (i, c) in n.encode_wide().take(260).enumerate() { bufor[i] = c; } } }
    // rozszerzenie dopisywane, gdy uzytkownik go nie poda: z wybranego rodzaju pliku (system bierze je z filtra)
    let domyslne = szeroki(filtry.first().and_then(|f| f.1.first()).map(|w| w.trim_start_matches("*.")).unwrap_or(""));
    // SAFETY: struktura wyzerowana, wszystkie wskazniki zyja do konca wywolania, dlugosc bufora podana
    let (ok, kod) = unsafe {
        let mut o: OPENFILENAMEW = std::mem::zeroed();
        o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        o.lpstrFilter = filtr.as_ptr();
        o.lpstrTitle = tytul.as_ptr();
        o.lpstrInitialDir = folder.as_ptr();
        o.lpstrFile = bufor.as_mut_ptr();
        o.nMaxFile = bufor.len() as u32;
        // okno otwierane z watku w tle, wiec GetActiveWindow nic by nie dalo; pierwszy plan = okno programu, w ktorym kliknieto
        let h = windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
        let mut pid = 0u32;
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, &mut pid);
        if pid == std::process::id() { o.hwndOwner = h; }
        if zapis {
            o.lpstrDefExt = domyslne.as_ptr();
            o.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
            (GetSaveFileNameW(&mut o) != 0, CommDlgExtendedError())
        } else {
            o.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
            (GetOpenFileNameW(&mut o) != 0, CommDlgExtendedError())
        }
    };
    if !ok && kod != 0 { return Err(format!("nie można otworzyć okna wyboru pliku (kod {kod})")); }
    let n = bufor.iter().position(|c| *c == 0).unwrap_or(0);
    Ok((ok && n > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&bufor[..n]))))
}

#[cfg(windows)]
fn szeroki(t: &str) -> Vec<u16> { t.encode_utf16().chain(std::iter::once(0)).collect() }

/// Blad startu okna. Windows: program okienkowy nie ma konsoli, wiec bez tego zniknalby bez slowa.
pub fn pokaz_blad(t: &str) {
    eprintln!("{t}");
    #[cfg(windows)]
    // SAFETY: oba teksty zakonczone zerem i zyja do konca wywolania
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
        MessageBoxW(std::ptr::null_mut(), szeroki(t).as_ptr(), szeroki("WEDMCAD").as_ptr(), MB_ICONERROR);
    }
}

/// Windows: program okienkowy uruchomiony z cmd pisze do tej konsoli (dla polecen typu `sprawdz`). Gdzie indziej nic nie robi.
pub fn podlacz_konsole() {
    #[cfg(windows)]
    // SAFETY: wywolania bez wskaznikow; przy wyjsciu przekierowanym do pliku lub potoku uchwyt jest i nic nie ruszamy
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() { AttachConsole(ATTACH_PARENT_PROCESS); }
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn sciezka_bez_przedrostka_windows() {
        assert_eq!(bez_przedrostka(PathBuf::from(r"\\?\C:\modele\a.bryla")), PathBuf::from(r"C:\modele\a.bryla"));
        assert_eq!(bez_przedrostka(PathBuf::from(r"\\?\UNC\serwer\p\a.bryla")), PathBuf::from(r"\\serwer\p\a.bryla"));
        assert_eq!(bez_przedrostka(PathBuf::from("/a/b")), PathBuf::from("/a/b"));
    }

    #[test]
    fn wlasny_proces_dziala() {
        assert!(proces_dziala(std::process::id()));
        assert!(!proces_dziala(u32::MAX - 7));
    }
}
