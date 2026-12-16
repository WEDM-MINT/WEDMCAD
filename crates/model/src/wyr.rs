//! Leksyka i wyrazenia z jednostkami (mm domyslnie; m, cm; kat: deg/st/rad -> stopnie).

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Num(f64),
    Id(String),
    Tekst(String),
    S(char),
    Ge,
    Le,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub t: T,
    /// przed tokenem byla spacja (lub poczatek)
    pub przed: bool,
    /// po tokenie jest spacja (lub koniec)
    pub po: bool,
}

/// Usuwa polskie znaki i zmniejsza litery (dla slow kluczowych).
pub fn norm(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ą' | 'Ą' => 'a',
            'ć' | 'Ć' => 'c',
            'ę' | 'Ę' => 'e',
            'ł' | 'Ł' => 'l',
            'ń' | 'Ń' => 'n',
            'ó' | 'Ó' => 'o',
            'ś' | 'Ś' => 's',
            'ź' | 'Ź' | 'ż' | 'Ż' => 'z',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

fn jest_id_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}
fn jest_id(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Rozbija jedna logiczna linie (bez komentarzy) na tokeny.
pub fn leksyka(s: &str) -> Result<Vec<Tok>, String> {
    let ch: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out: Vec<Tok> = vec![];
    let mut spacja = true;
    while i < ch.len() {
        let c = ch[i];
        if c.is_whitespace() {
            spacja = true;
            if let Some(l) = out.last_mut() {
                l.po = true;
            }
            i += 1;
            continue;
        }
        let t;
        if c.is_ascii_digit() || (c == '.' && i + 1 < ch.len() && ch[i + 1].is_ascii_digit()) {
            let st = i;
            while i < ch.len() && (ch[i].is_ascii_digit() || ch[i] == '.') {
                i += 1;
            }
            if i < ch.len() && (ch[i] == 'e' || ch[i] == 'E') {
                let mut j = i + 1;
                if j < ch.len() && (ch[j] == '+' || ch[j] == '-') {
                    j += 1;
                }
                if j < ch.len() && ch[j].is_ascii_digit() {
                    while j < ch.len() && ch[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let txt: String = ch[st..i].iter().collect();
            let v: f64 = txt.parse().map_err(|_| format!("niepoprawna liczba '{}'", txt))?;
            t = T::Num(v);
        } else if jest_id_start(c) {
            let st = i;
            while i < ch.len() && (jest_id(ch[i]) || (ch[i] == '.' && i + 1 < ch.len() && jest_id_start(ch[i + 1]))) {
                i += 1;
            }
            t = T::Id(ch[st..i].iter().collect());
        } else if c == '"' || c == '\'' {
            let q = c;
            i += 1;
            let st = i;
            while i < ch.len() && ch[i] != q {
                i += 1;
            }
            if i >= ch.len() {
                return Err("niezamkniety cudzysłów".into());
            }
            t = T::Tekst(ch[st..i].iter().collect());
            i += 1;
        } else if c == '>' && i + 1 < ch.len() && ch[i + 1] == '=' {
            t = T::Ge;
            i += 2;
        } else if c == '<' && i + 1 < ch.len() && ch[i + 1] == '=' {
            t = T::Le;
            i += 2;
        } else if "+-*/^(),=:;<>".contains(c) {
            t = T::S(c);
            i += 1;
        } else {
            return Err(format!("niedozwolony znak '{}'", c));
        }
        out.push(Tok { t, przed: spacja, po: false });
        spacja = false;
    }
    if let Some(l) = out.last_mut() {
        l.po = true;
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub enum Wyr {
    Num(f64),
    Zm(String),
    Un(char, Box<Wyr>),
    Bin(char, Box<Wyr>, Box<Wyr>),
    Fun(String, Vec<Wyr>),
}

pub fn jednostka(n: &str) -> Option<f64> {
    match norm(n).as_str() {
        "mm" => Some(1.0),
        "cm" => Some(10.0),
        "m" => Some(1000.0),
        "deg" | "st" => Some(1.0),
        "rad" => Some(180.0 / std::f64::consts::PI),
        _ => None,
    }
}

/// Strumien tokenow z pozycja.
pub struct Strumien<'a> {
    pub t: &'a [Tok],
    pub p: usize,
}

impl<'a> Strumien<'a> {
    pub fn nowy(t: &'a [Tok]) -> Self {
        Strumien { t, p: 0 }
    }
    pub fn koniec(&self) -> bool {
        self.p >= self.t.len()
    }
    pub fn podglad(&self) -> Option<&'a Tok> {
        self.t.get(self.p)
    }
    pub fn nast(&mut self) -> Option<&'a Tok> {
        let r = self.t.get(self.p);
        if r.is_some() {
            self.p += 1;
        }
        r
    }
    pub fn jest_sym(&self, c: char) -> bool {
        matches!(self.podglad(), Some(Tok { t: T::S(x), .. }) if *x == c)
    }
    pub fn bierz_sym(&mut self, c: char) -> bool {
        if self.jest_sym(c) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    pub fn wymagaj_sym(&mut self, c: char) -> Result<(), String> {
        if self.bierz_sym(c) {
            Ok(())
        } else {
            Err(format!("oczekiwano '{}'{}", c, self.gdzie()))
        }
    }
    pub fn gdzie(&self) -> String {
        match self.podglad() {
            Some(t) => format!(", a jest {}", opis(&t.t)),
            None => ", a linia się skończyła".into(),
        }
    }
    /// slowo kluczowe (po normalizacji), bez zjadania
    pub fn jest_slowo(&self, s: &str) -> bool {
        matches!(self.podglad(), Some(Tok { t: T::Id(x), .. }) if norm(x) == s)
    }
    pub fn bierz_slowo(&mut self, s: &str) -> bool {
        if self.jest_slowo(s) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    pub fn id(&mut self, co: &str) -> Result<String, String> {
        match self.nast() {
            Some(Tok { t: T::Id(x), .. }) => Ok(x.clone()),
            Some(t) => Err(format!("oczekiwano {} a jest {}", co, opis(&t.t))),
            None => Err(format!("oczekiwano {} a linia się skończyła", co)),
        }
    }
    pub fn tekst(&mut self, co: &str) -> Result<String, String> {
        match self.nast() {
            Some(Tok { t: T::Tekst(x), .. }) => Ok(x.clone()),
            _ => Err(format!("oczekiwano {} w cudzysłowie", co)),
        }
    }

    // ----- wyrazenia -----
    pub fn wyr(&mut self) -> Result<Wyr, String> {
        self.dodawanie()
    }
    fn dodawanie(&mut self) -> Result<Wyr, String> {
        let mut l = self.mnozenie()?;
        loop {
            let op = match self.podglad() {
                Some(Tok { t: T::S(c), przed, po, .. }) if (*c == '+' || *c == '-') && !(*przed && !*po) => *c,
                _ => break,
            };
            self.p += 1;
            let r = self.mnozenie()?;
            l = Wyr::Bin(op, Box::new(l), Box::new(r));
        }
        Ok(l)
    }
    fn mnozenie(&mut self) -> Result<Wyr, String> {
        let mut l = self.unarny()?;
        loop {
            let op = match self.podglad() {
                Some(Tok { t: T::S(c), .. }) if *c == '*' || *c == '/' => *c,
                _ => break,
            };
            self.p += 1;
            let r = self.unarny()?;
            l = Wyr::Bin(op, Box::new(l), Box::new(r));
        }
        Ok(l)
    }
    fn unarny(&mut self) -> Result<Wyr, String> {
        if let Some(Tok { t: T::S(c), .. }) = self.podglad() {
            if *c == '-' || *c == '+' {
                let c = *c;
                self.p += 1;
                let w = self.unarny()?;
                return Ok(Wyr::Un(c, Box::new(w)));
            }
        }
        self.potega()
    }
    fn potega(&mut self) -> Result<Wyr, String> {
        let a = self.atom()?;
        if self.bierz_sym('^') {
            let b = self.unarny()?;
            return Ok(Wyr::Bin('^', Box::new(a), Box::new(b)));
        }
        Ok(a)
    }
    fn atom(&mut self) -> Result<Wyr, String> {
        match self.nast() {
            Some(Tok { t: T::Num(v), .. }) => {
                let mut w = Wyr::Num(*v);
                // jednostka bezposrednio po liczbie (takze po spacji)
                if let Some(Tok { t: T::Id(u), .. }) = self.podglad() {
                    if let Some(k) = jednostka(u) {
                        self.p += 1;
                        w = Wyr::Bin('*', Box::new(w), Box::new(Wyr::Num(k)));
                    }
                }
                Ok(w)
            }
            Some(Tok { t: T::Id(n), .. }) => {
                if self.jest_sym('(') {
                    self.p += 1;
                    let mut a = vec![];
                    if !self.bierz_sym(')') {
                        loop {
                            a.push(self.wyr()?);
                            if self.bierz_sym(')') {
                                break;
                            }
                            self.wymagaj_sym(',')?;
                        }
                    }
                    Ok(Wyr::Fun(norm(n), a))
                } else {
                    Ok(Wyr::Zm(n.clone()))
                }
            }
            Some(Tok { t: T::S('('), .. }) => {
                let w = self.wyr()?;
                self.wymagaj_sym(')')?;
                // jednostka po nawiasie, np. (L/2) m
                if let Some(Tok { t: T::Id(u), .. }) = self.podglad() {
                    if let Some(k) = jednostka(u) {
                        self.p += 1;
                        return Ok(Wyr::Bin('*', Box::new(w), Box::new(Wyr::Num(k))));
                    }
                }
                Ok(w)
            }
            Some(t) => Err(format!("w wyrażeniu oczekiwano liczby lub nazwy, a jest {}", opis(&t.t))),
            None => Err("wyrażenie jest niepełne (linia się skończyła)".into()),
        }
    }
    /// punkt: wyr,wyr[,wyr]
    pub fn punkt(&mut self, wymiar: usize) -> Result<Vec<Wyr>, String> {
        let mut v = vec![self.wyr()?];
        for _ in 1..wymiar {
            self.wymagaj_sym(',').map_err(|e| format!("punkt ma mieć {} współrzędne rozdzielone przecinkami: {}", wymiar, e))?;
            v.push(self.wyr()?);
        }
        Ok(v)
    }
}

pub fn opis(t: &T) -> String {
    match t {
        T::Num(v) => format!("liczba {}", v),
        T::Id(s) => format!("'{}'", s),
        T::Tekst(s) => format!("tekst \"{}\"", s),
        T::S(c) => format!("znak '{}'", c),
        T::Ge => "'>='".into(),
        T::Le => "'<='".into(),
    }
}

pub type Srodowisko = HashMap<String, f64>;

pub fn oblicz(w: &Wyr, env: &Srodowisko) -> Result<f64, String> {
    let v = match w {
        Wyr::Num(v) => *v,
        Wyr::Zm(n) => {
            if n == "pi" || n == "PI" {
                std::f64::consts::PI
            } else {
                *env.get(n).ok_or_else(|| format!("nieznany parametr '{}'", n))?
            }
        }
        Wyr::Un(c, a) => {
            let x = oblicz(a, env)?;
            if *c == '-' {
                -x
            } else {
                x
            }
        }
        Wyr::Bin(c, a, b) => {
            let (x, y) = (oblicz(a, env)?, oblicz(b, env)?);
            match c {
                '+' => x + y,
                '-' => x - y,
                '*' => x * y,
                '/' => {
                    if y == 0.0 {
                        return Err("dzielenie przez zero".into());
                    }
                    x / y
                }
                '^' => x.powf(y),
                _ => unreachable!(),
            }
        }
        Wyr::Fun(f, a) => {
            let arg = |i: usize| -> Result<f64, String> {
                a.get(i).ok_or_else(|| format!("funkcja {} wymaga więcej argumentów", f)).and_then(|w| oblicz(w, env))
            };
            match f.as_str() {
                "sqrt" => {
                    let x = arg(0)?;
                    if x < 0.0 {
                        return Err("pierwiastek z liczby ujemnej".into());
                    }
                    x.sqrt()
                }
                "sin" => arg(0)?.to_radians().sin(),
                "cos" => arg(0)?.to_radians().cos(),
                "tan" => arg(0)?.to_radians().tan(),
                "asin" => arg(0)?.asin().to_degrees(),
                "acos" => arg(0)?.acos().to_degrees(),
                "atan" => arg(0)?.atan().to_degrees(),
                "atan2" => arg(0)?.atan2(arg(1)?).to_degrees(),
                "abs" => arg(0)?.abs(),
                "min" => arg(0)?.min(arg(1)?),
                "max" => arg(0)?.max(arg(1)?),
                "round" | "zaokr" => arg(0)?.round(),
                "floor" => arg(0)?.floor(),
                "ceil" => arg(0)?.ceil(),
                "pow" => arg(0)?.powf(arg(1)?),
                "ln" => arg(0)?.ln(),
                "log" => arg(0)?.log10(),
                _ => return Err(format!("nieznana funkcja '{}'", f)),
            }
        }
    };
    if !v.is_finite() {
        return Err("wynik wyrażenia nie jest liczbą skończoną".into());
    }
    Ok(v)
}

/// Wyrazenie z napisu (do `ustaw` i parametrow z wiersza polecen).
pub fn wyr_z_napisu(s: &str) -> Result<Wyr, String> {
    let t = leksyka(s)?;
    let mut st = Strumien::nowy(&t);
    let w = st.wyr()?;
    if !st.koniec() {
        return Err(format!("nadmiarowe znaki w wyrażeniu{}", st.gdzie()));
    }
    Ok(w)
}

#[cfg(test)]
mod testy {
    use super::*;
    fn ev(s: &str) -> f64 {
        let mut e = Srodowisko::new();
        e.insert("L".into(), 24000.0);
        oblicz(&wyr_z_napisu(s).unwrap(), &e).unwrap()
    }
    #[test]
    fn jednostki_i_dzialania() {
        assert_eq!(ev("24 m"), 24000.0);
        assert_eq!(ev("0.3 m"), 300.0);
        assert_eq!(ev("L/20"), 1200.0);
        assert_eq!(ev("2*(3+4)"), 14.0);
        assert_eq!(ev("-5 + 2"), -3.0);
        assert!((ev("sin(30)") - 0.5).abs() < 1e-12);
        assert!((ev("90 deg") - 90.0).abs() < 1e-12);
        assert!((ev("1 rad") - 57.29577951308232).abs() < 1e-9);
        assert_eq!(ev("2^3"), 8.0);
        assert_eq!(ev("1.5 cm"), 15.0);
    }
    #[test]
    fn bledy() {
        assert!(wyr_z_napisu("2 +").is_err());
        let e = Srodowisko::new();
        assert!(oblicz(&wyr_z_napisu("1/0").unwrap(), &e).is_err());
        assert!(oblicz(&wyr_z_napisu("x").unwrap(), &e).is_err());
    }
}
