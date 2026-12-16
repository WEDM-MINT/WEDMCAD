//! Parsowanie odwolan do scian i regul wyboru krawedzi/scian oraz nazw osi i kierunkow.

use super::typy::*;
use crate::wyr::*;

pub(super) fn kier(s: &str) -> Option<Kier> {
    Some(match norm(s).as_str() {
        "gora" | "gorna" => Kier::Gora,
        "dol" | "dolna" => Kier::Dol,
        "lewa" | "lewo" => Kier::Lewa,
        "prawa" | "prawo" => Kier::Prawa,
        "przod" | "przednia" => Kier::Przod,
        "tyl" | "tylna" => Kier::Tyl,
        _ => return None,
    })
}
pub(super) fn os3(s: &str) -> Option<Os3> {
    match norm(s).as_str() {
        "x" => Some(Os3::X),
        "y" => Some(Os3::Y),
        "z" => Some(Os3::Z),
        _ => None,
    }
}

pub(super) fn odn(s: &str) -> Result<(String, String), String> {
    match s.split_once('.') {
        Some((a, b)) => Ok((a.to_string(), b.to_string())),
        None => Err(format!("oczekiwano odwołania do ściany w postaci bryła.gora lub bryła.ściana(...), a jest '{}'", s)),
    }
}

pub(super) fn parsuj_odn(st: &mut Strumien, s: &str) -> Result<Odn, String> {
    let (b, w) = odn(s)?;
    if norm(&w) == "sciana" {
        st.wymagaj_sym('(')?;
        let r = reguly(st)?;
        return Ok(Odn { bryla: b, wybor: Wybor::Reguly(r) });
    }
    match kier(&w) {
        Some(k) => Ok(Odn { bryla: b, wybor: Wybor::Kier(k) }),
        None => Err(format!("nieznana ściana '{}' (dozwolone: gora, dol, lewa, prawa, przod, tyl, ściana(reguły))", w)),
    }
}

/// po otwarciu nawiasu '(' czyta reguly rozdzielone przecinkami (razem) i srednikami (albo) do ')'
pub(super) fn reguly(st: &mut Strumien) -> Result<Vec<Regula>, String> {
    let mut grupy = vec![];
    let mut v = vec![];
    loop {
        v.push(regula(st)?);
        if st.bierz_sym(')') {
            break;
        }
        if st.bierz_sym(';') {
            grupy.push(std::mem::take(&mut v));
            continue;
        }
        st.wymagaj_sym(',')?;
    }
    if grupy.is_empty() {
        return Ok(v);
    }
    grupy.push(v);
    Ok(vec![Regula::Lub(grupy)])
}

pub(super) fn os_nazwa(st: &mut Strumien) -> Result<Os3, String> {
    let s = st.id("oś X, Y lub Z")?;
    os3(&s).ok_or_else(|| format!("oczekiwano osi X, Y lub Z, a jest '{}'", s))
}

pub(super) fn regula(st: &mut Strumien) -> Result<Regula, String> {
    let id = st.id("reguła wyboru")?;
    let n = norm(&id);
    Ok(match n.as_str() {
        "wszystkie" | "wszystko" => Regula::Wszystkie,
        "rownolegle" | "rownolegla" | "rownolegly" => Regula::Rownolegle(os_nazwa(st)?),
        "prostopadle" | "prostopadla" => Regula::Prostopadle(os_nazwa(st)?),
        "normalna" => {
            let mut znak = None;
            if st.bierz_sym('+') {
                znak = Some(1.0);
            } else if st.bierz_sym('-') {
                znak = Some(-1.0);
            }
            Regula::Normalna(os_nazwa(st)?, znak)
        }
        "na" => {
            let o = st.id("odwołanie bryła.gora")?;
            Regula::Na(parsuj_odn(st, &o)?)
        }
        "powstale" | "z" | "x" | "y" if n == "powstale" || st.jest_slowo("cechy") || matches!(st.podglad(), Some(Tok { t: T::S('='), .. }) | Some(Tok { t: T::S('<'), .. }) | Some(Tok { t: T::S('>'), .. }) | Some(Tok { t: T::Ge, .. }) | Some(Tok { t: T::Le, .. })) => {
            if n == "powstale" {
                if !st.bierz_slowo("z") {
                    return Err("po 'powstale' oczekiwano 'z cechy NAZWA'".into());
                }
            }
            if n == "powstale" || st.jest_slowo("cechy") {
                if !st.bierz_slowo("cechy") {
                    return Err("oczekiwano 'cechy'".into());
                }
                let c = st.id("nazwa cechy")?;
                Regula::ZCechy(c)
            } else {
                let os = os3(&n).ok_or_else(|| format!("oczekiwano osi X, Y lub Z, a jest '{}'", id))?;
                let por = match st.nast() {
                    Some(Tok { t: T::S('='), .. }) => Por::Rowne,
                    Some(Tok { t: T::S('>'), .. }) => Por::Wieksze,
                    Some(Tok { t: T::S('<'), .. }) => Por::Mniejsze,
                    Some(Tok { t: T::Ge, .. }) => Por::WiekszeRowne,
                    Some(Tok { t: T::Le, .. }) => Por::MniejszeRowne,
                    _ => return Err("oczekiwano =, <, >, <= lub >=".into()),
                };
                Regula::Wsp(os, por, st.wyr()?)
            }
        }
        "okragle" | "kolowe" => Regula::Okragle,
        "proste" | "liniowe" => Regula::Proste,
        "luki" => Regula::Luki,
        "plaskie" => Regula::Plaskie,
        "walcowe" => Regula::Walcowe,
        "promien" => {
            st.wymagaj_sym('=')?;
            Regula::Promien(st.wyr()?)
        }
        "zawiera" => Regula::Zawiera(st.punkt(3)?),
        "wewnatrz" | "w_pudelku" => {
            let a = st.punkt(3)?;
            let b = st.punkt(3)?;
            Regula::Wewnatrz(a, b)
        }
        _ => return Err(format!("nieznana reguła wyboru '{}'. Dozwolone: wszystkie, równolegle X, prostopadle X, normalna Z, na bryła.gora, z=wartość, z>wartość, z cechy NAZWA, okrągłe, proste, łuki, płaskie, walcowe, promień=R, wewnątrz P1 P2", id)),
    })
}
