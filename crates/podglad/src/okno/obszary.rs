//! Powierzchnie z rysunku (prosba 01.12: "podczytywane rysunki maja byc automatycznie zamieniane w powierzchnie gotowe
//! do wyciagniecia"). Zamkniete obszary wykrywa `projekt::kontury` w tle po wczytaniu obrazu. Kursor nad rysunkiem
//! podswietla obszar, klik zamienia go w szkic (obrys + otwory) na plaszczyznie rysunku i zaznacza go - strzalka
//! wyciagania jest od razu. Do pliku trafia tylko klikniety obszar (rysunek ma tez linie wymiarowe, ramki, tabelki).
use super::*;
use projekt::kontury::{Kontur, Obszary};
use projekt::obrazy::{Obraz, Ulozenie};

const NIEBIESKI: Color32 = Color32::from_rgb(0, 200, 255);

/// Jasnosc pikseli (przezroczyste = biale) i wykrycie obszarow.
pub(super) fn wykryj(img: &image::RgbaImage) -> Obszary {
    let (j, w, h) = projekt::kontury::jasnosc(img);
    projekt::kontury::wykryj(&j, w, h)
}

/// Krok zaokraglenia wymiarow [mm]: najmniejszy z 0,01 / 0,02 / 0,05 / 0,1 / 0,2 / 0,5 / 1... nie mniejszy niz piksel rysunku.
fn krok(mm_na_px: f64) -> f64 {
    let mut k = 0.01;
    loop {
        for m in [1.0, 2.0, 5.0] { if k * m >= mm_na_px { return k * m; } }
        k *= 10.0;
    }
}

/// Co zamienic w szkic: zamkniete pole (z otworami) albo sylwetke calej postaci.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cel { Obszar(usize), Sylwetka(usize) }

/// Obrys i otwory celu.
fn kontury(obs: &Obszary, c: Cel) -> Option<(&Kontur, &[Kontur])> {
    match c {
        Cel::Obszar(k) => obs.lista.get(k).map(|o| (&o.obrys, o.otwory.as_slice())),
        Cel::Sylwetka(k) => obs.sylwetki.get(k).map(|o| (o, &[][..])),
    }
}

impl App {
    /// Obraz i cel pod kursorem: Ctrl = sylwetka; bez Ctrl zamkniete pole, a gdy go nie ma - sylwetka.
    pub(super) fn obszar_pod(&self, rect: egui::Rect, p: Pos2, ctrl: bool) -> Option<(usize, Cel)> {
        let i = self.obraz_pod(rect, p)?;
        let ob = self.obrazy.lista.obrazy.get(i)?;
        let sc = self.sciezka.as_ref()?;
        let obs = self.obrazy.obszary.get(&super::obrazy::klucz(sc, ob))?;
        let w = self.na_plaszczyznie_obrazu(rect, p, ob)?;
        let (fx, fy) = ulamki(ob, w);
        let q = [fx * obs.szer as f64, fy * obs.wys as f64];
        let pole = if ctrl { None } else { obs.pod(q).map(Cel::Obszar) };
        pole.or_else(|| obs.sylwetka_pod(q).map(Cel::Sylwetka)).map(|c| (i, c))
    }

    /// Punkty konturu w ukladzie modelu (okrag jako wielokat - do rysowania).
    fn kontur_swiat(ob: &Obraz, obs: &Obszary, k: &Kontur) -> Vec<[f64; 3]> {
        let (w, h) = (obs.szer as f64, obs.wys as f64);
        match k.okrag {
            Some((c, r)) => (0..48).map(|i| { let a = i as f64 * std::f64::consts::TAU / 48.0; ob.punkt((c[0] + r * a.cos()) / w, (c[1] + r * a.sin()) / h) }).collect(),
            None => k.punkty.iter().map(|q| ob.punkt(q[0] / w, q[1] / h)).collect(),
        }
    }

    /// Podswietlenie obszaru pod kursorem (bez narzedzia, bez przesuwania).
    pub(super) fn obszary_podswietl(&self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect) {
        if self.rys.is_some() || self.miarka.is_some() || self.obrazy.przesuwany() || self.nad_uchwytem || self.nad_uch_szkicu { return; }
        let Some(p) = resp.hover_pos() else { return };
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let Some((i, cel)) = self.obszar_pod(rect, p, ctrl) else { return };
        let (Some(sc), Some(ob)) = (&self.sciezka, self.obrazy.lista.obrazy.get(i)) else { return };
        let Some(obs) = self.obrazy.obszary.get(&super::obrazy::klucz(sc, ob)) else { return };
        let Some((obrys, otwory)) = kontury(obs, cel) else { return };
        let malarz = ui.painter_at(rect);
        for kon in std::iter::once(obrys).chain(otwory.iter()) {
            let pk: Vec<Pos2> = Self::kontur_swiat(ob, obs, kon).into_iter().filter_map(|w| self.ekran(rect, w)).collect();
            if pk.len() > 2 { malarz.add(egui::Shape::closed_line(pk, Stroke::new(2.5f32, NIEBIESKI))); }
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        // opis w rogu widoku, nie przy kursorze: dymek chodzacy za mysza zaslanial rysunek (#24, 2026-12-16)
        if self.zazn.is_empty() && self.bryla_zazn.is_none() && self.szkic_zazn.is_empty() && self.kawalki_zazn.is_empty() {
            super::pasek_dolny::napis(&malarz, rect, match cel { Cel::Obszar(_) => "Klik: to pole jako powierzchnia do wyciągnięcia   Ctrl+klik: cała postać", Cel::Sylwetka(_) => "Klik: cała postać jako powierzchnia do wyciągnięcia" });
        }
    }

    /// Szkic z obszaru albo sylwetki rysunku `i` (na plaszczyznie rysunku), zaznaczony. Taki sam szkic juz jest - tylko zaznacza.
    pub(super) fn szkic_z_obszaru(&mut self, i: usize, cel: Cel) {
        let (Some(sc), Some(ob)) = (self.sciezka.clone(), self.obrazy.lista.obrazy.get(i).cloned()) else { return };
        let Some(obs) = self.obrazy.obszary.get(&super::obrazy::klucz(&sc, &ob)).cloned() else { return };
        let Some((obrys, otwory)) = kontury(&obs, cel) else { return };
        let prefiks = if matches!(cel, Cel::Sylwetka(_)) { "sylwetka" } else { "obrys" };
        self.zapisz_kontury(&ob, [obs.szer, obs.wys], &[(obrys, otwory)], prefiks, "obszar");
    }

    /// "Linie jako powierzchnia": wszystkie kreski rysunku `i` (pogrubione do `linie_mm`) jako jeden szkic `linieN`.
    pub(super) fn linie_obrazu(&mut self, i: usize) {
        let (Some(sc), Some(ob)) = (self.sciezka.clone(), self.obrazy.lista.obrazy.get(i).cloned()) else { return };
        let img = match ob.plik_rastra(&sc).and_then(|p| image::open(&p).map_err(|e| format!("{}: {e}", ob.plik))) {
            Ok(i) => if i.width().max(i.height()) > 4096 { i.thumbnail(4096, 4096) } else { i },
            Err(e) => { self.bledy = vec![e]; return; }
        };
        let (j, pw, ph) = projekt::kontury::jasnosc(&img.to_rgba8());
        let mm_px = ob.szer / pw as f64;
        let r = (self.obrazy.linie_mm / mm_px / 2.0).round().max(0.0) as usize;
        let l = projekt::linie::linie(&j, pw, ph, r);
        if l.is_empty() { self.bledy = vec![format!("{}: na rysunku nie ma kresek", ob.plik)]; return; }
        let grupy: Vec<(&Kontur, &[Kontur])> = l.iter().map(|(o, h)| (o, h.as_slice())).collect();
        self.zapisz_kontury(&ob, [pw, ph], &grupy, "linie", "linie");
    }

    /// Szkic z konturow rysunku (piksele rastra `px`) na plaszczyznie rysunku, zaznaczony; taki sam juz jest - tylko zaznacza.
    fn zapisz_kontury(&mut self, ob: &Obraz, px: [u32; 2], grupy: &[(&Kontur, &[Kontur])], prefiks: &str, co: &str) {
        let Some(&(obrys0, _)) = grupy.first() else { return };
        let pl = match ob.ulozenie { Ulozenie::Plasko => super::rysowanie::Plaszcz::osiowa(2, ob.srodek[2]), Ulozenie::Przod => super::rysowanie::Plaszcz::osiowa(1, ob.srodek[1]), Ulozenie::Bok => super::rysowanie::Plaszcz::osiowa(0, ob.srodek[0]) };
        // wymiary zaokraglone wzgledem pierwszego wierzcholka obrysu: 79,96 -> 80, polozenie na rysunku zostaje
        let mm_px = ob.szer / px[0] as f64;
        // linie: bez zaokraglania (kreski leza blisko siebie, przeskoczylyby sie); pola: wymiary okragle (79,96 -> 80)
        let s = if prefiks == "linie" { 0.001 } else { krok(mm_px) };
        let (w, h) = (px[0] as f64, px[1] as f64);
        let lok = |q: [f64; 2]| pl.lokal(ob.punkt(q[0] / w, q[1] / h));
        let p0 = lok(obrys0.okrag.map(|(c, _)| c).unwrap_or(obrys0.punkty[0]));
        let zaok = |v: f64, b: f64| b + ((v - b) / s).round() * s;
        let pt = |q: [f64; 2]| { let l = lok(q); format!("{},{}", liczba(zaok(l[0], p0[0])), liczba(zaok(l[1], p0[1]))) };
        let el = |kon: &Kontur| match kon.okrag {
            Some((c, r)) => format!("okrag {} d={}", pt(c), liczba(((2.0 * r * mm_px) / s).round() * s)),
            None => {
                let mut v: Vec<String> = kon.punkty.iter().map(|q| pt(*q)).collect();
                v.dedup();
                if v.len() > 1 && v.first() == v.last() { v.pop(); }
                if v.len() < 3 { return String::new(); }
                format!("polilinia {} zamknieta", v.join(" "))
            }
        };
        let tresc = grupy.iter().flat_map(|(o, h)| std::iter::once(*o).chain(h.iter())).map(el).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        let cialo = format!("na {}: {tresc}", pl.na);
        let baza = self.proba.as_ref().map(|p| p.tekst.clone()).unwrap_or_else(|| self.tekst_modelu.clone());
        if let Some(n) = baza.lines().find_map(|l| l.trim().strip_prefix("szkic ").and_then(|r| r.split_once(' ')).filter(|(_, r)| r.trim() == cialo).map(|(n, _)| n.to_string())) {
            self.szkic_zazn = vec![n];
            return;
        }
        let zajete = |n: &str| baza.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|x| x == n);
        let nazwa = (1..).map(|i| format!("{prefiks}{i}")).find(|n| !zajete(n)).unwrap();
        let mut nowy = baza.trim_end_matches('\n').to_string();
        if !nowy.is_empty() { nowy.push('\n'); }
        nowy.push_str(&format!("szkic {nazwa} {cialo}\n"));
        self.zmien_historie(nowy, format!("zamienił {co} rysunku {} w szkic {nazwa}", ob.plik));
        self.szkic_zazn = vec![nazwa];
        self.obrazy.zazn = None;
    }

    /// Opcja `--wykonaj obszar=K` (sprawdzanie): szkic z K-tego obszaru (od najwiekszego) pierwszego rysunku;
    /// `sylwetka=K` - z K-tej sylwetki; `linie=G` - kreski rysunku pogrubione do G mm.
    pub(super) fn obszar_z_opcji(&mut self) {
        if !(self.dopasowano && matches!(self.wykonaj_start.as_ref(), Some((n, _)) if n == "obszar" || n == "sylwetka" || n == "linie")) { return; }
        let Some(sc) = self.sciezka.clone() else { return };
        let Some(ob) = self.obrazy.lista.obrazy.first() else { self.wykonaj_start = None; return };
        let Some(obs) = self.obrazy.obszary.get(&super::obrazy::klucz(&sc, ob)) else { return }; // czeka na wykrycie
        let n = obs.lista.len();
        let (co, v) = self.wykonaj_start.take().unwrap_or_default();
        if co == "linie" { self.obrazy.linie_mm = v; self.linie_obrazu(0); return; }
        if co == "sylwetka" { self.szkic_z_obszaru(0, Cel::Sylwetka(v as usize)); } else if (v as usize) < n { self.szkic_z_obszaru(0, Cel::Obszar(n - 1 - v as usize)); }
    }
}

fn liczba(v: f64) -> String { projekt::reguly::liczba((v * 1000.0).round() / 1000.0) }

/// Punkt na plaszczyznie obrazu -> ulamki (fx w prawo, fy w dol od lewego gornego rogu).
fn ulamki(ob: &Obraz, w: [f64; 3]) -> (f64, f64) {
    let r = ob.rogi();
    let u = [0, 1, 2].map(|i| r[2][i] - r[3][i]);
    let v = [0, 1, 2].map(|i| r[0][i] - r[3][i]);
    let d = [0, 1, 2].map(|i| w[i] - r[3][i]);
    let dot = crate::wektor::dot;
    (dot(d, u) / dot(u, u), dot(d, v) / dot(v, v))
}

#[cfg(test)]
mod testy {
    #[test]
    fn krok_zaokraglenia() {
        assert_eq!(super::krok(0.07), 0.1);
        assert_eq!(super::krok(0.03), 0.05);
        assert_eq!(super::krok(3.5), 5.0);
        assert_eq!(super::krok(0.009), 0.01);
    }
}
