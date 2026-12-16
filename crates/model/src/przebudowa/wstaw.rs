//! Cecha `wstaw`: wczytanie bryly z pliku .bryla, .step/.stp, .stl, .brep albo .fmk (Foremka).

use super::{Opcje, Silnik};
use crate::skladnia::*;
use occt::Ksztalt;
use std::path::Path;

impl<'a> Silnik<'a> {
    pub(super) fn cecha_wstaw(&mut self, c: &Cecha, nazwa: &str, fid: i32) -> Result<(), String> {
        match &c.rodzaj {
            Rodzaj::Wstaw { plik, par } => {
                self.rezerwuj(nazwa, c.linia)?;
                let mut pw = vec![];
                for (n, w) in par {
                    pw.push((n.clone(), self.liczba(w)?));
                }
                let sc = {
                    let p = Path::new(plik);
                    if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        self.opc.katalog.join(p)
                    }
                };
                let k = self.wstaw(&sc, &pw, fid)?;
                let kc = k.kontrola()?;
                let wiele = kc.liczba_bryl > 1 || c.rozlaczne;
                self.sprawdz(&k, wiele)?;
                self.dodaj_bryle(nazwa, k, wiele);
            }
            _ => return Err("wewnętrzny błąd: cecha w złej grupie".into()),
        }
        Ok(())
    }

    fn wstaw(&self, plik: &Path, par: &[(String, f64)], fid: i32) -> Result<Ksztalt, String> {
        // "plik.fmk#Nazwa" = jedna bryła z pliku Foremki
        let pelna = plik.to_string_lossy().to_string();
        let (plik_s, czesc) = match pelna.rsplit_once('#') { Some((a, b)) if a.to_lowercase().ends_with(".fmk") => (a.to_string(), Some(b.to_string())), _ => (pelna.clone(), None) };
        let plik = Path::new(&plik_s);
        let nazwa_pliku = plik.display().to_string();
        let ext = plik.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !plik.exists() {
            return Err(format!("nie ma pliku '{}'", nazwa_pliku));
        }
        match ext.as_str() {
            "step" | "stp" => {
                if !par.is_empty() {
                    return Err("pliki STEP nie mają parametrów - usuń parametry z polecenia wstaw".into());
                }
                Ksztalt::wczytaj_step(&nazwa_pliku, fid)
            }
            "stl" | "brep" | "fmk" if !par.is_empty() => Err("pliki STL, BREP i Foremki nie mają parametrów - usuń parametry z polecenia wstaw".into()),
            "stl" => Ksztalt::wczytaj_stl(&nazwa_pliku, fid),
            "brep" => Ksztalt::z_brep(&std::fs::read(plik).map_err(|e| format!("nie można czytać '{}': {}", nazwa_pliku, e))?, fid),
            "fmk" => {
                let mut bs = crate::foremka::bryly(plik)?;
                if let Some(c) = &czesc {
                    bs.retain(|b| &b.0 == c);
                    if bs.is_empty() { return Err(format!("w pliku '{}' nie ma widocznej bryły '{}'", nazwa_pliku, c)); }
                }
                let y_do_z = occt::mac::obrot([0.0; 3], [1.0, 0.0, 0.0], 90.0); // Foremka: Y w górę, u nas Z
                let ks = bs.iter().map(|b| Ksztalt::z_brep(&b.1, fid).and_then(|k| k.przeksztalc(&y_do_z, fid)).map_err(|e| format!("bryła '{}': {}", b.0, e))).collect::<Result<Vec<_>, _>>()?;
                let v: Vec<&Ksztalt> = ks.iter().collect();
                if v.len() == 1 { Ok(ks.into_iter().next().unwrap()) } else { Ksztalt::zloz(&v, fid) }
            }
            "bryla" => {
                if self.glebokosc >= 6 {
                    return Err("zbyt głęboko zagnieżdżone wstawianie plików (cykl?)".into());
                }
                let src = std::fs::read_to_string(plik).map_err(|e| format!("nie można czytać '{}': {}", nazwa_pliku, e))?;
                let m = crate::Model::z_tekstu(&src);
                if let Some(b) = m.bledy_skladni.first() {
                    return Err(format!("w pliku '{}' linia {}: {}", nazwa_pliku, b.linia, b.tekst));
                }
                let opc2 = Opcje { limit_s: self.opc.limit_s, siatka: None, katalog: plik.parent().map(|p| p.to_path_buf()).unwrap_or_default(), nadpisania: par.to_vec() };
                let mut s = Silnik::nowy(&opc2, self.glebokosc + 1);
                let mut rap = vec![];
                s.wykonaj(&m.instr, &mut rap).map_err(|e| format!("w pliku '{}' {}", nazwa_pliku, e))?;
                let ks = s.koncowe()?;
                if ks.is_empty() {
                    return Err(format!("plik '{}' nie tworzy żadnej bryły", nazwa_pliku));
                }
                let v: Vec<&Ksztalt> = ks.iter().map(|x| &x.1).collect();
                Ksztalt::zloz(&v, fid)?.z_tagiem(fid)
            }
            _ => Err(format!("nieobsługiwany typ pliku '{}' (dozwolone: .bryla, .step, .stp, .stl, .brep, .fmk)", nazwa_pliku)),
        }
    }
}
