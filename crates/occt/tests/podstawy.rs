use occt::*;

fn prost(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Kontur {
    Kontur {
        elementy: vec![
            Element::Linia([x0, y0, z], [x1, y0, z]),
            Element::Linia([x1, y0, z], [x1, y1, z]),
            Element::Linia([x1, y1, z], [x0, y1, z]),
            Element::Linia([x0, y1, z], [x0, y0, z]),
        ],
        zamkniety: true,
    }
}
fn blisko(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b.abs().max(1.0)
}

#[test]
fn wyciagniecie_w_obie_strony() {
    let p = Ksztalt::profil(&[prost(0., 0., 10., 20., 0.)], 1).unwrap();
    for v in [[0., 0., 5.], [0., 0., -5.]] {
        let b = p.wyciagnij(v, 1).unwrap();
        let k = b.kontrola().unwrap();
        assert!(k.poprawny && blisko(k.objetosc, 1000.0), "{:?}", k);
    }
}

#[test]
fn pochylenie_znak() {
    let p = Ksztalt::profil(&[prost(0., 0., 10., 10., 0.)], 1).unwrap();
    for v in [[0., 0., 10.], [0., 0., -10.]] {
        let b = p.wyciagnij_pochylo(v, 5.0, 1).unwrap();
        let k = b.kontrola().unwrap();
        let top = 10.0 - 2.0 * 10.0 * 5f64.to_radians().tan();
        assert!(blisko(k.objetosc, 10.0 / 3.0 * (100.0 + top * top + 10.0 * top)), "{:?}", k);
        assert!((k.obwiednia_max[2] - k.obwiednia_min[2] - 10.0).abs() < 1e-6);
        assert_eq!(k.obwiednia_max[2] > 5.0, v[2] > 0.0, "kierunek wyciagniecia");
    }
}

#[test]
fn fazowanie_symetryczne() {
    let p = Ksztalt::profil(&[prost(0., 0., 10., 10., 0.)], 1).unwrap();
    let b = p.wyciagnij([0., 0., 10.], 1).unwrap();
    let kr = b.krawedzie().unwrap();
    let i = kr.iter().position(|k| k.typ == TypKrawedzi::Linia && k.kierunek[2].abs() > 0.9 && k.min[0] == 0.0 && k.min[1] == 0.0).unwrap();
    let c = b.zaokraglij(&[i as i32 + 1], 2.0, true, 2).unwrap();
    assert!(blisko(c.kontrola().unwrap().objetosc, 1000.0 - 2.0 * 2.0 / 2.0 * 10.0));
}

// #17 (2026-12-10): wynik kontroli jest pamiętany w obiekcie kształtu. Powtórka, kopia i nowe tagi muszą dać to samo
// co pierwsze liczenie, a nowy kształt z operacji (tu przesunięty) - własny, świeży wynik, nie wynik źródła.
#[test]
fn kontrola_pamietana_bez_zmiany_wyniku() {
    let p = Ksztalt::profil(&[prost(0., 0., 10., 20., 0.)], 1).unwrap();
    let b = p.wyciagnij([0., 0., 5.], 1).unwrap();
    let pierwsza = format!("{:?}", b.kontrola().unwrap());
    assert_eq!(format!("{:?}", b.kontrola().unwrap()), pierwsza, "powtórka");
    assert_eq!(format!("{:?}", b.clone().kontrola().unwrap()), pierwsza, "kopia");
    assert_eq!(format!("{:?}", b.z_tagiem(2).unwrap().kontrola().unwrap()), pierwsza, "nowe tagi");
    b.siatka(0.1, 0.5).unwrap();
    assert_eq!(format!("{:?}", b.kontrola().unwrap()), pierwsza, "po siatce");
    let m = b.przeksztalc(&mac::przesuniecie([100., 0., 0.]), 3).unwrap();
    let km = m.kontrola().unwrap();
    assert!(blisko(km.obwiednia_min[0], 100.0) && blisko(km.objetosc, 1000.0), "{:?}", km);
}

// #21 (2026-12-15): mapy ścian i krawędzi są pamiętane w obiekcie kształtu. Odpowiedzi na pytania o jedną ścianę
// muszą zgadzać się ze sobą (krawędź ściany leży na tej ścianie, każda krawędź zamkniętej bryły ma dwie ściany),
// kopia i nowe tagi - dawać to samo, a nowy kształt z operacji (tu zaokrąglony) - liczyć własne mapy, nie brać źródła.
#[test]
fn mapy_scian_i_krawedzi_pamietane_bez_zmiany_wyniku() {
    let p = Ksztalt::profil(&[prost(0., 0., 10., 20., 0.)], 1).unwrap();
    let b = p.wyciagnij([0., 0., 5.], 1).unwrap();
    let opis = |k: &Ksztalt| -> Vec<Vec<i32>> { (1..=k.liczba_scian()).map(|j| k.krawedzie_sciany(j)).collect() };
    let pierwszy = opis(&b);
    assert_eq!((b.liczba_scian(), b.liczba_krawedzi()), (6, 12));
    let mut ile_scian = vec![0; b.liczba_krawedzi() + 1];
    for (j, kr) in pierwszy.iter().enumerate() {
        assert_eq!(kr.len(), 4, "ściana {} prostopadłościanu ma 4 krawędzie", j + 1);
        for &e in kr {
            ile_scian[e as usize] += 1;
            let (_, _, srodek) = b.konce_i_srodek(e as usize).unwrap();
            assert!(b.sciana_zawiera(j + 1, srodek), "krawędź {} leży na ścianie {}", e, j + 1);
        }
    }
    assert!(ile_scian[1..].iter().all(|&n| n == 2), "{:?}", ile_scian);
    assert_eq!(opis(&b), pierwszy, "powtórka");
    assert_eq!(opis(&b.clone()), pierwszy, "kopia");
    assert_eq!(opis(&b.z_tagiem(2).unwrap()), pierwszy, "nowe tagi");
    // zaokrąglenie jednej krawędzi pionowej: 7 ścian, 15 krawędzi - mapy wyniku są nowe, nie z `b`
    let kr = b.krawedzie().unwrap();
    let i = kr.iter().position(|k| k.typ == TypKrawedzi::Linia && k.kierunek[2].abs() > 0.9).unwrap();
    let c = b.zaokraglij(&[i as i32 + 1], 2.0, false, 3).unwrap();
    assert_eq!((c.liczba_scian(), c.liczba_krawedzi()), (7, 15));
    assert_eq!(c.krawedzie().unwrap().len(), 15);
    assert_eq!(c.sciany().unwrap().len(), 7);
    assert_eq!(opis(&b), pierwszy, "źródło bez zmian po operacji");
}
