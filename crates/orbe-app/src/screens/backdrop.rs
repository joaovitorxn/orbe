//! Fundos: aurora e aneis na entrada; agua com nevoa nos outros ecras.

use image::RgbaImage;

use crate::action::View;
use crate::app::{App, Screen};
use crate::geom::{Rect, rect};
use crate::intro;
use crate::ui::{ImgKey, Op, Style, Ui, rgba};

/// Nevoa de agua, calculada a um nono da janela.
pub fn mist(w: u32, h: u32, t: f32, color: gpui::Rgba) -> RgbaImage {
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let (rgb, most) = (
        [byte(color.r), byte(color.g), byte(color.b)],
        color.a * 255.0,
    );
    RgbaImage::from_fn(w, h, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let v = (x * 0.16 + t * 0.5 + (y * 0.11 + t * 0.3).sin() * 2.2).sin()
            + (y * 0.19 - t * 0.4 + (x * 0.07 + t * 0.2).sin() * 2.4).sin()
            + ((x + y) * 0.09 + t * 0.3).sin();
        let c = (1.0 - v.abs() * 1.1).max(0.0);
        image::Rgba([rgb[0], rgb[1], rgb[2], (c * c * most) as u8])
    })
}

fn scanlines(ui: &mut Ui, color: gpui::Rgba) {
    // Uma linha de 1 px logico em cada 4.
    let px = 1.0 / ui.logical;
    let mut y = 0.0;
    while y < ui.h {
        ui.fill(rect(0.0, y + 3.0 * px, ui.w, px), color);
        y += 4.0 * px;
    }
}

/// Fundo pre-renderizado, recolorido se o tema o pedir.
pub fn baked(ui: &mut Ui, name: &'static str, r: Rect, mix: u8) {
    let key = match ui.theme.ramp {
        Some(ramp) => ImgKey::Tinted { name, ramp, mix },
        None => ImgKey::Asset(name),
    };
    ui.image(key, r, 0.0);
}

pub fn draw(app: &App, ui: &mut Ui) {
    let full = rect(0.0, 0.0, ui.w, ui.h);
    if app.screen != Screen::Main {
        // Na configuracao o tema novo aparece por cima do antigo.
        match &app.fade {
            Some((from, at)) if app.screen == Screen::Setup => {
                let p = (at.elapsed().as_secs_f32() / crate::app::FADE).min(1.0);
                let mixed = ui.theme;
                ui.theme = *from;
                login(app, ui, full, 1.0);
                ui.theme = app.target_theme();
                login(app, ui, full, p);
                ui.theme = mixed;
            }
            _ => login(app, ui, full, 1.0),
        }
        // A abertura comeca no escuro.
        let open = app.intro.opening_t();
        if app.screen == Screen::Setup && open < intro::OPENING {
            let dark = 1.0 - intro::ease_in_out(intro::span(open, 0.0, 0.55));
            ui.layer(1.0, 0.0, 0.0);
            ui.fill(full, rgba(0x020617, dark));
        }
        return;
    }
    let th = ui.theme;
    ui.quad(
        full,
        Style::vertical(&[
            (0.0, th.bg[0]),
            (0.46, th.bg[1]),
            (0.70, th.bg[2]),
            (1.0, th.bg[3]),
        ]),
    );
    let decor = if app.view == View::Inicio {
        "decor_home"
    } else {
        "decor_inner"
    };
    baked(ui, decor, full, 70);
    if app.view != View::Inicio {
        scanlines(ui, th.scan);
    }
    if let Some(image) = app.mist.image.clone() {
        ui.op(Op::Image {
            key: ImgKey::Mist(app.mist.serial),
            r: full,
            radius: 0.0,
            name: None,
            data: Some(image),
            failed: false,
        });
    }
}

/// Feixes: maiores que a janela, a ir e vir em 14 s. Nenhuma borda entra no ecra.
fn beams_rect(w: f32, h: f32, t: f32) -> Rect {
    let drift = (t * std::f32::consts::PI / 14.0).sin();
    rect(
        -0.1 * w + drift * 0.05 * w,
        -0.2 * h + drift * 0.02 * h,
        1.2 * w,
        1.4 * h,
    )
}

fn login(app: &App, ui: &mut Ui, full: Rect, opacity: f32) {
    let t = app.clock;
    let th = ui.theme;
    ui.layer(opacity, 0.0, 0.0);
    ui.fill(full, th.login_base);
    baked(ui, "aurora", full, 88);
    baked(ui, "beams", beams_rect(ui.w, ui.h, t), 80);
    if th.wash.a > 0.0 {
        ui.fill(full, th.wash);
    }
    ui.fill(full, th.shade);
    scanlines(ui, rgba(0x08143c, 0.09));

    let hy = ui.h * 0.57;
    for (dy, a) in [(-3.0, 0.12), (-1.0, 0.25), (0.0, 0.75)] {
        let h = if dy == 0.0 { 2.0 } else { 2.0 - dy * 2.0 };
        ui.quad(
            rect(0.0, hy + dy, ui.w, h),
            Style::horizontal(&[
                (0.0, rgba(0xffffff, 0.0)),
                (0.5, rgba(0xffffff, a)),
                (1.0, rgba(0xffffff, 0.0)),
            ]),
        );
    }
    let (cx, cy) = (ui.w * 0.62, ui.h * 0.54);
    let lens = ui.h * 0.46;
    ui.vector("glow", rect(cx - lens / 2.0, cy - lens / 2.0, lens, lens));
    let d = (ui.h * 0.96).min(510.0);
    let ring = rect(cx - d / 2.0, cy - d / 2.0, d, d);
    let tau = std::f32::consts::TAU;
    for (name, period) in [
        ("ring1", 48.0),
        ("ring2", -70.0),
        ("ring3", 30.0),
        ("ring4", f32::INFINITY),
    ] {
        // Um dente por passo, para lados alternados; na abertura vem rodados.
        let side = if period < 0.0 { -1.0 } else { 1.0 };
        let open = app.intro.opening_t();
        let settle = if app.screen == Screen::Setup && open < intro::OPENING {
            intro::ease_out(intro::span(open, 0.1, 1.1))
        } else {
            1.0
        };
        let turn = app.intro.ring_turn() * intro::NOTCH - (1.0 - settle) * 1.9;
        let still = if period.is_finite() { side * turn } else { 0.0 };
        ui.op(Op::Svg {
            name,
            r: ring,
            color: rgba(0xeaffff, settle),
            angle: tau * t / period + still,
        });
    }
}

/// Esfera de arame do Inicio.
pub fn sphere(ui: &mut Ui, cx: f32, cy: f32, r: f32, t: f32) {
    let around = |x: f32, y: f32, rad: f32| rect(x - rad, y - rad, rad * 2.0, rad * 2.0);
    ui.vector("halo", around(cx - 0.45 * r, cy + 0.3 * r, 2.3 * r));
    ui.vector("lens", around(cx, cy, r));
    let (glow, tint) = (ui.theme.sphere, ui.theme.orb_tint);
    ui.quad(around(cx, cy, r), Style::solid(tint).radius(r));

    let rot = (t * 0.18).sin() * 0.16;
    let breathe = (t * 0.55).sin() * 0.035;
    let loops: [[f32; 5]; 6] = [
        [0.0, -0.34, 0.84, 0.36, 0.0],
        [0.0, 0.34, 0.84, 0.36, 0.0],
        [-0.34, 0.0, 0.36, 0.84, 0.0],
        [0.34, 0.0, 0.36, 0.84, 0.0],
        [0.0, 0.0, 0.94, 0.34 + breathe * 3.0, 0.785],
        [0.0, 0.0, 0.94, 0.34 - breathe * 3.0, -0.785],
    ];
    let (sr, cr) = rot.sin_cos();
    for (i, [ox, oy, rx, ry, angle]) in loops.into_iter().enumerate() {
        let k = if i % 2 == 1 {
            1.0 + breathe
        } else {
            1.0 - breathe
        };
        let (sa, ca) = angle.sin_cos();
        let pts: Vec<(f32, f32)> = (0..72)
            .map(|j| {
                let a = j as f32 / 72.0 * std::f32::consts::TAU;
                let (ex, ey) = (a.cos() * rx * r * k, a.sin() * ry * r * k);
                let x = ox * r * k + ex * ca - ey * sa;
                let y = oy * r * k + ex * sa + ey * ca;
                (cx + x * cr - y * sr, cy + x * sr + y * cr)
            })
            .collect();
        ui.op(Op::Stroke {
            pts: pts.clone(),
            width: 4.5,
            color: gpui::Rgba { a: 0.13, ..glow },
            closed: true,
        });
        let alpha = if i < 4 { 0.72 } else { 0.4 };
        ui.op(Op::Stroke {
            pts,
            width: 1.25,
            color: rgba(0xffffff, alpha),
            closed: true,
        });
    }
    for (from, to) in [(3.5f32, 4.6f32), (0.5, 1.15)] {
        let pts = (0..=20)
            .map(|j| {
                let a = from + (to - from) * j as f32 / 20.0;
                (cx + a.cos() * r * 0.93, cy + a.sin() * r * 0.93)
            })
            .collect();
        ui.op(Op::Stroke {
            pts,
            width: r * 0.06,
            color: rgba(0xffffff, 0.22),
            closed: false,
        });
    }
    ui.vector("spark", around(cx + 0.22 * r, cy - 0.34 * r, 0.16 * r));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::images::{decode, gutter, gutter_bounds};

    /// Os tamanhos de imagem que cobrem o ecra inteiro, ja com a margem.
    fn backdrops() -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = ["aurora", "beams", "band", "decor_home", "decor_inner"]
            .map(|n| {
                let key = ImgKey::Asset(n);
                assert!(crate::images::stretched(&key));
                decode(&key).expect(n).dimensions()
            })
            .to_vec();
        for (w, h) in [(1u32, 1u32), (71, 38), (142, 82), (320, 200)] {
            out.push(gutter(&mist(w, h, 0.3, crate::ui::white())).dimensions());
        }
        assert!(crate::images::stretched(&ImgKey::Mist(1)));
        out
    }

    #[test]
    fn stretched_backdrops_never_sample_outside_their_own_tile() {
        // Janelas impares, escalas de 100 a 150% e DPI fracionario.
        let areas = [
            (600.0f32, 340.0f32),
            (600.4, 341.7),
            (853.0, 480.0),
            (1001.0 / 1.25, 663.0 / 1.25),
            (1333.0 / 1.875, 763.0 / 1.875),
            (2560.0 / 3.0, 1440.0 / 3.0),
            (3440.0 / 2.25, 1369.0 / 2.25),
        ];
        for (iw, ih) in backdrops() {
            for (w, h) in areas {
                let r = rect(0.0, 0.0, w, h);
                let out = gutter_bounds(r, iw, ih);
                // Texel amostrado em cada borda do visivel; 0.5 e o limite do azulejo.
                let u = |x: f32| (x - out.x) / out.w * iw as f32;
                let v = |y: f32| (y - out.y) / out.h * ih as f32;
                for t in [
                    u(r.x),
                    iw as f32 - u(r.right()),
                    v(r.y),
                    ih as f32 - v(r.bottom()),
                ] {
                    assert!(t > 0.99, "{iw}x{ih} em {w}x{h}: {t}");
                }
            }
        }
    }

    #[test]
    fn the_gutter_repeats_the_edge() {
        let img = RgbaImage::from_fn(3, 2, |x, y| image::Rgba([x as u8, y as u8, 0, 255]));
        let g = gutter(&img);
        assert_eq!(g.dimensions(), (5, 4));
        for (x, y, p) in g.enumerate_pixels() {
            let from = img.get_pixel(x.saturating_sub(1).min(2), y.saturating_sub(1).min(1));
            assert_eq!(p, from);
        }
    }

    #[test]
    fn the_drifting_beams_cover_the_window_at_every_phase() {
        for (w, h) in [(600.0, 340.0), (800.8, 530.4), (1706.7, 720.0)] {
            for i in 0..280 {
                let r = beams_rect(w, h, i as f32 * 0.1);
                assert!(r.x <= -0.04 * w && r.right() >= 1.04 * w);
                assert!(r.y <= -0.17 * h && r.bottom() >= 1.17 * h);
            }
        }
    }
}
