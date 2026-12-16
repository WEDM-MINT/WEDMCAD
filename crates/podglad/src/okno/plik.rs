//! Zapis i druk z paska tytulu (`belka.rs`): "Zapisz jako" (okno wyboru pliku zenity: .bryla = kopia modelu z notatkami i praca
//! dalej na kopii; .stl/.step = eksport) i "Do OrcaSlicera" (eksport STL do `~/.cache/wedmcad/druk/` i otwarcie
//! w OrcaSlicerze; gdy zaznaczona jest bryla - tylko zaznaczone bryly, prosba 01.12). "Otworz" z ekranu startowego: model .bryla wprost, plik innego programu (.step, .stl, .brep, .fmk Foremki)
//! przez `wedmcad importuj` (nowy model z krokiem `wstaw`). Eksport i okno wyboru dzialaja w tle (`wedmcad`, `zenity`, `orcaslicer`).
use super::*;
use std::process::{Command, Stdio};

/// Wynik pracy w tle: blad do pokazania albo model do otwarcia.
pub(super) enum WynikPliku {
    Otworz(PathBuf),
    /// obraz albo PDF do wstawienia jako podklad (`obrazy.rs`)
    Wstaw(PathBuf),
    Gotowe,
    Blad(String),
}

pub(super) type Zadanie = Receiver<WynikPliku>;

/// Eksport modelu; `bryly` niepuste = tylko te bryly.
fn eksport(model: &Path, cel: &Path, bryly: &[String]) -> Result<(), String> {
    let mut c = Command::new(projekt::miejsca::program());
    c.arg("eksport").arg(model).arg(cel);
    if !bryly.is_empty() { c.arg("--bryly").arg(bryly.join(",")); }
    let o = c.stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(format!("eksport nie powiódł się: {}", String::from_utf8_lossy(&o.stdout).lines().chain(String::from_utf8_lossy(&o.stderr).lines()).filter(|l| l.contains("BŁĄD") || l.contains("błąd")).collect::<Vec<_>>().join(" "))) }
}

fn zapisz_jako(model: &Path) -> WynikPliku {
    let o = match Command::new("zenity")
        .args(["--file-selection", "--save", "--confirm-overwrite", "--title=Zapisz jako"])
        .arg(format!("--filename={}", model.display()))
        .args(["--file-filter=Model WEDMCAD | *.bryla", "--file-filter=STEP | *.step *.stp", "--file-filter=STL | *.stl"])
        .stdin(Stdio::null()).output()
    {
        Ok(o) => o,
        Err(e) => return WynikPliku::Blad(format!("nie można otworzyć okna wyboru pliku: {e}")),
    };
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if !o.status.success() || s.is_empty() { return WynikPliku::Gotowe; } // anulowane
    let mut cel = PathBuf::from(s);
    let rozsz = cel.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match rozsz.as_str() {
        "step" | "stp" | "stl" => match eksport(model, &cel, &[]) { Ok(()) => WynikPliku::Gotowe, Err(e) => WynikPliku::Blad(e) },
        _ => {
            if rozsz != "bryla" { cel.set_extension("bryla"); }
            if cel == model { return WynikPliku::Gotowe; }
            if let Err(e) = std::fs::copy(model, &cel) { return WynikPliku::Blad(format!("zapis nie powiódł się: {e}")); }
            // notatki ida razem z modelem
            let (n1, n2) = (projekt::notatki::sciezka(model), projekt::notatki::sciezka(&cel));
            if n1.exists() { let _ = std::fs::copy(&n1, &n2); }
            // obrazy (podklad) i wyglad tez
            for f in [projekt::obrazy::sciezka, projekt::wyglad::sciezka] {
                if f(model).exists() { let _ = std::fs::copy(f(model), f(&cel)); }
            }
            let (o1, o2) = (projekt::obrazy::folder(model), projekt::obrazy::folder(&cel));
            if let Ok(lista) = std::fs::read_dir(&o1) {
                let _ = std::fs::create_dir_all(&o2);
                for e in lista.flatten() { let _ = std::fs::copy(e.path(), o2.join(e.file_name())); }
            }
            WynikPliku::Otworz(cel)
        }
    }
}

fn wybierz_obraz(_model: &Path) -> WynikPliku {
    let o = match Command::new("zenity")
        .args(["--file-selection", "--title=Wstaw obraz lub PDF"])
        .arg(format!("--filename={}/", std::env::var("HOME").unwrap_or_default()))
        .args(["--file-filter=Obrazy i PDF | *.png *.PNG *.jpg *.JPG *.jpeg *.JPEG *.webp *.bmp *.gif *.pdf *.PDF", "--file-filter=Wszystkie pliki | *"])
        .stdin(Stdio::null()).output()
    {
        Ok(o) => o,
        Err(e) => return WynikPliku::Blad(format!("nie można otworzyć okna wyboru pliku (zenity): {e}")),
    };
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if !o.status.success() || s.is_empty() { return WynikPliku::Gotowe; }
    WynikPliku::Wstaw(PathBuf::from(s))
}

/// Do OrcaSlicera: zaznaczone bryly (prosba 01.12), bez zaznaczenia caly model.
fn do_slicera(model: &Path, bryly: &[String]) -> WynikPliku {
    let k = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/wedmcad/druk");
    let _ = std::fs::create_dir_all(&k);
    let mut nazwa = model.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("model".into());
    if !bryly.is_empty() { nazwa = format!("{nazwa}_{}", bryly.join("_")); }
    let stl = k.join(format!("{nazwa}.stl"));
    if let Err(e) = eksport(model, &stl, bryly) { return WynikPliku::Blad(e); }
    match Command::new("orcaslicer").arg(&stl).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(_) => WynikPliku::Gotowe,
        Err(e) => WynikPliku::Blad(format!("nie można uruchomić OrcaSlicera: {e}")),
    }
}

fn otworz_plik() -> WynikPliku {
    let o = match Command::new("zenity")
        .args(["--file-selection", "--title=Otwórz"])
        .arg(format!("--filename={}/", projekt::miejsca::katalog_modeli().display()))
        .args(["--file-filter=Modele i bryły | *.bryla *.step *.stp *.STEP *.STP *.stl *.STL *.brep *.fmk", "--file-filter=Wszystkie pliki | *"])
        .stdin(Stdio::null()).output()
    {
        Ok(o) => o,
        Err(e) => return WynikPliku::Blad(format!("nie można otworzyć okna wyboru pliku (zenity): {e}")),
    };
    let wybrany = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if !o.status.success() || wybrany.is_empty() { return WynikPliku::Gotowe; }
    let o = match Command::new(projekt::miejsca::program()).arg("importuj").arg(&wybrany).stdin(Stdio::null()).output() {
        Ok(o) => o,
        Err(e) => return WynikPliku::Blad(e.to_string()),
    };
    if o.status.success() {
        WynikPliku::Otworz(PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
    } else {
        WynikPliku::Blad(String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("BŁĄD: ").to_string())
    }
}

/// Ktora praca w tle (przyciski na pasku tytulu).
#[derive(Clone, Copy)]
pub(super) enum Praca { ZapiszJako, DoSlicera, WstawObraz }

impl App {
    /// Odbiera wynik pracy w tle (zapis, eksport).
    pub(super) fn odbierz_prace(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.zadanie_pliku {
            match rx.try_recv() {
                Ok(w) => {
                    self.zadanie_pliku = None;
                    match w { WynikPliku::Otworz(p) => self.otworz_model(p), WynikPliku::Wstaw(p) => self.wstaw_obraz(&p), WynikPliku::Blad(e) => self.bledy = vec![e], WynikPliku::Gotowe => {} }
                }
                Err(TryRecvError::Disconnected) => self.zadanie_pliku = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
            }
        }
    }

    /// "Otworz" z ekranu startowego (okno wyboru pliku i ewentualny import w tle).
    pub(super) fn zacznij_otwieranie(&mut self, ctx: &egui::Context) {
        if self.zadanie_pliku.is_some() { return; }
        self.bledy.clear();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(otworz_plik()); ctx.request_repaint(); });
        self.zadanie_pliku = Some(rx);
    }

    /// Bryly zaznaczone w widoku: cala bryla (z dodanymi Ctrl/Shift+klikiem) albo bryly zaznaczonych scian/krawedzi.
    /// Szkice pomijane (nie drukuja sie).
    pub(super) fn zaznaczone_bryly(&self) -> Vec<String> {
        let mut v: Vec<String> = self.bryla_zazn.iter().chain(self.bryly_dod.iter()).cloned().collect();
        for e in &self.zazn { v.push(e.bryla.clone()); }
        let mut wynik: Vec<String> = vec![];
        for b in v {
            let szkic = self.siatki.iter().any(|s| s.nazwa == b && s.szkic);
            if !szkic && !wynik.contains(&b) { wynik.push(b); }
        }
        wynik
    }

    pub(super) fn zacznij_prace(&mut self, ctx: &egui::Context, p: Praca) {
        let Some(sc) = self.sciezka.clone() else { return };
        if self.zadanie_pliku.is_some() { return; }
        let bryly = if matches!(p, Praca::DoSlicera) { self.zaznaczone_bryly() } else { vec![] };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let w = match p { Praca::ZapiszJako => zapisz_jako(&sc), Praca::DoSlicera => do_slicera(&sc, &bryly), Praca::WstawObraz => wybierz_obraz(&sc) };
            let _ = tx.send(w);
            ctx.request_repaint();
        });
        self.zadanie_pliku = Some(rx);
    }
}
