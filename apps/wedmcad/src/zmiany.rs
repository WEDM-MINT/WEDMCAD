//! Drobne zmiany modelu dla agenta (prosba 2026-12-01: kazda zmiana trwala ~2 min).
//! Przyczyna nie lezala w przebudowie (~2 s), tylko w tym, ze agent przepisywal narzedziem `zapisz` caly plik
//! (~30 tys. znakow, ~18 tys. tokenow) i dostawal z powrotem pelny raport (~22 tys. znakow).
//! Tu: `popraw` podmienia tylko wskazane fragmenty tekstu, a raport po zmianie pokazuje tylko to, co sie zmienilo.

/// Podmienia fragmenty tekstu: kazdy `stary` musi wystepowac w tekscie dokladnie raz (inaczej nie wiadomo, ktory zmienic).
/// Zmiany stosowane po kolei; przy pierwszym bledzie nic nie jest zmieniane.
pub fn zastosuj(tekst: &str, zmiany: &[(String, String)]) -> Result<String, String> {
    if zmiany.is_empty() {
        return Err("podaj co najmniej jedną zmianę (stary, nowy)".into());
    }
    let mut t = tekst.to_string();
    for (i, (stary, nowy)) in zmiany.iter().enumerate() {
        let nr = i + 1;
        if stary.is_empty() {
            return Err(format!("zmiana {nr}: pusty `stary` - podaj fragment istniejącego tekstu (np. ostatnią linię, a w `nowy` ją z dopisanymi krokami)"));
        }
        match t.matches(stary.as_str()).count() {
            1 => t = t.replacen(stary.as_str(), nowy, 1),
            0 => return Err(format!("zmiana {nr}: nie ma w modelu tekstu:\n{stary}\n(musi zgadzać się co do znaku, łącznie ze spacjami; numery linii z podglądu nie są częścią tekstu)")),
            n => return Err(format!("zmiana {nr}: tekst występuje {n} razy - dołóż sąsiednie znaki albo całą linię, żeby był jednoznaczny:\n{stary}")),
        }
    }
    Ok(t)
}

/// Linia raportu bez rzeczy, ktore zmieniaja sie bez zmiany wyniku (czas cechy, numer linii po wstawieniu krokow).
fn klucz(l: &str) -> String {
    let mut s: Vec<&str> = l.split_whitespace().collect();
    if let Some(i) = s.iter().position(|w| *w == "ms") {
        if i > 0 { s.drain(i - 1..=i); }
    }
    if s.len() > 2 && s[1] == "linia" { s.drain(1..=2); }
    s.join(" ")
}

/// Sekcje raportu `wedmcad sprawdz`: (naglowek, linie). Bloki bryl (nazwa + wciete wiersze) sa jednym wpisem.
fn sekcje(r: &str) -> Vec<(String, Vec<String>)> {
    let mut v: Vec<(String, Vec<String>)> = vec![];
    for l in r.lines() {
        if l.trim().is_empty() { continue; }
        if !l.starts_with(' ') {
            v.push((l.to_string(), vec![]));
        } else if let Some((n, linie)) = v.last_mut() {
            // w "Bryły wynikowe" wiersze wciete glebiej naleza do bryly wyzej
            if n.starts_with("Bryły") && l.starts_with("    ") && !linie.is_empty() {
                let o = linie.last_mut().unwrap();
                o.push('\n');
                o.push_str(l);
            } else {
                linie.push(l.to_string());
            }
        }
    }
    v
}

/// Krotki raport po udanej zmianie: wynik, czas i tylko te wiersze (parametry, cechy, bryly), ktore roznia sie
/// od raportu sprzed zmiany. Bez raportu sprzed zmiany - pelny raport.
pub fn krotki_raport(przed: Option<&str>, po: &str) -> String {
    let Some(przed) = przed else { return po.to_string() };
    let stare: std::collections::HashSet<String> = sekcje(przed).into_iter()
        .flat_map(|(_, l)| l).map(|l| klucz(&l)).collect();
    let mut t = String::new();
    let mut usuniete = 0;
    let nowe: std::collections::HashSet<String> = sekcje(po).into_iter().flat_map(|(_, l)| l).map(|l| klucz(&l)).collect();
    for (_, l) in sekcje(przed) {
        usuniete += l.iter().filter(|x| !nowe.contains(&klucz(x))).count();
    }
    for (n, linie) in sekcje(po) {
        if n.starts_with("Model:") { continue; }
        if linie.is_empty() {
            t.push_str(&n);
            t.push('\n');
            continue;
        }
        let zmienione: Vec<&String> = linie.iter().filter(|l| !stare.contains(&klucz(l))).collect();
        if zmienione.is_empty() { continue; }
        t.push_str(&format!("{n} (tylko zmienione)\n"));
        for l in zmienione {
            t.push_str(l);
            t.push('\n');
        }
    }
    if usuniete > 0 {
        t.push_str(&format!("(wierszy raportu, których już nie ma albo się zmieniły: {usuniete}; pełny raport: narzędzie stan)\n"));
    }
    t
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn podmiana_jednoznaczna() {
        let z = |a: &str, b: &str| vec![(a.to_string(), b.to_string())];
        assert_eq!(zastosuj("a = 1\nb = 1\n", &z("a = 1", "a = 2")).unwrap(), "a = 2\nb = 1\n");
        assert!(zastosuj("a = 1\nb = 1\n", &z("= 1", "= 2")).unwrap_err().contains("2 razy"));
        assert!(zastosuj("a = 1\n", &z("c = 1", "c = 2")).unwrap_err().contains("nie ma"));
        assert!(zastosuj("a = 1\n", &[]).is_err());
    }

    #[test]
    fn raport_tylko_zmiany() {
        let przed = "Model: m.bryla\n\nParametry:\n  a = 1 -> 1.000\n  b = 2 -> 2.000\n\nCechy:\n  [OK]    linia 3  k  wyciagnij   1.5 ms  V = 10 mm3\n\n\
Bryły wynikowe:\n  k\n      objętość 10 mm3\n\nCzas przebudowy: 5.0 ms\nWYNIK: model poprawny\n";
        let po = "Model: m.bryla\n\nParametry:\n  a = 1 -> 1.000\n  b = 3 -> 3.000\n\nCechy:\n  [OK]    linia 4  k  wyciagnij   2.5 ms  V = 15 mm3\n\n\
Bryły wynikowe:\n  k\n      objętość 15 mm3\n\nCzas przebudowy: 6.0 ms\nWYNIK: model poprawny\n";
        let r = krotki_raport(Some(przed), po);
        assert!(r.contains("b = 3") && !r.contains("a = 1"), "{r}");
        assert!(r.contains("V = 15") && r.contains("objętość 15") && r.contains("WYNIK"), "{r}");
        // sam czas i numer linii nie sa zmiana
        let po2 = przed.replace("1.5 ms", "9.9 ms").replace("linia 3", "linia 7");
        let r2 = krotki_raport(Some(przed), &po2);
        assert!(!r2.contains("Cechy") && !r2.contains("Parametry"), "{r2}");
    }
}
