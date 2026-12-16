//! Zaokraglenie / faza samego luku w gladkim obwodzie z `tylko` (#4, decyzja uzytkownika 2026-11-29: "ma byc niezawodne").
//! Luk styczny do prostych (narozne zaokraglenie plyty, naroze kieszeni) dostaje profil obrocony wokol osi luku
//! (`tylko.rs`, `pryzma`) - OCCT sam rozciagnalby zaokraglenie na caly obwod. Sprawdzenie (agent rozwoju 2026-12-11):
//! objetosc z twierdzenia Pappusa (pole profilu x droga jego srodka ciezkosci), bez uwagi "zmniejszony"/"zastepcza".
use model::*;
use std::f64::consts::PI;

fn ok_bez_uwag(src: &str) -> Wynik {
    let w = przebuduj_tekst(src, &Opcje::default());
    assert!(w.ok(), "bledy: {:?}\nzrodlo:\n{}", w.bledy.iter().map(|b| b.to_string()).collect::<Vec<_>>(), src);
    assert!(w.uwagi.is_empty(), "krok wykonany inaczej niz zapisano: {:?}\nzrodlo:\n{}", w.uwagi, src);
    w
}
fn vol(w: &Wynik) -> f64 {
    w.bryly.iter().find(|b| b.nazwa == "p").expect("brak bryly p").objetosc
}
fn rel(a: f64, b: f64) {
    let e = (a - b).abs() / b.abs();
    assert!(e < 1e-6, "objetosc {a} vs wzor {b} (blad wzgl. {e:e})");
}

/// Pole przekroju zaokraglenia r (kwadrat bez cwiartki kola) i odleglosc jego srodka ciezkosci od naroza.
fn zaokr(r: f64) -> (f64, f64) {
    (r * r * (1.0 - PI / 4.0), r * (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI)))
}
/// Objetosc profilu (pole, odsuniecie srodka) obroconego o cwiartke wokol osi, gdy naroze lezy na promieniu `rn`.
fn cwiartka((pole, d): (f64, f64), rn: f64, do_srodka: bool) -> f64 {
    pole * PI / 2.0 * if do_srodka { rn - d } else { rn + d }
}

// plyta 100 x 60 x 10, pionowe naroza zaokraglone R=15: gorne krawedzie to obwod gladki (proste + luki)
const PLYTA: &str = "szkic s1 na XY: prostokat 0,0 100,60\nbryla p = wyciagnij s1 o 10\nzaokraglij p krawedzie(rownolegle Z) r=15\n";
fn v_plyty() -> f64 {
    (6000.0 - (4.0 - PI) * 225.0) * 10.0
}

#[test]
fn jeden_luk_wypukly_zaokraglenie_i_faza() {
    let w = ok_bez_uwag(&format!("{PLYTA}zaokraglij p krawedzie(okragle, promien=15, z=10, x>50, y>30) r=3 tylko\n"));
    rel(vol(&w), v_plyty() - cwiartka(zaokr(3.0), 15.0, true));
    // faza d=2: trojkat o polu d^2/2, srodek ciezkosci d/3 od naroza
    let w = ok_bez_uwag(&format!("{PLYTA}fazuj p krawedzie(okragle, promien=15, z=10, x>50, y>30) d=2 tylko\n"));
    rel(vol(&w), v_plyty() - cwiartka((2.0, 2.0 / 3.0), 15.0, true));
}

#[test]
fn cztery_luki_i_luk_z_prosta() {
    let w = ok_bez_uwag(&format!("{PLYTA}zaokraglij p krawedzie(okragle, promien=15, z=10) r=3 tylko\n"));
    rel(vol(&w), v_plyty() - 4.0 * cwiartka(zaokr(3.0), 15.0, true));
    // luk + prosta gorna krawedz y=60 (dlugosc 100 - 2*15): proste dostaja profil wzdluz siebie
    let w = ok_bez_uwag(&format!("{PLYTA}zaokraglij p krawedzie(okragle, promien=15, z=10, x>50, y>30; rownolegle X, z=10, y=60) r=3 tylko\n"));
    rel(vol(&w), v_plyty() - cwiartka(zaokr(3.0), 15.0, true) - zaokr(3.0).0 * 70.0);
}

#[test]
fn luki_kieszeni_wklesle_i_wypukle() {
    // kieszen 60 x 30 gl. 5 od spodu, jej pionowe naroza R=8: krawedz u wylotu (z=0) wypukla, przy dnie (z=5) wklesla
    let src = "szkic s1 na XY: prostokat 0,0 100,60\nbryla p = wyciagnij s1 o 10\nszkic s2 na XY: prostokat 20,15 80,45\n\
               wytnij s2 w p o 5 przeciwnie\nzaokraglij p krawedzie(rownolegle Z, z<=5, x>=20, x<=80, y>=15, y<=45) r=8\n";
    let v0 = 6000.0 * 10.0 - (1800.0 - (4.0 - PI) * 64.0) * 5.0;
    let w = ok_bez_uwag(&format!("{src}zaokraglij p krawedzie(okragle, promien=8, z=0, x>50, y>30) r=2 tylko\n"));
    rel(vol(&w), v0 - cwiartka(zaokr(2.0), 8.0, false));
    // wklesla: material dodany od strony srodka luku
    let w = ok_bez_uwag(&format!("{src}zaokraglij p krawedzie(okragle, promien=8, z=5) r=2 tylko\n"));
    rel(vol(&w), v0 + 4.0 * cwiartka(zaokr(2.0), 8.0, true));
}
