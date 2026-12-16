// Uzycie: teksty <plik> - wypisuje pierwsze teksty (do wyboru miejsca zrzutu)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = podklad::wczytaj(std::path::Path::new(&a[1]), &Default::default()).unwrap();
    for e in p.elementy.iter().filter(|e| matches!(e.ksztalt, podklad::Ksztalt::Tekst { .. })).step_by(97).take(6) { println!("{:?}", e.ksztalt); }
}
