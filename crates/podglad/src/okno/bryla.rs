//! Cala bryla jak w Tinkercadzie (decyzja uzytkownika 2026-11-29: klik = bryla, dwuklik = sciana/krawedz):
//! ramka (obwiednia) z uchwytami - przeciaganie bryly po plycie (co 1 mm), strzalka w gore (Z, co 1 mm),
//! strzalki obrotu wokol X, Y, Z (co 15 stopni, Shift = co 1 stopien). Podglad na zywo przez przeksztalcenie
//! wierzcholkow bryly w GL; po puszczeniu jeden krok w pliku (`przesun` - kolejne sumowane, `obroc`).
use super::*;
use crate::wektor::{dot, obroc_wokol, sub};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Chwyt {
    Przesun,
    Podnies,
    /// obrot wokol osi 0=X, 1=Y, 2=Z
    Obroc(usize),
}

/// Przeksztalcenie w trakcie przeciagania (podglad i zapis).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ruch {
    Przesun([f64; 3]),
    Obroc { os: usize, srodek: [f64; 3], kat: f64 },
}

impl Ruch {
    pub(super) fn punkt(&self, p: [f64; 3]) -> [f64; 3] {
        match *self {
            Ruch::Przesun(d) => [p[0] + d[0], p[1] + d[1], p[2] + d[2]],
            Ruch::Obroc { os, srodek, kat } => {
                let mut a = [0.0; 3];
                a[os] = 1.0;
                let v = obroc_wokol(sub(p, srodek), a, kat.to_radians());
                [srodek[0] + v[0], srodek[1] + v[1], srodek[2] + v[2]]
            }
        }
    }
    pub(super) fn wektor(&self, v: [f64; 3]) -> [f64; 3] {
        match *self {
            Ruch::Przesun(_) => v,
            Ruch::Obroc { os, kat, .. } => { let mut a = [0.0; 3]; a[os] = 1.0; obroc_wokol(v, a, kat.to_radians()) }
        }
    }
}

/// Przeciaganie w toku.
pub(super) struct Przeciaganie {
    pub(super) chwyt: Chwyt,
    pub(super) bryla: String,
    /// punkt chwycenia (przesuwanie) albo srodek obrotu
    pub(super) punkt: [f64; 3],
    pub(super) start: Pos2,
    pub(super) ruch: Option<Ruch>,
    /// obrot: kat startowy myszy na plaszczyznie obrotu [stopnie], promien katomierza [mm],
    /// pierscien pod mysza: 0 = wewnetrzny (co 22,5 stopnia), 1 = srodkowy (co 5), 2 = zewnetrzny (co 1)
    pub(super) kat0: Option<f64>,
    pub(super) katomierz: f64,
    pub(super) strefa: u8,
    /// obrot: kat polozenia strzalki na plaszczyznie obrotu [stopnie] (od niego liczy sie wycinek)
    pub(super) a_strz: f64,
}

/// Kolo srodkowe (co 5 stopni) i zewnetrzne (co 1 stopien) wzgledem wewnetrznego (co 22,5 stopnia).
pub(super) const SROD: f64 = 1.3;
const ZEWN: f64 = 1.6;
/// Skok obrotu w pierscieniu: wewnetrzny, srodkowy, zewnetrzny.
pub(super) const SKOK: [f64; 3] = [22.5, 5.0, 1.0];
/// Wewnetrzne kolo tuz za strzalka (strzalka wpisana w kolo).
pub(super) const WEWN: f64 = 1.12;

const OSIE: [&str; 3] = ["X", "Y", "Z"];
const KOLOR_UCHWYTU: Color32 = Color32::from_rgb(170, 175, 185);
const KOLOR_AKTYWNY: Color32 = Color32::from_rgb(255, 215, 0);

fn ln(v: f64) -> String { projekt::reguly::liczba(v) }

/// Baza plaszczyzny obrotu wokol osi `os` (u x v = os): obrot dodatni = od u do v.
pub(super) fn baza(os: usize) -> ([f64; 3], [f64; 3]) {
    let e = |i: usize| { let mut a = [0.0; 3]; a[i % 3] = 1.0; a };
    (e(os + 1), e(os + 2))
}

/// Odleglosc punktu od lamanej (zamknietej, gdy `zamknieta`) na ekranie.
pub(super) fn odl_od_lamanej(m: Pos2, p: &[Pos2], zamknieta: bool) -> f32 {
    let n = p.len();
    (0..if zamknieta { n } else { n - 1 }).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let ab = b - a;
        let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((m - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
        (a + ab * t).distance(m)
    }).fold(f32::INFINITY, f32::min)
}

/// Punkt wewnatrz wielokata wypuklego (otoczki).
fn w_wielokacie(m: Pos2, p: &[Pos2]) -> bool {
    let n = p.len();
    let znak = |i: usize| { let (a, b) = (p[i], p[(i + 1) % n]); (b.x - a.x) * (m.y - a.y) - (b.y - a.y) * (m.x - a.x) };
    let s0 = znak(0);
    (1..n).all(|i| znak(i) * s0 >= 0.0)
}

pub(super) fn pkt(c: [f64; 3], u: [f64; 3], v: [f64; 3], r: f64, kat_st: f64) -> [f64; 3] {
    let (s, k) = kat_st.to_radians().sin_cos();
    [0, 1, 2].map(|i| c[i] + r * (k * u[i] + s * v[i]))
}

/// Otoczka wypukla punktow ekranu (do wypelnienia stozka).
fn otoczka(mut p: Vec<Pos2>) -> Vec<Pos2> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let krzyz = |o: Pos2, a: Pos2, b: Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut h: Vec<Pos2> = vec![];
    for pass in 0..2 {
        let start = h.len();
        let it: Vec<Pos2> = if pass == 0 { p.clone() } else { p.iter().rev().cloned().collect() };
        for q in it {
            while h.len() >= start + 2 && krzyz(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 { h.pop(); }
            h.push(q);
        }
        h.pop();
    }
    h
}

impl App {
    /// Obwiednia bryly o danej nazwie.
    pub(super) fn obwiednia_bryly(&self, nazwa: &str) -> Option<([f64; 3], [f64; 3])> {
        let mut o: Option<([f64; 3], [f64; 3])> = None;
        for s in self.siatki.iter().filter(|s| s.nazwa == nazwa) {
            if let Some((a, b)) = s.obwiednia() {
                o = Some(match o { None => (a, b), Some((c, d)) => ([0, 1, 2].map(|i| a[i].min(c[i])), [0, 1, 2].map(|i| b[i].max(d[i]))) });
            }
        }
        o
    }

    pub(super) fn ekran(&self, rect: egui::Rect, p: [f64; 3]) -> Option<Pos2> {
        let (nx, ny, _) = self.kamera.rzutuj(p, self.aspekt)?;
        Some(Pos2::new(rect.center().x + (nx * rect.width() as f64 / 2.0) as f32, rect.center().y - (ny * rect.height() as f64 / 2.0) as f32))
    }

    /// Polozenia uchwytow zaznaczonej bryly (w swiecie): podnoszenie i trzy obroty.
    fn uchwyty(&self, mn: [f64; 3], mx: [f64; 3]) -> Vec<(Chwyt, [f64; 3])> {
        let c = [0, 1, 2].map(|i| (mn[i] + mx[i]) / 2.0);
        let r = (0..3).map(|i| mx[i] - mn[i]).fold(0.0, f64::max);
        let m = 0.12 * r + 2.0;
        vec![
            (Chwyt::Podnies, [c[0], c[1], mx[2] + m]),
            (Chwyt::Obroc(2), [mx[0] + m, mn[1] - m, mn[2]]),
            (Chwyt::Obroc(0), [mx[0] + m, c[1], mx[2] + m * 0.5]),
            (Chwyt::Obroc(1), [c[0], mn[1] - m, mx[2] + m * 0.5]),
        ]
    }

    /// Ramka, uchwyty, przeciaganie. Wywolywane w widoku po rysowaniu GL; `resp` - odpowiedz calego widoku.
    pub(super) fn obsluz_bryle(&mut self, ui: &mut egui::Ui, resp: &egui::Response, rect: egui::Rect) {
        let Some(nazwa) = self.bryla_zazn.clone() else { self.przeciaganie = None; self.nad_uchwytem = false; return };
        let Some((mn, mx)) = self.obwiednia_bryly(&nazwa) else { return };
        let painter = ui.painter_at(rect);
        // ramka: 12 krawedzi obwiedni (po przeksztalceniu podgladu)
        let ruch = self.ruch_podgladu().filter(|r| r.0 == nazwa).map(|r| r.1);
        let rog = |i: usize| -> [f64; 3] {
            let p = [if i & 1 == 0 { mn[0] } else { mx[0] }, if i & 2 == 0 { mn[1] } else { mx[1] }, if i & 4 == 0 { mn[2] } else { mx[2] }];
            ruch.map(|r| r.punkt(p)).unwrap_or(p)
        };
        // jak w Tinkercadzie: przerywany prostokat obwiedni na dole bryly i przerywana linia od jego srodka do gory
        let ramka = Stroke::new(1.2f32, Color32::from_rgba_unmultiplied(225, 230, 240, 220));
        for (a, b) in [(0, 1), (1, 3), (3, 2), (2, 0)] {
            if let (Some(p), Some(q)) = (self.ekran(rect, rog(a)), self.ekran(rect, rog(b))) { painter.extend(egui::Shape::dashed_line(&[p, q], ramka, 6.0, 4.0)); }
        }
        let (sd, sg) = ([(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, mn[2]], [(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, mx[2]]);
        if let (Some(p), Some(q)) = (self.ekran(rect, ruch.map(|r| r.punkt(sd)).unwrap_or(sd)), self.ekran(rect, ruch.map(|r| r.punkt(sg)).unwrap_or(sg))) {
            painter.extend(egui::Shape::dashed_line(&[p, q], ramka, 6.0, 4.0));
        }
        let pracuje = self.przetwarza();
        // uchwyty: ksztalt na ekranie, najechanie i chwycenie liczone wzdluz calego ksztaltu (nie tylko srodka)
        let c = [0, 1, 2].map(|i| (mn[i] + mx[i]) / 2.0);
        let rozm = (0..3).map(|i| mx[i] - mn[i]).fold(0.0, f64::max);
        let przeks = |p: [f64; 3]| ruch.map(|r| r.punkt(p)).unwrap_or(p);
        let mut ksztalty: Vec<(Chwyt, Vec<Pos2>)> = vec![];
        // dla obrotu: (os, srodek w plaszczyznie strzalki, promien strzalki, kat strzalki)
        let kola: Vec<(usize, [f64; 3], f64, f64)> = self.uchwyty(mn, mx).into_iter().filter_map(|(ch, w)| {
            let Chwyt::Obroc(os) = ch else { return None };
            let (u, v) = baza(os);
            let d = sub(w, c);
            let (du, dv) = (dot(d, u), dot(d, v));
            Some((os, { let mut q = c; q[os] = w[os]; q }, (du * du + dv * dv).sqrt().max(1.0), dv.atan2(du).to_degrees()))
        }).collect();
        let kolo = |os: usize| *kola.iter().find(|k| k.0 == os).unwrap();
        if self.przeciaganie.is_none() || matches!(self.przeciaganie.as_ref().map(|p| p.chwyt), Some(Chwyt::Podnies) | Some(Chwyt::Obroc(_))) {
            for (ch, w) in self.uchwyty(mn, mx) {
                let pk: Vec<Pos2> = match ch {
                    Chwyt::Podnies => {
                        // stozek w 3D (prosba 29.11: dwa razy mniejszy): podstawa w poziomie i czubek w gore
                        let h = (0.08 * rozm + 2.5) * 0.5;
                        let rr = h * 0.42;
                        let mut e: Vec<Pos2> = (0..16).filter_map(|k| self.ekran(rect, przeks(pkt(w, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], rr, k as f64 * 22.5)))).collect();
                        if let Some(t) = self.ekran(rect, przeks([w[0], w[1], w[2] + h])) { e.push(t); }
                        if e.len() >= 3 { otoczka(e) } else { vec![] }
                    }
                    Chwyt::Obroc(os) => {
                        // krotki luk w plaszczyznie obrotu, wspolsrodkowy z obrotem bryly
                        let (u, v) = baza(os);
                        let d = sub(w, c);
                        let (du, dv) = (dot(d, u), dot(d, v));
                        let promien = (du * du + dv * dv).sqrt().max(1.0);
                        let os_c = { let mut q = c; q[os] = w[os]; q };
                        let a0 = dv.atan2(du).to_degrees();
                        // maly luk jak w Tinkercadzie: ok. 30 px na ekranie niezaleznie od powiekszenia
                        let px_mm = match (self.ekran(rect, przeks(w)), self.ekran(rect, przeks([w[0] + 1.0, w[1], w[2]])), self.ekran(rect, przeks([w[0], w[1], w[2] + 1.0]))) {
                            (Some(a), Some(b), Some(c2)) => ((b - a).length().max((c2 - a).length())) as f64,
                            _ => 1.0,
                        };
                        let rozp = (30.0 / px_mm.max(1e-3) / promien).to_degrees().clamp(4.0, 40.0);
                        (0..=12).filter_map(|k| self.ekran(rect, przeks(pkt(os_c, u, v, promien, a0 - rozp / 2.0 + rozp * k as f64 / 12.0)))).collect()
                    }
                    Chwyt::Przesun => vec![],
                };
                if pk.len() >= 3 { ksztalty.push((ch, pk)); }
            }
        }
        let trafiony = |m: Pos2| -> Option<Chwyt> {
            ksztalty.iter().map(|(ch, pk)| {
                let d = match ch {
                    Chwyt::Podnies => if w_wielokacie(m, pk) { 0.0 } else { odl_od_lamanej(m, pk, true) },
                    _ => odl_od_lamanej(m, pk, false),
                };
                (d, *ch)
            }).filter(|(d, _)| *d <= 9.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
        };
        let nad = if self.przeciaganie.is_none() { ui.input(|i| i.pointer.hover_pos()).filter(|m| rect.contains(*m)).and_then(|m| trafiony(m)) } else { None };
        let nad = nad.or(self.nad_test.map(Chwyt::Obroc));
        self.nad_uchwytem = nad.is_some();
        for (ch, pk) in &ksztalty {
            let aktywny = nad == Some(*ch) || self.przeciaganie.as_ref().map(|p| p.chwyt == *ch).unwrap_or(false);
            let kol = if aktywny { KOLOR_AKTYWNY } else { KOLOR_UCHWYTU };
            match ch {
                Chwyt::Podnies => { painter.add(egui::Shape::convex_polygon(pk.clone(), kol, Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54)))); }
                _ => {
                    painter.add(egui::Shape::line(pk.clone(), Stroke::new(if aktywny { 2.5f32 } else { 1.8f32 }, kol)));
                    for (a, b) in [(pk[1], pk[0]), (pk[pk.len() - 2], pk[pk.len() - 1])] {
                        let kier = (b - a).normalized();
                        let bok = Vec2::new(-kier.y, kier.x);
                        painter.add(egui::Shape::convex_polygon(vec![b + kier * 5.5, b - kier * 1.5 + bok * 4.5, b - kier * 1.5 - bok * 4.5], kol, Stroke::NONE));
                    }
                }
            }
        }
        // najechanie na luk obrotu: kolo z podzialka w plaszczyznie obrotu, zanim sie kliknie
        // najechanie na strzalke: kolo z podzialka tuz za strzalka, dalej kolo obrotu swobodnego, promien do strzalki
        if let Some(Chwyt::Obroc(os)) = nad { let (_, oc, pr, a) = kolo(os); self.rysuj_kolo(&painter, rect, os, oc, pr * WEWN, a, 0.0, None); }
        // chwycenie: uchwyt pod miejscem wcisniecia, inaczej sama bryla
        if !pracuje && self.przeciaganie.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            let start = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
            if let Some(start) = start {
                if let Some(ch) = trafiony(start) {
                    let mut p = Przeciaganie { chwyt: ch, bryla: nazwa.clone(), punkt: c, start, ruch: None, kat0: None, katomierz: 0.0, strefa: 0, a_strz: 0.0 };
                    if let Chwyt::Obroc(os) = ch {
                        let (_, oc, pr, a) = kolo(os);
                        p.punkt = oc;
                        p.katomierz = pr * WEWN;
                        p.a_strz = a;
                        p.kat0 = self.kat_w_plaszczyznie(rect, start, oc, os).map(|x| x.0);
                    }
                    self.przeciaganie = Some(p);
                } else {
                    let ndc = ((start.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((start.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
                    if let Some(t) = super::wybor::wskaz(&self.siatki, &self.kamera, ndc, self.aspekt, rect.width() as f64, rect.height() as f64) {
                        if t.element.bryla == nazwa {
                            self.przeciaganie = Some(Przeciaganie { chwyt: Chwyt::Przesun, bryla: nazwa.clone(), punkt: t.punkt, start, ruch: None, kat0: None, katomierz: 0.0, strefa: 0, a_strz: 0.0 });
                        }
                    }
                }
            }
        }
        self.przeciagaj(ui, rect);
        self.rysuj_katomierz(&painter, rect);
    }

    fn przeciagaj(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let Some(pr) = &self.przeciaganie else { return };
        if self.zrzut.is_some() { return; } // zrzut testowy: przeciaganie udawane, bez myszy
        let (wcisniety, mysz, shift) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.modifiers.shift));
        let Some(m) = mysz else { return };
        let ndc = |p: Pos2| ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let krok = if shift { 0.1 } else { 1.0 };
        let zaokr = |v: f64, k: f64| (v / k).round() * k;
        let mut strefa = pr.strefa;
        let ruch = match pr.chwyt {
            Chwyt::Przesun => {
                // przeciecie promienia z plaszczyzna pozioma przez punkt chwycenia
                let (o, d) = self.kamera.promien(ndc(m), self.aspekt);
                if d[2].abs() < 1e-6 { None } else {
                    let t = (pr.punkt[2] - o[2]) / d[2];
                    let p = [o[0] + d[0] * t, o[1] + d[1] * t];
                    Some(Ruch::Przesun([zaokr(p[0] - pr.punkt[0], krok), zaokr(p[1] - pr.punkt[1], krok), 0.0]))
                }
            }
            Chwyt::Podnies => {
                let (_, u, _) = self.kamera.baza();
                let px_mm = self.kamera.px_na_jedn(0.0, rect.height() as f64) * u[2].abs().max(0.2);
                Some(Ruch::Przesun([0.0, 0.0, zaokr(-((m.y - pr.start.y) as f64) / px_mm, krok)]))
            }
            Chwyt::Obroc(os) => {
                // kat myszy na plaszczyznie obrotu; skok wg pierscienia pod mysza: 22,5 / 5 / 1 stopien (Shift = 1)
                match (self.kat_w_plaszczyznie(rect, m, pr.punkt, os), pr.kat0) {
                    (Some((a, r)), Some(a0)) => {
                        let mut d = a - a0;
                        while d > 180.0 { d -= 360.0; }
                        while d < -180.0 { d += 360.0; }
                        strefa = if r <= pr.katomierz { 0 } else if r <= pr.katomierz * SROD { 1 } else { 2 };
                        let krok = if shift { 1.0 } else { SKOK[strefa as usize] };
                        Some(Ruch::Obroc { os, srodek: pr.punkt, kat: zaokr(d, krok) })
                    }
                    _ => pr.ruch,
                }
            }
        };
        let pr = self.przeciaganie.as_mut().unwrap();
        pr.ruch = ruch;
        pr.strefa = strefa;
        // na zywo: przesuniecie w rogu widoku, nie na bryle (#24); kat przy kursorze, bo czyta sie go z podzialka kola
        if let Some(r) = ruch {
            let t = match r {
                Ruch::Przesun(d) if pr.chwyt == Chwyt::Podnies => format!("Z {} mm", ln(d[2])),
                Ruch::Przesun(d) => format!("X {}  Y {} mm", ln(d[0]), ln(d[1])),
                Ruch::Obroc { kat, .. } => format!("{}°", ln(kat)),
            };
            let p = ui.painter_at(rect);
            match r {
                Ruch::Przesun(_) => super::pasek_dolny::napis(&p, rect, &t),
                Ruch::Obroc { .. } => super::szkice::napis(&p, m + Vec2::new(16.0, -18.0), t),
            }
        }
        ui.ctx().request_repaint();
        if !wcisniety {
            let pr = self.przeciaganie.take().unwrap();
            match pr.ruch {
                Some(r) if r != Ruch::Przesun([0.0; 3]) && !matches!(r, Ruch::Obroc { kat, .. } if kat == 0.0) => {
                    // podglad zostaje do przyjscia przeliczonego modelu
                    self.ruch_zalegly = Some((pr.bryla.clone(), r));
                    self.zapisz_ruch(&pr.bryla, r);
                }
                _ => self.podsw.0 = vec![("".into(), u32::MAX, false)], // przywroc model bez podgladu
            }
        }
    }

    /// Kat [stopnie] i odleglosc [mm] punktu myszy od srodka na plaszczyznie obrotu (None, gdy plaszczyzna stoi bokiem).
    pub(super) fn kat_w_plaszczyznie(&self, rect: egui::Rect, m: Pos2, c: [f64; 3], os: usize) -> Option<(f64, f64)> {
        let ndc = ((m.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((m.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let (o, d) = self.kamera.promien(ndc, self.aspekt);
        let mut n = [0.0; 3];
        n[os] = 1.0;
        let dn = dot(d, n);
        if dn.abs() < 0.05 { return None; }
        let t = dot(sub(c, o), n) / dn;
        let w = sub([o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t], c);
        let (u, v) = baza(os);
        Some((dot(w, v).atan2(dot(w, u)).to_degrees(), (dot(w, u).powi(2) + dot(w, v).powi(2)).sqrt()))
    }

    /// Katomierz w plaszczyznie obrotu: kolo z podzialka co 22,5 stopnia, linia startu, wycinek obrotu.
    fn rysuj_katomierz(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(pr) = &self.przeciaganie else { return };
        let (Chwyt::Obroc(os), Some(a0)) = (pr.chwyt, pr.kat0) else { return };
        let _ = a0;
        let kat = match pr.ruch { Some(Ruch::Obroc { kat, .. }) => kat, _ => 0.0 };
        self.rysuj_kolo(painter, rect, os, pr.punkt, pr.katomierz, pr.a_strz, kat, Some(pr.strefa));
    }

    /// Kola obrotu jak w Tinkercadzie w plaszczyznie obrotu wokol osi `os`: wewnetrzne `r` z podzialka co 22,5 stopnia
    /// (tuz za strzalka), srodkowe co 5 stopni, zewnetrzne - obrot swobodny co 1 stopien; promien od srodka do strzalki.
    /// W trakcie obrotu (`strefa` = Some): wycinek od strzalki o `kat`, linia obecnego kata, podswietlone kolo pod kursorem.
    pub(super) fn rysuj_kolo(&self, painter: &egui::Painter, rect: egui::Rect, os: usize, c: [f64; 3], r: f64, a_strz: f64, kat: f64, strefa: Option<u8>) {
        let (u, v) = baza(os);
        let promienie = [r, r * SROD, r * ZEWN];
        let e = |a: f64, rr: f64| self.ekran(rect, pkt(c, u, v, rr, a));
        let jasny = Color32::from_rgba_unmultiplied(225, 230, 240, 230);
        let blady = Color32::from_rgba_unmultiplied(225, 230, 240, 120);
        let kol = |i: u8| if strefa == Some(i) { KOLOR_AKTYWNY } else if i == 0 { jasny } else { blady };
        // wycinek obrotu od strzalki
        if strefa.is_some() && kat != 0.0 {
            let n = ((kat.abs() / 3.0).ceil() as usize).max(1);
            let mut mesh = egui::Mesh::default();
            let wyp = Color32::from_rgba_unmultiplied(255, 215, 0, 60);
            if let Some(sc) = self.ekran(rect, c) {
                mesh.colored_vertex(sc, wyp);
                for k in 0..=n { if let Some(p) = e(a_strz + kat * k as f64 / n as f64, r) { mesh.colored_vertex(p, wyp); } }
                for k in 1..mesh.vertices.len() as u32 - 1 { mesh.add_triangle(0, k, k + 1); }
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        let okrag = |rr: f64| -> Vec<Pos2> { (0..=96).filter_map(|k| e(k as f64 * 3.75, rr)).collect() };
        for (i, rr) in promienie.iter().enumerate() {
            painter.add(egui::Shape::line(okrag(*rr), Stroke::new(if i == 0 { 1.5f32 } else { 1.2f32 }, kol(i as u8))));
        }
        // podzialka: wewnetrzne co 22,5 (dluzsze co 90) do srodka, srodkowe co 5 (dluzsze co 45), zewnetrzne bez kresek
        for k in 0..16 {
            let a = k as f64 * 22.5;
            let dl = if k % 4 == 0 { 0.84 } else { 0.92 };
            if let (Some(p), Some(q)) = (e(a, r * dl), e(a, r)) { painter.line_segment([p, q], Stroke::new(if k % 4 == 0 { 2.0f32 } else { 1.2f32 }, kol(0))); }
        }
        for k in 0..72 {
            let a = k as f64 * 5.0;
            let dl = if k % 9 == 0 { 1.06 } else { 1.03 };
            if let (Some(p), Some(q)) = (e(a, promienie[1]), e(a, promienie[1] * dl)) { painter.line_segment([p, q], Stroke::new(1.0f32, kol(1))); }
        }
        // promien od srodka do strzalki; w trakcie obrotu - takze obecny kat do kola pod kursorem
        if let Some(sc) = self.ekran(rect, c) {
            painter.circle_filled(sc, 2.5, jasny);
            if let Some(p) = e(a_strz, r) { painter.line_segment([sc, p], Stroke::new(1.2f32, jasny)); }
            if let Some(s) = strefa {
                if let Some(p) = e(a_strz + kat, promienie[s as usize]) { painter.line_segment([sc, p], Stroke::new(2.0f32, KOLOR_AKTYWNY)); }
            }
        }
    }

    /// Krok w pliku po puszczeniu: `przesun` (dodawany do poprzedniego przesuniecia tej bryly) albo `obroc`.
    pub(super) fn zapisz_ruch(&mut self, bryla: &str, r: Ruch) {
        let baza = self.proba.as_ref().map(|p| p.tekst.clone()).unwrap_or_else(|| self.tekst_modelu.clone());
        let mut linie: Vec<String> = baza.trim_end_matches('\n').lines().map(|l| l.to_string()).collect();
        let (opis, nowa) = match r {
            Ruch::Przesun(d) => {
                // ostatni krok to przesuniecie tej samej bryly -> sumujemy
                let poprz = linie.last().and_then(|l| {
                    let r = l.trim().strip_prefix(&format!("przesun {bryla} o "))?;
                    let v: Vec<f64> = r.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
                    (v.len() == 3).then(|| [v[0], v[1], v[2]])
                });
                let s = poprz.map(|p| [p[0] + d[0], p[1] + d[1], p[2] + d[2]]).unwrap_or(d);
                if poprz.is_some() { linie.pop(); }
                (format!("przesunął bryłę {bryla} o {}, {}, {} mm", ln(d[0]), ln(d[1]), ln(d[2])), format!("przesun {bryla} o {},{},{}", ln(s[0]), ln(s[1]), ln(s[2])))
            }
            Ruch::Obroc { os, srodek, kat } => (
                format!("obrócił bryłę {bryla} o {}° wokół osi {}", ln(kat), OSIE[os]),
                format!("obroc {bryla} wokol {} przez {},{},{} kat={}", OSIE[os], ln(srodek[0]), ln(srodek[1]), ln(srodek[2]), ln(kat)),
            ),
        };
        // przesuniecie zsumowane do zera nic nie robi - krok znika
        if !nowa.ends_with(" o 0,0,0") { linie.push(nowa); }
        let mut nowy = linie.join("\n");
        nowy.push('\n');
        self.zmien_historie(nowy, opis);
    }

    /// Podglad przeksztalcenia bryly w GL: kopia modelu z przeksztalconymi wierzcholkami tej bryly.
    /// Ruch do podgladu: w trakcie przeciagania albo zalegly po puszczeniu (do przyjscia nowego modelu).
    pub(super) fn ruch_podgladu(&self) -> Option<(String, Ruch)> {
        match &self.przeciaganie {
            Some(p) => p.ruch.map(|r| (p.bryla.clone(), r)),
            None => self.ruch_zalegly.clone(),
        }
    }

    pub(super) fn dane_z_podgladem(&self, mut tr: Vec<Wierz>) -> Vec<Wierz> {
        let (Some((bryla, r)), Some(m)) = (self.ruch_podgladu(), &self.model_gl) else { return tr };
        let o = m.origin;
        for (j, (si, _)) in m.zr_tr.iter().enumerate() {
            if self.siatki.get(*si).map(|s| s.nazwa != bryla).unwrap_or(true) { continue; }
            for v in &mut tr[3 * j..3 * j + 3] { przeksztalc(v, &r, o); }
        }
        tr
    }

    pub(super) fn linie_z_podgladem(&self) -> Vec<Wierz> {
        let Some(m) = &self.model_gl else { return vec![] };
        let mut li = m.li.clone();
        // zaznaczona cala bryla: krawedzie turkusowe jak w Tinkercadzie
        if let Some(b) = &self.bryla_zazn {
            for (j, si) in m.zr_li.iter().enumerate() {
                if self.siatki.get(*si).map(|s| (&s.nazwa == b || self.bryly_dod.contains(&s.nazwa)) && !s.szkic).unwrap_or(false) { for v in &mut li[2 * j..2 * j + 2] { v.kol = [30, 200, 240, 255]; } }
            }
        }
        if let Some(r) = self.ruch_podgladu() {
            for (j, si) in m.zr_li.iter().enumerate() {
                if self.siatki.get(*si).map(|s| s.nazwa != r.0).unwrap_or(true) { continue; }
                for v in &mut li[2 * j..2 * j + 2] { przeksztalc(v, &r.1, m.origin); }
            }
        }
        li
    }
}

fn przeksztalc(v: &mut Wierz, r: &Ruch, o: [f64; 3]) {
    let p = [v.poz[0] as f64 + o[0], v.poz[1] as f64 + o[1], v.poz[2] as f64 + o[2]];
    let q = r.punkt(p);
    v.poz = [(q[0] - o[0]) as f32, (q[1] - o[1]) as f32, (q[2] - o[2]) as f32];
    let n = r.wektor([v.nrm[0] as f64, v.nrm[1] as f64, v.nrm[2] as f64]);
    v.nrm = [n[0] as f32, n[1] as f32, n[2] as f32];
}
