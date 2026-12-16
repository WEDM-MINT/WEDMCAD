//! Widok 3D: mysz (kolko = zoom, srodkowy = przesuw, prawy/Shift+srodkowy = obrot, lewy = notatka),
//! manipulator 3D, kostka widoku, rysowanie GL, teksty podkladu i znaczniki notatek.
use super::notatki::{kolor_stanu, znacznik};
use super::rysunek::{kursor_na_plaszczyznie, wspolrzedne_rysunku};
use super::*;
use projekt::ustawienia::Akcja as AkcjaPrzycisku;

/// Jaka czesc zaleglego obrotu kamera wykonuje w jednej klatce przy 60 kl/s (wiecej = szybciej dogania mysz).
const TLUMIENIE_OBROTU: f64 = 0.22;

impl App {
    /// Dzialanie z przycisku (manipulator, pozniej skroty). Zwraca true, gdy trzeba dopasowac widok.
    pub(super) fn wykonaj(&mut self, a: AkcjaPrzycisku, aspekt: f64) -> bool {
        let (yaw, pitch) = match a {
            AkcjaPrzycisku::Brak => return false,
            AkcjaPrzycisku::Dopasuj => return true,
            AkcjaPrzycisku::WidokPoczatkowy => (-50.0, 30.0),
            AkcjaPrzycisku::Gora => (-90.0, 90.0),
            AkcjaPrzycisku::Dol => (-90.0, -90.0),
            AkcjaPrzycisku::Przod => (-90.0, 0.0),
            AkcjaPrzycisku::Tyl => (90.0, 0.0),
            AkcjaPrzycisku::Lewo => (180.0, 0.0),
            AkcjaPrzycisku::Prawo => (0.0, 0.0),
        };
        self.animuj_do(f64::to_radians(yaw), f64::to_radians(pitch), aspekt);
        false
    }

    /// Oddalanie konczy sie, gdy linie co 1 mm bylyby blizej niz `MIN_PX_NA_MM` - chyba ze model albo rysunek
    /// jest wiekszy (wtedy granica pozwala go pokazac w calosci).
    fn maks_wysokosc(&self, wys_px: f64) -> f64 {
        let mut maks = wys_px / crate::plyta::MIN_PX_NA_MM;
        for (mn, mx) in [self.model_obw, self.obw_podkladu()].into_iter().flatten() {
            let r = (0..3).map(|i| mx[i] - mn[i]).fold(0.0, f64::max);
            maks = maks.max(r * 1.6);
        }
        maks
    }

    fn ogranicz_oddalenie(&mut self, wys_px: f64) {
        let maks = self.maks_wysokosc(wys_px);
        let w = self.kamera.wys_widoku();
        if w > maks && w > 0.0 {
            // oddalenie od kursora juz przesunelo cel - tu tylko przycinamy skale
            self.kamera.odl *= maks / w;
        }
    }

    pub(super) fn widok_3d(&mut self, ctx: &egui::Context, mut dopasuj_co: Option<&'static str>, dop_po_skali: bool) {
        let mut aspekt = 1.0;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(TLO)).show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            aspekt = (rect.width() / rect.height().max(1.0)) as f64;
            self.aspekt = aspekt;
            let wys = rect.height() as f64;
            let ndc_z = |p: Pos2| ((p.x - rect.center().x) as f64 / (rect.width() as f64 / 2.0), -((p.y - rect.center().y) as f64) / (rect.height() as f64 / 2.0));

            // ruchy myszy
            let shift = ui.input(|i| i.modifiers.shift);
            if resp.dragged_by(egui::PointerButton::Middle) {
                let d = resp.drag_delta();
                if shift { self.obrot_zalegly.0 += d.x as f64; self.obrot_zalegly.1 += d.y as f64; } else { self.kamera.przesun(d.x as f64, d.y as f64, wys); }
            } else if resp.dragged_by(egui::PointerButton::Secondary) {
                let d = resp.drag_delta();
                self.obrot_zalegly.0 += d.x as f64;
                self.obrot_zalegly.1 += d.y as f64;
            }
            if resp.double_clicked_by(egui::PointerButton::Middle) { dopasuj_co = Some("wszystko"); }
            // manipulator 3D (SpaceMouse): dziala, gdy okno ma fokus
            if let Some(m) = self.manip.clone() {
                let fokus = ui.input(|i| i.focused);
                let (ruch, nowe) = {
                    let mut st = m.lock().unwrap_or_else(|e| e.into_inner());
                    (crate::manipulator_ruch::ruch(&st), std::mem::take(&mut st.nowe))
                };
                // przyciski: dzialanie z ustawien
                for n in nowe.into_iter().filter(|_| fokus) {
                    if self.wykonaj(self.ustawienia.przycisk(n), aspekt) { dopasuj_co = Some("wszystko"); }
                }
                match ruch {
                    Some(v) if fokus => {
                        self.anim = None;
                        let r = self.ruch_m.get_or_insert_with(|| crate::manipulator_ruch::Ruch::nowy(&self.kamera, self.model_obw, aspekt));
                        let h = self.kamera.wys_widoku();
                        r.krok(&mut self.kamera, v, h);
                        ui.ctx().request_repaint();
                    }
                    _ => self.ruch_m = None,
                }
            }
            let mut ndc_kursor = None;
            if let Some(pos) = resp.hover_pos() {
                ndc_kursor = Some(ndc_z(pos));
                let scroll = ui.input(|i| i.raw_scroll_delta.y);
                if scroll != 0.0 {
                    let mut wsp = (-(scroll as f64) * 0.0015).exp();
                    if wsp > 1.0 { wsp = wsp.min((self.maks_wysokosc(wys) / self.kamera.wys_widoku()).max(1.0)); } // granica oddalania
                    if wsp != 1.0 { self.kamera.zoom(ndc_z(pos), aspekt, wsp); }
                }
            }
            self.rect_widoku = Some(rect);
            self.zaznacz_mysza(ui, &resp, rect, aspekt);
            self.spacja(ui, aspekt);
            self.kursor = ndc_kursor.and_then(|n| kursor_na_plaszczyznie(&self.kamera, n, aspekt, self.plaszcz)).map(|w| wspolrzedne_rysunku(self.plaszcz, w));


            // widok z pierwszego dopasowania
            if !self.dopasowano && self.model_gotowy && self.rx_podklad.is_none() && (self.model_obw.is_some() || self.podklad.is_some() || self.sciezka.is_some()) {
                self.dopasowano = true;
                dopasuj_co = Some("wszystko");
            }
            if dop_po_skali { dopasuj_co = Some("podklad"); }
            if let Some(co) = dopasuj_co {
                self.dopasuj(co, aspekt);
                if self.miniatura { self.kamera.odl *= 0.72; } // miniatura: model wiekszy w kadrze
                if let Some(k) = self.kamera_start.take() { self.kamera.cel = [k[0], k[1], k[2]]; self.kamera.odl = k[3]; }
            }

            // GL
            let (vp, rot) = self.kamera.macierze(aspekt);
            let eye = self.kamera.oko();
            let widoczne: Arc<Vec<bool>> = Arc::new(self.podklad.as_ref().map(|p| p.warstwy.iter().map(|w| w.widoczna).collect()).unwrap_or_default());
            self.ogranicz_oddalenie(rect.height() as f64);
            let drobna = true;
            // przekroj: plaszczyzna wzgledem oka (wspolrzedne w GL sa liczone od oka)
            let ciecie = self.ciecie().map(|(n, d)| ([n[0] as f32, n[1] as f32, n[2] as f32], (d - crate::wektor::dot(n, eye)) as f32));
            super::wybor::ustaw_ciecie(self.ciecie());
            self.obrazy_klatka(ui.ctx());
            let obrazy = self.obrazy_do_rysowania();
            let gpu = self.gpu.clone();
            let pend = self.pending.clone();
            let blad = self.blad_gl.clone();
            let cb = egui_glow::CallbackFn::new(move |_info, painter| {
                let gl = painter.gl();
                let mut g = gpu.lock().unwrap_or_else(|e| e.into_inner());
                if g.is_none() {
                    match Gpu::nowy(gl) {
                        Ok(x) => *g = Some(x),
                        Err(e) => { *blad.lock().unwrap_or_else(|e| e.into_inner()) = Some(e); return; }
                    }
                }
                let g = g.as_mut().unwrap();
                let s = std::mem::take(&mut *pend.lock().unwrap_or_else(|e| e.into_inner()));
                g.wgraj(gl, s);
                g.rysuj(gl, &vp, &rot, eye, &widoczne, true, true, drobna, ciecie, &obrazy);
            });
            ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });

            // nakladki: teksty podkladu
            let painter = ui.painter_at(rect);
            if let Some(p) = &self.podklad {
                let mut narysowano = 0;
                for t in &self.teksty {
                    if narysowano > 1500 { break; }
                    if !p.warstwy.get(t.warstwa).map(|w| w.widoczna).unwrap_or(true) { continue; }
                    let (nx, ny, z) = match self.kamera.rzutuj(t.poz, aspekt) { Some(v) => v, None => continue };
                    let ppu = self.kamera.px_na_jedn(z, wys);
                    let px = t.wys * ppu;
                    if px < 5.0 || px > 500.0 { continue; }
                    let s = Pos2::new(rect.center().x + (nx * rect.width() as f64 / 2.0) as f32, rect.center().y - (ny * rect.height() as f64 / 2.0) as f32);
                    if !rect.expand(px as f32 * 4.0).contains(s) { continue; }
                    let p2 = [t.poz[0] + t.kier[0] * t.wys, t.poz[1] + t.kier[1] * t.wys, t.poz[2] + t.kier[2] * t.wys];
                    let kat = match self.kamera.rzutuj(p2, aspekt) {
                        Some((qx, qy, _)) => {
                            let (dx, dy) = ((qx - nx) * rect.width() as f64 / 2.0, -(qy - ny) * rect.height() as f64 / 2.0);
                            if dx.hypot(dy) < 1e-6 { 0.0 } else { dy.atan2(dx) as f32 }
                        }
                        None => 0.0,
                    };
                    let kol = Color32::from_rgb(t.kolor[0], t.kolor[1], t.kolor[2]);
                    let galley = painter.layout_no_wrap(t.tekst.replace('\n', " "), FontId::proportional((px * 1.15) as f32), kol);
                    let (dx, dy) = (kat.cos(), kat.sin());
                    let (ux, uy) = (kat.sin(), -kat.cos());
                    let w = galley.size().x;
                    let h = galley.size().y;
                    let lewy_gorny = Pos2::new(s.x + ux * 0.8 * h - dx * w * t.wyr as f32 / 2.0, s.y + uy * 0.8 * h - dy * w * t.wyr as f32 / 2.0);
                    painter.add(egui::epaint::TextShape::new(lewy_gorny, galley, kol).with_angle(kat));
                    narysowano += 1;
                }
            }
            self.zaznacz_z_opcji(rect, aspekt);
            self.wykonaj_z_opcji();
            self.obsluz_bryle(ui, &resp, rect);
            self.rysuj_zaznaczenie(&painter, rect, aspekt);
            self.rysuj_robocza(&painter, rect);
            self.rysuj_mysza(ui, &resp, rect, aspekt);
            let ctx_k = ui.ctx().clone();
            self.obsluz_szkic(&ctx_k, ui, &resp, rect, aspekt);
            self.obsluz_szkic_uchwyty(ui, &resp, rect);
            self.obsluz_wymiary(&ctx_k, ui, rect);
            // miarka po rysowaniu GL (inaczej model przykrywa jej linie)
            self.obsluz_miarke(ui, &resp, rect, aspekt);
            self.obsluz_obrazy(ui, &resp, rect);
            self.obszary_podswietl(ui, &resp, rect);
            self.obsluz_ramke(ui, &resp, rect, aspekt);
            self.obsluz_krawedz(ui, rect);
            self.obsluz_sciane(ui, rect);
            self.obsluz_przekroj(ui, rect);
            self.pasek_ukrytych(ui.ctx(), rect);
            self.menu_plyty(ui.ctx(), rect);
            // znaczniki notatek
            for n in &self.notatki.notatki {
                if let Some((nx, ny, _)) = self.kamera.rzutuj(n.punkt, aspekt) {
                    let s = Pos2::new(rect.center().x + (nx * rect.width() as f64 / 2.0) as f32, rect.center().y - (ny * rect.height() as f64 / 2.0) as f32);
                    znacznik(&painter, s, &n.nr.to_string(), kolor_stanu(&n.stan));
                }
            }
            if let Some(sz) = &self.szkic {
                if let Some((nx, ny, _)) = self.kamera.rzutuj(sz.punkt, aspekt) {
                    let s = Pos2::new(rect.center().x + (nx * rect.width() as f64 / 2.0) as f32, rect.center().y - (ny * rect.height() as f64 / 2.0) as f32);
                    znacznik(&painter, s, &self.notatki.nastepny_nr().to_string(), Color32::from_rgb(240, 150, 60));
                    if let Some(sz) = &mut self.szkic { sz.ekran = s; }
                }
            }
            // kostka widoku
            match if self.miniatura { None } else { kostka(ui, rect, &self.kamera) } {
                Some(Akcja::Obrot(d)) => { self.anim = None; self.obrot_zalegly.0 += d.x as f64; self.obrot_zalegly.1 += d.y as f64; }
                Some(Akcja::Widok(k)) => {
                    let d = [k[0] as f64, k[1] as f64, k[2] as f64];
                    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let pitch = (d[2] / l).asin();
                    let yaw = if d[0] == 0.0 && d[1] == 0.0 {
                        // gora/dol: zostaw obrot najblizszy obecnemu (co 90 stopni)
                        let c = std::f64::consts::FRAC_PI_2;
                        (self.kamera.yaw / c).round() * c
                    } else { d[1].atan2(d[0]) };
                    self.animuj_do(yaw, pitch, aspekt);
                }
                Some(Akcja::Strzalka(s)) => {
                    let c = std::f64::consts::FRAC_PI_2;
                    let (mut yaw, mut pitch) = ((self.kamera.yaw / c).round() * c, (self.kamera.pitch / c).round() * c);
                    match s {
                        Kierunek::Lewo => yaw -= c,
                        Kierunek::Prawo => yaw += c,
                        Kierunek::Gora => pitch += c,
                        Kierunek::Dol => pitch -= c,
                    }
                    if pitch > c + 1e-9 { pitch = std::f64::consts::PI - pitch; yaw += std::f64::consts::PI; }
                    if pitch < -c - 1e-9 { pitch = -std::f64::consts::PI - pitch; yaw += std::f64::consts::PI; }
                    self.animuj_do(yaw, pitch, aspekt);
                }
                Some(Akcja::Dom) => { let (y, p) = ((-50f64).to_radians(), 30f64.to_radians()); self.animuj_do(y, p, aspekt); }
                None => {}
            }
            // obrot wygladzony jak w Tinkercadzie (three.js OrbitControls z tlumieniem): ruch myszy trafia do
            // "zaleglego" obrotu, kamera co klatke wykonuje jego czesc - plynny poczatek i wyhamowanie po puszczeniu
            let (zx, zy) = self.obrot_zalegly;
            if zx.abs() > 0.05 || zy.abs() > 0.05 {
                let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.1) as f64;
                let czesc = 1.0 - (1.0 - TLUMIENIE_OBROTU).powf(dt * 60.0);
                self.kamera.obroc(zx * czesc, zy * czesc);
                self.obrot_zalegly = (zx * (1.0 - czesc), zy * (1.0 - czesc));
                ui.ctx().request_repaint();
            } else if zx != 0.0 || zy != 0.0 {
                self.kamera.obroc(zx, zy);
                self.obrot_zalegly = (0.0, 0.0);
            }
            if let Some((a, b, t0)) = self.anim {
                let x = (t0.elapsed().as_secs_f64() / 0.35).min(1.0);
                let e = x * x * (3.0 - 2.0 * x);
                let v: Vec<f64> = (0..6).map(|i| a[i] + (b[i] - a[i]) * e).collect();
                self.kamera.yaw = v[0]; self.kamera.pitch = v[1]; self.kamera.cel = [v[2], v[3], v[4]]; self.kamera.odl = v[5];
                if x >= 1.0 { self.anim = None; } else { ui.ctx().request_repaint(); }
            }
        });
    }
}
