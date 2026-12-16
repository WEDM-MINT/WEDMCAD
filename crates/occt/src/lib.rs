//! Bezpieczne API Rust nad OpenCASCADE 7.6 (przez `shim.cpp`).
//!
//! Zasady: zaden wyjątek C++ nie przechodzi do Rusta; kazdy blad to `Err(String)` po polsku.
//! `Ksztalt` = ksztalt OCCT + tagi historii (z jakiej cechy pochodzi kazda sciana i krawedz).

use std::ffi::{c_char, c_int, c_void, CStr, CString};

type H = *mut c_void;

extern "C" {
    fn b_blad() -> *const c_char;
    fn b_wersja() -> *const c_char;
    fn b_limit(s: f64);
    fn b_przekroczono() -> c_int;
    fn b_zwolnij(a: H);
    fn b_kopia(a: H) -> H;
    fn b_wire(nel: c_int, kinds: *const c_int, data: *const f64, closed: c_int, fid: c_int) -> H;
    fn b_profil(nw: c_int, nel: *const c_int, closed: *const c_int, kinds: *const c_int, data: *const f64, fid: c_int) -> H;
    fn b_wyciagnij(a: H, dx: f64, dy: f64, dz: f64, fid: c_int) -> H;
    fn b_sciana(a: H, idx: c_int, fid: c_int) -> H;
    fn b_pogrub_sciane(a: H, idx: c_int, d: f64, fid: c_int) -> H;
    fn b_wyciagnij_pochylo(a: H, dx: f64, dy: f64, dz: f64, kat: f64, fid: c_int) -> H;
    fn b_obroc_profil(a: H, px: f64, py: f64, pz: f64, ax: f64, ay: f64, az: f64, kat: f64, fid: c_int) -> H;
    fn b_rura(p: H, s: H, fid: c_int) -> H;
    fn b_przejscie(n: c_int, p: *const H, gladkie: c_int, fid: c_int) -> H;
    fn b_boole(op: c_int, a: H, nt: c_int, t: *const H, fid: c_int, scal: c_int) -> H;
    fn b_zaokraglij(a: H, n: c_int, idx: *const c_int, r: f64, faz: c_int, fid: c_int) -> H;
    fn b_skorupa(a: H, nf: c_int, idx: *const c_int, grub: f64, fid: c_int) -> H;
    fn b_transf(a: H, m: *const f64, fid: c_int) -> H;
    fn b_lustro(a: H, px: f64, py: f64, pz: f64, nx: f64, ny: f64, nz: f64, fid: c_int) -> H;
    fn b_szyk(a: H, n: c_int, m: *const f64, fid: c_int) -> H;
    fn b_zloz(n: c_int, t: *const H, fid: c_int) -> H;
    fn b_odcisnij(a: H, nt: c_int, t: *const H, fid: c_int) -> H;
    fn b_wypelnij(a: H, fid: c_int) -> H;
    fn b_konce_krawedzi(a: H, idx: c_int, out: *mut f64) -> c_int;
    fn b_w_bryle(a: H, x: f64, y: f64, z: f64) -> c_int;
    fn b_sciana_zawiera(a: H, idx: c_int, x: f64, y: f64, z: f64) -> c_int;
    fn b_ujednolic(a: H, n: c_int, idx: *const c_int, fid: c_int) -> H;
    fn b_lancuch(a: H, n: c_int, idx: *const c_int, out: *mut c_int, cap: c_int) -> c_int;
    fn b_nowe_tagi(a: H, fid: c_int) -> H;
    fn b_kontrola(a: H, w: *mut f64) -> c_int;
    fn b_ile(a: H, rodzaj: c_int) -> c_int;
    fn b_krawedzie(a: H, out: *mut f64) -> c_int;
    fn b_sciany(a: H, out: *mut f64) -> c_int;
    fn b_krawedzie_sciany(a: H, idx: c_int, out: *mut c_int, cap: c_int) -> c_int;
    fn b_tagi(a: H, rodzaj: c_int, idx: c_int, out: *mut c_int, cap: c_int) -> c_int;
    fn b_siatka(a: H, lin: f64, kat: f64) -> H;
    fn b_siatka_rozmiary(s: H, nv: *mut u32, nt: *mut u32, nep: *mut u32, nes: *mut u32);
    fn b_siatka_dane(s: H, v: *mut f32, nr: *mut f32, t: *mut u32, ep: *mut f32, es: *mut u32);
    fn b_siatka_indeksy(s: H, tf: *mut u32, ei: *mut u32);
    fn b_siatka_zwolnij(s: H);
    fn b_step_zapisz(a: H, sciezka: *const c_char) -> c_int;
    fn b_step_czytaj(sciezka: *const c_char, fid: c_int) -> H;
    fn b_stl_zapisz(a: H, sciezka: *const c_char, lin: f64, kat: f64) -> c_int;
    fn b_brep_z_tekstu(buf: *const c_char, n: usize, fid: c_int) -> H;
    fn b_stl_czytaj(sciezka: *const c_char, fid: c_int) -> H;
}

pub type P3 = [f64; 3];
pub type Wynik<T> = Result<T, String>;

fn blad() -> String {
    unsafe { CStr::from_ptr(b_blad()).to_string_lossy().into_owned() }
}
fn cstr(s: &str) -> Wynik<CString> {
    CString::new(s).map_err(|_| "ścieżka zawiera znak zerowy".to_string())
}
/// Lista liczb z C++ (`f(bufor, pojemnosc)` zwraca liczbe WSZYSTKICH elementow, < 0 = blad): gdy nie miesci sie
/// w buforze, drugie wywolanie z buforem na wszystkie - nic nie ginie po cichu.
fn lista(f: impl Fn(*mut c_int, c_int) -> c_int) -> Option<Vec<i32>> {
    let mut out = vec![0 as c_int; 256];
    let mut n = f(out.as_mut_ptr(), out.len() as c_int);
    if n > out.len() as c_int { out = vec![0; n as usize]; n = f(out.as_mut_ptr(), out.len() as c_int); }
    if n < 0 { return None; }
    out.truncate((n as usize).min(out.len()));
    Some(out)
}

fn h_lub_blad(h: H) -> Wynik<Ksztalt> {
    if h.is_null() {
        Err(blad())
    } else {
        Ok(Ksztalt(h))
    }
}

/// Wersja OCCT (np. "7.6.3").
pub fn wersja_occt() -> String {
    unsafe { CStr::from_ptr(b_wersja()).to_string_lossy().into_owned() }
}

/// Limit czasu (sekundy) dla kolejnych operacji w tym watku; 0 = bez limitu.
/// Operacje logiczne sprawdzaja limit w trakcie pracy i sie przerywaja.
pub fn ustaw_limit(sekundy: f64) {
    unsafe { b_limit(sekundy) }
}
pub fn limit_przekroczony() -> bool {
    unsafe { b_przekroczono() != 0 }
}

/// Element konturu (wspolrzedne 3D globalne).
#[derive(Clone, Debug)]
pub enum Element {
    Linia(P3, P3),
    /// luk przez 3 punkty: poczatek, punkt posredni, koniec
    Luk(P3, P3, P3),
    Okrag { srodek: P3, normalna: P3, r: f64 },
}

#[derive(Clone, Debug)]
pub struct Kontur {
    pub elementy: Vec<Element>,
    pub zamkniety: bool,
}

fn rozloz(k: &[&Kontur]) -> (Vec<c_int>, Vec<c_int>, Vec<c_int>, Vec<f64>) {
    let (mut nel, mut zam, mut kinds, mut data) = (vec![], vec![], vec![], vec![]);
    for ko in k {
        nel.push(ko.elementy.len() as c_int);
        zam.push(ko.zamkniety as c_int);
        for e in &ko.elementy {
            match e {
                Element::Linia(a, b) => {
                    kinds.push(0);
                    data.extend_from_slice(a);
                    data.extend_from_slice(b);
                }
                Element::Luk(a, b, c) => {
                    kinds.push(1);
                    data.extend_from_slice(a);
                    data.extend_from_slice(b);
                    data.extend_from_slice(c);
                }
                Element::Okrag { srodek, normalna, r } => {
                    kinds.push(2);
                    data.extend_from_slice(srodek);
                    data.extend_from_slice(normalna);
                    data.push(*r);
                }
            }
        }
    }
    (nel, zam, kinds, data)
}

/// Ksztalt OCCT z tagami historii. Zwalniany automatycznie.
pub struct Ksztalt(H);
unsafe impl Send for Ksztalt {}

impl Drop for Ksztalt {
    fn drop(&mut self) {
        unsafe { b_zwolnij(self.0) }
    }
}
impl Clone for Ksztalt {
    fn clone(&self) -> Self {
        Ksztalt(unsafe { b_kopia(self.0) })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Kontrola {
    pub poprawny: bool,
    pub liczba_bryl: usize,
    pub powloki_zamkniete: bool,
    pub objetosc: f64,
    pub pole: f64,
    pub srodek_masy: P3,
    pub obwiednia_min: P3,
    pub obwiednia_max: P3,
    pub liczba_scian: usize,
    pub liczba_krawedzi: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Copy)]
pub enum TypKrawedzi {
    Linia,
    Okrag,
    Luk,
    Inna,
}
#[derive(Clone, Debug)]
pub struct InfoKrawedzi {
    pub typ: TypKrawedzi,
    pub min: P3,
    pub max: P3,
    /// linia: srodek odcinka; okrag/luk: srodek okregu; inna: punkt w polowie
    pub srodek: P3,
    /// linia: kierunek jednostkowy; okrag/luk: os okregu
    pub kierunek: P3,
    pub promien: f64,
    pub dlugosc: f64,
    pub tagi: Vec<i32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypSciany {
    Plaszczyzna,
    Walec,
    Stozek,
    Kula,
    Torus,
    Inna,
}
#[derive(Clone, Debug)]
pub struct InfoSciany {
    pub typ: TypSciany,
    pub min: P3,
    pub max: P3,
    pub srodek: P3,
    /// plaszczyzna: normalna zewnetrzna; walec/stozek: os
    pub normalna: P3,
    pub promien: f64,
    pub pole: f64,
    pub tagi: Vec<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct Siatka {
    pub wierzcholki: Vec<f32>,
    pub normalne: Vec<f32>,
    pub trojkaty: Vec<u32>,
    /// polilinie krawedzi: punkty (x,y,z) plasko, `poczatki_krawedzi` = indeksy punktow (n+1 wpisow)
    pub punkty_krawedzi: Vec<f32>,
    pub poczatki_krawedzi: Vec<u32>,
    /// numer sciany (1.., jak w `sciany()`) kazdego trojkata
    pub sciany_trojkatow: Vec<u32>,
    /// numer krawedzi (1.., jak w `krawedzie()`) kazdej polilinii
    pub numery_krawedzi: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logika {
    Suma = 0,
    Roznica = 1,
    Wspolna = 2,
}

impl Ksztalt {
    // ----- tworzenie z konturow -----
    /// Otwarta lub zamknieta lamana/luk jako jeden "wire" (sciezka).
    pub fn sciezka(k: &Kontur, fid: i32) -> Wynik<Ksztalt> {
        let (nel, _z, kinds, data) = rozloz(&[k]);
        h_lub_blad(unsafe { b_wire(nel[0], kinds.as_ptr(), data.as_ptr(), k.zamkniety as c_int, fid) })
    }
    /// Sciany plaskie z zamknietych konturow (zagniezdzone kontury = otwory).
    pub fn profil(kontury: &[Kontur], fid: i32) -> Wynik<Ksztalt> {
        if kontury.is_empty() {
            return Err("szkic nie zawiera żadnego konturu".into());
        }
        let refs: Vec<&Kontur> = kontury.iter().collect();
        let (nel, zam, kinds, data) = rozloz(&refs);
        h_lub_blad(unsafe { b_profil(nel.len() as c_int, nel.as_ptr(), zam.as_ptr(), kinds.as_ptr(), data.as_ptr(), fid) })
    }
    /// Sciana o numerze `nr` (od 1, jak w `sciany()`) jako osobny ksztalt.
    pub fn sciana(&self, nr: usize, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_sciana(self.0, nr as c_int, fid) })
    }
    /// Bryla miedzy sciana `nr` a jej odsunieciem o `d` wzdluz normalnej (d>0 na zewnatrz, d<0 do srodka bryly).
    pub fn pogrub_sciane(&self, nr: usize, d: f64, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_pogrub_sciane(self.0, nr as c_int, d, fid) })
    }
    pub fn wyciagnij(&self, v: P3, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_wyciagnij(self.0, v[0], v[1], v[2], fid) })
    }
    pub fn wyciagnij_pochylo(&self, v: P3, kat_stopnie: f64, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_wyciagnij_pochylo(self.0, v[0], v[1], v[2], kat_stopnie, fid) })
    }
    pub fn obroc_profil(&self, punkt: P3, os: P3, kat_stopnie: f64, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_obroc_profil(self.0, punkt[0], punkt[1], punkt[2], os[0], os[1], os[2], kat_stopnie, fid) })
    }
    pub fn przeciagnij(&self, sciezka: &Ksztalt, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_rura(self.0, sciezka.0, fid) })
    }
    pub fn przejscie(profile: &[&Ksztalt], gladkie: bool, fid: i32) -> Wynik<Ksztalt> {
        let hs: Vec<H> = profile.iter().map(|p| p.0).collect();
        h_lub_blad(unsafe { b_przejscie(hs.len() as c_int, hs.as_ptr(), gladkie as c_int, fid) })
    }
    /// Operacja logiczna z wieloma narzedziami naraz.
    pub fn logika(&self, op: Logika, narzedzia: &[&Ksztalt], scal: bool, fid: i32) -> Wynik<Ksztalt> {
        let hs: Vec<H> = narzedzia.iter().map(|p| p.0).collect();
        h_lub_blad(unsafe { b_boole(op as c_int, self.0, hs.len() as c_int, hs.as_ptr(), fid, scal as c_int) })
    }
    /// `krawedzie` = numery 1.. z `krawedzie()` TEGO samego kształtu (uzywane tylko chwilowo).
    pub fn zaokraglij(&self, krawedzie: &[i32], r: f64, fazowanie: bool, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_zaokraglij(self.0, krawedzie.len() as c_int, krawedzie.as_ptr(), r, fazowanie as c_int, fid) })
    }
    pub fn skorupa(&self, sciany_otwarte: &[i32], grubosc: f64, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_skorupa(self.0, sciany_otwarte.len() as c_int, sciany_otwarte.as_ptr(), grubosc, fid) })
    }
    /// Przeksztalcenie macierza 3x4 (wierszami: obrot + przesuniecie); zawsze kopia.
    pub fn przeksztalc(&self, m: &[f64; 12], fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_transf(self.0, m.as_ptr(), fid) })
    }
    pub fn lustro(&self, punkt: P3, normalna: P3, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_lustro(self.0, punkt[0], punkt[1], punkt[2], normalna[0], normalna[1], normalna[2], fid) })
    }
    pub fn szyk(&self, macierze: &[[f64; 12]], fid: i32) -> Wynik<Ksztalt> {
        let plask: Vec<f64> = macierze.iter().flatten().copied().collect();
        h_lub_blad(unsafe { b_szyk(self.0, macierze.len() as c_int, plask.as_ptr(), fid) })
    }
    /// Zbiera bryly kilku ksztaltow w jeden zespol (compound) bez operacji logicznych.
    pub fn zloz(czesci: &[&Ksztalt], fid: i32) -> Wynik<Ksztalt> {
        let hs: Vec<H> = czesci.iter().map(|p| p.0).collect();
        h_lub_blad(unsafe { b_zloz(hs.len() as c_int, hs.as_ptr(), fid) })
    }

    /// Usuniecie krawedzi miedzy scianami lezacymi na jednej powierzchni (puste `krawedzie` = cala bryla).
    pub fn ujednolic(&self, krawedzie: &[i32], fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_ujednolic(self.0, krawedzie.len() as c_int, krawedzie.as_ptr(), fid) })
    }

    /// Konce krawedzi (numer 1..): poczatek i koniec.
    pub fn konce_krawedzi(&self, krawedz: usize) -> Option<(P3, P3)> { self.konce_i_srodek(krawedz).map(|x| (x.0, x.1)) }
    /// Poczatek, koniec i punkt w polowie krawedzi (na krzywej).
    pub fn konce_i_srodek(&self, krawedz: usize) -> Option<(P3, P3, P3)> {
        let mut o = [0f64; 9];
        (unsafe { b_konce_krawedzi(self.0, krawedz as c_int, o.as_mut_ptr()) } != 0).then(|| ([o[0], o[1], o[2]], [o[3], o[4], o[5]], [o[6], o[7], o[8]]))
    }
    /// Punkt wewnatrz bryly.
    pub fn w_bryle(&self, p: P3) -> bool { unsafe { b_w_bryle(self.0, p[0], p[1], p[2]) != 0 } }

    /// Czy punkt lezy na scianie `sciana` (1..).
    pub fn sciana_zawiera(&self, sciana: usize, p: P3) -> bool { unsafe { b_sciana_zawiera(self.0, sciana as c_int, p[0], p[1], p[2]) != 0 } }

    /// Profil z zamknietego drutu, ktory sam sie przecina: wszystkie zamkniete obszary razem.
    pub fn wypelnij(&self, fid: i32) -> Wynik<Ksztalt> { h_lub_blad(unsafe { b_wypelnij(self.0, fid) }) }

    /// Krawedzie (numery 1..), na ktore OCCT rozciagnie zaokraglenie/faze wskazanych (lancuchy krawedzi stycznych).
    pub fn lancuch(&self, krawedzie: &[i32]) -> Wynik<Vec<i32>> {
        let n = lista(|out, cap| unsafe { b_lancuch(self.0, krawedzie.len() as c_int, krawedzie.as_ptr(), out, cap) });
        n.ok_or_else(blad)
    }

    /// Odcisniecie linii (drutow) na scianach bryly: sciany, na ktorych leza, dziela sie na kawalki.
    pub fn odcisnij(&self, linie: &[&Ksztalt], fid: i32) -> Wynik<Ksztalt> {
        let hs: Vec<H> = linie.iter().map(|p| p.0).collect();
        h_lub_blad(unsafe { b_odcisnij(self.0, hs.len() as c_int, hs.as_ptr(), fid) })
    }

    /// Kopia z tagami historii zastapionymi jednym znacznikiem cechy `fid`.
    pub fn z_tagiem(&self, fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_nowe_tagi(self.0, fid) })
    }

    // ----- kontrola i informacje -----
    pub fn kontrola(&self) -> Wynik<Kontrola> {
        let mut w = [0f64; 16];
        if unsafe { b_kontrola(self.0, w.as_mut_ptr()) } == 0 {
            return Err(blad());
        }
        Ok(Kontrola {
            poprawny: w[0] != 0.0,
            liczba_bryl: w[1] as usize,
            powloki_zamkniete: w[2] != 0.0,
            objetosc: w[3],
            pole: w[4],
            srodek_masy: [w[5], w[6], w[7]],
            obwiednia_min: [w[8], w[9], w[10]],
            obwiednia_max: [w[11], w[12], w[13]],
            liczba_scian: w[14] as usize,
            liczba_krawedzi: w[15] as usize,
        })
    }
    pub fn liczba_krawedzi(&self) -> usize {
        unsafe { b_ile(self.0, 0) as usize }
    }
    pub fn liczba_scian(&self) -> usize {
        unsafe { b_ile(self.0, 1) as usize }
    }
    fn tagi(&self, rodzaj: c_int, idx: usize) -> Vec<i32> {
        lista(|out, cap| unsafe { b_tagi(self.0, rodzaj, idx as c_int, out, cap) }).unwrap_or_default()
    }
    /// Krawedzie (numer = indeks+1).
    pub fn krawedzie(&self) -> Wynik<Vec<InfoKrawedzi>> {
        let n = self.liczba_krawedzi();
        let mut buf = vec![0f64; 16 * n];
        if n > 0 && unsafe { b_krawedzie(self.0, buf.as_mut_ptr()) } == 0 {
            return Err(blad());
        }
        Ok((0..n)
            .map(|i| {
                let o = &buf[16 * i..16 * i + 16];
                InfoKrawedzi {
                    typ: match o[0] as i32 {
                        0 => TypKrawedzi::Linia,
                        1 => TypKrawedzi::Okrag,
                        2 => TypKrawedzi::Luk,
                        _ => TypKrawedzi::Inna,
                    },
                    min: [o[1], o[2], o[3]],
                    max: [o[4], o[5], o[6]],
                    srodek: [o[7], o[8], o[9]],
                    kierunek: [o[10], o[11], o[12]],
                    promien: o[13],
                    dlugosc: o[14],
                    tagi: self.tagi(0, i + 1),
                }
            })
            .collect())
    }
    pub fn sciany(&self) -> Wynik<Vec<InfoSciany>> {
        let n = self.liczba_scian();
        let mut buf = vec![0f64; 16 * n];
        if n > 0 && unsafe { b_sciany(self.0, buf.as_mut_ptr()) } == 0 {
            return Err(blad());
        }
        Ok((0..n)
            .map(|i| {
                let o = &buf[16 * i..16 * i + 16];
                InfoSciany {
                    typ: match o[0] as i32 {
                        0 => TypSciany::Plaszczyzna,
                        1 => TypSciany::Walec,
                        2 => TypSciany::Stozek,
                        3 => TypSciany::Kula,
                        4 => TypSciany::Torus,
                        _ => TypSciany::Inna,
                    },
                    min: [o[1], o[2], o[3]],
                    max: [o[4], o[5], o[6]],
                    srodek: [o[7], o[8], o[9]],
                    normalna: [o[10], o[11], o[12]],
                    promien: o[13],
                    pole: o[14],
                    tagi: self.tagi(1, i + 1),
                }
            })
            .collect())
    }
    /// Numery krawedzi (1..) nalezacych do sciany o numerze `sciana` (1..).
    pub fn krawedzie_sciany(&self, sciana: usize) -> Vec<i32> {
        lista(|out, cap| unsafe { b_krawedzie_sciany(self.0, sciana as c_int, out, cap) }).unwrap_or_default()
    }

    // ----- siatka i pliki -----
    pub fn siatka(&self, dokladnosc: f64, kat_rad: f64) -> Wynik<Siatka> {
        let s = unsafe { b_siatka(self.0, dokladnosc, kat_rad) };
        if s.is_null() {
            return Err(blad());
        }
        let (mut nv, mut nt, mut nep, mut nes) = (0u32, 0u32, 0u32, 0u32);
        unsafe { b_siatka_rozmiary(s, &mut nv, &mut nt, &mut nep, &mut nes) };
        let mut r = Siatka {
            wierzcholki: vec![0.0; 3 * nv as usize],
            normalne: vec![0.0; 3 * nv as usize],
            trojkaty: vec![0; 3 * nt as usize],
            punkty_krawedzi: vec![0.0; 3 * nep as usize],
            poczatki_krawedzi: vec![0; nes as usize],
            sciany_trojkatow: vec![0; nt as usize],
            numery_krawedzi: vec![0; (nes as usize).saturating_sub(1)],
        };
        unsafe {
            b_siatka_dane(s, r.wierzcholki.as_mut_ptr(), r.normalne.as_mut_ptr(), r.trojkaty.as_mut_ptr(), r.punkty_krawedzi.as_mut_ptr(), r.poczatki_krawedzi.as_mut_ptr());
            b_siatka_indeksy(s, r.sciany_trojkatow.as_mut_ptr(), r.numery_krawedzi.as_mut_ptr());
            b_siatka_zwolnij(s);
        }
        Ok(r)
    }
    pub fn zapisz_step(&self, sciezka: &str) -> Wynik<()> {
        let c = cstr(sciezka)?;
        if unsafe { b_step_zapisz(self.0, c.as_ptr()) } == 0 {
            Err(blad())
        } else {
            Ok(())
        }
    }
    pub fn zapisz_stl(&self, sciezka: &str, dokladnosc: f64, kat_rad: f64) -> Wynik<()> {
        let c = cstr(sciezka)?;
        if unsafe { b_stl_zapisz(self.0, c.as_ptr(), dokladnosc, kat_rad) } == 0 {
            Err(blad())
        } else {
            Ok(())
        }
    }
    pub fn wczytaj_step(sciezka: &str, fid: i32) -> Wynik<Ksztalt> {
        let c = cstr(sciezka)?;
        h_lub_blad(unsafe { b_step_czytaj(c.as_ptr(), fid) })
    }
    /// Bryła z zapisu .brep OCCT (tekst).
    pub fn z_brep(tekst: &[u8], fid: i32) -> Wynik<Ksztalt> {
        h_lub_blad(unsafe { b_brep_z_tekstu(tekst.as_ptr() as *const c_char, tekst.len(), fid) })
    }
    /// Bryła z zamkniętej siatki STL (każdy trójkąt staje się ścianą).
    pub fn wczytaj_stl(sciezka: &str, fid: i32) -> Wynik<Ksztalt> {
        let c = cstr(sciezka)?;
        h_lub_blad(unsafe { b_stl_czytaj(c.as_ptr(), fid) })
    }
}

/// Macierze 3x4 pomocnicze.
pub mod mac {
    pub fn przesuniecie(d: [f64; 3]) -> [f64; 12] {
        [1., 0., 0., d[0], 0., 1., 0., d[1], 0., 0., 1., d[2]]
    }
    /// obrot o kat (stopnie) wokol osi przez punkt p o kierunku k (wzor Rodriguesa)
    pub fn obrot(p: [f64; 3], k: [f64; 3], kat_stopnie: f64) -> [f64; 12] {
        let l = (k[0] * k[0] + k[1] * k[1] + k[2] * k[2]).sqrt();
        let (x, y, z) = (k[0] / l, k[1] / l, k[2] / l);
        let a = kat_stopnie.to_radians();
        let (c, s) = (a.cos(), a.sin());
        let t = 1.0 - c;
        let r = [
            [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
            [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
            [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
        ];
        // x' = R (x - p) + p
        let mut m = [0f64; 12];
        for i in 0..3 {
            for j in 0..3 {
                m[4 * i + j] = r[i][j];
            }
            m[4 * i + 3] = p[i] - (r[i][0] * p[0] + r[i][1] * p[1] + r[i][2] * p[2]);
        }
        m
    }
    /// zlozenie: najpierw `a`, potem `b`
    pub fn zloz(a: &[f64; 12], b: &[f64; 12]) -> [f64; 12] {
        let mut m = [0f64; 12];
        for i in 0..3 {
            for j in 0..3 {
                m[4 * i + j] = (0..3).map(|k| b[4 * i + k] * a[4 * k + j]).sum();
            }
            m[4 * i + 3] = (0..3).map(|k| b[4 * i + k] * a[4 * k + 3]).sum::<f64>() + b[4 * i + 3];
        }
        m
    }
}
