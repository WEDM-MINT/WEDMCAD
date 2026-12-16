//! Zaokraglenie / faza TYLKO wskazanych krawedzi (prosba uzytkownika 2026-11-29: "nie wszystkie jak leci").
//! OCCT zawsze rozciaga zaokraglenie na krawedzie styczne (gladki obwod). Gdy lancuch wychodzi poza wskazane,
//! kazda taka krawedz prosta miedzy dwiema plaskimi scianami dostaje osobny profil (luk albo faza) wyciagniety
//! wzdluz samej krawedzi: wypukla - wyciecie, wklesla - dodanie materialu. Reszta wskazanych - zwykle zaokraglenie.
use occt::{Element, Kontur, Ksztalt, Logika, TypKrawedzi, TypSciany};

use crate::wektor::{cross, dod, dot, normalizuj, sub, P};

/// Profil w punkcie `a` krawedzi: u1, u2 - kierunki w scianach od krawedzi; r - promien albo wymiar fazy.
pub fn profil(a: P, u1: P, u2: P, r: f64, faz: bool) -> Kontur {
    if faz {
        let (t1, t2) = (dod(a, u1, r), dod(a, u2, r));
        return Kontur { elementy: vec![Element::Linia(a, t1), Element::Linia(t1, t2), Element::Linia(t2, a)], zamkniety: true };
    }
    let alfa = dot(u1, u2).clamp(-0.999, 0.999).acos();
    let s = r / (alfa / 2.0).tan();
    let (t1, t2) = (dod(a, u1, s), dod(a, u2, s));
    let c = dod(a, normalizuj(dod(u1, u2, 1.0)), r / (alfa / 2.0).sin());
    let m = dod(c, normalizuj(sub(a, c)), r);
    Kontur { elementy: vec![Element::Linia(a, t1), Element::Luk(t1, m, t2), Element::Linia(t2, a)], zamkniety: true }
}

/// Najdalszy zasieg sciany od punktu `m` w kierunku `u` (z obwiedni).
fn zasieg(f: &occt::InfoSciany, m: P, u: P) -> f64 {
    (0..8).map(|i| { let c = [if i & 1 == 0 { f.min[0] } else { f.max[0] }, if i & 2 == 0 { f.min[1] } else { f.max[1] }, if i & 4 == 0 { f.min[2] } else { f.max[2] }]; dot(sub(c, m), u) }).fold(f64::NEG_INFINITY, f64::max)
}

/// Bryla do wyciecia (true) albo dodania (false) dla jednej krawedzi `e` (numer 1..): profil luku/fazy wzdluz krawedzi.
/// Prosta miedzy dwiema plaskimi scianami - wyciagniecie profilu; luk miedzy sciana plaska a walcowa (np. gorna krawedz
/// zaokraglonego wystepu) - obrot profilu wokol osi luku. Kierunki w scianach i wypuklosc sprawdzane geometria (OCCT).
fn pryzma(b: &Ksztalt, e: i32, r: f64, faz: bool, fid: i32) -> Result<(Ksztalt, bool), String> {
    let kr = b.krawedzie()?;
    let k = kr.get(e as usize - 1).ok_or("wewnętrzny błąd: brak krawędzi")?;
    let blad = || "profil wzdłuż krawędzi: krawędź musi być prosta między dwiema płaskimi ścianami albo łukiem między ścianą płaską i walcową".to_string();
    let sc = b.sciany()?;
    let przy: Vec<usize> = (1..=sc.len()).filter(|&j| b.krawedzie_sciany(j).contains(&e)).collect();
    if przy.len() != 2 { return Err(blad()); }
    let (a, kon, srodek_kr) = b.konce_i_srodek(e as usize).ok_or_else(blad)?;
    let eps = (r * 0.1).clamp(0.005, 0.05);
    // kierunek w scianie `j` od punktu `m`: ten ze znakow `u`, ktory prowadzi w glab sciany
    let w_scianie = |j: usize, m: P, u: P| -> Option<P> {
        if b.sciana_zawiera(j, dod(m, u, eps)) { Some(u) } else if b.sciana_zawiera(j, dod(m, u, -eps)) { Some([-u[0], -u[1], -u[2]]) } else { None }
    };
    let typy = (sc[przy[0] - 1].typ, sc[przy[1] - 1].typ);
    match k.typ {
        TypKrawedzi::Linia if typy == (TypSciany::Plaszczyzna, TypSciany::Plaszczyzna) => {
            let t = normalizuj(k.kierunek);
            let m = k.srodek;
            let (f1, f2) = (&sc[przy[0] - 1], &sc[przy[1] - 1]);
            let u1 = w_scianie(przy[0], m, normalizuj(cross(f1.normalna, t))).ok_or_else(blad)?;
            let u2 = w_scianie(przy[1], m, normalizuj(cross(f2.normalna, t))).ok_or_else(blad)?;
            let wypukla = b.w_bryle(dod(m, normalizuj(dod(u1, u2, 1.0)), eps));
            sprawdz_rozmiar(r, faz, u1, u2, zasieg(f1, m, u1), zasieg(f2, m, u2))?;
            let (start, koniec) = if dot(sub(kon, a), t) >= 0.0 { (a, kon) } else { (kon, a) };
            // konce przy plaskiej scianie nierownoleglej do krawedzi: przedluzenie i przyciecie ta sciana (licowanie)
            let kp: Vec<Option<(P, P)>> = [start, koniec].iter().map(|p| sciana_konca(b, e, *p, &przy).filter(|(n, _)| dot(*n, t).abs() > 0.2)).collect();
            let ext = 3.0 * r + 1.0;
            let (ea, eb) = (if kp[0].is_some() { ext } else { 0.0 }, if kp[1].is_some() { ext } else { 0.0 });
            let p = Ksztalt::profil(&[profil(dod(start, t, -ea), u1, u2, r, faz)], fid)?;
            let dl = k.dlugosc + ea + eb;
            let w = p.wyciagnij([t[0] * dl, t[1] * dl, t[2] * dl], fid)?;
            let l = 10.0 * (k.dlugosc + r + 10.0);
            Ok((przytnij_konce(w, &kp, m, l, fid)?, wypukla))
        }
        TypKrawedzi::Luk | TypKrawedzi::Okrag if matches!(typy, (TypSciany::Plaszczyzna, TypSciany::Walec) | (TypSciany::Walec, TypSciany::Plaszczyzna)) => {
            if (dot(sub(kon, a), sub(kon, a))).sqrt() < 1e-9 { return Err("pełny okrąg - zwykła metoda".into()); }
            let (jp, jw) = if typy.0 == TypSciany::Plaszczyzna { (przy[0], przy[1]) } else { (przy[1], przy[0]) };
            let (c, os) = (k.srodek, normalizuj(k.kierunek));
            let radial = |p: P| { let d = sub(p, c); normalizuj(dod(d, os, -dot(d, os))) };
            // kat luku od a do kon (dodatni wokol `os`), srodek luku do sprawdzenia kierunku
            let (e1, e2) = (radial(a), cross(os, radial(a)));
            let rb = radial(kon);
            let mut kat = dot(rb, e2).atan2(dot(rb, e1));
            if kat <= 0.0 { kat += std::f64::consts::TAU; }
            // kierunek: srodek krawedzi (z OCCT) lezy w polowie luku po dodatniej stronie albo po ujemnej
            let rs = radial(srodek_kr);
            let mut ks = dot(rs, e2).atan2(dot(rs, e1));
            if ks <= 0.0 { ks += std::f64::consts::TAU; }
            let (os_obr, kat) = if ks < kat { (os, kat) } else { ([-os[0], -os[1], -os[2]], std::f64::consts::TAU - kat) };
            let m = srodek_kr;
            let u1m = w_scianie(jp, m, radial(m)).ok_or_else(blad)?;
            let u2 = w_scianie(jw, m, os).ok_or_else(blad)?;
            let wypukla = b.w_bryle(dod(m, normalizuj(dod(u1m, u2, 1.0)), eps));
            sprawdz_rozmiar(r, faz, u1m, u2, zasieg(&sc[jp - 1], m, u1m), zasieg(&sc[jw - 1], m, u2))?;
            // profil w punkcie poczatkowym (kierunek w plaskiej scianie: promieniowo, z tym samym zwrotem co w srodku)
            let zwrot = if dot(u1m, radial(m)) > 0.0 { 1.0 } else { -1.0 };
            let u1 = radial(a).map(|x| x * zwrot);
            // konce przy plaskiej scianie (np. sciana wciecia): obrot przedluzony i przyciety ta sciana (licowanie, bez trojkata)
            let styczna = |p: P| cross(os_obr, radial(p));
            let kp: Vec<Option<(P, P)>> = [a, kon].iter().map(|p| sciana_konca(b, e, *p, &przy).filter(|(n, _)| dot(*n, styczna(*p)).abs() > 0.2)).collect();
            let ext = 25.0f64.min((std::f64::consts::TAU - kat).to_degrees() / 2.0 - 1.0).max(0.0);
            let (ea, eb) = (if kp[0].is_some() { ext } else { 0.0 }, if kp[1].is_some() { ext } else { 0.0 });
            let p = Ksztalt::profil(&[profil(a, u1, u2, r, faz)], fid)?;
            let p = if ea > 0.0 { p.przeksztalc(&occt::mac::obrot(c, os_obr, -ea), fid)? } else { p };
            let w = p.obroc_profil(c, os_obr, kat.to_degrees() + ea + eb, fid)?;
            let l = 10.0 * (k.promien + r + 10.0);
            Ok((przytnij_konce(w, &kp, m, l, fid)?, wypukla))
        }
        _ => Err(blad()),
    }
}

/// Plaska sciana schodzaca sie z krawedzia `e` w jej koncu `p` (poza scianami `przy` samej krawedzi): (normalna, punkt).
/// Do niej przycinany jest koniec profilu, zeby faza/zaokraglenie licowaly z istniejaca sciana (bez trojkata na koncu).
fn sciana_konca(b: &Ksztalt, e: i32, p: P, przy: &[usize]) -> Option<(P, P)> {
    let sc = b.sciany().ok()?;
    let n_kr = b.krawedzie().ok()?.len();
    let blisko = |q: P| dot(sub(q, p), sub(q, p)) < 1e-10;
    for e2 in (1..=n_kr as i32).filter(|x| *x != e) {
        let Some((a2, b2)) = b.konce_krawedzi(e2 as usize) else { continue };
        if !blisko(a2) && !blisko(b2) { continue; }
        for j in (1..=sc.len()).filter(|j| !przy.contains(j) && b.krawedzie_sciany(*j).contains(&e2)) {
            let f = &sc[j - 1];
            if f.typ == TypSciany::Plaszczyzna { return Some((normalizuj(f.normalna), p)); }
        }
    }
    None
}

/// Polprzestrzen jako duzy prostopadloscian: po stronie punktu `strona` plaszczyzny (p0, n).
fn polprzestrzen(p0: P, n: P, strona: P, l: f64, fid: i32) -> Result<Ksztalt, String> {
    let u = normalizuj(if n[2].abs() < 0.9 { cross(n, [0.0, 0.0, 1.0]) } else { cross(n, [1.0, 0.0, 0.0]) });
    let v = cross(n, u);
    let q = |a: f64, b: f64| dod(dod(p0, u, a * l), v, b * l);
    let w = [q(-1.0, -1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)];
    let k = Kontur { elementy: (0..4).map(|i| Element::Linia(w[i], w[(i + 1) % 4])).collect(), zamkniety: true };
    let znak = if dot(sub(strona, p0), n) >= 0.0 { 1.0 } else { -1.0 };
    Ksztalt::profil(&[k], fid)?.wyciagnij([n[0] * znak * l, n[1] * znak * l, n[2] * znak * l], fid)
}

/// Przyciecie wycinaka do polprzestrzeni koncow (tam, gdzie jest plaska sciana nie rownolegla do krawedzi).
fn przytnij_konce(k: Ksztalt, konce: &[Option<(P, P)>], srodek: P, l: f64, fid: i32) -> Result<Ksztalt, String> {
    let mut w = k;
    for (n, p0) in konce.iter().flatten() {
        let h = polprzestrzen(*p0, *n, srodek, l, fid)?;
        w = w.logika(Logika::Wspolna, &[&h], false, fid)?;
    }
    Ok(w)
}

/// Profil musi zmiescic sie w scianach z zapasem (inaczej wyciecie przechodzi przez sasiednie elementy).
fn sprawdz_rozmiar(r: f64, faz: bool, u1: P, u2: P, z1: f64, z2: f64) -> Result<(), String> {
    let alfa = dot(u1, u2).clamp(-0.999, 0.999).acos();
    let s = if faz { r } else { r / (alfa / 2.0).tan() };
    if s > 0.5 * z1.min(z2) { return Err(format!("{} {r} mm za duży dla ścian przy krawędzi", if faz { "faza" } else { "promień" })); }
    Ok(())
}

/// Zaokraglenie/faza tylko krawedzi `kr`.
pub fn zaokraglij_tylko(b: &Ksztalt, kr: &[i32], r: f64, faz: bool, fid: i32) -> Result<Ksztalt, String> {
    let lan = b.lancuch(kr)?;
    if lan.iter().all(|e| kr.contains(e)) { return b.zaokraglij(kr, r, faz, fid); }
    let mut zwykle = vec![];
    let mut osobne = vec![];
    for &e in kr {
        if b.lancuch(&[e])?.iter().all(|x| kr.contains(x)) { zwykle.push(e); } else { osobne.push(pryzma(b, e, r, faz, fid)?); }
    }
    let mut wyn = if zwykle.is_empty() { None } else { Some(b.zaokraglij(&zwykle, r, faz, fid)?) };
    let ciecie: Vec<&Ksztalt> = osobne.iter().filter(|x| x.1).map(|x| &x.0).collect();
    let dodanie: Vec<&Ksztalt> = osobne.iter().filter(|x| !x.1).map(|x| &x.0).collect();
    if !ciecie.is_empty() { wyn = Some(wyn.as_ref().unwrap_or(b).logika(Logika::Roznica, &ciecie, true, fid)?); }
    if !dodanie.is_empty() { wyn = Some(wyn.as_ref().unwrap_or(b).logika(Logika::Suma, &dodanie, true, fid)?); }
    wyn.ok_or_else(|| "brak krawędzi".into())
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn profil_zaokraglenia_90() {
        let k = profil([0.0; 3], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 2.0, false);
        match &k.elementy[1] {
            Element::Luk(t1, m, t2) => {
                assert!((t1[0] + 2.0).abs() < 1e-9 && (t2[2] + 2.0).abs() < 1e-9);
                let d = sub(*m, [-2.0, 0.0, -2.0]);
                assert!((dot(d, d).sqrt() - 2.0).abs() < 1e-9, "punkt luku na okregu");
            }
            _ => panic!(),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Niezawodne zaokraglanie / fazowanie (prosba uzytkownika 2026-11-29: "niech program cokolwiek zrobi, zamiast bledu").
// Kolejne proby, az wynik jest poprawna bryla: zwykla metoda -> profil wzdluz krawedzi -> mniejszy promien ->
// krawedz po krawedzi (pomijajac te, ktorych sie nie da). Zwraca wynik i uwage, co zrobiono inaczej niz w kroku.

/// Wynik jest poprawna, zamknieta bryla o dodatniej objetosci, z ta sama liczba bryl co przed operacja.
fn dobry(k: &Ksztalt, bryl: usize) -> bool {
    k.kontrola().map(|c| c.poprawny && c.powloki_zamkniete && c.objetosc > 0.0 && c.liczba_bryl == bryl).unwrap_or(false)
}

/// Wszystkie wskazane krawedzie profilem wzdluz krawedzi (proste miedzy plaskimi scianami).
fn pryzmami(b: &Ksztalt, kr: &[i32], r: f64, faz: bool, fid: i32) -> Result<Ksztalt, String> {
    let mut ciecie = vec![];
    let mut dodanie = vec![];
    for &e in kr { let (p, w) = pryzma(b, e, r, faz, fid)?; if w { ciecie.push(p) } else { dodanie.push(p) } }
    let mut wyn: Option<Ksztalt> = None;
    if !ciecie.is_empty() { let v: Vec<&Ksztalt> = ciecie.iter().collect(); wyn = Some(b.logika(Logika::Roznica, &v, true, fid)?); }
    if !dodanie.is_empty() { let v: Vec<&Ksztalt> = dodanie.iter().collect(); wyn = Some(wyn.as_ref().unwrap_or(b).logika(Logika::Suma, &v, true, fid)?); }
    wyn.ok_or_else(|| "brak krawędzi".into())
}

/// Zwykla metoda (z `tylko` albo lancuchem stycznym).
fn zwykla(b: &Ksztalt, kr: &[i32], r: f64, faz: bool, tylko: bool, fid: i32, bryl: usize) -> Option<Ksztalt> {
    let k = if tylko { zaokraglij_tylko(b, kr, r, faz, fid) } else { b.zaokraglij(kr, r, faz, fid) };
    k.ok().filter(|k| dobry(k, bryl))
}

/// Profil wzdluz krawedzi - tylko gdy promien miesci sie w scianach (inaczej wyciecie przechodzi przez bryle).
fn zastepcza(b: &Ksztalt, kr: &[i32], r: f64, faz: bool, fid: i32, bryl: usize) -> Option<Ksztalt> {
    pryzmami(b, kr, r, faz, fid).ok().filter(|k| dobry(k, bryl))
}

/// Jedna proba dla promienia `r`: zwykla metoda, potem profilem wzdluz krawedzi.
fn proba(b: &Ksztalt, kr: &[i32], r: f64, faz: bool, tylko: bool, fid: i32, bryl: usize) -> Option<(Ksztalt, bool)> {
    zwykla(b, kr, r, faz, tylko, fid, bryl).map(|k| (k, false)).or_else(|| zastepcza(b, kr, r, faz, fid, bryl).map(|k| (k, true)))
}

/// Krawedz w nowym ksztalcie odpowiadajaca opisowi `o` (ten sam typ i srodek) - numery zmieniaja sie po kazdej operacji.
fn odnajdz(k: &Ksztalt, o: &occt::InfoKrawedzi) -> Option<i32> {
    let kr = k.krawedzie().ok()?;
    kr.iter().enumerate().filter(|(_, x)| x.typ == o.typ && (x.dlugosc - o.dlugosc).abs() < 1e-3 * o.dlugosc.max(1.0))
        .map(|(i, x)| (i, (0..3).map(|j| (x.srodek[j] - o.srodek[j]).powi(2)).sum::<f64>()))
        .filter(|(_, d)| *d < 1e-6).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i as i32 + 1)
}

pub fn zaokraglij_odporne(b: &Ksztalt, kr: &[i32], r: f64, faz: bool, tylko: bool, fid: i32) -> Result<(Ksztalt, Option<String>), String> {
    let bryl = b.kontrola()?.liczba_bryl;
    let co = if faz { "faza" } else { "promień" };
    let l = |x: f64| { let s = format!("{:.2}", x); s.trim_end_matches('0').trim_end_matches('.').replace('.', ",") };
    // 1. zadany promien: zwykla metoda, potem profil wzdluz krawedzi (np. luk z ostrymi narozami na koncach)
    if let Some(k) = zwykla(b, kr, r, faz, tylko, fid, bryl) { return Ok((k, None)); }
    if let Some(k) = zastepcza(b, kr, r, faz, fid, bryl) {
        return Ok((k, Some("wykonano metodą zastępczą (profil wzdłuż krawędzi) - zwykła się nie powiodła".into())));
    }
    // 2. zwykla metoda, mniejszy promien
    for f in [0.8, 0.6, 0.4, 0.25] {
        if let Some(k) = zwykla(b, kr, r * f, faz, tylko, fid, bryl) {
            return Ok((k, Some(format!("{co} zmniejszony do {} mm - {} mm się nie mieści", l(r * f), l(r)))));
        }
    }
    // 3. profil wzdluz krawedzi, mniejszy promien
    for f in [0.8, 0.6, 0.4, 0.25] {
        if let Some(k) = zastepcza(b, kr, r * f, faz, fid, bryl) {
            let m = if f < 1.0 { format!(", {co} {} mm zamiast {} mm", l(r * f), l(r)) } else { String::new() };
            return Ok((k, Some(format!("wykonano metodą zastępczą (profil wzdłuż krawędzi){m} - zwykła się nie powiodła"))));
        }
    }
    // 4. krawedz po krawedzi, kazda z najwiekszym promieniem, jaki wejdzie; pomijane te, ktorych sie nie da
    let opisy = b.krawedzie()?;
    let cele: Vec<occt::InfoKrawedzi> = kr.iter().filter_map(|&e| opisy.get(e as usize - 1).cloned()).collect();
    let mut cur = b.clone();
    let (mut zrobione, mut pominiete, mut mniejsze) = (0, 0, 0);
    for o in &cele {
        let Some(e) = odnajdz(&cur, o) else { pominiete += 1; continue };
        let mut ok = false;
        for (i, f) in [1.0, 0.8, 0.6, 0.4, 0.25].iter().enumerate() {
            if let Some((k, _)) = proba(&cur, &[e], r * f, faz, tylko, fid, bryl) { cur = k; ok = true; if i > 0 { mniejsze += 1; } break; }
        }
        if ok { zrobione += 1; } else { pominiete += 1; }
    }
    if zrobione == 0 { return Err(format!("{} {} mm nie powiodło się żadną metodą (także mniejszym promieniem i krawędź po krawędzi)", if faz { "fazowanie" } else { "zaokrąglenie" }, l(r))); }
    let mut u = vec![];
    if pominiete > 0 { u.push(format!("pominięto {pominiete} z {} krawędzi (nie dało się ich {})", cele.len(), if faz { "sfazować" } else { "zaokrąglić" })); }
    if mniejsze > 0 { u.push(format!("{mniejsze} krawędzi z mniejszym {}", if faz { "wymiarem" } else { "promieniem" })); }
    Ok((cur, Some(if u.is_empty() { "wykonano krawędź po krawędzi".into() } else { u.join("; ") })))
}
