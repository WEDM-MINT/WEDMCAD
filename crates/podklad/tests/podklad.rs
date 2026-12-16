use podklad::*;
use std::path::Path;

/// Najmniejszy PDF z jedna linia o dlugosci 100 pt.
fn pdf_z_linia(n: &str) -> std::path::PathBuf {
    let tresc = "1 w 50 50 m 150 50 l S";
    let obiekty = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{tresc}\nendstream", tresc.len()),
    ];
    let mut t = String::from("%PDF-1.4\n");
    let mut poz = vec![];
    for (i, o) in obiekty.iter().enumerate() { poz.push(t.len()); t.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1)); }
    let xref = t.len();
    t.push_str("xref\n0 5\n0000000000 65535 f \n");
    for p in poz { t.push_str(&format!("{p:010} 00000 n \n")); }
    t.push_str(&format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"));
    let p = std::env::temp_dir().join(n);
    std::fs::write(&p, t).unwrap();
    p
}
fn szerokosc(p: &Podklad) -> f64 { let (a, b) = p.obwiednia.unwrap(); b[0] - a[0] }

#[test]
fn pdf_skala_i_kalibracja() {
    let plik = pdf_z_linia("podklad_test_linia.pdf");
    let a = wczytaj(&plik, &OpcjePdf { skala_n: Some(100.0), ..Default::default() }).unwrap();
    assert!((szerokosc(&a) - 100.0 * MM_NA_PUNKT * 100.0).abs() < 0.5, "{}", szerokosc(&a));
    let k = Kalibracja { p1: [0.0, 0.0], p2: [100.0, 0.0], odleglosc_mm: 1000.0 };
    let b = wczytaj(&plik, &OpcjePdf { kalibracja: Some(k), ..Default::default() }).unwrap();
    assert!((szerokosc(&b) - 1000.0).abs() < 0.5, "{}", szerokosc(&b));
}

#[test]
fn zapis_dxf_i_odczyt() {
    let tmp = std::env::temp_dir().join("podklad_test_zapis.dxf");
    let mut p = Podklad::pusty(Zrodlo::Dxf);
    let w1 = p.indeks_warstwy("MURY", [255, 0, 0], true);
    let w2 = p.indeks_warstwy("OSIE", [0, 255, 0], false);
    let mk = |w, k| Element { warstwa: w, kolor: None, ksztalt: k };
    p.elementy.push(mk(w1, Ksztalt::Linia { a: [0., 0., 0.], b: [100., 0., 0.] }));
    p.elementy.push(mk(w1, Ksztalt::Okrag { srodek: [5., 5., 0.], promien: 3. }));
    p.elementy.push(mk(w1, Ksztalt::Luk { srodek: [50., 25., 0.], promien: 20., od: 0.0, do_: std::f64::consts::FRAC_PI_2 }));
    p.elementy.push(mk(w2, Ksztalt::Polilinia { punkty: vec![[0., 0., 0.], [10., 0., 0.], [10., 10., 0.], [0., 10., 0.]], zamknieta: true }));
    p.elementy.push(mk(w2, Ksztalt::Krzywa { punkty: vec![[0., 0., 0.], [1., 2., 0.], [3., 3., 0.]] }));
    p.elementy.push(mk(w1, Ksztalt::Tekst { pozycja: [5., 5., 0.], wysokosc: 2.5, obrot: 0.0, tekst: "Zażółć gęślą 123".into(), wyr: 0 }));
    zapisz_dxf(&p, &tmp).unwrap();
    let r = wczytaj(&tmp, &OpcjePdf::default()).unwrap();
    let l = r.liczby();
    assert_eq!((l.linie, l.okregi, l.luki, l.polilinie, l.teksty), (1, 1, 1, 2, 1), "{l:?}");
    assert!(r.warstwy.iter().any(|w| w.nazwa == "MURY"));
    let osie = r.warstwy.iter().find(|w| w.nazwa == "OSIE").unwrap();
    assert!(!osie.widoczna, "wylaczona warstwa ma pozostac wylaczona");
    let t = r.elementy.iter().find_map(|e| if let Ksztalt::Tekst { tekst, .. } = &e.ksztalt { Some(tekst.clone()) } else { None }).unwrap();
    assert_eq!(t, "Zażółć gęślą 123");
    let c = r.elementy.iter().find_map(|e| if let Ksztalt::Luk { do_, .. } = &e.ksztalt { Some(*do_) } else { None }).unwrap();
    assert!((c - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
}

#[test]
fn smieci_nie_panikuja() {
    let tmp = std::env::temp_dir().join("podklad_smiec.dwg");
    std::fs::write(&tmp, b"AC1032\0\0\0\0garbage garbage garbage").unwrap();
    assert!(wczytaj(&tmp, &OpcjePdf::default()).is_err());
    let tmp = std::env::temp_dir().join("podklad_smiec.pdf");
    std::fs::write(&tmp, b"%PDF-1.4 nic").unwrap();
    assert!(wczytaj(&tmp, &OpcjePdf::default()).is_err());
    assert!(wczytaj(Path::new("/nie/ma/takiego.dxf"), &OpcjePdf::default()).is_err());
    assert!(wczytaj(Path::new("x.txt"), &OpcjePdf::default()).is_err());
}

#[test]
fn skala_tekst() {
    assert_eq!(parsuj_skale("1:100"), Some(100.0));
    assert_eq!(parsuj_skale(" 250 "), Some(250.0));
    assert_eq!(parsuj_skale("1:2,5"), Some(2.5));
    assert_eq!(parsuj_skale("abc"), None);
}
