//! Parsowanie czasownikow (poleceń): wyciagnij, obroc, wytnij, suma, zaokraglij, szyk itd. -> `Rodzaj`.

use super::elementy::*;
use super::reguly::*;
use super::typy::*;
use crate::wyr::*;

pub(super) fn nazwa_lub_blad(nazwa: &Option<String>, czas: &str) -> Result<String, String> {
    nazwa.clone().ok_or_else(|| format!("polecenie '{}' tworzy nową bryłę - podaj nazwę: NAZWA = {} ...", czas, czas))
}

pub(super) fn parsuj_czasownik(czas: &str, st: &mut Strumien, nazwa: &mut Option<String>, rozl: &mut bool) -> Result<Rodzaj, String> {
    Ok(match czas {
        "szkic" => {
            let n = st.id("nazwa szkicu")?;
            *nazwa = Some(n);
            if !st.bierz_slowo("na") {
                return Err("po nazwie szkicu oczekiwano 'na XY' (albo XZ, YZ, bryła.gora)".into());
            }
            let pl = st.id("płaszczyzna XY/XZ/YZ lub bryła.gora")?;
            let mut przes = None;
            let mut plan = match norm(&pl).as_str() {
                "xy" => Plan::Std { pl: Pl::XY, przes: None },
                "xz" => Plan::Std { pl: Pl::XZ, przes: None },
                "yz" => Plan::Std { pl: Pl::YZ, przes: None },
                _ => Plan::Sciana(parsuj_odn(st, &pl)?),
            };
            // przesuniecie: z=.. / y=.. / x=.. / przes=..
            loop {
                let jest = match (st.podglad(), st.t.get(st.p + 1)) {
                    (Some(Tok { t: T::Id(a), .. }), Some(Tok { t: T::S('='), .. })) => matches!(norm(a).as_str(), "x" | "y" | "z" | "przes" | "przesuniecie" | "offset"),
                    _ => false,
                };
                if !jest {
                    break;
                }
                st.p += 2;
                przes = Some(st.wyr()?);
            }
            if let Plan::Std { przes: p, .. } = &mut plan {
                *p = przes;
            } else if przes.is_some() {
                return Err("przesunięcie dotyczy tylko płaszczyzn XY/XZ/YZ".into());
            }
            st.wymagaj_sym(':').map_err(|_| "po płaszczyźnie szkicu oczekiwano dwukropka ':' i elementów (prostokąt, okrąg, polilinia)".to_string())?;
            let mut el = vec![];
            while !st.koniec() {
                if st.bierz_sym(';') {
                    continue;
                }
                el.push(element_szkicu(st)?);
            }
            if el.is_empty() {
                return Err("szkic nie ma żadnych elementów".into());
            }
            Rodzaj::Szkic { plan, el }
        }
        "sciezka" => {
            let n = st.id("nazwa ścieżki")?;
            *nazwa = Some(n);
            st.wymagaj_sym(':')?;
            if st.bierz_slowo("polilinia") {}
            let (seg, zam) = segmenty(st, 3)?;
            Rodzaj::Sciezka { seg, zamknieta: zam }
        }
        "wyciagnij" => {
            let szkic = st.id("nazwa szkicu")?;
            if szkic.contains('.') {
                // wyciagnij BRYLA.sciana(REGULY) o D  /  BRYLA.gora o D
                let odn = parsuj_odn(st, &szkic)?;
                if !(st.bierz_slowo("o") || st.bierz_slowo("dlugosc")) {
                    return Err("oczekiwano 'o ODLEGŁOŚĆ' (dodatnia dodaje materiał, ujemna zabiera)".into());
                }
                st.bierz_sym('=');
                let dl = st.wyr()?;
                if st.bierz_slowo("rozlaczne") { *rozl = true; }
                return Ok(Rodzaj::WyciagnijSciane { odn, dl });
            }
            let (mut dl, mut sym, mut prz, mut poch, mut do_b) = (None, false, false, None, None);
            while !st.koniec() {
                if st.bierz_slowo("o") || st.bierz_slowo("dlugosc") || st.bierz_slowo("wysokosc") {
                    st.bierz_sym('=');
                    dl = Some(st.wyr()?);
                } else if st.bierz_slowo("symetrycznie") {
                    sym = true;
                } else if st.bierz_slowo("przeciwnie") {
                    prz = true;
                } else if st.bierz_slowo("pochylenie") || st.bierz_slowo("pochyl") {
                    st.wymagaj_sym('=')?;
                    poch = Some(st.wyr()?);
                } else if st.bierz_slowo("do") {
                    do_b = Some(st.id("nazwa bryły")?);
                } else if st.bierz_slowo("rozlaczne") {
                    *rozl = true;
                } else {
                    break;
                }
            }
            let dl = dl.ok_or("brak długości wyciągnięcia: dodaj 'o DŁUGOŚĆ'")?;
            if do_b.is_none() {
                nazwa_lub_blad(nazwa, "wyciagnij")?;
            }
            Rodzaj::Wyciagnij { szkic, dl, sym, przeciwnie: prz, pochylenie: poch, do_bryly: do_b }
        }
        "obroc" => {
            let a = st.id("nazwa szkicu lub bryły")?;
            if !st.bierz_slowo("wokol") {
                return Err("oczekiwano 'wokół OŚ' (X, Y, Z albo dwa punkty)".into());
            }
            let os = os_obrotu(st)?;
            let mut kat = None;
            while !st.koniec() {
                if st.bierz_slowo("kat") {
                    st.wymagaj_sym('=')?;
                    kat = Some(st.wyr()?);
                } else if st.bierz_slowo("rozlaczne") {
                    *rozl = true;
                } else {
                    break;
                }
            }
            // rozroznienie szkic/bryla nastapi przy przebudowie
            Rodzaj::Obrot { szkic: a, os, kat }
        }
        "przeciagnij" => {
            nazwa_lub_blad(nazwa, "przeciagnij")?;
            let szkic = st.id("nazwa szkicu profilu")?;
            if !st.bierz_slowo("po") {
                return Err("oczekiwano 'po ŚCIEŻKA'".into());
            }
            let s = st.id("nazwa ścieżki")?;
            Rodzaj::Przeciagnij { szkic, sciezka: s }
        }
        "przejscie" | "loft" => {
            nazwa_lub_blad(nazwa, "przejscie")?;
            let mut v = vec![];
            let mut gl = false;
            while !st.koniec() {
                if st.bierz_slowo("gladkie") {
                    gl = true;
                } else if st.bierz_slowo("rozlaczne") {
                    *rozl = true;
                } else {
                    v.push(st.id("nazwa szkicu")?);
                }
            }
            if v.len() < 2 {
                return Err("przejście wymaga co najmniej dwóch szkiców".into());
            }
            Rodzaj::Przejscie { szkice: v, gladkie: gl }
        }
        "wytnij" => {
            let szkic = st.id("nazwa szkicu")?;
            let (mut cel, mut gleb, mut sym, mut prz) = (None, None, false, false);
            while !st.koniec() {
                if st.bierz_slowo("przez") {
                    cel = Some(st.id("nazwa bryły")?);
                } else if st.bierz_slowo("w") {
                    cel = Some(st.id("nazwa bryły")?);
                } else if st.bierz_slowo("o") || st.bierz_slowo("glebokosc") {
                    st.bierz_sym('=');
                    gleb = Some(st.wyr()?);
                } else if st.bierz_slowo("symetrycznie") {
                    sym = true;
                } else if st.bierz_slowo("przeciwnie") {
                    prz = true;
                } else if st.bierz_slowo("rozlaczne") {
                    *rozl = true;
                } else {
                    break;
                }
            }
            let cel = cel.ok_or("brak bryły do cięcia: dodaj 'przez BRYŁA' (na wylot) lub 'w BRYŁA o GŁĘBOKOŚĆ'")?;
            Rodzaj::Wytnij { szkic, cel, glebokosc: gleb, sym, przeciwnie: prz }
        }
        "suma" | "roznica" | "wspolna" => {
            nazwa_lub_blad(nazwa, czas)?;
            let mut a = vec![];
            let mut zach = false;
            while !st.koniec() {
                if st.bierz_slowo("zachowaj") {
                    zach = true;
                } else if st.bierz_slowo("rozlaczne") {
                    *rozl = true;
                } else {
                    a.push(st.id("nazwa bryły")?);
                }
            }
            if a.len() < 2 {
                return Err(format!("{} wymaga co najmniej dwóch brył", czas));
            }
            let op = match czas {
                "suma" => Op::Suma,
                "roznica" => Op::Roznica,
                _ => Op::Wspolna,
            };
            Rodzaj::Logika { op, args: a, zachowaj: zach }
        }
        "zaokraglij" | "fazuj" => {
            let b = st.id("nazwa bryły")?;
            let faz = czas == "fazuj";
            let (mut reg, mut r, mut tylko) = (None, None, false);
            while !st.koniec() {
                if st.bierz_slowo("tylko") {
                    tylko = true;
                } else if st.bierz_slowo("krawedzie") || st.bierz_slowo("krawedz") {
                    st.wymagaj_sym('(')?;
                    reg = Some(reguly(st)?);
                } else if st.bierz_slowo("r") || st.bierz_slowo("d") {
                    st.wymagaj_sym('=')?;
                    r = Some(st.wyr()?);
                } else {
                    break;
                }
            }
            let reguly = reg.ok_or("brak wyboru krawędzi: dodaj krawedzie(reguły), np. krawedzie(równolegle Z)")?;
            let r = r.ok_or(if faz { "brak wymiaru fazy: dodaj d=WARTOŚĆ" } else { "brak promienia: dodaj r=WARTOŚĆ" })?;
            Rodzaj::Zaokr { bryla: b, reguly, r, faz, tylko }
        }
        "skorupa" => {
            let b = st.id("nazwa bryły")?;
            let (mut g, mut otw, mut zew) = (None, vec![], false);
            while !st.koniec() {
                if st.bierz_slowo("grubosc") || st.bierz_slowo("g") {
                    st.wymagaj_sym('=')?;
                    g = Some(st.wyr()?);
                } else if st.bierz_slowo("otwarte") || st.bierz_slowo("otwarta") {
                    st.wymagaj_sym('(')?;
                    otw = reguly(st)?;
                } else if st.bierz_slowo("nazewnatrz") {
                    zew = true;
                } else if st.bierz_slowo("na") && st.bierz_slowo("zewnatrz") {
                    zew = true;
                } else {
                    break;
                }
            }
            let g = g.ok_or("brak grubości: dodaj grubość=WARTOŚĆ")?;
            Rodzaj::Skorupa { bryla: b, grub: g, otwarte: otw, na_zewnatrz: zew }
        }
        "szyk" => {
            let b = st.id("nazwa bryły")?;
            if st.bierz_slowo("liniowy") {
                let mut g = vec![];
                while !st.koniec() {
                    let n = st.wyr()?;
                    if !st.bierz_slowo("co") {
                        return Err("w szyku liniowym oczekiwano 'N co WEKTOR' (np. szyk b liniowy 20 co X=45 20 co Y=45)".into());
                    }
                    let v = wektor3(st)?;
                    g.push((n, v));
                    if g.len() == 3 {
                        break;
                    }
                }
                if g.is_empty() {
                    return Err("szyk liniowy: podaj 'N co WEKTOR'".into());
                }
                Rodzaj::SzykLin { bryla: b, grupy: g }
            } else if st.bierz_slowo("kolowy") {
                let n = st.wyr()?;
                if !st.bierz_slowo("wokol") {
                    return Err("szyk kołowy: oczekiwano 'wokół OŚ'".into());
                }
                let os = os_obrotu(st)?;
                let mut kat = None;
                if st.bierz_slowo("kat") {
                    st.wymagaj_sym('=')?;
                    kat = Some(st.wyr()?);
                }
                Rodzaj::SzykKol { bryla: b, n, os, kat }
            } else {
                return Err("po nazwie bryły oczekiwano 'liniowy' lub 'kołowy'".into());
            }
        }
        "lustro" => {
            let b = st.id("nazwa bryły")?;
            if !st.bierz_slowo("wzgledem") {
                return Err("oczekiwano 'względem XY' (albo XZ, YZ)".into());
            }
            let p = st.id("płaszczyzna XY/XZ/YZ")?;
            let pl = match norm(&p).as_str() {
                "xy" => Pl::XY,
                "xz" => Pl::XZ,
                "yz" => Pl::YZ,
                _ => return Err("płaszczyzna lustra: XY, XZ lub YZ".into()),
            };
            let (mut przes, mut dodaj) = (None, false);
            while !st.koniec() {
                let jest = matches!((st.podglad(), st.t.get(st.p + 1)), (Some(Tok { t: T::Id(a), .. }), Some(Tok { t: T::S('='), .. })) if matches!(norm(a).as_str(), "x" | "y" | "z" | "przes" | "przesuniecie"));
                if jest {
                    st.p += 2;
                    przes = Some(st.wyr()?);
                } else if st.bierz_slowo("dodaj") {
                    dodaj = true;
                } else {
                    break;
                }
            }
            if !dodaj {
                nazwa_lub_blad(nazwa, "lustro")?;
            }
            Rodzaj::Lustro { bryla: b, pl, przes, dodaj }
        }
        "przesun" => {
            let b = st.id("nazwa bryły")?;
            if !st.bierz_slowo("o") {
                return Err("oczekiwano 'o WEKTOR' (np. przesuń b o 10,0,5 albo o X=10 Z=5)".into());
            }
            let v = wektor3(st)?;
            Rodzaj::Przesun { bryla: b, v }
        }
        "ujednolic" => {
            let b = st.id("nazwa bryły")?;
            let reguly = if st.bierz_slowo("krawedzie") || st.bierz_slowo("krawedz") { st.wymagaj_sym('(')?; Some(reguly(st)?) } else { None };
            Rodzaj::Ujednolic { bryla: b, reguly }
        }
        "kopia" => {
            nazwa_lub_blad(nazwa, "kopia")?;
            let b = st.id("nazwa bryły")?;
            let v = if st.bierz_slowo("o") { Some(wektor3(st)?) } else { None };
            Rodzaj::Kopia { bryla: b, v }
        }
        "odcisnij" => {
            let s = st.id("nazwa szkicu")?;
            if !st.bierz_slowo("na") {
                return Err("oczekiwano 'na BRYŁA' (np. odciśnij szkic1 na plyta)".into());
            }
            let b = st.id("nazwa bryły")?;
            Rodzaj::Odcisnij { szkic: s, bryla: b }
        }
        "wstaw" => {
            nazwa_lub_blad(nazwa, "wstaw")?;
            let plik = st.tekst("ścieżka pliku .bryła lub .step")?;
            let mut par = vec![];
            while !st.koniec() {
                if st.bierz_slowo("rozlaczne") {
                    *rozl = true;
                    continue;
                }
                let n = st.id("nazwa parametru")?;
                st.wymagaj_sym('=')?;
                par.push((n, st.wyr()?));
            }
            Rodzaj::Wstaw { plik, par }
        }
        "wynik" => {
            let mut v = vec![];
            while !st.koniec() {
                v.push(st.id("nazwa bryły")?);
            }
            Rodzaj::Wynik(v)
        }
        _ => unreachable!(),
    })
}
