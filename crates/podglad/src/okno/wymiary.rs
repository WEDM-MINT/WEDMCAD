//! Wymiary jak w AutoCADzie (prosba uzytkownika 2026-11-29): po zaznaczeniu elementu szkicu albo bryly linie wymiarowe
//! z liczba na modelu - okrag: srednica; prostokat: szerokosc i wysokosc; polilinia: dlugosci odcinkow prostych;
//! bryla: X, Y, Z obwiedni. Tab = nastepny wymiar (pole z liczba), Enter = zatwierdz, Esc = anuluj; klik w liczbe tez.
//! Szkic zmienia sie od razu w pliku; bryle zmienia agent przez parametry (okno nie wie, ktory parametr ja wyznacza).
use super::szkice::swiat;
use super::*;
use projekt::szkice::{self, El, Seg};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Cel {
    /// wymiar `i` elementu `el` szkicu (`El::ustaw`)
    Szkic { nazwa: String, el: usize, i: usize },
    /// dlugosc odcinka `seg` polilinii (koniec przesuwa sie wzdluz odcinka, dalsze punkty razem z nim)
    Odcinek { nazwa: String, el: usize, seg: usize },
    /// wymiar obwiedni bryly w osi `os`
    Bryla { nazwa: String, os: usize },
    /// odleglosc (od plaszczyzny roboczej albo innej bryly): wpisanie innej liczby przesuwa bryle wzdluz `kier`
    Odstep { nazwa: String, kier: [f64; 3] },
    /// tylko odczyt (odleglosc miedzy scianami)
    Tylko,
}

#[derive(Clone, Debug)]
pub(super) struct Wym {
    pub(super) p1: [f64; 3],
    pub(super) p2: [f64; 3],
    /// kierunek odsuniecia linii wymiarowej (jednostkowy); zero = linia przez punkty (srednica)
    pub(super) off: [f64; 3],
    pub(super) wartosc: f64,
    pub(super) cel: Cel,
}

/// Kolor odleglosci (pomaranczowy - inny niz wymiary samej bryly).
pub(super) const KOL_ODSTEPU: Color32 = Color32::from_rgb(255, 160, 70);

const KOL: Color32 = Color32::from_rgb(120, 200, 255);
const ODSUN_PX: f32 = 22.0;

fn dod(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }
fn e3(i: usize, z: f64) -> [f64; 3] { let mut v = [0.0; 3]; v[i] = z; v }

/// Polilinia po zmianie dlugosci odcinka `seg` na `v`.
fn dlugosc_odcinka(e: &El, seg: usize, v: f64) -> El {
    let mut e = e.clone();
    if let El::Polilinia { start, seg: s, .. } = &mut e {
        let a = if seg == 0 { *start } else { s[seg - 1].koniec() };
        if let Some(Seg::Linia(b)) = s.get(seg).copied() {
            let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            if l > 1e-9 {
                let d = [(b[0] - a[0]) * (v / l - 1.0), (b[1] - a[1]) * (v / l - 1.0)];
                for x in s[seg..].iter_mut() {
                    let m = |p: &mut [f64; 2]| { p[0] += d[0]; p[1] += d[1]; };
                    match x { Seg::Linia(k) => m(k), Seg::Luk(q, k) => { m(q); m(k); } }
                }
            }
        }
    }
    e
}

impl App {
    /// Wymiary biezacego zaznaczenia (jeden szkic albo cala bryla).
    pub(super) fn wymiary_zaznaczenia(&self) -> Vec<Wym> {
        let mut v = vec![];
        if self.szkic_zazn.len() == 1 && self.kawalki_zazn.is_empty() {
            let Some(s) = szkice::znajdz(&self.tekst_biezacy(), &self.szkic_zazn[0]) else { return v };
            for (ei, e) in s.els.iter().enumerate() {
                let w = |p: [f64; 2]| swiat(&s, p);
                let osa = e3(s.a, 1.0);
                let osb = e3(s.b, 1.0);
                match e {
                    El::Okrag { c, r } => v.push(Wym { p1: w([c[0] - r, c[1]]), p2: w([c[0] + r, c[1]]), off: [0.0; 3], wartosc: 2.0 * r, cel: Cel::Szkic { nazwa: s.nazwa.clone(), el: ei, i: 0 } }),
                    El::Prostokat { a, b } => {
                        let (x0, y0, x1, y1) = (a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1]));
                        v.push(Wym { p1: w([x0, y0]), p2: w([x1, y0]), off: osb.map(|x| -x), wartosc: x1 - x0, cel: Cel::Szkic { nazwa: s.nazwa.clone(), el: ei, i: 0 } });
                        v.push(Wym { p1: w([x1, y0]), p2: w([x1, y1]), off: osa, wartosc: y1 - y0, cel: Cel::Szkic { nazwa: s.nazwa.clone(), el: ei, i: 1 } });
                    }
                    El::Polilinia { start, seg, .. } => {
                        let mut a = *start;
                        for (si, sg) in seg.iter().enumerate() {
                            if let Seg::Linia(b) = sg {
                                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                                let l = (dx * dx + dy * dy).sqrt();
                                if l > 1e-9 {
                                    // odsuniecie w prawo od kierunku odcinka (w plaszczyznie szkicu)
                                    let o = dod(e3(s.a, dy / l), e3(s.b, -dx / l), 1.0);
                                    v.push(Wym { p1: w(a), p2: w(*b), off: o, wartosc: l, cel: Cel::Odcinek { nazwa: s.nazwa.clone(), el: ei, seg: si } });
                                }
                            }
                            a = sg.koniec();
                        }
                    }
                }
            }
        } else if let Some(b) = &self.bryla_zazn {
            if self.przeciaganie.is_some() || self.ruch_zalegly.is_some() { return v; }
            let Some((mn, mx)) = self.obwiednia_bryly(b) else { return v };
            v.push(Wym { p1: [mn[0], mn[1], mn[2]], p2: [mx[0], mn[1], mn[2]], off: [0.0, -1.0, 0.0], wartosc: mx[0] - mn[0], cel: Cel::Bryla { nazwa: b.clone(), os: 0 } });
            v.push(Wym { p1: [mx[0], mn[1], mn[2]], p2: [mx[0], mx[1], mn[2]], off: [1.0, 0.0, 0.0], wartosc: mx[1] - mn[1], cel: Cel::Bryla { nazwa: b.clone(), os: 1 } });
            v.push(Wym { p1: [mx[0], mn[1], mn[2]], p2: [mx[0], mn[1], mx[2]], off: [0.707, -0.707, 0.0], wartosc: mx[2] - mn[2], cel: Cel::Bryla { nazwa: b.clone(), os: 2 } });
        }
        // odleglosci do plaszczyzny roboczej i miedzy zaznaczonymi elementami (`odleglosci.rs`)
        if self.szkic_zazn.is_empty() { v.extend(self.odleglosci()); }
        v
    }

    /// Rysowanie wymiarow, Tab/Enter/Esc, klik w liczbe.
    pub(super) fn obsluz_wymiary(&mut self, ctx: &egui::Context, ui: &egui::Ui, rect: egui::Rect) {
        let wym = if self.szkic_uch.is_some() || self.szkic_ciag.is_some() || self.rys.is_some() { vec![] } else { self.wymiary_zaznaczenia() };
        if wym.is_empty() { self.wym_pole = None; return; }
        // Tab przechodzi tylko po wymiarach do zmiany (odleglosci miedzy scianami sa do odczytu)
        let zmienne: Vec<usize> = (0..wym.len()).filter(|&i| wym[i].cel != Cel::Tylko).collect();
        if self.wym_pole.as_ref().map(|p| p.0 >= wym.len()).unwrap_or(false) { self.wym_pole = None; }
        let pracuje = self.przetwarza();
        // Tab: nastepny wymiar (dziala tez z pola wymiaru)
        let wolne = ctx.memory(|m| m.focused().is_none()) || self.wym_pole.is_some();
        if wolne && !pracuje && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
            let teraz = self.wym_pole.as_ref().and_then(|p| zmienne.iter().position(|&i| i == p.0));
            if let Some(&n) = zmienne.get(teraz.map(|k| (k + 1) % zmienne.len()).unwrap_or(0)) {
                self.wym_pole = Some((n, projekt::reguly::liczba(wym[n].wartosc), false));
            }
        }
        let painter = ui.painter_at(rect);
        let mut klik: Option<usize> = None;
        let mut pozycje = vec![];
        for (i, w) in wym.iter().enumerate() {
            let (Some(a), Some(b)) = (self.ekran(rect, w.p1), self.ekran(rect, w.p2)) else { pozycje.push(None); continue };
            // odsuniecie linii wymiarowej o staly odstep na ekranie
            let o = match (self.ekran(rect, w.p1), self.ekran(rect, dod(w.p1, w.off, 1.0))) {
                (Some(p), Some(q)) if w.off != [0.0; 3] && (q - p).length() > 1e-3 => (q - p).normalized() * ODSUN_PX,
                _ => Vec2::ZERO,
            };
            let aktywny = self.wym_pole.as_ref().map(|p| p.0 == i).unwrap_or(false);
            let odstep = matches!(w.cel, Cel::Odstep { .. } | Cel::Tylko);
            let st = Stroke::new(if aktywny { 1.8f32 } else { 1.2f32 }, if aktywny { Color32::from_rgb(255, 215, 0) } else if odstep { KOL_ODSTEPU } else { KOL });
            let (a2, b2) = (a + o, b + o);
            if o != Vec2::ZERO {
                let pr = o.normalized() * 4.0;
                painter.line_segment([a + o.normalized() * 3.0, a2 + pr], Stroke::new(1.0f32, st.color));
                painter.line_segment([b + o.normalized() * 3.0, b2 + pr], Stroke::new(1.0f32, st.color));
            }
            painter.line_segment([a2, b2], st);
            // groty
            let d = (b2 - a2).normalized();
            let bok = Vec2::new(-d.y, d.x);
            for (p, k) in [(a2, d), (b2, -d)] {
                painter.add(egui::Shape::convex_polygon(vec![p, p + k * 8.0 + bok * 3.0, p + k * 8.0 - bok * 3.0], st.color, Stroke::NONE));
            }
            // linia bez odsuniecia (odleglosc): liczba z boku linii, nie na niej
            let bok_l = if o == Vec2::ZERO { bok * 14.0 } else { o.normalized() * 10.0 };
            let srodek = a2 + (b2 - a2) * 0.5 + bok_l;
            pozycje.push(Some(srodek));
            if aktywny { continue; }
            let t = projekt::reguly::liczba((w.wartosc * 100.0).round() / 100.0);
            let g = painter.layout_no_wrap(t, egui::FontId::proportional(13.0), Color32::WHITE);
            let r = egui::Rect::from_center_size(srodek, g.size() + Vec2::new(8.0, 4.0));
            painter.rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(20, 22, 28, 220));
            if odstep { painter.rect_stroke(r, 3.0, Stroke::new(1.0f32, st.color)); }
            painter.galley(r.min + Vec2::new(4.0, 2.0), g, Color32::WHITE);
            if !pracuje && w.cel != Cel::Tylko && ui.interact(r, ui.id().with(("wymiar", i)), Sense::click()).clicked() { klik = Some(i); }
        }
        if let Some(i) = klik { self.wym_pole = Some((i, projekt::reguly::liczba(wym[i].wartosc), false)); }
        // pole aktywnego wymiaru
        let mut zatwierdz: Option<(usize, f64)> = None;
        let mut zamknij = false;
        if let Some((i, tx, fokus)) = &mut self.wym_pole {
            let Some(Some(poz)) = pozycje.get(*i).copied() else { return };
            egui::Area::new(egui::Id::new("pole_wymiaru")).fixed_pos(poz - Vec2::new(40.0, 11.0)).order(egui::Order::Foreground).show(ctx, |ui| {
                let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                let r = ui.add(egui::TextEdit::singleline(tx).desired_width(70.0));
                if !*fokus {
                    r.request_focus();
                    *fokus = true;
                    // caly tekst zaznaczony: pisanie zastepuje liczbe
                    if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), r.id) {
                        s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(tx.chars().count()))));
                        s.store(ui.ctx(), r.id);
                    }
                }
                if esc { zamknij = true; }
                if enter {
                    // odleglosc moze byc zerem albo ujemna (bryla pod plaszczyzna); wymiar - tylko dodatni
                    let dowolna = matches!(wym.get(*i).map(|w| &w.cel), Some(Cel::Odstep { .. }));
                    match tx.trim().replace(',', ".").parse::<f64>() { Ok(v) if v > 0.0 || dowolna => zatwierdz = Some((*i, v)), _ => zamknij = true }
                }
            });
        }
        if zamknij { self.wym_pole = None; }
        if let Some((i, v)) = zatwierdz {
            self.wym_pole = None;
            if (v - wym[i].wartosc).abs() > 1e-9 { self.zmien_wymiar(&wym[i], v); }
        }
    }

    fn zmien_wymiar(&mut self, w: &Wym, v: f64) {
        let tekst = self.tekst_biezacy();
        let l = projekt::reguly::liczba(v);
        match &w.cel {
            Cel::Szkic { nazwa, el, i } | Cel::Odcinek { nazwa, el, seg: i } => {
                let Some(mut s) = szkice::znajdz(&tekst, nazwa) else { return };
                let Some(e) = s.els.get(*el).cloned() else { return };
                s.els[*el] = match w.cel { Cel::Odcinek { .. } => dlugosc_odcinka(&e, *i, v), _ => { let mut e = e; e.ustaw(*i, v); e } };
                self.zmien_historie(szkice::podmien(&tekst, &s), format!("zmienił wymiar {nazwa} na {l} mm"));
            }
            // wprost w pliku (bez agenta, prosba 29.11); gdy wymiar wynika ze wzoru - podpowiedz na pasku bledow
            Cel::Bryla { nazwa, os } => match projekt::wymiar_bryly::zmien(&tekst, nazwa, *os, w.wartosc, v) {
                Ok((t, opis)) => self.zmien_historie(t, opis),
                Err(e) => self.bledy = vec![e],
            },
            // jak przeciagniecie bryly: krok `przesun` (sumowany z poprzednim przesunieciem tej bryly)
            Cel::Odstep { nazwa, kier } => {
                let d = v - w.wartosc;
                let r = [0, 1, 2].map(|i| { let x = kier[i] * d; if x.abs() < 1e-9 { 0.0 } else { (x * 10000.0).round() / 10000.0 } });
                self.zapisz_ruch(&nazwa.clone(), super::bryla::Ruch::Przesun(r));
            }
            Cel::Tylko => {}
        }
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn zmiana_dlugosci_odcinka_przesuwa_dalsze_punkty() {
        let e = El::Polilinia { start: [0.0, 0.0], seg: vec![Seg::Linia([10.0, 0.0]), Seg::Linia([10.0, 5.0])], zamknieta: false };
        let n = dlugosc_odcinka(&e, 0, 15.0);
        assert_eq!(n, El::Polilinia { start: [0.0, 0.0], seg: vec![Seg::Linia([15.0, 0.0]), Seg::Linia([15.0, 5.0])], zamknieta: false });
    }
}
