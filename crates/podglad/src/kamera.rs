//! Kamera orbitalna (os Z do gory), rzut perspektywiczny lub rownolegly.
pub use crate::wektor::V3;
use crate::wektor::{cross, dot, nrm, sub};

const T: f64 = 0.36397023426620234; // tan(20 stopni): pionowe pole widzenia 40 stopni


#[derive(Clone, Debug)]
pub struct Kamera {
    pub cel: V3,
    pub odl: f64,
    /// radiany; 0 = oko po stronie +X, -90 stopni = po stronie -Y (widok z przodu)
    pub yaw: f64,
    pub pitch: f64,
    pub persp: bool,
    /// promien calej sceny - do plaszczyzn odciecia
    pub promien_sceny: f64,
}

impl Kamera {
    pub fn nowa() -> Self {
        let mut k = Kamera { cel: [0.0; 3], odl: 100.0, yaw: 0.0, pitch: 0.0, persp: true, promien_sceny: 100.0 };
        k.widok_izo();
        k
    }
    pub fn widok_izo(&mut self) { self.yaw = (-50f64).to_radians(); self.pitch = 30f64.to_radians(); }
    pub fn widok(&mut self, nazwa: &str) {
        let (y, p) = match nazwa {
            "gora" => (-90.0, 90.0),
            "dol" => (-90.0, -90.0),
            "przod" => (-90.0, 0.0),
            "tyl" => (90.0, 0.0),
            "lewy" => (180.0, 0.0),
            "prawy" => (0.0, 0.0),
            _ => { self.widok_izo(); return; }
        };
        self.yaw = f64::to_radians(y);
        self.pitch = f64::to_radians(p);
    }
    fn pitch_ogr(&self) -> f64 { self.pitch.clamp(-89.99f64.to_radians(), 89.99f64.to_radians()) }
    /// (prawo, gora, przod) - przod to kierunek patrzenia
    pub fn baza(&self) -> (V3, V3, V3) {
        let p = self.pitch_ogr();
        let d = [p.cos() * self.yaw.cos(), p.cos() * self.yaw.sin(), p.sin()]; // od celu do oka
        let przod = [-d[0], -d[1], -d[2]];
        let prawo = nrm(cross(przod, [0., 0., 1.]));
        let gora = cross(prawo, przod);
        (prawo, gora, przod)
    }
    pub fn oko(&self) -> V3 {
        let (_, _, f) = self.baza();
        [self.cel[0] - f[0] * self.odl, self.cel[1] - f[1] * self.odl, self.cel[2] - f[2] * self.odl]
    }
    fn zakres(&self) -> (f64, f64) {
        let blisko = (self.odl * 0.01).max(1e-9);
        let daleko = self.odl * 10.0 + (2.0 * self.promien_sceny).min(self.odl * 1000.0);
        (blisko, daleko)
    }

    /// Macierz rzutu * obrotu widoku (kolumnowa, dla GL; bez przesuniecia - oko w poczatku) i macierz obrotu 3x3 dla normalnych.
    pub fn macierze(&self, aspekt: f64) -> ([f32; 16], [f32; 9]) {
        let (r, u, f) = self.baza();
        // widok: wiersze = prawo, gora, -przod
        let w = [[r[0], r[1], r[2]], [u[0], u[1], u[2]], [-f[0], -f[1], -f[2]]];
        let (n, fa) = self.zakres();
        let mut p = [[0.0f64; 4]; 4];
        if self.persp {
            let (sy, sx) = (1.0 / T, 1.0 / (T * aspekt));
            p[0][0] = sx; p[1][1] = sy;
            p[2][2] = -(fa + n) / (fa - n); p[2][3] = -2.0 * fa * n / (fa - n);
            p[3][2] = -1.0;
        } else {
            let (hh, hw) = (self.odl * T, self.odl * T * aspekt);
            let dal = fa;
            p[0][0] = 1.0 / hw; p[1][1] = 1.0 / hh;
            p[2][2] = -1.0 / dal; p[3][3] = 1.0;
        }
        // vp = p * [w 0; 0 1]
        let mut vp = [[0.0f64; 4]; 4];
        for i in 0..4 { for j in 0..3 { for k in 0..3 { vp[i][j] += p[i][k] * w[k][j]; } } vp[i][3] = p[i][3]; }
        let mut gl = [0f32; 16];
        for c in 0..4 { for rr in 0..4 { gl[c * 4 + rr] = vp[rr][c] as f32; } }
        let mut rot = [0f32; 9];
        for c in 0..3 { for rr in 0..3 { rot[c * 3 + rr] = w[rr][c] as f32; } }
        (gl, rot)
    }

    /// Promien przez punkt ekranu (ndc: x w prawo, y w gore, -1..1): (poczatek, kierunek).
    pub fn promien(&self, ndc: (f64, f64), aspekt: f64) -> (V3, V3) {
        let (r, u, f) = self.baza();
        let o = self.oko();
        if self.persp {
            let d = [
                f[0] + ndc.0 * T * aspekt * r[0] + ndc.1 * T * u[0],
                f[1] + ndc.0 * T * aspekt * r[1] + ndc.1 * T * u[1],
                f[2] + ndc.0 * T * aspekt * r[2] + ndc.1 * T * u[2],
            ];
            (o, nrm(d))
        } else {
            let (hw, hh) = (self.odl * T * aspekt, self.odl * T);
            ([o[0] + ndc.0 * hw * r[0] + ndc.1 * hh * u[0], o[1] + ndc.0 * hw * r[1] + ndc.1 * hh * u[1], o[2] + ndc.0 * hw * r[2] + ndc.1 * hh * u[2]], f)
        }
    }

    /// Rzutuje punkt swiata na ndc (x,y) i glebokosc wzdluz kierunku patrzenia; None gdy za kamera.
    pub fn rzutuj(&self, p: V3, aspekt: f64) -> Option<(f64, f64, f64)> {
        let (r, u, f) = self.baza();
        let d = sub(p, self.oko());
        let (x, y, z) = (dot(d, r), dot(d, u), dot(d, f));
        if self.persp {
            if z <= self.odl * 0.005 { return None; }
            Some((x / (z * T * aspekt), y / (z * T), z))
        } else {
            Some((x / (self.odl * T * aspekt), y / (self.odl * T), z))
        }
    }

    /// Piksele ekranu na jednostke swiata w punkcie o glebokosci z.
    pub fn px_na_jedn(&self, z: f64, wys_px: f64) -> f64 {
        let h = if self.persp { z.max(1e-12) * T * 2.0 } else { self.odl * T * 2.0 };
        wys_px / h
    }

    /// Wysokosc widoku w jednostkach swiata (rzut rownolegly).
    pub fn wys_widoku(&self) -> f64 { 2.0 * self.odl * T }

    pub fn obroc(&mut self, dx_px: f64, dy_px: f64) {
        self.yaw -= dx_px * 0.008;
        self.pitch = (self.pitch + dy_px * 0.008).clamp(-89.99f64.to_radians(), 89.99f64.to_radians());
    }

    pub fn przesun(&mut self, dx_px: f64, dy_px: f64, wys_px: f64) {
        let (r, u, _) = self.baza();
        let w = 2.0 * self.odl * T / wys_px.max(1.0);
        for i in 0..3 { self.cel[i] += (-dx_px * r[i] + dy_px * u[i]) * w; }
    }

    /// Zoom do kursora: punkt pod kursorem na plaszczyznie przechodzacej przez cel zostaje w miejscu.
    pub fn zoom(&mut self, ndc: (f64, f64), aspekt: f64, wsp: f64) {
        let (r, u, f) = self.baza();
        let (hw, hh) = (self.odl * T * aspekt, self.odl * T);
        let (px, py) = (ndc.0 * hw, ndc.1 * hh); // przesuniecie na plaszczyznie celu (dla perspektywy dokladnie, bo plaszczyzna celu)
        let _ = f;
        let nowa = (self.odl * wsp).clamp(1e-9, 1e14);
        let k = 1.0 - nowa / self.odl;
        for i in 0..3 { self.cel[i] += (px * r[i] + py * u[i]) * k; }
        self.odl = nowa;
    }

    /// Dopasowuje widok do prostopadloscianu.
    pub fn dopasuj(&mut self, mn: V3, mx: V3, aspekt: f64) {
        let c = [(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, (mn[2] + mx[2]) / 2.0];
        let (r, u, f) = self.baza();
        let (mut hx, mut hy, mut hz) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..8 {
            let p = [if i & 1 == 0 { mn[0] } else { mx[0] }, if i & 2 == 0 { mn[1] } else { mx[1] }, if i & 4 == 0 { mn[2] } else { mx[2] }];
            let d = sub(p, c);
            hx = hx.max(dot(d, r).abs());
            hy = hy.max(dot(d, u).abs());
            hz = hz.max(dot(d, f).abs());
        }
        let rozmiar = hx.max(hy).max(hz).max(1e-6);
        let (hx, hy) = (hx.max(rozmiar * 1e-3), hy.max(rozmiar * 1e-3));
        let mut odl = (hy / T).max(hx / (T * aspekt)) * 1.2;
        if self.persp { odl += hz; } // najblizsza sciana obwiedni tez musi sie zmiescic
        self.cel = c;
        self.odl = odl.max(1e-9);
        self.promien_sceny = (hx * hx + hy * hy + hz * hz).sqrt();
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    fn bliski(a: f64, b: f64) -> bool { (a - b).abs() < 1e-6 }

    #[test]
    fn widok_z_gory_x_w_prawo_y_do_gory() {
        let mut k = Kamera::nowa();
        k.widok("gora");
        let (r, u, f) = k.baza();
        assert!(bliski(r[0], 1.0) && bliski(u[1], 1.0) && f[2] < -0.99, "{r:?} {u:?} {f:?}");
    }

    #[test]
    fn widok_z_przodu_x_w_prawo_z_do_gory() {
        let mut k = Kamera::nowa();
        k.widok("przod");
        let (r, u, f) = k.baza();
        assert!(bliski(r[0], 1.0) && bliski(u[2], 1.0) && f[1] > 0.99, "{r:?} {u:?} {f:?}");
    }

    #[test]
    fn promien_i_rzutowanie_zgodne() {
        for persp in [true, false] {
            let mut k = Kamera::nowa();
            k.persp = persp;
            k.cel = [10.0, -5.0, 3.0];
            k.odl = 40.0;
            let asp = 1.6;
            let (o, d) = k.promien((0.3, -0.4), asp);
            let p = [o[0] + d[0] * 55.0, o[1] + d[1] * 55.0, o[2] + d[2] * 55.0];
            let (x, y, _) = k.rzutuj(p, asp).unwrap();
            assert!(bliski(x, 0.3) && bliski(y, -0.4), "{persp} {x} {y}");
        }
    }

    #[test]
    fn zoom_do_kursora_zostawia_punkt_w_miejscu() {
        for persp in [true, false] {
            let mut k = Kamera::nowa();
            k.persp = persp;
            k.cel = [1000.0, 2000.0, 0.0];
            k.odl = 300.0;
            let asp = 1.5;
            let ndc = (0.5, 0.25);
            // punkt na plaszczyznie celu (prostopadlej do kierunku patrzenia) pod kursorem
            let (r, u, _) = k.baza();
            let (hw, hh) = (k.odl * T * asp, k.odl * T);
            let p = [k.cel[0] + ndc.0 * hw * r[0] + ndc.1 * hh * u[0], k.cel[1] + ndc.0 * hw * r[1] + ndc.1 * hh * u[1], k.cel[2] + ndc.0 * hw * r[2] + ndc.1 * hh * u[2]];
            let (x0, y0, _) = k.rzutuj(p, asp).unwrap();
            assert!(bliski(x0, ndc.0) && bliski(y0, ndc.1));
            k.zoom(ndc, asp, 0.5);
            let (x1, y1, _) = k.rzutuj(p, asp).unwrap();
            assert!(bliski(x1, ndc.0) && bliski(y1, ndc.1), "{persp}: {x1} {y1}");
            assert!(bliski(k.odl, 150.0));
        }
    }

    #[test]
    fn dopasuj_mieści_cale_pudelko() {
        for persp in [true, false] {
            let mut k = Kamera::nowa();
            k.persp = persp;
            let (mn, mx) = ([0.0, 0.0, 0.0], [4000.0, 1500.0, 3000.0]);
            k.dopasuj(mn, mx, 1.6);
            for i in 0..8 {
                let p = [if i & 1 == 0 { mn[0] } else { mx[0] }, if i & 2 == 0 { mn[1] } else { mx[1] }, if i & 4 == 0 { mn[2] } else { mx[2] }];
                let (x, y, _) = k.rzutuj(p, 1.6).unwrap();
                assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "{persp}: {x} {y}");
            }
        }
    }
}
