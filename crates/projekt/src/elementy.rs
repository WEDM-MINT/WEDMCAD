//! Zaznaczone elementy modelu (sciany, krawedzie): opis geometryczny, wspolny dla okna, notatek i agenta.
//! Numer elementu jest wazny tylko dla biezacej przebudowy - w pliku `.bryla` element wskazuje sie regula.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Opis {
    /// sciana: plaszczyzna, walec, stozek, kula, torus, inna; krawedz: linia, okrag, luk, inna
    pub typ: String,
    pub srodek: [f64; 3],
    /// sciana plaska: normalna na zewnatrz; walec: os; krawedz prosta: kierunek; okrag/luk: os
    pub kierunek: [f64; 3],
    pub promien: f64,
    /// sciana: pole [mm2]; krawedz: dlugosc [mm]
    pub miara: f64,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Rodzaj {
    #[serde(rename = "sciana")]
    Sciana,
    #[serde(rename = "krawedz")]
    Krawedz,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Element {
    pub rodzaj: Rodzaj,
    pub bryla: String,
    /// numer (od 1) w biezacej przebudowie
    pub numer: u32,
    pub opis: Opis,
}

fn p(v: [f64; 3]) -> String {
    let f = |x: f64| { let r = (x * 100.0).round() / 100.0; if r == 0.0 { "0".to_string() } else { format!("{r}") } };
    format!("({}, {}, {})", f(v[0]), f(v[1]), f(v[2]))
}

impl Element {
    /// Opis dla agenta (jedna linia).
    pub fn tekst(&self) -> String {
        let o = &self.opis;
        match self.rodzaj {
            Rodzaj::Sciana => {
                let mut t = format!("ściana ({}) bryły {}, środek {}", o.typ, self.bryla, p(o.srodek));
                match o.typ.as_str() {
                    "plaszczyzna" => t.push_str(&format!(", normalna {}", p(o.kierunek))),
                    "walec" | "stozek" => t.push_str(&format!(", oś {}, promień {:.2}", p(o.kierunek), o.promien)),
                    _ => {}
                }
                t.push_str(&format!(", pole {:.1} mm², obwiednia {} - {}", o.miara, p(o.min), p(o.max)));
                t
            }
            Rodzaj::Krawedz => {
                let mut t = format!("krawędź ({}) bryły {}, środek {}", o.typ, self.bryla, p(o.srodek));
                match o.typ.as_str() {
                    "linia" => t.push_str(&format!(", kierunek {}", p(o.kierunek))),
                    "okrag" | "luk" => t.push_str(&format!(", oś {}, promień {:.2}", p(o.kierunek), o.promien)),
                    _ => {}
                }
                t.push_str(&format!(", długość {:.1} mm, obwiednia {} - {}", o.miara, p(o.min), p(o.max)));
                t
            }
        }
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn opis_krawedzi() {
        let e = Element { rodzaj: Rodzaj::Krawedz, bryla: "b".into(), numer: 3, opis: Opis { typ: "linia".into(), srodek: [1.0, 0.0, 2.004], kierunek: [0.0, 0.0, 1.0], miara: 10.0, ..Default::default() } };
        let t = e.tekst();
        assert!(t.starts_with("krawędź (linia) bryły b, środek (1, 0, 2)"), "{t}");
        assert!(t.contains("długość 10.0 mm"));
    }
}
