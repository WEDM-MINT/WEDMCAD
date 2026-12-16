//! Szkice w silniku przebudowy: ramka (uklad wspolrzednych plaszczyzny), budowa konturow i profilu, polilinie.

use super::Silnik;
use crate::skladnia::*;
use crate::wektor::{cross, dlugosc, dodaj, skal};
use occt::{Element, Kontur, Ksztalt};

pub(super) struct Ramka {
    pub(super) o: [f64; 3],
    pub(super) x: [f64; 3],
    pub(super) y: [f64; 3],
    pub(super) n: [f64; 3],
    pub(super) zewn: f64,
}
impl Ramka {
    fn glob(&self, u: f64, v: f64) -> [f64; 3] {
        [self.o[0] + self.x[0] * u + self.y[0] * v, self.o[1] + self.x[1] * u + self.y[1] * v, self.o[2] + self.x[2] * u + self.y[2] * v]
    }
}
pub(super) struct Szkic {
    pub(super) ramka: Ramka,
    pub(super) kontury: Vec<Kontur>,
    pub(super) profil: Option<Ksztalt>,
    /// kontur przecinajacy sam siebie: kilka obszarow stykajacych sie w punktach (bryla moze byc rozlaczna)
    pub(super) wiele_obszarow: bool,
}

impl<'a> Silnik<'a> {
    pub(super) fn ramka(&self, plan: &Plan) -> Result<Ramka, String> {
        match plan {
            Plan::Std { pl, przes } => {
                let off = match przes {
                    Some(w) => self.liczba(w)?,
                    None => 0.0,
                };
                Ok(match pl {
                    Pl::XY => Ramka { o: [0., 0., off], x: [1., 0., 0.], y: [0., 1., 0.], n: [0., 0., 1.], zewn: 1.0 },
                    Pl::XZ => Ramka { o: [0., off, 0.], x: [1., 0., 0.], y: [0., 0., 1.], n: [0., -1., 0.], zewn: 1.0 },
                    Pl::YZ => Ramka { o: [off, 0., 0.], x: [0., 1., 0.], y: [0., 0., 1.], n: [1., 0., 0.], zewn: 1.0 },
                })
            }
            Plan::Sciana(o) => {
                let idx = self.sciany_odn(o)?;
                let b = self.bryla(&o.bryla)?;
                let sc = b.sciany()?;
                let f = &sc[idx[0] - 1];
                if f.typ != occt::TypSciany::Plaszczyzna {
                    return Err("szkic można położyć tylko na ścianie płaskiej".into());
                }
                let nn = f.normalna;
                let c = f.srodek;
                let t = 1.0 - 1e-9;
                Ok(if nn[2].abs() > t {
                    Ramka { o: [0., 0., c[2]], x: [1., 0., 0.], y: [0., 1., 0.], n: [0., 0., 1.], zewn: nn[2].signum() }
                } else if nn[1].abs() > t {
                    Ramka { o: [0., c[1], 0.], x: [1., 0., 0.], y: [0., 0., 1.], n: [0., -1., 0.], zewn: -nn[1].signum() }
                } else if nn[0].abs() > t {
                    Ramka { o: [c[0], 0., 0.], x: [0., 1., 0.], y: [0., 0., 1.], n: [1., 0., 0.], zewn: nn[0].signum() }
                } else {
                    let d = nn[0] * 1.0;
                    let mut x = [1.0 - d * nn[0], -d * nn[1], -d * nn[2]];
                    if dlugosc(x) < 1e-6 {
                        x = [0.0, 1.0, 0.0];
                    }
                    let x = skal(x, 1.0 / dlugosc(x));
                    let y = cross(nn, x);
                    let o = skal(nn, nn[0] * c[0] + nn[1] * c[1] + nn[2] * c[2]);
                    Ramka { o, x, y, n: nn, zewn: 1.0 }
                })
            }
        }
    }

    pub(super) fn punkty_seg(&self, seg: &[Seg], fr: Option<&Ramka>, wym: usize) -> Result<Vec<Element>, String> {
        // zamienia liste segmentow na elementy 3D
        let glob = |p: &Pt| -> Result<[f64; 3], String> {
            if wym == 2 {
                let q = self.pkt2(p)?;
                Ok(fr.unwrap().glob(q[0], q[1]))
            } else {
                self.pkt3(p)
            }
        };
        let mut out = vec![];
        let mut poprz: Option<[f64; 3]> = None;
        let mut poprz2: Option<[f64; 2]> = None;
        for s in seg {
            match s {
                Seg::Pt(p) => {
                    let g = glob(p)?;
                    if let Some(a) = poprz {
                        if dlugosc([g[0] - a[0], g[1] - a[1], g[2] - a[2]]) < 1e-9 {
                            return Err("dwa kolejne punkty polilinii pokrywają się".into());
                        }
                        out.push(Element::Linia(a, g));
                    }
                    poprz = Some(g);
                    if wym == 2 {
                        poprz2 = Some(self.pkt2(p)?);
                    }
                }
                Seg::Luk { mid, end } => {
                    let a = poprz.ok_or("polilinia nie może zaczynać się od 'łuk' - najpierw podaj punkt początkowy")?;
                    let m = glob(mid)?;
                    let e = glob(end)?;
                    out.push(Element::Luk(a, m, e));
                    poprz = Some(e);
                    if wym == 2 {
                        poprz2 = Some(self.pkt2(end)?);
                    }
                }
                Seg::Wyb { b, end } => {
                    let a = poprz.ok_or("polilinia nie może zaczynać się od 'wyb' - najpierw podaj punkt początkowy")?;
                    let bw = self.liczba(b)?;
                    let e2 = self.pkt2(end)?;
                    let p0 = poprz2.unwrap();
                    let e = glob(end)?;
                    if bw.abs() < 1e-12 {
                        out.push(Element::Linia(a, e));
                    } else {
                        let (dx, dy) = (e2[0] - p0[0], e2[1] - p0[1]);
                        let c = (dx * dx + dy * dy).sqrt();
                        if c < 1e-9 {
                            return Err("łuk z wybrzuszeniem ma zerową cięciwę".into());
                        }
                        let s = bw * c / 2.0;
                        let mu = (p0[0] + e2[0]) / 2.0 + dy / c * s;
                        let mv = (p0[1] + e2[1]) / 2.0 - dx / c * s;
                        out.push(Element::Luk(a, fr.unwrap().glob(mu, mv), e));
                    }
                    poprz = Some(e);
                    poprz2 = Some(e2);
                }
            }
        }
        Ok(out)
    }

    pub(super) fn zbuduj_szkic(&mut self, plan: &Plan, el: &[ElementSzkicu], fid: i32) -> Result<Szkic, String> {
        let r = self.ramka(plan)?;
        let mut kontury: Vec<Kontur> = vec![];
        for e in el {
            let (nx, ny, dx, dy) = match &e.szyk {
                Some(s) => {
                    let n = self.pkt2(&s.n)?;
                    let d = self.pkt2(&s.d)?;
                    if n[0] < 1.0 || n[1] < 1.0 || n[0].fract() != 0.0 || n[1].fract() != 0.0 {
                        return Err("liczby kopii w szyku szkicu muszą być całkowite i co najmniej 1".into());
                    }
                    if n[0] * n[1] > 200000.0 {
                        return Err("szyk szkicu: zbyt wiele kopii (limit 200000)".into());
                    }
                    (n[0] as usize, n[1] as usize, d[0], d[1])
                }
                None => (1, 1, 0.0, 0.0),
            };
            let baza: Vec<Kontur> = match &e.el {
                ElSzk::Prostokat(a, b) => {
                    let (a, b) = (self.pkt2(a)?, self.pkt2(b)?);
                    if (b[0] - a[0]).abs() < 1e-9 || (b[1] - a[1]).abs() < 1e-9 {
                        return Err("prostokąt ma zerową szerokość lub wysokość".into());
                    }
                    let p = [r.glob(a[0], a[1]), r.glob(b[0], a[1]), r.glob(b[0], b[1]), r.glob(a[0], b[1])];
                    vec![Kontur { elementy: (0..4).map(|i| Element::Linia(p[i], p[(i + 1) % 4])).collect(), zamkniety: true }]
                }
                ElSzk::Okrag { c, r: rr } => {
                    let c = self.pkt2(c)?;
                    let rad = self.dodatnia(rr, "promień okręgu")?;
                    vec![Kontur { elementy: vec![Element::Okrag { srodek: r.glob(c[0], c[1]), normalna: r.n, r: rad }], zamkniety: true }]
                }
                ElSzk::Polilinia { seg, zamknieta } => {
                    let el = self.punkty_seg(seg, Some(&r), 2)?;
                    if el.is_empty() {
                        return Err("polilinia wymaga co najmniej dwóch punktów".into());
                    }
                    // koniec w punkcie poczatkowym = kontur zamkniety (nawet bez slowa 'zamknieta')
                    let pocz = match el.first() { Some(Element::Linia(a, _)) | Some(Element::Luk(a, _, _)) => Some(*a), _ => None };
                    let kon = match el.last() { Some(Element::Linia(_, b)) | Some(Element::Luk(_, _, b)) => Some(*b), _ => None };
                    let domkniety = matches!((pocz, kon), (Some(a), Some(b)) if dlugosc([a[0] - b[0], a[1] - b[1], a[2] - b[2]]) < 1e-9);
                    vec![Kontur { elementy: el, zamkniety: *zamknieta || domkniety }]
                }
            };
            for i in 0..nx {
                for j in 0..ny {
                    let (du, dv) = (i as f64 * dx, j as f64 * dy);
                    if du == 0.0 && dv == 0.0 {
                        kontury.extend(baza.iter().cloned());
                    } else {
                        let v = dodaj(skal(r.x, du), skal(r.y, dv));
                        for k in &baza {
                            kontury.push(przesun_kontur(k, v));
                        }
                    }
                }
            }
        }
        let zam = kontury.iter().filter(|k| k.zamkniety).count();
        let mut wiele_obszarow = false;
        let profil = if zam == kontury.len() {
            let p = Ksztalt::profil(&kontury, fid).and_then(|p| { let k = p.kontrola()?; if k.poprawny { Ok(p) } else { Err("niepoprawny".into()) } });
            match p {
                Ok(p) => Some(p),
                // jeden kontur, ktory sam sie przecina: wypelnienie wszystkich zamknietych obszarow
                Err(_) if kontury.len() == 1 => {
                    let w = Ksztalt::sciezka(&kontury[0], fid)?.wypelnij(fid).map_err(|e| format!("kontur przecina sam siebie i nie dało się go wypełnić ({e})"))?;
                    // obszary stykaja sie w punktach przeciec - poprawnosc sprawdza dopiero bryla po wyciagnieciu
                    wiele_obszarow = true;
                    Some(w)
                }
                Err(_) => return Err("szkic jest niepoprawny (kontury się przecinają albo stykają)".into()),
            }
        } else if zam == 0 {
            None
        } else {
            return Err("szkic miesza kontury zamknięte i otwarte - rozdziel na dwa szkice".into());
        };
        Ok(Szkic { ramka: r, kontury, profil, wiele_obszarow })
    }

    /// Linie szkicow, ktorych nie uzyla zadna cecha (w kolejnosci nazw).
    pub fn linie_szkicow(&self) -> Vec<(String, Vec<Vec<[f64; 3]>>, Vec<([f64; 3], u8)>)> {
        let uzyte = self.uzyte_szkice.borrow();
        let mut v: Vec<(String, Vec<Vec<[f64; 3]>>, Vec<([f64; 3], u8)>)> = self.szkice.iter().filter(|(n, _)| !uzyte.contains(*n))
            .map(|(n, s)| (n.clone(), s.kontury.iter().flat_map(crate::linie::kontur).collect(), s.kontury.iter().flat_map(crate::linie::punkty).collect())).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }
    pub(super) fn szkic(&self, n: &str) -> Result<&Szkic, String> {
        self.uzyte_szkice.borrow_mut().insert(n.to_string());
        self.szkice.get(n).ok_or_else(|| format!("nie ma szkicu o nazwie '{}'", n))
    }
    pub(super) fn profil_szkicu(&self, n: &str) -> Result<(&Ksztalt, &Ramka), String> {
        let s = self.szkic(n)?;
        match &s.profil {
            Some(p) => Ok((p, &s.ramka)),
            None => Err(format!("szkic '{}' jest otwarty - do bryły potrzebny jest kontur zamknięty (polilinia z 'zamknięta')", n)),
        }
    }

    pub(super) fn os_pkt_kier(&self, os: &OsObr) -> Result<([f64; 3], [f64; 3]), String> {
        match os {
            OsObr::Glob(o, przez) => {
                let p = match przez {
                    Some(p) => self.pkt3(p)?,
                    None => [0.0; 3],
                };
                Ok((p, o.wektor()))
            }
            OsObr::Dwa(a, b) => {
                let (a, b) = (self.pkt3(a)?, self.pkt3(b)?);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                if dlugosc(d) < 1e-9 {
                    return Err("oś obrotu ma zerową długość (dwa takie same punkty)".into());
                }
                Ok((a, d))
            }
        }
    }
}

fn przesun_kontur(k: &Kontur, v: [f64; 3]) -> Kontur {
    let p = |a: &[f64; 3]| [a[0] + v[0], a[1] + v[1], a[2] + v[2]];
    Kontur {
        zamkniety: k.zamkniety,
        elementy: k
            .elementy
            .iter()
            .map(|e| match e {
                Element::Linia(a, b) => Element::Linia(p(a), p(b)),
                Element::Luk(a, b, c) => Element::Luk(p(a), p(b), p(c)),
                Element::Okrag { srodek, normalna, r } => Element::Okrag { srodek: p(srodek), normalna: *normalna, r: *r },
            })
            .collect(),
    }
}
