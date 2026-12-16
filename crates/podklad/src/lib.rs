//! Podklady 2D (DWG, DXF, PDF) w jednej postaci. Patrz docs/API.md.
mod acad;
mod dxfout;
mod pdf;
mod typy;

pub use pdf::{Kalibracja, OpcjePdf, MM_NA_PUNKT};
pub use typy::*;

use std::path::Path;

/// Wczytuje podklad wg rozszerzenia (.dwg, .dxf, .pdf). Biblioteki zewnetrzne sa otoczone `catch_unwind`.
pub fn wczytaj(sciezka: &Path, opcje: &OpcjePdf) -> Result<Podklad, String> {
    let rozsz = sciezka.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match rozsz.as_str() {
        "dwg" | "dxf" => acad::wczytaj_acad(sciezka),
        "pdf" => pdf::wczytaj_pdf(sciezka, opcje),
        _ => Err(format!("nieobslugiwany format podkladu: .{rozsz} (jest: dwg, dxf, pdf)")),
    }
}

/// Zapisuje podklad jako DXF (R2010).
pub fn zapisz_dxf(p: &Podklad, sciezka: &Path) -> Result<(), String> {
    dxfout::zapisz_dxf(p, sciezka)
}

/// Parsuje skale w postaci "1:100" albo "100".
pub fn parsuj_skale(s: &str) -> Option<f64> {
    let t = s.trim();
    let n = t.strip_prefix("1:").unwrap_or(t).trim().replace(',', ".");
    n.parse::<f64>().ok().filter(|x| *x > 0.0 && x.is_finite())
}
