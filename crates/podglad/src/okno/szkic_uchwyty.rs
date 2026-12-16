//! Uchwyty zaznaczonego szkicu (prosby uzytkownika 2026-11-29, ten sam styl co bryla):
//! - kwadraciki: okrag - srodek (przesun element) i punkt na obwodzie (promien); prostokat - narozniki (boki,
//!   przeciwlegly naroznik stoi); polilinia - wierzcholki. Ciagniety kwadracik przyciaga sie jak przy rysowaniu;
//! - strzalka wzdluz normalnej (szkic zamkniety): ciagniecie = nowa bryla `bN = wyciagnij SZKIC o D [przeciwnie]`;
//! - luk obrotu w plaszczyznie szkicu z kolami 22,5 / 5 / 1 stopien (jak przy bryle).
use super::bryla::{baza, odl_od_lamanej, pkt, Ruch, SKOK, SROD, WEWN};
use super::rysowanie::Plaszcz;
use super::szkice::{napis, swiat};
use super::*;
use projekt::przycinanie::{self, prymitywy};
use projekt::szkice::{self, El, Seg, Szkic};

/// Co jest ciagniete.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Uchwyt {
    /// kwadracik: element, ktory punkt (0 = srodek okregu / 1 = obwod; naroznik 0..3; wierzcholek polilinii)
    Kwadrat(usize, usize),
    Wyciag,
    Obrot,
}

pub(super) struct Ciag {
    pub(super) u: Uchwyt,
    start: Pos2,
    /// kwadracik: polozenie w szkicu; wyciag: odleglosc; obrot: kat startowy myszy i biezacy kat, pierscien
    p: [f64; 2],
    d: f64,
    kat0: f64,
    strefa: u8,
}

const ZOLTY: Color32 = Color32::from_rgb(255, 215, 0);

impl Ciag {
    /// Sprawdzanie zrzutem: strzalka wyciagniecia pociagnieta o `d`.
    pub(super) fn test_wyciag(d: f64) -> Ciag { Ciag { u: Uchwyt::Wyciag, start: Pos2::ZERO, p: [0.0; 2], d, kat0: 0.0, strefa: 0 } }
}

/// Punkty kwadracikow elementu (wspolrzedne szkicu).
fn kwadraty(e: &El) -> Vec<[f64; 2]> {
    match e {
        El::Okrag { c, r } => vec![*c, [c[0] + r, c[1]]],
        El::Prostokat { a, b } => vec![*a, [b[0], a[1]], *b, [a[0], b[1]]],
        // wierzcholki, potem srodki lukow (zmiana wybrzuszenia)
        El::Polilinia { start, seg, .. } => std::iter::once(*start).chain(seg.iter().map(|s| s.koniec()))
            .chain(seg.iter().filter_map(|s| if let Seg::Luk(m, _) = s { Some(*m) } else { None })).collect(),
    }
}

/// Element po przesunieciu kwadracika `k` do `p`.
fn po_ruchu(e: &El, k: usize, p: [f64; 2]) -> El {
    let mut e = e.clone();
    match &mut e {
        El::Okrag { c, r } => if k == 0 { *c = p } else { *r = ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt().max(1e-3) },
        El::Prostokat { a, b } => {
            let q = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
            let o = q[(k + 2) % 4];
            *a = [o[0].min(p[0]), o[1].min(p[1])];
            *b = [o[0].max(p[0]), o[1].max(p[1])];
        }
        El::Polilinia { start, seg, .. } => {
            let n = seg.len();
            if k == 0 { *start = p; }
            else if k <= n { match &mut seg[k - 1] { Seg::Linia(x) => *x = p, Seg::Luk(_, x) => *x = p } }
            else if let Some(Seg::Luk(m, _)) = seg.iter_mut().filter(|s| matches!(s, Seg::Luk(..))).nth(k - n - 1) { *m = p; }
        }
    }
    e
}

/// Probki elementu do podgladu (lamane w szkicu).
fn probki(e: &El) -> Vec<Vec<[f64; 2]>> {
    prymitywy(e).iter().map(|p| { let n = if matches!(p, przycinanie::Prym::Odc(..)) { 1 } else { 32 }; (0..=n).map(|m| p.punkt(m as f64 / n as f64)).collect() }).collect()
}

impl App {
    fn plaszcz_z(s: &Szkic) -> Plaszcz { Plaszcz::osiowa(s.n, s.wart) }

    fn na_plaszczyznie(&self, s: &Szkic, rect: egui::Rect, m: Pos2) -> Option<[f64; 2]> {
        let ndc = ((m.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((m.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let (o, d) = self.kamera.promien(ndc, self.aspekt);
        if d[s.n].abs() < 1e-6 { return None; }
        let t = (s.wart - o[s.n]) / d[s.n];
        Some([o[s.a] + d[s.a] * t, o[s.b] + d[s.b] * t])
    }

    /// Kwadraciki, strzalka i obrot przy jednym zaznaczonym szkicu.
    pub(super) fn obsluz_szkic_uchwyty(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect) {
        if self.szkic_zazn.is_empty() || !self.kawalki_zazn.is_empty() || self.szkic_ciag.is_some() || self.rys.is_some() { self.szkic_uch = None; self.nad_uch_szkicu = false; return; }
        let tekst = self.tekst_biezacy();
        // kilka szkicow (np. kawalki po przycieciu tworzace razem obrys): sama strzalka, wyciagniecie najpierw je laczy
        let wiele = self.szkic_zazn.len() > 1;
        let s = if wiele {
            let mut v: Vec<Szkic> = szkice::wszystkie(&tekst).into_iter().filter(|s| self.szkic_zazn.contains(&s.nazwa)).collect();
            v.sort_by_key(|s| s.linia);
            match przycinanie::scal(&v) { Some(s) if przycinanie::zamkniety(&s) => s, _ => { self.szkic_uch = None; return } }
        } else {
            let Some(s) = szkice::znajdz(&tekst, &self.szkic_zazn[0]) else { self.szkic_uch = None; return };
            s
        };
        let pracuje = self.przetwarza();
        let painter = ui.painter_at(rect);
        let shift = ui.input(|i| i.modifiers.shift);
        // obwiednia i srodek szkicu
        let pk: Vec<[f64; 2]> = s.els.iter().flat_map(probki).flatten().collect();
        if pk.is_empty() { return; }
        let (mn, mx) = pk.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]));
        let c2 = [(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0];
        let c3 = swiat(&s, c2);
        let nrm = s.normalna();
        let os = s.n;
        let zamkniety = !przycinanie::obrys(&s).is_empty();
        // --- polozenia uchwytow na ekranie
        let mut kw: Vec<(Uchwyt, Pos2)> = vec![];
        for (i, e) in s.els.iter().enumerate().filter(|_| !wiele) {
            for (k, p) in kwadraty(e).into_iter().enumerate() { if let Some(q) = self.ekran(rect, swiat(&s, p)) { kw.push((Uchwyt::Kwadrat(i, k), q)); } }
        }
        let (sp, sn) = (self.ekran(rect, c3), self.ekran(rect, [c3[0] + nrm[0], c3[1] + nrm[1], c3[2] + nrm[2]]));
        let (Some(sp), Some(sn)) = (sp, sn) else { return };
        let px_mm = (sn - sp).length() as f64;
        let kier = if px_mm > 1e-3 { (sn - sp) / px_mm as f32 } else { Vec2::new(0.0, -1.0) };
        let d_wyc = match &self.szkic_uch { Some(c) if c.u == Uchwyt::Wyciag => c.d, _ => 0.0 };
        let grot = sp + kier * (46.0 + (d_wyc * px_mm) as f32);
        // luk obrotu: na przekatnej obwiedni, maly (ok. 30 px)
        let (u, v) = baza(os);
        let r_obr = (((mx[0] - mn[0]).powi(2) + (mx[1] - mn[1]).powi(2)).sqrt() / 2.0 + 4.0).max(5.0);
        let a_strz = 45.0;
        let w_obr = pkt(c3, u, v, r_obr, a_strz);
        let px_obr = self.ekran(rect, pkt(c3, u, v, r_obr + 1.0, a_strz)).zip(self.ekran(rect, w_obr)).map(|(a, b)| (a - b).length() as f64).unwrap_or(1.0).max(1e-3);
        let rozp = (56.0 / px_obr / r_obr).to_degrees().clamp(6.0, 70.0);
        let luk: Vec<Pos2> = if wiele { vec![] } else { (0..=12).filter_map(|k| self.ekran(rect, pkt(c3, u, v, r_obr, a_strz - rozp / 2.0 + rozp * k as f64 / 12.0))).collect() };
        // --- najechanie i chwycenie
        let traf = |m: Pos2| -> Option<Uchwyt> {
            if let Some((u, _)) = kw.iter().filter(|(_, q)| q.distance(m) <= 7.0).min_by(|a, b| a.1.distance(m).total_cmp(&b.1.distance(m))) { return Some(*u); }
            if zamkniety && grot.distance(m) <= 11.0 { return Some(Uchwyt::Wyciag); }
            if luk.len() >= 2 && odl_od_lamanej(m, &luk, false) <= 9.0 { return Some(Uchwyt::Obrot); }
            None
        };
        let nad = if self.szkic_uch.is_none() { resp.hover_pos().and_then(traf) } else { None };
        self.nad_uch_szkicu = nad.is_some();
        if !pracuje && self.szkic_uch.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(start) = ui.input(|i| i.pointer.press_origin()) {
                if let Some(u) = traf(start) {
                    let kat0 = self.kat_w_plaszczyznie(rect, start, c3, os).map(|x| x.0).unwrap_or(0.0);
                    self.szkic_uch = Some(Ciag { u, start, p: [0.0; 2], d: 0.0, kat0, strefa: 0 });
                }
            }
        }
        // --- rysowanie uchwytow
        let aktywny = |x: Uchwyt| nad == Some(x) || self.szkic_uch.as_ref().map(|c| c.u == x).unwrap_or(false);
        for (u, q) in &kw {
            let kol = if aktywny(*u) { ZOLTY } else { Color32::WHITE };
            painter.rect(egui::Rect::from_center_size(*q, Vec2::splat(9.0)), 0.0, kol, Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54)));
        }
        if zamkniety {
            let kol = if aktywny(Uchwyt::Wyciag) { ZOLTY } else { Color32::from_rgb(230, 200, 60) };
            painter.line_segment([sp, grot], Stroke::new(3.0f32, kol));
            let bok = Vec2::new(-kier.y, kier.x);
            painter.add(egui::Shape::convex_polygon(vec![grot + kier * 12.0, grot + bok * 7.0, grot - bok * 7.0], kol, Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54))));
        }
        if luk.len() >= 2 {
            // wyrazny uchwyt obrotu (prosba 29.11): gruby luk z grotami na obu koncach i kolkiem posrodku
            let kol = if aktywny(Uchwyt::Obrot) { ZOLTY } else { Color32::from_rgb(230, 200, 60) };
            let obw = Stroke::new(1.0f32, Color32::from_rgb(40, 44, 54));
            painter.add(egui::Shape::line(luk.clone(), Stroke::new(5.0f32, Color32::from_rgb(40, 44, 54))));
            painter.add(egui::Shape::line(luk.clone(), Stroke::new(3.0f32, kol)));
            for (a, b) in [(luk[1], luk[0]), (luk[luk.len() - 2], luk[luk.len() - 1])] {
                let k = (b - a).normalized();
                let bok = Vec2::new(-k.y, k.x);
                painter.add(egui::Shape::convex_polygon(vec![b + k * 9.0, b - k * 2.0 + bok * 6.5, b - k * 2.0 - bok * 6.5], kol, obw));
            }
            painter.circle(luk[luk.len() / 2], 4.0, kol, obw);
        }
        if nad == Some(Uchwyt::Obrot) { self.rysuj_kolo(&painter, rect, os, c3, r_obr * WEWN, a_strz, 0.0, None); }
        // --- ciagniecie w toku
        let Some(c) = &self.szkic_uch else { return };
        let u_c = c.u;
        let (wcisniety, mysz) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
        // zrzut testowy: wartosc z --wykonaj, bez myszy
        let mysz = if self.zrzut.is_some() { None } else { mysz };
        let krok = if shift { 0.1 } else { 0.5 };
        let mut nowy: Option<Ciag> = None;
        if let Some(m) = mysz {
            let mut c2 = Ciag { u: c.u, start: c.start, p: c.p, d: c.d, kat0: c.kat0, strefa: c.strefa };
            match c.u {
                Uchwyt::Kwadrat(..) => {
                    if let Some(r) = self.na_plaszczyznie(&s, rect, m) { c2.p = self.przyciagnij(rect, &Self::plaszcz_z(&s), m, r, if shift { 0.1 } else { 1.0 }).0; }
                }
                Uchwyt::Wyciag => c2.d = ((m - c.start).dot(kier) as f64 / px_mm.max(1e-3) / krok).round() * krok,
                Uchwyt::Obrot => {
                    if let Some((a, r)) = self.kat_w_plaszczyznie(rect, m, c3, os) {
                        let mut d = a - c.kat0;
                        while d > 180.0 { d -= 360.0; }
                        while d < -180.0 { d += 360.0; }
                        let rr = r_obr * WEWN;
                        c2.strefa = if r <= rr { 0 } else if r <= rr * SROD { 1 } else { 2 };
                        let k = if shift { 1.0 } else { SKOK[c2.strefa as usize] };
                        c2.d = (d / k).round() * k;
                    }
                }
            }
            nowy = Some(c2);
        }
        if let Some(n) = nowy { self.szkic_uch = Some(n); }
        let c = self.szkic_uch.as_ref().unwrap();
        // podglad i zapis
        let mapuj = |e: &El| -> El {
            let mut e = e.clone();
            if u_c == Uchwyt::Obrot {
                let r = Ruch::Obroc { os, srodek: c3, kat: c.d };
                e.mapuj(&|p| { let q = r.punkt(swiat(&s, p)); [q[s.a], q[s.b]] });
            }
            e
        };
        let zmienione: Vec<El> = s.els.iter().enumerate().map(|(i, e)| match u_c {
            Uchwyt::Kwadrat(j, k) if j == i => po_ruchu(e, k, c.p),
            Uchwyt::Obrot => mapuj(e),
            _ => e.clone(),
        }).collect();
        let st = Stroke::new(2.0f32, ZOLTY);
        let przes = if u_c == Uchwyt::Wyciag { c.d } else { 0.0 };
        for e in &zmienione {
            for l in probki(e) {
                let w: Vec<[f64; 3]> = l.iter().map(|p| { let q = swiat(&s, *p); [q[0] + nrm[0] * przes, q[1] + nrm[1] * przes, q[2] + nrm[2] * przes] }).collect();
                let ekr: Vec<Pos2> = w.iter().filter_map(|q| self.ekran(rect, *q)).collect();
                if ekr.len() >= 2 { painter.add(egui::Shape::line(ekr, st)); }
                if przes != 0.0 {
                    if let (Some(a), Some(b)) = (self.ekran(rect, swiat(&s, l[0])), self.ekran(rect, w[0])) { painter.line_segment([a, b], Stroke::new(1.0f32, ZOLTY)); }
                }
            }
        }
        if u_c == Uchwyt::Obrot { self.rysuj_kolo(&painter, rect, os, c3, r_obr * WEWN, a_strz, c.d, Some(c.strefa)); }
        let opis = match u_c {
            Uchwyt::Wyciag => format!("{}{} mm", if c.d > 0.0 { "+" } else { "" }, projekt::reguly::liczba(c.d)),
            Uchwyt::Obrot => format!("{}°", projekt::reguly::liczba(c.d)),
            Uchwyt::Kwadrat(i, _) => match &zmienione[i] { El::Okrag { r, .. } => format!("R {} mm", projekt::reguly::liczba(*r)), El::Prostokat { a, b } => format!("{} × {} mm", projekt::reguly::liczba(b[0] - a[0]), projekt::reguly::liczba(b[1] - a[1])), _ => format!("{}, {}", projekt::reguly::liczba(c.p[0]), projekt::reguly::liczba(c.p[1])) },
        };
        if let Some(m) = mysz { napis(&painter, m + Vec2::new(16.0, -18.0), opis); }
        ui.ctx().request_repaint();
        if wcisniety || self.zrzut.is_some() { return; }
        let c = self.szkic_uch.take().unwrap();
        let ruszyl = mysz.map(|m| m.distance(c.start) > 2.0).unwrap_or(false);
        if !ruszyl { return; }
        match c.u {
            Uchwyt::Wyciag if c.d != 0.0 => {
                let (tekst, szn) = if wiele { przycinanie::polacz(&tekst, &self.szkic_zazn).unwrap_or((tekst.clone(), s.nazwa.clone())) } else { (tekst.clone(), s.nazwa.clone()) };
                let nazwa = (1..).map(|i| format!("b{i}")).find(|n| !tekst.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')).any(|w| w == n)).unwrap();
                let mut t = tekst.trim_end_matches('\n').to_string();
                // linie rysunku (`obszary.rs`) to wiele osobnych kresek - kilka rozlacznych bryl jest zamierzone
                let rozl = if szn.starts_with("linie") { " rozlaczne" } else { "" };
                t.push_str(&format!("\n{nazwa} = wyciagnij {} o {}{}{rozl}\n", szn, projekt::reguly::liczba(c.d.abs()), if c.d < 0.0 { " przeciwnie" } else { "" }));
                self.szkic_zazn.clear();
                self.zmien_historie(t, format!("wyciągnął {} o {} mm", s.nazwa, projekt::reguly::liczba(c.d)));
            }
            Uchwyt::Obrot if c.d != 0.0 => {
                let mut s2 = s.clone();
                s2.els = zmienione;
                self.zmien_historie(szkice::podmien(&tekst, &s2), format!("obrócił {} o {}°", s.nazwa, projekt::reguly::liczba(c.d)));
            }
            Uchwyt::Kwadrat(..) => {
                let mut s2 = s.clone();
                s2.els = zmienione;
                if s2 != s { self.zmien_historie(szkice::podmien(&tekst, &s2), format!("zmienił {}", s.nazwa)); }
            }
            _ => {}
        }
    }

    /// Dwuklik wewnatrz zamknietego szkicu: zaznacza go (strzalka do wyciagniecia). Szkic odcisniety na bryle zostawia
    /// dwuklik scianie bryly (ten sam ksztalt jest wtedy kawalkiem sciany).
    pub(super) fn szkic_dwuklik(&mut self, resp: &egui::Response, rect: egui::Rect) -> bool {
        if !resp.double_clicked_by(egui::PointerButton::Primary) { return false; }
        let Some(m) = resp.interact_pointer_pos() else { return false };
        let tekst = self.tekst_biezacy();
        let ndc = ((m.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((m.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));
        let bryla = super::wybor::wskaz(&self.siatki, &self.kamera, ndc, self.aspekt, rect.width() as f64, rect.height() as f64).is_some();
        for s in self.szkice_widoczne() {
            if bryla && tekst.lines().any(|l| l.trim_start().starts_with(&format!("odcisnij {} ", s.nazwa))) { continue; }
            if let Some(p) = self.na_plaszczyznie(&s, rect, m) {
                // szkic zasloniety nieprzezroczysta bryla - dwuklik zostaje dla bryly
                if przycinanie::wewnatrz(&s, p) && self.nie_zasloniety(super::szkice::swiat(&s, p)) {
                    self.szkic_zazn = vec![s.nazwa.clone()];
                    self.kawalki_zazn.clear();
                    self.zazn.clear();
                    self.bryla_zazn = None;
                    self.kotwica = None;
                    return true;
                }
            }
        }
        // kilka otwartych szkicow na jednej plaszczyznie, ktore razem tworza obrys (np. po przycieciu)
        let otwarte: Vec<Szkic> = self.szkice_widoczne().into_iter().filter(|s| !przycinanie::zamkniety(s)).collect();
        let mut grupy: Vec<Vec<Szkic>> = vec![];
        for s in otwarte {
            match grupy.iter_mut().find(|g| g[0].n == s.n && (g[0].wart - s.wart).abs() < 1e-9) { Some(g) => g.push(s), None => grupy.push(vec![s]) }
        }
        for mut g in grupy.into_iter().filter(|g| g.len() >= 2) {
            g.sort_by_key(|s| s.linia);
            let Some(sc) = przycinanie::scal(&g) else { continue };
            if let Some(p) = self.na_plaszczyznie(&sc, rect, m) {
                if przycinanie::wewnatrz(&sc, p) {
                    self.szkic_zazn = g.iter().map(|s| s.nazwa.clone()).collect();
                    self.kawalki_zazn.clear();
                    self.zazn.clear();
                    self.bryla_zazn = None;
                    self.kotwica = None;
                    return true;
                }
            }
        }
        false
    }
}
