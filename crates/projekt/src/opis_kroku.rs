//! Krok modelu do pokazania w kolumnie historii (prosba uzytkownika 2026-11-29: "ikonka wyciagniecia, fazowania,
//! zaokraglenia zamiast tekstu, parametry do klikniecia i zmiany"): rodzaj dzialania (ikona), krotka nazwa
//! (bryla / szkic) i pola wartosci z polozeniem w linii, zeby zmiana pola podmienila tylko te liczbe w pliku.
//! Czysty tekst - bez okna i bez OpenCASCADE. Uzywa `kroki` (kolumna historii w `podglad/okno/historia.rs`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ikona {
    Parametr,
    SzkicProstokat, SzkicOkrag, SzkicPolilinia, Szkic, Sciezka,
    Wyciagnij, WyciagnijSciane, ObrocProfil, Przeciagnij, Przejscie,
    Wytnij, Zaokraglij, Fazuj, Skorupa, Odcisnij, Ujednolic,
    Suma, Roznica, Wspolna, Szyk, Lustro, Wstaw, Kopia,
    Przesun, Obroc, Wynik, Inne,
}

/// Pole wartosci w pierwszej linii kroku: bajty `od..do_`, przedrostek (np. `R`) i jednostka.
#[derive(Clone, Debug, PartialEq)]
pub struct Pole {
    pub od: usize,
    pub do_: usize,
    pub tekst: String,
    pub przed: &'static str,
    pub jedn: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpisKroku {
    pub ikona: Ikona,
    /// czego dotyczy: nazwa bryly, szkicu albo parametru
    pub nazwa: String,
    pub pola: Vec<Pole>,
}

fn proste(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', x => x }).collect()
}

/// Slowa linii z polozeniem (bajty), poza nawiasami liczone osobno; zawartosc nawiasow to jedno slowo z nazwa przed nim.
fn slowa(l: &str) -> Vec<(usize, usize)> {
    let mut w = vec![];
    let (mut start, mut nawias) = (None::<usize>, 0i32);
    for (i, c) in l.char_indices() {
        match c {
            '(' => { nawias += 1; if start.is_none() { start = Some(i); } }
            ')' => nawias -= 1,
            c if c.is_whitespace() && nawias == 0 => { if let Some(s) = start.take() { w.push((s, i)); } }
            _ => { if start.is_none() { start = Some(i); } }
        }
    }
    if let Some(s) = start { w.push((s, l.len())); }
    w
}

// Jedyna lista czasowników cech po stronie `projekt` (#14, 2026-12-08): wcześniej osobna kopia w `kroki.rs`
// rozjechała się z parserem (brak `kopia`, `odcisnij`, `ujednolic`, `loft` -> krok brany za parametr).
// `projekt` celowo nie zależy od `model` (bez OpenCASCADE), więc zgodność z `model::skladnia::CZASOWNIKI`
// pilnuje test `cechy_jak_w_parserze`.
pub(crate) const CECHY: &[&str] = &[
    "wyciagnij", "obroc", "przeciagnij", "przejscie", "loft", "suma", "roznica", "wspolna", "szyk", "lustro", "wstaw",
    "wytnij", "zaokraglij", "fazuj", "skorupa", "przesun", "wynik", "kopia", "odcisnij", "ujednolic",
];

/// Opis kroku z jego tekstu (pierwsza linia instrukcji; komentarz `#` pomijany).
pub fn opisz(tekst: &str) -> OpisKroku {
    let linia = tekst.lines().next().unwrap_or("");
    let l = linia.split('#').next().unwrap_or("");
    let sl = slowa(l);
    let s = |i: usize| sl.get(i).map(|&(a, b)| &l[a..b]).unwrap_or("");
    let p = |i: usize| proste(s(i));
    // `[bryla] NAZWA = ...` albo bez nazwy
    let mut i0 = 0;
    if p(0) == "bryla" && s(2) == "=" { i0 = 1; }
    let (lewa, v) = if s(i0 + 1) == "=" { (Some(s(i0).to_string()), i0 + 2) } else { (None, i0) };
    let cz = p(v);
    let mut pola = vec![];
    // parametr: wartosc (wzor) do konca linii
    if let Some(n) = &lewa {
        if !CECHY.contains(&cz.as_str()) {
            if let Some(&(a, _)) = sl.get(v) {
                let b = l.trim_end().len();
                pola.push(Pole { od: a, do_: b, tekst: l[a..b].to_string(), przed: "", jedn: "" });
            }
            return OpisKroku { ikona: Ikona::Parametr, nazwa: n.clone(), pola };
        }
    }
    // pola: `o X`, `r=`, `d=`, `grubosc=`, `kat=`, `pochylenie=`
    for (k, &(a, b)) in sl.iter().enumerate().skip(v) {
        let t = &l[a..b];
        // `o X` po nazwie bryly/szkicu (nazwa moze brzmiec "o"); szkice nie maja odleglosci
        if proste(t) == "o" && k >= v + 2 && cz != "szkic" && cz != "sciezka" {
            if let Some(&(c, d)) = sl.get(k + 1) {
                pola.push(Pole { od: c, do_: d, tekst: l[c..d].to_string(), przed: "", jedn: "mm" });
            }
            continue;
        }
        if let Some((klucz, _)) = t.split_once('=') {
            let (przed, jedn) = match proste(klucz).as_str() {
                "r" => ("R", "mm"), "d" | "grubosc" => ("", "mm"), "kat" | "pochylenie" => ("", "°"),
                _ => continue,
            };
            let c = a + klucz.len() + 1;
            if c < b { pola.push(Pole { od: c, do_: b, tekst: l[c..b].to_string(), przed, jedn }); }
        }
    }
    let arg = s(v + 1).to_string();
    let bryla_sciany = |t: &str| t.split_once('.').map(|(b, _)| b.to_string());
    let (ikona, nazwa) = match cz.as_str() {
        "szkic" => {
            let t = proste(l);
            let ik = match (t.contains("prostokat"), t.contains("okrag"), t.contains("polilinia")) {
                (true, false, false) => Ikona::SzkicProstokat,
                (false, true, false) => Ikona::SzkicOkrag,
                (false, false, true) => Ikona::SzkicPolilinia,
                _ => Ikona::Szkic,
            };
            (ik, arg)
        }
        "sciezka" => (Ikona::Sciezka, arg),
        "wyciagnij" => match bryla_sciany(&arg) {
            Some(b) => (Ikona::WyciagnijSciane, b),
            None => {
                let do_ = sl.iter().position(|&(a, b)| proste(&l[a..b]) == "do").map(|k| s(k + 1).to_string());
                (Ikona::Wyciagnij, do_.or(lewa.clone()).unwrap_or(arg))
            }
        },
        // `b = obroc SZKIC wokol ...` - bryla obrotowa; bez nazwy `obroc BRYLA ...` - obrot bryly
        "obroc" if lewa.is_some() => (Ikona::ObrocProfil, lewa.clone().unwrap()),
        "obroc" => (Ikona::Obroc, arg),
        "przeciagnij" => (Ikona::Przeciagnij, lewa.clone().unwrap_or(arg)),
        "przejscie" | "loft" => (Ikona::Przejscie, lewa.clone().unwrap_or(arg)),
        "wytnij" => {
            let cel = sl.iter().position(|&(a, b)| matches!(proste(&l[a..b]).as_str(), "przez" | "w")).map(|k| s(k + 1).to_string());
            (Ikona::Wytnij, cel.unwrap_or(arg))
        }
        "zaokraglij" => (Ikona::Zaokraglij, arg),
        "fazuj" => (Ikona::Fazuj, arg),
        "skorupa" => (Ikona::Skorupa, arg),
        "odcisnij" => {
            let cel = sl.iter().position(|&(a, b)| proste(&l[a..b]) == "na").map(|k| s(k + 1).to_string()).unwrap_or_default();
            (Ikona::Odcisnij, format!("{arg} na {cel}"))
        }
        "ujednolic" => (Ikona::Ujednolic, arg),
        "suma" => (Ikona::Suma, lewa.clone().unwrap_or(arg)),
        "roznica" => (Ikona::Roznica, lewa.clone().unwrap_or(arg)),
        "wspolna" => (Ikona::Wspolna, lewa.clone().unwrap_or(arg)),
        "szyk" => (Ikona::Szyk, lewa.clone().unwrap_or(arg)),
        "lustro" => (Ikona::Lustro, lewa.clone().unwrap_or(arg)),
        "wstaw" => (Ikona::Wstaw, lewa.clone().unwrap_or(arg)),
        "kopia" => (Ikona::Kopia, lewa.clone().unwrap_or(arg)),
        "przesun" => (Ikona::Przesun, arg),
        "wynik" => (Ikona::Wynik, sl.iter().skip(v + 1).map(|&(a, b)| &l[a..b]).collect::<Vec<_>>().join(" ")),
        _ => (Ikona::Inne, l.trim().to_string()),
    };
    OpisKroku { ikona, nazwa, pola }
}

/// Tekst kroku z pole zmienionym na `nowy` (tylko pierwsza linia; reszta bez zmian).
pub fn podmien(tekst: &str, pole: &Pole, nowy: &str) -> String {
    let (pierwsza, reszta) = match tekst.split_once('\n') { Some((a, b)) => (a, Some(b)), None => (tekst, None) };
    if pole.do_ > pierwsza.len() || pole.od > pole.do_ { return tekst.to_string(); }
    let mut t = format!("{}{}{}", &pierwsza[..pole.od], nowy.trim(), &pierwsza[pole.do_..]);
    if let Some(r) = reszta { t.push('\n'); t.push_str(r); }
    t
}

#[cfg(test)]
mod testy {
    use super::*;

    fn pola(t: &str) -> Vec<String> { opisz(t).pola.into_iter().map(|p| format!("{}{}", p.przed, p.tekst)).collect() }

    #[test]
    fn rodzaje_i_nazwy() {
        let o = |t: &str| { let x = opisz(t); (x.ikona, x.nazwa) };
        assert_eq!(o("szer = 40 mm"), (Ikona::Parametr, "szer".into()));
        assert_eq!(o("szkic s na XY: prostokat 0,0 60,40"), (Ikona::SzkicProstokat, "s".into()));
        assert_eq!(o("szkic k na p.gora: okrag 20,20 r=8"), (Ikona::SzkicOkrag, "k".into()));
        assert_eq!(o("p = wyciagnij s o 10"), (Ikona::Wyciagnij, "p".into()));
        assert_eq!(o("bryla plyta = wyciagnij s1 o h"), (Ikona::Wyciagnij, "plyta".into()));
        assert_eq!(o("wyciagnij k o 15 do p"), (Ikona::Wyciagnij, "p".into()));
        assert_eq!(o("wyciagnij p.sciana(walcowe, promien=5) o -2"), (Ikona::WyciagnijSciane, "p".into()));
        assert_eq!(o("fazuj b1 krawedzie(rownolegle X, na b1.przod) d=14.5 tylko"), (Ikona::Fazuj, "b1".into()));
        assert_eq!(o("zaokraglij pudelko krawedzie(rownolegle Z) r=r_zew"), (Ikona::Zaokraglij, "pudelko".into()));
        assert_eq!(o("otw = wytnij o przez p"), (Ikona::Wytnij, "p".into()));
        assert_eq!(o("odcisnij szkic1 na obudowa"), (Ikona::Odcisnij, "szkic1 na obudowa".into()));
        assert_eq!(o("obroc pudelko wokol Y przez 15,29,10 kat=4"), (Ikona::Obroc, "pudelko".into()));
        assert_eq!(o("korpus = obroc profil wokol Z"), (Ikona::ObrocProfil, "korpus".into()));
        assert_eq!(o("przesun bateria o 4,0,11"), (Ikona::Przesun, "bateria".into()));
        assert_eq!(o("pokrywka_cala = suma pokrywka obludka"), (Ikona::Suma, "pokrywka_cala".into()));
        // #14: `loft` to inna nazwa `przejscie` w parserze; wcześniej pokazywany jako parametr
        assert_eq!(o("lej = loft s1 s2"), (Ikona::Przejscie, "lej".into()));
        assert_ne!(o("Druk_Klapka = kopia Klapka").0, Ikona::Parametr);
    }

    /// #14: lista cech ma znać każdy czasownik parsera (poza szkicem i ścieżką, które nie są cechami).
    /// Plik parsera czytany jako tekst, bo `projekt` nie zależy od `model`.
    #[test]
    fn cechy_jak_w_parserze() {
        let src = include_str!("../../model/src/skladnia/mod.rs");
        let od = src.find("const CZASOWNIKI").expect("brak CZASOWNIKI w parserze");
        let lista = &src[od..od + src[od..].find("];").unwrap()];
        let lista = &lista[lista.find('[').unwrap()..];
        let czas: Vec<&str> = lista.split('"').skip(1).step_by(2).collect();
        assert!(czas.len() > 15, "nie odczytano listy czasowników: {czas:?}");
        for c in &czas {
            if *c == "szkic" || *c == "sciezka" { continue; }
            assert!(CECHY.contains(c), "czasownik parsera `{c}` brak w projekt::opis_kroku::CECHY");
        }
        for c in CECHY { assert!(czas.contains(c), "`{c}` w CECHY, ale parser go nie zna"); }
    }

    #[test]
    fn pola_wartosci() {
        assert_eq!(pola("p = wyciagnij s o 10"), vec!["10"]);
        assert_eq!(pola("wyciagnij p.sciana(walcowe, promien=5) o -2"), vec!["-2"]);
        assert_eq!(pola("fazuj b1 krawedzie(rownolegle X, x=16, d=3) d=14.5 tylko"), vec!["14.5"]);
        assert_eq!(pola("zaokraglij b krawedzie(rownolegle Z) r=r_zew # komentarz r=3"), vec!["Rr_zew"]);
        assert_eq!(pola("szkic k na p.gora: okrag 20,20 r=8"), vec!["R8"]);
        assert_eq!(pola("obroc pudelko wokol Y przez 15,29,10 kat=4"), vec!["4"]);
        assert_eq!(pola("h = L/20"), vec!["L/20"]);
        assert_eq!(pola("szkic o na p.gora: okrag 45,20 r=5"), vec!["R5"]);
        assert_eq!(pola("otw = wytnij o przez p"), Vec::<String>::new());
        assert_eq!(pola("wytnij o w p o 3"), vec!["3"]);
        assert_eq!(pola("szer = 40 mm   # szerokosc"), vec!["40 mm"]);
    }

    #[test]
    fn podmiana_pola() {
        let t = "fazuj b1 krawedzie(rownolegle X) d=14.5 tylko";
        let p = &opisz(t).pola[0];
        assert_eq!(podmien(t, p, "3"), "fazuj b1 krawedzie(rownolegle X) d=3 tylko");
        let t = "p = wyciagnij s o 10\n  # dalej";
        assert_eq!(podmien(t, &opisz(t).pola[0], " 12.5 "), "p = wyciagnij s o 12.5\n  # dalej");
    }
}
