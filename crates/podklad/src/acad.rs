//! Odczyt DWG i DXF przez `acadrust` (tryb failsafe) i rozwiniecie do `Podklad`.
use crate::typy::*;
use acadrust::entities::EntityType;
use acadrust::entities::hatch::BoundaryEdge;
use acadrust::types::{Color, Vector3};
use acadrust::{CadDocument, DwgReadOptions, DwgReader, DxfReader, DxfReaderConfiguration};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const MAX_ELEMENTOW: usize = 8_000_000;
const MAX_GLEBOKOSC: usize = 24;

pub fn wczytaj_acad(sciezka: &Path) -> Result<Podklad, String> {
    let dwg = sciezka.extension().map(|e| e.eq_ignore_ascii_case("dwg")).unwrap_or(false);
    let s = sciezka.to_path_buf();
    let wynik = catch_unwind(AssertUnwindSafe(move || {
        if dwg {
            let mut r = DwgReader::from_file_with_options(&s, DwgReadOptions { failsafe: true, ..Default::default() }).map_err(|e| e.to_string())?;
            r.read_with_stats().map_err(|e| e.to_string())
        } else {
            DxfReader::from_file(&s)
                .map_err(|e| e.to_string())?
                .with_configuration(DxfReaderConfiguration { failsafe: true, ..Default::default() })
                .read_with_stats()
                .map_err(|e| e.to_string())
        }
    }));
    let out = match wynik {
        Err(_) => return Err("biblioteka odczytu zatrzymala sie na bledzie (panic) - plik pominiety".into()),
        Ok(Err(e)) => return Err(format!("nie mozna wczytac pliku: {e}")),
        Ok(Ok(o)) => o,
    };
    let bledy = out.stats.recovered_errors;
    let doc = out.document;
    let zrodlo = if dwg { Zrodlo::Dwg } else { Zrodlo::Dxf };
    let r = catch_unwind(AssertUnwindSafe(|| rozwin_dokument(&doc, zrodlo)));
    let mut p = match r {
        Ok(p) => p,
        Err(_) => return Err("blad przy rozwijaniu rysunku (panic) - plik pominiety".into()),
    };
    if p.elementy.is_empty() && (bledy > 0 || !out.stats.stream_completed) {
        return Err(format!("plik uszkodzony albo nierozpoznany (odzyskano {bledy} bledow, brak rysunku)"));
    }
    p.odzyskane_bledy = bledy;
    if bledy > 0 {
        p.ostrzezenia.insert(0, format!("odzyskano {bledy} bledow podczas odczytu; czesc obiektow mogla zostac pominieta"));
    }
    if !out.stats.stream_completed && dwg {
        p.ostrzezenia.push("odczyt DWG nie doszedl do konca pliku".into());
    }
    Ok(p)
}

struct Dz {
    warstwa: Option<usize>,
    kolor: Option<[u8; 3]>,
    gleb: usize,
}

struct Ctx<'a> {
    doc: &'a CadDocument,
    p: Podklad,
    ostrz: BTreeMap<String, usize>,
    pelny: bool,
}

fn rgb_koloru(c: &Color) -> Option<[u8; 3]> {
    match c {
        Color::Rgb { r, g, b } => Some([*r, *g, *b]),
        Color::Index(i) => {
            if *i == 7 { return Some([255, 255, 255]); }
            c.rgb().map(|(r, g, b)| [r, g, b])
        }
        _ => None,
    }
}

fn v3(v: &Vector3) -> P3 { [v.x, v.y, v.z] }

/// Uklad OCS -> WCS dla zadanej normalnej (algorytm arbitralnej osi).
fn ocs(n: &Vector3) -> Af {
    let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
    if !(len > 1e-12) || !len.is_finite() { return Af::ID; }
    let n = [n.x / len, n.y / len, n.z / len];
    if (n[0] - 0.0).abs() < 1e-12 && (n[1] - 0.0).abs() < 1e-12 && (n[2] - 1.0).abs() < 1e-12 { return Af::ID; }
    let ax = if n[0].abs() < 1.0 / 64.0 && n[1].abs() < 1.0 / 64.0 {
        kr([0., 1., 0.], n)
    } else {
        kr([0., 0., 1.], n)
    };
    let l = (ax[0] * ax[0] + ax[1] * ax[1] + ax[2] * ax[2]).sqrt();
    let ax = [ax[0] / l, ax[1] / l, ax[2] / l];
    let ay = kr(n, ax);
    Af([[ax[0], ay[0], n[0], 0.], [ax[1], ay[1], n[1], 0.], [ax[2], ay[2], n[2], 0.]])
}
fn kr(a: P3, b: P3) -> P3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

fn skonczony(p: &P3) -> bool { p.iter().all(|x| x.is_finite() && x.abs() < 1e13) }

/// Punkty luku od-do (rad, przeciwnie do wskazowek) w XY lokalnym.
fn pkt_luku(c: [f64; 2], r: f64, od: f64, mut do_: f64, ccw: bool) -> Vec<[f64; 2]> {
    let od = od;
    if ccw {
        while do_ <= od { do_ += TAU; }
    } else {
        while do_ >= od { do_ -= TAU; }
    }
    let sw = do_ - od;
    let n = ((sw.abs() / (PI / 36.0)).ceil() as usize).clamp(4, 200);
    (0..=n).map(|i| { let t = od + sw * i as f64 / n as f64; [c[0] + r * t.cos(), c[1] + r * t.sin()] }).collect()
}

/// Wierzcholki z wybrzuszeniem -> punkty (XY lokalne).
fn z_wybrzuszeniem(v: &[([f64; 2], f64)], zamk: bool) -> Vec<[f64; 2]> {
    let mut out = vec![];
    let n = v.len();
    if n == 0 { return out; }
    let ile = if zamk { n } else { n - 1 };
    for i in 0..ile {
        let (p0, b) = v[i];
        let p1 = v[(i + 1) % n].0;
        out.push(p0);
        if b.abs() > 1e-9 && b.is_finite() {
            let (dx, dy) = (p1[0] - p0[0], p1[1] - p0[1]);
            let d = dx.hypot(dy);
            if d > 1e-12 {
                let k = (d / 2.0) * (1.0 - b * b) / (2.0 * b);
                let r = (d / 2.0) * (1.0 + b * b) / (2.0 * b.abs());
                let c = [(p0[0] + p1[0]) / 2.0 + k * (-dy / d), (p0[1] + p1[1]) / 2.0 + k * (dx / d)];
                let a0 = (p0[1] - c[1]).atan2(p0[0] - c[0]);
                let a1 = (p1[1] - c[1]).atan2(p1[0] - c[0]);
                let mut pts = pkt_luku(c, r, a0, a1, b > 0.0);
                if pts.len() > 2 {
                    pts.pop();
                    pts.remove(0);
                    out.extend(pts);
                }
            }
        }
    }
    if !zamk { out.push(v[n - 1].0); }
    out
}

/// Krzywa B-sklejana (NURBS) -> punkty.
fn splajn(stopien: usize, wezly: &[f64], cp: &[P3], wagi: &[f64]) -> Option<Vec<P3>> {
    let n = cp.len();
    if n < 2 || stopien < 1 || wezly.len() != n + stopien + 1 || n <= stopien { return None; }
    let (t0, t1) = (wezly[stopien], wezly[n]);
    if !(t1 > t0) { return None; }
    let ile = (n * 10).clamp(24, 3000);
    let mut out = Vec::with_capacity(ile + 1);
    for i in 0..=ile {
        let t = if i == ile { t1 } else { t0 + (t1 - t0) * i as f64 / ile as f64 };
        // przedzial
        let mut k = stopien;
        while k + 1 < n && t >= wezly[k + 1] { k += 1; }
        // funkcje bazowe (algorytm A2.2)
        let mut nn = vec![0.0; stopien + 1];
        let mut l = vec![0.0; stopien + 1];
        let mut r = vec![0.0; stopien + 1];
        nn[0] = 1.0;
        for j in 1..=stopien {
            l[j] = t - wezly[k + 1 - j];
            r[j] = wezly[k + j] - t;
            let mut saved = 0.0;
            for rr in 0..j {
                let d = r[rr + 1] + l[j - rr];
                let temp = if d.abs() < 1e-300 { 0.0 } else { nn[rr] / d };
                nn[rr] = saved + r[rr + 1] * temp;
                saved = l[j - rr] * temp;
            }
            nn[j] = saved;
        }
        let mut c = [0.0; 3];
        let mut w = 0.0;
        for j in 0..=stopien {
            let idx = k - stopien + j;
            let wt = if wagi.len() == n { wagi[idx] } else { 1.0 };
            let b = nn[j] * wt;
            for a in 0..3 { c[a] += b * cp[idx][a]; }
            w += b;
        }
        if w.abs() < 1e-300 { continue; }
        out.push([c[0] / w, c[1] / w, c[2] / w]);
    }
    Some(out)
}

/// Usuwa kody formatujace MTEXT.
fn czysc_mtext(s: &str) -> String {
    let mut out = String::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' if i + 1 < c.len() => {
                let k = c[i + 1];
                match k {
                    'P' | 'p' => { out.push('\n'); i += 2; }
                    '~' => { out.push(' '); i += 2; }
                    '\\' | '{' | '}' => { out.push(k); i += 2; }
                    'U' if i + 6 < c.len() + 0 && c.get(i + 2) == Some(&'+') => {
                        let hex: String = c[i + 3..(i + 7).min(c.len())].iter().collect();
                        if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) { out.push(ch); }
                        i += 7;
                    }
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' | 'N' | 'n' => { i += 2; }
                    'f' | 'F' | 'H' | 'W' | 'C' | 'T' | 'Q' | 'A' | 'S' | 'c' | 'h' | 'w' | 'q' | 'a' | 's' | 't' => {
                        // do srednika
                        let mut j = i + 2;
                        let st = j;
                        while j < c.len() && c[j] != ';' { j += 1; }
                        if (k == 'S' || k == 's') && j < c.len() {
                            let tr: String = c[st..j].iter().collect();
                            out.push_str(&tr.replace('^', "/").replace('#', "/"));
                        }
                        i = j + 1;
                    }
                    _ => { i += 2; }
                }
            }
            '{' | '}' => i += 1,
            '%' if i + 2 < c.len() && c[i + 1] == '%' => {
                match c[i + 2].to_ascii_lowercase() {
                    'c' => out.push('\u{2300}'),
                    'd' => out.push('\u{b0}'),
                    'p' => out.push('\u{b1}'),
                    _ => {}
                }
                i += 3;
            }
            ch => { out.push(ch); i += 1; }
        }
    }
    out
}

impl<'a> Ctx<'a> {
    fn ostrzez(&mut self, typ: &str) { *self.ostrz.entry(typ.to_string()).or_default() += 1; }

    fn warstwa(&mut self, nazwa: &str, dz: &Dz) -> usize {
        if nazwa == "0" {
            if let Some(w) = dz.warstwa { return w; }
        }
        if let Some(i) = self.p.warstwy.iter().position(|w| w.nazwa == nazwa) { return i; }
        self.p.indeks_warstwy(nazwa, [200, 200, 200], true)
    }

    fn dodaj(&mut self, c: &acadrust::entities::EntityCommon, dz: &Dz, ksztalt: Ksztalt) {
        if self.p.elementy.len() >= MAX_ELEMENTOW {
            if !self.pelny { self.pelny = true; self.p.ostrzezenia.push(format!("przekroczono limit {MAX_ELEMENTOW} elementow - reszta pominieta")); }
            return;
        }
        let w = self.warstwa(&c.layer, dz);
        let kolor = match &c.color {
            Color::ByLayer | Color::None => None,
            Color::ByBlock => dz.kolor,
            k => rgb_koloru(k),
        };
        let kolor = match kolor {
            Some(k) if k != self.p.warstwy[w].kolor => Some(k),
            _ => None,
        };
        let ok = match &ksztalt {
            Ksztalt::Linia { a, b } => skonczony(a) && skonczony(b),
            Ksztalt::Okrag { srodek, promien } => skonczony(srodek) && promien.is_finite() && *promien > 0.0,
            Ksztalt::Luk { srodek, promien, od, do_ } => skonczony(srodek) && promien.is_finite() && *promien > 0.0 && od.is_finite() && do_.is_finite(),
            Ksztalt::Polilinia { punkty, .. } | Ksztalt::Krzywa { punkty } => punkty.len() >= 2 && punkty.iter().all(skonczony),
            Ksztalt::Tekst { pozycja, wysokosc, .. } => skonczony(pozycja) && wysokosc.is_finite(),
        };
        if ok { self.p.elementy.push(Element { warstwa: w, kolor, ksztalt }); }
    }

    fn poli(&mut self, c: &acadrust::entities::EntityCommon, dz: &Dz, af: &Af, loc: &[P3], zamk: bool) {
        let punkty: Vec<P3> = loc.iter().map(|p| af.pkt(*p)).collect();
        if punkty.len() == 2 && !zamk {
            self.dodaj(c, dz, Ksztalt::Linia { a: punkty[0], b: punkty[1] });
        } else {
            self.dodaj(c, dz, Ksztalt::Polilinia { punkty, zamknieta: zamk });
        }
    }

    fn luk(&mut self, c: &acadrust::entities::EntityCommon, dz: &Dz, af: &Af, srodek: P3, r: f64, od: f64, do_: f64, pelny: bool) {
        if let Some((s, rot)) = af.podobienstwo_xy() {
            let sr = af.pkt(srodek);
            if pelny {
                self.dodaj(c, dz, Ksztalt::Okrag { srodek: sr, promien: r * s });
            } else {
                self.dodaj(c, dz, Ksztalt::Luk { srodek: sr, promien: r * s, od: od + rot, do_: do_ + rot });
            }
        } else {
            let pts = if pelny { pkt_luku([srodek[0], srodek[1]], r, 0.0, TAU, true) } else { pkt_luku([srodek[0], srodek[1]], r, od, do_, true) };
            let punkty: Vec<P3> = pts.iter().map(|p| af.pkt([p[0], p[1], srodek[2]])).collect();
            self.dodaj(c, dz, Ksztalt::Krzywa { punkty });
        }
    }

    fn rozwin(&mut self, ents: Vec<&'a EntityType>, af: &Af, dz: &Dz) {
        for e in ents {
            if self.pelny { return; }
            self.encja(e, af, dz);
        }
    }

    fn encja(&mut self, e: &'a EntityType, af: &Af, dz: &Dz) {
        if e.common().invisible { return; }
        match e {
            EntityType::Line(l) => {
                let a = af.pkt(v3(&l.start));
                let b = af.pkt(v3(&l.end));
                self.dodaj(&l.common, dz, Ksztalt::Linia { a, b });
            }
            EntityType::Circle(c) => {
                let a = af.po(&ocs(&c.normal));
                self.luk(&c.common, dz, &a, v3(&c.center), c.radius, 0.0, TAU, true);
            }
            EntityType::Arc(c) => {
                let a = af.po(&ocs(&c.normal));
                self.luk(&c.common, dz, &a, v3(&c.center), c.radius, c.start_angle, c.end_angle, false);
            }
            EntityType::Ellipse(el) => {
                let major = v3(&el.major_axis);
                let n = { let n = v3(&el.normal); if n == [0., 0., 0.] { [0., 0., 1.] } else { n } };
                let minor0 = kr(n, major);
                let l = (minor0[0].powi(2) + minor0[1].powi(2) + minor0[2].powi(2)).sqrt();
                let ml = (major[0].powi(2) + major[1].powi(2) + major[2].powi(2)).sqrt();
                if l < 1e-15 || ml < 1e-15 { return; }
                let k = el.minor_axis_ratio * ml / l;
                let minor = [minor0[0] * k, minor0[1] * k, minor0[2] * k];
                let c = v3(&el.center);
                let (t0, mut t1) = (el.start_parameter, el.end_parameter);
                while t1 <= t0 { t1 += TAU; }
                if t1 - t0 > TAU { t1 = t0 + TAU; }
                let nn = (((t1 - t0) / (PI / 48.0)).ceil() as usize).clamp(8, 256);
                let pts: Vec<P3> = (0..=nn).map(|i| {
                    let t = t0 + (t1 - t0) * i as f64 / nn as f64;
                    af.pkt([c[0] + major[0] * t.cos() + minor[0] * t.sin(), c[1] + major[1] * t.cos() + minor[1] * t.sin(), c[2] + major[2] * t.cos() + minor[2] * t.sin()])
                }).collect();
                self.dodaj(&el.common, dz, Ksztalt::Krzywa { punkty: pts });
            }
            EntityType::LwPolyline(pl) => {
                let a = af.po(&ocs(&pl.normal));
                let v: Vec<([f64; 2], f64)> = pl.vertices.iter().map(|v| ([v.location.x, v.location.y], v.bulge)).collect();
                let pts = z_wybrzuszeniem(&v, pl.is_closed);
                let loc: Vec<P3> = pts.iter().map(|p| [p[0], p[1], pl.elevation]).collect();
                self.poli(&pl.common, dz, &a, &loc, pl.is_closed);
            }
            EntityType::Polyline2D(pl) => {
                let a = af.po(&ocs(&pl.normal));
                let v: Vec<([f64; 2], f64)> = pl.vertices.iter().map(|v| ([v.location.x, v.location.y], v.bulge)).collect();
                let zamk = pl.flags.is_closed();
                let pts = z_wybrzuszeniem(&v, zamk);
                let z = pl.vertices.first().map(|v| if v.location.z != 0.0 { v.location.z } else { pl.elevation }).unwrap_or(pl.elevation);
                let loc: Vec<P3> = pts.iter().map(|p| [p[0], p[1], z]).collect();
                self.poli(&pl.common, dz, &a, &loc, zamk);
            }
            EntityType::Polyline(pl) => {
                let loc: Vec<P3> = pl.vertices.iter().map(|v| v3(&v.location)).collect();
                self.poli(&pl.common, dz, af, &loc, pl.flags.is_closed());
            }
            EntityType::Polyline3D(pl) => {
                let loc: Vec<P3> = pl.vertices.iter().map(|v| v3(&v.position)).collect();
                self.poli(&pl.common, dz, af, &loc, pl.flags.closed);
            }
            EntityType::Spline(s) => {
                let cp: Vec<P3> = s.control_points.iter().map(v3).collect();
                let pts = if s.degree >= 1 {
                    splajn(s.degree as usize, &s.knots, &cp, &s.weights)
                } else { None };
                let pts = pts.or_else(|| {
                    if s.fit_points.len() >= 2 { Some(s.fit_points.iter().map(v3).collect()) }
                    else if cp.len() >= 2 { Some(cp.clone()) } else { None }
                });
                if let Some(p) = pts {
                    let punkty: Vec<P3> = p.iter().map(|q| af.pkt(*q)).collect();
                    self.dodaj(&s.common, dz, Ksztalt::Krzywa { punkty });
                }
            }
            EntityType::Text(t) => {
                let uzyj = t.alignment_point.filter(|_| !matches!(t.horizontal_alignment, acadrust::entities::text::TextHorizontalAlignment::Left) || !matches!(t.vertical_alignment, acadrust::entities::text::TextVerticalAlignment::Baseline));
                let pos = uzyj.unwrap_or(t.insertion_point);
                let wyr = match t.horizontal_alignment {
                    acadrust::entities::text::TextHorizontalAlignment::Center | acadrust::entities::text::TextHorizontalAlignment::Middle => 1,
                    acadrust::entities::text::TextHorizontalAlignment::Right => 2,
                    _ => 0,
                };
                self.tekst(&t.common, dz, af, v3(&pos), t.height, t.rotation, &t.value, wyr);
            }
            EntityType::MText(t) => {
                use acadrust::entities::mtext::AttachmentPoint as A;
                let wyr = match t.attachment_point { A::TopCenter | A::MiddleCenter | A::BottomCenter => 1, A::TopRight | A::MiddleRight | A::BottomRight => 2, _ => 0 };
                let rot = match t.dwg_x_direction { Some(d) if d.x != 0.0 || d.y != 0.0 => d.y.atan2(d.x), _ => t.rotation };
                let txt = czysc_mtext(&t.value);
                self.tekst(&t.common, dz, af, v3(&t.insertion_point), t.height, rot, &txt, wyr);
            }
            EntityType::AttributeEntity(t) => {
                if !t.flags.invisible {
                    let pos = if t.alignment_point.x != 0.0 || t.alignment_point.y != 0.0 { t.alignment_point } else { t.insertion_point };
                    self.tekst(&t.common, dz, af, v3(&pos), t.height, t.rotation, &t.value, 0);
                }
            }
            EntityType::Solid(s) => {
                let a = af.po(&ocs(&s.normal));
                let loc = [v3(&s.first_corner), v3(&s.second_corner), v3(&s.fourth_corner), v3(&s.third_corner)];
                self.poli(&s.common, dz, &a, &loc, true);
            }
            EntityType::Face3D(s) => {
                let loc = [v3(&s.first_corner), v3(&s.second_corner), v3(&s.third_corner), v3(&s.fourth_corner)];
                self.poli(&s.common, dz, af, &loc, true);
            }
            EntityType::Leader(l) => {
                let loc: Vec<P3> = l.vertices.iter().map(v3).collect();
                self.poli(&l.common, dz, af, &loc, false);
            }
            EntityType::Hatch(h) => {
                let a = af.po(&ocs(&h.normal));
                for path in &h.paths {
                    let mut pts: Vec<[f64; 2]> = vec![];
                    for edge in &path.edges {
                        match edge {
                            BoundaryEdge::Line(l) => { pts.push([l.start.x, l.start.y]); pts.push([l.end.x, l.end.y]); }
                            BoundaryEdge::CircularArc(c) => {
                                let mut p = pkt_luku([c.center.x, c.center.y], c.radius, c.start_angle, c.end_angle, c.counter_clockwise);
                                if (c.end_angle - c.start_angle).abs() < 1e-12 { p = pkt_luku([c.center.x, c.center.y], c.radius, 0.0, TAU, true); }
                                pts.extend(p);
                            }
                            BoundaryEdge::EllipticArc(el) => {
                                let (mx, my) = (el.major_axis_endpoint.x, el.major_axis_endpoint.y);
                                let (nx, ny) = (-my * el.minor_axis_ratio, mx * el.minor_axis_ratio);
                                let (t0, mut t1) = (el.start_angle, el.end_angle);
                                if el.counter_clockwise { while t1 <= t0 { t1 += TAU; } } else { while t1 >= t0 { t1 -= TAU; } }
                                let nn = (((t1 - t0).abs() / (PI / 48.0)).ceil() as usize).clamp(8, 256);
                                for i in 0..=nn {
                                    let t = t0 + (t1 - t0) * i as f64 / nn as f64;
                                    pts.push([el.center.x + mx * t.cos() + nx * t.sin(), el.center.y + my * t.cos() + ny * t.sin()]);
                                }
                            }
                            BoundaryEdge::Spline(s) => {
                                let cp: Vec<P3> = s.control_points.iter().map(|v| [v.x, v.y, 0.0]).collect();
                                let w: Vec<f64> = s.control_points.iter().map(|v| v.z).collect();
                                let w = if s.rational && w.iter().all(|x| *x > 0.0) { w } else { vec![] };
                                let r = splajn(s.degree.max(1) as usize, &s.knots, &cp, &w);
                                match r {
                                    Some(r) => pts.extend(r.iter().map(|p| [p[0], p[1]])),
                                    None => pts.extend(s.fit_points.iter().map(|p| [p.x, p.y])),
                                }
                            }
                            BoundaryEdge::Polyline(pe) => {
                                let v: Vec<([f64; 2], f64)> = pe.vertices.iter().map(|v| ([v.x, v.y], v.z)).collect();
                                pts.extend(z_wybrzuszeniem(&v, pe.is_closed));
                            }
                        }
                    }
                    let loc: Vec<P3> = pts.iter().map(|p| [p[0], p[1], h.elevation]).collect();
                    if loc.len() >= 2 { self.poli(&h.common, dz, &a, &loc, true); }
                }
            }
            EntityType::Dimension(d) => {
                let nazwa = d.base().block_name.clone();
                let doc = self.doc;
                if !nazwa.is_empty() && doc.block_records.get(&nazwa).is_some() {
                    let w = self.warstwa(&d.base().common.layer, dz);
                    let k = rgb_koloru(&d.base().common.color).or(dz.kolor);
                    let nowy = Dz { warstwa: Some(w), kolor: k, gleb: dz.gleb + 1 };
                    if nowy.gleb <= MAX_GLEBOKOSC {
                        let v: Vec<&EntityType> = doc.entities_in_block(&nazwa).collect();
                        self.rozwin(v, af, &nowy);
                    }
                } else { self.ostrzez("WYMIAR bez geometrii (pominiety)"); }
            }
            EntityType::Insert(ins) => {
                if dz.gleb >= MAX_GLEBOKOSC { self.ostrzez("INSERT: zbyt gleboko zagniezdzone bloki"); return; }
                let doc = self.doc;
                if doc.block_records.get(&ins.block_name).is_none() { self.ostrzez("INSERT: brak definicji bloku"); return; }
                let bp = doc.block_records.get(&ins.block_name).and_then(|r| doc.get_entity(r.block_entity_handle)).and_then(|b| if let EntityType::Block(b) = b { Some(v3(&b.base_point)) } else { None }).unwrap_or([0., 0., 0.]);
                let w = self.warstwa(&ins.common.layer, dz);
                let k = match &ins.common.color { Color::ByBlock => dz.kolor, Color::ByLayer | Color::None => None, c => rgb_koloru(c) };
                let nowy = Dz { warstwa: Some(w), kolor: k.or(Some(self.p.warstwy[w].kolor)), gleb: dz.gleb + 1 };
                let mm = ins.get_transform().matrix.m;
                let tr = Af([[mm[0][0], mm[0][1], mm[0][2], mm[0][3]], [mm[1][0], mm[1][1], mm[1][2], mm[1][3]], [mm[2][0], mm[2][1], mm[2][2], mm[2][3]]]);
                let baza_af = Af::przesuniecie(-bp[0], -bp[1], -bp[2]);
                let ent: Vec<&EntityType> = doc.entities_in_block(&ins.block_name).collect();
                let (nc, nr) = (ins.column_count.max(1) as usize, ins.row_count.max(1) as usize);
                let ile = (nc * nr).min(20000);
                for idx in 0..ile {
                    let (ci, ri) = (idx % nc, idx / nc);
                    let (dx, dy) = (ci as f64 * ins.column_spacing, ri as f64 * ins.row_spacing);
                    // przesuniecie w ukladzie bloku (przed obrotem i skala) - jak w AutoCAD: po obrocie wstawienia
                    let rot = ins.rotation;
                    let tarr = Af::przesuniecie(dx * rot.cos() - dy * rot.sin(), dx * rot.sin() + dy * rot.cos(), 0.0);
                    let calk = af.po(&tarr).po(&tr).po(&baza_af);
                    self.rozwin(ent.clone(), &calk, &nowy);
                    if self.pelny { return; }
                }
                for at in &ins.attributes {
                    if !at.flags.invisible {
                        let pos = if at.alignment_point.x != 0.0 || at.alignment_point.y != 0.0 { at.alignment_point } else { at.insertion_point };
                        self.tekst(&at.common, &nowy, af, v3(&pos), at.height, at.rotation, &at.value, 0);
                    }
                }
            }
            EntityType::Block(_) | EntityType::BlockEnd(_) | EntityType::Seqend(_) | EntityType::Viewport(_) | EntityType::AttributeDefinition(_) | EntityType::Point(_) => {}
            other => { let t = other.as_entity().entity_type().to_string(); self.ostrzez(&t); }
        }
    }

    fn tekst(&mut self, c: &acadrust::entities::EntityCommon, dz: &Dz, af: &Af, pos: P3, h: f64, rot: f64, txt: &str, wyr: u8) {
        if txt.trim().is_empty() { return; }
        let h = if h > 0.0 && h.is_finite() { h } else { 2.5 };
        let p = af.pkt(pos);
        let d = af.kier([rot.cos(), rot.sin(), 0.0]);
        let s = af.kier([0., 1., 0.]);
        let sc = (s[0].hypot(s[1])).max(1e-12);
        self.dodaj(c, dz, Ksztalt::Tekst { pozycja: p, wysokosc: h * sc, obrot: d[1].atan2(d[0]), tekst: txt.to_string(), wyr });
    }
}

fn rozwin_dokument(doc: &CadDocument, zrodlo: Zrodlo) -> Podklad {
    let mut p = Podklad::pusty(zrodlo);
    p.jednostki = Jednostki::z_insunits(doc.header.insertion_units);
    for l in doc.layers.iter() {
        let k = rgb_koloru(&l.color).unwrap_or([255, 255, 255]);
        let widoczna = !(l.flags.frozen || l.flags.off);
        // kolor ujemny (warstwa wylaczona) acadrust zwykle oddaje flaga
        p.indeks_warstwy(&l.name, k, widoczna);
    }
    let mut cx = Ctx { doc, p, ostrz: BTreeMap::new(), pelny: false };
    let dz = Dz { warstwa: None, kolor: None, gleb: 0 };
    let ent: Vec<&EntityType> = doc.model_space_entities().collect();
    cx.rozwin(ent, &Af::ID, &dz);
    let mut p = cx.p;
    for (k, n) in cx.ostrz {
        p.ostrzezenia.push(format!("pominieto {n} x {k}"));
    }
    p.przelicz_obwiednie();
    p
}
