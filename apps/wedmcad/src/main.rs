//! `wedmcad` - parametryczny CAD 3D: okno, wiersz polecen i serwer MCP dla modeli `.bryla`.

// (#25) Windows: program okienkowy, bez czarnego okna konsoli obok
#![cfg_attr(windows, windows_subsystem = "windows")]
mod importuj;
mod mcp;
mod uodpornij;
mod zmiany;

use model::{przebuduj, Model, Opcje, Wynik};
use std::path::{Path, PathBuf};
use std::process::exit;

const POMOC: &str = "WEDMCAD 0.1 - parametryczny CAD 3D

Użycie:
  wedmcad [MODEL.bryla]                                     okno (bez pliku: ostatnio używany model)
  wedmcad okno    MODEL.bryla [--podklad RYS.dwg|dxf|pdf] [--skala 1:100] [--widok izo|gora|...] [--zrzut OBRAZ.png]
  wedmcad mcp [MODEL.bryla]                                 serwer MCP dla agenta (stdio)
  wedmcad zadanie MODEL.bryla [--bez-formatu]               start agenta z okna: format, model, notatki z obrazami (JSON)
  wedmcad sprawdz   MODEL.bryla [--json] [--limit SEK]      przebudowa i raport (każda cecha OK/BŁĄD, objętość, pole, środek, wymiary, czas)
  wedmcad eksport   MODEL.bryla WYNIK.step|WYNIK.stl [--dokladnosc MM, STL domyślnie 0.01] [--bryly A,B] [--json]
  wedmcad podlacz   [NAZWA|wszystkie]                         agenci AI: stan; podłączenie WEDMCAD (MCP) i instrukcja AGENTS.md w katalogu modeli
  wedmcad instrukcja                                        instrukcja dla agenta AI (Markdown)
  wedmcad importuj  PLIK.step|stp|stl|brep|fmk             zakłada model z tego pliku w katalogu modeli, wypisuje jego ścieżkę
  wedmcad parametry MODEL.bryla [--json]                    lista parametrów i ich wartości
  wedmcad ustaw     MODEL.bryla NAZWA=WARTOŚĆ ... [--json]  zmienia parametr w pliku i przebudowuje (np. L=30m)
  wedmcad siatka    MODEL.bryla [--json] [--dokladnosc MM]  trójkąty i krawędzie (dla okna podglądu)
  wedmcad wersja

Opcje wspólne: --json (wynik dla programów/agentów), --limit SEK (limit czasu jednej cechy, domyślnie 30).
Format pliku: patrz docs/FORMAT.md. Kody wyjścia: 0 = model poprawny, 1 = błąd modelu, 2 = błąd użycia.
";

struct Arg {
    poz: Vec<String>,
    json: bool,
    limit: f64,
    dokladnosc: Option<f64>,
    zapisz: bool,
    /// eksport tylko tych brył (`--bryly a,b`; druk zaznaczonej bryły z okna)
    bryly: Vec<String>,
}

fn uzycie(msg: &str) -> ! {
    eprintln!("BŁĄD: {}\n\n{}", msg, POMOC);
    exit(2)
}

fn parsuj_arg() -> Arg {
    let mut a = Arg { poz: vec![], json: false, limit: 30.0, dokladnosc: None, zapisz: false, bryly: vec![] };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--json" => a.json = true,
            "--zapisz" => a.zapisz = true,
            "--bryly" => a.bryly = it.next().unwrap_or_else(|| uzycie("--bryly wymaga nazw brył po przecinku")).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
            "--limit" => a.limit = it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| uzycie("--limit wymaga liczby sekund")),
            "--dokladnosc" => a.dokladnosc = Some(it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| uzycie("--dokladnosc wymaga liczby (mm)"))),
            "-h" | "--pomoc" | "--help" => {
                print!("{}", POMOC);
                exit(0)
            }
            _ => a.poz.push(x),
        }
    }
    a
}

fn blad_wyj(json: bool, msg: &str) -> ! {
    if json {
        println!("{}", serde_json::json!({"ok": false, "bledy": [{"linia": 0, "komunikat": msg}]}));
    } else {
        eprintln!("BŁĄD: {}", msg);
    }
    exit(1)
}

fn wczytaj(plik: &str, json: bool) -> (Model, Opcje) {
    let m = Model::z_pliku(Path::new(plik)).unwrap_or_else(|e| blad_wyj(json, &e));
    let katalog = Path::new(plik).parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
    (m, Opcje { katalog, ..Opcje::default() })
}

fn mm(v: f64) -> String {
    let v = if v.abs() < 1e-9 { 0.0 } else { v };
    if v.abs() >= 1e9 || (v != 0.0 && v.abs() < 1e-3) {
        format!("{:.4e}", v)
    } else {
        format!("{:.3}", v)
    }
}
fn p3(v: [f64; 3]) -> String {
    format!("({}, {}, {})", mm(v[0]), mm(v[1]), mm(v[2]))
}

fn raport_tekst(plik: &str, w: &Wynik) {
    println!("Model: {}   (OpenCASCADE {})", plik, model::occt::wersja_occt());
    if !w.parametry.is_empty() {
        println!("\nParametry:");
        for p in &w.parametry {
            println!("  {:<12} = {:<18} -> {}", p.nazwa, p.wyrazenie, mm(p.wartosc));
        }
    }
    println!("\nCechy:");
    for c in &w.cechy {
        if c.ok {
            let extra = match (c.objetosc, c.liczba_scian) {
                (Some(v), Some(s)) => format!("V = {} mm3, ścian: {}", mm(v), s),
                _ => String::new(),
            };
            println!("  [OK]    linia {:>3}  {:<14} {:<14} {:>9.1} ms  {}", c.linia, c.nazwa, c.rodzaj, c.czas_ms, extra);
            if let Some(u) = &c.komunikat { println!("          {u}"); }
        } else {
            println!("  [BŁĄD]  linia {:>3}  {:<14} {:<14} {:>9.1} ms", c.linia, c.nazwa, c.rodzaj, c.czas_ms);
            println!("          {}", c.komunikat.clone().unwrap_or_default());
        }
    }
    for b in &w.bledy {
        if !w.cechy.iter().any(|c| !c.ok && c.linia == b.linia) {
            println!("  [BŁĄD]  {}", b);
        }
    }
    if !w.bryly.is_empty() {
        println!("\nBryły wynikowe:");
        for b in &w.bryly {
            let d = [b.obwiednia_max[0] - b.obwiednia_min[0], b.obwiednia_max[1] - b.obwiednia_min[1], b.obwiednia_max[2] - b.obwiednia_min[2]];
            println!("  {}", b.nazwa);
            println!("      objętość      {} mm3  ({} m3)", mm(b.objetosc), mm(b.objetosc / 1e9));
            println!("      pole          {} mm2  ({} m2)", mm(b.pole), mm(b.pole / 1e6));
            println!("      środek masy   {}", p3(b.srodek_masy));
            println!("      obwiednia     {} - {}", p3(b.obwiednia_min), p3(b.obwiednia_max));
            println!("      wymiary       {} x {} x {} mm", mm(d[0]), mm(d[1]), mm(d[2]));
            println!("      ścian: {}, brył: {}", b.liczba_scian, b.liczba_bryl);
        }
    }
    println!("\nCzas przebudowy: {:.1} ms", w.czas_ms);
    if w.ok() {
        println!("WYNIK: model poprawny");
    } else {
        println!("WYNIK: model z błędami ({}) - bryły sprzed błędu są dostępne", w.bledy.len());
    }
}

fn nadpisania(args: &[String]) -> Vec<(String, String)> {
    args.iter()
        .map(|a| match a.split_once('=') {
            Some((n, v)) if !n.is_empty() && !v.is_empty() => (n.trim().to_string(), v.trim().to_string()),
            _ => uzycie(&format!("oczekiwano NAZWA=WARTOŚĆ, a jest '{}'", a)),
        })
        .collect()
}

fn main() {
    projekt::system::podlacz_konsole();
    let surowe: Vec<String> = std::env::args().skip(1).collect();
    match surowe.first().map(|s| s.as_str()) {
        Some("mcp") => return mcp::uruchom(surowe.get(1).map(|s| s.as_str())),
        Some("zadanie") => return mcp::zadanie(&surowe[1..]),
        Some("okno") => return okno(&surowe[1..]),
        None => return okno(&[]),
        Some(x) if x.ends_with(".bryla") || x.ends_with(".stl") => return okno(&surowe),
        _ => {}
    }
    let a = parsuj_arg();
    if a.poz.is_empty() {
        print!("{}", POMOC);
        exit(2);
    }
    model::straznik::uruchom(a.limit, a.json);
    match a.poz[0].as_str() {
        "wersja" => println!("wedmcad 0.1 (OpenCASCADE {})", model::occt::wersja_occt()),
        "pomoc" => print!("{}", POMOC),
        "instrukcja" => print!("{}", mcp::instrukcja_md(POMOC)),
        "podlacz" => {
            use projekt::agenci;
            let cel = a.poz.get(1).map(|s| s.to_lowercase());
            let mut blad = false;
            // w konfiguracji agenta stale polecenie (`~/.local/bin/wedmcad`), nie folder budowania
            let staly = Some(projekt::system::dom().join(".local/bin/wedmcad")).filter(|p| p.exists()).unwrap_or_else(projekt::miejsca::program);
            for z in agenci::ZNANI {
                let wybrany = match &cel { None => false, Some(c) => c == "wszystkie" || *c == z.polecenie };
                let jest = agenci::zainstalowany(z).is_some();
                if wybrany && jest {
                    if let Err(e) = agenci::podlacz(z, &staly) { eprintln!("BŁĄD: {}: {e}", z.nazwa); blad = true; }
                } else if wybrany && cel.as_deref() != Some("wszystkie") {
                    eprintln!("BŁĄD: {} nie jest zainstalowany (polecenie `{}`)", z.nazwa, z.polecenie); blad = true;
                }
                println!("{:<40} {}", z.nazwa, if !jest { "nie zainstalowany" } else if agenci::podlaczony(z) { "podłączony" } else { "zainstalowany, niepodłączony" });
            }
            if cel.is_some() {
                match agenci::zapisz_instrukcje(&mcp::instrukcja_md(POMOC)) {
                    Ok(p) => println!("Instrukcja: {} (także GEMINI.md)", p.display()),
                    Err(e) => { eprintln!("BŁĄD: {e}"); blad = true; }
                }
            }
            if blad { exit(1); }
        }
        "importuj" => {
            if a.poz.len() != 2 { uzycie("importuj wymaga: PLIK"); }
            match importuj::importuj(Path::new(&a.poz[1])) {
                Ok(p) => println!("{}", p.display()),
                Err(e) => { eprintln!("BŁĄD: {e}"); exit(1) }
            }
        }
        // przepisanie regul polozenia na odporne (skrajne sciany z chwili kroku, parametry) - zmiana wczesniejszych
        // krokow nie psuje dalszych (prosba 29.11); --zapisz: do pliku (poprzednia wersja w .historia/)
        "uodpornij" => {
            if a.poz.len() != 2 { uzycie("uodpornij wymaga: MODEL.bryla [--zapisz]"); }
            let sc = PathBuf::from(&a.poz[1]);
            let tekst = std::fs::read_to_string(&sc).unwrap_or_else(|e| { eprintln!("{e}"); exit(1) });
            let katalog = sc.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
            let opc = Opcje { katalog, ..Opcje::default() };
            if a.zapisz {
                // zapis tylko po probnej przebudowie i gdy ksztalt sie nie zmienil (#18)
                match uodpornij::zapisz(&sc, &tekst, &opc) {
                    Ok(true) => eprintln!("zapisano {}", sc.display()),
                    Ok(false) => eprintln!("bez zmian - reguły w {} są już odporne", sc.display()),
                    Err(e) => { eprintln!("BŁĄD: {e}"); exit(1) }
                }
            } else {
                print!("{}", uodpornij::przepisz(&tekst, &opc));
            }
        }
        "sprawdz" => {
            if a.poz.len() != 2 {
                uzycie("sprawdz wymaga: MODEL.bryla");
            }
            let (m, mut o) = wczytaj(&a.poz[1], a.json);
            o.limit_s = a.limit;
            let w = przebuduj(&m, &o);
            if a.json {
                let mut v = w.do_json(false);
                v["plik"] = serde_json::json!(a.poz[1]);
                println!("{}", v);
            } else {
                raport_tekst(&a.poz[1], &w);
            }
            exit(if w.ok() { 0 } else { 1 });
        }
        "eksport" => {
            if a.poz.len() != 3 {
                uzycie("eksport wymaga: MODEL.bryla WYNIK.step|WYNIK.stl");
            }
            let (m, mut o) = wczytaj(&a.poz[1], a.json);
            o.limit_s = a.limit;
            let w = przebuduj(&m, &o);
            if !w.ok() {
                if a.json {
                    let mut v = w.do_json(false);
                    v["plik"] = serde_json::json!(a.poz[1]);
                    println!("{}", v);
                } else {
                    for b in &w.bledy {
                        eprintln!("BŁĄD: {}", b);
                    }
                    eprintln!("Eksport przerwany: model ma błędy (napraw je poleceniem: wedmcad sprawdz {})", a.poz[1]);
                }
                exit(1);
            }
            let mut w = w;
            if !a.bryly.is_empty() {
                let brak: Vec<&String> = a.bryly.iter().filter(|b| !w.ksztalty.iter().any(|k| &k.0 == *b)).collect();
                if !brak.is_empty() { blad_wyj(a.json, &format!("w modelu nie ma brył: {}", brak.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))); }
                w.ksztalty.retain(|k| a.bryly.contains(&k.0));
                w.bryly.retain(|b| a.bryly.contains(&b.nazwa));
            }
            let cel = &a.poz[2];
            let ext = Path::new(cel).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let r = match ext.as_str() {
                "step" | "stp" => w.zapisz_step(cel),
                "stl" => w.zapisz_stl(cel, a.dokladnosc.unwrap_or(model::DRUK_DOKLADNOSC)),
                _ => uzycie("rozszerzenie wyniku musi być .step, .stp lub .stl"),
            };
            match r {
                Ok(()) => {
                    let rozm = std::fs::metadata(cel).map(|m| m.len()).unwrap_or(0);
                    if a.json {
                        println!("{}", serde_json::json!({"ok": true, "plik": cel, "bajty": rozm, "bryly": w.bryly.iter().map(|b| &b.nazwa).collect::<Vec<_>>()}));
                    } else {
                        println!("Zapisano {} ({} bajtów), brył: {}", cel, rozm, w.bryly.len());
                    }
                }
                Err(e) => blad_wyj(a.json, &format!("zapis nie powiódł się: {}", e)),
            }
        }
        "parametry" => {
            if a.poz.len() != 2 {
                uzycie("parametry wymaga: MODEL.bryla");
            }
            let (m, _) = wczytaj(&a.poz[1], a.json);
            match m.parametry(&[]) {
                Ok(p) => {
                    if a.json {
                        println!("{}", serde_json::json!({"ok": true, "parametry": p}));
                    } else if p.is_empty() {
                        println!("Model nie ma parametrów.");
                    } else {
                        for x in p {
                            println!("{:<12} = {:<20} -> {}   (linia {})", x.nazwa, x.wyrazenie, mm(x.wartosc), x.linia);
                        }
                    }
                }
                Err(e) => blad_wyj(a.json, &e.to_string()),
            }
        }
        "ustaw" => {
            if a.poz.len() < 3 {
                uzycie("ustaw wymaga: MODEL.bryla NAZWA=WARTOŚĆ [NAZWA=WARTOŚĆ ...]");
            }
            let (mut m, mut o) = wczytaj(&a.poz[1], a.json);
            o.limit_s = a.limit;
            for (n, v) in nadpisania(&a.poz[2..]) {
                if let Err(e) = m.ustaw_parametr(&n, &v) {
                    blad_wyj(a.json, &e);
                }
            }
            let w = przebuduj(&m, &o);
            if !w.ok() {
                if a.json {
                    let mut v = w.do_json(false);
                    v["zapisano"] = serde_json::json!(false);
                    println!("{}", v);
                } else {
                    for b in &w.bledy {
                        eprintln!("BŁĄD: {}", b);
                    }
                    eprintln!("Plik NIE został zmieniony (nowa wartość daje błąd modelu).");
                }
                exit(1);
            }
            // zapis przez plik tymczasowy (#11): nieudany zapis zostawia poprzedni plik, nie trzeba go odtwarzac
            if let Err(e) = projekt::zapis::zapisz(Path::new(&a.poz[1]), &m.zrodlo) {
                blad_wyj(a.json, &e);
            }
            if a.json {
                let mut v = w.do_json(false);
                v["zapisano"] = serde_json::json!(true);
                println!("{}", v);
            } else {
                println!("Zapisano zmiany w {}", a.poz[1]);
                raport_tekst(&a.poz[1], &w);
            }
        }
        "siatka" => {
            if a.poz.len() != 2 {
                uzycie("siatka wymaga: MODEL.bryla [--json]");
            }
            let (m, mut o) = wczytaj(&a.poz[1], a.json);
            o.limit_s = a.limit;
            o.siatka = Some((a.dokladnosc.unwrap_or(0.1), 0.3));
            let w = przebuduj(&m, &o);
            if a.json {
                println!("{}", w.do_json(true));
            } else {
                for b in &w.bryly {
                    println!("{}: {} trójkątów, {} wierzchołków, {} krawędzi", b.nazwa, b.trojkaty.len() / 3, b.wierzcholki.len() / 3, b.krawedzie_poczatki.len().saturating_sub(1));
                }
                for e in &w.bledy {
                    eprintln!("BŁĄD: {}", e);
                }
            }
            exit(if w.ok() { 0 } else { 1 });
        }
        x => uzycie(&format!("nieznane polecenie '{}'", x)),
    }
}

/// Silnik okna: przebudowa `.bryla` (albo wczytanie STL) do siatek.
fn silnik() -> podglad::Silnik {
    let stl = podglad::silnik_stl();
    std::sync::Arc::new(move |sc: &Path| {
        if sc.extension().map(|e| e.eq_ignore_ascii_case("stl")).unwrap_or(false) {
            return stl(sc);
        }
        let m = match Model::z_pliku(sc) {
            Ok(m) => m,
            Err(e) => return podglad::Wynik { bledy: vec![e], ..Default::default() },
        };
        let katalog = sc.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
        let w = przebuduj(&m, &Opcje { katalog, siatka: Some((0.05, 0.3)), ..Opcje::default() });
        let mut siatki = vec![];
        for b in &w.bryly {
            let v = |i: u32| { let i = i as usize * 3; [b.wierzcholki[i], b.wierzcholki[i + 1], b.wierzcholki[i + 2]] };
            let mut s = podglad::Siatka { nazwa: b.nazwa.clone(), ..Default::default() };
            s.trojkaty = b.trojkaty.chunks(3).filter(|t| t.len() == 3 && t.iter().all(|&i| (i as usize) * 3 + 2 < b.wierzcholki.len())).map(|t| [v(t[0]), v(t[1]), v(t[2])]).collect();
            for (j, k) in b.krawedzie_poczatki.windows(2).enumerate() {
                let pkt: Vec<[f64; 3]> = (k[0]..k[1]).map(|i| { let i = i as usize * 3; [b.krawedzie_punkty[i] as f64, b.krawedzie_punkty[i + 1] as f64, b.krawedzie_punkty[i + 2] as f64] }).collect();
                s.dodaj_krawedz(b.krawedzie_numery.get(j).copied().unwrap_or(0), &pkt);
            }
            // numery scian tylko dla trojkatow, ktore przeszly filtr powyzej
            s.sciana_trojkata = b.trojkaty.chunks(3).zip(b.trojkaty_sciany.iter().copied().chain(std::iter::repeat(0)))
                .filter(|(t, _)| t.len() == 3 && t.iter().all(|&i| (i as usize) * 3 + 2 < b.wierzcholki.len())).map(|(_, f)| f).collect();
            let opis = |o: &model::OpisElementu| projekt::elementy::Opis { typ: o.typ.clone(), srodek: o.srodek, kierunek: o.kierunek, promien: o.promien, miara: o.miara, min: o.min, max: o.max };
            s.opisy_scian = b.sciany.iter().map(opis).collect();
            s.opisy_krawedzi = b.krawedzie.iter().map(opis).collect();
            siatki.push(s);
        }
        for (nazwa, linie, punkty) in &w.szkice {
            let mut s = podglad::Siatka { nazwa: nazwa.clone(), szkic: true, punkty: punkty.clone(), ..Default::default() };
            for l in linie { s.dodaj_polilinie(l); }
            siatki.push(s);
        }
        let bledy = w.bledy.iter().map(|b| b.to_string()).collect();
        let linie_bledow = w.bledy.iter().map(|b| (b.linia, b.komunikat.clone())).collect();
        podglad::Wynik { siatki, bledy, linie_bledow, linie_uwag: w.uwagi.clone(), parametry: w.parametry.iter().map(|p| (p.nazwa.clone(), p.wartosc)).collect() }
    })
}

fn okno(a: &[String]) {
    let mut model: Option<PathBuf> = None;
    let mut podklad: Option<PathBuf> = None;
    let mut o = podglad::Opcje { po_ms: 1500, ..Default::default() };
    let mut i = 0;
    while i < a.len() {
        let nast = |i: usize| a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--podklad" => { podklad = Some(nast(i).into()); i += 1; }
            "--skala" => { o.skala_pdf = podklad::parsuj_skale(&nast(i)); i += 1; }
            "--widok" => { o.widok = Some(nast(i)); i += 1; }
            "--plaszczyzna" => { o.plaszczyzna = Some(nast(i)); i += 1; }
            "--zrzut" => { o.zrzut = Some(nast(i).into()); i += 1; }
            "--po-ms" => { o.po_ms = nast(i).parse().unwrap_or(1500); i += 1; }
            "--rownolegly" => o.rownolegly = true,
            "--ukryte" => o.ukryte = true,
            "--panele" => o.panele = true,
            "--miniatura" => o.miniatura = true,
            "--ustawienia" => o.ustawienia = true,
            "--wykonaj" => {
                // NARZEDZIE=WARTOSC, np. zaokraglij=2 (na elementach z --zaznacz)
                o.wykonaj = nast(i).split_once('=').and_then(|(n, v)| Some((n.to_string(), v.parse().ok()?)));
                i += 1;
            }
            "--zaznacz" => {
                // x,y;x,y - punkty widoku (-1..1), np. 0,0 = srodek
                o.zaznacz = nast(i).split(';').filter_map(|p| { let (x, y) = p.split_once(',')?; Some((x.trim().parse().ok()?, y.trim().parse().ok()?)) }).collect();
                i += 1;
            }
            "--kat" => { let v: Vec<f64> = nast(i).split(',').filter_map(|x| x.trim().parse().ok()).collect(); if v.len() == 2 { o.kat = Some([v[0], v[1]]); } i += 1; }
            s if !s.starts_with("--") && model.is_none() => model = Some(s.into()),
            s => uzycie(&format!("nieznany argument okna: {s}")),
        }
        i += 1;
    }
    // bez pliku okno zaczyna od ekranu z ostatnio uzywanymi modelami (prosba 2026-11-29); zrzut potrzebuje modelu
    if model.is_none() && podklad.is_none() && o.zrzut.is_some() && !o.panele { // zrzut z --panele bez modelu = ekran startowy
        model = projekt::miejsca::ostatni();
    }
    if let Some(m) = &model {
        if !m.exists() {
            uzycie(&format!("nie ma pliku {}", m.display()));
        }
        if o.zrzut.is_none() && !o.ukryte { // okna testowe i zrzuty nie zmieniaja "ostatniego modelu" uzytkownika
            projekt::miejsca::zapamietaj_ostatni(&projekt::system::pelna(m));
        }
    }
    let ukryte = o.ukryte;
    if let Err(e) = podglad::uruchom_z(model.as_deref(), podklad.as_deref(), o, silnik()) {
        if ukryte { eprintln!("{e}") } else { projekt::system::pokaz_blad(&e) }
        exit(1);
    }
}
