//! Odczyt pliku `.fmk` Foremki CAD: archiwum ZIP z `manifest.json` (drzewo cech) i `blobs/N.brep`.
//! Gotowa bryła każdego widocznego ciała jest w `state.bodySnapshots[featureId]` jako zapis BREP OCCT,
//! więc nie trzeba przeliczać cech Foremki. Ciała zużyte przez dalsze cechy (`consumedByFeatureId`)
//! i ukryte są pomijane. Foremka ma oś Y w górę - krok `wstaw` obraca bryły o 90° wokół X (Y -> Z).
use std::path::Path;

/// Widoczne bryły pliku `.fmk`: (nazwa z Foremki, zapis BREP).
pub fn bryly(plik: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let dane = std::fs::read(plik).map_err(|e| format!("nie można czytać '{}': {e}", plik.display()))?;
    let zip = Zip::nowy(&dane)?;
    let man: serde_json::Value = serde_json::from_slice(&zip.plik("manifest.json")?).map_err(|e| format!("manifest.json: {e}"))?;
    let st = &man["document"]["state"];
    let mut wynik = vec![];
    for b in st["bodies"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
        if b["visible"].as_bool() == Some(false) || !b["consumedByFeatureId"].is_null() { continue; }
        let nazwa = b["label"].as_str().unwrap_or("bryla").to_string();
        let Some(cecha) = b["featureId"].as_str() else { continue };
        let Some(n) = st["bodySnapshots"][cecha]["__blob__"].as_u64() else {
            return Err(format!("w pliku Foremki brak gotowej bryły '{nazwa}' (zapisz plik ponownie w Foremce)"));
        };
        wynik.push((nazwa, zip.plik(&format!("blobs/{n}.brep"))?));
    }
    if wynik.is_empty() { return Err("plik Foremki nie zawiera widocznych brył".into()); }
    Ok(wynik)
}

/// Najprostszy czytnik ZIP (bez ZIP64 i szyfrowania): katalog centralny + rozpakowanie deflate.
struct Zip<'a> { d: &'a [u8], wpisy: Vec<(String, u16, usize, usize)> }

fn u16le(d: &[u8], o: usize) -> Option<u16> { d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]])) }
fn u32le(d: &[u8], o: usize) -> Option<u32> { d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }

impl<'a> Zip<'a> {
    fn nowy(d: &'a [u8]) -> Result<Zip<'a>, String> {
        let zly = || "plik nie jest archiwum Foremki (uszkodzony ZIP)".to_string();
        let koniec = (0..d.len().saturating_sub(21)).rev().take(70000).find(|&i| u32le(d, i) == Some(0x0605_4b50)).ok_or_else(zly)?;
        let ile = u16le(d, koniec + 10).ok_or_else(zly)? as usize;
        let mut o = u32le(d, koniec + 16).ok_or_else(zly)? as usize;
        let mut wpisy = vec![];
        for _ in 0..ile {
            if u32le(d, o) != Some(0x0201_4b50) { return Err(zly()); }
            let (metoda, rozm) = (u16le(d, o + 10).ok_or_else(zly)?, u32le(d, o + 20).ok_or_else(zly)? as usize);
            let (n, e, k) = (u16le(d, o + 28).ok_or_else(zly)? as usize, u16le(d, o + 30).ok_or_else(zly)? as usize, u16le(d, o + 32).ok_or_else(zly)? as usize);
            let lok = u32le(d, o + 42).ok_or_else(zly)? as usize;
            let nazwa = String::from_utf8_lossy(d.get(o + 46..o + 46 + n).ok_or_else(zly)?).to_string();
            wpisy.push((nazwa, metoda, rozm, lok));
            o += 46 + n + e + k;
        }
        Ok(Zip { d, wpisy })
    }

    fn plik(&self, nazwa: &str) -> Result<Vec<u8>, String> {
        let (_, metoda, rozm, lok) = self.wpisy.iter().find(|w| w.0 == nazwa).ok_or_else(|| format!("w archiwum brak '{nazwa}'"))?;
        let zly = || format!("uszkodzony wpis '{nazwa}' w archiwum");
        if u32le(self.d, *lok) != Some(0x0403_4b50) { return Err(zly()); }
        let start = lok + 30 + u16le(self.d, lok + 26).ok_or_else(zly)? as usize + u16le(self.d, lok + 28).ok_or_else(zly)? as usize;
        let surowe = self.d.get(start..start + rozm).ok_or_else(zly)?;
        match metoda {
            0 => Ok(surowe.to_vec()),
            8 => { let mut w = vec![]; std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(surowe), &mut w).map_err(|_| zly())?; Ok(w) }
            m => Err(format!("'{nazwa}': nieobsługiwana kompresja {m}")),
        }
    }
}
