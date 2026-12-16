//! Obrazy i strony PDF wstawione do widoku jako podklad (prosba uzytkownika 29.11 i 01.12, wzor: "Reference Image"
//! w Tinkercadzie). To nie geometria, wiec osobny plik obok modelu `MODEL.obrazy.json` (decyzja 29.11: podklad poza
//! `.bryla`), a kopie plikow w folderze `MODEL.obrazy/` (model nie traci obrazu, gdy oryginal zniknie z Pobranych).
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Ulozenie obrazu: plasko na plycie (XY), pionowo z przodu (XZ) albo z boku (YZ).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Ulozenie {
    #[default]
    Plasko,
    Przod,
    Bok,
}

impl Ulozenie {
    pub const WSZYSTKIE: [Ulozenie; 3] = [Ulozenie::Plasko, Ulozenie::Przod, Ulozenie::Bok];
    pub fn nazwa(self) -> &'static str {
        match self { Ulozenie::Plasko => "płasko na płycie", Ulozenie::Przod => "pionowo z przodu", Ulozenie::Bok => "pionowo z boku" }
    }
    /// Osie obrazu (w prawo, w gore) bez obrotu.
    fn osie(self) -> ([f64; 3], [f64; 3]) {
        match self {
            Ulozenie::Plasko => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            Ulozenie::Przod => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            Ulozenie::Bok => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Obraz {
    /// nazwa pliku w folderze `MODEL.obrazy/`
    pub plik: String,
    /// PDF: strona (od 1) i liczba stron
    #[serde(default = "jeden")]
    pub strona: u32,
    #[serde(default = "jeden")]
    pub stron: u32,
    /// PDF: rozmiar strony [mm] (do skali 1:N)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strona_mm: Option<[f64; 2]>,
    pub srodek: [f64; 3],
    /// rozmiar w modelu [mm]
    pub szer: f64,
    pub wys: f64,
    /// obrot wokol osi prostopadlej do obrazu [stopnie]
    #[serde(default)]
    pub obrot: f64,
    #[serde(default)]
    pub ulozenie: Ulozenie,
    /// nieprzezroczystosc 0..1
    pub krycie: f32,
    /// rysowany na wierzchu brył (widac go przez bryly)
    #[serde(default)]
    pub na_wierzchu: bool,
    #[serde(default = "prawda")]
    pub proporcje: bool,
}

fn jeden() -> u32 { 1 }
fn prawda() -> bool { true }

impl Obraz {
    pub fn pdf(&self) -> bool { self.plik.to_lowercase().ends_with(".pdf") }

    /// Naroznik obrazu w swiecie: lewy dolny, prawy dolny, prawy gorny, lewy gorny.
    pub fn rogi(&self) -> [[f64; 3]; 4] {
        let (u0, v0) = self.ulozenie.osie();
        let n = [u0[1] * v0[2] - u0[2] * v0[1], u0[2] * v0[0] - u0[0] * v0[2], u0[0] * v0[1] - u0[1] * v0[0]];
        let (s, c) = self.obrot.to_radians().sin_cos();
        // obrot wokol normalnej: u' = u cos + (n x u) sin; n x u = v, n x v = -u
        let u = [0, 1, 2].map(|i| u0[i] * c + v0[i] * s);
        let v = [0, 1, 2].map(|i| v0[i] * c - u0[i] * s);
        let _ = n;
        let (a, b) = (self.szer / 2.0, self.wys / 2.0);
        let p = |x: f64, y: f64| [0, 1, 2].map(|i| self.srodek[i] + u[i] * x + v[i] * y);
        [p(-a, -b), p(a, -b), p(a, b), p(-a, b)]
    }

    /// Punkt przeciecia promienia z obrazem: odleglosc wzdluz promienia (None = obok obrazu).
    pub fn traf(&self, o: [f64; 3], d: [f64; 3]) -> Option<f64> {
        let r = self.rogi();
        let u = [0, 1, 2].map(|i| r[1][i] - r[0][i]);
        let v = [0, 1, 2].map(|i| r[3][i] - r[0][i]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let dn = dot(d, n);
        if dn.abs() < 1e-12 { return None; }
        let t = dot([0, 1, 2].map(|i| r[0][i] - o[i]), n) / dn;
        let p = [0, 1, 2].map(|i| o[i] + d[i] * t - r[0][i]);
        let (x, y) = (dot(p, u) / dot(u, u), dot(p, v) / dot(v, v));
        ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some(t)
    }

    /// Normalna obrazu (do przesuwania w jego plaszczyznie).
    pub fn normalna(&self) -> [f64; 3] {
        match self.ulozenie { Ulozenie::Plasko => [0.0, 0.0, 1.0], Ulozenie::Przod => [0.0, -1.0, 0.0], Ulozenie::Bok => [1.0, 0.0, 0.0] }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Obrazy {
    pub obrazy: Vec<Obraz>,
}

pub fn sciezka(model: &Path) -> PathBuf {
    model.with_file_name(format!("{}.obrazy.json", nazwa(model)))
}

/// Folder z kopiami wstawionych plikow.
pub fn folder(model: &Path) -> PathBuf {
    model.with_file_name(format!("{}.obrazy", nazwa(model)))
}

fn nazwa(model: &Path) -> String { model.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }

/// Rozszerzenia, ktore da sie wstawic.
pub const ROZSZERZENIA: [&str; 7] = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "pdf"];

pub fn obslugiwany(p: &Path) -> bool {
    p.extension().map(|e| ROZSZERZENIA.contains(&e.to_string_lossy().to_lowercase().as_str())).unwrap_or(false)
}

impl Obrazy {
    pub fn wczytaj(model: &Path) -> Obrazy {
        Self::odczytaj(model).unwrap_or_default()
    }
    /// Jak `wczytaj`, ale uszkodzony plik to blad z przyczyna, nie cicha pusta lista (#22).
    pub fn odczytaj(model: &Path) -> Result<Obrazy, String> { crate::json_obok::odczytaj(&sciezka(model), "obrazów") }

    pub fn zapisz(&self, model: &Path) -> Result<(), String> {
        let p = sciezka(model);
        if self.obrazy.is_empty() && !p.exists() { return Ok(()); }
        crate::json_obok::zapisz(&p, "obrazów", self)
    }

    /// Kopiuje plik do folderu modelu i dodaje obraz na srodku plyty. `px` - rozmiar obrazu w pikselach (dla PDF None).
    pub fn wstaw(&mut self, model: &Path, zrodlo: &Path) -> Result<usize, String> {
        if !obslugiwany(zrodlo) { return Err(format!("{}: obsługiwane są obrazy (PNG, JPG, WebP, BMP, GIF) i PDF", zrodlo.display())); }
        let f = folder(model);
        std::fs::create_dir_all(&f).map_err(|e| format!("folder obrazów: {e}"))?;
        let mut nazwa_pl = zrodlo.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or("obraz".into());
        let cel = f.join(&nazwa_pl);
        if cel != zrodlo && cel.exists() && std::fs::read(&cel).ok() != std::fs::read(zrodlo).ok() {
            // inny plik o tej samej nazwie: dopisz numer
            let (st, ext) = (Path::new(&nazwa_pl).file_stem().unwrap_or_default().to_string_lossy().to_string(), Path::new(&nazwa_pl).extension().unwrap_or_default().to_string_lossy().to_string());
            let mut i = 2;
            while f.join(format!("{st}_{i}.{ext}")).exists() { i += 1; }
            nazwa_pl = format!("{st}_{i}.{ext}");
        }
        let cel = f.join(&nazwa_pl);
        if cel != zrodlo { std::fs::copy(zrodlo, &cel).map_err(|e| format!("kopia pliku: {e}"))?; }
        let mut o = Obraz { plik: nazwa_pl, strona: 1, stron: 1, strona_mm: None, srodek: [0.0; 3], szer: 100.0, wys: 100.0, obrot: 0.0, ulozenie: Ulozenie::Plasko, krycie: 0.7, na_wierzchu: false, proporcje: true };
        if o.pdf() {
            let (mm, stron) = info_pdf(&cel, 1)?;
            o.stron = stron;
            o.strona_mm = Some(mm);
            // skala 1:1 - rysunek w prawdziwym rozmiarze kartki
            (o.szer, o.wys) = (mm[0], mm[1]);
        } else {
            let (w, h) = image::image_dimensions(&cel).map_err(|e| format!("{}: nie da się odczytać obrazu: {e}", cel.display()))?;
            o.wys = o.szer * h as f64 / w.max(1) as f64;
        }
        self.obrazy.push(o);
        Ok(self.obrazy.len() - 1)
    }
}

/// Rozmiar strony PDF [mm] i liczba stron (`pdfinfo` z poppler-utils).
pub fn info_pdf(pdf: &Path, strona: u32) -> Result<([f64; 2], u32), String> {
    let o = crate::system::poppler("pdfinfo").args(["-f", &strona.to_string(), "-l", &strona.to_string()]).arg(pdf).output().map_err(|e| crate::system::brak_poppler(&e))?;
    let t = String::from_utf8_lossy(&o.stdout);
    let stron = t.lines().find_map(|l| l.strip_prefix("Pages:")).and_then(|s| s.trim().parse().ok()).unwrap_or(1);
    // "Page    1 size: 595.276 x 841.89 pts (A4)" albo "Page size: ..."
    let rozm = t.lines().find(|l| l.starts_with("Page") && l.contains("size:")).and_then(|l| {
        let s = l.split("size:").nth(1)?;
        let mut it = s.split_whitespace();
        let w: f64 = it.next()?.parse().ok()?;
        it.next();
        let h: f64 = it.next()?.parse().ok()?;
        Some([w * 25.4 / 72.0, h * 25.4 / 72.0])
    });
    match rozm { Some(r) => Ok((r, stron)), None => Err(format!("{}: nie da się odczytać PDF", pdf.display())) }
}

/// Plik PNG ze strona PDF (`pdftoppm`), w pamieci podrecznej obok kopii PDF. Dluzszy bok do 4096 px.
pub fn strona_png(pdf: &Path, strona: u32) -> Result<PathBuf, String> {
    let cel = pdf.with_file_name(format!(".{}.str{strona}.png", pdf.file_name().unwrap_or_default().to_string_lossy()));
    let nowszy = |a: &Path, b: &Path| -> bool {
        match (std::fs::metadata(a).and_then(|m| m.modified()), std::fs::metadata(b).and_then(|m| m.modified())) { (Ok(x), Ok(y)) => x >= y, _ => false }
    };
    if cel.exists() && nowszy(&cel, pdf) { return Ok(cel); }
    let prefiks = cel.with_extension("");
    let o = crate::system::poppler("pdftoppm").args(["-png", "-singlefile", "-scale-to", "4096", "-f", &strona.to_string(), "-l", &strona.to_string()])
        .arg(pdf).arg(&prefiks).output().map_err(|e| crate::system::brak_poppler(&e))?;
    if !o.status.success() || !cel.exists() { return Err(format!("PDF strona {strona}: {}", String::from_utf8_lossy(&o.stderr).trim())); }
    Ok(cel)
}

// ---- dla agenta (prosba 01.12: "na podstawie wczytanych rysunkow lub PDF agent ma generowac modele 3D") ----

fn mm(x: f64) -> String { let t = format!("{x:.1}"); t.trim_end_matches('0').trim_end_matches('.').to_string() }
fn pkt(p: [f64; 3]) -> String { format!("({}, {}, {})", mm(p[0]), mm(p[1]), mm(p[2])) }

impl Obraz {
    /// Plik obrazu do odczytu w pikselach (PDF: wyrenderowana strona).
    pub fn plik_rastra(&self, model: &Path) -> Result<PathBuf, String> {
        let p = folder(model).join(&self.plik);
        if self.pdf() { strona_png(&p, self.strona) } else { Ok(p) }
    }

    /// Punkt obrazu (ulamki od lewego gornego rogu: fx w prawo, fy w dol) w ukladzie modelu [mm].
    pub fn punkt(&self, fx: f64, fy: f64) -> [f64; 3] {
        let r = self.rogi();
        [0, 1, 2].map(|i| r[3][i] + fx * (r[2][i] - r[3][i]) + fy * (r[0][i] - r[3][i]))
    }

    /// Opis dla agenta: co to za plik, gdzie lezy w modelu i jak przeliczac punkty rysunku na mm modelu.
    pub fn opis(&self, nr: usize) -> String {
        let mut t = format!("Rysunek {nr}: {}", self.plik);
        if self.pdf() { t.push_str(&format!(", strona {} z {}", self.strona, self.stron)); }
        t.push_str(&format!("\n  w modelu: {}, {} x {} mm, obrót {}°, środek {}", self.ulozenie.nazwa(), mm(self.szer), mm(self.wys), mm(self.obrot), pkt(self.srodek)));
        if let Some(k) = self.strona_mm {
            let n = self.szer / k[0];
            t.push_str(&format!("\n  kartka {} x {} mm; ustawiona skala 1:{} (1 mm na kartce = {} mm w modelu)", mm(k[0]), mm(k[1]), mm(n), mm(n)));
        }
        t.push_str(&format!("\n  rogi obrazu w modelu: lewy górny {}, prawy górny {}, lewy dolny {}, prawy dolny {}",
            pkt(self.punkt(0.0, 0.0)), pkt(self.punkt(1.0, 0.0)), pkt(self.punkt(0.0, 1.0)), pkt(self.punkt(1.0, 1.0))));
        t
    }
}

/// Obraz dla oczu agenta (PNG): caly albo wycinek `[x0, y0, x1, y1]` (ulamki 0..1 od lewego gornego rogu),
/// dluzszy bok do `max_px`. PDF z wycinkiem renderowany od nowa w wyzszej rozdzielczosci (ostre wymiary).
/// Zwraca PNG i rozmiar wycinka w mm modelu.
pub fn podglad(model: &Path, o: &Obraz, wycinek: Option<[f64; 4]>, max_px: u32) -> Result<(Vec<u8>, [f64; 2]), String> {
    let w = wycinek.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let w = [w[0].clamp(0.0, 1.0), w[1].clamp(0.0, 1.0), w[2].clamp(0.0, 1.0), w[3].clamp(0.0, 1.0)];
    let (x0, y0, x1, y1) = (w[0].min(w[2]), w[1].min(w[3]), w[0].max(w[2]), w[1].max(w[3]));
    if x1 - x0 < 1e-3 || y1 - y0 < 1e-3 { return Err("wycinek jest pusty (podaj x0 < x1, y0 < y1, ułamki 0..1)".into()); }
    let rozm_mm = [(x1 - x0) * o.szer, (y1 - y0) * o.wys];
    let img = match (o.pdf(), o.strona_mm) {
        (true, Some(k)) if wycinek.is_some() => {
            // wycinek strony PDF: dpi tak, by dluzszy bok wycinka mial max_px (do 1200 dpi)
            let (cw, ch) = ((x1 - x0) * k[0] / 25.4, (y1 - y0) * k[1] / 25.4);
            let dpi = (max_px as f64 / cw.max(ch)).min(1200.0).max(10.0);
            let px = |v: f64| (v * dpi).round() as i64;
            let tmp = std::env::temp_dir().join(format!("wedmcad_wycinek_{}", std::process::id()));
            let o2 = crate::system::poppler("pdftoppm").args(["-png", "-singlefile", "-r", &format!("{dpi:.2}"), "-f", &o.strona.to_string(), "-l", &o.strona.to_string(),
                "-x", &px(x0 * k[0] / 25.4).to_string(), "-y", &px(y0 * k[1] / 25.4).to_string(), "-W", &px(cw).max(1).to_string(), "-H", &px(ch).max(1).to_string()])
                .arg(folder(model).join(&o.plik)).arg(&tmp).output().map_err(|e| crate::system::brak_poppler(&e))?;
            let png = tmp.with_extension("png");
            if !o2.status.success() { return Err(format!("pdftoppm: {}", String::from_utf8_lossy(&o2.stderr).trim())); }
            let i = image::open(&png).map_err(|e| format!("wycinek PDF: {e}"));
            let _ = std::fs::remove_file(&png);
            i?
        }
        _ => {
            let i = image::open(o.plik_rastra(model)?).map_err(|e| format!("{}: {e}", o.plik))?;
            let (w, h) = (i.width() as f64, i.height() as f64);
            let (cx, cy) = ((x0 * w) as u32, (y0 * h) as u32);
            let (cw, ch) = ((((x1 - x0) * w) as u32).max(1), (((y1 - y0) * h) as u32).max(1));
            i.crop_imm(cx, cy, cw, ch)
        }
    };
    let img = if img.width().max(img.height()) > max_px { img.resize(max_px, max_px, image::imageops::FilterType::Triangle) } else { img };
    let mut b = std::io::Cursor::new(Vec::new());
    img.to_rgb8().write_to(&mut b, image::ImageFormat::Png).map_err(|e| format!("PNG: {e}"))?;
    Ok((b.into_inner(), rozm_mm))
}

/// Tekst strony PDF z zachowanym ukladem (wymiary, opisy, tabelka) - `pdftotext -layout`. None: obraz albo brak tekstu (skan).
pub fn tekst_pdf(model: &Path, o: &Obraz) -> Option<String> {
    if !o.pdf() { return None; }
    let s = o.strona.to_string();
    let w = crate::system::poppler("pdftotext").args(["-layout", "-f", &s, "-l", &s]).arg(folder(model).join(&o.plik)).arg("-").output().ok()?;
    let t = String::from_utf8_lossy(&w.stdout).lines().map(|l| l.trim_end()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    (!t.trim().is_empty()).then_some(t)
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn rogi_i_trafienie() {
        let mut o = Obraz { plik: "a.png".into(), strona: 1, stron: 1, strona_mm: None, srodek: [10.0, 0.0, 0.0], szer: 20.0, wys: 10.0, obrot: 0.0, ulozenie: Ulozenie::Plasko, krycie: 1.0, na_wierzchu: false, proporcje: true };
        let r = o.rogi();
        assert_eq!(r[0], [0.0, -5.0, 0.0]);
        assert_eq!(r[2], [20.0, 5.0, 0.0]);
        // promien z gory w srodek i obok
        assert!((o.traf([10.0, 0.0, 50.0], [0.0, 0.0, -1.0]).unwrap() - 50.0).abs() < 1e-9);
        assert!(o.traf([25.0, 0.0, 50.0], [0.0, 0.0, -1.0]).is_none());
        o.obrot = 90.0;
        let r = o.rogi();
        assert!((r[0][0] - 15.0).abs() < 1e-9 && (r[0][1] + 10.0).abs() < 1e-9, "{r:?}");
        o.ulozenie = Ulozenie::Przod;
        o.obrot = 0.0;
        assert_eq!(o.rogi()[3], [0.0, 0.0, 5.0]);
    }

    #[test]
    fn zapis_wstawienie() {
        let d = std::env::temp_dir().join(format!("obrazy_test_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let png = d.join("zrodlo.png");
        image::RgbaImage::new(40, 20).save(&png).unwrap();
        let m = d.join("m.bryla");
        let mut o = Obrazy::default();
        let i = o.wstaw(&m, &png).unwrap();
        assert_eq!(o.obrazy[i].wys, 50.0);
        assert!(folder(&m).join("zrodlo.png").exists());
        o.zapisz(&m).unwrap();
        assert_eq!(Obrazy::wczytaj(&m), o);
        // #22: uszkodzona lista obrazow nie znika po cichu przy nastepnym zapisie
        std::fs::write(sciezka(&m), "{\"obrazy\": [").unwrap();
        assert!(Obrazy::odczytaj(&m).unwrap_err().contains("uszkodzony"));
        Obrazy::wczytaj(&m).zapisz(&m).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("m.obrazy.uszkodzone.json")).unwrap(), "{\"obrazy\": [");
        let _ = std::fs::remove_dir_all(&d);
    }
}
