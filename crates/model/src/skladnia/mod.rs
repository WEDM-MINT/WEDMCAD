//! Analiza skladniowa pliku .bryla -> lista instrukcji (parametry i cechy).
//!
//! Podzial: `typy` (drzewo skladni), `wiersze` (linie logiczne), `reguly` (wybor scian/krawedzi),
//! `elementy` (szkice, wektory, osie), `czasowniki` (polecenia -> `Rodzaj`).

mod czasowniki;
mod elementy;
mod reguly;
mod typy;
mod wiersze;

pub use typy::*;
pub use wiersze::linie_logiczne;

use crate::wyr::*;
use czasowniki::parsuj_czasownik;

const CZASOWNIKI: &[&str] = &[
    "szkic", "sciezka", "wyciagnij", "obroc", "przeciagnij", "przejscie", "loft", "wytnij", "suma", "roznica", "wspolna", "zaokraglij", "fazuj",
    "skorupa", "szyk", "lustro", "przesun", "kopia", "ujednolic", "odcisnij", "wstaw", "wynik",
];
pub const ZAREZERWOWANE: &[&str] = &["mm", "cm", "m", "deg", "st", "rad", "pi"];

pub fn parsuj(src: &str) -> (Vec<Instr>, Vec<BladSkladni>) {
    let mut instr = vec![];
    let mut bledy = vec![];
    for (nr, l) in linie_logiczne(src) {
        match parsuj_linie(nr, &l) {
            Ok(i) => instr.push(i),
            Err(e) => bledy.push(BladSkladni { linia: nr, tekst: e }),
        }
    }
    (instr, bledy)
}

fn jest_czasownik(s: &str) -> bool {
    CZASOWNIKI.contains(&norm(s).as_str())
}

fn parsuj_linie(nr: usize, l: &str) -> Result<Instr, String> {
    let tok = leksyka(l)?;
    let mut st = Strumien::nowy(&tok);
    // opcjonalne slowo "bryla" / "parametr" przed nazwa
    let mut nazwa: Option<String> = None;
    let mut ma_przypisanie = false;
    {
        let t = &tok;
        let mut i = 0;
        if let Some(Tok { t: T::Id(a), .. }) = t.get(0) {
            let na = norm(a);
            if (na == "bryla" || na == "parametr" || na == "cecha") && matches!(t.get(1), Some(Tok { t: T::Id(_), .. })) && matches!(t.get(2), Some(Tok { t: T::S('='), .. })) {
                i = 1;
            }
        }
        if let (Some(Tok { t: T::Id(a), .. }), Some(Tok { t: T::S('='), .. })) = (t.get(i), t.get(i + 1)) {
            nazwa = Some(a.clone());
            ma_przypisanie = true;
            st.p = i + 2;
        }
    }
    if ma_przypisanie {
        let n = nazwa.clone().unwrap();
        let czas_po = match st.podglad() {
            Some(Tok { t: T::Id(v), .. }) if jest_czasownik(v) => true,
            _ => false,
        };
        if !czas_po {
            // parametr
            if ZAREZERWOWANE.contains(&norm(&n).as_str()) {
                return Err(format!("nazwa '{}' jest zarezerwowana (jednostka lub stała)", n));
            }
            if n.contains('.') {
                return Err("nazwa parametru nie może zawierać kropki".into());
            }
            let w = st.wyr()?;
            if !st.koniec() {
                return Err(format!("nadmiarowe znaki po wyrażeniu parametru{}", st.gdzie()));
            }
            let tekst = l.splitn(2, '=').nth(1).unwrap_or("").trim().to_string();
            return Ok(Instr::Param { linia: nr, nazwa: n, wyr: w, tekst });
        }
    }
    let czas = st.id("polecenie")?;
    if !jest_czasownik(&czas) {
        return Err(format!("nieznane polecenie '{}'. Polecenia: szkic, ścieżka, wyciągnij, obróć, przeciągnij, przejście, wytnij, suma, różnica, wspólna, zaokrąglij, fazuj, skorupa, szyk, lustro, przesuń, wstaw, wynik", czas));
    }
    let mut rozlaczne = false;
    let rodzaj = parsuj_czasownik(&norm(&czas), &mut st, &mut nazwa, &mut rozlaczne)?;
    if !st.koniec() {
        return Err(format!("nadmiarowe znaki na końcu polecenia{}", st.gdzie()));
    }
    Ok(Instr::Cecha(Cecha { linia: nr, nazwa, rodzaj, rozlaczne }))
}
