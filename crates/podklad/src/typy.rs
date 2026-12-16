//! Wspolna postac podkladu 2D/2,5D (wynik odczytu DWG, DXF i PDF).

pub type P3 = [f64; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Warstwa {
    pub nazwa: String,
    pub kolor: [u8; 3],
    pub widoczna: bool,
}

/// Ksztalt w ukladzie swiata (po rozwinieciu blokow). Katy w radianach, lukow przeciwnie do ruchu wskazowek.
/// `Okrag` i `Luk` leza w plaszczyznie XY (na wysokosci `srodek[2]`); inne polozenia sa zamieniane na `Krzywa`.
#[derive(Clone, Debug, PartialEq)]
pub enum Ksztalt {
    Linia { a: P3, b: P3 },
    Okrag { srodek: P3, promien: f64 },
    Luk { srodek: P3, promien: f64, od: f64, do_: f64 },
    Polilinia { punkty: Vec<P3>, zamknieta: bool },
    /// Krzywa (splajn, elipsa, Bezier) juz podzielona na odcinki.
    Krzywa { punkty: Vec<P3> },
    /// `wyr`: 0 = od lewej, 1 = srodek, 2 = do prawej.
    Tekst { pozycja: P3, wysokosc: f64, obrot: f64, tekst: String, wyr: u8 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// Indeks w `Podklad::warstwy`.
    pub warstwa: usize,
    /// Kolor elementu; `None` = kolor warstwy.
    pub kolor: Option<[u8; 3]>,
    pub ksztalt: Ksztalt,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jednostki {
    Brak,
    Mm,
    Cm,
    M,
    Cale,
    Inne(i16),
}

impl Jednostki {
    pub fn z_insunits(i: i16) -> Self {
        match i {
            0 => Jednostki::Brak,
            1 => Jednostki::Cale,
            4 => Jednostki::Mm,
            5 => Jednostki::Cm,
            6 => Jednostki::M,
            x => Jednostki::Inne(x),
        }
    }
    pub fn nazwa(&self) -> String {
        match self {
            Jednostki::Brak => "brak".into(),
            Jednostki::Mm => "mm".into(),
            Jednostki::Cm => "cm".into(),
            Jednostki::M => "m".into(),
            Jednostki::Cale => "cale".into(),
            Jednostki::Inne(i) => format!("jednostka {i}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zrodlo {
    Dwg,
    Dxf,
    Pdf,
}

#[derive(Clone, Debug)]
pub struct Podklad {
    pub warstwy: Vec<Warstwa>,
    pub elementy: Vec<Element>,
    pub jednostki: Jednostki,
    /// (min, max) po wszystkich elementach; `None` gdy pusty.
    pub obwiednia: Option<(P3, P3)>,
    pub ostrzezenia: Vec<String>,
    pub zrodlo: Zrodlo,
    /// Ile bledow odzyskal czytnik w trybie failsafe (DWG/DXF).
    pub odzyskane_bledy: usize,
}

impl Podklad {
    pub fn pusty(zrodlo: Zrodlo) -> Self {
        Podklad { warstwy: vec![], elementy: vec![], jednostki: Jednostki::Brak, obwiednia: None, ostrzezenia: vec![], zrodlo, odzyskane_bledy: 0 }
    }

    pub fn indeks_warstwy(&mut self, nazwa: &str, kolor: [u8; 3], widoczna: bool) -> usize {
        if let Some(i) = self.warstwy.iter().position(|w| w.nazwa == nazwa) {
            return i;
        }
        self.warstwy.push(Warstwa { nazwa: nazwa.to_string(), kolor, widoczna });
        self.warstwy.len() - 1
    }

    pub fn przelicz_obwiednie(&mut self) {
        let mut mn = [f64::INFINITY; 3];
        let mut mx = [f64::NEG_INFINITY; 3];
        let mut dodaj = |p: &P3| {
            for i in 0..3 {
                if p[i] < mn[i] { mn[i] = p[i]; }
                if p[i] > mx[i] { mx[i] = p[i]; }
            }
        };
        for e in &self.elementy {
            match &e.ksztalt {
                Ksztalt::Linia { a, b } => { dodaj(a); dodaj(b); }
                Ksztalt::Okrag { srodek, promien } => {
                    dodaj(&[srodek[0] - promien, srodek[1] - promien, srodek[2]]);
                    dodaj(&[srodek[0] + promien, srodek[1] + promien, srodek[2]]);
                }
                Ksztalt::Luk { srodek, promien, od, do_ } => {
                    // koniec i poczatek + punkty kwadrantowe w zakresie
                    let mut kat = *od;
                    let mut kon = *do_;
                    while kon <= kat { kon += std::f64::consts::TAU; }
                    let mut pts = vec![kat, kon];
                    let mut k = (kat / std::f64::consts::FRAC_PI_2).ceil() * std::f64::consts::FRAC_PI_2;
                    while k < kon { pts.push(k); k += std::f64::consts::FRAC_PI_2; }
                    kat = 0.0; let _ = kat;
                    for t in pts { dodaj(&[srodek[0] + promien * t.cos(), srodek[1] + promien * t.sin(), srodek[2]]); }
                }
                Ksztalt::Polilinia { punkty, .. } | Ksztalt::Krzywa { punkty } => for p in punkty { dodaj(p); },
                Ksztalt::Tekst { pozycja, .. } => dodaj(pozycja),
            }
        }
        self.obwiednia = if mn[0].is_finite() { Some((mn, mx)) } else { None };
    }

    /// Mnozy wszystkie wspolrzedne (wzgledem poczatku ukladu).
    pub fn skaluj(&mut self, f: f64) {
        let s = |p: &mut P3| { p[0] *= f; p[1] *= f; p[2] *= f; };
        for e in &mut self.elementy {
            match &mut e.ksztalt {
                Ksztalt::Linia { a, b } => { s(a); s(b); }
                Ksztalt::Okrag { srodek, promien } => { s(srodek); *promien *= f; }
                Ksztalt::Luk { srodek, promien, .. } => { s(srodek); *promien *= f; }
                Ksztalt::Polilinia { punkty, .. } | Ksztalt::Krzywa { punkty } => for p in punkty { s(p); },
                Ksztalt::Tekst { pozycja, wysokosc, .. } => { s(pozycja); *wysokosc *= f; }
            }
        }
        self.przelicz_obwiednie();
    }

    /// Liczba elementow wg rodzaju: (linie, luki+okregi, polilinie, krzywe, teksty).
    pub fn liczby(&self) -> Liczby {
        let mut l = Liczby::default();
        for e in &self.elementy {
            match e.ksztalt {
                Ksztalt::Linia { .. } => l.linie += 1,
                Ksztalt::Okrag { .. } => l.okregi += 1,
                Ksztalt::Luk { .. } => l.luki += 1,
                Ksztalt::Polilinia { .. } => l.polilinie += 1,
                Ksztalt::Krzywa { .. } => l.krzywe += 1,
                Ksztalt::Tekst { .. } => l.teksty += 1,
            }
        }
        l
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Liczby {
    pub linie: usize,
    pub okregi: usize,
    pub luki: usize,
    pub polilinie: usize,
    pub krzywe: usize,
    pub teksty: usize,
}

impl Liczby {
    pub fn razem(&self) -> usize { self.linie + self.okregi + self.luki + self.polilinie + self.krzywe + self.teksty }
}

/// Przeksztalcenie afiniczne 3x4 (wiersze: x', y', z'; kolumna 3 = przesuniecie).
#[derive(Clone, Copy, Debug)]
pub struct Af(pub [[f64; 4]; 3]);

impl Af {
    pub const ID: Af = Af([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]]);
    pub fn przesuniecie(x: f64, y: f64, z: f64) -> Af { Af([[1., 0., 0., x], [0., 1., 0., y], [0., 0., 1., z]]) }
    /// self po `b` (najpierw b, potem self).
    pub fn po(&self, b: &Af) -> Af {
        let mut r = [[0.0; 4]; 3];
        for i in 0..3 {
            for j in 0..4 {
                let mut s = if j == 3 { self.0[i][3] } else { 0.0 };
                for k in 0..3 { s += self.0[i][k] * b.0[k][j]; }
                r[i][j] = s;
            }
        }
        Af(r)
    }
    pub fn pkt(&self, p: P3) -> P3 {
        let m = &self.0;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    }
    pub fn kier(&self, p: P3) -> P3 {
        let m = &self.0;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
        ]
    }
    /// Czy zachowuje ksztalt kola w XY (jednakowa skala X i Y, bez odbicia, bez pochylenia z i skosu).
    /// Zwraca (skala, obrot) gdy tak.
    pub fn podobienstwo_xy(&self) -> Option<(f64, f64)> {
        let m = &self.0;
        let (a, b, c, d) = (m[0][0], m[1][0], m[0][1], m[1][1]);
        let sx = a.hypot(b);
        let sy = c.hypot(d);
        let tol = 1e-9 * sx.max(sy).max(1e-30);
        if m[2][0].abs() > tol || m[2][1].abs() > tol || m[0][2].abs() > tol || m[1][2].abs() > tol { return None; }
        if m[2][2] <= 0.0 { return None; }
        if (sx - sy).abs() > 1e-7 * sx.max(sy) { return None; }
        if (a * d - b * c) <= 0.0 { return None; }
        if (a * c + b * d).abs() > 1e-7 * sx * sy { return None; }
        Some((sx, b.atan2(a)))
    }
}
