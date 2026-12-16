//! Parsowanie elementow szkicu i sciezek (prostokat, okrag, polilinia, szyk) oraz wektorow i osi obrotu.

use super::reguly::{os3, os_nazwa};
use super::typy::*;
use crate::wyr::*;

pub(super) fn wektor3(st: &mut Strumien) -> Result<Pt, String> {
    // X=1 Z=2 (brak = 0) albo a,b,c
    if let Some(Tok { t: T::Id(a), .. }) = st.podglad() {
        if os3(a).is_some() && matches!(st.t.get(st.p + 1), Some(Tok { t: T::S('='), .. })) {
            let mut v = vec![Wyr::Num(0.0), Wyr::Num(0.0), Wyr::Num(0.0)];
            loop {
                let ok = match st.podglad() {
                    Some(Tok { t: T::Id(a), .. }) => os3(a).is_some() && matches!(st.t.get(st.p + 1), Some(Tok { t: T::S('='), .. })),
                    _ => false,
                };
                if !ok {
                    break;
                }
                let o = os_nazwa(st)?;
                st.wymagaj_sym('=')?;
                v[o.idx()] = st.wyr()?;
            }
            return Ok(v);
        }
    }
    st.punkt(3)
}

pub(super) fn os_obrotu(st: &mut Strumien) -> Result<OsObr, String> {
    if let Some(Tok { t: T::Id(a), .. }) = st.podglad() {
        if let Some(o) = os3(a) {
            st.p += 1;
            let przez = if st.bierz_slowo("przez") { Some(st.punkt(3)?) } else { None };
            return Ok(OsObr::Glob(o, przez));
        }
    }
    let a = st.punkt(3)?;
    let b = st.punkt(3)?;
    Ok(OsObr::Dwa(a, b))
}

pub(super) fn segmenty(st: &mut Strumien, wym: usize) -> Result<(Vec<Seg>, bool), String> {
    let mut seg = vec![];
    let mut zam = false;
    loop {
        let stop = match st.podglad() {
            None => true,
            Some(Tok { t: T::S(';'), .. }) => true,
            Some(Tok { t: T::Id(a), .. }) => matches!(norm(a).as_str(), "prostokat" | "okrag" | "kolo" | "polilinia" | "szyk"),
            _ => false,
        };
        if stop {
            break;
        }
        if st.bierz_slowo("zamknieta") || st.bierz_slowo("zamkniety") {
            zam = true;
        } else if st.bierz_slowo("luk") {
            let mid = st.punkt(wym)?;
            let end = st.punkt(wym)?;
            seg.push(Seg::Luk { mid, end });
        } else if st.bierz_slowo("wyb") || st.bierz_slowo("wybrzuszenie") {
            if wym != 2 {
                return Err("wybrzuszenie działa tylko w szkicu płaskim (w ścieżce 3D użyj: łuk P_pośredni P_końcowy)".into());
            }
            let b = st.wyr()?;
            let end = st.punkt(wym)?;
            seg.push(Seg::Wyb { b, end });
        } else {
            seg.push(Seg::Pt(st.punkt(wym)?));
        }
    }
    Ok((seg, zam))
}

pub(super) fn element_szkicu(st: &mut Strumien) -> Result<ElementSzkicu, String> {
    let k = st.id("element szkicu (prostokąt, okrąg, polilinia)")?;
    let el = match norm(&k).as_str() {
        "prostokat" => {
            let a = st.punkt(2)?;
            let b = st.punkt(2)?;
            ElSzk::Prostokat(a, b)
        }
        "okrag" | "kolo" => {
            let c = st.punkt(2)?;
            let r = if st.bierz_slowo("r") {
                st.wymagaj_sym('=')?;
                st.wyr()?
            } else if st.bierz_slowo("d") {
                st.wymagaj_sym('=')?;
                Wyr::Bin('/', Box::new(st.wyr()?), Box::new(Wyr::Num(2.0)))
            } else {
                st.wyr()?
            };
            ElSzk::Okrag { c, r }
        }
        "polilinia" | "linia" => {
            let (seg, zamknieta) = segmenty(st, 2)?;
            ElSzk::Polilinia { seg, zamknieta }
        }
        _ => return Err(format!("nieznany element szkicu '{}' (dozwolone: prostokąt, okrąg, polilinia)", k)),
    };
    let szyk = if st.bierz_slowo("szyk") {
        let n = st.punkt(2)?;
        if !st.bierz_slowo("co") {
            return Err("w szyku szkicu oczekiwano 'co dx,dy' (np. szyk 20,20 co 45,45)".into());
        }
        let d = st.punkt(2)?;
        Some(SzykSzk { n, d })
    } else {
        None
    };
    Ok(ElementSzkicu { el, szyk })
}
