//! Wymiar bryly wpisany w oknie trafia wprost do pliku (prosba uzytkownika 2026-11-29: "po co pisac o tym do agenta?").
//! Bryla `B = wyciagnij SZKIC o DL ...` ze szkicu prostokata albo okregu na plaszczyznie osiowej: wymiar wzdluz normalnej
//! = DL, w plaszczyznie = boki prostokata / srednica okregu. Zmieniana jest liczba w kroku albo wartosc parametru
//! (`nazwa = 40 mm`). Gdy wymiar wynika ze wzoru, bryla byla obracana albo obwiednia nie zgadza sie z tym rachunkiem -
//! blad z podpowiedzia (bez zgadywania).
use crate::reguly::liczba;

const SLOWA_KONCA: [&str; 6] = ["przeciwnie", "symetrycznie", "do", "rozlaczne", "rozłączne", "zachowaj"];

/// Wartosc wyrazenia: liczba albo parametr `nazwa = LICZBA [mm]`.
fn wartosc(tekst: &str, w: &str) -> Option<f64> {
    if let Ok(v) = w.parse::<f64>() { return Some(v); }
    parametr(tekst, w).map(|x| x.1)
}

/// Parametr: (numer linii, wartosc).
fn parametr(tekst: &str, nazwa: &str) -> Option<(usize, f64)> {
    tekst.lines().enumerate().find_map(|(i, l)| {
        let (n, r) = l.split_once('=')?;
        if n.trim() != nazwa { return None; }
        let r = r.split('#').next()?.trim().trim_end_matches("mm").trim();
        Some((i, r.parse::<f64>().ok()?))
    })
}

/// Zmiana wyrazenia `w` (w linii `nr`, slowo dokladnie takie) na wartosc `v`: liczba w miejscu albo wartosc parametru.
fn ustaw(tekst: &str, _nr: usize, stare: &str, _nowe_slowo: &str, v: f64) -> Result<String, String> {
    let mut linie: Vec<String> = tekst.lines().map(|l| l.to_string()).collect();
    if let Some((p, _)) = parametr(tekst, stare) {
        let (n, r) = linie[p].split_once('=').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
        let kom = r.find('#').map(|i| format!("  {}", r[i..].trim())).unwrap_or_default();
        let mm = if r.contains("mm") { " mm" } else { "" };
        linie[p] = format!("{}= {}{mm}{kom}", n, liczba(v));
    } else {
        return Err(format!("ten wymiar wynika ze wzoru '{stare}' - zmień go w historii po lewej"));
    }
    let mut t = linie.join("\n");
    t.push('\n');
    Ok(t)
}

/// Plaszczyzna szkicu z naglowka linii (elementy moga miec parametry).
struct Pl { linia: usize, n: usize, a: usize }
fn plaszczyzna(tekst: &str, szkic: &str) -> Option<Pl> {
    tekst.lines().enumerate().find_map(|(i, l)| {
        let r = l.trim().strip_prefix(&format!("szkic {szkic} na "))?;
        let (n, a) = match r.split_whitespace().next()?.trim_end_matches(':') { "XY" => (2, 0), "XZ" => (1, 0), "YZ" => (0, 1), _ => return None };
        Some(Pl { linia: i, n, a })
    })
}

/// Nowy tekst modelu z wymiarem bryly `bryla` w osi `os` (0 x, 1 y, 2 z) = `nowa` (teraz `teraz` wg obwiedni).
pub fn zmien(tekst: &str, bryla: &str, os: usize, teraz: f64, nowa: f64) -> Result<(String, String), String> {
    let osie = ["X", "Y", "Z"];
    if tekst.lines().any(|l| l.trim_start().starts_with(&format!("obroc {bryla} "))) {
        return Err(format!("bryła {bryla} była obracana - zmień wymiar w historii po lewej"));
    }
    let (nr, def) = tekst.lines().enumerate().find_map(|(i, l)| l.trim().strip_prefix(&format!("{bryla} = wyciagnij ")).map(|r| (i, r.to_string())))
        .ok_or_else(|| format!("bryła {bryla} nie powstała z jednego wyciągnięcia szkicu - zmień wymiar w historii po lewej"))?;
    let w: Vec<&str> = def.split_whitespace().collect();
    let szkic = *w.first().ok_or("pusty krok")?;
    if w.get(1) != Some(&"o") { return Err("nieznana postać kroku wyciągnięcia".into()); }
    let dl: Vec<&str> = w[2..].iter().take_while(|x| !SLOWA_KONCA.contains(x) && !x.starts_with("pochylenie")).copied().collect();
    let s = plaszczyzna(tekst, szkic).ok_or_else(|| format!("szkic {szkic} leży na ścianie bryły - zmień wymiar w historii po lewej"))?;
    let opis = format!("zmienił wymiar {} bryły {bryla} na {} mm", osie[os], liczba(nowa));
    let sprawdz = |obl: f64| if (obl - teraz).abs() > 0.01 { Err(format!("wymiar {} bryły {bryla} zmieniły dalsze kroki - zmień go w historii po lewej", osie[os])) } else { Ok(()) };
    if os == s.n {
        // wzdluz normalnej szkicu: dlugosc wyciagniecia (jedno slowo: liczba albo parametr)
        let [d] = dl[..] else { return Err(format!("długość wyciągnięcia '{}' to wzór - zmień ją w historii po lewej", dl.join(" "))) };
        sprawdz(wartosc(tekst, d).ok_or_else(|| format!("długość '{d}' to wzór - zmień ją w historii po lewej"))?)?;
        if d.parse::<f64>().is_ok() {
            let t2 = tekst.lines().enumerate().map(|(i, l)| if i == nr { l.replacen(&format!(" o {d}"), &format!(" o {}", liczba(nowa)), 1) } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
            return Ok((t2, opis));
        }
        return Ok((ustaw(tekst, nr, d, "", nowa)?, opis));
    }
    // w plaszczyznie szkicu: element (jeden) z tekstu linii szkicu
    let linia = tekst.lines().nth(s.linia).unwrap_or("");
    let el = linia.split_once(':').map(|x| x.1.trim()).unwrap_or("");
    let t: Vec<&str> = el.split_whitespace().collect();
    let ktora = if os == s.a { 0 } else { 1 };
    match t.first().copied() {
        Some("prostokat") if t.len() == 3 => {
            let (p1, p2) = (t[1].split_once(',').ok_or("zły punkt")?, t[2].split_once(',').ok_or("zły punkt")?);
            let (w1, w2) = if ktora == 0 { (p1.0, p2.0) } else { (p1.1, p2.1) };
            let (v1, v2) = (wartosc(tekst, w1), wartosc(tekst, w2));
            let (Some(v1), Some(v2)) = (v1, v2) else { return Err("bok prostokąta to wzór - zmień go w historii po lewej".into()) };
            sprawdz((v2 - v1).abs())?;
            let cel = if v2 >= v1 { v1 + nowa } else { v1 - nowa };
            // zmieniamy drugi naroznik; liczba wpisana do linii szkicu podmienia dokladnie ten fragment punktu
            if w2.parse::<f64>().is_ok() {
                let stary = t[2];
                let nowy = if ktora == 0 { format!("{},{}", liczba(cel), p2.1) } else { format!("{},{}", p2.0, liczba(cel)) };
                let t2 = tekst.lines().enumerate().map(|(i, l)| if i == s.linia { l.replacen(&format!(" {stary}"), &format!(" {nowy}"), 1) } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
                Ok((t2, opis))
            } else {
                Ok((ustaw(tekst, s.linia, w2, "", cel)?, opis))
            }
        }
        Some("okrag") if t.len() == 3 => {
            let (klucz, r) = t[2].split_once('=').ok_or("zły zapis okręgu")?;
            let (srednica, v) = (klucz == "d", wartosc(tekst, r).ok_or("promień okręgu to wzór — zmień go w historii po lewej")?);
            sprawdz(if srednica { v } else { 2.0 * v })?;
            let nowe = if srednica { nowa } else { nowa / 2.0 };
            if r.parse::<f64>().is_ok() {
                let t2 = tekst.lines().enumerate().map(|(i, l)| if i == s.linia { l.replacen(&format!("{klucz}={r}"), &format!("{klucz}={}", liczba(nowe)), 1) } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
                Ok((t2, opis))
            } else {
                Ok((ustaw(tekst, s.linia, r, "", nowe)?, opis))
            }
        }
        _ => Err(format!("szkic {szkic} nie jest pojedynczym prostokątem ani okręgiem - zmień wymiar w historii po lewej")),
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    const M: &str = "a = 40 mm  # szerokosc\nszkic s na XY: prostokat 0,0 a,30\nk = wyciagnij s o 20\n";

    #[test]
    fn dlugosc_wyciagniecia_liczba() {
        let (t, _) = zmien(M, "k", 2, 20.0, 25.0).unwrap();
        assert!(t.contains("k = wyciagnij s o 25\n"), "{t}");
    }
    #[test]
    fn bok_z_parametru() {
        let (t, _) = zmien(M, "k", 0, 40.0, 55.0).unwrap();
        assert!(t.starts_with("a = 55 mm  # szerokosc\n"), "{t}");
        let (t, _) = zmien(M, "k", 1, 30.0, 12.5).unwrap();
        assert!(t.contains("prostokat 0,0 a,12.5"), "{t}");
    }
    #[test]
    fn okrag_i_odmowy() {
        let m = "szkic s na XY: okrag 0,0 r=5\nk = wyciagnij s o 2*h\n";
        let (t, _) = zmien(m, "k", 0, 10.0, 16.0).unwrap();
        assert!(t.contains("okrag 0,0 r=8"), "{t}");
        assert!(zmien(m, "k", 2, 4.0, 5.0).is_err(), "wzor");
        assert!(zmien(M, "k", 0, 33.0, 50.0).is_err(), "obwiednia nie zgadza sie");
    }
}
