//! Cechy dzialajace na krawedziach i scianach bryly: zaokraglenie/faza, skorupa, ujednolicenie.

use super::Silnik;
use crate::skladnia::*;

impl<'a> Silnik<'a> {
    pub(super) fn cecha_krawedzie(&mut self, c: &Cecha, nazwa: &str, fid: i32) -> Result<(), String> {
        match &c.rodzaj {
            Rodzaj::Zaokr { bryla, reguly, r, faz, tylko } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let rv = self.dodatnia(r, if *faz { "wymiar fazy" } else { "promień zaokrąglenia" })?;
                let b = self.bryla(bryla)?;
                let kr = self.wybierz_krawedzie(b, bryla, reguly)?;
                let wiele = self.bryla_wiele(bryla);
                // niezawodnie: przy niepowodzeniu inna metoda, mniejszy promien, krawedz po krawedzi (uwaga zamiast bledu)
                let (wyn, uwaga) = crate::tylko::zaokraglij_odporne(b, &kr, rv, *faz, *tylko, fid).map_err(|e| {
                    format!("{} {} mm na {} krawędziach nie powiodło się ({}). Zmniejsz wartość lub zmień wybór krawędzi", if *faz { "fazowanie" } else { "zaokraglenie" }, rv, kr.len(), e)
                })?;
                self.uwaga = uwaga;
                self.sprawdz(&wyn, wiele).map_err(|e| format!("{} {} mm: {}", if *faz { "fazowanie" } else { "zaokraglenie" }, rv, e))?;
                let bn = bryla.clone();
                self.podmien(&bn, wyn, wiele);
            }
            Rodzaj::Skorupa { bryla, grub, otwarte, na_zewnatrz } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let g = self.dodatnia(grub, "grubość skorupy")?;
                let b = self.bryla(bryla)?;
                let sc: Vec<i32> = if otwarte.is_empty() { vec![] } else { self.wybierz_sciany(b, otwarte, Some(bryla))?.into_iter().map(|x| x as i32).collect() };
                let wiele = self.bryla_wiele(bryla);
                let wyn = b.skorupa(&sc, if *na_zewnatrz { g } else { -g }, fid)?;
                self.sprawdz(&wyn, wiele).map_err(|e| format!("skorupa o grubości {} mm: {}", g, e))?;
                let bn = bryla.clone();
                self.podmien(&bn, wyn, wiele);
            }
            Rodzaj::Ujednolic { bryla, reguly } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let b = self.bryla(bryla)?;
                let kr = match reguly { Some(r) => self.wybierz_krawedzie(b, bryla, r)?, None => vec![] };
                let przed = b.liczba_krawedzi();
                let wiele = self.bryla_wiele(bryla);
                let k = b.ujednolic(&kr, fid)?;
                if !kr.is_empty() && k.liczba_krawedzi() == przed {
                    return Err("tej krawędzi nie da się usunąć - ściany po obu jej stronach nie leżą na jednej powierzchni".into());
                }
                self.sprawdz(&k, wiele)?;
                let bn = bryla.clone();
                self.podmien(&bn, k, wiele);
            }
            _ => return Err("wewnętrzny błąd: cecha w złej grupie".into()),
        }
        Ok(())
    }
}
