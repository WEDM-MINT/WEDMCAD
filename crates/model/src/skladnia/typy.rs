//! Typy skladni: osie, plaszczyzny, reguly wyboru, elementy szkicu, rodzaje cech i instrukcje.

use crate::wyr::*;

pub type Pt = Vec<Wyr>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os3 {
    X,
    Y,
    Z,
}
impl Os3 {
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn wektor(self) -> [f64; 3] {
        let mut v = [0.0; 3];
        v[self.idx()] = 1.0;
        v
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pl {
    XY,
    XZ,
    YZ,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kier {
    Gora,
    Dol,
    Lewa,
    Prawa,
    Przod,
    Tyl,
}
impl Kier {
    /// (os, znak)
    pub fn os_znak(self) -> (Os3, f64) {
        match self {
            Kier::Gora => (Os3::Z, 1.0),
            Kier::Dol => (Os3::Z, -1.0),
            Kier::Lewa => (Os3::X, -1.0),
            Kier::Prawa => (Os3::X, 1.0),
            Kier::Przod => (Os3::Y, -1.0),
            Kier::Tyl => (Os3::Y, 1.0),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Wybor {
    Kier(Kier),
    Reguly(Vec<Regula>),
}
#[derive(Clone, Debug)]
pub struct Odn {
    pub bryla: String,
    pub wybor: Wybor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Por {
    Rowne,
    Wieksze,
    Mniejsze,
    WiekszeRowne,
    MniejszeRowne,
}
#[derive(Clone, Debug)]
pub enum Regula {
    Wszystkie,
    Rownolegle(Os3),
    Prostopadle(Os3),
    Normalna(Os3, Option<f64>),
    Na(Odn),
    Wsp(Os3, Por, Wyr),
    ZCechy(String),
    Okragle,
    Proste,
    Luki,
    Plaskie,
    Walcowe,
    Promien(Wyr),
    Wewnatrz(Pt, Pt),
    /// sciana, na ktorej lezy punkt (kawalek sciany podzielonej odcisnieciem)
    Zawiera(Pt),
    /// grupy regul rozdzielone ';' - element pasuje, gdy pasuje do ktorejkolwiek grupy (kazda grupa musi cos wybrac)
    Lub(Vec<Vec<Regula>>),
}

#[derive(Clone, Debug)]
pub enum Plan {
    Std { pl: Pl, przes: Option<Wyr> },
    Sciana(Odn),
}
#[derive(Clone, Debug)]
pub enum Seg {
    Pt(Pt),
    Luk { mid: Pt, end: Pt },
    Wyb { b: Wyr, end: Pt },
}
#[derive(Clone, Debug)]
pub struct SzykSzk {
    pub n: Pt,
    pub d: Pt,
}
#[derive(Clone, Debug)]
pub enum ElSzk {
    Prostokat(Pt, Pt),
    Okrag { c: Pt, r: Wyr },
    Polilinia { seg: Vec<Seg>, zamknieta: bool },
}
#[derive(Clone, Debug)]
pub struct ElementSzkicu {
    pub el: ElSzk,
    pub szyk: Option<SzykSzk>,
}
#[derive(Clone, Debug)]
pub enum OsObr {
    Glob(Os3, Option<Pt>),
    Dwa(Pt, Pt),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Suma,
    Roznica,
    Wspolna,
}
#[derive(Clone, Debug)]
pub enum Rodzaj {
    Szkic { plan: Plan, el: Vec<ElementSzkicu> },
    Sciezka { seg: Vec<Seg>, zamknieta: bool },
    Wyciagnij { szkic: String, dl: Wyr, sym: bool, przeciwnie: bool, pochylenie: Option<Wyr>, do_bryly: Option<String> },
    /// wyciagniecie scian plaskich bryly wzdluz ich normalnej: D > 0 dodaje material, D < 0 zabiera (w miejscu)
    WyciagnijSciane { odn: Odn, dl: Wyr },
    Obrot { szkic: String, os: OsObr, kat: Option<Wyr> },
    Przeciagnij { szkic: String, sciezka: String },
    Przejscie { szkice: Vec<String>, gladkie: bool },
    Wytnij { szkic: String, cel: String, glebokosc: Option<Wyr>, sym: bool, przeciwnie: bool },
    Logika { op: Op, args: Vec<String>, zachowaj: bool },
    /// tylko: bez rozciagania na krawedzie styczne (`tylko.rs`)
    Zaokr { bryla: String, reguly: Vec<Regula>, r: Wyr, faz: bool, tylko: bool },
    Skorupa { bryla: String, grub: Wyr, otwarte: Vec<Regula>, na_zewnatrz: bool },
    SzykLin { bryla: String, grupy: Vec<(Wyr, Pt)> },
    SzykKol { bryla: String, n: Wyr, os: OsObr, kat: Option<Wyr> },
    Lustro { bryla: String, pl: Pl, przes: Option<Wyr>, dodaj: bool },
    Przesun { bryla: String, v: Pt },
    /// kopia bryly (oryginal zostaje), opcjonalnie przesunieta
    Kopia { bryla: String, v: Option<Pt> },
    /// usuniecie krawedzi miedzy scianami na jednej powierzchni (bez regul - cala bryla)
    Ujednolic { bryla: String, reguly: Option<Vec<Regula>> },
    /// linie szkicu dziela sciany bryly, na ktorych leza
    Odcisnij { szkic: String, bryla: String },
    Wstaw { plik: String, par: Vec<(String, Wyr)> },
    Wynik(Vec<String>),
}
#[derive(Clone, Debug)]
pub struct Cecha {
    pub linia: usize,
    pub nazwa: Option<String>,
    pub rodzaj: Rodzaj,
    pub rozlaczne: bool,
}
#[derive(Clone, Debug)]
pub enum Instr {
    Param { linia: usize, nazwa: String, wyr: Wyr, tekst: String },
    Cecha(Cecha),
}
impl Instr {
    pub fn linia(&self) -> usize {
        match self {
            Instr::Param { linia, .. } => *linia,
            Instr::Cecha(c) => c.linia,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BladSkladni {
    pub linia: usize,
    pub tekst: String,
}
