//! Odczyt PDF: lopdf + wlasny interpreter sciezek (linie, krzywe Beziera, prostokaty), warstwy OCG z nazwami.
use crate::typy::*;
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::{BTreeMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// Dwa punkty na stronie (w punktach PDF, liczone od lewego dolnego rogu strony) i ich rzeczywista odleglosc w mm.
#[derive(Clone, Copy, Debug)]
pub struct Kalibracja {
    pub p1: [f64; 2],
    pub p2: [f64; 2],
    pub odleglosc_mm: f64,
}

#[derive(Clone, Debug, Default)]
pub struct OpcjePdf {
    /// Skala 1:N (np. 100.0). Wyniki w mm rzeczywistych: mm_na_papierze * N.
    pub skala_n: Option<f64>,
    /// Ma pierwszenstwo przed `skala_n`.
    pub kalibracja: Option<Kalibracja>,
    /// Numer strony od 1 (domyslnie 1).
    pub strona: Option<usize>,
}

pub const MM_NA_PUNKT: f64 = 25.4 / 72.0;

type M = [f64; 6];
fn mul(a: &M, b: &M) -> M {
    [
        a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}
fn num(o: &Object) -> f64 {
    match o { Object::Integer(i) => *i as f64, Object::Real(r) => *r as f64, _ => 0.0 }
}
fn nazwa_pdf(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else if let Ok(s) = std::str::from_utf8(b) {
        s.to_string()
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

fn ocg_nazwa(doc: &Document, o: &Object, glebokosc: usize) -> Option<String> {
    if glebokosc > 4 { return None; }
    let d = match o { Object::Reference(id) => doc.get_dictionary(*id).ok()?, Object::Dictionary(d) => d, _ => return None };
    if let Ok(Object::Name(t)) = d.get(b"Type") {
        if t == b"OCMD" {
            let g = d.get(b"OCGs").ok()?;
            let first = match g { Object::Array(a) => a.first()?.clone(), other => other.clone() };
            return ocg_nazwa(doc, &first, glebokosc + 1);
        }
    }
    match d.get(b"Name") { Ok(Object::String(s, _)) => Some(nazwa_pdf(s)), _ => None }
}

fn slownik<'a>(doc: &'a Document, res: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
    match res.get(key).ok()? {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Stan { ctm: M, obrys: [u8; 3], wypelnienie: [u8; 3] }

struct Cx<'a> {
    doc: &'a Document,
    p: Podklad,
    ocg_idx: BTreeMap<String, usize>,
    pominiete_teksty: usize,
    obrazy: usize,
    ops: usize,
}

fn szary(g: f64) -> [u8; 3] { let v = (g.clamp(0.0, 1.0) * 255.0).round() as u8; [v, v, v] }
fn cmyk(c: f64, m: f64, y: f64, k: f64) -> [u8; 3] {
    let f = |x: f64| ((1.0 - x.clamp(0.0, 1.0)) * (1.0 - k.clamp(0.0, 1.0)) * 255.0).round() as u8;
    [f(c), f(m), f(y)]
}
fn rgb3(a: &[f64]) -> [u8; 3] { let f = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8; [f(a[0]), f(a[1]), f(a[2])] }
fn kolor_z(a: &[f64]) -> Option<[u8; 3]> {
    match a.len() { 1 => Some(szary(a[0])), 3 => Some(rgb3(a)), 4 => Some(cmyk(a[0], a[1], a[2], a[3])), _ => None }
}

#[derive(Default)]
struct Sciezka {
    pods: Vec<(Vec<[f64; 2]>, bool, bool)>, // punkty, zamknieta, czy zawiera krzywe
}

impl Sciezka {
    fn nowa(&mut self, p: [f64; 2]) { self.pods.push((vec![p], false, false)); }
    fn do_(&mut self, p: [f64; 2]) {
        match self.pods.last_mut() { Some(s) => s.0.push(p), None => self.pods.push((vec![p], false, false)) }
    }
    fn bezier(&mut self, c1: [f64; 2], c2: [f64; 2], p: [f64; 2]) {
        if self.pods.is_empty() { self.pods.push((vec![c1], false, false)); }
        let s = self.pods.last_mut().unwrap();
        let p0 = *s.0.last().unwrap();
        let dl = ((c1[0] - p0[0]).hypot(c1[1] - p0[1])) + ((c2[0] - c1[0]).hypot(c2[1] - c1[1])) + ((p[0] - c2[0]).hypot(p[1] - c2[1]));
        let n = ((dl / 6.0).sqrt().ceil() as usize).clamp(4, 24);
        for i in 1..=n {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            s.0.push([a * p0[0] + b * c1[0] + c * c2[0] + d * p[0], a * p0[1] + b * c1[1] + c * c2[1] + d * p[1]]);
        }
        s.2 = true;
    }
    fn zamknij(&mut self) { if let Some(s) = self.pods.last_mut() { s.1 = true; } }
}

fn tr(m: &M, p: [f64; 2]) -> P3 { [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5], 0.0] }

fn wykonaj(cx: &mut Cx, content: &Content, res: &Dictionary, st0: Stan, warstwa0: Option<usize>, gleb: usize, ostatnia_form: &mut HashSet<ObjectId>) {
    let mut st = st0;
    let mut stos: Vec<Stan> = vec![];
    let mut mc: Vec<Option<usize>> = vec![];
    let mut sc = Sciezka::default();
    let mut zam_start = [0.0, 0.0];
    let aktualna = |mc: &Vec<Option<usize>>| mc.iter().rev().find_map(|x| *x).or(warstwa0);
    for op in &content.operations {
        cx.ops += 1;
        let a: Vec<f64> = op.operands.iter().map(num).collect();
        match op.operator.as_str() {
            "q" => stos.push(st),
            "Q" => { if let Some(s) = stos.pop() { st = s } }
            "cm" if a.len() == 6 => st.ctm = mul(&[a[0], a[1], a[2], a[3], a[4], a[5]], &st.ctm),
            "G" if a.len() == 1 => st.obrys = szary(a[0]),
            "g" if a.len() == 1 => st.wypelnienie = szary(a[0]),
            "RG" if a.len() == 3 => st.obrys = rgb3(&a),
            "rg" if a.len() == 3 => st.wypelnienie = rgb3(&a),
            "K" if a.len() == 4 => st.obrys = cmyk(a[0], a[1], a[2], a[3]),
            "k" if a.len() == 4 => st.wypelnienie = cmyk(a[0], a[1], a[2], a[3]),
            "SC" | "SCN" => { if let Some(k) = kolor_z(&a) { st.obrys = k } }
            "sc" | "scn" => { if let Some(k) = kolor_z(&a) { st.wypelnienie = k } }
            "m" if a.len() == 2 => { zam_start = [a[0], a[1]]; sc.nowa([a[0], a[1]]); }
            "l" if a.len() == 2 => sc.do_([a[0], a[1]]),
            "c" if a.len() == 6 => sc.bezier([a[0], a[1]], [a[2], a[3]], [a[4], a[5]]),
            "v" if a.len() == 4 => {
                let p0 = sc.pods.last().and_then(|s| s.0.last().copied()).unwrap_or([a[0], a[1]]);
                sc.bezier(p0, [a[0], a[1]], [a[2], a[3]]);
            }
            "y" if a.len() == 4 => sc.bezier([a[0], a[1]], [a[2], a[3]], [a[2], a[3]]),
            "h" => { sc.zamknij(); }
            "re" if a.len() == 4 => {
                let (x, y, w, h) = (a[0], a[1], a[2], a[3]);
                sc.pods.push((vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true, false));
                zam_start = [x, y];
            }
            "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                let op_n = op.operator.as_str();
                if matches!(op_n, "s" | "b" | "b*") { sc.zamknij(); }
                let kolor = if matches!(op_n, "f" | "F" | "f*") { st.wypelnienie } else { st.obrys };
                let w = match aktualna(&mc) {
                    Some(w) => w,
                    None => cx.p.indeks_warstwy("(bez warstwy)", [200, 200, 200], true),
                };
                let ctm = st.ctm;
                let pods = std::mem::take(&mut sc.pods);
                for (pts, zamk, _krzywe) in pods {
                    let mut pts3: Vec<P3> = pts.iter().map(|p| tr(&ctm, *p)).collect();
                    if pts3.len() < 2 { continue; }
                    // usun kolejne duplikaty
                    pts3.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
                    if pts3.len() < 2 { continue; }
                    let ksztalt = if pts3.len() == 2 && !zamk {
                        Ksztalt::Linia { a: pts3[0], b: pts3[1] }
                    } else {
                        Ksztalt::Polilinia { punkty: pts3, zamknieta: zamk }
                    };
                    cx.p.elementy.push(Element { warstwa: w, kolor: Some(kolor), ksztalt });
                }
            }
            "n" => { sc.pods.clear(); }
            "BMC" => mc.push(None),
            "BDC" => {
                let mut w = None;
                if op.operands.len() == 2 {
                    if let Object::Name(t) = &op.operands[0] {
                        if t == b"OC" {
                            let nazwa = match &op.operands[1] {
                                Object::Name(n) => slownik(cx.doc, res, b"Properties").and_then(|p| p.get(n).ok()).and_then(|o| ocg_nazwa(cx.doc, o, 0)),
                                Object::Dictionary(d) => match d.get(b"Name") { Ok(Object::String(s, _)) => Some(nazwa_pdf(s)), _ => None },
                                _ => None,
                            };
                            if let Some(n) = nazwa {
                                w = Some(match cx.ocg_idx.get(&n) { Some(i) => *i, None => cx.p.indeks_warstwy(&n, [200, 200, 200], true) });
                            }
                        }
                    }
                }
                mc.push(w);
            }
            "EMC" => { mc.pop(); }
            "Tj" | "TJ" | "'" | "\"" => cx.pominiete_teksty += 1,
            "Do" if gleb < 12 => {
                if let Some(Object::Name(n)) = op.operands.first() {
                    if let Some(xd) = slownik(cx.doc, res, b"XObject") {
                        if let Ok(Object::Reference(id)) = xd.get(n) {
                            if let Ok(Object::Stream(s)) = cx.doc.get_object(*id) {
                                match s.dict.get(b"Subtype") {
                                    Ok(Object::Name(t)) if t == b"Form" => {
                                        if !ostatnia_form.insert(*id) { continue; }
                                        let mut m: M = [1., 0., 0., 1., 0., 0.];
                                        if let Ok(Object::Array(arr)) = s.dict.get(b"Matrix") {
                                            if arr.len() == 6 { for i in 0..6 { m[i] = num(&arr[i]); } }
                                        }
                                        let mut w = aktualna(&mc);
                                        if let Ok(oc) = s.dict.get(b"OC") {
                                            if let Some(nm) = ocg_nazwa(cx.doc, oc, 0) {
                                                w = Some(match cx.ocg_idx.get(&nm) { Some(i) => *i, None => cx.p.indeks_warstwy(&nm, [200, 200, 200], true) });
                                            }
                                        }
                                        let fres: Dictionary = match s.dict.get(b"Resources") {
                                            Ok(Object::Dictionary(d)) => d.clone(),
                                            Ok(Object::Reference(r)) => cx.doc.get_dictionary(*r).cloned().unwrap_or_else(|_| res.clone()),
                                            _ => res.clone(),
                                        };
                                        if let Ok(data) = s.get_plain_content() {
                                            if let Ok(c) = Content::decode(&data) {
                                                let nst = Stan { ctm: mul(&m, &st.ctm), ..st };
                                                wykonaj(cx, &c, &fres, nst, w, gleb + 1, ostatnia_form);
                                            }
                                        }
                                        ostatnia_form.remove(id);
                                    }
                                    Ok(Object::Name(t)) if t == b"Image" => cx.obrazy += 1,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let _ = zam_start;
}

fn dziedziczone<'a>(doc: &'a Document, mut id: ObjectId, klucz: &[u8]) -> Option<&'a Object> {
    for _ in 0..16 {
        let d = doc.get_dictionary(id).ok()?;
        if let Ok(o) = d.get(klucz) { return Some(o); }
        match d.get(b"Parent") { Ok(Object::Reference(p)) => id = *p, _ => return None }
    }
    None
}

fn wartosc<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    if let Object::Reference(id) = o { doc.get_object(*id).unwrap_or(o) } else { o }
}

pub fn wczytaj_pdf(sciezka: &Path, opcje: &OpcjePdf) -> Result<Podklad, String> {
    let s = sciezka.to_path_buf();
    let o = opcje.clone();
    match catch_unwind(AssertUnwindSafe(move || wczytaj_pdf_int(&s, &o))) {
        Ok(r) => r,
        Err(_) => Err("biblioteka PDF zatrzymala sie na bledzie (panic) - plik pominiety".into()),
    }
}

fn wczytaj_pdf_int(sciezka: &Path, opcje: &OpcjePdf) -> Result<Podklad, String> {
    let doc = Document::load(sciezka).map_err(|e| format!("nie mozna wczytac PDF: {e}"))?;
    let strony = doc.get_pages();
    if strony.is_empty() { return Err("PDF bez stron".into()); }
    let nr = opcje.strona.unwrap_or(1).max(1);
    let (_, id) = strony.iter().nth(nr - 1).ok_or_else(|| format!("PDF ma {} stron, nie ma strony {nr}", strony.len()))?;
    let id: ObjectId = *id;

    let mut p = Podklad::pusty(Zrodlo::Pdf);
    p.jednostki = Jednostki::Mm;
    if strony.len() > 1 { p.ostrzezenia.push(format!("PDF ma {} stron - wczytano strone {nr}", strony.len())); }

    // warstwy OCG z katalogu
    let mut ocg_idx = BTreeMap::new();
    let mut wylaczone: HashSet<ObjectId> = HashSet::new();
    let mut ocg_ids: Vec<(ObjectId, String)> = vec![];
    if let Ok(cat) = doc.catalog() {
        if let Ok(o) = cat.get(b"OCProperties") {
            if let Object::Dictionary(pr) = wartosc(&doc, o) {
                if let Ok(Object::Array(a)) = pr.get(b"OCGs").map(|o| wartosc(&doc, o)) {
                    for o in a {
                        if let Some(n) = ocg_nazwa(&doc, o, 0) {
                            if let Object::Reference(r) = o { ocg_ids.push((*r, n.clone())); }
                            let i = p.indeks_warstwy(&n, [200, 200, 200], true);
                            ocg_idx.insert(n, i);
                        }
                    }
                }
                if let Ok(Object::Dictionary(d)) = pr.get(b"D").map(|o| wartosc(&doc, o)) {
                    if let Ok(Object::Array(a)) = d.get(b"OFF").map(|o| wartosc(&doc, o)) {
                        for o in a { if let Object::Reference(r) = o { wylaczone.insert(*r); } }
                    }
                }
            }
        }
    }
    for (rid, n) in &ocg_ids {
        if wylaczone.contains(rid) { if let Some(&i) = ocg_idx.get(n) { p.warstwy[i].widoczna = false; } }
    }

    // MediaBox i obrot strony
    let mut mb = [0.0, 0.0, 595.0, 842.0];
    if let Some(o) = dziedziczone(&doc, id, b"MediaBox") {
        if let Object::Array(a) = wartosc(&doc, o) {
            if a.len() == 4 { for i in 0..4 { mb[i] = num(wartosc(&doc, &a[i])); } }
        }
    }
    let (x0, y0) = (mb[0].min(mb[2]), mb[1].min(mb[3]));
    let (w, h) = ((mb[2] - mb[0]).abs(), (mb[3] - mb[1]).abs());
    let obrot = dziedziczone(&doc, id, b"Rotate").map(|o| num(wartosc(&doc, o)) as i64).unwrap_or(0).rem_euclid(360);
    // ukl. strony (pkt, od lewego dolnego rogu) po obrocie
    let strona: M = {
        let t: M = [1., 0., 0., 1., -x0, -y0];
        let r: M = match obrot {
            90 => [0., -1., 1., 0., 0., w],
            180 => [-1., 0., 0., -1., w, h],
            270 => [0., 1., -1., 0., h, 0.],
            _ => [1., 0., 0., 1., 0., 0.],
        };
        mul(&t, &r)
    };
    // wspolczynnik: punkt -> mm rzeczywiste
    let wsp = if let Some(k) = &opcje.kalibracja {
        let d = (k.p2[0] - k.p1[0]).hypot(k.p2[1] - k.p1[1]);
        if d > 1e-9 && k.odleglosc_mm > 0.0 { k.odleglosc_mm / d } else {
            p.ostrzezenia.push("kalibracja: dwa punkty sa w tym samym miejscu - pominieta".into());
            MM_NA_PUNKT
        }
    } else if let Some(n) = opcje.skala_n {
        if n > 0.0 { MM_NA_PUNKT * n } else { MM_NA_PUNKT }
    } else {
        p.ostrzezenia.push("brak skali - wymiary w mm na papierze (1:1); podaj skale 1:N albo kalibracje".into());
        MM_NA_PUNKT
    };
    let poczatkowa: M = mul(&strona, &[wsp, 0., 0., wsp, 0., 0.]);

    let data = doc.get_page_content(id);
    let content = Content::decode(&data).map_err(|e| format!("dekodowanie tresci strony: {e}"))?;
    let (rd, rids) = doc.get_page_resources(id).unwrap_or((None, vec![]));
    let res: Dictionary = rd.cloned().or_else(|| rids.first().and_then(|r| doc.get_dictionary(*r).ok().cloned())).unwrap_or_default();

    let mut cx = Cx { doc: &doc, p, ocg_idx, pominiete_teksty: 0, obrazy: 0, ops: 0 };
    let st = Stan { ctm: poczatkowa, obrys: [0, 0, 0], wypelnienie: [0, 0, 0] };
    let mut stos = HashSet::new();
    wykonaj(&mut cx, &content, &res, st, None, 0, &mut stos);
    let mut p = cx.p;
    if cx.pominiete_teksty > 0 {
        p.ostrzezenia.push(format!("pominieto {} operacji tekstowych (czcionki PDF nie sa odczytywane; litery rysowane jako ksztalty sa widoczne)", cx.pominiete_teksty));
    }
    if cx.obrazy > 0 { p.ostrzezenia.push(format!("pominieto {} obrazow", cx.obrazy)); }
    p.ostrzezenia.push("obciecia (clip) PDF nie sa uwzgledniane".into());

    // kolor warstwy = kolor pierwszego elementu
    let mut kol: Vec<Option<[u8; 3]>> = vec![None; p.warstwy.len()];
    for e in &p.elementy { if kol[e.warstwa].is_none() { kol[e.warstwa] = e.kolor; } }
    for (i, k) in kol.into_iter().enumerate() { if let Some(k) = k { p.warstwy[i].kolor = k; } }
    // usun puste warstwy "(bez warstwy)"? zostaw tylko uzyte
    p.przelicz_obwiednie();
    Ok(p)
}
