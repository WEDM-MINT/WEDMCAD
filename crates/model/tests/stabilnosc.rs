use model::*;
use std::f64::consts::PI;
use std::time::Instant;

fn zbuduj(src: &str) -> Wynik {
    przebuduj_tekst(src, &Opcje::default())
}
fn ok(src: &str) -> Wynik {
    let w = zbuduj(src);
    assert!(w.ok(), "bledy: {:?}", w.bledy.iter().map(|b| b.to_string()).collect::<Vec<_>>());
    w
}
fn vol(w: &Wynik, n: &str) -> f64 {
    w.bryly.iter().find(|b| b.nazwa == n).unwrap().objetosc
}
fn rel(a: f64, b: f64) {
    let e = (a - b).abs() / b.abs().max(1e-12);
    assert!(e < 1e-6, "objetosc {} vs wzor {} (blad wzgl. {:e})", a, b, e);
}
fn tmp(nazwa: &str) -> std::path::PathBuf {
    let d = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(nazwa);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const PLYTA: &str = "# plyta z parametrami
L = 100
B = 60
h = 20
r = 4
szkic s1 na XY: prostokat 0,0 L,B
plyta = wyciagnij s1 o h
zaokraglij plyta krawedzie(rownolegle Z) r=r
";

#[test]
fn przebudowa_po_zmianie_parametru_zaokraglenie_podaza() {
    let mut m = Model::z_tekstu(PLYTA);
    let w = przebuduj(&m, &Opcje::default());
    assert!(w.ok());
    let wz = |l: f64, b: f64, h: f64, r: f64| l * b * h - 4.0 * (1.0 - PI / 4.0) * r * r * h;
    rel(vol(&w, "plyta"), wz(100.0, 60.0, 20.0, 4.0));
    let sc0 = w.bryly[0].liczba_scian;
    m.ustaw_parametr("L", "30 cm").unwrap();
    m.ustaw_parametr("r", "6").unwrap();
    let w = przebuduj(&m, &Opcje::default());
    assert!(w.ok(), "{:?}", w.bledy);
    rel(vol(&w, "plyta"), wz(300.0, 60.0, 20.0, 6.0));
    assert_eq!(w.bryly[0].liczba_scian, sc0);
    // zrodlo zachowuje komentarz i reszte
    assert!(m.zrodlo.contains("# plyta z parametrami") && m.zrodlo.contains("L = 30 cm"));
}

#[test]
fn zaokraglenie_otworow_po_zmianie_liczby_otworow() {
    // szyk otworow - regula 'z cechy' + 'okragle' + polozenie; zmiana liczby otworow nie psuje wyboru
    let model = |n: usize| {
        format!(
            "N = {}\nszkic s na XY: prostokat 0,0 400,100\nplyta = wyciagnij s o 20\nszkic o na plyta.gora: okrag 30,50 r=8 szyk N,1 co 40,0\notw = wytnij o przez plyta\nzaokraglij plyta krawedzie(z cechy otw, okragle, z=20) r=2\n",
            n
        )
    };
    for n in [2usize, 5, 9] {
        let w = ok(&model(n));
        let b = &w.bryly[0];
        assert_eq!(b.liczba_scian, 6 + 2 * n, "n={}", n);
        // V = plyta - n*(walec) - n*(przekroj zaokraglenia obrotowo): sprawdzamy dolna/gorna granice
        let v0 = 400.0 * 100.0 * 20.0 - n as f64 * PI * 64.0 * 20.0;
        assert!(b.objetosc < v0 && b.objetosc > v0 - n as f64 * 2.0 * PI * 8.0 * 4.0, "n={} V={}", n, b.objetosc);
    }
}

#[test]
fn za_duzy_promien_daje_poprawna_bryle_z_uwaga() {
    // od 2026-11-29: zamiast bledu mniejszy promien (albo inna metoda) i uwaga przy kroku; bryla zawsze poprawna
    let w = zbuduj("szkic s na XY: prostokat 0,0 40,30\nplyta = wyciagnij s o 10\nszkic o na plyta.gora: okrag 20,15 r=3\nw = wytnij o przez plyta\nzaokraglij plyta krawedzie(wszystkie) r=25\n");
    assert!(w.ok(), "{:?}", w.bledy);
    let u = w.uwagi.last().expect("uwaga przy zaokragleniu");
    assert_eq!(u.0, 5);
    assert!(u.1.contains("mm") || u.1.contains("krawędzi"), "{}", u.1);
    let b = w.bryly.iter().find(|b| b.nazwa == "plyta").expect("plyta musi zostac");
    assert!(b.objetosc > 0.0 && b.objetosc < 40.0 * 30.0 * 10.0 - PI * 9.0 * 10.0);
    println!("uwaga: {}", u.1);
}

#[test]
fn plyta_20x20_otworow_szybko() {
    // 400 otworow: jedna cecha, jedno ciecie z lista narzedzi
    let t = Instant::now();
    let w = ok("szkic s na XY: prostokat 0,0 920,920\nplyta = wyciagnij s o 20\nszkic o na plyta.gora: okrag 25,25 r=10 szyk 20,20 co 45,45\notwory = wytnij o przez plyta\n");
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!("plyta 20x20 (szyk w szkicu): {:.0} ms", ms);
    assert!(ms < 3000.0, "{} ms", ms);
    rel(vol(&w, "plyta"), 920.0 * 920.0 * 20.0 - 400.0 * PI * 100.0 * 20.0);
    assert_eq!(w.bryly[0].liczba_scian, 6 + 400);

    // to samo szykiem bryly narzedzia + roznica
    let t = Instant::now();
    let w = ok("szkic s na XY: prostokat 0,0 920,920\nplyta = wyciagnij s o 20\nszkic o na XY z=-5: okrag 25,25 r=10\nn = wyciagnij o o 30\nszyk n liniowy 20 co X=45 20 co Y=45\nr = roznica plyta n\n");
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!("plyta 20x20 (szyk bryly + roznica): {:.0} ms", ms);
    assert!(ms < 3000.0, "{} ms", ms);
    rel(vol(&w, "r"), 920.0 * 920.0 * 20.0 - 400.0 * PI * 100.0 * 20.0);
}

#[test]
fn wymiary_nieprawidlowe_wykrywane_przed_occt() {
    for (src, fragment) in [
        ("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 0\n", "większa od zera"),
        ("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o -5\n", "większa od zera"),
        ("szkic s na XY: okrag 0,0 r=0\nb = wyciagnij s o 5\n", "większa od zera"),
        ("szkic s na XY: prostokat 0,0 0,10\nb = wyciagnij s o 5\n", "zerową"),
        ("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\nzaokraglij b krawedzie(wszystkie) r=0\n", "większa od zera"),
        ("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\nskorupa b grubosc=-1\n", "większa od zera"),
        ("L = 0\nszkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 10/L\n", "dzielenie przez zero"),
    ] {
        let w = zbuduj(src);
        assert!(!w.ok(), "{}", src);
        assert!(w.bledy.last().unwrap().komunikat.contains(fragment), "oczekiwano '{}' w '{}'", fragment, w.bledy.last().unwrap().komunikat);
    }
}

#[test]
fn bledy_skladni_z_numerem_linii_i_wczesniejsze_wyniki() {
    let w = zbuduj("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\n\nb2 = wyciagnij\nzaokraglij b krawedzie(wszystkie) r=1\n");
    assert!(!w.ok());
    assert!(w.bledy.iter().any(|e| e.linia == 4), "{:?}", w.bledy);
    assert!(w.bryly.iter().any(|b| b.nazwa == "b"));
    let w = zbuduj("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\nzaokraglij b krawedzie(wszystkie, dziwne) r=1\n");
    assert!(w.bledy.iter().any(|e| e.linia == 3 && e.komunikat.contains("nieznana reguła")), "{:?}", w.bledy);
    let w = zbuduj("b = wyciagnij nieistniejacy o 5\n");
    assert!(w.bledy[0].komunikat.contains("nie ma szkicu"));
}

#[test]
fn regula_ktora_nic_nie_wybiera_to_blad() {
    let w = zbuduj("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\nzaokraglij b krawedzie(rownolegle Z, z>100) r=1\n");
    assert!(!w.ok());
    assert!(w.bledy[0].komunikat.contains("nie wybrały żadnej krawędzi"), "{}", w.bledy[0].komunikat);
}

#[test]
fn styk_tylko_krawedzia_to_blad_chyba_ze_rozlaczne() {
    let baza = "szkic a na XY: prostokat 0,0 10,10\nA = wyciagnij a o 10\nszkic b na XY: prostokat 10,10 20,20\nB = wyciagnij b o 10\n";
    let w = zbuduj(&format!("{}S = suma A B\n", baza));
    assert!(!w.ok());
    assert!(w.bledy[0].komunikat.contains("rozłącznych"), "{}", w.bledy[0].komunikat);
    let w = ok(&format!("{}S = suma A B rozlaczne\n", baza));
    assert_eq!(w.bryly[0].liczba_bryl, 2);
}

#[test]
fn nazwy_sa_unikalne_i_zuzyte_bryly_daja_czytelny_blad() {
    let w = zbuduj("szkic s na XY: prostokat 0,0 10,10\nszkic s na XY: prostokat 0,0 10,10\n");
    assert!(w.bledy[0].komunikat.contains("już użyta"));
    let w = zbuduj("szkic a na XY: prostokat 0,0 10,10\nA = wyciagnij a o 10\nszkic b na XY: prostokat 5,0 15,10\nB = wyciagnij b o 10\nS = suma A B\nprzesun A o 1,0,0\n");
    assert!(w.bledy[0].komunikat.contains("zużyta"), "{}", w.bledy[0].komunikat);
}

#[test]
fn wstaw_step_i_bryla_z_parametrami() {
    let d = tmp("wstaw");
    // czesc: plyta z parametrem, wyeksportowana tez do STEP
    std::fs::write(d.join("belka.bryla"), "dl = 100\nszer = 20\nszkic s na XY: prostokat 0,0 dl,szer\nbelka = wyciagnij s o 10\n").unwrap();
    let w = przebuduj(&Model::z_pliku(&d.join("belka.bryla")).unwrap(), &Opcje { katalog: d.clone(), ..Opcje::default() });
    assert!(w.ok());
    w.zapisz_step(d.join("belka.step").to_str().unwrap()).unwrap();
    std::fs::write(
        d.join("zespol.bryla"),
        "szer = 30\nb1 = wstaw \"belka.bryla\" dl=200 szer=szer\nb2 = wstaw \"belka.bryla\"\nprzesun b2 o 0,100,0\ns = wstaw \"belka.step\"\nprzesun s o 0,200,0\n",
    )
    .unwrap();
    let m = Model::z_pliku(&d.join("zespol.bryla")).unwrap();
    let w = przebuduj(&m, &Opcje { katalog: d.clone(), ..Opcje::default() });
    assert!(w.ok(), "{:?}", w.bledy.iter().map(|b| b.to_string()).collect::<Vec<_>>());
    assert_eq!(w.bryly.len(), 3);
    rel(vol(&w, "b1"), 200.0 * 30.0 * 10.0);
    rel(vol(&w, "b2"), 100.0 * 20.0 * 10.0);
    rel(vol(&w, "s"), 100.0 * 20.0 * 10.0);
    // nieistniejacy parametr to blad
    let w = zbuduj_w(&d, "x = wstaw \"belka.bryla\" literowka=3\n");
    assert!(!w.ok());
    assert!(w.bledy[0].komunikat.contains("literowka"), "{}", w.bledy[0].komunikat);
    // eksport zespolu i ponowne wstawienie STEP = ta sama objetosc
    let suma: f64 = w_vol_all(&przebuduj(&m, &Opcje { katalog: d.clone(), ..Opcje::default() }));
    rel(suma, 200.0 * 30.0 * 10.0 + 2.0 * 100.0 * 20.0 * 10.0);
}
fn zbuduj_w(d: &std::path::Path, src: &str) -> Wynik {
    przebuduj_tekst(src, &Opcje { katalog: d.to_path_buf(), ..Opcje::default() })
}
fn w_vol_all(w: &Wynik) -> f64 {
    w.bryly.iter().map(|b| b.objetosc).sum()
}

#[test]
fn eksport_step_stl_i_odczyt_tam_i_z_powrotem() {
    let d = tmp("eksport");
    let w = ok("szkic s na XY: prostokat 0,0 40,30\nb = wyciagnij s o 10\nszkic o na b.gora: okrag 20,15 r=5\nwytnij o przez b\nzaokraglij b krawedzie(rownolegle Z) r=3\n");
    let step = d.join("a.step");
    w.zapisz_step(step.to_str().unwrap()).unwrap();
    let k = occt::Ksztalt::wczytaj_step(step.to_str().unwrap(), 1).unwrap();
    let c = k.kontrola().unwrap();
    assert!(c.poprawny);
    rel(c.objetosc, w.bryly[0].objetosc);
    let stl = d.join("a.stl");
    w.zapisz_stl(stl.to_str().unwrap(), 0.05).unwrap();
    let n = std::fs::metadata(&stl).unwrap().len();
    assert!(n > 1000, "stl {} B", n);
}

#[test]
fn siatka_ma_trojkaty_i_krawedzie() {
    let w = przebuduj_tekst("szkic s na XY: okrag 0,0 r=10\nb = wyciagnij s o 20\n", &Opcje { siatka: Some((0.05, 0.3)), ..Opcje::default() });
    assert!(w.ok());
    let b = &w.bryly[0];
    assert!(b.trojkaty.len() >= 3 * 100 && b.wierzcholki.len() == b.normalne.len() && !b.krawedzie_punkty.is_empty());
    assert!(b.krawedzie_poczatki.len() >= 4);
    // objetosc z siatki (dywergencja) ~ analityczna
    let v: f64 = b.trojkaty.chunks(3).map(|t| {
        let p = |i: u32| { let i = i as usize * 3; [b.wierzcholki[i] as f64, b.wierzcholki[i + 1] as f64, b.wierzcholki[i + 2] as f64] };
        let (a, bb, c) = (p(t[0]), p(t[1]), p(t[2]));
        (a[0] * (bb[1] * c[2] - bb[2] * c[1]) - a[1] * (bb[0] * c[2] - bb[2] * c[0]) + a[2] * (bb[0] * c[1] - bb[1] * c[0])) / 6.0
    }).sum();
    assert!((v - PI * 100.0 * 20.0).abs() / (PI * 2000.0) < 1e-2, "siatka V={} vs {}", v, PI * 2000.0);
}

#[test]
fn json_zawiera_wszystko() {
    let w = ok("L = 10\nszkic s na XY: prostokat 0,0 L,L\nb = wyciagnij s o L\n");
    let j = w.do_json(false);
    assert_eq!(j["ok"], true);
    assert_eq!(j["cechy"].as_array().unwrap().len(), 2);
    assert!(j["bryly"][0]["objetosc"].as_f64().unwrap() > 999.0);
    assert!(j["bryly"][0].get("trojkaty").is_none());
}

#[test]
fn nazwy_polskie_ze_znakami_diakrytycznymi() {
    let w = ok("szkic s na XY: prostokąt 0,0 10,10\nbryła b = wyciągnij s o 5\nzaokrąglij b krawędzie(równolegle Z) r=1\n");
    assert!(w.bryly[0].objetosc > 400.0);
}

#[test]
fn limit_czasu_przerywa_dluga_operacje_bez_awarii() {
    let src = "szkic s na XY: prostokat 0,0 1900,1900\nplyta = wyciagnij s o 20\nszkic o na plyta.gora: okrag 25,25 r=10 szyk 40,40 co 45,45\notwory = wytnij o przez plyta\n";
    let t = Instant::now();
    let w = przebuduj_tekst(src, &Opcje { limit_s: 0.05, ..Opcje::default() });
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    assert!(!w.ok());
    assert!(w.bledy.last().unwrap().komunikat.contains("LIMIT CZASU"), "{}", w.bledy.last().unwrap().komunikat);
    assert!(ms < 5000.0, "przerwanie trwalo {} ms", ms);
    // plyta (sprzed bledu) jest dostepna i poprawna
    rel(w.bryly.iter().find(|b| b.nazwa == "plyta").unwrap().objetosc, 1900.0 * 1900.0 * 20.0);
    // po przerwaniu kolejna przebudowa dziala normalnie (limit jest per cecha)
    let w2 = ok("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 5\n");
    rel(w2.bryly[0].objetosc, 500.0);
}

#[test]
fn szkic_na_scianie_bocznej_i_osie_dwupunktowe() {
    // otwor w scianie przedniej (y=0): szkic na b.przod, ciecie w glab
    let w = ok("szkic s na XY: prostokat 0,0 40,30\nb = wyciagnij s o 20\nszkic o na b.przod: okrag 20,10 r=4\nwytnij o w b o 10\n");
    rel(vol(&w, "b"), 40.0 * 30.0 * 20.0 - PI * 16.0 * 10.0);
    // obrot wokol osi zadanej dwoma punktami (os rownolegla do Z przez 10,0,0): torus-pierscien Guldin
    let w = ok("szkic s na XZ: prostokat 12,0 14,5\nb = obroc s wokol 10,0,0 10,0,1\n");
    rel(vol(&w, "b"), 2.0 * PI * 3.0 * 10.0); // Pappus: pole 10, promien srodka ciezkosci 3
}

#[test]
fn lustro_z_dodaj_i_wybor_sciany_regulami() {
    let w = ok("szkic s na XY: prostokat 0,0 10,10\nb = wyciagnij s o 10\nszkic t na b.prawa: prostokat 3,3 7,7\nwyciagnij t o 6 do b\nlustro b wzgledem YZ dodaj\n");
    // pudelko 10x10x10 + wystep 4x4x6 po prawej, odbicie wzgledem YZ: dwa wystepy, bryla 20 szeroka? (pudelko 0..10 + lustro -10..0)
    rel(vol(&w, "b"), 2.0 * (1000.0 + 4.0 * 4.0 * 6.0));
    // sciana(normalna Z, z=5) - po 'wyciagnij do' gorna sciana wyzszej czesci
    let w = ok("szkic s na XY: prostokat 0,0 20,20\nb = wyciagnij s o 10\nszkic u na b.gora: prostokat 5,5 15,15\nwyciagnij u o 5 do b\nszkic v na b.sciana(normalna Z, z=15): okrag 10,10 r=2\nwytnij v w b o 3\n");
    rel(vol(&w, "b"), 4000.0 + 500.0 - PI * 4.0 * 3.0);
}
