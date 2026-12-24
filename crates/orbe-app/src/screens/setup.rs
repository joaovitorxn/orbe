//! Os passos da configuracao inicial, sobre o fundo da entrada: a abertura, a
//! janela que muda de um passo para o outro e a despedida.

use super::Meta;
use super::chrome::FOOT;
use super::dialogs::input_box;
use super::library::message;
use crate::action::Action;
use crate::app::{App, closing_key, launcher_key};
use crate::geom::{Rect, rect};
use crate::i18n::{self, Lang, strings as msg};
use crate::intro::{self, DONE, Finish, OPENING, TURN, ease_in_out, ease_out, hump, lerp, span};
use crate::layout;
use crate::nav::Kind;
use crate::settings::{Avatar, Mode, Tint};
use crate::setup::{Setup, Step};
use crate::theme::Mix;
use crate::theme::Theme;
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::widgets::{
    TOGGLE_W, button, button_width, edge, gel, inner, scrollbar, select_ring, selection, swatch,
    title, toggle,
};
use crate::ui::{ImgKey, Layer, Op, Style, Text, Ui, rgba, white};

const THUMB: f32 = 40.0;
const GAP: f32 = 7.0;
const COLS: usize = 4;
const PREVIEW: f32 = 112.0;
const SWATCH: (f32, f32) = (84.0, 48.0);
const SWATCH_GAP: f32 = 10.0;
/// Um idioma da lista.
const LANG: (f32, f32) = (176.0, 30.0);
const LANG_GAP: f32 = tk::GAP;
/// Altura da janela, a mesma em todos os passos.
const TALL: (f32, f32) = (270.0, 330.0);
/// Onde fica a marca por cima da janela, e o minimo para ela caber.
const MARK_Y: f32 = 46.0;
const UNDER_MARK: f32 = 62.0;

/// Os pontos do topo: os passos feitos acesos e o atual a deslizar.
pub fn dots(app: &App, ui: &mut Ui) {
    let n = Step::ALL.len();
    let (now, from, mut alpha) = match (&app.setup, &app.intro.finish) {
        (Some(s), _) => {
            let from = app.intro.turn.as_ref().map(|t| t.dot);
            (s.step.index(), from, 1.0)
        }
        (None, Some(f)) => (
            n - 1,
            None,
            1.0 - span(f.at.elapsed().as_secs_f32(), 0.0, 0.3),
        ),
        _ => return,
    };
    let open = app.intro.opening_t();
    if open < OPENING {
        alpha *= span(open, 1.2, 0.2);
    }
    let p = ease_in_out(span(app.intro.turn_t(), 0.0, TURN));
    let from = from.unwrap_or(now);
    let at = lerp(from as f32, now as f32, p);
    let t = ui.theme;
    ui.layer(alpha, 0.0, 0.0);
    let x0 = (ui.w - (n as f32 * 22.0 - 8.0)) / 2.0;
    let dot = |ui: &mut Ui, r: Rect, fill: Style| {
        ui.quad(r.inset(-2.0), Style::solid(t.deep).radius(9.0));
        ui.quad(r, fill.radius(7.0).border(1.0, rgba(0xffffff, 0.5)));
    };
    for i in 0..n {
        let r = rect(x0 + i as f32 * 22.0, 10.0, 14.0, 14.0);
        let fill = if (i as f32) < at.max(now as f32) && i != now {
            Style::vertical(&[(0.0, Mix::mix(t.accent, white(), 0.66)), (1.0, t.accent)])
        } else {
            Style::vertical(&[(0.0, t.button[0]), (1.0, t.button[2])])
        };
        dot(ui, r, fill);
    }
    let stretch = if from == now {
        0.0
    } else {
        hump(app.intro.turn_t(), TURN) * 10.0
    };
    let r = rect(x0 + at * 22.0 - stretch / 2.0, 10.0, 14.0 + stretch, 14.0);
    let lit = Style::vertical(&[(0.0, t.tab_sel[0]), (1.0, t.tab_sel[2])]).shadow(
        0.0,
        8.0,
        1.0,
        t.tab_sel_glow,
    );
    dot(ui, r, lit);
}

/// Os avatares e os fundos recolorados que se podem vir a pedir.
pub fn images(px: f32) -> Vec<ImgKey> {
    let device = |u: f32| (u * px).round().max(1.0) as u32;
    let mut out = Vec::new();
    for tint in Tint::ALL {
        if let Some(ramp) = Theme::get(*tint, false).ramp {
            for (name, mix) in [("aurora", 88), ("beams", 80), ("band", 90)] {
                out.push(ImgKey::Tinted { name, ramp, mix });
            }
        }
    }
    for a in Avatar::ALL {
        for side in [device(THUMB - 4.0), device(PREVIEW - 6.0)] {
            out.push(ImgKey::Avatar { id: a.id(), side });
        }
    }
    out
}

/* ---------- o emblema e o nome ---------- */

/// O emblema do Orbe tracado: o aro e as quatro orbitas, `drawn` de 0 a 1, e o
/// ponto de luz com a escala `dot`.
fn emblem(ui: &mut Ui, cx: f32, cy: f32, size: f32, drawn: f32, dot: f32) {
    let s = size / 60.0;
    let at = |x: f32, y: f32| (cx + (x - 30.0) * s, cy + (y - 30.0) * s);
    // (centro, raios, grossura, angulo de partida)
    let shapes: [(f32, f32, f32, f32, f32, f32); 5] = [
        (30.0, 30.0, 27.5, 27.5, 3.6, -1.6),
        (30.0, 19.4, 16.4, 7.4, 2.6, 3.1),
        (30.0, 40.6, 16.4, 7.4, 2.6, 0.0),
        (19.4, 30.0, 7.4, 16.4, 2.6, 1.6),
        (40.6, 30.0, 7.4, 16.4, 2.6, -1.6),
    ];
    for (i, (x, y, rx, ry, width, start)) in shapes.into_iter().enumerate() {
        let p = ease_out(span(drawn, i as f32 * 0.12, 0.5));
        if p <= 0.0 {
            continue;
        }
        let steps = (72.0 * p).ceil() as usize;
        let mut runs: Vec<Vec<(f32, f32)>> = vec![Vec::new()];
        for k in 0..=steps {
            let a = start + p * std::f32::consts::TAU * k as f32 / steps as f32;
            let (px, py) = (x + rx * a.cos(), y + ry * a.sin());
            // As orbitas param antes do ponto de luz.
            if i > 0 && (px - 41.0).hypot(py - 19.0) < 6.8 {
                runs.push(Vec::new());
            } else if let Some(run) = runs.last_mut() {
                run.push(at(px, py));
            }
        }
        for pts in runs.into_iter().filter(|r| r.len() > 1) {
            let closed = false;
            ui.op(Op::Stroke {
                pts: pts.clone(),
                width: (width * s * 2.4).min(16.0),
                color: rgba(0xc8f6ff, 0.12),
                closed,
            });
            ui.op(Op::Stroke {
                pts,
                width: (width * s * 0.8).min(6.0).max(width * s.min(1.0)),
                color: rgba(0xf2ffff, 1.0),
                closed,
            });
        }
    }
    if dot > 0.0 {
        let r = 4.4 * s.min(3.0) * dot;
        let (x, y) = at(41.0, 19.0);
        ui.quad(
            rect(x - r, y - r, 2.0 * r, 2.0 * r),
            Style::solid(white())
                .radius(r)
                .shadow(0.0, 2.5 * r, 0.3 * r, rgba(0xbdf4ff, 0.8)),
        );
    }
}

/// "ORBE" e o emblema: grandes ao centro na abertura, depois pequenos por cima da
/// janela. `small` e a opacidade no sitio pequeno (0 quando la nao cabem).
fn wordmark(ui: &mut Ui, open: f32, small: f32, fade: f32) {
    let m = if open < OPENING {
        ease_in_out(span(open, 0.98, 0.26))
    } else {
        1.0
    };
    let alpha = lerp(1.0, small, m) * fade;
    if alpha <= 0.0 {
        return;
    }
    let width = |ui: &Ui, s: &str, size: f32| ui.measure(s, size, crate::ui::Face::Extra, 0.14);
    let tw = |ui: &Ui, size: f32| width(ui, "ORBE", size) - size * 0.14;
    let x0 = (ui.w - (22.0 + 9.0 + tw(ui, 20.0))) / 2.0;
    let big = (ui.w / 2.0, ui.h / 2.0 - 40.0);
    let aside = (m * 1.7).min(1.0);
    let ex = lerp(big.0, x0 + 11.0, aside);
    let ey = lerp(big.1, MARK_Y, m);
    ui.layer(alpha, 0.0, 0.0);
    let (drawn, dot) = if open < OPENING {
        (span(open, 0.18, 0.62), intro::pop(span(open, 0.72, 0.18)))
    } else {
        (1.0, 1.0)
    };
    emblem(ui, ex, ey, lerp(112.0, 22.0, m), drawn, dot);

    let size = lerp(44.0, 20.0, m);
    // Ao lado, encosta-se ao emblema: nunca lhe passa por cima.
    let left = lerp(
        ui.w / 2.0 - tw(ui, size) / 2.0,
        ex + lerp(112.0, 22.0, m) / 2.0 + 9.0,
        aside,
    );
    let y = lerp(ui.h / 2.0 + 50.0, MARK_Y, m);
    // O brilho passa pelas letras, que ficam acesas atras dele.
    let sweep = span(open, 0.76, 0.34) * 1.5 - 0.25;
    if open < OPENING && (-0.25..1.25).contains(&sweep) && sweep > -0.25 {
        let x = left + sweep * tw(ui, size);
        ui.layer(alpha * hump(open - 0.76, 0.4), 0.0, 0.0);
        ui.vector("haze", rect(x - 60.0, ui.h / 2.0 + 10.0, 120.0, 80.0));
    }
    let deep = ui.theme.deep;
    for (i, letter) in ["O", "R", "B", "E"].into_iter().enumerate() {
        let mid = (i as f32 + 0.5) / 4.0;
        let (a, glow) = if open < OPENING {
            (
                ((sweep - mid) * 4.0 + 1.0).clamp(0.0, 1.0),
                (1.0 - (sweep - mid).abs() * 3.5).max(0.0),
            )
        } else {
            (1.0, 0.0)
        };
        let x = left + width(ui, &"ORBE"[..i], size);
        let color = gpui::Rgba {
            r: 1.0 - 0.38 * glow,
            g: 1.0 - 0.06 * glow,
            b: 1.0,
            a: 1.0,
        };
        ui.layer(alpha * a, 0.0, 0.0);
        ui.text(
            Text::new(letter, rect(x, y - size, size * 1.4, 2.0 * size), size)
                .color(color)
                .drop(2.0, deep),
        );
    }
}

/* ---------- a janela ---------- */

/// A janela de todos os passos: so depende da area, para os botoes nunca saltarem.
/// Fica abaixo dos pontos (e da marca, se couber) e acima da barra.
pub(super) fn window_rect(w: f32, h: f32) -> Rect {
    let width = tk::WIN_M.min(w - 24.0);
    let under = h - FOOT - UNDER_MARK - 4.0;
    let (top, room) = if under >= TALL.0 {
        (UNDER_MARK, under)
    } else {
        (30.0, h - FOOT - 34.0)
    };
    let height = room.min(TALL.1);
    let y = ((h - FOOT - height) / 2.0).max(top);
    rect((w - width) / 2.0, y, width, height)
}

fn mark_fits(win: Rect) -> f32 {
    if win.y >= UNDER_MARK - 4.0 { 1.0 } else { 0.0 }
}

fn avatar_grid() -> (f32, f32) {
    let rows = Avatar::ALL.len().div_ceil(COLS) as f32;
    (
        COLS as f32 * THUMB + (COLS - 1) as f32 * GAP,
        rows * (THUMB + GAP) - GAP,
    )
}

fn target(ui: &Ui, s: &Setup) -> Rect {
    let win = window_rect(ui.w, ui.h);
    // Na procura so a faixa: a janela dobra-se num fio ao meio.
    if s.step == Step::Scan {
        return rect(win.x, ui.h / 2.0, win.w, 0.0);
    }
    win
}

/// Entre o titulo e os botoes.
fn body(c: Rect) -> Rect {
    let top = c.y + tk::TITLE_H + tk::TITLE_GAP;
    rect(c.x, top, c.w, c.bottom() - tk::BUTTON_H - tk::GAP - top)
}

/// O corpo da janela, ainda que seja so um fio.
fn frame(ui: &mut Ui, r: Rect) {
    if r.w < 4.0 || r.h < 2.5 {
        return;
    }
    let t = ui.theme;
    let radius = tk::R_WINDOW.min(r.h / 2.0).min(r.w / 2.0);
    ui.quad(r, tk::shadow_window(Style::solid(t.window).radius(radius)));
    edge(ui, r, [radius; 4], tk::B_WINDOW.min(r.h / 2.0));
}

/// O que entra: cada linha na sua camada, cortada a janela.
struct Stage {
    clip: Rect,
    turn: f32,
    open: f32,
    dir: f32,
    gap: f32,
    /// A janela a mudar de altura leva o conteudo agarrado ao topo.
    drop: f32,
}

impl Stage {
    fn row(&self, ui: &mut Ui, i: usize) {
        let (mut a, mut dx, mut dy) = (1.0, 0.0, 0.0);
        if self.turn < DONE {
            (a, dx) = intro::row(self.turn, i, self.dir, self.gap);
            dy = self.drop;
        }
        if self.open < OPENING {
            let e = ease_out(span(self.open, 1.24 + i.min(5) as f32 * 0.02, 0.1));
            (a, dy) = (e, 6.0 * (1.0 - e));
        }
        ui.layer(a, dx, dy);
        // O recorte anda com a camada: fica onde a janela esta.
        ui.clip(self.clip.offset(-dx, -dy));
    }
}

fn ghost(ui: &mut Ui, layers: &[Layer], clip: Rect, alpha: f32, dx: f32, dy: f32) {
    if alpha <= 0.0 {
        return;
    }
    for l in layers {
        let mut l = l.clone();
        l.opacity *= alpha;
        l.dx += dx;
        l.dy += dy;
        if let Some(Op::PushClip(r)) = l.ops.first_mut() {
            *r = clip.offset(-dx, -dy);
        }
        ui.frame.layers.push(l);
    }
}

fn clip_of(win: Rect) -> Rect {
    let d = 2.5f32.min(win.h / 2.0);
    win.inset(d)
}

/// Os botoes do fundo: o de voltar a esquerda, os outros a direita.
fn footer_buttons(ui: &mut Ui, c: Rect, s: &Setup, right: &[(&str, &'static str, Action, &str)]) {
    let y = c.bottom() - tk::BUTTON_H;
    if s.step != Step::Language || s.replay {
        let label = if s.step == Step::Language {
            msg::cancel()
        } else {
            msg::back()
        };
        let w = button_width(ui, label);
        button(
            ui,
            "setup:back",
            rect(c.x, y, w, tk::BUTTON_H),
            label,
            Action::SetupBack,
            "",
            false,
        );
    }
    let mut x = c.right();
    for (key, label, action, desc) in right.iter().rev() {
        let w = button_width(ui, label);
        x -= w;
        button(
            ui,
            key,
            rect(x, y, w, tk::BUTTON_H),
            label,
            action.clone(),
            desc,
            false,
        );
        x -= tk::GAP;
    }
}

fn next() -> (&'static str, &'static str, Action, &'static str) {
    ("setup:next", msg::advance(), Action::SetupNext, "")
}

/// Os seis idiomas, cada um no seu nome e com os seus tipos; o titulo muda logo.
fn language(ui: &mut Ui, meta: &mut Meta, s: &Setup, stage: &Stage, c: Rect) {
    let t = ui.theme;
    head(ui, stage, c, msg::language());
    let current = i18n::lang();
    let area = body(c);
    let rows = Lang::ALL.len().div_ceil(2) as f32;
    let top = area.y + (area.h - rows * (LANG.1 + LANG_GAP) + LANG_GAP) / 2.0;
    let x0 = c.cx() - LANG.0 - LANG_GAP / 2.0;
    for (i, &l) in Lang::ALL.iter().enumerate() {
        if i % 2 == 0 {
            stage.row(ui, 1 + i / 2);
        }
        let r = rect(
            x0 + (i % 2) as f32 * (LANG.0 + LANG_GAP),
            top + (i / 2) as f32 * (LANG.1 + LANG_GAP),
            LANG.0,
            LANG.1,
        );
        let on = l == current;
        let key = format!("lang:{}", l.tag());
        let style = if on {
            Style::vertical(&[
                (0.0, t.tab_sel[0]),
                (0.52, t.tab_sel[1]),
                (1.0, t.tab_sel[2]),
            ])
        } else {
            gel(&t)
        };
        let style = style
            .radius(LANG.1 / 2.0)
            .border(tk::B_CONTROL, t.button_rim);
        ui.quad(r, style);
        let name = Text::new(l.own_name(), r.pad(10.0, 0.0, 10.0, 0.0), tk::TEXT_M)
            .lang(l)
            .center()
            .fit();
        ui.text(if on {
            name.color(t.tab_sel_text)
        } else {
            name.color(t.button_text).drop(1.0, rgba(0x0c1838, 0.9))
        });
        ui.hit(
            key,
            Shape::round(r, LANG.1 / 2.0).halo().reach(3.0),
            Action::PickLang(l),
            msg::use_language(l.own_name()),
            Kind::Other,
        );
        if let Some(h) = ui.last_hit() {
            h.selected = on;
        }
    }
    stage.row(ui, 4);
    footer_buttons(ui, c, s, &[next()]);
    meta.default_key = Some(format!("lang:{}", current.tag()));
}

pub fn draw(app: &App, ui: &mut Ui, meta: &mut Meta) {
    if let Some(f) = &app.intro.finish {
        finish(ui, f);
        return;
    }
    let Some(s) = &app.setup else { return };
    let open = app.intro.opening_t();
    let turn = app.intro.turn.as_ref();
    let t = app.intro.turn_t();
    let target = target(ui, s);
    meta.win = target;

    let mut shown = target;
    let mut small = mark_fits(target);
    if let Some(turn) = turn {
        let p = ease_in_out(span(t, 0.0, TURN));
        shown = intro::lerp_rect(turn.from, target, p);
        small = lerp(mark_fits(turn.from), small, p);
        // A faixa da procura tapa o centro: a marca fica onde estava.
        if s.step == Step::Scan {
            small = mark_fits(turn.from);
        }
    }
    if open < OPENING {
        shown = intro::grow(
            target,
            ease_out(span(open, 1.08, 0.14)),
            ease_in_out(span(open, 1.18, 0.18)),
        );
    }
    wordmark(ui, open, small, 1.0);
    ui.layer(1.0, 0.0, 0.0);
    // Com o teclado no ecra nao ha janela por tras dele.
    let typing = app.osk.is_some();
    if !typing {
        frame(ui, shown);
    }

    if let Some(turn) = turn.filter(|_| !typing) {
        let (a, dx) = intro::leaving(t, turn.dir);
        ghost(
            ui,
            &turn.ghost,
            clip_of(shown),
            a,
            dx,
            shown.y - turn.from.y,
        );
    }

    let stage = Stage {
        clip: clip_of(shown),
        turn: t,
        open,
        dir: turn.map_or(1.0, |t| t.dir),
        gap: if app.intro.listed.is_some() {
            intro::LIST_GAP
        } else {
            0.028
        },
        drop: shown.y - target.y,
    };
    let start = ui.frame.layers.len();
    ui.anchor = true;
    let c = inner(target);
    // Durante a procura so a faixa.
    match s.step {
        Step::Language => language(ui, meta, s, &stage, c),
        Step::Name => name(app, ui, meta, s, &stage, c),
        Step::Avatar => avatar(app, ui, meta, s, &stage, c),
        Step::Theme => theme(app, ui, meta, s, &stage, c),
        Step::Closing => closing(ui, meta, s, &stage, c),
        Step::Scan => {}
        Step::Launchers => launchers(app, ui, meta, s, &stage, c),
    }
    ui.anchor = false;
    meta.content = (start, ui.frame.layers.len());

    // O aro que se abre do campo ao confirmar o nome.
    if let Some(at) = app.intro.pulse {
        let p = span(at.elapsed().as_secs_f32(), 0.0, intro::PULSE);
        if p < 1.0 {
            let field = app.intro.field;
            let grow = 9.0 * ease_out(p);
            ui.layer(1.0, 0.0, 0.0);
            ui.quad(
                field.inset(-grow),
                Style::default()
                    .radius(field.h / 2.0 + grow)
                    .border(2.5, rgba(0x5ac8f0, 1.0 - p)),
            );
        }
    }
}

fn head(ui: &mut Ui, stage: &Stage, c: Rect, text: &str) {
    stage.row(ui, 0);
    title(ui, c, text, None);
}

fn name(app: &App, ui: &mut Ui, meta: &mut Meta, s: &Setup, stage: &Stage, c: Rect) {
    let area = body(c);
    let width = tk::WIN_S.min(c.w);
    let input = rect(
        c.cx() - width / 2.0,
        area.cy() - tk::FIELD_H / 2.0,
        width,
        tk::FIELD_H,
    );
    meta.field = input;
    // Com o teclado no ecra, o campo e desenhado la.
    if app.osk.is_some() {
        return;
    }
    head(ui, stage, c, msg::your_name());
    stage.row(ui, 1);
    input_box(app, ui, input, msg::player());
    ui.hit(
        "field",
        Shape::round(input, tk::FIELD_H / 2.0).reach(4.0),
        Action::SetupNext,
        msg::write_name_desc(),
        Kind::Other,
    );
    stage.row(ui, 2);
    footer_buttons(ui, c, s, &[next()]);
    meta.default_key = Some("field".into());
}

/// Quanto o que se acabou de escolher incha.
fn bounce(app: &App) -> f32 {
    app.intro.bounce.map_or(0.0, |at| {
        hump(at.elapsed().as_secs_f32(), intro::BOUNCE) * 4.0
    })
}

fn avatar(app: &App, ui: &mut Ui, meta: &mut Meta, s: &Setup, stage: &Stage, c: Rect) {
    let t = ui.theme;
    let (grid, tall) = avatar_grid();
    head(ui, stage, c, msg::your_avatar());
    let area = body(c);
    let top = area.y + (area.h - tall) / 2.0;
    // A amostra e a grelha, juntas ao meio da janela.
    let left = c.cx() - (PREVIEW + 32.0 + grid) / 2.0;
    stage.row(ui, 1);
    let big = rect(
        left,
        area.y + (area.h - PREVIEW - 26.0) / 2.0,
        PREVIEW,
        PREVIEW,
    );
    // Vira-se de lado e volta ja com o novo.
    let (shown, wide) = match app.intro.flip {
        Some((old, at)) => {
            let p = span(at.elapsed().as_secs_f32(), 0.0, intro::FLIP);
            let wide = (p * std::f32::consts::PI).cos().abs();
            (if p < 0.5 { old } else { s.avatar }, wide)
        }
        None => (s.avatar, 1.0),
    };
    let squeeze = |r: Rect| rect(big.cx() - r.w * wide / 2.0, r.y, r.w * wide, r.h);
    ui.quad(
        squeeze(big.inset(-2.0)),
        Style::solid(t.card_edge).radius(tk::R_PIECE + 2.0),
    );
    ui.quad(squeeze(big), Style::solid(white()).radius(tk::R_PIECE));
    let side = ui.device(PREVIEW - 6.0);
    ui.image(
        ImgKey::Avatar {
            id: shown.id(),
            side,
        },
        squeeze(big.inset(3.0)),
        9.0 * wide,
    );
    ui.text(
        Text::new(
            s.avatar.label(),
            rect(big.x, big.bottom() + 4.0, big.w, 22.0),
            tk::TEXT_M,
        )
        .center(),
    );
    let x0 = left + PREVIEW + 32.0;
    let side = ui.device(THUMB - 4.0);
    for (i, &a) in Avatar::ALL.iter().enumerate() {
        if i % COLS == 0 {
            stage.row(ui, 2 + i / COLS);
        }
        let r = rect(
            x0 + (i % COLS) as f32 * (THUMB + GAP),
            top + (i / COLS) as f32 * (THUMB + GAP),
            THUMB,
            THUMB,
        );
        let grown = if s.avatar == a {
            r.inset(-bounce(app))
        } else {
            r
        };
        let key = format!("av:{}", a.id());
        ui.quad(grown, Style::solid(white()).radius(8.0));
        ui.image(ImgKey::Avatar { id: a.id(), side }, grown.inset(2.0), 6.0);
        if s.avatar == a {
            select_ring(ui, grown, 8.0);
        } else {
            ui.quad(
                r,
                Style::default()
                    .radius(8.0)
                    .border(tk::B_CONTROL, t.button_rim),
            );
        }
        let shape = if s.avatar == a {
            Shape::round(grown.inset(-3.0), 11.0)
        } else {
            Shape::round(r, 8.0)
        };
        ui.hit(
            key,
            shape.halo().reach(2.0),
            Action::PickAvatar(a),
            msg::use_avatar(a.label()),
            Kind::Other,
        );
        if let Some(h) = ui.last_hit() {
            h.selected = s.avatar == a;
        }
    }
    stage.row(ui, 5);
    footer_buttons(ui, c, s, &[next()]);
    meta.default_key = Some(format!("av:{}", s.avatar.id()));
}

fn theme(app: &App, ui: &mut Ui, meta: &mut Meta, s: &Setup, stage: &Stage, c: Rect) {
    let t = ui.theme;
    let chosen = app.settings.tint;
    head(ui, stage, c, msg::your_theme());
    let (w, h) = SWATCH;
    let area = body(c);
    let top = area.y + (area.h - (2.0 * h + SWATCH_GAP + 63.0)) / 2.0;
    let x0 = c.cx() - (4.0 * w + 3.0 * SWATCH_GAP) / 2.0;
    for (i, &tint) in Tint::ALL.iter().enumerate() {
        if i % 4 == 0 {
            stage.row(ui, 1 + i / 4);
        }
        let r = rect(
            x0 + (i % 4) as f32 * (w + SWATCH_GAP),
            top + (i / 4) as f32 * (h + SWATCH_GAP),
            w,
            h,
        );
        let grown = if chosen == tint {
            r.inset(-bounce(app))
        } else {
            r
        };
        let key = format!("th:{}", tint.id());
        swatch(ui, grown, tint, false);
        if chosen == tint {
            select_ring(ui, grown, 6.0);
        }
        let shape = if chosen == tint {
            Shape::round(grown.inset(-3.0), 9.0)
        } else {
            Shape::round(r, 6.0)
        };
        ui.hit(
            key,
            shape.halo().reach(2.0),
            Action::Pick(tint),
            msg::use_theme(tint.label()),
            Kind::Other,
        );
        if let Some(hit) = ui.last_hit() {
            hit.selected = chosen == tint;
        }
    }
    let y = top + 2.0 * h + SWATCH_GAP + 7.0;
    stage.row(ui, 3);
    ui.text(Text::new(chosen.label(), rect(c.x, y, c.w, 20.0), tk::TEXT_M).center());

    stage.row(ui, 4);
    const SEG: f32 = 112.0;
    let x0 = c.cx() - 1.5 * SEG;
    let track = rect(x0 - 3.0, y + 24.0, 3.0 * SEG + 6.0, 30.0);
    ui.quad(
        track,
        Style::solid(t.tube)
            .radius(track.h / 2.0)
            .border(tk::B_CONTROL, t.tube_rim),
    );
    for (i, &mode) in Mode::ALL.iter().enumerate() {
        let r = rect(x0 + i as f32 * SEG, track.y + 3.0, SEG, 24.0);
        let on = app.settings.mode == mode;
        let key = format!("md:{}", mode.id());
        let style = if on {
            Style::vertical(&[
                (0.0, t.tab_sel[0]),
                (0.52, t.tab_sel[1]),
                (1.0, t.tab_sel[2]),
            ])
        } else {
            gel(&t)
        };
        ui.quad(r, style.radius(r.h / 2.0).border(1.0, t.button_rim));
        let label = Text::new(mode.label(), r.pad(4.0, 0.0, 4.0, 0.0), tk::TEXT_S)
            .center()
            .fit();
        ui.text(if on {
            label.color(t.tab_sel_text)
        } else {
            label.color(t.button_text).drop(1.0, rgba(0x0c1838, 0.9))
        });
        let desc = match mode {
            Mode::Light => msg::light_desc(),
            Mode::Dark => msg::dark_desc(),
            Mode::Auto => msg::auto_mode_desc(),
        };
        // Encostados uns aos outros: o foco fica por dentro.
        let shape = Shape::round(r, r.h / 2.0).halo().inside();
        ui.hit(key, shape, Action::PickMode(mode), desc, Kind::Other);
        if let Some(hit) = ui.last_hit() {
            hit.selected = on;
        }
    }
    stage.row(ui, 5);
    footer_buttons(ui, c, s, &[next()]);
    meta.default_key = Some(format!("th:{}", chosen.id()));
}

/// Ficar na bandeja ou sair: as mesmas pilulas dos idiomas, e uma linha sobre a
/// escolhida.
fn closing(ui: &mut Ui, meta: &mut Meta, s: &Setup, stage: &Stage, c: Rect) {
    let t = ui.theme;
    head(ui, stage, c, msg::closing_title());
    let area = body(c);
    let top = area.y + (area.h - LANG.1 - 36.0) / 2.0;
    let x0 = c.cx() - LANG.0 - LANG_GAP / 2.0;
    stage.row(ui, 1);
    for (i, tray) in [true, false].into_iter().enumerate() {
        let r = rect(x0 + i as f32 * (LANG.0 + LANG_GAP), top, LANG.0, LANG.1);
        let on = s.close_to_tray == tray;
        let style = if on {
            Style::vertical(&[
                (0.0, t.tab_sel[0]),
                (0.52, t.tab_sel[1]),
                (1.0, t.tab_sel[2]),
            ])
        } else {
            gel(&t)
        };
        ui.quad(
            r,
            style
                .radius(LANG.1 / 2.0)
                .border(tk::B_CONTROL, t.button_rim),
        );
        let (label, hint) = if tray {
            (msg::closing_tray(), msg::closing_tray_hint())
        } else {
            (msg::quit(), msg::closing_quit_hint())
        };
        let label = Text::new(label, r.pad(10.0, 0.0, 10.0, 0.0), tk::TEXT_M)
            .center()
            .fit();
        ui.text(if on {
            label.color(t.tab_sel_text)
        } else {
            label.color(t.button_text).drop(1.0, rgba(0x0c1838, 0.9))
        });
        ui.hit(
            closing_key(tray),
            Shape::round(r, LANG.1 / 2.0).halo().reach(3.0),
            Action::PickClosing(tray),
            hint,
            Kind::Other,
        );
        if let Some(h) = ui.last_hit() {
            h.selected = on;
        }
    }
    stage.row(ui, 2);
    let hint = if s.close_to_tray {
        msg::closing_tray_hint()
    } else {
        msg::closing_quit_hint()
    };
    let line = rect(c.x, top + LANG.1 + 14.0, c.w, 22.0);
    ui.text(Text::new(hint, line, tk::TEXT_M).center().fit());
    stage.row(ui, 3);
    footer_buttons(ui, c, s, &[next()]);
    meta.default_key = Some(closing_key(s.close_to_tray).into());
}

/// A mesma lista dos Launchers: cabecalho, linhas e a escolha de mostrar.
fn launchers(app: &App, ui: &mut Ui, meta: &mut Meta, s: &Setup, stage: &Stage, c: Rect) {
    let found = s.installed();
    let t = ui.theme;
    head(ui, stage, c, msg::launchers());
    let area = body(c);
    if found.is_empty() {
        stage.row(ui, 1);
        message(ui, area, msg::no_launcher_found(), None);
        stage.row(ui, 2);
        footer_buttons(
            ui,
            c,
            s,
            &[
                (
                    "setup:scan",
                    msg::scan_again(),
                    Action::SetupScan,
                    msg::scan_desc(),
                ),
                (
                    "setup:next",
                    msg::enter(),
                    Action::SetupNext,
                    msg::enter_desc(),
                ),
            ],
        );
        meta.default_key = Some("setup:scan".into());
        return;
    }
    let listed = app.intro.listed_t();
    let n = found.len();
    let header = rect(area.x, area.y, area.w, tk::HEAD_H);
    let top = header.bottom() + 2.0;
    let fit = layout::rows_fit(area.bottom() - top, tk::ROW_BIG);
    let shown = fit.min(n);
    let view = rect(area.x, top, area.w, shown as f32 * tk::ROW_BIG);
    let content = n as f32 * tk::ROW_BIG;
    meta.scroll_max = (content - view.h).max(0.0);
    meta.stops = layout::row_stops(n, fit, tk::ROW_BIG);
    let scroll = layout::nearest(&meta.stops, app.scroll);
    meta.scroll = Some(scroll);
    let scrolls = meta.scroll_max > 0.0;
    // A barra de rolagem leva o seu lugar.
    let width = if scrolls {
        area.w - tk::SCROLL_W - 2.0
    } else {
        area.w
    };
    const SHOW: f32 = 72.0;
    const GAMES: f32 = 90.0;
    let show_x = area.x + width - SHOW;
    let games_x = show_x - tk::GAP - GAMES;
    let name_x = area.x + 10.0 + tk::ICON_M + tk::GAP + 2.0;
    stage.row(ui, 1);
    ui.quad(header, Style::solid(t.header).radius(tk::HEAD_H / 2.0));
    let cell = |s: &'static str, x: f32, w: f32| {
        Text::new(s, rect(x, header.y, w, header.h), tk::TEXT_S)
            .color(t.header_text)
            .fit()
    };
    ui.text(cell(msg::name(), name_x, 160.0));
    ui.text(cell(msg::games(), games_x, GAMES).right());
    ui.text(cell(msg::show(), show_x, SHOW).center());
    let mut y = view.y - scroll;
    for (i, id) in found.into_iter().enumerate() {
        stage.row(ui, 1 + i);
        if scrolls {
            ui.scroll_in(Some((5, view)));
            ui.clip(view);
        }
        let r = rect(area.x, y, width, tk::ROW_BIG);
        let key = format!("setup:{}", launcher_key(id));
        if ui.focused(&key) {
            ui.quad(r, selection(&t).radius(tk::ROW_BIG / 2.0));
        }
        let side = tk::ICON_M;
        ui.launcher(id, rect(r.x + 10.0, r.cy() - side / 2.0, side, side));
        let name = rect(name_x, r.y, games_x - name_x - tk::GAP, r.h);
        ui.text(Text::new(i18n::name(id), name, tk::TEXT_M).fit());
        // A contagem corre quando a linha aparece.
        let wait = 0.1 + i as f32 * intro::LIST_GAP;
        let games = intro::count_up(listed - wait, s.games(id));
        ui.text(
            Text::new(
                games.to_string(),
                rect(games_x, r.y, GAMES, r.h),
                tk::TEXT_M,
            )
            .right(),
        );
        toggle(
            ui,
            show_x + (SHOW - TOGGLE_W) / 2.0,
            r.cy(),
            !s.off.contains(&id),
        );
        ui.hit(
            key,
            Shape::round(r, tk::ROW_BIG / 2.0).inside(),
            Action::SetupToggle(id),
            msg::show_in_orbe(i18n::name(id)),
            Kind::Row,
        );
        if scrolls {
            ui.unclip();
            ui.scroll_in(None);
        }
        y += tk::ROW_BIG;
    }
    stage.row(ui, 1 + n);
    if scrolls {
        scrollbar(ui, rect(area.x, view.y, area.w, view.h), scroll, content);
    }
    footer_buttons(
        ui,
        c,
        s,
        &[(
            "setup:next",
            msg::enter(),
            Action::SetupNext,
            msg::enter_desc(),
        )],
    );
    meta.default_key = Some("setup:next".into());
}

/// A despedida: a janela dobra-se num fio, o fio junta-se na esfera do emblema e
/// esta abre-se para a entrada.
fn finish(ui: &mut Ui, f: &Finish) {
    let t = f.at.elapsed().as_secs_f32();
    let win = f.from;
    let tall = ease_in_out(span(t, 0.02, 0.18));
    let wide = ease_in_out(span(t, 0.18, 0.16));
    let shown = rect(
        win.cx() - win.w * (1.0 - wide) / 2.0,
        win.cy() - lerp(win.h, 3.0, tall) / 2.0,
        win.w * (1.0 - wide),
        lerp(win.h, 3.0, tall),
    );
    wordmark(ui, DONE, mark_fits(win), 1.0 - span(t, 0.0, 0.3));
    ui.layer(1.0, 0.0, 0.0);
    frame(ui, shown);
    let alpha = 1.0 - span(t, 0.0, 0.12);
    ghost(ui, &f.ghost, clip_of(shown), alpha, 0.0, shown.y - win.y);

    let born = intro::pop(span(t, 0.26, 0.22));
    if born <= 0.0 {
        return;
    }
    let open = span(t, 0.56, 0.34).powi(2);
    let cx = lerp(win.cx(), ui.w / 2.0, open);
    let cy = lerp(win.cy(), ui.h / 2.0, open);
    let r = 48.0 * born + open * ui.w * 0.6;
    ui.layer(1.0 - span(t, 0.62, 0.27), 0.0, 0.0);
    let ball = rect(cx - r, cy - r, 2.0 * r, 2.0 * r);
    ui.quad(
        ball,
        Style::solid(rgba(0x9fd8ff, 0.16))
            .radius(r)
            .shadow(0.0, 30.0, 4.0, rgba(0xbdf4ff, 0.45)),
    );
    ui.quad(
        ball,
        Style::default().radius(r).border(2.5, rgba(0xf2ffff, 0.85)),
    );
    emblem(ui, cx, cy, r * 1.5, span(t, 0.26, 0.3), born.min(1.0));
}
