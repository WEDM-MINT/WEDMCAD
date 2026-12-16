//! `wedmcad uodpornij` - przepisanie regul polozenia na odporne (skrajne sciany z chwili kroku, parametry), zeby zmiana
//! wczesniejszych krokow nie psula dalszych (prosba 29.11). Osobno od `main.rs`, zeby dalo sie to sprawdzic testem.
use model::{przebuduj, Model, Opcje, Wynik};
use std::path::Path;

/// Przepisany tekst modelu. `opc.katalog` = folder modelu (`wstaw`, obrazy).
pub fn przepisz(tekst: &str, opc: &Opcje) -> String {
    let w = przebuduj(&Model::z_tekstu(tekst), opc);
    let parametry: Vec<(String, f64)> = w.parametry.iter().map(|p| (p.nazwa.clone(), p.wartosc)).collect();
    let mut out: Vec<String> = vec![];
    for l in tekst.lines() {
        let bryla = l.find(".sciana(").or_else(|| l.find(" krawedzie(")).map(|p| {
            let przed: String = l[..p].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            przed.chars().rev().collect::<String>()
        });
        match bryla.filter(|b| !b.is_empty()) {
            Some(b) => {
                let mut prefiks = out.join("\n");
                prefiks.push('\n');
                let wp = przebuduj(&Model::z_tekstu(&prefiks), opc);
                let pl: Vec<([f64; 3], [f64; 3])> = wp.ksztalty.iter().find(|k| k.0 == b).and_then(|k| k.1.sciany().ok()).unwrap_or_default()
                    .iter().filter(|s| s.typ == model::occt::TypSciany::Plaszczyzna).map(|s| (s.normalna, s.srodek)).collect();
                let k = projekt::reguly::Kontekst { parametry: parametry.clone(), skrajne: projekt::reguly::skrajne(&b, &pl), brzegi: projekt::reguly::brzegi_z_tekstu(&prefiks, &parametry), punkty: vec![] };
                out.push(projekt::reguly::uodpornij_linie(l, &k));
            }
            None => out.push(l.to_string()),
        }
    }
    let mut nowy = out.join("\n");
    nowy.push('\n');
    nowy
}

/// Czy przepisany model daje to samo co stary. Pusty wynik = zgodne; inaczej opis roznicy.
/// Dlaczego (#18, 2026-12-10): `uodpornij --zapisz` zapisywal bez probnej przebudowy - wbrew zasadzie "zapis tylko
/// poprawnego modelu". Uodpornienie zmienia tylko zapis regul, nie ksztalt, wiec kazda roznica brył (np. regula
/// trafila w inna sciane albo w nic) znaczy, ze przepisanie sie nie udalo - wtedy plik ma zostac bez zmian.
pub fn roznice(przed: &Wynik, po: &Wynik) -> Vec<String> {
    let mut r: Vec<String> = po.bledy.iter().map(|b| format!("linia {}: {}", b.linia, b.komunikat)).collect();
    if przed.bryly.len() != po.bryly.len() {
        r.push(format!("liczba brył {} -> {}", przed.bryly.len(), po.bryly.len()));
    }
    for a in &przed.bryly {
        let Some(b) = po.bryly.iter().find(|b| b.nazwa == a.nazwa) else {
            r.push(format!("bryła {} zniknęła", a.nazwa));
            continue;
        };
        // Tolerancje: objetosc wzglednie (OCCT liczy ja calkowaniem - drobny szum przy innej kolejnosci scian),
        // obwiednia 0,001 mm (dokladnosc zapisu liczb w regulach).
        let dv = (a.objetosc - b.objetosc).abs();
        if dv > 1e-6 * a.objetosc.abs().max(1.0) {
            r.push(format!("bryła {}: objętość {:.3} -> {:.3}", a.nazwa, a.objetosc, b.objetosc));
        }
        let rozne_obw = (0..3).any(|i| (a.obwiednia_min[i] - b.obwiednia_min[i]).abs() > 1e-3 || (a.obwiednia_max[i] - b.obwiednia_max[i]).abs() > 1e-3);
        if rozne_obw {
            r.push(format!("bryła {}: wymiary {:?}..{:?} -> {:?}..{:?}", a.nazwa, a.obwiednia_min, a.obwiednia_max, b.obwiednia_min, b.obwiednia_max));
        }
        if a.liczba_scian != b.liczba_scian {
            r.push(format!("bryła {}: liczba ścian {} -> {}", a.nazwa, a.liczba_scian, b.liczba_scian));
        }
    }
    r
}

/// `uodpornij --zapisz`: zapis tylko poprawnego i niezmienionego co do ksztaltu modelu; poprzednia wersja w `.historia/`.
/// Plik zmieniony w czasie liczenia (okno, agent) nie jest nadpisywany (#18, jak okno w #11).
/// `Ok(false)` = reguly juz byly odporne, plik bez zmian.
pub fn zapisz(sc: &Path, tekst: &str, opc: &Opcje) -> Result<bool, String> {
    let przed = przebuduj(&Model::z_tekstu(tekst), opc);
    if !przed.ok() {
        return Err("model ma błędy - uodpornienie liczy reguły z poprawnego modelu; najpierw popraw model. Plik NIE został zmieniony.".into());
    }
    let nowy = przepisz(tekst, opc);
    if nowy == tekst {
        return Ok(false);
    }
    let r = roznice(&przed, &przebuduj(&Model::z_tekstu(&nowy), opc));
    if !r.is_empty() {
        return Err(format!("przepisany model daje inny wynik niż obecny - plik NIE został zmieniony:\n  {}", r.join("\n  ")));
    }
    // Sprawdzenie przed `do_historii`: plik zmieniony w czasie liczenia (okno, agent) nie trafia do historii jako
    // "poprzednia wersja" i nie jest nadpisywany - `zapisz_jesli_bez_zmian` zwraca wtedy blad z wyjasnieniem.
    if std::fs::read_to_string(sc).unwrap_or_default() == tekst {
        projekt::wersje::do_historii(sc);
    }
    projekt::zapis::zapisz_jesli_bez_zmian(sc, tekst, &nowy).map(|_| true)
}

#[cfg(test)]
mod testy {
    use super::*;

    // Plyta z otworem w gornej scianie: regula `z=10` jest liczba - uodpornienie zamienia ja na `wys`.
    const MODEL: &str = "wys = 10\nszkic s1 na XY: prostokat 0,0 40,30\nbryla p = wyciagnij s1 o wys\nwyciagnij p.sciana(normalna +Z, z=10) o 2\n";

    fn folder(nazwa: &str) -> std::path::PathBuf {
        let k = std::env::temp_dir().join(format!("wedmcad_uodp_{nazwa}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        k
    }

    #[test]
    fn zapisuje_przepisany_model_o_tym_samym_ksztalcie() {
        let k = folder("ok");
        let sc = k.join("m.bryla");
        std::fs::write(&sc, MODEL).unwrap();
        let opc = Opcje { katalog: k.clone(), ..Opcje::default() };
        assert!(zapisz(&sc, MODEL, &opc).unwrap());
        let t = std::fs::read_to_string(&sc).unwrap();
        assert!(t.contains("z=wys)"), "reguła nie przepisana:\n{t}");
        assert!(przebuduj(&Model::z_tekstu(&t), &opc).ok());
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn roznica_ksztaltu_albo_blad_wstrzymuje_zapis() {
        let opc = Opcje::default();
        let przed = przebuduj(&Model::z_tekstu(MODEL), &opc);
        assert!(roznice(&przed, &przed).is_empty());
        // regula trafiajaca w inna sciane - ksztalt inny
        let inny = przebuduj(&Model::z_tekstu(&MODEL.replace("normalna +Z, z=10", "normalna -Z, z=0")), &opc);
        assert!(roznice(&przed, &inny).iter().any(|r| r.contains("wymiary")), "{:?}", roznice(&przed, &inny));
        // regula nietrafiajaca w nic - blad modelu
        let zly = przebuduj(&Model::z_tekstu(&MODEL.replace("z=10", "z=99")), &opc);
        assert!(!zly.ok() && !roznice(&przed, &zly).is_empty());
    }

    #[test]
    fn model_z_bledem_i_zmiana_w_miedzyczasie_zostawiaja_plik() {
        let k = folder("blad");
        let sc = k.join("m.bryla");
        let opc = Opcje { katalog: k.clone(), ..Opcje::default() };
        let zly = MODEL.replace("z=10", "z=99");
        std::fs::write(&sc, &zly).unwrap();
        assert!(zapisz(&sc, &zly, &opc).unwrap_err().contains("NIE"));
        assert_eq!(std::fs::read_to_string(&sc).unwrap(), zly);
        // plik zmieniony (np. przez okno) po odczycie przez uodpornij
        std::fs::write(&sc, "inny\n").unwrap();
        assert!(zapisz(&sc, MODEL, &opc).is_err());
        assert_eq!(std::fs::read_to_string(&sc).unwrap(), "inny\n");
        assert!(!k.join(".historia").exists(), "zmieniony plik nie powinien trafić do historii");
        let _ = std::fs::remove_dir_all(&k);
    }
}
