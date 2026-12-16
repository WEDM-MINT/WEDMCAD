//! Straznik czasu: gdy jedna cecha trwa zbyt dlugo mimo limitu (operacje OCCT, ktore nie reaguja
//! na przerwanie, np. zaokraglenie), CLI konczy proces z czytelnym komunikatem zamiast wisiec.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static W_CECHE: AtomicBool = AtomicBool::new(false);
static START_MS: AtomicU64 = AtomicU64::new(0);
static OPIS: Mutex<String> = Mutex::new(String::new());

fn teraz_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub(crate) fn start(nazwa: &str, linia: usize) {
    if let Ok(mut o) = OPIS.lock() {
        *o = format!("linia {} (cecha '{}')", linia, nazwa);
    }
    START_MS.store(teraz_ms(), Ordering::SeqCst);
    W_CECHE.store(true, Ordering::SeqCst);
}
pub(crate) fn koniec() {
    W_CECHE.store(false, Ordering::SeqCst);
}

/// Uruchamia watek-straznika: po `limit_s * 2 + 5` sekundach jednej cechy konczy proces (kod 3).
/// `json` - czy komunikat ma byc w JSON-ie.
pub fn uruchom(limit_s: f64, json: bool) {
    if limit_s <= 0.0 {
        return;
    }
    let prog = ((limit_s * 2.0 + 5.0) * 1000.0) as u64;
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if W_CECHE.load(Ordering::SeqCst) && teraz_ms().saturating_sub(START_MS.load(Ordering::SeqCst)) > prog {
            let opis = OPIS.lock().map(|o| o.clone()).unwrap_or_default();
            let msg = format!("{}: PRZEKROCZONY LIMIT CZASU ({} s) - operacja nie reaguje na przerwanie, program zakończony awaryjnie", opis, limit_s);
            if json {
                println!("{}", serde_json::json!({"ok": false, "bledy": [{"komunikat": msg}]}));
            } else {
                eprintln!("BŁĄD: {}", msg);
            }
            std::process::exit(3);
        }
    });
}
