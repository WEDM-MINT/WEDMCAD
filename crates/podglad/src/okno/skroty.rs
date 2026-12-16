//! Skroty klawiszowe w oknie (prosba uzytkownika 2026-11-29): Ctrl+Z cofnij, Ctrl+C / Ctrl+V kopiuj / wklej zaznaczone
//! (szkice albo bryle; wklejenie przesuniete o 10 mm), L / R / C narzedzia rysowania. Skroty z pliku ustawien
//! (`projekt::skroty`), zmiana na ekranie Ustawien (`ustawienia.rs`). Nie dzialaja, gdy kursor stoi w polu tekstowym.
use super::rysowanie::{NarzRys, Rysowanie};
use super::*;
use projekt::skroty::DZIALANIA;
use projekt::szkice;

/// Skopiowane elementy (do Ctrl+V).
#[derive(Clone, Debug)]
pub(super) enum Schowek {
    Szkice(Vec<String>),
    Bryla(String),
}

const PRZESUNIECIE_WKLEJANIA: f64 = 10.0;

fn wolna(tekst: &str, przedrostek: &str) -> String {
    let zajete = |n: &str| tekst.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == n);
    (1..).map(|i| format!("{przedrostek}{i}")).find(|n| !zajete(n)).unwrap()
}

impl App {
    pub(super) fn obsluz_skroty(&mut self, ctx: &egui::Context) {
        if self.zrzut.is_some() || self.w_ustawieniach || self.sciezka.is_none() || ctx.memory(|m| m.focused().is_some()) { return; }
        for (nazwa, _, _) in DZIALANIA {
            let Some(k) = self.ustawienia.skroty.skrot(nazwa) else { continue };
            let Some(klawisz) = egui::Key::from_name(&k.klawisz) else { continue };
            let mods = egui::Modifiers { ctrl: k.ctrl, command: k.ctrl, shift: k.shift, alt: k.alt, mac_cmd: false };
            if ctx.input_mut(|i| i.consume_key(mods, klawisz)) { self.wykonaj_skrot(nazwa); }
        }
    }

    fn wykonaj_skrot(&mut self, nazwa: &str) {
        let pracuje = self.przetwarza();
        let narz = |n| Some(Rysowanie { narz: n, punkty: vec![] });
        match nazwa {
            "cofnij" if !pracuje && self.proba.is_none() => {
                if let Some(sc) = self.sciezka.clone() { if let Err(e) = projekt::wersje::cofnij(&sc) { self.bledy = vec![e]; } else { self.uruchom_model(); } }
            }
            "kopiuj" => {
                if !self.szkic_zazn.is_empty() { self.schowek = Some(Schowek::Szkice(self.szkic_zazn.clone())); }
                else if let Some(b) = &self.bryla_zazn { self.schowek = Some(Schowek::Bryla(b.clone())); }
            }
            "wklej" if !pracuje => self.wklej(),
            "polilinia" | "prostokat" | "okrag" if { self.plaszczyzna_ze_sciany(); self.plaszczyzna_rys().is_some() } => {
                self.rys = narz(match nazwa { "polilinia" => NarzRys::Polilinia, "prostokat" => NarzRys::Prostokat, _ => NarzRys::Okrag });
                self.zazn.clear();
                self.bryla_zazn = None;
                self.kotwica = None;
                self.szkic_zazn.clear();
                self.miarka = None;
            }
            "przekroj" => self.przelacz_przekroj(),
            "miarka" => self.przelacz_miarke(),
            "ukryj" => self.ukryj_zaznaczona(),
            _ => {}
        }
    }

    /// Ctrl+V: kopie skopiowanych szkicow (nowe nazwy, przesuniete) albo kopia bryly (`kopia`), zaznaczone po wklejeniu.
    fn wklej(&mut self) {
        let Some(s) = self.schowek.clone() else { return };
        let mut t = self.tekst_biezacy().trim_end_matches('\n').to_string();
        match s {
            Schowek::Szkice(nazwy) => {
                let mut nowe = vec![];
                for n in nazwy {
                    let Some(mut sz) = szkice::znajdz(&t, &n) else { continue };
                    let nowa = wolna(&t, "szkic");
                    sz.przesun([PRZESUNIECIE_WKLEJANIA, 0.0]);
                    let glowa = sz.glowa.replacen(&format!("szkic {n} "), &format!("szkic {nowa} "), 1);
                    t.push_str(&format!("\n{glowa} {}", sz.tekst_el()));
                    nowe.push(nowa);
                }
                if nowe.is_empty() { return; }
                t.push('\n');
                let opis = format!("wkleił {}", nowe.join(", "));
                self.szkic_zazn = nowe;
                self.zmien_historie(t, opis);
            }
            Schowek::Bryla(b) => {
                let nowa = wolna(&t, "b");
                t.push_str(&format!("\n{nowa} = kopia {b} o {},0,0\n", projekt::reguly::liczba(PRZESUNIECIE_WKLEJANIA)));
                self.bryla_zazn = Some(nowa.clone());
                self.zmien_historie(t, format!("wkleił kopię {b} ({nowa})"));
            }
        }
    }
}

#[cfg(test)]
mod testy {
    use super::*;
    #[test]
    fn wolna_nazwa() {
        assert_eq!(wolna("szkic szkic1 na XY: okrag 0,0 r=1\nb1 = kopia k", "szkic"), "szkic2");
        assert_eq!(wolna("b1 = kopia k", "b"), "b2");
    }
}
