//! `cargo run --release -- ../../assets [pasta-de-provas]`
//! O icone e o emblema do programa (`src/emblem.rs`, a mesma geometria) sobre um disco
//! de vidro. Ate 32 pixeis o disco e simples; ate 48 leva o rebordo medio; dai para
//! cima o completo. Nos tamanhos pequenos so as grossuras engrossam.

use std::path::PathBuf;

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ExtendedColorType, RgbaImage};
use resvg::{tiny_skia, usvg};

#[path = "../../../src/emblem.rs"]
#[allow(dead_code)]
mod emblem;

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// Raio exterior do emblema no quadrado de 60.
const OUTER: f32 = emblem::RING_R + emblem::RING_W / 2.0;

/// O raio exterior do emblema no icone de 256.
fn reach(side: u32) -> f32 {
    match side {
        ..=20 => 117.0,
        21..=32 => 109.0,
        33..=48 => 100.0,
        _ => 96.0,
    }
}

/// Grossuras em unidades do emblema, nunca abaixo de um minimo em pixeis.
fn weight(side: u32) -> emblem::Weight {
    // Aro, orbitas, raio do ponto e raio da folga, em pixeis.
    let least = match side {
        ..=16 => [1.15, 0.85, 1.6, 2.3],
        17..=20 => [1.35, 0.95, 1.9, 2.8],
        21..=24 => [1.6, 1.05, 2.3, 3.4],
        25..=32 => [1.9, 1.3, 2.8, 4.2],
        33..=48 => [2.2, 1.6, 3.4, 5.0],
        _ => [0.0; 4],
    };
    let per_unit = reach(side) / OUTER * side as f32 / 256.0;
    let at = |nominal: f32, px: f32| nominal.max(px / per_unit);
    let n = emblem::NOMINAL;
    emblem::Weight {
        ring: at(n.ring, least[0]),
        orbit: at(n.orbit, least[1]),
        dot: at(n.dot, least[2]),
        gap: at(n.gap, least[3]),
    }
}

fn compose(disc: &str, side: u32) -> String {
    let k = reach(side) / OUTER;
    let at = 128.0 - emblem::CENTER * k;
    let mark = format!(
        r#"<g transform="translate({at} {at}) scale({k})">{}</g>"#,
        emblem::elements(weight(side))
    );
    assert!(
        disc.contains("<!--emblema-->"),
        "disco sem lugar para o emblema"
    );
    disc.replace("<!--emblema-->", &mark)
}

fn render(svg: &str, side: u32) -> RgbaImage {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("svg");
    let mut pm = tiny_skia::Pixmap::new(side, side).expect("tamanho");
    let scale = side as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pm.as_mut(),
    );
    let mut out = RgbaImage::new(side, side);
    for (dst, src) in out.pixels_mut().zip(pm.pixels()) {
        let c = src.demultiply();
        dst.0 = [c.red(), c.green(), c.blue(), c.alpha()];
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let assets = args.next().expect("pasta assets");
    let proofs = args.next();
    let read = |n: &str| std::fs::read_to_string(assets.join("icon").join(n)).expect(n);
    let (small, medium, large) = (read("small.svg"), read("medium.svg"), read("large.svg"));
    let frames: Vec<IcoFrame> = SIZES
        .iter()
        .map(|&side| {
            let disc = match side {
                ..=32 => &small,
                33..=48 => &medium,
                _ => &large,
            };
            let img = render(&compose(disc, side), side);
            if let Some(dir) = &proofs {
                img.save(dir.join(format!("icon-{side}.png"))).expect("prova");
                // O emblema de dentro do programa, ao mesmo tamanho, para comparar.
                let flat = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 60"><rect width="60" height="60" fill="#27477f"/>{}</svg>"##,
                    emblem::elements(emblem::NOMINAL)
                );
                render(&flat, side)
                    .save(dir.join(format!("emblem-{side}.png")))
                    .expect("prova");
            }
            IcoFrame::as_png(img.as_raw(), side, side, ExtendedColorType::Rgba8).expect("png")
        })
        .collect();
    let file = std::fs::File::create(assets.join("orbe.ico")).expect("orbe.ico");
    IcoEncoder::new(file).encode_images(&frames).expect("ico");
}
