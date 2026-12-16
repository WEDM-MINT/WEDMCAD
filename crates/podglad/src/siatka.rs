//! Prosta siatka trojkatow do wyswietlania + wczytywanie STL.
use std::collections::HashMap;
use std::path::Path;

pub type V3 = [f32; 3];

/// Jedna bryla do wyswietlenia: trojkaty (3 wierzcholki) i krawedzie (odcinki).
#[derive(Clone, Debug, Default)]
pub struct Siatka {
    pub nazwa: String,
    pub trojkaty: Vec<[V3; 3]>,
    pub krawedzie: Vec<[V3; 2]>,
    /// Kolor bryly; `None` = z palety wg numeru.
    pub kolor: Option<[u8; 3]>,
    /// numer sciany (od 1; 0 = nieznany) kazdego trojkata - do zaznaczania
    pub sciana_trojkata: Vec<u32>,
    /// numer krawedzi (od 1; 0 = nieznany) kazdego odcinka z `krawedzie`
    pub krawedz_odcinka: Vec<u32>,
    /// opisy scian i krawedzi (indeks = numer - 1)
    pub opisy_scian: Vec<projekt::elementy::Opis>,
    pub opisy_krawedzi: Vec<projekt::elementy::Opis>,
    /// szkic (same linie, jasne, nie do zaznaczania)
    pub szkic: bool,
    /// punkty charakterystyczne szkicu do przyciagania: (punkt, rodzaj 0 koniec, 1 srodek, 2 centrum, 3 kwadrant)
    pub punkty: Vec<([f64; 3], u8)>,
    /// bryla ukryta w oknie (wyglad) - nie rysowana i nie do wskazania
    pub ukryta: bool,
}

/// Wynik przebudowy modelu: bryly i komunikaty o bledach (pokazywane na pasku stanu).
#[derive(Clone, Debug, Default)]
pub struct Wynik {
    pub siatki: Vec<Siatka>,
    pub bledy: Vec<String>,
    /// bledy przypisane do linii pliku (numer od 1) - do kolumny historii
    pub linie_bledow: Vec<(usize, String)>,
    /// uwagi do krokow wykonanych inaczej (np. mniejszym promieniem) - model poprawny
    pub linie_uwag: Vec<(usize, String)>,
    /// parametry modelu (nazwa, wartosc) - do regul odpornych na zmiany (`projekt::reguly::Kontekst`)
    pub parametry: Vec<(String, f64)>,
}

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-30 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 1.0] }
}
pub fn normalna(t: &[V3; 3]) -> V3 { cross(sub(t[1], t[0]), sub(t[2], t[0])) }

impl Siatka {
    /// Z siatki indeksowanej (wierzcholki f64, trojkaty jako trojki indeksow) - wygodne dla wynikow silnika.
    pub fn z_indeksowanej(nazwa: &str, wierzcholki: &[[f64; 3]], trojkaty: &[[u32; 3]]) -> Siatka {
        let p = |i: u32| { let v = wierzcholki[i as usize]; [v[0] as f32, v[1] as f32, v[2] as f32] };
        Siatka {
            nazwa: nazwa.to_string(),
            trojkaty: trojkaty.iter().filter(|t| t.iter().all(|&i| (i as usize) < wierzcholki.len())).map(|t| [p(t[0]), p(t[1]), p(t[2])]).collect(),
            ..Default::default()
        }
    }

    /// Dodaje lamana (np. krawedz bryly) jako kolejne odcinki.
    pub fn dodaj_polilinie(&mut self, punkty: &[[f64; 3]]) {
        for w in punkty.windows(2) {
            let f = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32];
            self.krawedzie.push([f(w[0]), f(w[1])]);
        }
    }

    /// Lamana krawedzi o znanym numerze (do zaznaczania).
    pub fn dodaj_krawedz(&mut self, numer: u32, punkty: &[[f64; 3]]) {
        let n = self.krawedzie.len();
        self.dodaj_polilinie(punkty);
        self.krawedz_odcinka.resize(n, 0);
        self.krawedz_odcinka.resize(self.krawedzie.len(), numer);
    }

    pub fn obwiednia(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut mn = [f64::INFINITY; 3];
        let mut mx = [f64::NEG_INFINITY; 3];
        let mut dodaj = |p: &V3| for i in 0..3 {
            let v = p[i] as f64;
            if v < mn[i] { mn[i] = v }
            if v > mx[i] { mx[i] = v }
        };
        for t in &self.trojkaty { for p in t { dodaj(p); } }
        for e in &self.krawedzie { for p in e { dodaj(p); } }
        if mn[0].is_finite() { Some((mn, mx)) } else { None }
    }

    /// Krawedzie ostre (kat miedzy sasiednimi scianami > `kat_stopnie`) i brzegowe - dla siatek bez wlasnych krawedzi (STL).
    pub fn krawedzie_ostre(&self, kat_stopnie: f32) -> Vec<[V3; 2]> {
        let (mn, mx) = match self.obwiednia() { Some(x) => x, None => return vec![] };
        let diag = ((mx[0] - mn[0]).powi(2) + (mx[1] - mn[1]).powi(2) + (mx[2] - mn[2]).powi(2)).sqrt();
        let eps = (diag * 1e-6).max(1e-12);
        let klucz = |p: &V3| [(p[0] as f64 / eps).round() as i64, (p[1] as f64 / eps).round() as i64, (p[2] as f64 / eps).round() as i64];
        let mut ids: HashMap<[i64; 3], u32> = HashMap::new();
        let mut pts: Vec<V3> = vec![];
        let mut id = |p: &V3| -> u32 {
            let k = klucz(p);
            *ids.entry(k).or_insert_with(|| { pts.push(*p); (pts.len() - 1) as u32 })
        };
        let mut kraw: HashMap<(u32, u32), Vec<V3>> = HashMap::new();
        for t in &self.trojkaty {
            let n = norm(normalna(t));
            let i = [id(&t[0]), id(&t[1]), id(&t[2])];
            if i[0] == i[1] || i[1] == i[2] || i[0] == i[2] { continue; }
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let k = if i[a] < i[b] { (i[a], i[b]) } else { (i[b], i[a]) };
                kraw.entry(k).or_default().push(n);
            }
        }
        let prog = kat_stopnie.to_radians().cos();
        let mut out = vec![];
        for ((a, b), ns) in kraw {
            let ostra = ns.len() != 2 || dot(ns[0], ns[1]) < prog;
            if ostra { out.push([pts[a as usize], pts[b as usize]]); }
        }
        out
    }

    pub fn z_stl(sciezka: &Path) -> Result<Siatka, String> {
        let b = std::fs::read(sciezka).map_err(|e| format!("{}: {e}", sciezka.display()))?;
        let nazwa = sciezka.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut tr: Vec<[V3; 3]> = vec![];
        let binarny = b.len() >= 84 && {
            let n = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize;
            b.len() == 84 + 50 * n
        };
        if binarny {
            let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
            let n = (b.len() - 84) / 50;
            for i in 0..n {
                let o = 84 + 50 * i + 12;
                tr.push([[f(o), f(o + 4), f(o + 8)], [f(o + 12), f(o + 16), f(o + 20)], [f(o + 24), f(o + 28), f(o + 32)]]);
            }
        } else {
            let s = String::from_utf8_lossy(&b);
            let mut v: Vec<V3> = vec![];
            for l in s.lines() {
                let l = l.trim();
                if let Some(r) = l.strip_prefix("vertex") {
                    let w: Vec<f32> = r.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if w.len() == 3 { v.push([w[0], w[1], w[2]]); }
                }
            }
            for c in v.chunks_exact(3) { tr.push([c[0], c[1], c[2]]); }
        }
        if tr.is_empty() { return Err(format!("{}: brak trojkatow (to nie jest plik STL?)", sciezka.display())); }
        tr.retain(|t| t.iter().all(|p| p.iter().all(|x| x.is_finite())));
        let mut s = Siatka { nazwa, trojkaty: tr, ..Default::default() };
        s.krawedzie = s.krawedzie_ostre(30.0);
        Ok(s)
    }
}

/// Wierzcholek do GPU.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Wierz {
    pub poz: [f32; 3],
    pub nrm: [f32; 3],
    pub kol: [u8; 4],
}

/// Trojkaty z gladkimi normalnymi (zagiecia ostrzejsze niz 35 stopni zostaja ostre). `origin` odejmowany od pozycji.
pub fn wierzcholki_trojkatow(s: &Siatka, origin: [f64; 3], kolor: [u8; 3]) -> Vec<Wierz> {
    let (mn, mx) = match s.obwiednia() { Some(x) => x, None => return vec![] };
    let diag = ((mx[0] - mn[0]).powi(2) + (mx[1] - mn[1]).powi(2) + (mx[2] - mn[2]).powi(2)).sqrt();
    let eps = (diag * 1e-6).max(1e-12);
    let klucz = |p: &V3| [(p[0] as f64 / eps).round() as i64, (p[1] as f64 / eps).round() as i64, (p[2] as f64 / eps).round() as i64];
    let nt = s.trojkaty.len();
    let nf: Vec<V3> = s.trojkaty.iter().map(normalna).collect(); // dlugosc ~ 2*pole
    let mut grupy: HashMap<[i64; 3], Vec<u32>> = HashMap::with_capacity(nt * 2);
    for (i, t) in s.trojkaty.iter().enumerate() {
        for p in t { grupy.entry(klucz(p)).or_default().push(i as u32); }
    }
    let prog = 35f32.to_radians().cos();
    let mut out = Vec::with_capacity(nt * 3);
    for (i, t) in s.trojkaty.iter().enumerate() {
        let ni = norm(nf[i]);
        for p in t {
            let mut sum = [0f32; 3];
            if let Some(g) = grupy.get(&klucz(p)) {
                for &j in g {
                    let nj = nf[j as usize];
                    let l = dot(nj, nj).sqrt();
                    if l > 1e-30 && dot(ni, nj) / l > prog {
                        sum = [sum[0] + nj[0], sum[1] + nj[1], sum[2] + nj[2]];
                    }
                }
            }
            let n = if dot(sum, sum) > 0.0 { norm(sum) } else { ni };
            out.push(Wierz {
                poz: [(p[0] as f64 - origin[0]) as f32, (p[1] as f64 - origin[1]) as f32, (p[2] as f64 - origin[2]) as f32],
                nrm: n,
                kol: [kolor[0], kolor[1], kolor[2], 255],
            });
        }
    }
    out
}

#[cfg(test)]
mod testy {
    use super::*;

    fn szescian() -> Siatka {
        let v = [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.], [0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]];
        let mut t = vec![];
        for [a, b, c, d] in [[0u32, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [2, 3, 7, 6], [1, 2, 6, 5], [3, 0, 4, 7]] {
            t.push([a, b, c]);
            t.push([a, c, d]);
        }
        Siatka::z_indeksowanej("szescian", &v, &t)
    }

    #[test]
    fn szescian_ma_12_ostrych_krawedzi() {
        let s = szescian();
        assert_eq!(s.trojkaty.len(), 12);
        // 12 krawedzi sasiadujacych scian pod katem 90 stopni (przekatne scian sa plaskie)
        assert_eq!(s.krawedzie_ostre(30.0).len(), 12);
    }

    #[test]
    fn stl_zapis_i_odczyt_binarny() {
        let s = szescian();
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&(s.trojkaty.len() as u32).to_le_bytes());
        for t in &s.trojkaty {
            for _ in 0..3 { b.extend_from_slice(&0f32.to_le_bytes()); }
            for p in t { for c in p { b.extend_from_slice(&c.to_le_bytes()); } }
            b.extend_from_slice(&[0, 0]);
        }
        let sc = std::env::temp_dir().join("podglad_test.stl");
        std::fs::write(&sc, b).unwrap();
        let r = Siatka::z_stl(&sc).unwrap();
        assert_eq!(r.trojkaty.len(), 12);
        assert_eq!(r.krawedzie.len(), 12);
        assert!(Siatka::z_stl(std::path::Path::new("/nie/ma.stl")).is_err());
    }

    #[test]
    fn stl_tekstowy() {
        let sc = std::env::temp_dir().join("podglad_test_ascii.stl");
        std::fs::write(&sc, "solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid x\n").unwrap();
        assert_eq!(Siatka::z_stl(&sc).unwrap().trojkaty.len(), 1);
    }

    #[test]
    fn gladkie_normalne_walca_i_ostre_szescianu() {
        let s = szescian();
        let w = wierzcholki_trojkatow(&s, [0.5, 0.5, 0.5], [200, 200, 200]);
        assert_eq!(w.len(), 36);
        // w szescianie kazdy wierzcholek ma normalna swojej sciany (ostre krawedzie, brak wygladzania)
        for t in w.chunks(3) {
            let n = t[0].nrm;
            assert!(t.iter().all(|v| v.nrm == n));
            assert!((n[0].abs() + n[1].abs() + n[2].abs() - 1.0).abs() < 1e-5);
        }
    }
}
