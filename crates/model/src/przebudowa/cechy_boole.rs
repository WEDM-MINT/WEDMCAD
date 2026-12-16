//! Cechy laczace i tnace bryly: wytniecie szkicem, suma/roznica/czesc wspolna, wyciagniecie sciany.

use super::Silnik;
use crate::skladnia::*;
use crate::wektor::{dlugosc, skal};
use occt::{mac, Ksztalt, Logika};

impl<'a> Silnik<'a> {
    pub(super) fn cecha_boole(&mut self, c: &Cecha, nazwa: &str, fid: i32) -> Result<(), String> {
        match &c.rodzaj {
            Rodzaj::Wytnij { szkic, cel, glebokosc, sym, przeciwnie } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let (p, r) = self.profil_szkicu(szkic)?;
                let b = self.bryla(cel)?;
                let kb = b.kontrola()?;
                let diag = dlugosc([kb.obwiednia_max[0] - kb.obwiednia_min[0], kb.obwiednia_max[1] - kb.obwiednia_min[1], kb.obwiednia_max[2] - kb.obwiednia_min[2]]);
                let srodek = [(kb.obwiednia_max[0] + kb.obwiednia_min[0]) / 2.0, (kb.obwiednia_max[1] + kb.obwiednia_min[1]) / 2.0, (kb.obwiednia_max[2] + kb.obwiednia_min[2]) / 2.0];
                let odl = (0..3).map(|i| (srodek[i] - r.o[i]) * r.n[i]).sum::<f64>().abs();
                let duzy = 2.0 * diag + 2.0 * odl + 1.0;
                let znak = if *przeciwnie { -1.0 } else { 1.0 };
                let narz = match glebokosc {
                    None => {
                        let p2 = p.przeksztalc(&mac::przesuniecie(skal(r.n, -duzy)), fid)?;
                        p2.wyciagnij(skal(r.n, 2.0 * duzy), fid)?
                    }
                    Some(g) => {
                        let d = self.dodatnia(g, "głębokość cięcia")?;
                        if *sym {
                            let p2 = p.przeksztalc(&mac::przesuniecie(skal(r.n, -d / 2.0)), fid)?;
                            p2.wyciagnij(skal(r.n, d), fid)?
                        } else {
                            // w glab materialu = przeciwnie do normalnej szkicu (jak w FreeCAD "kieszen")
                            p.wyciagnij(skal(r.n, -r.zewn * znak * d), fid)?
                        }
                    }
                };
                let wiele = self.bryla_wiele(cel) || c.rozlaczne;
                let wyn = b.logika(Logika::Roznica, &[&narz], false, fid)?;
                self.sprawdz(&wyn, wiele)?;
                let cel = cel.clone();
                self.podmien(&cel, wyn, wiele);
            }
            Rodzaj::Logika { op, args, zachowaj } => {
                self.rezerwuj(nazwa, c.linia)?;
                let a = self.bryla(&args[0])?;
                let mut tools: Vec<&Ksztalt> = vec![];
                for n in &args[1..] {
                    tools.push(self.bryla(n)?);
                }
                let lo = match op {
                    Op::Suma => Logika::Suma,
                    Op::Roznica => Logika::Roznica,
                    Op::Wspolna => Logika::Wspolna,
                };
                let wyn = a.logika(lo, &tools, true, fid)?;
                self.sprawdz(&wyn, c.rozlaczne)?;
                if !*zachowaj {
                    for n in args {
                        self.zuzyj(n, nazwa);
                    }
                }
                self.dodaj_bryle(nazwa, wyn, c.rozlaczne);
            }
            Rodzaj::WyciagnijSciane { odn, dl } => {
                self.rezerwuj(nazwa, c.linia).or_else(|e| if c.nazwa.is_none() { Ok(()) } else { Err(e) })?;
                let d = self.liczba(dl)?;
                if d.abs() < 1e-9 { return Err("odległość wyciągnięcia nie może być zerem".into()); }
                let idx = self.sciany_odn(odn)?;
                let b = self.bryla(&odn.bryla)?;
                let sc = b.sciany()?;
                let mut narz = vec![];
                let mut brzegi = vec![]; // srodki krawedzi brzegu scian walcowych - po zabraniu materialu zostaja na plaskich scianach
                for i in idx {
                    let s = &sc[i - 1];
                    if s.typ == occt::TypSciany::Walec && d < 0.0 {
                        brzegi.extend(b.krawedzie_sciany(i).into_iter().filter_map(|k| b.konce_i_srodek(k as usize).map(|x| x.2)));
                    }
                    match s.typ {
                        occt::TypSciany::Plaszczyzna => narz.push(b.sciana(i, fid)?.wyciagnij(skal(s.normalna, d), fid)?),
                        // walec: pierscien miedzy sciana a jej odsunieciem (promien zmienia sie o d)
                        occt::TypSciany::Walec => narz.push(b.pogrub_sciane(i, d, fid)
                            .map_err(|e| format!("odsunięcie ściany walcowej (promień {:.2} mm) o {d} mm: {e}", s.promien))?),
                        _ => return Err("wyciągać można ściany płaskie i walcowe".into()),
                    }
                }
                let refs: Vec<&Ksztalt> = narz.iter().collect();
                let wiele = self.bryla_wiele(&odn.bryla) || c.rozlaczne;
                let wyn = b.logika(if d > 0.0 { Logika::Suma } else { Logika::Roznica }, &refs, true, fid)
                    .map_err(|e| format!("wyciągnięcie ściany o {d} mm nie powiodło się ({e})"))?;
                let wyn = scal_brzegi(wyn, &brzegi, fid);
                self.sprawdz(&wyn, wiele).map_err(|e| format!("wyciągnięcie ściany o {d} mm: {e}"))?;
                let bn = odn.bryla.clone();
                self.podmien(&bn, wyn, wiele);
            }
            _ => return Err("wewnętrzny błąd: cecha w złej grupie".into()),
        }
        Ok(())
    }
}

/// Usuwa krawedzie wyniku lezace na dawnym brzegu odsuwanej sciany (np. okrag na plycie po pocienieniu walka),
/// gdy dziela jedna powierzchnie. Inne krawedzie (np. odciski) zostaja. Gdy sie nie da - wynik bez zmian.
fn scal_brzegi(wyn: Ksztalt, srodki: &[[f64; 3]], fid: i32) -> Ksztalt {
    if srodki.is_empty() { return wyn; }
    let n = wyn.krawedzie().map(|k| k.len()).unwrap_or(0);
    let blisko = |p: [f64; 3]| srodki.iter().any(|q| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>() < 1e-8);
    let kr: Vec<i32> = (1..=n).filter(|&k| wyn.konce_i_srodek(k).is_some_and(|x| blisko(x.2))).map(|k| k as i32).collect();
    if kr.is_empty() { return wyn; }
    match wyn.ujednolic(&kr, fid) { Ok(w) => w, Err(_) => wyn }
}
