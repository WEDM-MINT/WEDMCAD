//! Serwer MCP (stdio, JSON-RPC 2.0, jedna wiadomosc w linii) dla agenta.
//! Kanalem miedzy agentem a oknem jest plik `.bryla`: serwer go zmienia, okno przeladowuje sie samo po zapisie.
//! Kazda przebudowa idzie w osobnym procesie (`wedmcad sprawdz`), wiec awaria OpenCASCADE nie wywraca serwera.

use projekt::miejsca::{katalog_modeli, ostatni, zapamietaj_ostatni};
use projekt::notatki::{Notatki, Stan};
use projekt::proces;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FORMAT: &str = include_str!("../../../docs/FORMAT.md");

const INSTRUKCJA: &str = "WEDMCAD - parametryczny CAD 3D. Model to plik tekstowy .bryla (parametry ze wzorami, szkice, cechy po kolei). \
Zacznij od `otworz` (nazwa pliku w katalogu modeli, okno pokaże model użytkownikowi), przed pierwszym modelem przeczytaj `format`. \
Model zmieniasz narzędziem `popraw` (podmiana fragmentów tekstu - zwykła droga, szybka), `parametr` albo `zapisz` (cały tekst - tylko dla nowego modelu lub przebudowy większości pliku, bo przepisanie dużego pliku trwa minuty); plik zapisuje się tylko, gdy model przebuduje się bez błędu. Po zmianie raport pokazuje tylko to, co się zmieniło. \
Nowe kroki dopisuj na końcu pliku: użytkownik widzi historię jako listę w kolejności pliku i kroki wstawione w środek go mylą; w środek tylko wtedy, gdy kolejność tego wymaga - powiedz wtedy, gdzie wstawiłeś. Wygląd sprawdzaj narzędziem `widok`. Użytkownik zostawia w oknie notatki na elementach (`notatki`); po zmianie zamknij każdą narzędziem `notatka`. Jednostki: mm. Krawędzie i ściany wskazuj regułami, nie numerami.";

/// Instrukcja dla dowolnego agenta AI (plik `AGENTS.md`/`CLAUDE.md`/`GEMINI.md` w katalogu modeli):
/// zasady, narzedzia MCP (z tej samej listy, ktora dostaje agent), polecenia programu i pelny opis jezyka.
pub fn instrukcja_md(pomoc: &str) -> String {
    let mut t = String::from("# WEDMCAD - instrukcja dla agenta AI

");
    t += "Plik generuje program (`wedmcad podlacz`); nie edytuj go ręcznie - zmiany przepadną przy następnym podłączeniu.

";
    t += "## Jak pracować

";
    t += INSTRUKCJA;
    t += "

Najlepiej przez serwer MCP `wedmcad` (polecenie: `wedmcad mcp`, stdio). Okno WEDMCAD odświeża model samo, gdy plik się zmieni.
";
    t += "Bez MCP: te same rzeczy dają polecenia programu (niżej) - model zmieniaj w pliku `.bryla`, potem `wedmcad sprawdz`.

";
    t += "## Narzędzia MCP

";
    for n in narzedzia().as_array().cloned().unwrap_or_default() {
        t += &format!("- `{}` - {}
", n["name"].as_str().unwrap_or(""), n["description"].as_str().unwrap_or(""));
    }
    t += "
## Polecenia programu

```
";
    t += pomoc.trim();
    t += "
```

";
    t += FORMAT;
    t
}

struct Serwer {
    exe: PathBuf,
    plik: Option<PathBuf>,
    /// Tekst modelu, ktory agent ostatnio widzial (start, otworz, stan, wlasny zapis). `zapisz` z innej wersji pliku
    /// (uzytkownik zmienil model w oknie w miedzyczasie) jest odrzucany, zeby nie nadpisac recznych zmian.
    znany: Option<String>,
    /// (tekst pliku, raport jego przebudowy) - do krotkiego raportu po zmianie: tylko roznice.
    raport: Option<(String, String)>,
}

fn tekst(t: impl Into<String>) -> Value {
    json!({"content": [{"type": "text", "text": t.into()}]})
}
fn blad(t: impl Into<String>) -> Value {
    json!({"content": [{"type": "text", "text": t.into()}], "isError": true})
}

fn narzedzia() -> Value {
    let pusty = json!({"type": "object", "properties": {}});
    json!([
        {"name": "otworz", "description": "Otwiera (albo zakłada pusty) plik modelu .bryla i pokazuje go w oknie WEDMCAD. Ścieżka względna = w katalogu modeli użytkownika. Bez rozszerzenia dopisuje .bryla.",
         "inputSchema": {"type": "object", "properties": {"plik": {"type": "string"}, "okno": {"type": "boolean", "description": "czy otworzyć okno (domyślnie tak)"}}, "required": ["plik"]}},
        {"name": "format", "description": "Opis języka pliku .bryla (parametry, szkice, cechy, reguły wyboru krawędzi). Przeczytaj przed pierwszym modelem.", "inputSchema": pusty},
        {"name": "stan", "description": "Tekst modelu z numerami linii i raport przebudowy: każda cecha OK/BŁĄD, parametry, bryły (objętość, pole, środek masy, obwiednia).", "inputSchema": pusty},
        {"name": "popraw", "description": "Zwykła droga zmiany modelu: podmienia fragmenty tekstu (jak edycja w edytorze) i przebudowuje. Każdy `stary` musi wystąpić w modelu dokładnie raz, co do znaku (bez numerów linii z podglądu). Nowe kroki: `stary` = ostatnia linia, `nowy` = ta linia + nowe kroki. Plik zmienia się tylko, gdy model jest bez błędów. Odpowiedź pokazuje tylko zmienione parametry, cechy i bryły.",
         "inputSchema": {"type": "object", "properties": {"zmiany": {"type": "array", "items": {"type": "object", "properties": {"stary": {"type": "string"}, "nowy": {"type": "string"}}, "required": ["stary", "nowy"]}}}, "required": ["zmiany"]}},
        {"name": "zapisz", "description": "Zastępuje cały tekst modelu (tylko nowy model albo przebudowa większości pliku - przy drobnych zmianach używaj popraw, bo przepisanie dużego pliku trwa minuty) i przebudowuje. Plik zmienia się tylko, gdy model jest bez błędów (inaczej zwraca błędy, plik zostaje). Poprzednia wersja trafia do historii (cofnij).",
         "inputSchema": {"type": "object", "properties": {"tekst": {"type": "string"}}, "required": ["tekst"]}},
        {"name": "parametr", "description": "Zmienia wyrażenie parametru (np. wysokosc = 35, L = 30 m, h = L/20) i przebudowuje; przy błędzie plik zostaje bez zmian.",
         "inputSchema": {"type": "object", "properties": {"nazwa": {"type": "string"}, "wartosc": {"type": "string"}}, "required": ["nazwa", "wartosc"]}},
        {"name": "widok", "description": "Obraz PNG modelu (sprawdzenie wyglądu), z numerami notatek użytkownika. kierunek: izo (domyślnie), gora, dol, przod, tyl, lewy, prawy; albo notatka=NR - tak, jak patrzył użytkownik, pisząc tę notatkę.",
         "inputSchema": {"type": "object", "properties": {"kierunek": {"type": "string"}, "notatka": {"type": "integer"}}}},
        {"name": "notatki", "description": "Notatki użytkownika z okna: wskazane miejsce w modelu (punkt, normalna ściany, bryła) i opis zmiany. Pokazuje notatki do zrobienia (stan w_toku/otwarta); wszystkie=true pokazuje też zamknięte.",
         "inputSchema": {"type": "object", "properties": {"wszystkie": {"type": "boolean"}}}},
        {"name": "notatka", "description": "Zamyka notatkę: stan=zrobione + jedno zdanie, co zmieniono; albo stan=pytanie + krótkie pytanie do użytkownika. Odpowiedź widać w oknie przy notatce.",
         "inputSchema": {"type": "object", "properties": {"nr": {"type": "integer"}, "stan": {"type": "string", "enum": ["zrobione", "pytanie"]}, "odpowiedz": {"type": "string"}}, "required": ["nr", "stan", "odpowiedz"]}},
        {"name": "rysunek", "description": "Rysunki, zdjęcia i strony PDF wstawione przez użytkownika do widoku (podkłady) - źródło do budowy modelu z rysunku. Bez nr: lista z położeniem każdego w modelu. Z nr: obraz do obejrzenia + tekst strony PDF (wymiary, opisy, tabelka). wycinek=[x0,y0,x1,y1] w ułamkach 0..1 od lewego górnego rogu = powiększenie fragmentu w pełnej ostrości (PDF renderowany od nowa) - używaj do odczytu wymiarów, opisów i detali. Punkt rysunku (fx w prawo, fy w dół) leży w modelu w: lewy górny + fx*(prawy górny - lewy górny) + fy*(lewy dolny - lewy górny).",
         "inputSchema": {"type": "object", "properties": {"nr": {"type": "integer", "description": "numer rysunku z listy (od 1)"}, "wycinek": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4}, "tekst": {"type": "boolean", "description": "tekst PDF (domyślnie true przy całej stronie)"}}}},
        {"name": "cofnij", "description": "Przywraca poprzednią wersję pliku (jeden krok wstecz).", "inputSchema": pusty},
        {"name": "eksport", "description": "Zapisuje wynik do STEP albo STL. Ścieżka względna = obok modelu. Istniejący plik nadpisuje tylko z nadpisz=true.",
         "inputSchema": {"type": "object", "properties": {"cel": {"type": "string"}, "nadpisz": {"type": "boolean"}}, "required": ["cel"]}}
    ])
}

impl Serwer {
    fn plik(&self) -> Result<PathBuf, String> {
        self.plik.clone().ok_or_else(|| "najpierw otwórz model narzędziem `otworz`".into())
    }

    /// Przebudowa w osobnym procesie; zwraca (ok, raport tekstowy).
    fn sprawdz(&self, p: &Path) -> (bool, String) {
        match proces::wykonaj(Command::new(&self.exe).arg("sprawdz").arg(p).stdin(Stdio::null()), proces::LIMIT_PRZEBUDOWY) {
            Ok(o) => {
                let mut t = String::from_utf8_lossy(&o.stdout).to_string();
                let e = String::from_utf8_lossy(&o.stderr);
                if !e.trim().is_empty() {
                    t.push_str(&e);
                }
                if o.status.code().is_none() {
                    t.push_str("\nPrzebudowa zakończyła się awarią programu (sygnał) - prawdopodobnie błąd w OpenCASCADE dla tej cechy.");
                }
                (o.status.success(), t)
            }
            Err(e) => (false, format!("przebudowa nie zakończyła się: {e}")),
        }
    }

    /// Probuje nowy tekst: plik probny obok modelu (zeby `wstaw` widzial te same sciezki), przy sukcesie podmiana.
    fn zapisz_tekst(&mut self, nowy: &str, pilnuj: bool) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        let teraz = std::fs::read_to_string(&p).ok();
        if pilnuj && self.znany.is_some() && teraz != self.znany {
            self.znany = teraz;
            return blad(format!("Model zmienił się od chwili, gdy go czytałeś (użytkownik zmienił go w oknie). Plik NIE został nadpisany. \
Poniżej aktualna wersja - nanieś na nią swoją zmianę, zachowując zmiany użytkownika, i zapisz ponownie.\n\n{}", self.stan_tekst(&p)));
        }
        let proba = p.with_file_name(format!(".proba_{}", p.file_name().unwrap().to_string_lossy()));
        if let Err(e) = std::fs::write(&proba, nowy) {
            return blad(format!("nie można zapisać pliku próbnego: {e}"));
        }
        // raport sprzed zmiany: zapamietany dla tego samego tekstu pliku albo liczony rownolegle z proba
        let zapamietany = self.raport.take().filter(|(t, _)| Some(t) == teraz.as_ref()).map(|(_, r)| r);
        let (przed, (ok, raport)) = match zapamietany {
            Some(r) => (Some(r), self.sprawdz(&proba)),
            None => std::thread::scope(|sc| {
                let w = sc.spawn(|| self.sprawdz(&p));
                let nowy_wynik = self.sprawdz(&proba);
                (w.join().ok().filter(|x| x.0).map(|x| x.1), nowy_wynik)
            }),
        };
        let raport = raport.replace(&proba.to_string_lossy().to_string(), &p.to_string_lossy());
        if !ok {
            let _ = std::fs::remove_file(&proba);
            return blad(format!("Model ma błędy - plik NIE został zmieniony.\n\n{raport}"));
        }
        if std::fs::read_to_string(&p).map(|s| s == nowy).unwrap_or(false) {
            let _ = std::fs::remove_file(&proba);
            self.znany = Some(nowy.to_string());
            self.raport = Some((nowy.to_string(), raport));
            return tekst("Bez zmian (ten sam tekst).");
        }
        projekt::wersje::do_historii(&p);
        // wspolny bezpieczny zapis (#11): plik tymczasowy + podmiana, dowiazanie do modelu zostaje dowiazaniem
        let _ = std::fs::remove_file(&proba);
        if let Err(e) = projekt::zapis::zapisz(&p, nowy) {
            return blad(e);
        }
        self.znany = Some(nowy.to_string());
        let krotki = crate::zmiany::krotki_raport(przed.as_deref(), &raport);
        self.raport = Some((nowy.to_string(), raport));
        tekst(format!("Zapisano {}.\n\n{krotki}", p.display()))
    }

    fn otworz(&mut self, a: &Value) -> Value {
        let s = a["plik"].as_str().unwrap_or("").trim();
        if s.is_empty() {
            return blad("podaj plik");
        }
        let mut p = PathBuf::from(s.strip_prefix("~/").map(|r| format!("{}/{}", std::env::var("HOME").unwrap_or_default(), r)).unwrap_or(s.to_string()));
        if p.is_relative() {
            p = katalog_modeli().join(p);
        }
        if p.extension().is_none() {
            p.set_extension("bryla");
        }
        let mut nowy = false;
        if !p.exists() {
            if let Some(k) = p.parent() {
                let _ = std::fs::create_dir_all(k);
            }
            if let Err(e) = std::fs::write(&p, "# Model WEDMCAD\n") {
                return blad(format!("nie można założyć {}: {e}", p.display()));
            }
            nowy = true;
        }
        let p = p.canonicalize().unwrap_or(p);
        self.plik = Some(p.clone());
        self.znany = std::fs::read_to_string(&p).ok();
        zapamietaj_ostatni(&p);
        let mut info = format!("{} {}", if nowy { "Założono" } else { "Otwarto" }, p.display());
        if a["okno"].as_bool().unwrap_or(true) {
            info.push_str(&format!("\n{}", self.pokaz_okno(&p)));
        }
        let (_, raport) = self.sprawdz(&p);
        tekst(format!("{info}\n\n{raport}"))
    }

    fn pokaz_okno(&self, p: &Path) -> String {
        if projekt::miejsca::okno_otwarte(p) {
            return "Okno z tym modelem jest już otwarte (odświeża się samo po każdej zmianie).".into();
        }
        match Command::new(&self.exe).arg("okno").arg(p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(_) => "Otworzono okno WEDMCAD (odświeża się samo po każdej zmianie).".into(),
            Err(e) => format!("Okna nie udało się otworzyć: {e}"),
        }
    }

    fn stan_tekst(&self, p: &Path) -> String {
        let src = std::fs::read_to_string(p).unwrap_or_default();
        let numerowany: String = src.lines().enumerate().map(|(i, l)| format!("{:>4}| {}\n", i + 1, l)).collect();
        let (_, raport) = self.sprawdz(p);
        format!("Plik: {}\n\n{numerowany}\n{raport}", p.display())
    }

    fn stan(&mut self) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        self.znany = std::fs::read_to_string(&p).ok();
        tekst(self.stan_tekst(&p))
    }

    /// Podmiana fragmentow aktualnego pliku (czytanego teraz, wiec reczne zmiany uzytkownika zostaja).
    fn popraw(&mut self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        let zmiany: Vec<(String, String)> = a["zmiany"].as_array().cloned().unwrap_or_default().iter()
            .map(|z| (z["stary"].as_str().unwrap_or("").to_string(), z["nowy"].as_str().unwrap_or("").to_string())).collect();
        let teraz = match std::fs::read_to_string(&p) { Ok(t) => t, Err(e) => return blad(format!("nie można czytać {}: {e}", p.display())) };
        match crate::zmiany::zastosuj(&teraz, &zmiany) {
            Ok(nowy) => self.zapisz_tekst(&nowy, false),
            Err(e) => blad(format!("Plik NIE został zmieniony. {e}")),
        }
    }

    fn parametr(&mut self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        let (n, w) = (a["nazwa"].as_str().unwrap_or(""), a["wartosc"].as_str().unwrap_or(""));
        let mut m = match model::Model::z_pliku(&p) { Ok(m) => m, Err(e) => return blad(e) };
        if let Err(e) = m.ustaw_parametr(n, w) {
            return blad(e);
        }
        // parametr zmienia aktualny plik (czytany przed chwila), wiec reczne zmiany zostaja
        self.zapisz_tekst(&m.zrodlo, false)
    }

    /// Polecenie ukrytego okna robiacego zrzut; `kat` = [yaw, pitch] w stopniach albo kierunek nazwany.
    fn polecenie_zrzutu(&self, p: &Path, png: &Path, kat: Option<[f64; 2]>, kier: &str) -> Command {
        let mut c = Command::new(&self.exe);
        c.args(["okno"]).arg(p).args(["--zrzut"]).arg(png).args(["--po-ms", "700", "--ukryte"]);
        match kat {
            Some(k) => { c.args(["--kat", &format!("{},{}", k[0], k[1])]); }
            None => { c.args(["--widok", kier]); }
        }
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        c
    }

    fn widok(&self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        let kier = a["kierunek"].as_str().unwrap_or("izo");
        let png = std::env::temp_dir().join(format!("wedmcad_widok_{}.png", std::process::id()));
        let kat = match a["notatka"].as_u64() {
            Some(nr) => match Notatki::wczytaj(&p).notatki.iter().find(|n| n.nr as u64 == nr) {
                Some(n) => Some(n.widok),
                None => return blad(format!("nie ma notatki {nr}")),
            },
            None => None,
        };
        let o = proces::wykonaj(&mut self.polecenie_zrzutu(&p, &png, kat, kier), proces::LIMIT_ZRZUTU);
        match (o, std::fs::read(&png)) {
            (Ok(_), Ok(b)) => {
                let _ = std::fs::remove_file(&png);
                json!({"content": [{"type": "image", "data": base64(&b), "mimeType": "image/png"}]})
            }
            (Ok(o), Err(_)) => blad(format!("nie powstał obraz: {}", String::from_utf8_lossy(&o.stderr))),
            (Err(e), _) => blad(format!("nie powstał obraz: {e}")),
        }
    }

    fn notatki(&self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        // uszkodzony plik: agent ma wiedziec, ze notatki sa, tylko nieczytelne (#16) - nie "brak notatek"
        match Notatki::odczytaj(&p) { Ok(n) => tekst(opis_notatek(&n, a["wszystkie"].as_bool().unwrap_or(false))), Err(e) => blad(e) }
    }

    fn notatka(&self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        let nr = a["nr"].as_u64().unwrap_or(0);
        let stan = match a["stan"].as_str() { Some("zrobione") => Stan::Zrobione, Some("pytanie") => Stan::Pytanie, _ => return blad("stan: zrobione albo pytanie") };
        // odczytaj, nie wczytaj (#16): z uszkodzonego pliku powstalaby pusta lista i "nie ma notatki"
        let mut n = match Notatki::odczytaj(&p) { Ok(n) => n, Err(e) => return blad(e) };
        match n.notatki.iter_mut().find(|x| x.nr as u64 == nr) {
            Some(x) => { x.stan = stan; x.odpowiedz = a["odpowiedz"].as_str().unwrap_or("").to_string(); }
            None => return blad(format!("nie ma notatki {nr}")),
        }
        match n.zapisz(&p) { Ok(()) => tekst(format!("Notatka {nr} zamknięta.")), Err(e) => blad(e) }
    }

    fn rysunek(&self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        // uszkodzony plik: blad z przyczyna zamiast "nie ma rysunkow" (#22)
        let ob = match projekt::obrazy::Obrazy::odczytaj(&p) { Ok(o) => o, Err(e) => return blad(e) };
        if ob.obrazy.is_empty() { return blad("w modelu nie ma wstawionych rysunków ani PDF (użytkownik wstawia je ikoną obrazka na pasku albo przeciągając plik na okno)"); }
        let Some(nr) = a["nr"].as_u64() else {
            return tekst(ob.obrazy.iter().enumerate().map(|(i, o)| o.opis(i + 1)).collect::<Vec<_>>().join("\n"));
        };
        let Some(o) = ob.obrazy.get((nr as usize).wrapping_sub(1)) else { return blad(format!("nie ma rysunku {nr} (są 1..{})", ob.obrazy.len())) };
        let wycinek = a["wycinek"].as_array().and_then(|v| {
            let l: Vec<f64> = v.iter().filter_map(|x| x.as_f64()).collect();
            (l.len() == 4).then(|| [l[0], l[1], l[2], l[3]])
        });
        let (png, rozm) = match projekt::obrazy::podglad(&p, o, wycinek, 1568) { Ok(x) => x, Err(e) => return blad(e) };
        let mut t = o.opis(nr as usize);
        if let Some(w) = wycinek { t.push_str(&format!("\nWycinek {:?}: {:.0} x {:.0} mm w modelu.", w, rozm[0], rozm[1])); }
        let mut tresc = vec![json!({"type": "text", "text": t}), json!({"type": "image", "data": base64(&png), "mimeType": "image/png"})];
        if a["tekst"].as_bool().unwrap_or(wycinek.is_none()) {
            if let Some(tx) = projekt::obrazy::tekst_pdf(&p, o) { tresc.push(json!({"type": "text", "text": format!("Tekst strony PDF (układ zachowany):\n{tx}")})); }
        }
        json!({"content": tresc})
    }

    fn cofnij(&mut self) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        match projekt::wersje::cofnij(&p) {
            Ok(n) => {
                self.znany = std::fs::read_to_string(&p).ok();
                let (_, raport) = self.sprawdz(&p);
                tekst(format!("Przywrócono poprzednią wersję (zostało w historii: {n}).\n\n{raport}"))
            }
            Err(e) => blad(e),
        }
    }

    fn eksport(&self, a: &Value) -> Value {
        let p = match self.plik() { Ok(p) => p, Err(e) => return blad(e) };
        let mut cel = PathBuf::from(a["cel"].as_str().unwrap_or(""));
        if cel.as_os_str().is_empty() {
            return blad("podaj cel (plik .step albo .stl)");
        }
        if cel.is_relative() {
            cel = p.parent().unwrap_or(Path::new(".")).join(cel);
        }
        if cel.exists() && !a["nadpisz"].as_bool().unwrap_or(false) {
            return blad(format!("{} już istnieje - podaj nadpisz=true, jeśli ma być zastąpiony", cel.display()));
        }
        match proces::wykonaj(Command::new(&self.exe).arg("eksport").arg(&p).arg(&cel).stdin(Stdio::null()), proces::LIMIT_PRZEBUDOWY) {
            Ok(o) if o.status.success() => tekst(String::from_utf8_lossy(&o.stdout).to_string()),
            Ok(o) => blad(format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
            Err(e) => blad(e),
        }
    }

    fn wywolaj(&mut self, nazwa: &str, a: &Value) -> Value {
        match nazwa {
            "otworz" => self.otworz(a),
            "format" => tekst(FORMAT),
            "stan" => self.stan(),
            "popraw" => self.popraw(a),
            "zapisz" => match a["tekst"].as_str() { Some(t) => self.zapisz_tekst(t, true), None => blad("podaj tekst") },
            "parametr" => self.parametr(a),
            "widok" => self.widok(a),
            "rysunek" => self.rysunek(a),
            "cofnij" => self.cofnij(),
            "notatki" => self.notatki(a),
            "notatka" => self.notatka(a),
            "eksport" => self.eksport(a),
            x => blad(format!("nieznane narzędzie '{x}'")),
        }
    }
}

fn base64(b: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn opis_notatek(n: &Notatki, wszystkie: bool) -> String {
    let f = |v: [f64; 3]| format!("({:.1}, {:.1}, {:.1})", v[0], v[1], v[2]);
    let mut t = String::new();
    for x in n.notatki.iter().filter(|x| wszystkie || matches!(x.stan, Stan::Otwarta | Stan::WToku)) {
        t.push_str(&format!(
            "Notatka {} [{}]: {}\n  bryła: {}, punkt {}, normalna ściany {}\n",
            x.nr, x.stan.opis(), x.tekst, x.bryla, f(x.punkt), f(x.normalna)
        ));
        for e in &x.elementy { t.push_str(&format!("  zaznaczona {}\n", e.tekst())); }
        if !x.odpowiedz.is_empty() { t.push_str(&format!("  odpowiedź: {}\n", x.odpowiedz)); }
    }
    if t.is_empty() { t = "Brak notatek do zrobienia.".into(); }
    t
}

/// `wedmcad zadanie PLIK [--bez-formatu]`: wszystko, co agent i tak czytalby na starcie (opis formatu, model
/// z wynikiem przebudowy, notatki i obraz kazdej z nich), jako tablica JSON blokow tresci wiadomosci.
/// Okno wkleja ja do pierwszej wiadomosci, wiec agent od razu zaczyna zmieniac model.
pub fn zadanie(a: &[String]) {
    let p = match a.iter().find(|x| !x.starts_with("--")) {
        Some(x) => PathBuf::from(x).canonicalize().unwrap_or(PathBuf::from(x)),
        None => { eprintln!("zadanie wymaga: MODEL.bryla"); std::process::exit(2); }
    };
    let format = !a.iter().any(|x| x == "--bez-formatu");
    let exe = projekt::miejsca::program();
    let s = Serwer { exe, plik: Some(p.clone()), znany: None, raport: None };
    let n = Notatki::wczytaj(&p);
    let do_zrobienia: Vec<_> = n.notatki.iter().filter(|x| matches!(x.stan, Stan::Otwarta | Stan::WToku)).collect();
    // obrazy notatek rownolegle z przebudowa
    let kat = std::env::temp_dir().join(format!("wedmcad_zadanie_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&kat);
    let zrzuty: Vec<_> = do_zrobienia.iter().map(|x| {
        let png = kat.join(format!("{}.png", x.nr));
        (x.nr, png.clone(), s.polecenie_zrzutu(&p, &png, Some(x.widok), "izo").spawn().ok())
    }).collect();
    let mut bloki = vec![];
    if format {
        bloki.push(json!({"type": "text", "text": format!("Opis formatu pliku .bryla:\n\n{FORMAT}")}));
    }
    bloki.push(json!({"type": "text", "text": format!("Aktualny model (numery linii, potem wynik przebudowy):\n\n{}", s.stan_tekst(&p))}));
    bloki.push(json!({"type": "text", "text": format!("Notatki do zrobienia:\n{}", opis_notatek(&n, false))}));
    // wspolny termin dla wszystkich zrzutow (#20): licza sie rownolegle, wiec jeden limit, nie limit na kazdy
    let termin = std::time::Instant::now() + proces::LIMIT_ZRZUTU;
    for (nr, png, dz) in zrzuty {
        if let Some(mut d) = dz { let _ = proces::czekaj(&mut d, termin.saturating_duration_since(std::time::Instant::now())); }
        if let Ok(b) = std::fs::read(&png) {
            bloki.push(json!({"type": "text", "text": format!("Notatka {nr} - tak widział model użytkownik (numer notatki na obrazie):")}));
            bloki.push(json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": base64(&b)}}));
        }
        let _ = std::fs::remove_file(&png);
    }
    let _ = std::fs::remove_dir(&kat);
    // rysunki i PDF wstawione do widoku: opis + podglad (do 3), szczegoly narzedziem `rysunek`
    let ob = projekt::obrazy::Obrazy::wczytaj(&p);
    if !ob.obrazy.is_empty() {
        let lista = ob.obrazy.iter().enumerate().map(|(i, o)| o.opis(i + 1)).collect::<Vec<_>>().join("\n");
        bloki.push(json!({"type": "text", "text": format!("Rysunki wstawione przez użytkownika do widoku (podkłady; powiększenia fragmentów i tekst PDF daje narzędzie rysunek):\n{lista}")}));
        for (i, o) in ob.obrazy.iter().enumerate().take(3) {
            if let Ok((png, _)) = projekt::obrazy::podglad(&p, o, None, 1200) {
                bloki.push(json!({"type": "text", "text": format!("Rysunek {} (podgląd całości):", i + 1)}));
                bloki.push(json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": base64(&png)}}));
            }
        }
    }
    println!("{}", Value::Array(bloki));
}

pub fn uruchom(plik: Option<&str>) {
    let exe = projekt::miejsca::program();
    // okno podaje model od razu, wiec agent nie musi wolac `otworz`
    let plik = plik.map(|x| PathBuf::from(x).canonicalize().unwrap_or(PathBuf::from(x))).or_else(ostatni);
    // agent z okna dostaje aktualny model w pierwszej wiadomosci, wiec plik z chwili startu = to, co zna
    let znany = plik.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
    let mut s = Serwer { exe, plik, znany, raport: None };
    let wej = std::io::stdin();
    let mut wyj = std::io::stdout();
    for linia in wej.lock().lines() {
        let linia = match linia { Ok(l) => l, Err(_) => break };
        if linia.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&linia) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(wyj, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}));
                let _ = wyj.flush();
                continue;
            }
        };
        let id = msg.get("id").cloned();
        let metoda = msg["method"].as_str().unwrap_or("");
        let wynik: Result<Value, (i64, String)> = match metoda {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "wedmcad", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUKCJA
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": narzedzia()})),
            "tools/call" => {
                let n = msg["params"]["name"].as_str().unwrap_or("").to_string();
                let a = msg["params"]["arguments"].clone();
                Ok(s.wywolaj(&n, &a))
            }
            m if m.starts_with("notifications/") => continue,
            m => Err((-32601, format!("nieznana metoda {m}"))),
        };
        let id = match id { Some(i) => i, None => continue };
        let odp = match wynik {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err((c, m)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": m}}),
        };
        let _ = writeln!(wyj, "{odp}");
        let _ = wyj.flush();
    }
}
