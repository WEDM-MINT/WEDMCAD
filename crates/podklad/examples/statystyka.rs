// Uzycie: statystyka <plik.dwg|dxf|pdf> [skala_n] [zapis.dxf]
use std::path::Path;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let o = podklad::OpcjePdf { skala_n: a.get(2).and_then(|s| podklad::parsuj_skale(s)), ..Default::default() };
    let t = Instant::now();
    match podklad::wczytaj(Path::new(&a[1]), &o) {
        Err(e) => println!("BLAD {e}"),
        Ok(p) => {
            println!("czas={:?} warstw={} {:?} jednostki={} bledy_odzysk={}", t.elapsed(), p.warstwy.len(), p.liczby(), p.jednostki.nazwa(), p.odzyskane_bledy);
            println!("obwiednia={:?}", p.obwiednia);
            for w in p.warstwy.iter().take(30) { println!("  warstwa {:?} {:?} {}", w.nazwa, w.kolor, w.widoczna); }
            for w in &p.ostrzezenia { println!("  ostrz: {w}"); }
            if let Some(z) = a.get(3) { let t = Instant::now(); podklad::zapisz_dxf(&p, Path::new(z)).unwrap(); println!("zapis DXF {:?}", t.elapsed()); }
        }
    }
}
