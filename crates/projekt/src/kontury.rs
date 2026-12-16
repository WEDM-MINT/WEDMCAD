//! Zamkniete obszary na wstawionym rysunku (prosba uzytkownika 01.12: "podczytywane rysunki maja byc automatycznie
//! zamieniane w powierzchnie gotowe do wyciagniecia"). Dziala na rastrze (obraz albo strona PDF), wiec tak samo dla
//! skanow, zdjec i PDF:
//! 1. jasne piksele laczone w obszary (sasiedztwo 4); obszar dotykajacy brzegu = tlo, maly = wnetrze litery (pomijany);
//! 2. ciemne piksele (linie, napisy) przydzielane najblizszemu obszarowi (BFS ze wszystkich naraz) - granica dwoch
//!    obszarow wypada w osi linii, a napis w srodku obszaru nie robi w nim dziury;
//! 3. obrys kazdego obszaru (i jego otwory) z krawedzi pikseli, uproszczony (Douglas-Peucker), okregi rozpoznane.
//! Wspolrzedne w pikselach rastra (x w prawo, y w dol); okno przelicza je na mm modelu.

use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub struct Kontur {
    /// wierzcholki zamknietego wielokata (bez powtorzenia pierwszego)
    pub punkty: Vec<[f64; 2]>,
    /// rozpoznany okrag: (srodek, promien)
    pub okrag: Option<([f64; 2], f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Obszar {
    pub obrys: Kontur,
    pub otwory: Vec<Kontur>,
    /// pole [px^2] (obrys minus otwory)
    pub pole: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Obszary {
    pub szer: u32,
    pub wys: u32,
    /// od najmniejszego: pierwszy trafiony = najbardziej wewnetrzny
    pub lista: Vec<Obszar>,
    /// sylwetki postaci (wszystko poza tlem, przerwy w kresce domkniete): zewnetrzna krawedz linii, bez otworow
    pub sylwetki: Vec<Kontur>,
}

/// Prog jasnosci: ciemniejsze piksele to linie.
pub(crate) const PROG: u8 = 160;

pub fn pole(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>() / 2.0
}

pub fn w_wielokacie(p: &[[f64; 2]], q: [f64; 2]) -> bool {
    let n = p.len();
    let mut w = false;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + n - 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0] { w = !w; }
    }
    w
}

impl Obszary {
    /// Obszar pod punktem rastra (najbardziej wewnetrzny).
    pub fn pod(&self, q: [f64; 2]) -> Option<usize> {
        self.lista.iter().position(|o| w_wielokacie(&o.obrys.punkty, q) && !o.otwory.iter().any(|h| w_wielokacie(&h.punkty, q)))
    }
    /// Sylwetka pod punktem rastra.
    pub fn sylwetka_pod(&self, q: [f64; 2]) -> Option<usize> {
        self.sylwetki.iter().position(|k| w_wielokacie(&k.punkty, q))
    }
}

/// Wykrywa obszary na obrazie (jasnosc 0..255, wiersz po wierszu).
pub fn wykryj(jasn: &[u8], szer: u32, wys: u32) -> Obszary {
    let (w, h) = (szer as usize, wys as usize);
    if w < 3 || h < 3 || jasn.len() < w * h { return Obszary { szer, wys, ..Default::default() }; }
    let et = etykiety(jasn, w, h);
    // 3. obrys kazdego obszaru: izolinia rozmytej maski (`izolinie.rs`)
    let zasieg = 2;
    let mut bbox: HashMap<u32, [usize; 4]> = HashMap::new();
    let mut rep: HashMap<u32, [f64; 2]> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let e = et[y * w + x];
            if e < 2 { continue; }
            let b = bbox.entry(e).or_insert([x, y, x, y]);
            b[0] = b[0].min(x); b[1] = b[1].min(y); b[2] = b[2].max(x); b[3] = b[3].max(y);
            if jasn[y * w + x] >= PROG { rep.entry(e).or_insert([x as f64 + 0.5, y as f64 + 0.5]); }
        }
    }
    let mut lista: Vec<Obszar> = vec![];
    for (&e, b) in &bbox {
        let (x0, y0) = (b[0].saturating_sub(zasieg + 1), b[1].saturating_sub(zasieg + 1));
        let (bw, bh) = ((b[2] + zasieg + 2).min(w) - x0, (b[3] + zasieg + 2).min(h) - y0);
        // maska obszaru (granica juz w osi kresek, napisy i linie wymiarowe w srodku wchloniete) rozmyta 3x3 dwa razy:
        // izolinia 0,5 = gladka granica z dokladnoscia do ulamka piksela, bez schodkow
        let mut f: Vec<f32> = (0..bw * bh).map(|i| if et[(y0 + i / bw) * w + x0 + i % bw] == e { 1.0 } else { 0.0 }).collect();
        for _ in 0..2 { f = rozmyj(&f, bw, bh); }
        let mut petle: Vec<Vec<[f64; 2]>> = crate::izolinie::izolinie(&f, bw, bh, 0.5).into_iter()
            .map(|p| p.into_iter().map(|q| [q[0] + x0 as f64, q[1] + y0 as f64]).collect::<Vec<_>>()).filter(|p| p.len() >= 4).collect();
        petle.sort_by(|a, b| pole(b).abs().total_cmp(&pole(a).abs()));
        let Some(zew) = petle.first().cloned() else { continue };
        let znak = pole(&zew).signum();
        // ramka arkusza obejmuje caly rysunek - to tlo, nie powierzchnia
        let (mn, mx) = obwiednia(&zew);
        if mx[0] - mn[0] > 0.9 * w as f64 && mx[1] - mn[1] > 0.9 * h as f64 { continue; }
        // otwor = petla, w ktorej lezy inny obszar (napis w srodku pola nie robi dziury)
        let otwory: Vec<Kontur> = petle[1..].iter()
            .filter(|p| pole(p).signum() != znak && rep.iter().any(|(&o, q)| o != e && w_wielokacie(p, *q)))
            .map(|p| kontur(p)).collect();
        let obrys = kontur(&zew);
        let pole_o = pole(&obrys.punkty).abs() - otwory.iter().map(|o| pole(&o.punkty).abs()).sum::<f64>();
        lista.push(Obszar { obrys, otwory, pole: pole_o });
    }
    lista.sort_by(|a, b| a.pole.total_cmp(&b.pole));
    Obszary { szer, wys, lista, sylwetki: sylwetki(jasn, w, h) }
}

/// Kroki 1-2 `wykryj`: etykieta obszaru dla kazdego piksela (1 = tlo, 2.. = obszar); osobno, zeby test mogl
/// sprawdzic obrys na tej samej masce co program (#19).
fn etykiety(jasn: &[u8], w: usize, h: usize) -> Vec<u32> {
    let min_px = ((w * h) as f64 * 5e-5).max(64.0) as usize;
    // 1. obszary jasnych pikseli
    let mut et = vec![0u32; w * h]; // 0 = nieprzydzielony, 1 = tlo, 2.. = obszar
    let mut komp = vec![0u32; w * h];
    let mut nast = 2u32;
    let mut kolejka = VecDeque::new();
    let mut piksele = vec![];
    for s in 0..w * h {
        if jasn[s] < PROG || komp[s] != 0 { continue; }
        piksele.clear();
        let mut brzeg = false;
        komp[s] = u32::MAX;
        kolejka.push_back(s);
        while let Some(i) = kolejka.pop_front() {
            piksele.push(i);
            let (x, y) = (i % w, i / w);
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 { brzeg = true; }
            for j in sasiedzi(i, w, h) { if jasn[j] >= PROG && komp[j] == 0 { komp[j] = u32::MAX; kolejka.push_back(j); } }
        }
        let e = if brzeg { 1 } else if piksele.len() >= min_px { nast += 1; nast - 1 } else { 0 };
        for &i in &piksele { et[i] = e; }
    }
    // 2. ciemne i male - do najblizszego obszaru
    for i in 0..w * h { if et[i] != 0 { kolejka.push_back(i); } }
    // sasiedztwo 8 (odleglosc "szachowa"): narozniki prostokatow zostaja proste, nie sciete
    while let Some(i) = kolejka.pop_front() {
        for j in sasiedzi8(i, w, h) { if et[j] == 0 { et[j] = et[i]; kolejka.push_back(j); } }
    }
    et
}

/// Typowa (mediana) grubosc ciemnych kresek [px]: dlugosci ciemnych odcinkow w wierszach i kolumnach (do 40 px).
pub fn grubosc_kreski(jasn: &[u8], w: usize, h: usize) -> f64 {
    let mut d = vec![];
    for (n, m, krok_a, krok_b) in [(h, w, w, 1), (w, h, 1, w)] {
        for a in 0..n {
            let mut bieg = 0;
            for b in 0..m {
                if jasn[a * krok_a + b * krok_b] < PROG { bieg += 1; } else { if bieg > 0 && bieg <= 40 { d.push(bieg); } bieg = 0; }
            }
        }
    }
    if d.is_empty() { return 2.0; }
    d.sort_unstable();
    d[d.len() / 2] as f64
}

/// Jasnosc obrazu do wykrywania (przezroczyste = biale); maly obraz powiekszony z wygladzeniem do ok. 2048 px
/// (gladsze krawedzie). Zwraca (jasnosc, szerokosc, wysokosc) - wspolrzedne konturow sa w tych pikselach.
pub fn jasnosc(img: &image::RgbaImage) -> (Vec<u8>, u32, u32) {
    let m = img.width().max(img.height()).max(1);
    let duzy;
    let img = if m < 2048 {
        let k = 2048.0 / m as f64;
        duzy = image::imageops::resize(img, (img.width() as f64 * k).round() as u32, (img.height() as f64 * k).round() as u32, image::imageops::FilterType::CatmullRom);
        &duzy
    } else { img };
    let j = img.pixels().map(|p| if p[3] < 128 { 255 } else { ((p[0] as u32 * 30 + p[1] as u32 * 59 + p[2] as u32 * 11) / 100) as u8 }).collect();
    (j, img.width(), img.height())
}

/// Srednia w oknie 2r+1 (wiersze, potem kolumny; brzeg: z dostepnych pikseli).
fn rozmyj_r(g: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = vec![0f32; w * h];
    for y in 0..h {
        let (mut s, mut n) = (0f32, 0f32);
        for x in 0..w + r {
            if x < w { s += g[y * w + x]; n += 1.0; }
            if x >= 2 * r + 1 { s -= g[y * w + x - 2 * r - 1]; n -= 1.0; }
            if x >= r { a[y * w + x - r] = s / n; }
        }
    }
    let mut b = vec![0f32; w * h];
    for x in 0..w {
        let (mut s, mut n) = (0f32, 0f32);
        for y in 0..h + r {
            if y < h { s += a[y * w + x]; n += 1.0; }
            if y >= 2 * r + 1 { s -= a[(y - 2 * r - 1) * w + x]; n -= 1.0; }
            if y >= r { b[(y - r) * w + x] = s / n; }
        }
    }
    b
}

/// Srednia 3x3 (brzeg: z dostepnych sasiadow).
fn rozmyj(g: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut f = vec![0f32; w * h];
    for y in 0..h { for x in 0..w {
        let (mut s, mut n) = (0.0, 0.0);
        for dy in -1i64..=1 { for dx in -1i64..=1 {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h { s += g[ny as usize * w + nx as usize]; n += 1.0; }
        } }
        f[y * w + x] = s / n;
    } }
    f
}

/// Maksimum w oknie 2r+1 wzdluz wierszy i kolumn (dylatacja kwadratem), maska 0/1.
pub(crate) fn dylatacja(m: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    let mut a = vec![0u8; w * h];
    for y in 0..h {
        let mut ile = 0usize;
        for x in 0..w + r {
            if x < w { ile += m[y * w + x] as usize; }
            if x >= 2 * r + 1 { ile -= m[y * w + x - 2 * r - 1] as usize; }
            if x >= r { a[y * w + x - r] = (ile > 0) as u8; }
        }
    }
    let mut b = vec![0u8; w * h];
    for x in 0..w {
        let mut ile = 0usize;
        for y in 0..h + r {
            if y < h { ile += a[y * w + x] as usize; }
            if y >= 2 * r + 1 { ile -= a[(y - 2 * r - 1) * w + x] as usize; }
            if y >= r { b[(y - r) * w + x] = (ile > 0) as u8; }
        }
    }
    b
}

/// Sylwetki: linie pogrubione o r (domyka przerwy w kresce), tlo = jasne polaczone z brzegiem, potem tlo poszerzone
/// z powrotem o r (zamkniecie morfologiczne). Kazda spojna reszta = sylwetka (tylko obrys zewnetrzny).
fn sylwetki(jasn: &[u8], w: usize, h: usize) -> Vec<Kontur> {
    let r = (w.min(h) / 250).max(2);
    let ciemne: Vec<u8> = jasn[..w * h].iter().map(|&v| (v < PROG) as u8).collect();
    let grube = dylatacja(&ciemne, w, h, r);
    let mut tlo = vec![0u8; w * h];
    let mut kolejka = VecDeque::new();
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        if (x == 0 || y == 0 || x == w - 1 || y == h - 1) && grube[i] == 0 { tlo[i] = 1; kolejka.push_back(i); }
    }
    while let Some(i) = kolejka.pop_front() {
        for j in sasiedzi(i, w, h) { if grube[j] == 0 && tlo[j] == 0 { tlo[j] = 1; kolejka.push_back(j); } }
    }
    let tlo = dylatacja(&tlo, w, h, r);
    // izolinia wygladzonej maski postaci (rozmycie 3x3 dwa razy) - gladki obrys bez schodkow po domykaniu
    // rozmycie o promieniu domykania zaokragla schodki kwadratowego pogrubienia
    let mut f: Vec<f32> = tlo.iter().map(|&t| if t == 0 { 255.0 } else { 0.0 }).collect();
    for _ in 0..2 { f = rozmyj_r(&f, w, h, r.div_ceil(2)); }
    let min = (w * h) as f64 * 0.002;
    let petle = crate::izolinie::izolinie(&f, w, h, 127.5);
    let Some(zn) = petle.iter().max_by(|a, b| pole(a).abs().total_cmp(&pole(b).abs())).map(|p| pole(p).signum()) else { return vec![] };
    petle.iter().filter(|p| pole(p).signum() == zn && pole(p).abs() >= min).map(|p| kontur_eps(p, 0.8)).collect()
}

fn sasiedzi(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten()
}

pub(crate) fn sasiedzi8(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    let mut v = [None; 8];
    let mut k = 0;
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 { continue; }
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h { v[k] = Some(ny as usize * w + nx as usize); }
            k += 1;
        }
    }
    v.into_iter().flatten()
}

fn obwiednia(p: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    p.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(a, b), q| ([a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])]))
}

/// Petla pikseli -> kontur: okrag, gdy punkty leza na okregu; inaczej wielokat uproszczony.
fn kontur(p: &[[f64; 2]]) -> Kontur { kontur_eps(p, 0.6) }

/// Jak `kontur`, z tolerancja upraszczania `eps` [px] (sylwetki: wieksza - schodki po domykaniu przerw znikaja).
pub(crate) fn kontur_eps(p: &[[f64; 2]], eps: f64) -> Kontur {
    let a = pole(p).abs();
    let c = srodek(p);
    let r = (a / std::f64::consts::PI).sqrt();
    let odch = p.iter().map(|q| (((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2)).sqrt() - r).abs()).fold(0.0, f64::max);
    let okrag = (r >= 4.0 && p.len() >= 8 && odch <= (0.06 * r).max(1.2)).then_some((c, r));
    // Start petli w punkcie najdalszym od srodka (#19, 2026-12-11): Douglas-Peucker zawsze zostawia punkt startowy,
    // wiec start kilka px od naroznika dawal dodatkowe wierzcholki (prostokat z 6 punktami). Najdalszy punkt lezy na
    // otoczce wypuklej, czyli w prawdziwym narozniku - wynik nie zalezy od tego, gdzie `izolinie` zaczely petle.
    let s = (0..p.len()).max_by(|&i, &j| { let d = |q: [f64; 2]| (q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2); d(p[i]).total_cmp(&d(p[j])) }).unwrap_or(0);
    let p = &[&p[s..], &p[..s]].concat();
    Kontur { punkty: bez_wspolliniowych(narozniki(bez_wspolliniowych(wyprostuj(p, &indeksy(p, eps)), eps / 2.0)), eps / 2.0), okrag }
}

/// Srodek ciezkosci wielokata.
fn srodek(p: &[[f64; 2]]) -> [f64; 2] {
    let n = p.len();
    let (mut sx, mut sy, mut a) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (u, v) = (p[i], p[(i + 1) % n]);
        let c = u[0] * v[1] - v[0] * u[1];
        a += c;
        sx += (u[0] + v[0]) * c;
        sy += (u[1] + v[1]) * c;
    }
    if a.abs() < 1e-12 { return p[0]; }
    [sx / (3.0 * a), sy / (3.0 * a)]
}

/// Douglas-Peucker dla petli zamknietej (punkty).
pub fn uprosc(p: &[[f64; 2]], eps: f64) -> Vec<[f64; 2]> { indeksy(p, eps).into_iter().map(|i| p[i]).collect() }

/// Douglas-Peucker dla petli zamknietej: indeksy zostawionych wierzcholkow (rosnaco).
fn indeksy(p: &[[f64; 2]], eps: f64) -> Vec<usize> {
    if p.len() < 4 { return (0..p.len()).collect(); }
    let d2 = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let n = p.len();
    let dal = (1..n).max_by(|&i, &j| d2(p[0], p[i]).total_cmp(&d2(p[0], p[j]))).unwrap_or(1);
    let mut wynik = vec![0];
    dp(p, 0, dal, eps, &mut wynik);
    dp(p, dal, n, eps, &mut wynik);
    wynik.pop(); // n = 0
    wynik
}

/// Dodaje indeksy (a, b] (b == p.len() oznacza punkt 0).
fn dp(p: &[[f64; 2]], a: usize, b: usize, eps: f64, wynik: &mut Vec<usize>) {
    let n = p.len();
    let (pa, pb) = (p[a], p[b % n]);
    let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let l = (dx * dx + dy * dy).sqrt().max(1e-12);
    let (mut im, mut dm) = (0, 0.0);
    for i in a + 1..b {
        let q = p[i];
        let d = ((q[0] - pa[0]) * dy - (q[1] - pa[1]) * dx).abs() / l;
        if d > dm { dm = d; im = i; }
    }
    if dm > eps {
        dp(p, a, im, eps, wynik);
        dp(p, im, b, eps, wynik);
    } else {
        wynik.push(b);
    }
}

/// Usuwa wierzcholki lezace (z dokladnoscia `tol` px) na prostej przez sasiadow.
fn bez_wspolliniowych(mut w: Vec<[f64; 2]>, tol: f64) -> Vec<[f64; 2]> {
    let mut k = 0;
    while w.len() > 3 && k < w.len() {
        let m = w.len();
        let (a, b, c) = (w[(k + m - 1) % m], w[k], w[(k + 1) % m]);
        let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        let d = if l < 1e-9 { 0.0 } else { ((b[0] - a[0]) * dy - (b[1] - a[1]) * dx).abs() / l };
        let w_srodku = (b[0] - a[0]) * dx + (b[1] - a[1]) * dy >= 0.0 && (c[0] - b[0]) * dx + (c[1] - b[1]) * dy >= 0.0;
        if d <= tol && w_srodku { w.remove(k); } else { k += 1; }
    }
    w
}

/// Krotki odcinek (< 8 px, sciecie po rozmyciu maski albo od linii wymiarowej) miedzy dwiema dlugimi krawedziami (sciecie od linii wymiarowej dochodzacej do naroznika)
/// zastapiony ich przecieciem.
fn narozniki(w: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let dl = |a: [f64; 2], b: [f64; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let m = w.len();
    if m < 5 { return w; }
    let dlugie: Vec<bool> = (0..m).map(|i| dl(w[i], w[(i + 1) % m]) > 12.0).collect(); // krawedz i: w[i] -> w[i+1]
    if dlugie.iter().all(|&d| !d) { return w; }
    let start = (0..m).find(|&i| dlugie[i]).unwrap();
    let mut wynik: Vec<[f64; 2]> = vec![];
    let mut i = start;
    loop {
        // krawedz i dluga; ciag krotkich krawedzi po niej, potem nastepna dluga j
        let mut j = (i + 1) % m;
        let mut suma = 0.0;
        while !dlugie[j] && suma < 10.0 { suma += dl(w[j], w[(j + 1) % m]); j = (j + 1) % m; }
        let (a, b, c, d) = (w[i], w[(i + 1) % m], w[j], w[(j + 1) % m]);
        let mut rog = None;
        if dlugie[j] && j != (i + 1) % m && suma < 10.0 {
            let (r, q) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
            let x = r[0] * q[1] - r[1] * q[0];
            if x.abs() > 0.05 * dl(a, b) * dl(c, d) {
                let t = ((c[0] - a[0]) * q[1] - (c[1] - a[1]) * q[0]) / x;
                let p = [a[0] + t * r[0], a[1] + t * r[1]];
                if dl(p, b) < 8.0 && dl(p, c) < 8.0 { rog = Some(p); }
            }
        }
        match rog {
            Some(p) => { wynik.push(p); }
            None => { let mut k = (i + 1) % m; loop { wynik.push(w[k]); if k == j { break; } k = (k + 1) % m; } }
        }
        if !dlugie[j] { // ciag za dlugi: dalej od j
            let n = (j..j + m).map(|k| k % m).find(|&k| dlugie[k]).unwrap();
            let mut k = (j + 1) % m;
            while k != (n + 1) % m { wynik.push(w[k]); k = (k + 1) % m; }
            j = n;
        }
        i = j;
        if i == start { break; }
    }
    // wierzcholek startowy mogl trafic dwa razy
    wynik.dedup_by(|a, b| dl(*a, *b) < 1e-9);
    if wynik.len() > 1 && dl(wynik[0], *wynik.last().unwrap()) < 1e-9 { wynik.pop(); }
    if wynik.len() >= 3 { wynik } else { w }
}

/// Krawedzie prawie poziome/pionowe po uproszczeniu: wspolrzedna, na ktorej lezy najwiecej ich pikseli
/// (schodek 1 px przy linii o parzystej grubosci nie przekrzywia krawedzi).
fn wyprostuj(p: &[[f64; 2]], idx: &[usize]) -> Vec<[f64; 2]> {
    let n = p.len();
    let m = idx.len();
    let mut w: Vec<[f64; 2]> = idx.iter().map(|&i| p[i]).collect();
    for k in 0..m {
        let (a, b) = (idx[k], if k + 1 < m { idx[k + 1] } else { idx[0] + n });
        let (pa, pb) = (p[a % n], p[b % n]);
        let (dx, dy) = ((pb[0] - pa[0]).abs(), (pb[1] - pa[1]).abs());
        for os in 0..2 {
            // os 0: krawedz pionowa (stale x), os 1: pozioma (stale y)
            let (wzdl, wpop) = if os == 0 { (dy, dx) } else { (dx, dy) };
            if wzdl < 4.0 || wpop > 2.0 || wpop > 0.035 * wzdl { continue; }
            let mut glosy: Vec<(f64, f64)> = vec![];
            for i in a..b {
                let (u, v) = (p[i % n], p[(i + 1) % n]);
                if (u[os] - v[os]).abs() < 0.15 {
                    let l = (v[1 - os] - u[1 - os]).abs();
                    let x = ((u[os] + v[os]) / 2.0 * 10.0).round() / 10.0;
                    match glosy.iter_mut().find(|g| g.0 == x) { Some(g) => g.1 += l, None => glosy.push((x, l)) }
                }
            }
            if let Some(g) = glosy.iter().max_by(|x, y| x.1.total_cmp(&y.1)) {
                w[k][os] = g.0;
                w[(k + 1) % m][os] = g.0;
            }
        }
    }
    w
}

#[cfg(test)]
mod testy {
    use super::*;

    /// Bialy obraz z czarnym prostokatem (ramka 3 px) i czarnym okregiem w srodku.
    fn rysunek() -> (Vec<u8>, u32, u32) {
        let (w, h) = (400u32, 300u32);
        let mut j = vec![255u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f64, y as f64);
                let ramka = (50.0..=350.0).contains(&fx) && (50.0..=250.0).contains(&fy) && !((53.0..=347.0).contains(&fx) && (53.0..=247.0).contains(&fy));
                let r = ((fx - 200.0).powi(2) + (fy - 150.0).powi(2)).sqrt();
                if ramka || (38.5..=41.5).contains(&r) { j[(y * w + x) as usize] = 0; }
            }
        }
        (j, w, h)
    }

    #[test]
    fn prostokat_z_otworem() {
        let (j, w, h) = rysunek();
        let o = wykryj(&j, w, h);
        assert_eq!(o.lista.len(), 2, "{:?}", o.lista.iter().map(|x| x.pole).collect::<Vec<_>>());
        // najmniejszy = wnetrze okregu, w osi linii (r ~ 40)
        let (c, r) = o.lista[0].obrys.okrag.expect("okrag");
        assert!((c[0] - 200.5).abs() < 1.0 && (c[1] - 150.5).abs() < 1.0 && (r - 40.0).abs() < 1.0, "{c:?} {r}");
        // plyta: obrys w osi ramki (piksele 50..53 i 347..350 -> 52 i 349), jeden otwor
        let p = &o.lista[1];
        assert_eq!(p.otwory.len(), 1);
        let (mn, mx) = obwiednia(&p.obrys.punkty);
        assert!((mn[0] - 52.0).abs() <= 1.05 && (mx[0] - 349.0).abs() <= 1.05 && (mn[1] - 52.0).abs() <= 1.05 && (mx[1] - 249.0).abs() <= 1.05, "{mn:?} {mx:?}");
        assert_eq!(p.obrys.punkty.len(), 4, "{:?}", p.obrys.punkty);
        assert_eq!(o.pod([100.0, 100.0]), Some(1));
        assert_eq!(o.pod([200.0, 150.0]), Some(0));
        assert_eq!(o.pod([10.0, 10.0]), None);
    }

    /// #19: obrys plyty nie zalezy od punktu, w ktorym zaczyna sie petla izolinii (wczesniej 7 z 992 startow
    /// kilka px od naroznika dawalo 6-7 wierzcholkow zamiast 4, a start wybierala losowa kolejnosc HashMap).
    #[test]
    fn obrys_niezalezny_od_startu_petli() {
        let (j, w, h) = rysunek();
        let (w, h) = (w as usize, h as usize);
        let et = etykiety(&j, w, h);
        let mut f: Vec<f32> = et.iter().map(|&v| if v == 2 { 1.0 } else { 0.0 }).collect();
        for _ in 0..2 { f = rozmyj(&f, w, h); }
        let mut petle = crate::izolinie::izolinie(&f, w, h, 0.5);
        petle.sort_by(|a, b| pole(b).abs().total_cmp(&pole(a).abs()));
        let p = &petle[0];
        let wzor = kontur(p);
        assert_eq!(wzor.punkty.len(), 4, "{:?}", wzor.punkty);
        let mut wzor_pkt = wzor.punkty.clone();
        wzor_pkt.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        for s in 0..p.len() {
            let mut k = kontur(&[&p[s..], &p[..s]].concat()).punkty;
            k.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            assert_eq!(k, wzor_pkt, "start {s} w {:?}", p[s]);
        }
    }
}

/// Reczne sprawdzenie na pliku: `KONTURY_PLIK=rys.png cargo test -p projekt kontury_z_pliku -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn kontury_z_pliku() {
    let p = std::env::var("KONTURY_PLIK").expect("KONTURY_PLIK");
    let (j, w, h) = jasnosc(&image::open(&p).expect("obraz").to_rgba8());
    let img = image::GrayImage::from_raw(w, h, j).expect("jasnosc");
    let t = std::time::Instant::now();
    let o = wykryj(img.as_raw(), img.width(), img.height());
    if let Ok(wyj) = std::env::var("KONTURY_WYJ") {
        // podglad: obrysy obszarow w kolorach na wyblaklym rysunku
        let mut c = image::RgbImage::from_fn(img.width(), img.height(), |x, y| { let v = 255 - (255 - img.get_pixel(x, y)[0]) / 3; image::Rgb([v, v, v]) });
        for (i, a) in o.lista.iter().enumerate() {
            let kol = [[230u8, 30, 30], [30, 160, 30], [30, 60, 230], [200, 120, 0], [160, 0, 160], [0, 150, 160]][i % 6];
            for k in std::iter::once(&a.obrys).chain(a.otwory.iter()) {
                let n = k.punkty.len();
                for j in 0..n {
                    let (p, q) = (k.punkty[j], k.punkty[(j + 1) % n]);
                    let kroki = ((q[0] - p[0]).abs().max((q[1] - p[1]).abs()) as usize).max(1);
                    for t in 0..=kroki {
                        let f = t as f64 / kroki as f64;
                        let (x, y) = ((p[0] + (q[0] - p[0]) * f) as u32, (p[1] + (q[1] - p[1]) * f) as u32);
                        if x < c.width() && y < c.height() { c.put_pixel(x, y, image::Rgb(kol)); }
                    }
                }
            }
        }
        for k in &o.sylwetki {
            let n = k.punkty.len();
            for j in 0..n {
                let (p, q) = (k.punkty[j], k.punkty[(j + 1) % n]);
                let kroki = ((q[0] - p[0]).abs().max((q[1] - p[1]).abs()) as usize).max(1);
                for t in 0..=kroki {
                    let f = t as f64 / kroki as f64;
                    let (x, y) = ((p[0] + (q[0] - p[0]) * f) as u32, (p[1] + (q[1] - p[1]) * f) as u32);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1)] { if x + dx < c.width() && y + dy < c.height() { c.put_pixel(x + dx, y + dy, image::Rgb([0, 0, 0])); } }
                }
            }
        }
        println!("sylwetek: {}", o.sylwetki.len());
        c.save(&wyj).expect("zapis");
    }
    println!("{} x {} px, {} obszarów, {:?}", img.width(), img.height(), o.lista.len(), t.elapsed());
    for (i, a) in o.lista.iter().enumerate() {
        let (mn, mx) = obwiednia(&a.obrys.punkty);
        if i > 30 { continue; }
        if std::env::var("KONTURY_PUNKTY").is_ok() && a.obrys.punkty.len() <= 14 { println!("   {:?}", a.obrys.punkty.iter().map(|p| [(p[0] * 10.0).round() / 10.0, (p[1] * 10.0).round() / 10.0]).collect::<Vec<_>>()); }
        println!("{i}: pole {:.0} px, obwiednia {:.0},{:.0}..{:.0},{:.0}, wierzch. {}, okrag {:?}, otwory {}", a.pole, mn[0], mn[1], mx[0], mx[1], a.obrys.punkty.len(), a.obrys.okrag.map(|(c, r)| (c[0].round(), c[1].round(), (r * 10.0).round() / 10.0)), a.otwory.len());
    }
}

