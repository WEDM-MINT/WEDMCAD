//! Okno podgladu Bryl: widok 3D + podklad 2D. Patrz docs/API.md (sekcja "podglad").
mod okno;
mod gl;
mod kamera;
mod kostka;
mod manipulator;
mod manipulator_ruch;
mod plyta;
mod siatka;
mod wektor;

pub use okno::{Opcje, Silnik};
pub use siatka::{Siatka, Wynik};

use std::path::Path;
use std::sync::Arc;

/// Silnik domyslny: wczytuje pliki STL; dla `.bryla` zwraca blad (silnik modelu nie jest podlaczony).
pub fn silnik_stl() -> Silnik {
    Arc::new(|sciezka: &Path| {
        let rozsz = sciezka.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if rozsz == "stl" {
            match Siatka::z_stl(sciezka) {
                Ok(s) => Wynik { siatki: vec![s], ..Default::default() },
                Err(e) => Wynik { bledy: vec![e], ..Default::default() },
            }
        } else {
            Wynik { bledy: vec![format!("{}: nieznany format modelu (silnik modelu niepodlaczony)", sciezka.display())], ..Default::default() }
        }
    })
}

/// Otwiera okno; blokuje do zamkniecia. Model jest przeladowywany po kazdym zapisie pliku.
pub fn uruchom(sciezka_modelu: &Path, podklad: Option<&Path>) -> Result<(), String> {
    uruchom_z(Some(sciezka_modelu), podklad, Opcje::default(), silnik_stl())
}

/// Pelna wersja: opcjonalny model, opcje (skala PDF, zrzut, widok) i wlasny silnik przebudowy.
pub fn uruchom_z(sciezka_modelu: Option<&Path>, podklad: Option<&Path>, opcje: Opcje, silnik: Silnik) -> Result<(), String> {
    let mut vp = eframe::egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_title("WEDMCAD").with_app_id("wedmcad");
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/ikona.png")) {
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        vp = vp.with_icon(std::sync::Arc::new(eframe::egui::IconData { rgba: img.into_raw(), width: w, height: h }));
    }
    // systemowy pasek tytulu wylaczony: wlasny pasek z ikonami (okno/belka.rs)
    vp = vp.with_decorations(false);
    if opcje.ukryte {
        let r = if opcje.miniatura { [480.0, 360.0] } else { [900.0, 700.0] };
        vp = vp.with_inner_size(r).with_position([-6000.0, -6000.0]).with_decorations(false).with_taskbar(false);
    }
    let natywne = eframe::NativeOptions {
        viewport: vp,
        depth_buffer: 24,
        multisampling: 4,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let (m, p) = (sciezka_modelu.map(|s| s.to_path_buf()), podklad.map(|s| s.to_path_buf()));
    eframe::run_native("WEDMCAD", natywne, Box::new(move |cc| {
        // (#25) zawsze ciemny wyglad: przy jasnym motywie Windowsa panele byly biale, a napisy na nich prawie niewidoczne
        cc.egui_ctx.set_theme(eframe::egui::Theme::Dark);
        Ok(Box::new(okno::App::nowy(m, p, opcje, silnik)))
    }))
        .map_err(|e| format!("okno: {e}"))
}
