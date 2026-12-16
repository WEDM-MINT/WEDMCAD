use model::*;
use std::f64::consts::PI;

fn zbuduj(src: &str) -> Wynik {
    przebuduj_tekst(src, &Opcje::default())
}
fn ok(src: &str) -> Wynik {
    let w = zbuduj(src);
    assert!(w.ok(), "bledy: {:?}\nzrodlo:\n{}", w.bledy.iter().map(|b| b.to_string()).collect::<Vec<_>>(), src);
    w
}
fn vol(w: &Wynik, n: &str) -> f64 {
    w.bryly.iter().find(|b| b.nazwa == n).unwrap_or_else(|| panic!("brak bryly {}: {:?}", n, w.bryly.iter().map(|b| &b.nazwa).collect::<Vec<_>>())).objetosc
}
fn rel(a: f64, b: f64) {
    let e = (a - b).abs() / b.abs().max(1e-12);
    assert!(e < 1e-6, "objetosc {} vs wzor {} (blad wzgl. {:e})", a, b, e);
}

#[test]
fn wyciagniecie_prostokat_i_okrag() {
    let w = ok("szkic s na XY: prostokat 0,0 30,20\nb = wyciagnij s o 10\n");
    rel(vol(&w, "b"), 6000.0);
    let w = ok("szkic s na XY: okrag 5,5 r=7\nb = wyciagnij s o 12\n");
    rel(vol(&w, "b"), PI * 49.0 * 12.0);
    let w = ok("szkic s na XY: okrag 5,5 d=14\nb = wyciagnij s o 12 przeciwnie\n");
    rel(vol(&w, "b"), PI * 49.0 * 12.0);
}

#[test]
fn polilinia_z_lukami() {
    // prostokat 20 x 10 + pol-kole (wybrzuszenie 1) na gorze
    let w = ok("szkic s na XY: polilinia 0,0 20,0 20,10 wyb 1 0,10 zamknieta\nb = wyciagnij s o 5\n");
    rel(vol(&w, "b"), (200.0 + PI * 100.0 / 2.0) * 5.0);
    // luk przez 3 punkty: pol-kole o srednicy 20 (srodek 10,10) wypukle w gore
    let w = ok("szkic s na XY: polilinia 0,0 20,0 20,10 luk 10,20 0,10 zamknieta\nb = wyciagnij s o 5\n");
    rel(vol(&w, "b"), (200.0 + PI * 100.0 / 2.0) * 5.0);
}

#[test]
fn wyciagniecie_symetryczne_i_pochylone() {
    let w = ok("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 10 symetrycznie\n");
    rel(vol(&w, "b"), 1000.0);
    assert!((w.bryly[0].obwiednia_min[2] + 5.0).abs() < 1e-6 && (w.bryly[0].obwiednia_max[2] - 5.0).abs() < 1e-6);
    let a: f64 = 5.0;
    let top = 10.0 - 2.0 * 10.0 * a.to_radians().tan();
    let w = ok("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 10 pochylenie=5\n");
    rel(vol(&w, "b"), 10.0 / 3.0 * (100.0 + top * top + 10.0 * top));
}

#[test]
fn obrot() {
    // prostokat 5..15 x 0..20 obrocony wokol Z => rura: pi (15^2-5^2) 20, szkic na XZ (x=X, y=Z)
    let w = ok("szkic s na XZ: prostokat 5,0 15,20\nb = obroc s wokol Z\n");
    rel(vol(&w, "b"), PI * (225.0 - 25.0) * 20.0);
    // 270 stopni
    let w = ok("szkic s na XZ: prostokat 5,0 15,20\nb = obroc s wokol Z kat=270\n");
    rel(vol(&w, "b"), PI * (225.0 - 25.0) * 20.0 * 0.75);
    // torus z okregu poza osia (Guldin): 2 pi R * pi r^2
    let w = ok("szkic s na XZ: okrag 30,0 r=5\nb = obroc s wokol Z\n");
    rel(vol(&w, "b"), 2.0 * PI * 30.0 * PI * 25.0);
}

#[test]
fn przeciaganie_po_sciezce() {
    // prostokat 10x4 wzdluz: linia 100 + cwiartka luku R50 + linia 100 (plasko) => V = A * L
    let r = 50.0_f64;
    let m = (100.0 + r * (PI / 4.0).sin(), r - r * (PI / 4.0).cos());
    let src = format!(
        "sciezka p: 0,0,0 100,0,0 luk {},{},0 150,50,0 150,150,0\nszkic pr na YZ: prostokat -5,-2 5,2\nb = przeciagnij pr po p\n",
        m.0, m.1
    );
    let w = ok(&src);
    rel(vol(&w, "b"), 40.0 * (100.0 + PI * r / 2.0 + 100.0));
}

#[test]
fn przeciaganie_luk_3d() {
    // luk w pionie: start (0,0,0) -> (100,0,0) -> luk (R=50, w gore) -> koniec (150,0,50) -> prosta w gore
    let r = 50.0_f64;
    let m = (100.0 + r * (PI / 4.0).sin(), 0.0, r - r * (PI / 4.0).cos());
    let src = format!("sciezka p: 0,0,0 100,0,0 luk {},{},{} 150,0,50 150,0,120\nszkic pr na YZ: okrag 0,0 r=3\nb = przeciagnij pr po p\n", m.0, m.1, m.2);
    let w = ok(&src);
    rel(vol(&w, "b"), PI * 9.0 * (100.0 + PI * r / 2.0 + 70.0));
}

#[test]
fn przejscie_loft() {
    // dwa kwadraty 10 i 20, odleglosc 30 => ostroslup sciety
    let w = ok("szkic a na XY: prostokat -5,-5 5,5\nszkic b na XY z=30: prostokat -10,-10 10,10\nl = przejscie a b\n");
    rel(vol(&w, "l"), 30.0 / 3.0 * (100.0 + 400.0 + 200.0));
    // prostokat -> kolo: poprawna bryla w przedziale
    let w = ok("szkic a na XY: prostokat -10,-10 10,10\nszkic b na XY z=30: okrag 0,0 r=10\nl = przejscie a b\n");
    let v = vol(&w, "l");
    assert!(v > 30.0 * PI * 100.0 && v < 30.0 * 400.0, "{}", v);
}

#[test]
fn operacje_logiczne() {
    let baza = "szkic a na XY: prostokat 0,0 20,20\nA = wyciagnij a o 10\nszkic b na XY: prostokat 10,10 30,30\nB = wyciagnij b o 10\n";
    let w = ok(&format!("{}S = suma A B\n", baza));
    rel(vol(&w, "S"), 4000.0 + 4000.0 - 100.0 * 10.0);
    let w = ok(&format!("{}R = roznica A B\n", baza));
    rel(vol(&w, "R"), 4000.0 - 1000.0);
    let w = ok(&format!("{}W = wspolna A B\n", baza));
    rel(vol(&w, "W"), 1000.0);
    // zachowaj
    let w = ok(&format!("{}S = suma A B zachowaj\n", baza));
    assert_eq!(w.bryly.len(), 3);
}

#[test]
fn zaokraglanie_i_fazowanie() {
    let r = 3.0;
    let w = ok("szkic s na XY: prostokat 0,0 40,30\nb = wyciagnij s o 10\nzaokraglij b krawedzie(rownolegle Z) r=3\n");
    rel(vol(&w, "b"), 40.0 * 30.0 * 10.0 - 4.0 * (1.0 - PI / 4.0) * r * r * 10.0);
    let w = ok("szkic s na XY: prostokat 0,0 40,30\nb = wyciagnij s o 10\nfazuj b krawedzie(rownolegle Z) d=3\n");
    rel(vol(&w, "b"), 40.0 * 30.0 * 10.0 - 4.0 * 4.5 * 10.0);
    // zaokraglenie gornych krawedzi (okragla sciana): bok - 4 krawedzie prostopadle do Z na gorze, narozne nie; krawedz wzdluz X: V = L*(1-pi/4)r^2 odjete
    let w = ok("szkic s na XY: prostokat 0,0 40,30\nb = wyciagnij s o 10\nzaokraglij b krawedzie(rownolegle X, y=0, z=10) r=2\n");
    rel(vol(&w, "b"), 12000.0 - 40.0 * (1.0 - PI / 4.0) * 4.0);
}

#[test]
fn skorupa() {
    let w = ok("szkic s na XY: prostokat 0,0 40,30\nb = wyciagnij s o 20\nskorupa b grubosc=2 otwarte(na b.gora)\n");
    rel(vol(&w, "b"), 40.0 * 30.0 * 20.0 - 36.0 * 26.0 * 18.0);
}

#[test]
fn szyk_i_lustro_i_przeksztalcenia() {
    let w = ok("szkic s na XY: okrag 0,0 r=2\nc = wyciagnij s o 5\nszyk c liniowy 4 co X=10 3 co Y=10\n");
    rel(vol(&w, "c"), 12.0 * PI * 4.0 * 5.0);
    let w = ok("szkic s na XY: okrag 20,0 r=2\nc = wyciagnij s o 5\nszyk c kolowy 6 wokol Z\n");
    rel(vol(&w, "c"), 6.0 * PI * 4.0 * 5.0);
    let w = ok("szkic s na XY: prostokat 10,0 20,10\nb = wyciagnij s o 5\nm = lustro b wzgledem YZ\n");
    rel(vol(&w, "m"), 500.0);
    assert!((w.bryly.iter().find(|b| b.nazwa == "m").unwrap().obwiednia_max[0] + 10.0).abs() < 1e-6);
    let w = ok("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\nprzesun b o 100,0,-2\nobroc b wokol Z kat=90\n");
    rel(vol(&w, "b"), 500.0);
    let b = &w.bryly[0];
    assert!((b.obwiednia_min[2] + 2.0).abs() < 1e-6);
}

#[test]
fn wytnij_w_glab_i_z_cechy() {
    let w = ok("szkic s na XY: prostokat 0,0 40,40\np = wyciagnij s o 10\nszkic o na p.gora: okrag 20,20 r=5\nk = wytnij o w p o 4\nzaokraglij p krawedzie(z cechy k, okragle, z=10) r=1\n");
    let r = 1.0;
    // wnek r=5 gl 4 + zaokraglenie krawedzi wejsciowej r=1 (torus-zakleslo): objetosc = 16000 - pi 25 4 - (2 pi (5) - ...) -> sprawdzamy tylko spojnosc
    let v = vol(&w, "p");
    assert!(v < 16000.0 - PI * 25.0 * 4.0 && v > 16000.0 - PI * 25.0 * 4.0 - 2.0 * PI * 5.0 * r * r);
}

#[test]
fn dodawanie_do_bryly() {
    let w = ok("szkic s na XY: prostokat 0,0 20,20\np = wyciagnij s o 10\nszkic t na p.gora: prostokat 5,5 15,15\nwyciagnij t o 7 do p\n");
    rel(vol(&w, "p"), 4000.0 + 100.0 * 7.0);
}

#[test]
fn wyciagniecie_gornej_sciany_z_zaokraglonymi_narozami() {
    // #13 (2026-12-07): przebudowa wisiala w OCCT UnifySameDomain - walce narozy bryly i doklejonej czesci maja
    // przeciwne osie. Ma dzialac szybko i dac pelna objetosc (zaokraglony prostokat x 17).
    let t0 = std::time::Instant::now();
    let w = ok("szkic s1 na XY: prostokat 0,0 240,100\nbryla p = wyciagnij s1 o 12\nzaokraglij p krawedzie(rownolegle Z) r=20\nwyciagnij p.sciana(normalna +Z, z=12) o 5\n");
    rel(vol(&w, "p"), (24000.0 - (4.0 - PI) * 400.0) * 17.0);
    assert!(t0.elapsed().as_secs_f64() < 10.0, "przebudowa trwala {:?}", t0.elapsed());
}
