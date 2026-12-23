//! A arte de quem nao traz capa: o maior icone do proprio jogo (lido dos recursos
//! do executavel, que nunca se corre nem se carrega) sobre um fundo tingido pelas
//! suas cores. Tudo isto corre fora da thread da interface, ver `images`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use image::imageops::{FilterType, overlay, resize};
use image::{ImageFormat, Rgba, RgbaImage};
use orbe_core::Game;

/// Capa gerada: `gen:Nome|icone|executavel`, com `~rrggbb|` antes do nome quando
/// traz a cor do tema.
const COVER: &str = "gen:";
/// So o icone: `ico:icone|executavel`.
const ICON: &str = "ico:";
/// Os "icones" da demonstracao sao desenhos embutidos.
pub const DEMO_ICON: &str = "demo-icon:";
/// Um icone maior do que isto nao e um icone.
const MAX_ICON: usize = 2 * 1024 * 1024;

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// De onde tirar o icone, por ordem de preferencia.
fn candidates(game: &Game) -> Vec<String> {
    [&game.art.icon, &game.art.exe]
        .into_iter()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// A imagem larga do jogo: a do launcher, senao a gerada.
pub fn wide(game: &Game) -> PathBuf {
    let art = &game.art;
    art.wide
        .clone()
        .or_else(|| art.hero.clone())
        .unwrap_or_else(|| {
            let mut parts = vec![game.name.replace('|', " ")];
            parts.extend(candidates(game));
            PathBuf::from(format!("{COVER}{}", parts.join("|")))
        })
}

/// A capa gerada de um jogo de que so se sabe o nome.
pub fn blank(name: &str) -> PathBuf {
    PathBuf::from(format!("{COVER}{}", name.replace('|', " ")))
}

/// Uma capa gerada leva a cor do tema; a arte verdadeira fica como esta.
pub fn tinted(src: PathBuf, tint: gpui::Rgba) -> PathBuf {
    let Some(rest) = src.to_str().and_then(|s| s.strip_prefix(COVER)) else {
        return src;
    };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    let hex = byte(tint.r) << 16 | byte(tint.g) << 8 | byte(tint.b);
    PathBuf::from(format!("{COVER}~{hex:06x}|{rest}"))
}

/// A imagem grande de um jogo, com a capa gerada na cor do tema.
pub fn big(game: &Game, tint: gpui::Rgba) -> PathBuf {
    let hero = game.art.hero.clone();
    hero.unwrap_or_else(|| tinted(wide(game), tint))
}

/// O icone pequeno das listas; `None` nos jogos sem icone, que levam o do Orbe.
pub fn icon(game: &Game) -> Option<PathBuf> {
    let art = &game.art;
    let picture = |p: &&PathBuf| {
        !matches!(extension(p).as_str(), "exe" | "ico")
            && !p.to_string_lossy().starts_with(DEMO_ICON)
    };
    if let Some(p) = art.icon.as_ref().filter(picture) {
        return Some(p.clone());
    }
    let found = candidates(game);
    if found.is_empty() {
        return None;
    }
    Some(PathBuf::from(format!("{ICON}{}", found.join("|"))))
}

/// Resolve um dos dois caminhos inventados acima; `None` se nao for nenhum deles.
pub fn render(src: &Path, w: u32, h: u32) -> Option<Option<RgbaImage>> {
    let text = src.to_str()?;
    if let Some(list) = text.strip_prefix(ICON) {
        // Um programa sem icone que se leia: o do Orbe.
        let found = first(list.split('|')).map(|i| (*i).clone());
        return Some(found.or_else(|| default_icon(w.min(h))));
    }
    let mut parts = text.strip_prefix(COVER)?.split('|').peekable();
    let tint = parts
        .peek()
        .and_then(|p| p.strip_prefix('~'))
        .filter(|hex| hex.len() == 6)
        .and_then(|hex| u32::from_str_radix(hex, 16).ok());
    if tint.is_some() {
        parts.next();
    }
    let name = parts.next().unwrap_or("");
    let icon = first(parts);
    Some(Some(compose(w, h, name, icon.as_deref(), tint)))
}

fn default_icon(side: u32) -> Option<RgbaImage> {
    let side = side.clamp(1, 1024);
    crate::vector::raster(crate::brands::game(side, false), side, side)
}

fn first<'a>(mut paths: impl Iterator<Item = &'a str>) -> Option<Arc<RgbaImage>> {
    paths.find_map(load)
}

/// Le (e guarda) o icone de um ficheiro.
fn load(path: &str) -> Option<Arc<RgbaImage>> {
    type Cache = Mutex<HashMap<String, Option<Arc<RgbaImage>>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Cache::default);
    if let Some(hit) = cache.lock().ok()?.get(path) {
        return hit.clone();
    }
    let img = read(path).map(Arc::new);
    cache.lock().ok()?.insert(path.to_string(), img.clone());
    img
}

fn read(path: &str) -> Option<RgbaImage> {
    if let Some(name) = path.strip_prefix(DEMO_ICON) {
        let bytes = crate::images::avatar_bytes(name);
        return Some(image::load_from_memory(bytes).ok()?.to_rgba8());
    }
    let path = Path::new(path);
    if extension(path) == "exe" {
        let ico = exe_icon(&mut File::open(path).ok()?)?;
        return decode_ico(&ico);
    }
    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_ICON as u64).read_to_end(&mut bytes).ok()?;
    if extension(path) == "ico" {
        decode_ico(&bytes)
    } else {
        Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
    }
}

fn decode_ico(bytes: &[u8]) -> Option<RgbaImage> {
    let img = image::load_from_memory_with_format(bytes, ImageFormat::Ico).ok()?;
    Some(img.to_rgba8())
}

/* ---------- recursos de um executavel ---------- */

fn at<F: Read + Seek>(f: &mut F, offset: u64, len: usize) -> Option<Vec<u8>> {
    if len > MAX_ICON {
        return None;
    }
    let mut out = vec![0; len];
    f.seek(SeekFrom::Start(offset)).ok()?;
    f.read_exact(&mut out).ok()?;
    Some(out)
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// (identificador, desvio, e outro diretorio) de cada entrada de um diretorio.
fn entries<F: Read + Seek>(f: &mut F, base: u64, offset: u32) -> Option<Vec<(u32, u32, bool)>> {
    let dir = base + u64::from(offset);
    let head = at(f, dir, 16)?;
    let n = usize::from(u16_at(&head, 12)) + usize::from(u16_at(&head, 14));
    let list = at(f, dir + 16, n.min(4096) * 8)?;
    Some(
        list.as_chunks::<8>()
            .0
            .iter()
            .map(|e| {
                let to = u32_at(e, 4);
                (u32_at(e, 0), to & 0x7fff_ffff, to & 0x8000_0000 != 0)
            })
            .collect(),
    )
}

struct Section {
    rva: u32,
    size: u32,
    raw: u32,
}

fn file_offset(sections: &[Section], rva: u32) -> Option<u64> {
    sections
        .iter()
        .find(|s| rva >= s.rva && rva - s.rva < s.size)
        .map(|s| u64::from(s.raw) + u64::from(rva - s.rva))
}

/// O recurso `id` (ou o primeiro) do tipo `kind`, na primeira lingua.
fn resource<F: Read + Seek>(
    f: &mut F,
    base: u64,
    sections: &[Section],
    kind: u32,
    id: Option<u32>,
) -> Option<Vec<u8>> {
    let (_, types, true) = entries(f, base, 0)?.into_iter().find(|e| e.0 == kind)? else {
        return None;
    };
    let (_, names, true) = entries(f, base, types)?
        .into_iter()
        .find(|e| id.is_none_or(|id| e.0 == id))?
    else {
        return None;
    };
    let (_, leaf, false) = *entries(f, base, names)?.first()? else {
        return None;
    };
    let data = at(f, base + u64::from(leaf), 16)?;
    let offset = file_offset(sections, u32_at(&data, 0))?;
    at(f, offset, u32_at(&data, 4) as usize)
}

/// O maior icone do programa, como um ficheiro `.ico` de uma so imagem.
fn exe_icon<F: Read + Seek>(f: &mut F) -> Option<Vec<u8>> {
    let dos = at(f, 0, 64)?;
    if &dos[..2] != b"MZ" {
        return None;
    }
    let pe = u64::from(u32_at(&dos, 60));
    let coff = at(f, pe, 26)?;
    if &coff[..4] != b"PE\0\0" {
        return None;
    }
    let count = usize::from(u16_at(&coff, 6));
    let optional = u64::from(u16_at(&coff, 20));
    let directories = match u16_at(&coff, 24) {
        0x10b => 96,
        0x20b => 112,
        _ => return None,
    };
    // A terceira entrada da tabela de diretorios sao os recursos.
    let root = u32_at(&at(f, pe + 24 + directories + 16, 8)?, 0);
    let table = at(f, pe + 24 + optional, count.min(96) * 40)?;
    let sections: Vec<Section> = table
        .as_chunks::<40>()
        .0
        .iter()
        .map(|s| Section {
            rva: u32_at(s, 12),
            size: u32_at(s, 8).max(u32_at(s, 16)),
            raw: u32_at(s, 20),
        })
        .collect();
    let base = file_offset(&sections, root)?;
    let group = resource(f, base, &sections, 14, None)?;
    let n = usize::from(u16_at(group.get(..6)?, 4));
    let best = group[6..]
        .as_chunks::<14>()
        .0
        .iter()
        .take(n)
        .max_by_key(|e| {
            let side = if e[0] == 0 { 256 } else { u32::from(e[0]) };
            (side, u16_at(*e, 6))
        })?;
    let image = resource(f, base, &sections, 3, Some(u32::from(u16_at(best, 12))))?;
    let mut ico = vec![0, 0, 1, 0, 1, 0];
    ico.extend_from_slice(&best[..8]);
    ico.extend_from_slice(&(image.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend(image);
    Some(ico)
}

/* ---------- composicao ---------- */

/// (matiz 0..6, saturacao) das cores vivas do icone, ou uma tirada do nome.
fn hue(name: &str, icon: Option<&RgbaImage>) -> (f32, f32) {
    let mut sum = [0.0f32; 3];
    let mut weight = 0.0;
    for p in icon.into_iter().flat_map(|i| i.pixels()) {
        let [r, g, b, a] = p.0.map(f32::from);
        let chroma = r.max(g).max(b) - r.min(g).min(b);
        let w = a / 255.0 * (chroma / 255.0).powi(2);
        for (s, c) in sum.iter_mut().zip([r, g, b]) {
            *s += c * w;
        }
        weight += w;
    }
    if weight > 1.0 {
        let [r, g, b] = sum.map(|c| c / weight);
        let max = r.max(g).max(b);
        let chroma = max - r.min(g).min(b);
        if chroma > 20.0 {
            let h = if max == r {
                ((g - b) / chroma).rem_euclid(6.0)
            } else if max == g {
                (b - r) / chroma + 2.0
            } else {
                (r - g) / chroma + 4.0
            };
            return (h, (chroma / max).clamp(0.45, 0.75));
        }
    }
    if icon.is_some() {
        // Icone sem cor: o azul do Orbe, discreto.
        return (3.7, 0.35);
    }
    let hash = name.bytes().fold(2_166_136_261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    // Entre o verde-agua e o violeta.
    (2.8 + (hash % 1000) as f32 / 1000.0 * 1.9, 0.5)
}

fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let channel = |n: f32| {
        let k = (n + h) % 6.0;
        255.0 * (v - v * s * k.min(4.0 - k).clamp(0.0, 1.0))
    };
    [channel(5.0), channel(3.0), channel(1.0)]
}

fn blend(p: &mut Rgba<u8>, c: [f32; 3], a: f32) {
    for (out, c) in p.0.iter_mut().zip(c) {
        *out = (f32::from(*out) * (1.0 - a) + c * a).round() as u8;
    }
}

/// Uma capa de `w`x`h`. Numa faixa larga o icone vai para a esquerda, que o meio e
/// do nome.
pub fn compose(
    w: u32,
    h: u32,
    name: &str,
    icon: Option<&RgbaImage>,
    tint: Option<u32>,
) -> RgbaImage {
    let (w, h) = (w.clamp(1, 2048), h.clamp(1, 2048));
    // Sem icone, a capa e da cor do tema.
    let (hue, sat) = match (icon, tint) {
        (None, Some(t)) => {
            let [_, r, g, b] = t.to_be_bytes();
            hue(
                name,
                Some(&RgbaImage::from_pixel(16, 16, Rgba([r, g, b, 255]))),
            )
        }
        _ => hue(name, icon),
    };
    let (fw, fh) = (w as f32, h as f32);
    let banner = w > h * 4;
    let cx = if banner { fh * 0.95 } else { fw / 2.0 };
    let cy = fh / 2.0;
    let (top, bottom) = (hsv(hue, sat, 0.56), hsv(hue, sat * 1.1, 0.14));
    let glow = hsv(hue, sat * 0.55, 0.95);
    let mut out = RgbaImage::from_fn(w, h, |x, y| {
        let t = y as f32 / fh;
        let mut p = Rgba([0, 0, 0, 255]);
        blend(
            &mut p,
            std::array::from_fn(|i| top[i] + (bottom[i] - top[i]) * t),
            1.0,
        );
        // Luz por tras do icone.
        let d = ((x as f32 - cx) / fh).hypot((y as f32 - cy * 0.8) / fh);
        blend(&mut p, glow, 0.5 * (1.0 - d / 0.85).max(0.0).powi(2));
        p
    });
    if let Some(icon) = icon {
        // As cores do icone, desfocadas, a encher o fundo.
        let tiny = resize(icon, 6, 6, FilterType::Triangle);
        let side = (fh * 1.7) as u32;
        let mut haze = resize(&tiny, side.max(1), side.max(1), FilterType::CatmullRom);
        for p in haze.pixels_mut() {
            p[3] /= 3;
        }
        let half = side as f32 / 2.0;
        overlay(&mut out, &haze, (cx - half) as i64, (cy - half) as i64);
    }
    // Chao: um arco de luz, como nas outras capas.
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = ((x as f32 - cx) / (fh * 1.5)).hypot((y as f32 - fh * 1.25) / (fh * 0.5));
        let rim = (1.0 - (d - 1.0).abs() * 22.0).max(0.0);
        blend(p, glow, rim * 0.35);
    }
    let art = match icon {
        // Reduz-se, nunca se amplia: um icone pequeno fica pequeno e nitido.
        Some(icon) => {
            let most = icon.width().max(icon.height()).max(1);
            let side = ((fh * 0.56).round() as u32).min(most).max(1);
            let k = side as f32 / most as f32;
            let size = |v: u32| ((v as f32 * k).round() as u32).max(1);
            resize(
                icon,
                size(icon.width()),
                size(icon.height()),
                FilterType::Lanczos3,
            )
        }
        None => default_icon((fh * 0.56).round() as u32).unwrap_or_default(),
    };
    let (iw, ih) = art.dimensions();
    // Um icone pequeno assenta num disco de vidro.
    if (ih as f32) < fh * 0.4 {
        let radius = fh * 0.3;
        for (x, y, p) in out.enumerate_pixels_mut() {
            let d = (x as f32 - cx).hypot(y as f32 - cy);
            let inside = (radius - d + 0.5).clamp(0.0, 1.0);
            let edge = (1.0 - (d - radius).abs()).max(0.0);
            blend(p, [255.0; 3], inside * 0.12 + edge * 0.35);
        }
    }
    let (ix, iy) = (
        (cx - iw as f32 / 2.0).round() as i64,
        (cy - ih as f32 / 2.0).round() as i64,
    );
    // Sombra suave, um pouco abaixo.
    let blur = (fh * 0.035).round().max(1.0) as usize;
    let (sw, sh) = (iw as usize + 6 * blur, ih as usize + 6 * blur);
    let mut shadow = vec![0u8; sw * sh];
    for (x, y, p) in art.enumerate_pixels() {
        shadow[(y as usize + 3 * blur) * sw + x as usize + 3 * blur] = p[3];
    }
    for _ in 0..3 {
        crate::images::box_blur(&mut shadow, sw, sh, blur);
    }
    let shadow = RgbaImage::from_fn(sw as u32, sh as u32, |x, y| {
        let a = u32::from(shadow[y as usize * sw + x as usize]) * 150 / 255;
        Rgba([4, 6, 20, a as u8])
    });
    let pad = 3 * blur as i64;
    overlay(&mut out, &shadow, ix - pad, iy - pad + blur as i64 * 2);
    overlay(&mut out, &art, ix, iy);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbe_core::{Art, LaunchTarget, LauncherId};

    fn game(art: Art) -> Game {
        Game {
            id: "x".into(),
            launcher: LauncherId::Riot,
            name: "Jogo".into(),
            install_dir: PathBuf::new(),
            size_bytes: None,
            last_played: None,
            launcher_minutes: None,
            launch: LaunchTarget::Uri(String::new()),
            art,
        }
    }

    fn icon_bytes() -> Vec<u8> {
        let img = RgbaImage::from_pixel(48, 48, Rgba([220, 30, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).expect("png");
        out.into_inner()
    }

    /// Um executavel de mentira so com o que se le: cabecalhos e recursos.
    fn fake_exe() -> Vec<u8> {
        let png = icon_bytes();
        let mut f = vec![0u8; 0x200];
        let put = |f: &mut [u8], at: usize, v: &[u8]| f[at..at + v.len()].copy_from_slice(v);
        put(&mut f, 0, b"MZ");
        put(&mut f, 60, &64u32.to_le_bytes());
        put(&mut f, 64, b"PE\0\0");
        put(&mut f, 70, &1u16.to_le_bytes());
        put(&mut f, 84, &240u16.to_le_bytes());
        put(&mut f, 88, &0x20bu16.to_le_bytes());
        put(&mut f, 88 + 112 + 16, &0x1000u32.to_le_bytes());
        let section = 88 + 240;
        put(&mut f, section + 8, &0x1000u32.to_le_bytes());
        put(&mut f, section + 12, &0x1000u32.to_le_bytes());
        put(&mut f, section + 20, &0x200u32.to_le_bytes());

        let mut r = vec![0u8; 256];
        let dir = |r: &mut [u8], at: usize, list: &[(u32, u32)]| {
            r[at + 14] = list.len() as u8;
            for (i, (id, to)) in list.iter().enumerate() {
                let e = at + 16 + i * 8;
                r[e..e + 4].copy_from_slice(&id.to_le_bytes());
                r[e + 4..e + 8].copy_from_slice(&to.to_le_bytes());
            }
        };
        const SUB: u32 = 0x8000_0000;
        dir(&mut r, 0, &[(3, SUB | 32), (14, SUB | 56)]);
        dir(&mut r, 32, &[(1, SUB | 80)]);
        dir(&mut r, 56, &[(100, SUB | 104)]);
        dir(&mut r, 80, &[(1033, 128)]);
        dir(&mut r, 104, &[(1033, 144)]);
        let data = |r: &mut [u8], at: usize, rva: u32, len: usize| {
            r[at..at + 4].copy_from_slice(&rva.to_le_bytes());
            r[at + 4..at + 8].copy_from_slice(&(len as u32).to_le_bytes());
        };
        data(&mut r, 128, 0x1100, png.len());
        data(&mut r, 144, 0x10a0, 20);
        // Grupo: um icone de 48 pixeis, identificador 1.
        r[160..180].copy_from_slice(&[
            0, 0, 1, 0, 1, 0, 48, 48, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 1, 0,
        ]);
        f.extend(r);
        f.extend(png);
        f
    }

    #[test]
    fn reads_the_icon_from_the_resources_and_rejects_junk() {
        let ico = exe_icon(&mut std::io::Cursor::new(fake_exe())).expect("icone");
        assert_eq!(decode_ico(&ico).expect("ico").dimensions(), (48, 48));
        for junk in [
            Vec::new(),
            b"MZ".to_vec(),
            vec![0; 4096],
            fake_exe()[..600].to_vec(),
        ] {
            assert!(exe_icon(&mut std::io::Cursor::new(junk)).is_none());
        }
    }

    #[test]
    fn a_game_without_art_gets_a_cover_with_or_without_icon() {
        let missing = game(Art {
            exe: Some(r"Z:\nao\existe.exe".into()),
            ..Art::default()
        });
        for g in [game(Art::default()), missing] {
            let img = render(&wide(&g), 160, 90).flatten().expect("capa");
            assert_eq!(img.dimensions(), (160, 90));
        }
        assert_eq!(icon(&game(Art::default())), None);
        // Com capa mas sem icone, a lista mostra o do Orbe, nao um recorte da capa.
        let art = Art {
            wide: Some(r"Z:\capa.jpg".into()),
            ..Art::default()
        };
        assert_eq!(icon(&game(art)), None);
        // A capa gerada segue a cor do tema; a arte verdadeira nao muda.
        let blue = tinted(wide(&game(Art::default())), crate::ui::rgb(0x3050a0));
        let green = tinted(wide(&game(Art::default())), crate::ui::rgb(0x30a050));
        let pixel = |p: &Path| {
            render(p, 160, 90)
                .flatten()
                .expect("capa")
                .get_pixel(4, 4)
                .0
        };
        assert!(pixel(&blue)[2] > pixel(&blue)[1]);
        assert!(pixel(&green)[1] > pixel(&green)[2]);
        assert_eq!(
            tinted("a.png".into(), crate::ui::rgb(0)),
            PathBuf::from("a.png")
        );
    }

    #[test]
    fn the_cover_takes_the_icon_colour_and_never_enlarges_it() {
        let red = RgbaImage::from_pixel(16, 16, Rgba([220, 30, 30, 255]));
        let img = compose(320, 180, "Jogo", Some(&red), None);
        let corner = img.get_pixel(4, 4);
        assert!(corner[0] > corner[2], "{corner:?}");
        assert_eq!(img.get_pixel(160, 90).0, [220, 30, 30, 255]);
        // O icone tem 16 pixeis: a 20 do centro ja e fundo.
        assert_ne!(img.get_pixel(180, 90).0, [220, 30, 30, 255]);
    }

    #[test]
    fn real_art_is_kept() {
        let g = game(Art {
            wide: Some("w.jpg".into()),
            icon: Some("i.jpg".into()),
            ..Art::default()
        });
        assert_eq!(wide(&g), PathBuf::from("w.jpg"));
        assert_eq!(icon(&g), Some(PathBuf::from("i.jpg")));
        assert!(render(&wide(&g), 10, 10).is_none());
    }
}
