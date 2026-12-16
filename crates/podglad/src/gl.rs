//! Rysowanie OpenGL (glow): trojkaty z cieniowaniem, linie. Dane w wspolrzednych wzglednych do `origin`.
use crate::siatka::Wierz;
use eframe::glow::{self, HasContext};
use std::collections::HashMap;
use std::sync::Arc;

const VS: &str = r#"#version 330 core
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNrm;
layout(location=2) in vec4 aCol;
uniform mat4 uVP;
uniform mat3 uRot;
uniform vec3 uOff;
out vec4 vCol;
out vec3 vN;
out vec3 vRel;
void main(){
    vRel = aPos + uOff;
    gl_Position = uVP * vec4(aPos + uOff, 1.0);
    vCol = aCol;
    vN = uRot * aNrm;
}
"#;
const FS: &str = r#"#version 330 core
in vec4 vCol;
in vec3 vN;
in vec3 vRel;
uniform float uLit;
uniform float uTnij;
uniform vec4 uCiecie;
uniform float uKrycie;
out vec4 oCol;
void main(){
    // przekroj: odcieta czesc znika, przez otwor widac tylne sciany - to one sa przekrojem (kreskowanie jak na rysunku)
    if (uTnij > 0.5) {
        if (dot(uCiecie.xyz, vRel) > uCiecie.w) discard;
        if (!gl_FrontFacing && uLit > 0.5) {
            bool kreska = mod(gl_FragCoord.x + gl_FragCoord.y, 7.0) < 1.4;
            vec3 jasny = mix(vCol.rgb, vec3(1.0), 0.25);
            oCol = vec4(kreska ? vCol.rgb * 0.35 : jasny, 1.0);
            return;
        }
    }
    float s = 1.0;
    if (uLit > 0.5) {
        vec3 n = normalize(vN);
        float d = abs(dot(n, normalize(vec3(0.35, 0.5, 0.8))));
        s = 0.28 + 0.72 * d;
    }
    // krawedzie zasloniete przezroczysta bryla (uKrycie < 1): jasnoszare - czarne ginely na ciemnym tle
    vec3 c = (uKrycie < 0.999 && uLit < 0.5) ? vec3(0.66, 0.68, 0.72) : vCol.rgb * s;
    oCol = vec4(c, vCol.a * uKrycie);
}
"#;

/// Obraz wstawiony jako podklad (`okno/obrazy.rs`): prostokat z tekstura, rogi podawane co klatke jako uniform.
const VS_OBRAZ: &str = r#"#version 330 core
uniform mat4 uVP;
uniform vec3 uRog[4];
out vec2 vUV;
const int IDX[6] = int[6](0, 1, 2, 0, 2, 3);
const vec2 UV[4] = vec2[4](vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0));
void main(){
    int i = IDX[gl_VertexID];
    gl_Position = uVP * vec4(uRog[i], 1.0);
    vUV = UV[i];
}
"#;
const FS_OBRAZ: &str = r#"#version 330 core
in vec2 vUV;
uniform sampler2D uTex;
uniform float uKrycie;
out vec4 oCol;
void main(){
    vec4 c = texture(uTex, vUV);
    oCol = vec4(c.rgb, c.a * uKrycie);
}
"#;

/// Obraz do narysowania w tej klatce.
pub struct ObrazRys {
    pub klucz: String,
    /// lewy dolny, prawy dolny, prawy gorny, lewy gorny (swiat)
    pub rogi: [[f64; 3]; 4],
    pub krycie: f32,
    pub na_wierzchu: bool,
}

pub struct Bufor {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    pub n: i32,
}

pub struct Obiekt {
    pub origin: [f64; 3],
    pub trojkaty: Option<Bufor>,
    pub krawedzie: Option<Bufor>,
    /// (warstwa, pierwszy wierzcholek, liczba) - linie podkladu posortowane wg warstwy;
    /// w modelu: trojkaty bryl przezroczystych (indeks bryly, pierwszy, liczba)
    pub zakresy: Vec<(usize, i32, i32)>,
    /// model: srodek kazdego zakresu (wzgledem `origin`) - do kolejnosci rysowania od najdalszej
    pub srodki: Vec<[f32; 3]>,
}

/// Dane przygotowane na CPU, czekajace na wgranie na GPU.
pub struct DaneObiektu {
    pub origin: [f64; 3],
    pub trojkaty: Vec<Wierz>,
    pub linie: Vec<Wierz>,
    pub zakresy: Vec<(usize, i32, i32)>,
}

/// `None` = bez zmian; `Some(None)` = usun; `Some(Some(d))` = ustaw.
#[derive(Default)]
pub struct Scena {
    pub model: Option<Option<DaneObiektu>>,
    pub podklad: Option<Option<DaneObiektu>>,
    pub plyta: Option<Option<DaneObiektu>>,
    /// tekstury obrazow do wgrania (klucz, piksele) i do usuniecia
    pub tekstury: Vec<(String, Arc<image::RgbaImage>)>,
    pub usun_tekstury: Vec<String>,
}

pub struct Gpu {
    prog: glow::Program,
    prog_obraz: glow::Program,
    pusty_vao: glow::VertexArray,
    tekstury: HashMap<String, glow::Texture>,
    pub model: Option<Obiekt>,
    pub podklad: Option<Obiekt>,
    pub plyta: Option<Obiekt>,
}

fn bajty(v: &[Wierz]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

unsafe fn bufor(gl: &glow::Context, v: &[Wierz]) -> Option<Bufor> {
    if v.is_empty() { return None; }
    let vao = gl.create_vertex_array().ok()?;
    let vbo = gl.create_buffer().ok()?;
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bajty(v), glow::STATIC_DRAW);
    let st = std::mem::size_of::<Wierz>() as i32;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, st, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, st, 12);
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, st, 24);
    gl.bind_vertex_array(None);
    Some(Bufor { vao, vbo, n: v.len() as i32 })
}

unsafe fn zwolnij(gl: &glow::Context, o: Obiekt) {
    for b in [o.trojkaty, o.krawedzie].into_iter().flatten() {
        gl.delete_buffer(b.vbo);
        gl.delete_vertex_array(b.vao);
    }
}

impl Gpu {
    pub fn nowy(gl: &glow::Context) -> Result<Gpu, String> {
        unsafe {
            let prog = program(gl, VS, FS)?;
            let prog_obraz = program(gl, VS_OBRAZ, FS_OBRAZ)?;
            let pusty_vao = gl.create_vertex_array()?;
            Ok(Gpu { prog, prog_obraz, pusty_vao, tekstury: HashMap::new(), model: None, podklad: None, plyta: None })
        }
    }
}

unsafe fn program(gl: &glow::Context, vs: &str, fs: &str) -> Result<glow::Program, String> {
        {
            let prog = gl.create_program()?;
            let mut shs = vec![];
            for (typ, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                let sh = gl.create_shader(typ)?;
                gl.shader_source(sh, src);
                gl.compile_shader(sh);
                if !gl.get_shader_compile_status(sh) {
                    return Err(format!("shader: {}", gl.get_shader_info_log(sh)));
                }
                gl.attach_shader(prog, sh);
                shs.push(sh);
            }
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) { return Err(format!("program: {}", gl.get_program_info_log(prog))); }
            for sh in shs { gl.detach_shader(prog, sh); gl.delete_shader(sh); }
            Ok(prog)
        }
}

impl Gpu {

    pub fn wgraj(&mut self, gl: &glow::Context, s: Scena) {
        unsafe {
            for k in &s.usun_tekstury {
                if let Some(t) = self.tekstury.remove(k) { gl.delete_texture(t); }
            }
            for (k, img) in &s.tekstury {
                if let Some(t) = self.tekstury.remove(k) { gl.delete_texture(t); }
                let Ok(t) = gl.create_texture() else { continue };
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, img.width() as i32, img.height() as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, Some(img.as_raw()));
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
                gl.bind_texture(glow::TEXTURE_2D, None);
                self.tekstury.insert(k.clone(), t);
            }
            for (stary, zmiana) in [(&mut self.model, s.model), (&mut self.podklad, s.podklad), (&mut self.plyta, s.plyta)] {
                let nowy = match zmiana { Some(n) => n, None => continue };
                if let Some(o) = stary.take() { zwolnij(gl, o); }
                if let Some(d) = nowy {
                    let srodki = d.zakresy.iter().map(|&(_, p, n)| {
                        let w = d.trojkaty.get(p.max(0) as usize..(p + n).max(0) as usize).unwrap_or(&[]);
                        let mut c = [0.0f32; 3];
                        for v in w { for k in 0..3 { c[k] += v.poz[k]; } }
                        c.map(|x| x / w.len().max(1) as f32)
                    }).collect();
                    *stary = Some(Obiekt {
                        srodki,
                        origin: d.origin,
                        trojkaty: bufor(gl, &d.trojkaty),
                        krawedzie: bufor(gl, &d.linie),
                        zakresy: d.zakresy,
                    });
                }
            }
        }
    }

    /// `eye` - pozycja oka (f64), `widoczne[warstwa]` - widocznosc warstw podkladu, `drobna_siatka` - linie plyty co 1 mm,
    /// `ciecie` - przekroj modelu (n, d wzgledem oka): znika czesc n·p > d.
    #[allow(clippy::too_many_arguments)]
    pub fn rysuj(&self, gl: &glow::Context, vp: &[f32; 16], rot: &[f32; 9], eye: [f64; 3], widoczne: &[bool], model: bool, podklad: bool, drobna_siatka: bool, ciecie: Option<([f32; 3], f32)>, obrazy: &[ObrazRys]) {
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.prog));
            let loc = |n: &str| gl.get_uniform_location(self.prog, n);
            gl.uniform_matrix_4_f32_slice(loc("uVP").as_ref(), false, vp);
            gl.uniform_matrix_3_f32_slice(loc("uRot").as_ref(), false, rot);
            let u_off = loc("uOff");
            let u_lit = loc("uLit");
            let u_tnij = loc("uTnij");
            let u_krycie = loc("uKrycie");
            gl.uniform_1_f32(u_krycie.as_ref(), 1.0);
            if let Some((n, d)) = ciecie { gl.uniform_4_f32(loc("uCiecie").as_ref(), n[0], n[1], n[2], d); }
            gl.uniform_1_f32(u_tnij.as_ref(), if ciecie.is_some() { 1.0 } else { 0.0 });
            let off = |o: &Obiekt| [(o.origin[0] - eye[0]) as f32, (o.origin[1] - eye[1]) as f32, (o.origin[2] - eye[2]) as f32];

            if model {
                if let Some(o) = &self.model {
                    let f = off(o);
                    gl.uniform_3_f32(u_off.as_ref(), f[0], f[1], f[2]);
                    let krawedzie = |krycie: f32| if let Some(b) = &o.krawedzie {
                        gl.uniform_1_f32(u_lit.as_ref(), 0.0);
                        gl.uniform_1_f32(u_krycie.as_ref(), krycie);
                        gl.bind_vertex_array(Some(b.vao));
                        gl.draw_arrays(glow::LINES, 0, b.n);
                        gl.uniform_1_f32(u_krycie.as_ref(), 1.0);
                    };
                    if let Some(b) = &o.trojkaty {
                        gl.enable(glow::POLYGON_OFFSET_FILL);
                        gl.polygon_offset(1.0, 1.0);
                        gl.uniform_1_f32(u_lit.as_ref(), 1.0);
                        gl.bind_vertex_array(Some(b.vao));
                        // bryly nieprzezroczyste (poczatek bufora)
                        let n_pelne = o.zakresy.iter().map(|z| z.1).min().unwrap_or(b.n);
                        gl.draw_arrays(glow::TRIANGLES, 0, n_pelne);
                        if !o.zakresy.is_empty() {
                            // przezroczyste (prosba 29.11: przy wielu scianach ginal ksztalt): krawedzie zasloniete przezroczysta
                            // bryla rysowane najpierw, przygaszone - przeswituja przez nia slabiej niz widoczne
                            gl.disable(glow::POLYGON_OFFSET_FILL);
                            gl.enable(glow::BLEND);
                            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                            krawedzie(0.6);
                            gl.enable(glow::POLYGON_OFFSET_FILL);
                            gl.uniform_1_f32(u_lit.as_ref(), 1.0);
                            gl.bind_vertex_array(Some(b.vao));
                            // od najdalszej bryly; w kazdej tylko najblizsza warstwa scian (najpierw sama glebokosc),
                            // zeby sciany wewnetrzne i tylne nie mieszaly sie w przypadkowej kolejnosci w jedna plame
                            let mut kol: Vec<usize> = (0..o.zakresy.len()).collect();
                            let odl = |i: usize| { let c = o.srodki.get(i).copied().unwrap_or([0.0; 3]); (0..3).map(|k| (c[k] + f[k]).powi(2)).sum::<f32>() };
                            kol.sort_by(|a, b| odl(*b).total_cmp(&odl(*a)));
                            for i in kol {
                                let (_, p, n) = o.zakresy[i];
                                gl.color_mask(false, false, false, false);
                                gl.draw_arrays(glow::TRIANGLES, p, n);
                                gl.color_mask(true, true, true, true);
                                gl.depth_mask(false);
                                gl.draw_arrays(glow::TRIANGLES, p, n);
                                gl.depth_mask(true);
                            }
                            gl.disable(glow::BLEND);
                        }
                        gl.disable(glow::POLYGON_OFFSET_FILL);
                    }
                    krawedzie(1.0);
                }
            }
            gl.uniform_1_f32(u_tnij.as_ref(), 0.0); // plyta i podklad bez przekroju
            // plyta robocza: wypelnienie odsuniete w glab (dol modelu na z=0 wygrywa), siatka na wierzchu plyty
            if let Some(o) = &self.plyta {
                let f = off(o);
                gl.uniform_3_f32(u_off.as_ref(), f[0], f[1], f[2]);
                gl.uniform_1_f32(u_lit.as_ref(), 0.0);
                if let Some(b) = &o.trojkaty {
                    // polprzezroczysta (prosba 29.11): bryla pod plyta przeswituje; rysowana po modelu, bez zapisu glebokosci
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.depth_mask(false);
                    gl.enable(glow::POLYGON_OFFSET_FILL);
                    gl.polygon_offset(3.0, 3.0);
                    gl.bind_vertex_array(Some(b.vao));
                    gl.draw_arrays(glow::TRIANGLES, 0, b.n);
                    gl.disable(glow::POLYGON_OFFSET_FILL);
                    gl.depth_mask(true);
                    gl.disable(glow::BLEND);
                }
                if let Some(b) = &o.krawedzie {
                    gl.bind_vertex_array(Some(b.vao));
                    for &(z, pierwszy, ile) in &o.zakresy {
                        if z == 0 && !drobna_siatka { continue; }
                        gl.draw_arrays(glow::LINES, pierwszy, ile);
                    }
                }
            }
            if podklad {
                if let Some(o) = &self.podklad {
                    let f = off(o);
                    gl.uniform_3_f32(u_off.as_ref(), f[0], f[1], f[2]);
                    gl.uniform_1_f32(u_lit.as_ref(), 0.0);
                    if let Some(b) = &o.krawedzie {
                        gl.bind_vertex_array(Some(b.vao));
                        // laczenie sasiednich widocznych zakresow w jedno wywolanie
                        let mut start: Option<(i32, i32)> = None;
                        for &(w, pierwszy, ile) in &o.zakresy {
                            let wid = widoczne.get(w).copied().unwrap_or(true);
                            match (&mut start, wid) {
                                (Some((p, n)), true) if *p + *n == pierwszy => *n += ile,
                                (s, true) => {
                                    if let Some((p, n)) = s.take() { gl.draw_arrays(glow::LINES, p, n); }
                                    *s = Some((pierwszy, ile));
                                }
                                (s, false) => { if let Some((p, n)) = s.take() { gl.draw_arrays(glow::LINES, p, n); } }
                            }
                        }
                        if let Some((p, n)) = start { gl.draw_arrays(glow::LINES, p, n); }
                    }
                }
            }
            self.rysuj_obrazy(gl, vp, eye, obrazy);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.disable(glow::DEPTH_TEST);
        }
    }

    /// Obrazy po modelu i plycie: polprzezroczyste, bez zapisu glebokosci (bryla przed obrazem go zaslania,
    /// bryla za obrazem przeswituje); "na wierzchu" bez testu glebokosci.
    unsafe fn rysuj_obrazy(&self, gl: &glow::Context, vp: &[f32; 16], eye: [f64; 3], obrazy: &[ObrazRys]) {
        if obrazy.is_empty() { return; }
        gl.use_program(Some(self.prog_obraz));
        let loc = |n: &str| gl.get_uniform_location(self.prog_obraz, n);
        gl.uniform_matrix_4_f32_slice(loc("uVP").as_ref(), false, vp);
        gl.uniform_1_i32(loc("uTex").as_ref(), 0);
        let (u_rog, u_krycie) = (loc("uRog"), loc("uKrycie"));
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_vertex_array(Some(self.pusty_vao));
        // najpierw zwykle, potem na wierzchu
        for wierzch in [false, true] {
            if wierzch { gl.disable(glow::DEPTH_TEST); } else { gl.enable(glow::DEPTH_TEST); }
            for o in obrazy.iter().filter(|o| o.na_wierzchu == wierzch) {
                let Some(t) = self.tekstury.get(&o.klucz) else { continue };
                let r: Vec<f32> = o.rogi.iter().flat_map(|p| (0..3).map(move |i| (p[i] - eye[i]) as f32)).collect();
                gl.uniform_3_f32_slice(u_rog.as_ref(), &r);
                gl.uniform_1_f32(u_krycie.as_ref(), o.krycie);
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }
        }
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_mask(true);
        gl.disable(glow::BLEND);
    }
}
