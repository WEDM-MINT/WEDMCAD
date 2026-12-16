//! Zapis pliku modelu `.bryla` (i jego kopii) bez ryzyka uciętego pliku (#11, 2026-12-06).
//! Dlaczego nie zwykle `fs::write`: ono najpierw obcina plik do zera, a potem pisze. Przerwanie w polowie (brak miejsca,
//! awaria, zamkniecie programu, Dysk Google trzymajacy plik) zostawia pusty albo uciety model - a `.bryla` jest jedynym
//! zrodlem prawdy. Tu: caly tekst do pliku tymczasowego w tym samym folderze, potem podmiana (`rename`, niepodzielna
//! w obrebie jednego systemu plikow). Albo jest stary plik, albo caly nowy.
use std::io::Write;
use std::path::{Path, PathBuf};

/// Zapisuje `tresc` do `p` przez plik tymczasowy i podmiane. Dowiazanie symboliczne zostaje - zapis idzie do pliku,
/// na ktory wskazuje. Prawa dostepu starego pliku zostaja.
pub fn zapisz(p: &Path, tresc: impl AsRef<[u8]>) -> Result<(), String> {
    // canonicalize: rename na samym dowiazaniu zastapilby dowiazanie zwyklym plikiem
    let cel: PathBuf = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let nazwa = cel.file_name().map(|n| n.to_string_lossy().to_string()).ok_or_else(|| format!("zła nazwa pliku: {}", p.display()))?;
    // Numer procesu + licznik (#16, 2026-12-09): sam numer procesu nie wystarcza, gdy dwa watki jednego programu
    // zapisuja ten sam plik naraz - pisalyby do jednego pliku tymczasowego.
    static LICZNIK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = LICZNIK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = cel.with_file_name(format!(".{nazwa}.zapis-{}-{n}.tmp", std::process::id()));
    let wynik = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(tresc.as_ref())?;
        f.sync_all()?;
        if let Ok(m) = std::fs::metadata(&cel) {
            let _ = std::fs::set_permissions(&tmp, m.permissions());
        }
        // Windows: antywirus albo inny program potrafi na chwile trzymac plik - kilka prob zamiast bledu od razu
        let mut proba = 0;
        loop {
            match std::fs::rename(&tmp, &cel) {
                Err(_) if cfg!(windows) && proba < 10 => { proba += 1; std::thread::sleep(std::time::Duration::from_millis(50)); }
                w => return w,
            }
        }
    })();
    wynik.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("nie można zapisać {}: {e} (poprzednia wersja pliku została bez zmian)", p.display())
    })
}

/// Jak `zapisz`, ale tylko gdy plik ma dalej tresc `oczekiwany` (te, na ktorej oparto zmiane).
/// Po co (#11): okno sprawdza zmiane w tle ok. 1-2 s; jesli w tym czasie agent (MCP) zapisal model, zwykly zapis
/// okna skasowalby po cichu prace agenta. Wtedy zwracamy blad z wyjasnieniem, plik zostaje.
/// Uwaga: sprawdzenie i podmiana nie sa jedna operacja - okno na ulamek sekundy zostaje; to i tak zamyka wlasciwe okno
/// czasu (cala przebudowa probna).
pub fn zapisz_jesli_bez_zmian(p: &Path, oczekiwany: &str, tresc: &str) -> Result<(), String> {
    let teraz = std::fs::read_to_string(p).unwrap_or_default();
    if teraz != oczekiwany {
        return Err("model zmienił się w międzyczasie (zapisał go agent albo inny program) - Twoja zmiana NIE została zapisana, \
plik ma nowszą wersję; wprowadź zmianę jeszcze raz".into());
    }
    zapisz(p, tresc)
}

/// Nazwa pliku probnego obok modelu `p`, inna przy kazdym wywolaniu (#15, 2026-12-08).
/// Dlaczego nie jedna stala nazwa: okno sprawdza zmiane z historii w watku w tle; druga szybka zmiana startowala
/// drugi watek na tym samym pliku - pierwszy nadpisywal go albo kasowal w trakcie przebudowy drugiej, wiec poprawna
/// zmiana wracala jako bledna. Obok modelu (nie w /tmp), bo `wstaw`/obrazy szukaja plikow wzgledem folderu modelu;
/// koncowka nazwy jak modelu, bo silnik rozpoznaje rodzaj pliku po rozszerzeniu.
pub fn plik_proby(p: &Path, przedrostek: &str) -> PathBuf {
    static LICZNIK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = LICZNIK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nazwa = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    p.with_file_name(format!(".{przedrostek}_{}_{n}_{nazwa}", std::process::id()))
}

#[cfg(test)]
mod testy {
    use super::*;

    fn folder(nazwa: &str) -> PathBuf {
        let k = std::env::temp_dir().join(format!("wedmcad_zapis_{nazwa}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        k
    }

    #[test]
    fn zapis_podmienia_tresc_i_nie_zostawia_tymczasowych() {
        let k = folder("podmiana");
        let p = k.join("m.bryla");
        std::fs::write(&p, "stary\n").unwrap();
        zapisz(&p, "nowy\n").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "nowy\n");
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 1, "plik tymczasowy został w folderze");
        let _ = std::fs::remove_dir_all(&k);
    }

    #[cfg(unix)]
    #[test]
    fn nieudany_zapis_zostawia_stary_plik() {
        use std::os::unix::fs::PermissionsExt;
        let k = folder("blad");
        let p = k.join("m.bryla");
        std::fs::write(&p, "stary\n").unwrap();
        // folder tylko do odczytu - utworzenie pliku tymczasowego musi sie nie udac
        // (nazwa pliku tymczasowego ma licznik od #16, wiec nie da sie go zastawic z gory)
        std::fs::set_permissions(&k, std::fs::Permissions::from_mode(0o555)).unwrap();
        let e = zapisz(&p, "nowy\n").unwrap_err();
        std::fs::set_permissions(&k, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(e.contains("poprzednia wersja"), "{e}");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "stary\n");
        let _ = std::fs::remove_dir_all(&k);
    }

    #[cfg(unix)]
    #[test]
    fn dowiazanie_zostaje_dowiazaniem() {
        let k = folder("dowiazanie");
        let p = k.join("prawdziwy.bryla");
        let d = k.join("skrot.bryla");
        std::fs::write(&p, "stary\n").unwrap();
        std::os::unix::fs::symlink(&p, &d).unwrap();
        zapisz(&d, "nowy\n").unwrap();
        assert!(std::fs::symlink_metadata(&d).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "nowy\n");
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn nie_nadpisuje_zmiany_zrobionej_w_miedzyczasie() {
        let k = folder("miedzyczas");
        let p = k.join("m.bryla");
        std::fs::write(&p, "baza\n").unwrap();
        // okno opiera zmiane na "baza", ale agent zdazyl zapisac swoja wersje
        std::fs::write(&p, "agent\n").unwrap();
        let e = zapisz_jesli_bez_zmian(&p, "baza\n", "okno\n").unwrap_err();
        assert!(e.contains("NIE została zapisana"), "{e}");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "agent\n");
        // bez zmiany w miedzyczasie zapis przechodzi
        zapisz_jesli_bez_zmian(&p, "agent\n", "okno\n").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "okno\n");
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn kazda_proba_ma_wlasny_plik_obok_modelu() {
        let p = Path::new("/x/y/m.bryla");
        let a = plik_proby(p, "proba_okno");
        let b = plik_proby(p, "proba_okno");
        assert_ne!(a, b, "dwie próby na jednym pliku - jedna psuje drugą (#15)");
        for q in [&a, &b] {
            assert_eq!(q.parent(), p.parent());
            let n = q.file_name().unwrap().to_string_lossy();
            assert!(n.starts_with(".proba_okno_") && n.ends_with("_m.bryla"), "{n}");
            assert_eq!(q.extension(), p.extension());
        }
    }
}
