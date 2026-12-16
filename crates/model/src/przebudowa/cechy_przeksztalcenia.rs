//! Cechy przeksztalcajace bryle: szyk liniowy i kolowy, lustro, kopia, przesuniecie.

use super::Silnik;
use crate::skladnia::*;
use occt::{mac, Logika};

impl<'a> Silnik<'a> {
    pub(super) fn cecha_przeksztalcenia(&mut self, c: &Cecha, nazwa: &str, fid: i32) -> Result<(), String> {
        match &c.rodzaj {
            Rodzaj::SzykLin { bryla, grupy } => {
                let mut ns = vec![];
                let mut ws = vec![];
                for (n, v) in grupy {
                    let nv = self.liczba(n)?;
                    if nv < 1.0 || nv.fract() != 0.0 {
                        return Err("liczba kopii w szyku musi być całkowita i co najmniej 1".into());
                    }
                    ns.push(nv as usize);
                    ws.push(self.pkt3(v)?);
                }
                let razem: usize = ns.iter().product();
                if razem > 100000 {
                    return Err("szyk: zbyt wiele kopii (limit 100000)".into());
                }
                let mut mats = vec![];
                let get = |i: usize| -> usize { *ns.get(i).unwrap_or(&1) };
                let wk = |i: usize| -> [f64; 3] { ws.get(i).copied().unwrap_or([0.0; 3]) };
                for i in 0..get(0) {
                    for j in 0..get(1) {
                        for k in 0..get(2) {
                            let mut d = [0.0; 3];
                            for q in 0..3 {
                                d[q] = wk(0)[q] * i as f64 + wk(1)[q] * j as f64 + wk(2)[q] * k as f64;
                            }
                            mats.push(mac::przesuniecie(d));
                        }
                    }
                }
                self.szyk_wspolne(c, nazwa, bryla, &mats, fid)?;
            }
            Rodzaj::SzykKol { bryla, n, os, kat } => {
                let nv = self.liczba(n)?;
                if nv < 2.0 || nv.fract() != 0.0 || nv > 100000.0 {
                    return Err("liczba kopii w szyku kołowym musi być całkowita, od 2 do 100000".into());
                }
                let nn = nv as usize;
                let (pkt, dir) = self.os_pkt_kier(os)?;
                let kt = match kat {
                    Some(w) => self.liczba(w)?,
                    None => 360.0,
                };
                if kt == 0.0 {
                    return Err("kąt szyku kołowego nie może być zerem".into());
                }
                let krok = if kt.abs() >= 360.0 - 1e-9 { kt / nv } else { kt / (nv - 1.0) };
                let mats: Vec<[f64; 12]> = (0..nn).map(|i| mac::obrot(pkt, dir, krok * i as f64)).collect();
                self.szyk_wspolne(c, nazwa, bryla, &mats, fid)?;
            }
            Rodzaj::Lustro { bryla, pl, przes, dodaj } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if *dodaj && c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let off = match przes {
                    Some(w) => self.liczba(w)?,
                    None => 0.0,
                };
                let (p, n) = match pl {
                    Pl::XY => ([0., 0., off], [0., 0., 1.]),
                    Pl::XZ => ([0., off, 0.], [0., 1., 0.]),
                    Pl::YZ => ([off, 0., 0.], [1., 0., 0.]),
                };
                let b = self.bryla(bryla)?;
                let wiele = self.bryla_wiele(bryla);
                let m = b.lustro(p, n, fid)?;
                if *dodaj {
                    let wyn = b.logika(Logika::Suma, &[&m], true, fid)?;
                    self.sprawdz(&wyn, wiele || c.rozlaczne)?;
                    let bn = bryla.clone();
                    self.podmien(&bn, wyn, wiele || c.rozlaczne);
                } else {
                    self.sprawdz(&m, wiele)?;
                    self.dodaj_bryle(nazwa, m, wiele);
                }
            }
            Rodzaj::Kopia { bryla, v } => {
                self.rezerwuj(nazwa, c.linia)?;
                let d = match v { Some(v) => self.pkt3(v)?, None => [0.0; 3] };
                let wiele = self.bryla_wiele(bryla);
                let k = self.bryla(bryla)?.przeksztalc(&mac::przesuniecie(d), fid)?;
                self.sprawdz(&k, wiele)?;
                self.dodaj_bryle(nazwa, k, wiele);
            }
            Rodzaj::Przesun { bryla, v } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let d = self.pkt3(v)?;
                let wiele = self.bryla_wiele(bryla);
                let k = self.bryla(bryla)?.przeksztalc(&mac::przesuniecie(d), fid)?;
                self.sprawdz(&k, wiele)?;
                let bn = bryla.clone();
                self.podmien(&bn, k, wiele);
            }
            _ => return Err("wewnętrzny błąd: cecha w złej grupie".into()),
        }
        Ok(())
    }

    fn szyk_wspolne(&mut self, c: &Cecha, nazwa: &str, bryla: &str, mats: &[[f64; 12]], fid: i32) -> Result<(), String> {
        let k = self.bryla(bryla)?.szyk(mats, fid)?;
        // szyk moze byc wiele-bryl z zalozenia
        self.sprawdz(&k, true)?;
        if c.nazwa.is_some() && c.nazwa.as_deref() != Some(bryla) {
            self.rezerwuj(nazwa, c.linia)?;
            self.zuzyj(bryla, nazwa);
            self.dodaj_bryle(nazwa, k, true);
        } else {
            let b = bryla.to_string();
            self.podmien(&b, k, true);
        }
        Ok(())
    }
}
