//! Cechy tworzace bryly ze szkicow: szkic, sciezka, wyciagniecie, obrot, przeciagniecie, przejscie, odcisniecie.

use super::Silnik;
use crate::skladnia::*;
use crate::wektor::skal;
use occt::{mac, Kontur, Ksztalt, Logika};

impl<'a> Silnik<'a> {
    pub(super) fn cecha_szkice(&mut self, c: &Cecha, nazwa: &str, fid: i32) -> Result<(), String> {
        match &c.rodzaj {
            Rodzaj::Szkic { plan, el } => {
                self.rezerwuj(nazwa, c.linia)?;
                let s = self.zbuduj_szkic(plan, el, fid)?;
                self.szkice.insert(nazwa.to_string(), s);
            }
            Rodzaj::Sciezka { seg, zamknieta } => {
                self.rezerwuj(nazwa, c.linia)?;
                let el = self.punkty_seg(seg, None, 3)?;
                if el.is_empty() {
                    return Err("ścieżka wymaga co najmniej dwóch punktów".into());
                }
                let w = Ksztalt::sciezka(&Kontur { elementy: el, zamkniety: *zamknieta }, fid)?;
                self.sciezki.insert(nazwa.to_string(), w);
            }
            Rodzaj::Wyciagnij { szkic, dl, sym, przeciwnie, pochylenie, do_bryly } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if do_bryly.is_some() && c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let l = self.dodatnia(dl, "długość wyciągnięcia")?;
                let (p, r) = self.profil_szkicu(szkic)?;
                let rozl = c.rozlaczne || self.szkice.get(szkic.as_str()).map(|s| s.wiele_obszarow).unwrap_or(false);
                let znak = if *przeciwnie { -1.0 } else { 1.0 };
                let dir = skal(r.n, r.zewn * znak * l);
                let k = if let Some(pw) = pochylenie {
                    let a = self.liczba(pw)?;
                    if a.abs() >= 80.0 {
                        return Err("pochylenie musi mieć wartość bezwzględna mniejsza niż 80 stopni".into());
                    }
                    if *sym {
                        return Err("pochylenie nie może być łączone z 'symetrycznie'".into());
                    }
                    if a == 0.0 { p.wyciagnij(dir, fid)? } else { p.wyciagnij_pochylo(dir, a, fid)? }
                } else if *sym {
                    let p2 = p.przeksztalc(&mac::przesuniecie(skal(dir, -0.5)), fid)?;
                    p2.wyciagnij(dir, fid)?
                } else {
                    p.wyciagnij(dir, fid)?
                };
                if let Some(cel) = do_bryly {
                    let b = self.bryla(cel)?;
                    let wiele = self.bryla_wiele(cel) || rozl;
                    let wyn = b.logika(Logika::Suma, &[&k], true, fid)?;
                    self.sprawdz(&wyn, wiele)?;
                    let cel = cel.clone();
                    self.podmien(&cel, wyn, wiele);
                } else {
                    self.sprawdz(&k, rozl)?;
                    self.dodaj_bryle(nazwa, k, rozl);
                }
            }
            Rodzaj::Obrot { szkic, os, kat } => {
                let (pkt, dir) = self.os_pkt_kier(os)?;
                if self.szkice.contains_key(szkic) {
                    self.rezerwuj(nazwa, c.linia)?;
                    let a = match kat {
                        Some(w) => self.liczba(w)?,
                        None => 360.0,
                    };
                    if !(a > 0.0 && a <= 360.0) {
                        return Err(format!("kąt obrotu musi być w przedziale (0, 360] stopni (jest {})", a));
                    }
                    let (p, _) = self.profil_szkicu(szkic)?;
                    let k = p.obroc_profil(pkt, dir, a, fid)?;
                    self.sprawdz(&k, c.rozlaczne)?;
                    self.dodaj_bryle(nazwa, k, c.rozlaczne);
                } else if self.bryly.iter().any(|w| &w.nazwa == szkic) {
                    // obrot bryly w miejscu
                    let a = match kat {
                        Some(w) => self.liczba(w)?,
                        None => return Err("obrót bryły wymaga kąta: dodaj kąt=WARTOŚĆ".into()),
                    };
                    self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                    let wiele = self.bryla_wiele(szkic);
                    let k = self.bryla(szkic)?.przeksztalc(&mac::obrot(pkt, dir, a), fid)?;
                    self.sprawdz(&k, wiele)?;
                    let s = szkic.clone();
                    self.podmien(&s, k, wiele);
                } else {
                    return Err(format!("'{}' nie jest ani szkicem, ani bryła (obróć szkic => nowa bryła obrotowa; obróć bryła => obrót bryły)", szkic));
                }
            }
            Rodzaj::Przeciagnij { szkic, sciezka } => {
                self.rezerwuj(nazwa, c.linia)?;
                let (p, _) = self.profil_szkicu(szkic)?;
                let sc: Ksztalt = if let Some(s) = self.sciezki.get(sciezka) {
                    s.clone()
                } else if let Some(s) = self.szkice.get(sciezka) {
                    if s.kontury.len() != 1 {
                        return Err(format!("szkic '{}' użyty jako ścieżka musi mieć dokładnie jedną polilinię", sciezka));
                    }
                    Ksztalt::sciezka(&s.kontury[0], fid)?
                } else {
                    return Err(format!("nie ma ścieżki ani szkicu '{}'", sciezka));
                };
                let k = p.przeciagnij(&sc, fid)?;
                self.sprawdz(&k, c.rozlaczne)?;
                self.dodaj_bryle(nazwa, k, c.rozlaczne);
            }
            Rodzaj::Przejscie { szkice, gladkie } => {
                self.rezerwuj(nazwa, c.linia)?;
                let mut ps: Vec<&Ksztalt> = vec![];
                for s in szkice {
                    ps.push(self.profil_szkicu(s)?.0);
                }
                let k = Ksztalt::przejscie(&ps, *gladkie, fid)?;
                self.sprawdz(&k, c.rozlaczne)?;
                self.dodaj_bryle(nazwa, k, c.rozlaczne);
            }
            Rodzaj::Odcisnij { szkic, bryla } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                // bez oznaczania jako uzyty: szkic odcisniety dalej widac w oknie i mozna go edytowac
                let s = self.szkice.get(szkic).ok_or_else(|| format!("nie ma szkicu o nazwie '{}'", szkic))?;
                let linie: Vec<Ksztalt> = s.kontury.iter().map(|k| Ksztalt::sciezka(k, fid)).collect::<Result<_, _>>()?;
                let refs: Vec<&Ksztalt> = linie.iter().collect();
                let wiele = self.bryla_wiele(bryla);
                let k = self.bryla(bryla)?.odcisnij(&refs, fid).map_err(|e| format!("odciśnięcie szkicu {szkic}: {e}"))?;
                self.sprawdz(&k, wiele)?;
                let bn = bryla.clone();
                self.podmien(&bn, k, wiele);
            }
            _ => return Err("wewnętrzny błąd: cecha w złej grupie".into()),
        }
        Ok(())
    }
}
