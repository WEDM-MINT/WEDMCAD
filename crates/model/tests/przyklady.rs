//! Przyklady z katalogu `przyklady/` buduja sie poprawnie; tam gdzie jest wzor analityczny - objetosc sie zgadza.
use model::*;
use std::f64::consts::PI;
use std::path::PathBuf;
use std::time::Instant;

fn katalog() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../przyklady")
}
fn buduj(nazwa: &str) -> (Wynik, f64) {
    let p = katalog().join(nazwa);
    let m = Model::z_pliku(&p).unwrap();
    let t = Instant::now();
    let w = przebuduj(&m, &Opcje { katalog: katalog(), ..Opcje::default() });
    (w, t.elapsed().as_secs_f64() * 1000.0)
}
fn rel(a: f64, b: f64) {
    let e = (a - b).abs() / b.abs();
    assert!(e < 1e-6, "objetosc {} vs wzor {} (blad wzgl. {:e})", a, b, e);
}

#[test]
fn wszystkie_przyklady_buduja_sie() {
    let mut pliki: Vec<_> = std::fs::read_dir(katalog()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with('0') && n.ends_with(".bryla")).collect();
    pliki.sort();
    assert!(pliki.len() >= 6);
    for n in pliki {
        let (w, ms) = buduj(&n);
        let v: f64 = w.bryly.iter().map(|b| b.objetosc).sum();
        println!("PRZYKLAD {} | ok={} | V={:.3} mm3 | {:.0} ms", n, w.ok(), v, ms);
        assert!(w.ok(), "{}: {:?}", n, w.bledy.iter().map(|b| b.to_string()).collect::<Vec<_>>());
        assert!(!w.bryly.is_empty());
    }
}

#[test]
fn przyklad_01_wzor() {
    let (w, _) = buduj("01_plyta_z_otworami.bryla");
    let (l, b, h, r, rr) = (24000.0, 10000.0, 1200.0, 300.0, 20.0);
    rel(w.bryly[0].objetosc, l * b * h - PI * r * r * h - 4.0 * (1.0 - PI / 4.0) * rr * rr * h);
}
#[test]
fn przyklad_02_wzor() {
    let (w, ms) = buduj("02_plyta_siatka_otworow.bryla");
    // 400 otworow r=10 w plycie 920x920x20 + faza 1 mm na gornych krawedziach otworow (Pappus: 0.5 d^2 * 2 pi (r + d/3))
    let v = 920.0 * 920.0 * 20.0 - 400.0 * PI * 100.0 * 20.0 - 400.0 * 0.5 * 2.0 * PI * (10.0 + 1.0 / 3.0);
    rel(w.bryly[0].objetosc, v);
    assert!(ms < 3000.0, "{} ms", ms);
}
#[test]
fn przyklad_03_wzor() {
    let (w, _) = buduj("03_belka_po_luku_3d.bryla");
    let a = 2.0 * 200.0 * 20.0 + 12.0 * 260.0;
    rel(w.bryly[0].objetosc, a * (3000.0 + PI * 2000.0 / 2.0 + 1500.0));
}
#[test]
fn przyklad_06_wzor() {
    let (w, _) = buduj("06_zlozenie_z_wstawionych.bryla");
    assert_eq!(w.bryly.len(), 4);
    let vs: Vec<f64> = w.bryly.iter().map(|b| b.objetosc).collect();
    rel(vs[0], PI * 400.0 * 400.0 * 5000.0);
    rel(vs[2], 7000.0 * 900.0 * 600.0);
}
