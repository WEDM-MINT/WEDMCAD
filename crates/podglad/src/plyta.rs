//! Plyta robocza jak w Tinkercadzie, ale ciemna: prostokat stolu drukarki na z=0 z siatka jak papier milimetrowy
//! (linie co 1 mm, mocniejsze co 10 mm, obrys, wyrazne osie symetrii x=0 i y=0). Widok nie oddala sie tak, zeby linie co 1 mm zniknely
//! (`MIN_PX_NA_MM`), chyba ze trzeba pokazac wiekszy model lub rysunek. Rozmiar 180 x 180 mm (prosba uzytkownika 2026-11-29, Bambu Lab A1 mini).
use crate::gl::DaneObiektu;
use crate::siatka::Wierz;

pub const ROZMIAR_MM: f64 = 180.0;
/// Najmniejszy odstep linii co 1 mm na ekranie [px] - granica oddalania.
pub const MIN_PX_NA_MM: f64 = 3.0;

const PLYTA: [u8; 3] = [36, 41, 54];
const PLYTA_ALFA: u8 = 160;
const LINIA_1: [u8; 3] = [60, 70, 92];
const LINIA_10: [u8; 3] = [92, 108, 142];
const OBRYS: [u8; 3] = [140, 162, 205];
/// osie symetrii plyty (x=0, y=0) - wyrazniejsze niz linie co 10 mm, jak w Tinkercadzie
const OS: [u8; 3] = [150, 180, 235];
/// szerokosc paska osi [mm] i jego wysokosc nad plyta (zeby nie migotal z wypelnieniem)
const OS_SZER: f64 = 0.3;
const OS_Z: f64 = 0.02;

fn w(x: f64, y: f64, k: [u8; 3]) -> Wierz { wz(x, y, 0.0, k) }
fn wz(x: f64, y: f64, z: f64, k: [u8; 3]) -> Wierz { Wierz { poz: [x as f32, y as f32, z as f32], nrm: [0.0, 0.0, 1.0], kol: [k[0], k[1], k[2], 255] } }

/// Prostokat (dwa trojkaty) od (x1,y1) do (x2,y2) tuz nad plyta.
fn pasek(t: &mut Vec<Wierz>, x1: f64, y1: f64, x2: f64, y2: f64, k: [u8; 3]) {
    let z = OS_Z;
    t.extend([wz(x1, y1, z, k), wz(x2, y1, z, k), wz(x2, y2, z, k), wz(x1, y1, z, k), wz(x2, y2, z, k), wz(x1, y2, z, k)]);
}

/// Zakresy linii: 0 = co 1 mm (chowane przy oddaleniu), 1 = co 10 mm i obrys.
pub fn plyta(rozmiar: f64) -> DaneObiektu {
    let h = rozmiar / 2.0;
    let mut trojkaty = vec![w(-h, -h, PLYTA), w(h, -h, PLYTA), w(h, h, PLYTA), w(-h, -h, PLYTA), w(h, h, PLYTA), w(-h, h, PLYTA)];
    // wypelnienie polprzezroczyste: bryla pod plyta przeswituje (prosba uzytkownika 2026-11-29)
    for v in &mut trojkaty { v.kol[3] = PLYTA_ALFA; }
    // osie symetrii x=0 i y=0 jako paski o stalej szerokosci w mm (wyrazne jak w Tinkercadzie)
    let s = OS_SZER / 2.0;
    pasek(&mut trojkaty, -s, -h, s, h, OS);
    pasek(&mut trojkaty, -h, -s, h, s, OS);
    let n = rozmiar.round() as i64;
    let mut drobne = vec![];
    let mut grube = vec![];
    for i in 0..=n {
        let x = -h + i as f64;
        if 2 * i == n {
            // os symetrii: pasek w trojkatach (wyzej) + linia, zeby byla widoczna takze z daleka
            grube.extend([w(x, -h, OS), w(x, h, OS), w(-h, x, OS), w(h, x, OS)]);
            continue;
        }
        let (lista, k) = if i == 0 || i == n { (&mut grube, OBRYS) } else if i % 10 == 0 { (&mut grube, LINIA_10) } else { (&mut drobne, LINIA_1) };
        lista.extend([w(x, -h, k), w(x, h, k), w(-h, x, k), w(h, x, k)]);
    }
    let nd = drobne.len() as i32;
    let ng = grube.len() as i32;
    let mut linie = drobne;
    linie.extend(grube);
    DaneObiektu { origin: [0.0; 3], trojkaty, linie, zakresy: vec![(0, 0, nd), (1, nd, ng)] }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn siatka_180() {
        let p = plyta(180.0);
        // 181 linii w kazdym kierunku: 18 grubych (co 10 mm, z obrysem) + os, 162 drobne; po 2 wierzcholki
        assert_eq!(p.zakresy[0].2, 162 * 2 * 2);
        assert_eq!(p.zakresy[1].2, (18 + 1) * 2 * 2);
        assert_eq!(p.trojkaty.len(), 6 + 2 * 6);
    }
}
