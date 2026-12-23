//! Cache de imagens: as embutidas e vetoriais sao feitas na hora; capas sao lidas
//! e reduzidas fora da thread da interface. So ficam as visiveis mais uma pequena LRU.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use gpui::RenderImage;
use image::imageops::{FilterType, crop_imm, resize};
use image::{Frame, RgbaImage};
use resvg::tiny_skia;

use crate::geom::{Rect, rect};
use crate::ui::ImgKey;
use crate::vector;

/// Imagens que podem ficar em memoria para alem das visiveis.
const BUDGET: usize = 24 * 1024 * 1024;
/// Quadros sem uso ate um fundo recolorido sair.
const STALE: u64 = 90;
/// Leituras em simultaneo.
pub const PARALLEL: usize = 4;

macro_rules! demo {
    ($($n:literal),*) => { &[$(($n, include_bytes!(concat!("../assets/demo/", $n, ".jpg")))),*] };
}
const DEMO: &[(&str, &[u8])] = demo!(
    "alanwake",
    "apex",
    "banner",
    "celeste",
    "diablo",
    "dicey",
    "farcry6",
    "fortnite",
    "forza",
    "hades",
    "halo",
    "hike",
    "hollow",
    "mirage",
    "overwatch",
    "rocket",
    "sims4",
    "stardew",
    "starfield",
    "witcher"
);

macro_rules! avatars {
    ($($n:literal),*) => { &[$(($n, include_bytes!(concat!("../assets/avatars/", $n, ".png")))),*] };
}
/// Os desenhos novos; o peixe e o "av1" de sempre.
const AVATARS: &[(&str, &[u8])] = avatars!(
    "orbe",
    "planeta",
    "cometa",
    "cristal",
    "agua-viva",
    "golfinho",
    "robo",
    "disco",
    "nave",
    "concha"
);

pub fn avatar_bytes(id: &str) -> &'static [u8] {
    AVATARS
        .iter()
        .find(|a| a.0 == id)
        .map_or_else(|| asset("av1"), |a| a.1)
}

fn asset(name: &str) -> &'static [u8] {
    macro_rules! assets {
        ($($n:literal),*) => { match name { $($n => include_bytes!(concat!("../assets/img/", $n, ".png")),)* _ => &[] } };
    }
    assets!(
        "aurora",
        "beams",
        "band",
        "decor_home",
        "decor_inner",
        "av1"
    )
}

enum Slot {
    Loading,
    Ready {
        img: Arc<RenderImage>,
        bytes: usize,
        used: u64,
    },
    Failed,
}

pub enum Lookup {
    Ready(Arc<RenderImage>),
    Loading,
    Failed,
}

/// O que ocupa o mesmo lugar no ecra: enquanto se faz uma versao nova (outro tema,
/// outro tamanho, outro destaque) continua a ver-se a anterior.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Place {
    Hero,
    Back(&'static str),
    Art(std::path::PathBuf, u8),
    Avatar(&'static str),
}

fn place(key: &ImgKey) -> Option<Place> {
    match key {
        ImgKey::Tapered { .. } => Some(Place::Hero),
        ImgKey::Asset(name) | ImgKey::Tinted { name, .. } => Some(Place::Back(name)),
        // A faixa, um destaque largo e uma capa alta nao se trocam entre si.
        ImgKey::Art { src, w, h } => {
            let shape = if *w > 4 * *h { 2 } else { u8::from(w > h) };
            Some(Place::Art(src.clone(), shape))
        }
        ImgKey::Avatar { id, .. } => Some(Place::Avatar(id)),
        ImgKey::Vector { .. } | ImgKey::Mist(_) => None,
    }
}

#[derive(Default)]
pub struct Images {
    /// A ultima imagem mostrada em cada lugar.
    shown: HashMap<Place, ImgKey>,
    slots: HashMap<ImgKey, Slot>,
    frame: u64,
    /// Pedidas e ainda nao entregues a uma thread.
    queue: Vec<ImgKey>,
    pub running: usize,
}

/// GPUI quer BGRA.
pub fn render_image(mut img: RgbaImage) -> Arc<RenderImage> {
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(img)]))
}

impl Images {
    pub fn next_frame(&mut self) {
        self.frame += 1;
        // O que ficou na fila do quadro anterior ja nao esta necessariamente visivel.
        for key in self.queue.drain(..) {
            self.slots.remove(&key);
        }
    }

    pub fn get(&mut self, key: &ImgKey) -> Lookup {
        let frame = self.frame;
        match self.slots.get_mut(key) {
            Some(Slot::Ready { img, used, .. }) => {
                *used = frame;
                return Lookup::Ready(img.clone());
            }
            Some(Slot::Loading) => return Lookup::Loading,
            Some(Slot::Failed) => return Lookup::Failed,
            None => {}
        }
        match key {
            ImgKey::Asset(_) | ImgKey::Vector { .. } => {
                let img = decode(key);
                self.put(key.clone(), img.map(render_image));
                self.get(key)
            }
            ImgKey::Art { .. }
            | ImgKey::Tapered { .. }
            | ImgKey::Tinted { .. }
            | ImgKey::Avatar { .. } => {
                self.slots.insert(key.clone(), Slot::Loading);
                self.queue.push(key.clone());
                Lookup::Loading
            }
            ImgKey::Mist(_) => Lookup::Failed,
        }
    }

    /// Como `get`, para o que vai ser desenhado: enquanto a imagem pedida se faz,
    /// devolve a que estava naquele lugar.
    pub fn show(&mut self, key: &ImgKey) -> Lookup {
        let found = self.get(key);
        let Some(place) = place(key) else {
            return found;
        };
        match found {
            Lookup::Ready(_) => {
                self.shown.insert(place, key.clone());
                found
            }
            Lookup::Loading => {
                let frame = self.frame;
                let before = self.shown.get(&place).and_then(|k| self.slots.get_mut(k));
                match before {
                    Some(Slot::Ready { img, used, .. }) => {
                        *used = frame;
                        Lookup::Ready(img.clone())
                    }
                    _ => Lookup::Loading,
                }
            }
            Lookup::Failed => Lookup::Failed,
        }
    }

    /// (imagens prontas, imagens que falharam)
    #[cfg(any(debug_assertions, feature = "script"))]
    pub fn counts(&self) -> (usize, usize) {
        let ready = self
            .slots
            .values()
            .filter(|s| matches!(s, Slot::Ready { .. }))
            .count();
        let failed = self
            .slots
            .values()
            .filter(|s| matches!(s, Slot::Failed))
            .count();
        (ready, failed)
    }

    /// Proximo trabalho para uma thread, se houver vaga.
    pub fn take_job(&mut self) -> Option<ImgKey> {
        if self.running >= PARALLEL || self.queue.is_empty() {
            return None;
        }
        self.running += 1;
        Some(self.queue.remove(0))
    }

    pub fn put(&mut self, key: ImgKey, img: Option<Arc<RenderImage>>) {
        let slot = match img {
            Some(img) => {
                let s = img.size(0);
                let bytes = s.width.0 as usize * s.height.0 as usize * 4;
                Slot::Ready {
                    img,
                    bytes,
                    used: self.frame,
                }
            }
            None => Slot::Failed,
        };
        self.slots.insert(key, slot);
    }

    /// Larga as menos usadas; devolve-as para sairem tambem da memoria da placa grafica.
    pub fn evict(&mut self) -> Vec<Arc<RenderImage>> {
        let mut total: usize = 0;
        let mut old: Vec<(u64, usize, ImgKey)> = Vec::new();
        for (key, slot) in &self.slots {
            if let Slot::Ready { bytes, used, .. } = slot {
                total += bytes;
                if *used < self.frame {
                    old.push((*used, *bytes, key.clone()));
                }
            }
        }
        let mut dropped = Vec::new();
        // Os fundos recoloridos de outro tema nao ficam guardados.
        let stale: Vec<ImgKey> = old
            .iter()
            .filter(|o| matches!(o.2, ImgKey::Tinted { .. }) && self.frame > o.0 + STALE)
            .map(|o| o.2.clone())
            .collect();
        for key in stale {
            if let Some(Slot::Ready { img, bytes, .. }) = self.slots.remove(&key) {
                total -= bytes;
                dropped.push(img);
            }
        }
        old.retain(|o| self.slots.contains_key(&o.2));
        if total <= BUDGET {
            return dropped;
        }
        old.sort_by_key(|o| o.0);
        for (_, bytes, key) in old {
            if total <= BUDGET {
                break;
            }
            total -= bytes;
            if let Some(Slot::Ready { img, .. }) = self.slots.remove(&key) {
                dropped.push(img);
            }
        }
        dropped
    }
}

/// A imagem de um caminho; `w`x`h` e o tamanho a que se quer uma capa gerada.
fn source(src: &Path, w: u32, h: u32) -> Option<RgbaImage> {
    if let Some(made) = crate::cover::render(src, w, h) {
        return made;
    }
    let img = match src.to_str().and_then(|s| s.strip_prefix("demo:")) {
        Some(name) => image::load_from_memory(DEMO.iter().find(|d| d.0 == name)?.1).ok()?,
        None => {
            let bytes = std::fs::read(src).ok()?;
            image::load_from_memory(&bytes).ok()?
        }
    };
    Some(img.to_rgba8())
}

/// Corta para a proporcao pedida e reduz. Corta ao centro, menos nas faixas
/// (mais de 4:1), que sobem um pouco: a arte tem as cabecas acima do meio.
fn cover(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (sw, sh) = img.dimensions();
    let (w, h) = (w.clamp(1, 2048), h.clamp(1, 2048));
    let (cw, ch) = if u64::from(sw) * u64::from(h) > u64::from(sh) * u64::from(w) {
        (
            ((u64::from(sh) * u64::from(w)) / u64::from(h)).max(1) as u32,
            sh,
        )
    } else {
        (
            sw,
            ((u64::from(sw) * u64::from(h)) / u64::from(w)).max(1) as u32,
        )
    };
    let top = if w > 4 * h {
        (u64::from(sh - ch) * 3 / 10) as u32
    } else {
        (sh - ch) / 2
    };
    let part = crop_imm(img, (sw - cw) / 2, top, cw, ch);
    resize(&*part, w, h, FilterType::Triangle)
}

/// Recolore por luminancia: sombra, meio e luz do tema, misturados com o original.
fn tint(mut img: RgbaImage, ramp: [u32; 3], mix: u8) -> RgbaImage {
    let channel = |hex: u32, i: usize| ((hex >> (16 - 8 * i)) & 255) as f32;
    let table: Vec<[f32; 3]> = (0..256)
        .map(|l| {
            let t = l as f32 / 127.5;
            let (a, b, t) = if t < 1.0 {
                (ramp[0], ramp[1], t)
            } else {
                (ramp[1], ramp[2], t - 1.0)
            };
            std::array::from_fn(|i| channel(a, i) + (channel(b, i) - channel(a, i)) * t)
        })
        .collect();
    let k = f32::from(mix) / 100.0;
    for p in img.pixels_mut() {
        let l = (299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2])) / 1000;
        let c = table[l as usize];
        for i in 0..3 {
            p[i] = (f32::from(p[i]) * (1.0 - k) + c[i] * k).round() as u8;
        }
    }
    img
}

/// Os fundos e a nevoa sao esticados muito para alem do seu tamanho. O atlas do
/// GPUI junta as imagens pequenas sem folga e amostra-as com filtro linear: sem
/// margem propria, a borda esticada mistura o texel da imagem vizinha, e a tira
/// pisca cada vez que a vizinhanca muda (a nevoa e carregada 22 vezes por segundo).
/// Por isso levam uma margem de um texel, igual a borda, que fica fora do desenho.
pub fn stretched(key: &ImgKey) -> bool {
    matches!(
        key,
        ImgKey::Asset(_) | ImgKey::Tinted { .. } | ImgKey::Mist(_)
    )
}

/// A imagem com a margem: cada lado repete o texel da borda.
pub fn gutter(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    RgbaImage::from_fn(w + 2, h + 2, |x, y| {
        *img.get_pixel(
            x.saturating_sub(1).min(w - 1),
            y.saturating_sub(1).min(h - 1),
        )
    })
}

/// Onde pintar uma imagem com margem (de `w`x`h`, ja contada a margem) para que o
/// seu interior cubra exatamente `r`.
pub fn gutter_bounds(r: Rect, w: u32, h: u32) -> Rect {
    let tx = r.w / w.saturating_sub(2).max(1) as f32;
    let ty = r.h / h.saturating_sub(2).max(1) as f32;
    rect(r.x - tx, r.y - ty, r.w + 2.0 * tx, r.h + 2.0 * ty)
}

pub fn decode(key: &ImgKey) -> Option<RgbaImage> {
    match key {
        ImgKey::Tinted { name, ramp, mix } => Some(gutter(&tint(
            image::load_from_memory(asset(name)).ok()?.to_rgba8(),
            *ramp,
            *mix,
        ))),
        ImgKey::Asset(name) => Some(gutter(
            &image::load_from_memory(asset(name)).ok()?.to_rgba8(),
        )),
        ImgKey::Avatar { id, side } => {
            let img = image::load_from_memory(avatar_bytes(id)).ok()?.to_rgba8();
            Some(cover(&img, *side, *side))
        }
        ImgKey::Vector { name, w, h } => vector::raster(name, *w, *h),
        ImgKey::Art { src, w, h } => {
            // O banner de demonstracao e uma montagem propria, como no mockup.
            let banner = src.as_os_str() == "demo:hades" && *w > *h * 4;
            let src = if banner {
                Path::new("demo:banner")
            } else {
                src.as_path()
            };
            Some(cover(&source(src, *w, *h)?, *w, *h))
        }
        ImgKey::Tapered { src, w } => {
            let img = src.as_deref().and_then(|s| source(s, *w, *w * 9 / 16));
            Some(tapered(img, *w))
        }
        ImgKey::Mist(_) => None,
    }
}

/// Medidas do ecra em trapezio, em unidades: moldura 310 x 178.75 e margem da sombra.
pub const SCREEN_W: f32 = 310.0;
pub const SCREEN_H: f32 = 10.0 + 300.0 * 9.0 / 16.0;
pub const SCREEN_MARGIN: f32 = 20.0;

fn polygon(pts: &[(f32, f32)], x: f32, y: f32, w: f32, h: f32) -> Option<tiny_skia::Path> {
    let mut b = tiny_skia::PathBuilder::new();
    for (i, (px, py)) in pts.iter().enumerate() {
        let (px, py) = (x + px * w, y + py * h);
        if i == 0 {
            b.move_to(px, py)
        } else {
            b.line_to(px, py)
        }
    }
    b.close();
    b.finish()
}

pub const FRAME: [(f32, f32); 6] = [
    (0.0, 0.03),
    (0.03, 0.0),
    (0.97, 0.0),
    (1.0, 0.03),
    (0.955, 1.0),
    (0.045, 1.0),
];
pub const PICTURE: [(f32, f32); 6] = [
    (0.0, 0.02),
    (0.025, 0.0),
    (0.975, 0.0),
    (1.0, 0.02),
    (0.955, 1.0),
    (0.045, 1.0),
];

pub fn box_blur(a: &mut [u8], w: usize, h: usize, r: usize) {
    let mut line = vec![0u8; w.max(h)];
    let pass = |a: &mut [u8], start: usize, step: usize, n: usize, line: &mut [u8]| {
        for (i, v) in line.iter_mut().enumerate().take(n) {
            *v = a[start + i * step];
        }
        let mut sum: usize = (0..=r.min(n - 1)).map(|i| usize::from(line[i])).sum();
        for i in 0..n {
            a[start + i * step] = (sum / (2 * r + 1)) as u8;
            if i + r + 1 < n {
                sum += usize::from(line[i + r + 1]);
            }
            if i >= r {
                sum -= usize::from(line[i - r]);
            }
        }
    };
    for y in 0..h {
        pass(a, y * w, 1, w, &mut line);
    }
    for x in 0..w {
        pass(a, x, w, h, &mut line);
    }
}

/// Moldura, imagem e sombra do destaque numa so imagem.
fn tapered(img: Option<RgbaImage>, width: u32) -> RgbaImage {
    let k = width.clamp(64, 2048) as f32 / SCREEN_W;
    let m = SCREEN_MARGIN * k;
    let (fw, fh) = (SCREEN_W * k, SCREEN_H * k);
    let (w, h) = ((fw + 2.0 * m).round() as u32, (fh + 2.0 * m).round() as u32);
    let Some(mut out) = tiny_skia::Pixmap::new(w, h) else {
        return RgbaImage::new(1, 1);
    };
    let aa = tiny_skia::FillRule::Winding;
    let id = tiny_skia::Transform::identity();

    if let (Some(mut mask), Some(shape)) = (
        tiny_skia::Mask::new(w, h),
        polygon(&FRAME, m, m + 8.0 * k, fw, fh),
    ) {
        mask.fill_path(&shape, aa, true, id);
        let mut a = mask.data().to_vec();
        let r = ((4.0 * k).round() as usize).max(1);
        for _ in 0..3 {
            box_blur(&mut a, w as usize, h as usize, r);
        }
        for (p, a) in out.pixels_mut().iter_mut().zip(a) {
            let alpha = (u32::from(a) * 140 / 255) as u8;
            if let Some(c) = tiny_skia::ColorU8::from_rgba(8, 16, 40, alpha)
                .premultiply()
                .into()
            {
                *p = c;
            }
        }
    }
    if let Some(frame) = polygon(&FRAME, m, m, fw, fh) {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(0xc9, 0xd1, 0xde, 255);
        out.fill_path(&frame, &paint, aa, id, None);
    }
    let (ix, iy) = (m + 5.0 * k, m + 5.0 * k);
    let (iw, ih) = (300.0 * k, 300.0 * 9.0 / 16.0 * k);
    if let Some(shape) = polygon(&PICTURE, ix, iy, iw, ih) {
        match img {
            Some(img) => {
                let pic = cover(&img, iw.ceil() as u32, ih.ceil() as u32);
                if let (Some(mut src), Some(mut mask)) = (
                    tiny_skia::Pixmap::new(pic.width(), pic.height()),
                    tiny_skia::Mask::new(w, h),
                ) {
                    for (dst, p) in src.pixels_mut().iter_mut().zip(pic.pixels()) {
                        *dst = tiny_skia::ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
                    }
                    mask.fill_path(&shape, aa, true, id);
                    let at = tiny_skia::Transform::from_translate(ix, iy);
                    out.draw_pixmap(
                        0,
                        0,
                        src.as_ref(),
                        &tiny_skia::PixmapPaint::default(),
                        at,
                        Some(&mask),
                    );
                }
            }
            None => {
                let mut paint = tiny_skia::Paint::default();
                paint.set_color_rgba8(0x7d, 0x8b, 0xa6, 255);
                out.fill_path(&shape, &paint, aa, id, None);
            }
        }
    }
    vector::straight(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_crops_to_target() {
        let img = RgbaImage::new(460, 215);
        assert_eq!(cover(&img, 100, 100).dimensions(), (100, 100));
        assert_eq!(cover(&img, 160, 90).dimensions(), (160, 90));
    }

    #[test]
    fn only_wide_strips_are_cut_above_the_middle() {
        // Cada linha com o seu numero: o que fica diz de onde se cortou.
        let img = RgbaImage::from_fn(100, 210, |_, y| image::Rgba([y as u8, 0, 0, 255]));
        let top = |w, h| cover(&img, w, h).get_pixel(0, 0).0[0];
        assert_eq!(top(100, 10), 60);
        assert_eq!(top(100, 50), 80);
        assert_eq!(top(100, 210), 0);
    }

    #[test]
    fn tint_follows_luminance_and_keeps_alpha() {
        let img = RgbaImage::from_fn(3, 1, |x, _| {
            let v = [0u8, 128, 255][x as usize];
            image::Rgba([v, v, v, 77])
        });
        let out = tint(img, [0x100000, 0x008000, 0xffffff], 100);
        assert_eq!(out.get_pixel(0, 0).0, [16, 0, 0, 77]);
        assert!(out.get_pixel(1, 0).0[1] >= 127);
        assert_eq!(out.get_pixel(2, 0).0, [255, 255, 255, 77]);
    }

    fn ready(images: &mut Images, key: &ImgKey) -> Arc<RenderImage> {
        let img = render_image(RgbaImage::new(2, 2));
        images.put(key.clone(), Some(img.clone()));
        img
    }

    fn shows(images: &mut Images, key: &ImgKey) -> Option<usize> {
        match images.show(key) {
            Lookup::Ready(img) => Some(img.id.0),
            _ => None,
        }
    }

    #[test]
    fn the_previous_picture_stays_while_a_new_one_is_baked() {
        let hero = |src: &str, w| ImgKey::Tapered {
            src: Some(src.into()),
            w,
        };
        let back = |ramp| ImgKey::Tinted {
            name: "aurora",
            ramp: [ramp; 3],
            mix: 88,
        };
        let mut images = Images::default();
        // Nada antes: nada a mostrar.
        assert_eq!(shows(&mut images, &hero("a", 300)), None);
        // Uma thread pega no trabalho: deixa de estar na fila.
        assert!(images.take_job().is_some());
        let first = ready(&mut images, &hero("a", 300)).id.0;
        assert_eq!(shows(&mut images, &hero("a", 300)), Some(first));
        // Outro tamanho e outro destaque: fica a anterior, mesmo quadro apos quadro
        // e com o pedido ainda na fila.
        for key in [hero("a", 420), hero("b", 420)] {
            for _ in 0..200 {
                images.next_frame();
                assert_eq!(shows(&mut images, &key), Some(first));
                images.evict();
            }
        }
        let second = ready(&mut images, &hero("b", 420)).id.0;
        assert_eq!(shows(&mut images, &hero("b", 420)), Some(second));

        // Os fundos: do tema de origem (sem recoloracao) para um recolorido, e
        // mudancas em cadeia; pedir de antemao nao troca o que esta a vista.
        let plain = ready(&mut images, &ImgKey::Asset("aurora")).id.0;
        assert_eq!(shows(&mut images, &ImgKey::Asset("aurora")), Some(plain));
        ready(&mut images, &back(7));
        images.get(&back(7));
        for ramp in [1, 2, 3] {
            images.next_frame();
            assert_eq!(shows(&mut images, &back(ramp)), Some(plain));
        }
    }

    #[test]
    fn every_avatar_is_embedded_and_sized() {
        for &a in crate::settings::Avatar::ALL {
            let id = a.id();
            assert!(a == crate::settings::Avatar::Peixe || avatar_bytes(id) != asset("av1"));
            let img = decode(&ImgKey::Avatar { id, side: 60 }).expect(id);
            assert_eq!(img.dimensions(), (60, 60), "{id}");
        }
    }

    #[test]
    fn embedded_images_decode() {
        for n in [
            "aurora",
            "beams",
            "band",
            "decor_home",
            "decor_inner",
            "av1",
        ] {
            assert!(decode(&ImgKey::Asset(n)).is_some(), "{n}");
        }
        let t = decode(&ImgKey::Tapered {
            src: Some("demo:hades".into()),
            w: 310,
        })
        .expect("ecra");
        assert_eq!(t.width(), 350);
    }
}
