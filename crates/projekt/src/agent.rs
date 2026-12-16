//! Agent uruchamiany z okna (przycisk "Wprowadź zmiany"), tylko z narzedziami serwera MCP WEDMCAD: Claude Code (`claude -p`)
//! albo inny agent wybrany w Ustawieniach, przez ACP (`acp.rs`, #23). Postep (teksty agenta, uzyte narzedzia) trafia do okna.
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Przebieg {
    pub pracuje: bool,
    /// kolejne wpisy: tekst agenta albo "-> narzedzie"
    pub dziennik: Vec<String>,
    pub sesja: Option<String>,
    pub blad: Option<String>,
    /// Agent i model z Ustawien; `sesja_z` = czyja jest rozmowa `sesja` (innego agenta nie da sie wznowic ta sama rozmowa).
    pub wybor: crate::ustawienia::WyborAgenta,
    pub sesja_z: String,
    /// Tekst modelu po ostatniej pracy agenta. Gdy uzytkownik zmienil model w oknie, odpowiedz do wznowionej
    /// rozmowy niesie aktualny model - inaczej agent pracowalby na starej wersji z pamieci i nadpisal reczne zmiany.
    pub znany: Option<String>,
    /// Podglad pracy na zywo (prosba 2026-11-29: dlugie zadanie wygladalo jak zawieszenie): poczatek pracy,
    /// liczba uzytych narzedzi, co agent robi teraz, ile znakow juz napisal w biezacym kroku, ostatni sygnal od agenta.
    pub start: Option<std::time::Instant>,
    pub kroki: u32,
    pub czynnosc: String,
    pub znaki: usize,
    pub sygnal: Option<std::time::Instant>,
}

/// Opis narzedzia MCP po polsku (dziennik i podglad pracy).
pub(crate) fn opis_narzedzia(n: &str) -> &str {
    // Claude: `mcp__wedmcad__stan`, OpenCode: `wedmcad_stan`
    match n.trim_start_matches("mcp__wedmcad__").trim_start_matches("wedmcad_") {
        "otworz" => "otwiera model", "format" => "czyta opis formatu", "stan" => "czyta model",
        "zapisz" => "przepisuje cały model", "popraw" => "zmienia model", "parametr" => "zmienia parametr", "widok" => "ogląda model",
        "cofnij" => "cofa zmianę", "eksport" => "eksportuje", "notatki" => "czyta notatki",
        "notatka" => "odpowiada na notatkę", "rysunek" => "ogląda rysunek", x => x,
    }
}

/// Co agent robi, gdy pisze blok danego rodzaju (z biezacym narzedziem, gdy pisze jego dane).
fn czynnosc_bloku(typ: &str, narz: &str) -> String {
    match typ {
        "thinking" | "redacted_thinking" => "myśli".into(),
        "text" => "pisze wiadomość".into(),
        "tool_use" => match narz.trim_start_matches("mcp__wedmcad__") {
            "zapisz" => "pisze nową wersję modelu".into(),
            "popraw" => "przygotowuje zmianę modelu".into(),
            "parametr" => "przygotowuje zmianę parametru".into(),
            _ => format!("przygotowuje: {}", opis_narzedzia(narz)),
        },
        _ => "pracuje".into(),
    }
}

impl Przebieg {
    /// Agent skonczyl i jego ostatnia wiadomosc jest pytaniem - okno pokazuje, ze czeka na odpowiedz.
    pub fn czeka_na_odpowiedz(&self) -> bool {
        if self.pracuje || self.blad.is_some() { return false; }
        self.dziennik.iter().rev()
            .find(|w| !w.starts_with('·') && w.as_str() != "Agent skończył.")
            .map(|w| !w.starts_with("Ty:") && w.trim_end().ends_with('?'))
            .unwrap_or(false)
    }
}

pub type Wspolny = Arc<Mutex<Przebieg>>;

fn claude() -> PathBuf {
    let dom = crate::system::dom();
    let k = if cfg!(windows) { ".exe" } else { "" };
    for p in [dom.join(format!(".local/bin/claude{k}")), dom.join(format!(".claude/local/claude{k}"))] {
        if p.exists() {
            return p;
        }
    }
    // Windows: instalacja przez npm daje claude.cmd, a samo "claude" znajduje tylko .exe
    if cfg!(windows) { if let Some(p) = crate::system::w_path(&["claude.exe", "claude.cmd"]) { return p; } }
    PathBuf::from("claude")
}

const ZADANIE: &str = "Użytkownik w oknie WEDMCAD wskazał miejsca w modelu i opisał zmiany (notatki). Plik modelu: {PLIK}

Poniżej masz już wszystko na start: opis formatu .bryla, aktualny model z wynikiem przebudowy, notatki i obraz każdej z nich (tak patrzył użytkownik). Model jest już otwarty w serwerze WEDMCAD, a okno użytkownika odświeży się samo - nie wołaj otworz, format, stan ani notatki, tylko od razu działaj:
1. Wprowadź zmiany narzędziem popraw (podmiana tylko zmienianych fragmentów; kilka zmian naraz w jednym wywołaniu) albo parametr. Nie przepisuj całego modelu narzędziem zapisz - przy dużym pliku trwa to minuty. Sprawdź efekt narzędziem widok (np. widok(notatka=NR)), gdy zmiana dotyczy kształtu.
2. Każdą notatkę zamknij narzędziem notatka: stan=zrobione z jednym zdaniem, co zmieniłeś, albo stan=pytanie z krótkim pytaniem, gdy opis jest niejasny albo zmiana jest ryzykowna.
3. Gdy czegoś potrzebujesz od użytkownika (decyzja, wymiar, zgoda), zadaj jedno pytanie na samym końcu ostatniej wiadomości, zakończone znakiem zapytania - okno pokaże wtedy, że czekasz na odpowiedź. Pytania nie chowaj w odpowiedzi do notatki zamkniętej jako zrobione.
Model z rysunku albo PDF (gdy użytkownik o to prosi, a w modelu są wstawione rysunki): obejrzyj rysunek narzędziem rysunek i powiększ wycinki z wymiarami, przekrojami i opisami, aż odczytasz wszystko, czego potrzebujesz. Wymiary bierz z opisów na rysunku; mierz ze skali tylko to, czego rysunek nie podaje, i powiedz potem, co było mierzone. Rzuty (widok z góry, z przodu, z boku, przekroje) połącz w jedną bryłę. Wymiary wpisz jako parametry o czytelnych nazwach, żeby użytkownik mógł je potem zmieniać. Gdy rysunek leży w modelu w skali (opis podaje rogi w mm), ustaw model tak, by pokrywał się z rysunkiem. Rysunek nieczytelny albo niejednoznaczny w ważnym miejscu - zbuduj resztę i zapytaj o to jedno miejsce. Po zbudowaniu sprawdź narzędziem widok, czy model zgadza się z rysunkiem.
Pisz po polsku, krótko, zwykłym tekstem bez formatowania (bez gwiazdek, nagłówków, tabel), bez żargonu - użytkownik nie jest programistą. Wymiary w mm.
Twoje wiadomości widać w oknie programu; użytkownik może Ci tam odpisać.";

/// Bloki tresci z `wedmcad zadanie` (format, model, notatki z obrazami).
fn pakiet(wedmcad: &Path, model: &Path, z_formatem: bool) -> Result<Vec<serde_json::Value>, String> {
    let mut c = crate::system::polecenie(wedmcad);
    c.arg("zadanie").arg(model).stdin(Stdio::null());
    if !z_formatem { c.arg("--bez-formatu"); }
    // limit (#20): zawieszone `wedmcad zadanie` blokowaloby przycisk agenta bez konca
    let o = crate::proces::wykonaj(&mut c, crate::proces::LIMIT_PRZEBUDOWY + crate::proces::LIMIT_ZRZUTU)
        .map_err(|e| format!("nie można przygotować zadania: {e}"))?;
    match serde_json::from_slice::<serde_json::Value>(&o.stdout) {
        Ok(serde_json::Value::Array(v)) => Ok(v),
        _ => Err(format!("nie można przygotować zadania: {}", String::from_utf8_lossy(&o.stderr).trim())),
    }
}

/// Uruchamia agenta w tle. `wedmcad` - sciezka programu (serwer MCP).
/// `wiadomosc` = odpowiedz uzytkownika wpisana w oknie (None = przycisk "Wprowadź zmiany").
pub fn uruchom(stan: &Wspolny, model: &Path, wedmcad: &Path, wiadomosc: Option<String>) { uruchom_z(stan, model, wedmcad, wiadomosc, None) }

/// Jak `uruchom`, z opisem zaznaczenia w oknie: (krotko - do rozmowy w oknie, pelny - dla agenta).
/// Dzieki temu "wybrane krawedzie", "zaznaczona sciana" w wiadomosci znacza dla agenta konkretne elementy.
pub fn uruchom_z(stan: &Wspolny, model: &Path, wedmcad: &Path, wiadomosc: Option<String>, zaznaczenie: Option<(String, String)>) {
    let dopisek = zaznaczenie.as_ref().map(|z| format!("\n\n{}", z.1)).unwrap_or_default();
    {
        let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
        if s.pracuje {
            return;
        }
        s.pracuje = true;
        s.blad = None;
        let teraz = std::time::Instant::now();
        s.start = Some(teraz);
        s.sygnal = Some(teraz);
        s.kroki = 0;
        s.znaki = 0;
        s.czynnosc = "uruchamia się".into();
        match &wiadomosc {
            Some(w) => s.dziennik.push(match &zaznaczenie { Some((k, _)) => format!("Ty: {w}  [zaznaczone: {k}]"), None => format!("Ty: {w}") }),
            None => s.dziennik.push("Agent zaczyna pracę...".into()),
        }
    }
    let stan = stan.clone();
    let model = model.to_path_buf();
    let wedmcad = wedmcad.to_path_buf();
    std::thread::spawn(move || {
        let (wybor, sesja, znany) = {
            let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
            if s.sesja_z != s.wybor.program { s.sesja = None; s.sesja_z = s.wybor.program.clone(); }
            (s.wybor.clone(), s.sesja.clone(), s.znany.clone())
        };
        let zmieniony = std::fs::read_to_string(&model).ok() != znany;
        let mcp = serde_json::json!({"mcpServers": {"wedmcad": {"command": wedmcad.to_string_lossy(), "args": ["mcp", model.to_string_lossy()]}}}).to_string();
        // (#25) Windows: JSON w argumencie psuje sie na cudzyslowach, gdy claude to skrypt .cmd - wtedy przez plik
        #[cfg(windows)]
        let mcp = {
            let k = crate::system::podreczne();
            let p = k.join(format!("mcp-{}.json", std::process::id()));
            match std::fs::create_dir_all(&k).and_then(|_| std::fs::write(&p, &mcp)) { Ok(()) => p.to_string_lossy().to_string(), Err(_) => mcp }
        };
        let tekst = |t: String| serde_json::json!({"type": "text", "text": t});
        // pierwsza wiadomosc niesie od razu format, model i obrazy notatek - agent nie traci rund na czytanie
        // `nowa` = agent nie pamieta rozmowy
        let uloz = |nowa: bool| match (&wiadomosc, sesja.as_ref().filter(|_| !nowa)) {
            (Some(w), Some(_)) if !zmieniony => Ok(vec![tekst(format!("Użytkownik odpisał w oknie WEDMCAD: {w}{dopisek}"))]),
            (Some(w), Some(_)) => pakiet(&wedmcad, &model, false).map(|p| {
                let mut v = vec![tekst(format!("Użytkownik odpisał w oknie WEDMCAD: {w}{dopisek}\n\n\
Uwaga: od Twojej ostatniej pracy użytkownik zmienił model w oknie. Poniżej AKTUALNY model - pracuj wyłącznie na nim \
i zachowaj zmiany użytkownika; wersja, którą pamiętasz, jest nieaktualna."))];
                v.extend(p);
                v
            }),
            (w, s) => pakiet(&wedmcad, &model, s.is_none()).map(|p| {
                let mut z = ZADANIE.replace("{PLIK}", &model.to_string_lossy());
                if let Some(w) = w {
                    z.push_str(&format!("\n\nUżytkownik napisał w oknie: {w}\nJeśli nie ma notatek do zrobienia, zrób to, o co prosi."));
                }
                z.push_str(&dopisek);
                let mut v = vec![tekst(z)];
                v.extend(p);
                v
            }),
        };
        if wybor.program != crate::agenci::CLAUDE {
            let katalog = model.parent().unwrap_or(Path::new(".")).to_path_buf();
            let wynik = crate::agenci::polecenie_acp(&wybor.program)
                .and_then(|c| crate::acp::pracuj(&stan, c, &wybor.model, sesja.clone(), &katalog, &wedmcad, &model, uloz));
            let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
            s.blad = wynik.err();
            zakoncz(&mut s, &model);
            return;
        }
        let tresc = match uloz(sesja.is_none()) {
            Ok(t) => t,
            Err(e) => {
                let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
                s.pracuje = false;
                s.blad = Some(e);
                return;
            }
        };
        let wejscie = serde_json::json!({"type": "user", "message": {"role": "user", "content": tresc}}).to_string();
        let mut c = crate::system::polecenie(claude());
        c.arg("-p")
            .args(["--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages"])
            .args(["--mcp-config", &mcp, "--strict-mcp-config"])
            .args(["--allowedTools", "mcp__wedmcad"])
            .args(["--disallowedTools", "Bash", "Edit", "Write", "NotebookEdit", "WebFetch", "WebSearch", "Agent"])
            .current_dir(model.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if !wybor.model.is_empty() { c.args(["--model", &wybor.model]); }
        if let Some(s) = sesja {
            c.args(["--resume", &s]);
        }
        let mut dziecko = match c.spawn() {
            Ok(d) => d,
            Err(e) => {
                let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
                s.pracuje = false;
                s.blad = Some(format!("nie można uruchomić Claude Code: {e}"));
                return;
            }
        };
        if let Some(mut we) = dziecko.stdin.take() {
            use std::io::Write;
            let _ = writeln!(we, "{wejscie}");
            // zamkniecie wejscia = koniec wiadomosci; agent konczy po odpowiedzi
        }
        // bledy czytane rownolegle, zeby pelny bufor stderr nie zatrzymal agenta
        let bledy_watek = dziecko.stderr.take().map(|mut e| std::thread::spawn(move || {
            use std::io::Read;
            let mut t = String::new();
            let _ = e.read_to_string(&mut t);
            t
        }));
        let wyj = dziecko.stdout.take().unwrap();
        for linia in BufReader::new(wyj).lines().map_while(Result::ok) {
            let v: serde_json::Value = match serde_json::from_str(&linia) { Ok(v) => v, Err(_) => continue };
            let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
            s.sygnal = Some(std::time::Instant::now());
            match v["type"].as_str() {
                // fragmenty odpowiedzi w trakcie pisania (--include-partial-messages): co robi teraz i ile napisal
                Some("stream_event") => {
                    let e = &v["event"];
                    match e["type"].as_str() {
                        Some("message_start") => { s.czynnosc = "myśli".into(); s.znaki = 0; }
                        Some("content_block_start") => {
                            let b = &e["content_block"];
                            s.czynnosc = czynnosc_bloku(b["type"].as_str().unwrap_or(""), b["name"].as_str().unwrap_or(""));
                            s.znaki = 0;
                        }
                        Some("content_block_delta") => {
                            let d = &e["delta"];
                            let t = ["text", "thinking", "partial_json"].iter().find_map(|k| d[*k].as_str()).unwrap_or("");
                            s.znaki += t.chars().count();
                        }
                        _ => {}
                    }
                }
                // wynik narzedzia wrocil - agent ocenia go i decyduje dalej
                Some("user") => { s.czynnosc = "sprawdza wynik".into(); s.znaki = 0; }
                Some("system") => {
                    if let Some(id) = v["session_id"].as_str() {
                        s.sesja = Some(id.to_string());
                    }
                }
                Some("assistant") => {
                    for c in v["message"]["content"].as_array().cloned().unwrap_or_default() {
                        match c["type"].as_str() {
                            Some("text") => {
                                let t = c["text"].as_str().unwrap_or("").replace("**", "").replace("__", "").trim().to_string();
                                if !t.is_empty() { s.dziennik.push(t); }
                            }
                            Some("tool_use") => {
                                let opis = opis_narzedzia(c["name"].as_str().unwrap_or("")).to_string();
                                s.dziennik.push(format!("· {opis}"));
                                s.kroki += 1;
                                s.czynnosc = format!("{opis} - czeka na wynik");
                                s.znaki = 0;
                            }
                            _ => {}
                        }
                    }
                }
                Some("result") => {
                    if v["is_error"].as_bool().unwrap_or(false) {
                        s.blad = Some(v["result"].as_str().unwrap_or("agent zakończył się błędem").to_string());
                    }
                }
                _ => {}
            }
        }
        let status = dziecko.wait();
        let bl = bledy_watek.and_then(|w| w.join().ok()).unwrap_or_default();
        let mut s = stan.lock().unwrap_or_else(|e| e.into_inner());
        if !status.map(|x| x.success()).unwrap_or(false) && s.blad.is_none() {
            s.blad = Some(format!("agent przerwany. {}", bl.lines().last().unwrap_or("")));
        }
        zakoncz(&mut s, &model);
    });
}

/// Wspolne zakonczenie pracy kazdego agenta: zapamietana wersja modelu i skrocony dziennik.
fn zakoncz(s: &mut Przebieg, model: &Path) {
    s.pracuje = false;
    s.znany = std::fs::read_to_string(model).ok();
    s.dziennik.push("Agent skończył.".into());
    if s.dziennik.len() > 200 {
        let n = s.dziennik.len() - 200;
        s.dziennik.drain(..n);
    }
}
