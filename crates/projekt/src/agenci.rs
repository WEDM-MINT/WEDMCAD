//! Agenci AI (dowolny model jezykowy), ktorzy moga pracowac z WEDMCAD przez serwer MCP `wedmcad mcp`
//! (prosba uzytkownika 29.11: wybor dowolnego modelu w przyszlosci). Tu: lista znanych programow agentow,
//! czy sa zainstalowane, czy maja juz WEDMCAD w konfiguracji, podlaczenie (wpis serwera MCP do ich konfiguracji)
//! i plik instrukcji w katalogu modeli (`AGENTS.md` + kopie pod nazwami, ktore czytaja poszczegolne programy).
//! Tresc instrukcji sklada `apps/wedmcad` (zna liste narzedzi MCP), tu tylko zapis.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Sposob wpisania serwera MCP do konfiguracji agenta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Konfiguracja {
    /// `~/.claude.json` (`claude mcp add -s user`)
    Claude,
    /// `~/.codex/config.toml`, sekcja `[mcp_servers.wedmcad]`
    Codex,
    /// `~/.gemini/settings.json`, `mcpServers.wedmcad`
    Gemini,
    /// `~/.config/opencode/opencode.json`, `mcp.wedmcad`
    OpenCode,
}

pub struct ZnanyAgent {
    pub nazwa: &'static str,
    /// polecenie w PATH
    pub polecenie: &'static str,
    pub konfiguracja: Konfiguracja,
    /// argumenty uruchamiajace rozmowe ACP; None = nie w oknie rozmowy (Claude ma wlasna droge, `agent.rs`)
    pub acp: Option<&'static [&'static str]>,
    /// argumenty logowania w terminalu
    pub logowanie: &'static [&'static str],
    /// modele znane z gory (identyfikator, nazwa); agenci ACP podaja swoje sami
    pub modele: &'static [(&'static str, &'static str)],
}

/// Agent domyslny, obslugiwany bez ACP.
pub const CLAUDE: &str = "claude";

pub const ZNANI: &[ZnanyAgent] = &[
    ZnanyAgent { nazwa: "Claude Code", polecenie: "claude", konfiguracja: Konfiguracja::Claude, acp: None, logowanie: &["auth", "login"],
        // skroty Claude Code: zawsze najnowsza wersja, wiec lista sie nie starzeje
        modele: &[("fable", "Fable"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")] },
    ZnanyAgent { nazwa: "Codex CLI (ChatGPT)", polecenie: "codex", konfiguracja: Konfiguracja::Codex, acp: None, logowanie: &[], modele: &[] },
    // bez ACP celowo (#23): warunki Google zabraniaja uzywania logowania Gemini CLI w obcych programach (grozi blokada konta)
    ZnanyAgent { nazwa: "Gemini CLI (Google)", polecenie: "gemini", konfiguracja: Konfiguracja::Gemini, acp: None, logowanie: &[], modele: &[] },
    ZnanyAgent { nazwa: "OpenCode (dowolny model, też lokalny)", polecenie: "opencode", konfiguracja: Konfiguracja::OpenCode, acp: Some(&["acp"]), logowanie: &["auth", "login"], modele: &[] },
];

/// Nazwy pliku instrukcji, ktore programy agentow czytaja same z folderu, w ktorym je uruchomiono.
/// (bez CLAUDE.md: Claude Code dostaje to samo z serwera MCP, a agent okna pracuje w katalogu modeli - opis bylby dwa razy)
pub const PLIKI_INSTRUKCJI: &[&str] = &["AGENTS.md", "GEMINI.md"];

use crate::system::{dom, polecenie};

/// Pelna sciezka programu agenta (PATH oraz `~/.local/bin`), None = niezainstalowany.
pub fn zainstalowany(a: &ZnanyAgent) -> Option<PathBuf> {
    let mut katalogi: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    katalogi.push(dom().join(".local/bin"));
    if cfg!(windows) { katalogi.push(folder_opencode()); }
    // Windows: instalator daje .exe, npm skrypt .cmd (plik bez rozszerzenia obok niego to skrypt dla Linuksa)
    let nazwy = if cfg!(windows) { vec![format!("{}.exe", a.polecenie), format!("{}.cmd", a.polecenie)] } else { vec![a.polecenie.to_string()] };
    katalogi.into_iter().flat_map(|k| nazwy.iter().map(move |n| k.join(n)).collect::<Vec<_>>()).find(|p| p.is_file())
}

/// Windows: OpenCode nie ma instalatora wiersza polecen, wiec program rozpakowuje go sam. Folder wspolny dla WEDMCAD i WEDMPCB
/// (%LOCALAPPDATA%\WEDM), zeby nie pobierac go dwa razy.
fn folder_opencode() -> PathBuf { crate::system::podreczne().with_file_name("WEDM").join("opencode") }

/// Jakim kontem mozna sie zalogowac (podpowiedz przy agencie, ktorego jeszcze nie ma).
pub fn jakie_konto(a: &ZnanyAgent) -> &'static str {
    match a.polecenie {
        CLAUDE => "konto Claude, także przez Google lub e-mail",
        "opencode" => "ChatGPT, GitHub Copilot, Google AI Ultra, klucze API",
        _ => "",
    }
}

/// Skrypt PowerShell: pobranie agenta od producenta i od razu logowanie (#25, 2026-12-16; uzytkownik: "powinienem moc wskazac
/// llm do ktorego sie loguje"). Bez cudzyslowow podwojnych - caly tekst idzie jako jeden argument polecenia.
#[cfg_attr(not(windows), allow(dead_code))]
fn skrypt_instalacji(a: &ZnanyAgent) -> Option<String> {
    let srodek = match a.polecenie {
        CLAUDE => "irm https://claude.ai/install.ps1 | iex; $p = Join-Path $env:USERPROFILE '.local\\bin\\claude.exe'".to_string(),
        // tar i .NET zamiast Expand-Archive i Get-FileHash: tamte sa skryptami, a Windows domyslnie blokuje skrypty
        // suma kontrolna z GitHuba: uszkodzony albo podmieniony plik nie zostanie uruchomiony
        "opencode" => format!("$k = '{}'; $z = Join-Path $env:TEMP 'opencode-wedmcad.zip'; \
$w = irm https://api.github.com/repos/anomalyco/opencode/releases/latest; \
$n = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') {{ 'opencode-windows-arm64.zip' }} else {{ 'opencode-windows-x64-baseline.zip' }}; \
$f = $w.assets | Where-Object {{ $_.name -eq $n }}; if (-not $f) {{ throw 'Nie znaleziono pliku OpenCode dla Windowsa' }}; \
iwr $f.browser_download_url -OutFile $z -UseBasicParsing; \
if (('sha256:' + [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($z))).Replace('-', '')) -ne $f.digest) {{ throw 'Pobrany plik jest uszkodzony' }}; \
New-Item -ItemType Directory -Force $k | Out-Null; tar.exe -xf $z -C $k; Remove-Item $z; $p = Join-Path $k 'opencode.exe'", folder_opencode().display().to_string().replace('\'', "''")),
        _ => return None,
    };
    let logowanie = a.logowanie.join(" ");
    Some(format!("$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
try {{ Write-Host 'Pobieram {n}, to moze potrwac kilka minut...'; {srodek}; if (-not (Test-Path $p)) {{ throw 'Instalacja sie nie udala' }}; \
Write-Host 'Teraz zaloguj sie na swoje konto.'; & $p {logowanie}; Write-Host 'Mozesz wrocic do WEDMCAD.' }} \
catch {{ Write-Host $_ -ForegroundColor Red }}; Read-Host 'Nacisnij Enter, aby zamknac'", n = a.nazwa.split(" (").next().unwrap_or(a.nazwa)))
}

/// Instaluje agenta i otwiera logowanie w osobnym oknie konsoli. Tylko Windows; na Linuksie instaluje uzytkownik.
#[cfg(windows)]
pub fn zainstaluj_i_zaloguj(a: &ZnanyAgent) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let s = skrypt_instalacji(a).ok_or_else(|| format!("{}: brak instalatora", a.nazwa))?;
    std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", &s]).creation_flags(0x10).spawn().map(|_| ())
        .map_err(|e| format!("nie można uruchomić instalacji: {e}"))
}
#[cfg(not(windows))]
pub fn zainstaluj_i_zaloguj(a: &ZnanyAgent) -> Result<(), String> { Err(format!("zainstaluj {} według instrukcji na stronie programu", a.nazwa)) }

/// Agenci do wyboru w oknie rozmowy. Tylko tacy, ktorych blokada polecen systemowych jest sprawdzona (#23).
pub fn do_okna() -> impl Iterator<Item = &'static ZnanyAgent> { ZNANI.iter().filter(|a| a.polecenie == CLAUDE || a.acp.is_some()) }

/// Uruchomienie agenta w trybie ACP, z ograniczeniem do narzedzi WEDMCAD.
pub fn polecenie_acp(program: &str) -> Result<std::process::Command, String> {
    let a = ZNANI.iter().find(|a| a.polecenie == program).ok_or_else(|| format!("nieznany agent: {program} (wybierz innego w Ustawieniach)"))?;
    let arg = a.acp.ok_or_else(|| format!("{} nie działa w oknie rozmowy", a.nazwa))?;
    let exe = zainstalowany(a).ok_or_else(|| format!("{} nie jest zainstalowany", a.nazwa))?;
    let mut c = polecenie(exe);
    c.args(arg).envs(crate::acp::srodowisko(program));
    Ok(c)
}

/// Logowanie w terminalu - hasla i klucze widzi tylko program agenta.
pub fn zaloguj(a: &ZnanyAgent) -> Result<(), String> {
    let exe = zainstalowany(a).ok_or_else(|| format!("{} nie jest zainstalowany", a.nazwa))?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_CONSOLE: logowanie w osobnym oknie konsoli
        return std::process::Command::new(&exe).args(a.logowanie).creation_flags(0x10).spawn().map(|_| ())
            .map_err(|e| format!("nie można otworzyć logowania: {e}; zaloguj się poleceniem: {} {}", a.polecenie, a.logowanie.join(" ")));
    }
    #[cfg(not(windows))]
    for t in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
        let mut c = std::process::Command::new(t);
        c.arg(if t == "gnome-terminal" { "--" } else { "-e" });
        // xfce4-terminal (pod x-terminal-emulator na Mint) bierze po -e jedno polecenie, reszta - osobne argumenty; wrapper Debiana przyjmuje osobne
        if c.arg(&exe).args(a.logowanie).stdin(std::process::Stdio::null()).spawn().is_ok() { return Ok(()); }
    }
    #[cfg(not(windows))]
    Err(format!("nie znaleziono terminala; zaloguj się poleceniem: {} {}", a.polecenie, a.logowanie.join(" ")))
}

fn plik_konfiguracji(k: Konfiguracja) -> PathBuf {
    match k {
        Konfiguracja::Claude => dom().join(".claude.json"),
        Konfiguracja::Codex => dom().join(".codex/config.toml"),
        Konfiguracja::Gemini => dom().join(".gemini/settings.json"),
        Konfiguracja::OpenCode => dom().join(".config/opencode/opencode.json"),
    }
}

fn czytaj_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))
}

/// Czy konfiguracja agenta ma juz serwer `wedmcad`.
pub fn podlaczony(a: &ZnanyAgent) -> bool {
    let p = plik_konfiguracji(a.konfiguracja);
    match a.konfiguracja {
        Konfiguracja::Claude | Konfiguracja::Gemini => !czytaj_json(&p)["mcpServers"]["wedmcad"].is_null(),
        Konfiguracja::OpenCode => !czytaj_json(&p)["mcp"]["wedmcad"].is_null(),
        Konfiguracja::Codex => std::fs::read_to_string(&p).map(|t| t.contains("[mcp_servers.wedmcad]")).unwrap_or(false),
    }
}

/// Zapis pliku konfiguracji z kopia poprzedniej wersji obok (`.przed-wedmcad`), zeby dalo sie cofnac.
fn zapisz_z_kopia(p: &Path, tresc: &str) -> Result<(), String> {
    if let Some(k) = p.parent() { std::fs::create_dir_all(k).map_err(|e| e.to_string())?; }
    if p.exists() {
        let kopia = p.with_extension(format!("{}.przed-wedmcad", p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()));
        if !kopia.exists() { std::fs::copy(p, &kopia).map_err(|e| format!("kopia {}: {e}", p.display()))?; }
    }
    crate::zapis::zapisz(p, tresc)
}

/// Dopisuje wpis `wedmcad` w sekcji `sekcja` pliku JSON; reszta pliku zostaje.
/// Nieczytelnego pliku nie ruszamy (#22, 2026-12-15): dawniej liczyl sie jako pusty i zapis kasowal cudza konfiguracje
/// (OpenCode i Gemini dopuszczaja w niej komentarze, ktorych zwykly odczyt JSON nie przyjmuje).
fn dopisz_do_json(p: &Path, sekcja: &str, wpis: Value) -> Result<(), String> {
    let t = match std::fs::read_to_string(p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("nie można odczytać {}: {e}", p.display())),
    };
    let mut v: Value = if t.trim().is_empty() { json!({}) } else {
        serde_json::from_str(&t).map_err(|e| format!("{}: nie da się odczytać ({e}); plik zostaje bez zmian, wpis serwera wedmcad trzeba dodać ręcznie", p.display()))?
    };
    // sekcja innego rodzaju niz obiekt: wpis przez [] zakonczylby program awaria
    if !v.is_object() || !(v[sekcja].is_null() || v[sekcja].is_object()) {
        return Err(format!("{}: nieznany układ pliku (sekcja {sekcja}); plik zostaje bez zmian", p.display()));
    }
    v[sekcja]["wedmcad"] = wpis;
    zapisz_z_kopia(p, &serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?)
}

/// Wpisuje serwer MCP WEDMCAD (`program mcp`) do konfiguracji agenta. Istniejace wpisy innych serwerow zostaja.
pub fn podlacz(a: &ZnanyAgent, program: &Path) -> Result<(), String> {
    if podlaczony(a) { return Ok(()); }
    let prog = program.display().to_string();
    let p = plik_konfiguracji(a.konfiguracja);
    match a.konfiguracja {
        Konfiguracja::Claude => {
            // przez sam program (plik ~/.claude.json zmienia tez dzialajacy Claude Code)
            let exe = zainstalowany(a).ok_or("Claude Code nie jest zainstalowany")?;
            let o = polecenie(exe).args(["mcp", "add", "-s", "user", "wedmcad", "--", &prog, "mcp"])
                .stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
            if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()); }
        }
        Konfiguracja::Gemini => {
            dopisz_do_json(&p, "mcpServers", json!({"command": prog, "args": ["mcp"]}))?;
        }
        Konfiguracja::OpenCode => {
            dopisz_do_json(&p, "mcp", json!({"type": "local", "command": [prog, "mcp"], "enabled": true}))?;
        }
        Konfiguracja::Codex => {
            let mut t = match std::fs::read_to_string(&p) {
                Ok(t) => t,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(format!("nie można odczytać {}: {e}", p.display())),
            };
            if !t.is_empty() && !t.ends_with('\n') { t.push('\n'); }
            t += &format!("\n[mcp_servers.wedmcad]\ncommand = {:?}\nargs = [\"mcp\"]\n", prog);
            zapisz_z_kopia(&p, &t)?;
        }
    }
    Ok(())
}

/// Zapisuje plik instrukcji pod wszystkimi nazwami z `PLIKI_INSTRUKCJI` w katalogu modeli.
pub fn zapisz_instrukcje(tresc: &str) -> Result<PathBuf, String> {
    let k = crate::miejsca::katalog_modeli();
    std::fs::create_dir_all(&k).map_err(|e| e.to_string())?;
    for n in PLIKI_INSTRUKCJI {
        std::fs::write(k.join(n), tresc).map_err(|e| format!("zapis {n}: {e}"))?;
    }
    Ok(k.join(PLIKI_INSTRUKCJI[0]))
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn skrypt_instalacji_dla_agentow_okna() {
        for a in do_okna() {
            let s = skrypt_instalacji(a).expect(a.nazwa);
            assert!(!s.contains('"') && !s.contains('\n'), "{s}");
            assert!(s.contains(&format!("& $p {}", a.logowanie.join(" "))) && !jakie_konto(a).is_empty());
            assert_eq!(s.matches('{').count(), s.matches('}').count());
        }
    }

    /// #22: podlaczenie WEDMCAD nie moze skasowac cudzej konfiguracji.
    #[test]
    fn wpis_serwera_zostawia_reszte_i_nie_rusza_nieczytelnego_pliku() {
        let d = std::env::temp_dir().join(format!("wedmcad_agenci_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("settings.json");
        dopisz_do_json(&p, "mcpServers", json!({"command": "a"})).unwrap();
        std::fs::write(&p, r#"{"motyw": "ciemny", "mcpServers": {"inny": {"command": "x"}}}"#).unwrap();
        dopisz_do_json(&p, "mcpServers", json!({"command": "a"})).unwrap();
        let v = czytaj_json(&p);
        assert_eq!((v["motyw"].as_str(), v["mcpServers"]["inny"]["command"].as_str(), v["mcpServers"]["wedmcad"]["command"].as_str()), (Some("ciemny"), Some("x"), Some("a")));
        for nieczytelny in ["{ // komentarz\n \"motyw\": \"ciemny\" }", "[1, 2]", r#"{"mcpServers": [1]}"#] {
            std::fs::write(&p, nieczytelny).unwrap();
            assert!(dopisz_do_json(&p, "mcpServers", json!({})).is_err());
            assert_eq!(std::fs::read_to_string(&p).unwrap(), nieczytelny);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
