//! Podprocesy z limitem czasu (#20, 2026-12-14).
//!
//! Serwer MCP i agent z okna uruchamiaja `wedmcad sprawdz/okno/eksport/zadanie` jako osobne procesy.
//! Zwykle `Command::output()` czeka bez konca: zawieszony podproces (np. ukryte okno zrzutu, ktore
//! nie dostaje klatek, albo operacja OpenCASCADE poza zasiegiem straznika cech) blokowal agenta na zawsze,
//! a uzytkownik widzial tylko "Agent pracuje...". Tu po limicie podproces jest zabijany i wraca czytelny blad.

use std::io::Read;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

/// Limit przebudowy i eksportu calego modelu. Straznik w `wedmcad` przerywa jedna cecha po ~65 s,
/// wiec ten limit lapie tylko to, czego straznik nie widzi (zawieszenie poza cecha, bardzo dlugi model).
pub const LIMIT_PRZEBUDOWY: Duration = Duration::from_secs(600);
/// Limit zrzutu z ukrytego okna. Okno samo konczy sie po ~40 s bez klatek ("przekroczono czas");
/// to zapas na przebudowe przed zrzutem.
pub const LIMIT_ZRZUTU: Duration = Duration::from_secs(120);

/// Jak `Command::output()`, ale najwyzej `limit`. Wyjscie i bledy zawsze przechwycone (w serwerze MCP
/// odziedziczone stdout podprocesu zepsuloby rozmowe JSON-RPC na tym samym strumieniu).
pub fn wykonaj(c: &mut Command, limit: Duration) -> Result<Output, String> {
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut dz = c.spawn().map_err(|e| format!("nie można uruchomić {}: {e}", nazwa(c)))?;
    // Czytanie w watkach rownolegle z czekaniem: podproces piszacy wiecej niz bufor potoku (~64 KB)
    // inaczej stanalby na zapisie, a my na czekaniu - zawieszenie bez winy podprocesu.
    let czytaj = |s: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            if let Some(mut s) = s { let _ = s.read_to_end(&mut v); }
            v
        })
    };
    let wy = czytaj(dz.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let bl = czytaj(dz.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let status = czekaj(&mut dz, limit).map_err(|e| format!("{}: {e}", nazwa(c)))?;
    // Watki czytajace konczymy tylko po zwyklym zakonczeniu; po zabiciu potok moze trzymac wnuk procesu.
    Ok(Output { status, stdout: wy.join().unwrap_or_default(), stderr: bl.join().unwrap_or_default() })
}

/// Czeka na podproces najwyzej `limit`; po nim zabija go i zwraca blad.
pub fn czekaj(dz: &mut Child, limit: Duration) -> Result<ExitStatus, String> {
    let koniec = Instant::now() + limit;
    loop {
        match dz.try_wait() {
            Ok(Some(s)) => return Ok(s),
            Ok(None) => {}
            Err(e) => return Err(format!("błąd czekania na podproces: {e}")),
        }
        if Instant::now() >= koniec {
            let _ = dz.kill();
            let _ = dz.wait(); // bez tego zostalby proces-zombie
            return Err(format!("przekroczony limit czasu ({} s) - podproces przerwany", limit.as_secs_f64().round()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Krotki opis polecenia do komunikatu: program i pierwszy argument (np. "wedmcad sprawdz").
fn nazwa(c: &Command) -> String {
    let prog = std::path::Path::new(c.get_program()).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    match c.get_args().next() {
        Some(a) => format!("{prog} {}", a.to_string_lossy()),
        None => prog,
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn zwykle_polecenie_daje_wyjscie_i_bledy() {
        let o = wykonaj(Command::new("sh").args(["-c", "echo wynik; echo uwaga >&2; exit 3"]), Duration::from_secs(10)).unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "wynik\n");
        assert_eq!(String::from_utf8_lossy(&o.stderr), "uwaga\n");
        assert_eq!(o.status.code(), Some(3));
    }

    #[cfg(unix)]
    #[test]
    fn zawieszony_podproces_przerwany_po_limicie() {
        let t = Instant::now();
        let e = wykonaj(&mut Command::new("sleep").arg("30"), Duration::from_millis(300)).unwrap_err();
        assert!(t.elapsed() < Duration::from_secs(5), "czekał {:?}", t.elapsed());
        assert!(e.contains("sleep 30") && e.contains("limit czasu"), "{e}");
    }

    #[cfg(unix)]
    #[test]
    fn duze_wyjscie_nie_blokuje() {
        // 1 MB na stdout - wiecej niz bufor potoku; bez czytania w watkach test by wisial do limitu
        let o = wykonaj(Command::new("head").args(["-c", "1000000", "/dev/zero"]), Duration::from_secs(10)).unwrap();
        assert!(o.status.success());
        assert_eq!(o.stdout.len(), 1_000_000);
    }

    #[cfg(unix)]
    #[test]
    fn brak_programu_to_blad_z_nazwa() {
        let e = wykonaj(&mut Command::new("/nie/ma/takiego"), Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("takiego"), "{e}");
    }
}
