//! Regula wyboru dla zaznaczonych elementow (zapis kroku z okna: zaokraglij/fazuj/wyciagnij).
//! Regula ma byc czytelna (`rownolegle Z, x=16, y=0`) i trafiac TYLKO w zaznaczony element - sprawdzane na opisach
//! wszystkich elementow bryly tymi samymi tolerancjami co `model::wybor` (polozenie 1e-4 mm, kierunek 1e-6).
//! Kilka elementow = grupy rozdzielone srednikiem (albo).
use crate::elementy::{Element, Opis, Rodzaj};

const TOL: f64 = 1e-4;
const TOL_KAT: f64 = 1e-6;
const OSIE: [&str; 3] = ["x", "y", "z"];
const OSIE_W: [&str; 3] = ["X", "Y", "Z"];

/// Liczba do pliku: do 4 miejsc po przecinku, bez zbednych zer.
pub fn liczba(v: f64) -> String {
    let r = (v * 10000.0).round() / 10000.0;
    let r = if r == 0.0 { 0.0 } else { r };
    let s = format!("{r:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[derive(Clone, Debug, PartialEq)]
enum R {
    Rownolegle(usize),
    Proste,
    Okragle,
    Luki,
    Promien(f64),
    Normalna(usize, f64),
    Plaskie,
    Walcowe,
    /// os, wartosc: caly element w tym polozeniu (min = max = w)
    Wsp(usize, f64),
    Wewnatrz([f64; 3], [f64; 3]),
    /// sciana zawierajaca punkt
    Zawiera([f64; 3]),
}

/// Kontekst do zapisu regul odpornych na zmiany wczesniejszych krokow (prosba 29.11: zmiana kroku w historii
/// nie moze psuc dalszych): skrajne sciany bryly (`na B.gora`) i parametry modelu (`z=wys`, `x=x0+szer`, `z=wys-3`).
#[derive(Clone, Debug, Default)]
pub struct Kontekst {
    /// (nazwa, wartosc) parametrow w kolejnosci z pliku
    pub parametry: Vec<(String, f64)>,
    /// skrajne sciany plaskie bryly: (os, wartosc, tekst np. "na b1.gora")
    pub skrajne: Vec<(usize, f64, String)>,
    /// punkty wewnatrz zaznaczonych scian: (bryla, numer sciany, punkt) - do `zawiera` (kawalek sciany podzielonej)
    pub punkty: Vec<(String, u32, [f64; 3])>,
    /// brzegi zapisane w pliku wzorem: (os, wartosc, wzor) - z prostokatow szkicow i dlugosci wyciagniec (`brzegi_z_tekstu`)
    pub brzegi: Vec<(usize, f64, String)>,
}

/// Wartosc prostego wzoru: wyrazy z parametrow i liczb laczone + i -. None, gdy wzor ma cos wiecej.
fn policz(w: &str, p: &[(String, f64)]) -> Option<f64> {
    let w = w.replace(' ', "");
    if w.is_empty() || w.contains(['*', '/', '(', ')', '^']) { return None; }
    let mut suma = 0.0;
    let mut wyraz = String::new();
    let mut znak = 1.0;
    let mut dodaj = |t: &str, z: f64| -> Option<()> {
        if t.is_empty() { return Some(()); }
        let v = t.parse::<f64>().ok().or_else(|| p.iter().find(|x| x.0 == t).map(|x| x.1))?;
        suma += z * v;
        Some(())
    };
    for c in w.chars() {
        if (c == '+' || c == '-') && !wyraz.is_empty() { dodaj(&wyraz, znak)?; wyraz.clear(); znak = if c == '-' { -1.0 } else { 1.0 }; }
        else if c == '-' && wyraz.is_empty() { znak = -znak; }
        else if c != '+' { wyraz.push(c); }
    }
    dodaj(&wyraz, znak)?;
    Some(suma)
}

/// Brzegi zapisane wzorem w pliku: narozniki prostokatow szkicow (os wg plaszczyzny) i koniec wyciagniecia szkicu
/// (`B = wyciagnij S o WZOR` na plaszczyznie osiowej). Wzor brzegu rozstrzyga niejednoznacznosc liczb (np. szer = gleb).
pub fn brzegi_z_tekstu(tekst: &str, p: &[(String, f64)]) -> Vec<(usize, f64, String)> {
    let mut v = vec![];
    let mut plaszcz: Vec<(String, usize, usize, usize, f64, String)> = vec![]; // nazwa, n, a, b, przesuniecie, wzor przesuniecia
    for l in tekst.lines() {
        let t = l.split('#').next().unwrap_or("").trim();
        if let Some(r) = t.strip_prefix("szkic ") {
            let Some((glowa, el)) = r.split_once(':') else { continue };
            let w: Vec<&str> = glowa.split_whitespace().collect();
            if w.len() < 3 || w[1] != "na" { continue; }
            let (n, a, b) = match w[2] { "XY" => (2, 0, 1), "XZ" => (1, 0, 2), "YZ" => (0, 1, 2), _ => continue };
            let (przes, przes_w) = w.get(3).and_then(|x| x.split_once('=')).map(|(_, e)| (policz(e, p).unwrap_or(0.0), e.to_string())).unwrap_or((0.0, String::new()));
            plaszcz.push((w[0].to_string(), n, a, b, przes, przes_w));
            let e: Vec<&str> = el.split_whitespace().collect();
            if e.first() == Some(&"prostokat") && e.len() == 3 {
                for pt in &e[1..3] {
                    if let Some((x, y)) = pt.split_once(',') {
                        // sama liczba nie jest wzorem (nic nie wnosi) - tylko brzegi z parametrami
                        for (os, wz) in [(a, x), (b, y)] { if wz.parse::<f64>().is_err() { if let Some(val) = policz(wz, p) { v.push((os, val, wz.to_string())); } } }
                    }
                }
            }
        } else if let Some((_, r)) = t.split_once(" = wyciagnij ") {
            let w: Vec<&str> = r.split_whitespace().collect();
            if w.len() >= 3 && w[1] == "o" && w.len() == 3 {
                if let Some(pl) = plaszcz.iter().find(|x| x.0 == w[0]) {
                    if let (Some(d), true) = (policz(w[2], p), w[2].parse::<f64>().is_err()) {
                        let wz = if pl.5.is_empty() || pl.4 == 0.0 { w[2].to_string() } else { format!("{}+{}", pl.5, w[2]) };
                        v.push((pl.1, pl.4 + d, wz));
                    }
                }
            }
        }
    }
    v
}

/// Skrajne sciany plaskie bryly `b` (normalna osiowa, najdalej na zewnatrz) jako odniesienia `na b.gora` itd.
/// `plaskie` - (normalna, srodek) scian plaskich.
pub fn skrajne(b: &str, plaskie: &[([f64; 3], [f64; 3])]) -> Vec<(usize, f64, String)> {
    let nazwy = [["lewa", "prawa"], ["przod", "tyl"], ["dol", "gora"]];
    let mut v = vec![];
    for os in 0..3 {
        for (k, znak) in [(0usize, -1.0), (1, 1.0)] {
            let kand = plaskie.iter().filter(|(n, _)| n[os] * znak > 0.999).map(|(_, s)| s[os]);
            let w = if znak > 0.0 { kand.fold(f64::NEG_INFINITY, f64::max) } else { kand.fold(f64::INFINITY, f64::min) };
            if w.is_finite() { v.push((os, w, format!("na {b}.{}", nazwy[os][k]))); }
        }
    }
    v
}

/// Wartosc jako parametr - tylko przy dokladnym trafieniu (sumy i stale zgadywane z liczb potrafia po cichu wskazac
/// zly element po zmianie, np. 19 = wys+y0 przypadkiem); inaczej liczba.
pub fn wyrazenie(v: f64, p: &[(String, f64)]) -> String {
    p.iter().find(|x| (x.1 - v).abs() < 1e-6).map(|x| x.0.clone()).unwrap_or_else(|| liczba(v))
}

/// Polozenie skrajnej sciany w osi `os` jako wzor: brzeg zapisany w pliku (szkic, wyciagniecie) albo parametr; None - brak.
fn wyrazenie_brzegu(os: usize, v: f64, k: &Kontekst) -> Option<String> {
    if let Some(b) = k.brzegi.iter().find(|b| b.0 == os && (b.1 - v).abs() < 1e-6) { return Some(b.2.clone()); }
    let w = wyrazenie(v, &k.parametry);
    w.parse::<f64>().is_err().then_some(w)
}

/// Polozenie w osi `i` jako wzor bez odniesien do scian (do `wewnatrz` i `x=`): brzeg albo parametr, albo
/// odleglosc od najblizszej skrajnej sciany o znanym wzorze; inaczej liczba.
fn wzor_osi(i: usize, v: f64, k: &Kontekst) -> String {
    if let Some(w) = wyrazenie_brzegu(i, v, k) { return w; }
    let naj = k.skrajne.iter().filter(|s| s.0 == i).min_by(|a, b| (v - a.1).abs().total_cmp(&(v - b.1).abs()));
    if let Some((p, e)) = naj.and_then(|s| wyrazenie_brzegu(i, s.1, k).map(|p| (p, s.1))) {
        let c = v - e;
        if c.abs() < 1e-9 { return p; }
        return format!("{p}{}{}", if c >= 0.0 { "+" } else { "-" }, liczba(c.abs()));
    }
    liczba(v)
}

/// `sciana` - regula dla scian: tam `na B.gora` znaczy "dokladnie ta skrajna sciana", wiec kawalek sciany podzielonej
/// rysunkiem (odcisniecie) zgubilby sie - dla scian zawsze wzor polozenia.
fn tekst_k(r: &R, k: &Kontekst, sciana: bool) -> String {
    match r {
        R::Wsp(i, v) => {
            if !sciana { if let Some((_, _, t)) = k.skrajne.iter().find(|s| s.0 == *i && (s.1 - v).abs() < TOL) { return t.clone(); } }
            if k.parametry.is_empty() && k.brzegi.is_empty() { return tekst(r); }
            // np. 3 mm pod gora = wys-3, 2 mm od prawej = x0+szer-2
            format!("{}={}", OSIE[*i], wzor_osi(*i, *v, k))
        }
        R::Zawiera(p) if !(k.parametry.is_empty() && k.brzegi.is_empty()) => {
            let w = |i: usize, v: f64| wzor_osi(i, v, k).replace(' ', "");
            format!("zawiera {},{},{}", w(0, p[0]), w(1, p[1]), w(2, p[2]))
        }
        R::Wewnatrz(a, b) if !(k.parametry.is_empty() && k.brzegi.is_empty()) => {
            let w = |i: usize, v: f64| wzor_osi(i, v, k).replace(' ', "");
            format!("wewnatrz {},{},{} {},{},{}", w(0, a[0]), w(1, a[1]), w(2, a[2]), w(0, b[0]), w(1, b[1]), w(2, b[2]))
        }
        _ => tekst(r),
    }
}

/// Przepisanie regul polozenia w jednej linii (`x=`, `y=`, `z=` w `krawedzie(...)` i `sciana(...)`): skrajna sciana
/// bryly z chwili tego kroku (`na B.gora`) albo parametr o dokladnie tej wartosci. Reszta linii bez zmian.
pub fn uodpornij_linie(l: &str, k: &Kontekst) -> String {
    let mut nowa = String::new();
    let mut reszta = l;
    while let Some(i) = [reszta.find("krawedzie("), reszta.find("sciana(")].into_iter().flatten().min() {
        let (przed, po) = reszta.split_at(i);
        let sciana = po.starts_with("sciana(");
        let otw = po.find('(').unwrap() + 1;
        let Some(zam) = po[otw..].find(')') else { break };
        nowa.push_str(przed);
        nowa.push_str(&po[..otw]);
        // `wewnatrz a,b,c d,e,f` ma przecinki w liczbach - przepisany w calosci, zanim reszta podzieli sie po przecinkach
        let mut wn = po[otw..otw + zam].to_string();
        if let Some(p) = wn.find("wewnatrz ") {
            let r = &wn[p + 9..];
            // Srednik konczacy czesc reguly nie nalezy do punktu (#18, 2026-12-10): byl liczony do konca zamiany
            // i ginal - `wewnatrz a b; proste, ...` stawalo sie bledem skladni w Obudowie v6 i kolejnym modelu.
            let tok: Vec<&str> = r.split_whitespace().take(2).map(|t| t.trim_end_matches(';')).collect();
            let l: Vec<f64> = tok.iter().flat_map(|t| t.split(',')).filter_map(|x| x.trim_end_matches([';']).parse().ok()).collect();
            if tok.len() == 2 && l.len() == 6 {
                let koniec = p + 9 + r.find(tok[1]).unwrap() + tok[1].len();
                let nowy = tekst_k(&R::Wewnatrz([l[0], l[1], l[2]], [l[3], l[4], l[5]]), k, sciana);
                wn = format!("{}{}{}", &wn[..p], nowy, &wn[koniec..]);
            }
        }
        let wnetrze = wn.as_str();
        let mut slowo = String::new();
        let mut wyn = String::new();
        let zamien = |t: &str| -> String {
            let tr = t.trim();
            let Some((a, b)) = tr.split_once('=') else { return t.to_string() };
            let os = match a.trim() { "x" => 0, "y" => 1, "z" => 2, _ => return t.to_string() };
            let Ok(v) = b.trim().parse::<f64>() else { return t.to_string() };
            let lead = &t[..t.len() - t.trim_start().len()];
            format!("{lead}{}", tekst_k(&R::Wsp(os, v), k, sciana))
        };
        for ch in wnetrze.chars() {
            if ch == ',' || ch == ';' { wyn.push_str(&zamien(&slowo)); wyn.push(ch); slowo.clear(); } else { slowo.push(ch); }
        }
        wyn.push_str(&zamien(&slowo));
        nowa.push_str(&wyn);
        nowa.push(')');
        reszta = &po[otw + zam + 1..];
    }
    nowa.push_str(reszta);
    nowa
}

fn tekst(r: &R) -> String {
    match r {
        R::Rownolegle(i) => format!("rownolegle {}", OSIE_W[*i]),
        R::Proste => "proste".into(),
        R::Okragle => "okragle".into(),
        R::Luki => "luki".into(),
        R::Promien(v) => format!("promien={}", liczba(*v)),
        R::Normalna(i, z) => format!("normalna {}{}", if *z > 0.0 { "+" } else { "-" }, OSIE_W[*i]),
        R::Plaskie => "plaskie".into(),
        R::Walcowe => "walcowe".into(),
        R::Wsp(i, v) => format!("{}={}", OSIE[*i], liczba(*v)),
        R::Wewnatrz(a, b) => format!("wewnatrz {},{},{} {},{},{}", liczba(a[0]), liczba(a[1]), liczba(a[2]), liczba(b[0]), liczba(b[1]), liczba(b[2])),
        R::Zawiera(p) => format!("zawiera {},{},{}", liczba(p[0]), liczba(p[1]), liczba(p[2])),
    }
}

/// Czy opis pasuje do reguly - jak `model::wybor` (z zaokraglonymi liczbami, ktore trafia do pliku).
fn pasuje(o: &Opis, rodzaj: Rodzaj, r: &R) -> bool {
    let zaokr = |v: f64| liczba(v).parse::<f64>().unwrap_or(v);
    match (rodzaj, r) {
        (Rodzaj::Krawedz, R::Rownolegle(i)) => o.typ == "linia" && o.kierunek[*i].abs() > 1.0 - TOL_KAT,
        (Rodzaj::Krawedz, R::Proste) => o.typ == "linia",
        (Rodzaj::Krawedz, R::Okragle) => o.typ == "okrag" || o.typ == "luk",
        (Rodzaj::Krawedz, R::Luki) => o.typ == "luk",
        (Rodzaj::Krawedz, R::Promien(v)) => (o.typ == "okrag" || o.typ == "luk") && (o.promien - zaokr(*v)).abs() <= TOL,
        (Rodzaj::Sciana, R::Promien(v)) => (o.typ == "walec" || o.typ == "kula") && (o.promien - zaokr(*v)).abs() <= TOL,
        (Rodzaj::Sciana, R::Normalna(i, z)) => o.typ == "plaszczyzna" && o.kierunek[*i] * z > 1.0 - TOL_KAT,
        (Rodzaj::Sciana, R::Plaskie) => o.typ == "plaszczyzna",
        (Rodzaj::Sciana, R::Walcowe) => o.typ == "walec",
        (_, R::Wsp(i, v)) => { let v = zaokr(*v); (o.min[*i] - v).abs() <= TOL && (o.max[*i] - v).abs() <= TOL }
        // sciana z punktem wewnatrz (punkt wziety z jej siatki) - z zalozenia tylko ona
        (_, R::Zawiera(_)) => true,
        (_, R::Wewnatrz(a, b)) => (0..3).all(|i| o.min[i] >= zaokr(a[i]) - TOL && o.max[i] <= zaokr(b[i]) + TOL),
        _ => false,
    }
}

fn os_osiowa(v: [f64; 3]) -> Option<(usize, f64)> {
    (0..3).find(|&i| v[i].abs() > 1.0 - TOL_KAT).map(|i| (i, v[i].signum()))
}

/// Reguly dla jednego elementu (bez nawiasow): najprostsze, ktore wybieraja tylko jego sposrod `wszystkie`.
fn reguly_elementu(e: &Element, wszystkie: &[Opis], punkt: Option<[f64; 3]>) -> Vec<R> {
    let o = &e.opis;
    let mut r: Vec<R> = vec![];
    match e.rodzaj {
        Rodzaj::Krawedz => match (o.typ.as_str(), os_osiowa(o.kierunek)) {
            ("linia", Some((i, _))) => {
                r.push(R::Rownolegle(i));
                for j in (0..3).filter(|&j| j != i) { r.push(R::Wsp(j, o.srodek[j])); }
            }
            ("linia", None) => r.push(R::Proste),
            ("okrag" | "luk", Some((i, _))) => {
                r.push(if o.typ == "luk" { R::Luki } else { R::Okragle });
                r.push(R::Promien(o.promien));
                r.push(R::Wsp(i, o.srodek[i]));
            }
            ("okrag" | "luk", None) => { r.push(R::Okragle); r.push(R::Promien(o.promien)); }
            _ => {}
        },
        Rodzaj::Sciana => match (o.typ.as_str(), os_osiowa(o.kierunek)) {
            ("plaszczyzna", Some((i, z))) => { r.push(R::Normalna(i, z)); r.push(R::Wsp(i, o.srodek[i])); }
            ("plaszczyzna", None) => r.push(R::Plaskie),
            ("walec", _) => { r.push(R::Walcowe); r.push(R::Promien(o.promien)); }
            _ => {}
        },
    }
    let ile = |r: &[R]| wszystkie.iter().filter(|x| r.iter().all(|q| pasuje(x, e.rodzaj, q))).count();
    if r.is_empty() || ile(&r) != 1 {
        // sciana z punktem wewnatrz: `zawiera` (ramka obejmowalaby tez kawalki w srodku, np. pierscien wokol odcisku)
        if let (Rodzaj::Sciana, Some(p)) = (e.rodzaj, punkt) { r.push(R::Zawiera(p)); return r; }
        let d = 0.001;
        r.push(R::Wewnatrz([o.min[0] - d, o.min[1] - d, o.min[2] - d], [o.max[0] + d, o.max[1] + d, o.max[2] + d]));
    }
    r
}

/// Tekst regul do nawiasu: `krawedzie(TU)`. `wszystkie` - opisy elementow tego samego rodzaju z tej samej bryly.
pub fn regula(elementy: &[Element], wszystkie: &[Opis]) -> String { regula_k(elementy, wszystkie, &Kontekst::default()) }

/// Jak `regula`, ale polozenia przez skrajne sciany i parametry (odporne na zmiany wczesniejszych krokow).
pub fn regula_k(elementy: &[Element], wszystkie: &[Opis], k: &Kontekst) -> String {
    elementy.iter().map(|e| {
        let p = k.punkty.iter().find(|x| x.0 == e.bryla && x.1 == e.numer && e.rodzaj == Rodzaj::Sciana).map(|x| x.2);
        reguly_elementu(e, wszystkie, p).iter().map(|r| tekst_k(r, k, e.rodzaj == Rodzaj::Sciana)).collect::<Vec<_>>().join(", ")
    }).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod testy {
    use super::*;

    fn kr(typ: &str, srodek: [f64; 3], kierunek: [f64; 3], min: [f64; 3], max: [f64; 3]) -> Opis {
        Opis { typ: typ.into(), srodek, kierunek, min, max, ..Default::default() }
    }

    #[test]
    fn krawedz_pionowa_klocka() {
        // dwie pionowe krawedzie klocka 20x10x5: x=0,y=0 i x=20,y=10
        let a = kr("linia", [0.0, 0.0, 2.5], [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 5.0]);
        let b = kr("linia", [20.0, 10.0, 2.5], [0.0, 0.0, 1.0], [20.0, 10.0, 0.0], [20.0, 10.0, 5.0]);
        let wsz = vec![a.clone(), b.clone()];
        let e = Element { rodzaj: Rodzaj::Krawedz, bryla: "p".into(), numer: 1, opis: a };
        assert_eq!(regula(&[e.clone()], &wsz), "rownolegle Z, x=0, y=0");
        let e2 = Element { opis: b, numer: 2, ..e.clone() };
        assert_eq!(regula(&[e, e2], &wsz), "rownolegle Z, x=0, y=0; rownolegle Z, x=20, y=10");
    }

    #[test]
    fn dwie_wspolliniowe_dostaja_ramke() {
        let a = kr("linia", [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 2.0]);
        let b = kr("linia", [0.0, 0.0, 4.0], [0.0, 0.0, 1.0], [0.0, 0.0, 3.0], [0.0, 0.0, 5.0]);
        let e = Element { rodzaj: Rodzaj::Krawedz, bryla: "p".into(), numer: 1, opis: a.clone() };
        let t = regula(&[e], &[a, b]);
        assert!(t.starts_with("rownolegle Z, x=0, y=0, wewnatrz -0.001,-0.001,-0.001 0.001,0.001,2.001"), "{t}");
    }

    #[test]
    fn odporne_na_zmiany() {
        let p = vec![("wys".to_string(), 22.0), ("x0".to_string(), -25.0), ("szer".to_string(), 50.0), ("y0".to_string(), -3.0)];
        assert_eq!(wyrazenie(22.0, &p), "wys");
        assert_eq!(wyrazenie(19.0, &p), "19", "bez zgadywania sum");
        let k = Kontekst { parametry: p.clone(), skrajne: vec![(2, 22.0, "na b1.gora".into()), (1, -3.0, "na b1.przod".into()), (1, 47.0, "na b1.tyl".into()), (0, 25.0, "na b1.prawa".into())], punkty: vec![], brzegi: brzegi_z_tekstu("szkic s na XY: prostokat x0,y0 x0+szer,y0+gleb\nb1 = wyciagnij s o wys\n", &[p.clone(), vec![("gleb".to_string(), 50.0)]].concat()) };
        assert!(k.brzegi.iter().any(|b| b.0 == 1 && b.2 == "y0+gleb" && (b.1 - 47.0).abs() < 1e-9), "{:?}", k.brzegi);
        assert_eq!(uodpornij_linie("fazuj b1 krawedzie(rownolegle Y, x=23, z=22) d=1", &k), "fazuj b1 krawedzie(rownolegle Y, x=x0+szer-2, na b1.gora) d=1");
        assert_eq!(uodpornij_linie("zaokraglij b1 krawedzie(wewnatrz 23,40,19.999 25.001,45,21) r=2", &k), "zaokraglij b1 krawedzie(wewnatrz x0+szer-2,y0+gleb-7,wys-2.001 x0+szer+0.001,y0+gleb-2,wys-1) r=2");
        let t = uodpornij_linie("fazuj b1 krawedzie(rownolegle X, y=-3, z=22; rownolegle Z, x=25, y=-3) d=3.5 tylko", &k);
        assert_eq!(t, "fazuj b1 krawedzie(rownolegle X, na b1.przod, na b1.gora; rownolegle Z, na b1.prawa, na b1.przod) d=3.5 tylko");
        assert_eq!(uodpornij_linie("wyciagnij b1.sciana(normalna -Z, z=19) o -3.5", &k), "wyciagnij b1.sciana(normalna -Z, z=wys-3) o -3.5");
        // dwie czesci reguly: srednik po punkcie `wewnatrz` zostaje (#18)
        let t = uodpornij_linie("zaokraglij b1 krawedzie(proste, wewnatrz 23,40,19.999 25.001,45,21; rownolegle Z, x=25) r=2", &k);
        assert!(t.contains(",wys-1; rownolegle Z"), "{t}");
        assert_eq!(uodpornij_linie("wyciagnij b1.sciana(normalna +Z, z=22) o 5", &k), "wyciagnij b1.sciana(normalna +Z, z=wys) o 5", "sciana: bez `na`");
        let a = kr("linia", [0.0, 0.0, 5.0], [1.0, 0.0, 0.0], [-10.0, 0.0, 5.0], [10.0, 0.0, 5.0]);
        let e = Element { rodzaj: Rodzaj::Krawedz, bryla: "p".into(), numer: 1, opis: a.clone() };
        let k = Kontekst { parametry: vec![], skrajne: vec![(2, 5.0, "na p.gora".into())], brzegi: vec![], punkty: vec![] };
        assert_eq!(regula_k(&[e], &[a], &k), "rownolegle X, y=0, na p.gora");
    }

    #[test]
    fn sciana_gorna() {
        let g = kr("plaszczyzna", [10.0, 5.0, 5.0], [0.0, 0.0, 1.0], [0.0, 0.0, 5.0], [20.0, 10.0, 5.0]);
        let d = kr("plaszczyzna", [10.0, 5.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [20.0, 10.0, 0.0]);
        let e = Element { rodzaj: Rodzaj::Sciana, bryla: "p".into(), numer: 1, opis: g.clone() };
        assert_eq!(regula(&[e], &[g, d]), "normalna +Z, z=5");
        assert_eq!(liczba(11.124297730643391), "11.1243");
        assert_eq!(liczba(-0.00001), "0");
    }
}
