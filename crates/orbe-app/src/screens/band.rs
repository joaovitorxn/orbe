//! Faixa de ligacao: tunel de luz por tras do texto, com barra de progresso.

use crate::i18n::strings as msg;
use std::time::{Duration, Instant};

use orbe_core::LauncherId;

use super::Meta;
use crate::action::Action;
use crate::app::{App, Band, BandKind};
use crate::geom::rect;
use crate::intro;
use crate::setup::Setup;
use crate::tokens as tk;
use crate::ui::widgets::{button, button_width};
use crate::ui::{Op, Style, Text, Ui, rgba};

/// Um ponto por launcher enquanto se le; depois, o icone de cada um dos achados.
fn slots(app: &App, ui: &mut Ui, band: &Band, s: &Setup, cy: f32) {
    let found = s.installed();
    let Some(arrived) = s.arrived.filter(|_| !found.is_empty()) else {
        let read = s.read().len();
        let total = LauncherId::ALL.len();
        for i in 0..total {
            let cx = ui.w / 2.0 + (i as f32 - (total - 1) as f32 / 2.0) * 22.0;
            let alpha = if i < read { 0.9 } else { 0.25 };
            ui.quad(
                rect(cx - 5.0, cy - 5.0, 10.0, 10.0),
                Style::solid(rgba(0xdffbff, alpha)).radius(5.0),
            );
        }
        return;
    };
    let now = Instant::now();
    let opened = band.started + Duration::from_secs_f32(tk::T_MID);
    for (i, &id) in found.iter().enumerate() {
        let cx = ui.w / 2.0 + (i as f32 - (found.len() - 1) as f32 / 2.0) * 50.0;
        let size = if app.motion() {
            let at = arrived.max(opened) + Duration::from_millis(60 * i as u64);
            let t = now.saturating_duration_since(at).as_secs_f32();
            34.0 * intro::pop(t / 0.22)
        } else {
            34.0
        };
        if size > 0.5 {
            ui.launcher(id, rect(cx - size / 2.0, cy - size / 2.0, size, size));
        }
    }
}

/// Gerador fixo, para o tunel ser sempre igual.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4_294_967_296.0) as f32
    }
}

pub fn draw(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let (open, closing) = match (&app.band, app.anim.band_close) {
        (Some(b), _) => (
            (b.started.elapsed().as_secs_f32() / tk::T_MID).min(1.0),
            false,
        ),
        (None, Some(at)) => (
            1.0 - (at.elapsed().as_secs_f32() / tk::T_MID).min(1.0),
            true,
        ),
        _ => return,
    };
    let open = if app.motion() { open } else { 1.0 };
    if closing && open <= 0.0 {
        return;
    }
    ui.layer(1.0, 0.0, 0.0);
    if !closing {
        ui.modal();
    }
    let th = ui.theme;
    let veil = gpui::Rgba {
        a: th.band_veil.a * open,
        ..th.band_veil
    };
    ui.fill(rect(0.0, 0.0, ui.w, ui.h), veil);

    let full = (0.28 * ui.h).clamp(150.0 / ui.logical, 260.0 / ui.logical);
    let h = full * open;
    let y = (ui.h - h) / 2.0;
    let strip = rect(0.0, y, ui.w, h);
    let w = ui.w;
    let t = if app.motion() {
        app.started.elapsed().as_secs_f32()
    } else {
        0.0
    };
    ui.clip(strip);
    // Enquanto a imagem recolorida nao chega.
    ui.fill(strip, th.bg[2]);
    super::backdrop::baked(ui, "band", strip, 90);
    ui.fill(strip, th.shade);

    let mut rng = Rng(7);
    // Riscos de luz.
    for _ in 0..46 {
        let (py, len, speed, phase, a) =
            (rng.next(), rng.next(), rng.next(), rng.next(), rng.next());
        let len = 40.0 + len * 180.0;
        let x = (phase * (w + len) + t * (120.0 + speed * 520.0)) % (w + len) - len;
        ui.fill(
            rect(x, y + py * h, len, 0.6 + a),
            rgba(0xdffbff, 0.08 + a * 0.3),
        );
    }
    // Arcos a rodar em volta do ponto de fuga.
    let (cx, cy) = (0.26 * w, y + 0.52 * h);
    for i in 0..6 {
        let r = h * (0.18 + i as f32 * 0.15);
        let spin = t * (0.5 - i as f32 * 0.06) * if i % 2 == 0 { 1.0 } else { -1.0 }
            + rng.next() * std::f32::consts::TAU;
        for k in 0..2 {
            let from = spin + k as f32 * std::f32::consts::PI;
            let pts = (0..=16)
                .map(|j| {
                    let a = from + j as f32 / 16.0 * 1.5;
                    (cx + a.cos() * r, cy + a.sin() * r * 0.8)
                })
                .collect();
            ui.op(Op::Stroke {
                pts,
                width: 1.0 + (i % 3) as f32,
                color: rgba(0xc8f6ff, 0.34 - i as f32 * 0.035),
                closed: false,
            });
        }
    }
    // Pontos a fugir do centro.
    let far = (0.5 * w).max(2.0 * h);
    for _ in 0..240 {
        let (a, phase, speed, size) = (
            rng.next() * std::f32::consts::TAU,
            rng.next(),
            rng.next(),
            rng.next(),
        );
        let p = (phase + t * (0.12 + speed * 0.35)) % 1.0;
        let d = p * p * far;
        let (px, py) = (cx + a.cos() * d, cy + a.sin() * d * 0.55);
        if px > 0.0 && px < w && py > y && py < y + h {
            let s = 1.0 + size * 2.8 * p;
            ui.quad(
                rect(px, py, s, s),
                Style::solid(rgba(0xffffff, p.min(0.85))).radius(s / 2.0),
            );
        }
    }
    // Estilhacos.
    for _ in 0..18 {
        let (px, py, len, speed) = (rng.next(), rng.next(), rng.next(), rng.next());
        let len = 14.0 + len * 46.0;
        let x = (px * (w + len) + t * (60.0 + speed * 200.0)) % (w + len) - len;
        let sy = y + py * h;
        ui.op(Op::Poly(
            vec![(x, sy), (x + len, sy - 3.0), (x + len * 0.8, sy + 2.0)],
            rgba(0xbdefff, 0.22),
        ));
    }

    let updating = app
        .band
        .as_ref()
        .is_some_and(|b| matches!(b.kind, BandKind::Download | BandKind::Install));
    let message = app.band.as_ref().map(|b| {
        match (&b.kind, &app.update.found) {
            (BandKind::Download, Some(r)) => {
                let percent = (app.update.progress() * 100.0) as u32;
                return msg::downloading(r.version, percent);
            }
            (BandKind::Download | BandKind::Install, _) => return msg::restarting().into(),
            _ => {}
        }
        if let Some(s) = app.setup.as_ref().filter(|_| b.kind == BandKind::Setup) {
            return msg::scan_count(s.read().len(), LauncherId::ALL.len());
        }
        let n = b.messages.len();
        let i = (app.band_progress() * n as f32) as usize;
        b.messages[i.min(n - 1)].clone()
    });
    let scan = app
        .band
        .as_ref()
        .filter(|b| b.kind == BandKind::Setup)
        .zip(app.setup.as_ref());
    if let Some(message) = message {
        // Na procura o texto sobe, para os launchers ficarem por baixo.
        let at = if scan.is_some() {
            strip.offset(0.0, -24.0)
        } else {
            strip
        };
        ui.text(Text::new(message, at, tk::TEXT_XL).center().outline());
        // Enquanto descarrega, dito por baixo que o Orbe vai reiniciar.
        if updating
            && app
                .band
                .as_ref()
                .is_some_and(|b| b.kind == BandKind::Download)
        {
            let under = rect(0.0, y + h / 2.0 + 14.0, w, 24.0);
            ui.text(
                Text::new(msg::update_restarts(), under, tk::TEXT_M)
                    .center()
                    .outline(),
            );
        }
    }
    if let Some((band, s)) = scan {
        slots(app, ui, band, s, y + h / 2.0 + 20.0);
    }
    ui.unclip();
    ui.fill(rect(0.0, y - 2.0, w, 2.0), rgba(0xdffbff, open));
    ui.fill(rect(0.0, y + h, w, 2.0), rgba(0xdffbff, open));

    if let Some(band) = &app.band {
        let track = rect(0.0, y + h + 2.0, w, 6.0);
        ui.fill(track, rgba(0x0a1e46, 0.55));
        ui.fill(
            rect(0.0, track.y, w * app.band_progress(), 6.0),
            th.progress,
        );
        // A meio da troca do programa ja nao se desiste.
        if band.kind == BandKind::Install {
            return;
        }
        let bw = button_width(ui, msg::cancel());
        // Dentro da faixa, a direita.
        let b = rect(
            w - bw - (0.04 * w).max(16.0),
            y + h - tk::BUTTON_H - 12.0,
            bw,
            tk::BUTTON_H,
        );
        if app.setup.is_some() {
            // So com a faixa ja aberta: antes ficaria por cima da janela que sai.
            ui.layer(intro::span(open, 0.6, 0.4), 0.0, 0.0);
            ui.text(
                Text::new(
                    msg::finding_launchers_title(),
                    rect(0.0, y - 40.0, w, 30.0),
                    tk::TEXT_XL,
                )
                .center()
                .outline(),
            );
        }
        // O botao chega com a faixa ja aberta.
        ui.layer(intro::span(open, 0.6, 0.4), 0.0, 0.0);
        // Na procura e na entrada que se lhe segue, confirmar passa a espera: o botao nao se mostra com o foco.
        let focus = ui.focus;
        let desc = if app.setup.is_some() || app.intro.entering {
            ui.focus = "";
            if app.setup.is_some() {
                msg::scanning_desc()
            } else {
                msg::loading_desc()
            }
        } else if updating {
            ""
        } else {
            msg::cancel_desc()
        };
        button(
            ui,
            "bcancel",
            b,
            msg::cancel(),
            Action::CancelBand,
            desc,
            false,
        );
        ui.focus = focus;
        meta.default_key = Some("bcancel".into());
    }
}
