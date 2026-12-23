//! Barra de cima, faixa de baixo e avisos passageiros.

use super::ease;
use crate::action::{Action, Hub};
use crate::app::{App, Screen};
use crate::commands::{self, Cmd, Ctx};
use crate::geom::{Rect, rect};
use crate::i18n::strings as msg;
use crate::input::Mode;
use crate::nav::Kind;
use crate::pad::{self, Btn, Label, PadKind};
use crate::settings::{Clock, ConfirmWith};
use crate::slider;
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::widgets::{glyph, glyph_width, icon_button, keycap, knob};
use crate::ui::{Face, Hit, Style, Text, Ui, rgb, rgba, white};
use crate::volume::Channel;

pub const TOP: f32 = 56.0;
pub const FOOT: f32 = 34.0;

/// Lado do disco de um botao redondo do seletor; com o fio de fora, `BALL_TOOL`.
const ROUND: f32 = tk::BALL_TOOL - 2.0;
/// De um disco ao seguinte: os dois fios e a folga de 2.
const SPACE: f32 = 4.0;
/// Onde cabe o contorno do foco sem passar por cima do vizinho.
const HUB_REACH: f32 = 2.0;

fn hub_icon(hub: Hub) -> (&'static str, &'static str, &'static str) {
    match hub {
        Hub::Home => ("top:home", "home", msg::back_home_desc()),
        Hub::Library => ("top:library", "library", msg::open_library_desc()),
        Hub::Launchers => ("top:launchers", "launchers", msg::open_launchers_desc()),
        Hub::Search => ("top:search", "search", msg::search_game_desc()),
        Hub::Settings => ("top:settings", "settings", msg::open_settings_desc()),
    }
}

/// O seletor de seccoes, encostado a direita; devolve onde comeca.
pub fn sections(app: &App, ui: &mut Ui) -> f32 {
    let now = app.hub();
    let t = ease(app.anim.hub.map(|h| h.1), 0.0, tk::T_FAST);
    let old = app.anim.hub.map(|h| h.0);
    let full: Vec<f32> = Hub::ALL
        .iter()
        .map(|h| ui.measure(h.label(), tk::TEXT_S, Face::Extra, 0.02) + ROUND + 12.0)
        .collect();
    let widths: Vec<f32> = Hub::ALL
        .iter()
        .zip(&full)
        .map(|(&h, &w)| {
            if h == now {
                ROUND + (w - ROUND) * t
            } else if old == Some(h) {
                w + (ROUND - w) * t
            } else {
                ROUND
            }
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + SPACE * (Hub::ALL.len() - 1) as f32;

    // LB/RB (ou Q/E) as duas pontas; com o rato, nada.
    let style = pad::style(
        app.settings.buttons,
        app.controller.as_ref().map(|c| c.kind),
    );
    let ends = match app.mode() {
        Mode::Pad => Some([
            Glyph::Pad(pad::label(style, Btn::L)),
            Glyph::Pad(pad::label(style, Btn::R)),
        ]),
        Mode::Keyboard => Some([Glyph::Key("Q"), Glyph::Key("E")]),
        Mode::Mouse => None,
    };
    let end_w = ends.as_ref().map_or([0.0; 2], |e| {
        [glyph_w(ui, &e[0]) + 5.0, glyph_w(ui, &e[1]) + 5.0]
    });
    let right = ui.w - 14.0 - end_w[1];
    let start = right - total;
    let cy = TOP / 2.0;
    if let Some(ends) = &ends {
        for (g, x) in ends.iter().zip([start - end_w[0], right + 5.0]) {
            match g {
                Glyph::Pad(l) => {
                    glyph(ui, *l, x, cy);
                }
                Glyph::Key(k) => {
                    keycap(ui, k, x, cy);
                }
                Glyph::LeftRight | Glyph::UpDown => {}
            }
        }
    }
    let mut x = start;
    let mut placed = Vec::new();
    for (i, &h) in Hub::ALL.iter().enumerate() {
        placed.push((h, rect(x, cy - ROUND / 2.0, widths[i], ROUND), full[i]));
        x += widths[i] + SPACE;
    }
    for (hub, r, full) in placed {
        let (key, icon, desc) = hub_icon(hub);
        if hub == now {
            lit_section(ui, key, r, full, hub, icon, desc);
        } else {
            icon_button(ui, key, r, icon, Action::Hub(hub), desc);
            ui.reach(HUB_REACH);
        }
    }
    start - end_w[0]
}

/// A seccao atual: pilula de gel acesa, com o icone e o nome.
fn lit_section(
    ui: &mut Ui,
    key: &str,
    r: Rect,
    full: f32,
    hub: Hub,
    icon: &'static str,
    desc: &str,
) {
    let t = ui.theme;
    let radius = r.h / 2.0;
    ui.quad(
        r.inset(-1.0),
        Style::solid(t.deep)
            .radius(radius + 1.0)
            .shadow(0.0, 9.0, 1.0, t.tab_sel_glow),
    );
    ui.quad(
        r,
        Style::vertical(&[
            (0.0, t.tab_sel[0]),
            (0.52, t.tab_sel[1]),
            (1.0, t.tab_sel[2]),
        ])
        .radius(radius)
        .border(1.5, t.button_rim),
    );
    ui.clip(r.inset(1.5));
    ui.svg(
        icon,
        rect(r.x + 3.0, r.cy() - tk::ICON_S / 2.0, tk::ICON_S, tk::ICON_S),
        t.tab_sel_text,
    );
    ui.text(
        Text::new(
            hub.label(),
            rect(r.x + 27.0, r.y, full - 27.0, r.h),
            tk::TEXT_S,
        )
        .color(t.tab_sel_text),
    );
    ui.unclip();
    let shape = Shape::pill(r.inset(-1.0)).halo().reach(HUB_REACH);
    ui.hit(key, shape, Action::Hub(hub), desc, Kind::Other);
    if let Some(h) = ui.last_hit() {
        h.selected = true;
    }
}

pub fn top(app: &App, ui: &mut Ui) {
    let avatar = rect(18.0, 9.0, 38.0, 38.0);
    ui.quad(
        avatar.inset(-0.5),
        Style::solid(rgb(0xdfe6f2))
            .radius(6.5)
            .shadow(2.0, 4.0, 0.0, rgba(0x000000, 0.4)),
    );
    ui.avatar(app.settings.avatar, avatar.inset(2.0), 5.0);
    ui.hit(
        "top:avatar",
        Shape::round(avatar.inset(-0.5), 6.5).halo().reach(3.0),
        Action::OpenAvatar,
        msg::change_avatar_desc(),
        Kind::Footer,
    );
    let cluster = sections(app, ui);
    let now = &app.now;
    let time = now.time(app.settings.clock == Clock::H12);
    let full = msg::header_date(now.date(), now.weekday_short(), &time);
    let left = avatar.right() + 8.0;
    // Lugar minimo para o nome antes do relogio.
    let least = left
        + ui.measure(app.settings.shown_name(), tk::TEXT_M, Face::Extra, 0.02)
            .min(70.0)
        + 8.0;
    let wide = |ui: &Ui, s: &str| ui.measure(s, tk::TEXT_M, Face::Extra, 0.02) + 23.0;
    // Ao centro; a data sai antes da hora.
    let fw = wide(ui, &full);
    let fx = (ui.w - fw) / 2.0;
    let (clock, x, cw) = if fx >= least && fx + fw <= cluster - 8.0 {
        (full, fx, fw)
    } else {
        let w = wide(ui, &time);
        (time, ((ui.w - w) / 2.0).min(cluster - 8.0 - w), w)
    };
    // O nome acaba antes do relogio.
    let room = 190.0f32.min(x - 8.0 - left);
    let name = shorten(ui, app.settings.shown_name(), tk::TEXT_M, room);
    ui.text(Text::new(name, rect(left, 9.0, room, 38.0), tk::TEXT_M).outline());
    ui.vector("clockdot", rect(x, TOP / 2.0 - 7.5, 15.0, 15.0));
    ui.text(Text::new(clock, rect(x + 23.0, 0.0, cw, TOP), tk::TEXT_M).outline());
}

pub fn footer(app: &App, ui: &mut Ui) {
    let login = app.screen != Screen::Main;
    let t = ui.theme;
    let bar = rect(0.0, ui.h - FOOT, ui.w, FOOT);
    let bg = if login { t.foot_login } else { t.foot };
    ui.fill(bar, bg);
}

/* ---------- som ---------- */

const SOUND: f32 = tk::BALL_S;
const SOUND_GAP: f32 = tk::GAP;
const SOUND_EDGE: f32 = 10.0;
/// Entre o fim da frase de contexto e o primeiro botao de som.
const SENTENCE_GAP: f32 = 12.0;
const PANEL_W: f32 = 34.0;
const PANEL_H: f32 = 118.0;
/// Entre o botao e o seu deslizante: o contorno do foco cabe aqui.
const PANEL_GAP: f32 = 7.0;

/// O botao de um canal de som, numa janela de `w` por `h` unidades.
fn sound_button(w: f32, h: f32, channel: Channel) -> Rect {
    let after = match channel {
        Channel::Sfx => SOUND + SOUND_GAP,
        Channel::Music => 0.0,
    };
    let x = w - SOUND_EDGE - SOUND - after;
    rect(x, h - FOOT + 6.0, SOUND, SOUND)
}

/// Onde a frase de contexto acaba, seja qual for o ecra.
fn sentence_end(w: f32) -> f32 {
    sound_button(w, 0.0, Channel::Sfx).x - SENTENCE_GAP
}

/// O sitio da frase: sempre encostada a direita.
fn sentence_rect(w: f32, y: f32, text: f32) -> Rect {
    rect(sentence_end(w) - text, y, text, FOOT)
}

/// O deslizante de um canal: o painel, a zona em que o rato o mantem aberto (vai
/// ate ao botao) e a calha.
fn volume_panel(w: f32, h: f32, channel: Channel) -> (Rect, Rect, Rect) {
    let b = sound_button(w, h, channel);
    let panel = rect(
        b.cx() - PANEL_W / 2.0,
        b.y - PANEL_GAP - PANEL_H,
        PANEL_W,
        PANEL_H,
    );
    let zone = rect(panel.x, panel.y, panel.w, b.y - panel.y);
    let track = rect(panel.cx() - 5.0, panel.y + 25.0, 10.0, PANEL_H - 33.0);
    (panel, zone, track)
}

/// Os dois botoes de som. Entram antes da barra de comandos, que fala do que tem
/// o foco, e depois das janelas, que assim nao os tapam.
pub fn sound(app: &App, ui: &mut Ui) {
    let t = ui.theme;
    for channel in Channel::ALL {
        let r = sound_button(ui.w, ui.h, channel);
        let level = channel.shown(&app.settings);
        let lit = ui.focused(channel.key());
        ui.quad(
            r,
            Style::solid(rgba(0x091436, if lit { 0.95 } else { 0.6 }))
                .radius(SOUND / 2.0)
                .border(tk::B_CONTROL, t.rim_light),
        );
        ui.svg(channel.icon(level), r.inset(3.5), white());
        let desc = if channel.audible(&app.settings) {
            msg::volume_is(channel.label(), channel.volume(&app.settings))
        } else {
            msg::muted(channel.label())
        };
        ui.hit(
            channel.key(),
            Shape::pill(r).halo().reach(2.0),
            Action::Volume(channel),
            desc,
            Kind::Footer,
        );
        // Sem botao escrito: a dica diz o que o confirmar faz mesmo.
        if let Some(hit) = ui.last_hit() {
            hit.label = Some(if channel.audible(&app.settings) {
                msg::mute()
            } else {
                msg::unmute()
            });
        }
    }
}

/// O deslizante do canal aberto, por cima de tudo.
pub fn volume_slider(app: &App, ui: &mut Ui) {
    let Some(channel) = app.volume_open() else {
        return;
    };
    let t = ui.theme;
    let (panel, zone, track) = volume_panel(ui.w, ui.h, channel);
    ui.quad(
        panel,
        tk::shadow_piece(
            Style::solid(t.deep)
                .radius(PANEL_W / 2.0)
                .border(tk::B_CONTROL, t.rim_light),
        ),
    );
    let volume = channel.volume(&app.settings);
    ui.text(
        Text::new(
            volume.to_string(),
            rect(panel.x, panel.y + 4.0, panel.w, 17.0),
            tk::TEXT_S,
        )
        .color(white())
        .center(),
    );
    ui.quad(
        track,
        Style::solid(t.tube)
            .radius(5.0)
            .border(tk::B_CONTROL, t.tube_rim),
    );
    // A bola nunca passa das pontas da calha.
    let cy = slider::VOLUME.y_of(volume, track);
    let fill = rect(
        track.x + 2.0,
        cy,
        track.w - 4.0,
        (track.bottom() - 2.0 - cy).max(0.0),
    );
    let color = if channel.audible(&app.settings) {
        t.accent
    } else {
        t.disabled
    };
    ui.quad(fill, Style::solid(color).radius(3.0));
    knob(ui, track.cx(), cy);
    ui.frame.popover = Some((channel, zone, track));
}

const WORD: f32 = tk::TEXT_S;
/// Entre o glifo e a palavra, e entre duas dicas.
const NEAR: f32 = 5.0;
const APART: f32 = 16.0;
/// Entre a ultima dica e a frase.
const SENTENCE_FROM: f32 = 24.0;
const LEFT: f32 = 12.0;

#[derive(Debug, PartialEq)]
enum Glyph {
    Pad(Label),
    LeftRight,
    UpDown,
    Key(&'static str),
}

fn glyphs(cmd: Cmd, keys: bool, style: PadKind, confirm: ConfirmWith) -> Vec<Glyph> {
    use Glyph::{Key, LeftRight, Pad};
    if keys {
        return match cmd {
            Cmd::Confirm => vec![Key("Enter")],
            Cmd::Back => vec![Key("Esc")],
            Cmd::Details | Cmd::Dismiss => vec![Key("X")],
            Cmd::Search => vec![Key("/")],
            Cmd::Section => vec![Key("Q"), Key("E")],
            Cmd::Change => vec![Key("←"), Key("→")],
            Cmd::Tab => vec![Key("PgUp"), Key("PgDn")],
            Cmd::Erase => vec![Key("Bksp")],
            Cmd::Space => vec![Key(msg::space())],
            Cmd::Ok => vec![Key("Enter")],
        };
    }
    let (confirm, back) = pad::confirm_back(confirm);
    let b = |btn| Pad(pad::label(style, btn));
    match cmd {
        Cmd::Confirm => vec![b(confirm)],
        Cmd::Back => vec![b(back)],
        Cmd::Details | Cmd::Dismiss => vec![b(Btn::West)],
        Cmd::Search => vec![b(Btn::North)],
        Cmd::Section => vec![b(Btn::L), b(Btn::R)],
        Cmd::Change => vec![LeftRight],
        Cmd::Tab => vec![b(Btn::Lt), b(Btn::Rt)],
        Cmd::Erase => vec![b(Btn::West)],
        Cmd::Space => vec![b(Btn::North)],
        Cmd::Ok => vec![b(Btn::Start)],
    }
}

fn glyph_w(ui: &Ui, g: &Glyph) -> f32 {
    match g {
        Glyph::Pad(l) => glyph_width(ui, *l),
        Glyph::LeftRight | Glyph::UpDown => 19.0,
        Glyph::Key(k) => (ui.measure(k, tk::TEXT_XS, Face::Extra, 0.02) + 11.0).max(18.0),
    }
}

/// Encurta com reticencias; vazia se nem um pouco couber.
fn shorten(ui: &Ui, s: &str, size: f32, room: f32) -> String {
    let fits = |t: &str| ui.measure(t, size, Face::Extra, 0.02) <= room;
    if fits(s) {
        return s.to_string();
    }
    let mut cut: String = s.to_string();
    while cut.pop().is_some() {
        let t = format!("{}…", cut.trim_end());
        if cut.chars().count() < 8 {
            break;
        }
        if fits(&t) {
            return t;
        }
    }
    String::new()
}

/// O que as dicas precisam de saber: o estado, o alvo com o foco e as palavras
/// dos botoes de aceitar e de desistir que estao no ecra.
pub fn hint_ctx<'a>(app: &'a App, hits: &'a [Hit], focus: &'a str) -> Ctx<'a> {
    let mut ctx = app.ctx(hits.iter().find(|h| h.key == focus), focus);
    let written = |matches: fn(&Action) -> bool| {
        hits.iter()
            .filter(|h| !h.disabled && matches(&h.action))
            .find_map(|h| h.label)
    };
    ctx.commit = written(|a| matches!(a, Action::Ok | Action::SubmitGame | Action::SetupNext));
    ctx.cancel = written(|a| {
        matches!(
            a,
            Action::CloseDialog | Action::CancelBand | Action::SetupBack
        )
    });
    ctx
}

/// Os comandos a esquerda e a frase de contexto no espaco que sobra. Desenhada por
/// cima das janelas: com um dialogo aberto, sao os dele que se veem.
pub fn commands_bar(app: &App, ui: &mut Ui) {
    // Na despedida da configuracao nada ha para fazer.
    if app.intro.finish.is_some() {
        return;
    }
    let target = ui.frame.hits.iter().find(|h| h.key == ui.focus);
    let mut desc = target.map(|h| h.desc.clone()).unwrap_or_default();
    let short = target.and_then(|h| short_desc(&h.action));
    let keys = app.shows_keys();
    let ctx = hint_ctx(app, &ui.frame.hits, ui.focus);
    let label = ctx.label;
    let list = commands::hints(&ctx);
    let style = pad::style(
        app.settings.buttons,
        app.controller.as_ref().map(|c| c.kind),
    );
    let y = ui.h - FOOT;
    let end = sentence_end(ui.w);
    let drawn: Vec<(commands::Hint, Vec<Glyph>, f32, f32)> = list
        .into_iter()
        .map(|h| {
            // No som o valor muda para cima e para baixo.
            let g = match h.cmd {
                Cmd::Change if Channel::from_key(ui.focus).is_some() => {
                    if keys {
                        vec![Glyph::Key("↑"), Glyph::Key("↓")]
                    } else {
                        vec![Glyph::UpDown]
                    }
                }
                _ => glyphs(h.cmd, keys, style, app.settings.confirm),
            };
            let gw: f32 = g.iter().map(|g| glyph_w(ui, g) + 3.0).sum::<f32>() - 3.0;
            let tw = ui.measure(h.word, WORD, Face::Extra, 0.02) + 2.0;
            (h, g, gw, gw + NEAR + tw)
        })
        .collect();
    let widths: Vec<f32> = drawn.iter().map(|d| d.3).collect();
    // Uma frase que so repete a dica ou o botao nao se escreve.
    let said = |w: &str| plain(&desc) == plain(w);
    if label.is_some_and(said) || drawn.iter().any(|d| said(d.0.word)) {
        desc.clear();
    }
    let size = tk::TEXT_M;
    let wide = |ui: &Ui, s: &str| ui.measure(s, size, Face::Extra, 0.02);
    // As dicas cedem o lugar a frase, ate pouco mais de metade da faixa; ao toast,
    // que dura pouco, cedem o que ele precisar.
    let room = end - LEFT;
    let toast = app
        .toast
        .as_ref()
        .map(|(text, _)| toast_rect(ui.w, ui.h, wide(ui, text)).w);
    let for_hints = match toast {
        Some(w) => room - w - SENTENCE_FROM,
        None => {
            let wanted = if desc.is_empty() {
                0.0
            } else {
                wide(ui, &desc) + SENTENCE_FROM + 2.0
            };
            (room - wanted).clamp(room * 0.56, room * 0.72)
        }
    };
    let count = commands::fit(&widths, APART, for_hints);
    ui.layer(1.0, 0.0, 0.0);
    let cy = y + FOOT / 2.0;
    let mut x = LEFT;
    for (hint, g, gw, w) in drawn.into_iter().take(count) {
        let area = rect(x, y, w, FOOT);
        let over = app.mode() == Mode::Mouse && area.contains(app.pointer.0, app.pointer.1);
        let mut gx = x;
        for g in &g {
            gx += match g {
                Glyph::Pad(l) => glyph(ui, *l, gx, cy),
                Glyph::LeftRight => {
                    ui.vector("pad-lr", rect(gx, cy - 9.5, 19.0, 19.0));
                    19.0
                }
                Glyph::UpDown => {
                    ui.vector("pad-ud", rect(gx, cy - 9.5, 19.0, 19.0));
                    19.0
                }
                Glyph::Key(k) => keycap(ui, k, gx, cy),
            } + 3.0;
        }
        let mut word = Text::new(hint.word, rect(x + gw + NEAR, y, w - gw, FOOT), WORD).outline();
        if over {
            word = word.color(rgb(0xbdf0ff));
        }
        ui.text(word);
        ui.frame.bar.push((area, hint.cmd));
        x += w + APART;
    }
    // O toast esta no lugar da frase.
    if toast.is_some() {
        return;
    }
    // Folga larga, para a frase nao parecer mais uma dica.
    let from = if count > 0 {
        x - APART + SENTENCE_FROM
    } else {
        LEFT
    };
    // A frase ve-se inteira ou nao se ve: se nao couber, tenta-se a curta.
    let fits = |ui: &Ui, s: &str| wide(ui, s) <= end - from - 2.0;
    if !fits(ui, &desc) {
        desc = short.map(str::to_string).unwrap_or_default();
    }
    if desc.is_empty() || !fits(ui, &desc) {
        return;
    }
    let tw = wide(ui, &desc);
    ui.text(Text::new(desc, sentence_rect(ui.w, y, tw + 2.0), size).outline());
}

/// Sem pontuacao nem maiusculas, para comparar uma frase com uma palavra.
fn plain(s: &str) -> String {
    s.trim_end_matches(['.', '。', '!', '！']).to_lowercase()
}

/// A frase sem o nome, para quando a inteira nao cabe.
fn short_desc(action: &Action) -> Option<&'static str> {
    match action {
        Action::Details(_) => Some(msg::see_details_short()),
        Action::Feature(_) => Some(msg::feature_short()),
        _ => None,
    }
}

/// Nome do ecra em grande, a passar, ao trocar de seccao.
pub fn title_flash(app: &App, ui: &mut Ui) {
    let Some((view, at)) = app.anim.title else {
        return;
    };
    let t = at.elapsed().as_secs_f32() / tk::T_SLOW;
    if t >= 1.0 {
        return;
    }
    let fade = (t * 5.0).min(1.0) * (1.0 - t);
    ui.layer(fade, 80.0 * t, -12.0 * t);
    ui.text(
        Text::new(
            view.label(),
            rect(ui.w * 0.22, ui.h * 0.24, 700.0, 100.0),
            80.0,
        )
        .color(rgba(0xffffff, 0.55)),
    );
}

/// O toast ocupa o lugar da frase, dentro da faixa: nada fica tapado.
fn toast_rect(w: f32, h: f32, text: f32) -> Rect {
    let width = (text + 32.0).min(sentence_end(w) - LEFT);
    rect(
        sentence_end(w) - width,
        h - FOOT + (FOOT - tk::BUTTON_H) / 2.0,
        width,
        tk::BUTTON_H,
    )
}

pub fn toast(app: &App, ui: &mut Ui) {
    let Some((text, at)) = &app.toast else { return };
    let age = at.elapsed().as_secs_f32();
    let fade = ((2.6 - age) / tk::T_MID).clamp(0.0, 1.0);
    ui.layer(fade, 0.0, 0.0);
    let text_w = ui.measure(text, tk::TEXT_M, Face::Extra, 0.02);
    let r = toast_rect(ui.w, ui.h, text_w);
    let t = ui.theme;
    ui.quad(
        r,
        tk::shadow_piece(
            Style::solid(t.card)
                .radius(tk::R_PIECE)
                .border(tk::B_PIECE, t.frame),
        ),
    );
    ui.text(
        Text::new(text.clone(), r.pad(12.0, 0.0, 12.0, 0.0), tk::TEXT_M)
            .center()
            .fit(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Os tamanhos da janela em unidades: do minimo a um ecra largo.
    const SIZES: [(f32, f32); 5] = [
        (600.0, 340.0),
        (853.3, 480.0),
        (683.0, 431.0),
        (1066.7, 600.0),
        (1500.0, 620.0),
    ];

    #[test]
    fn the_sentence_always_ends_at_the_same_gap_before_the_sound_buttons() {
        for (w, h) in SIZES {
            let sfx = sound_button(w, h, Channel::Sfx);
            let music = sound_button(w, h, Channel::Music);
            assert!(sfx.right() < music.x && music.right() <= w && music.bottom() <= h);
            for text in [1.0, 40.0, 180.0, w / 2.0] {
                let r = sentence_rect(w, h - FOOT, text);
                assert!(
                    (r.right() - (sfx.x - SENTENCE_GAP)).abs() < 1e-3,
                    "{w} {text}"
                );
            }
        }
    }

    #[test]
    fn the_volume_slider_fits_and_touches_its_button() {
        for (w, h) in SIZES {
            for channel in Channel::ALL {
                let button = sound_button(w, h, channel);
                let (panel, zone, track) = volume_panel(w, h, channel);
                assert!(panel.x >= 0.0 && panel.right() <= w && panel.y >= 0.0);
                assert!(panel.bottom() < button.y);
                // O rato vai do botao ao deslizante sem passar por fora.
                assert_eq!(zone.bottom(), button.y);
                assert!(zone.x <= button.x && zone.right() >= button.right());
                assert!(track.y > panel.y && track.bottom() < panel.bottom());
            }
        }
    }

    #[test]
    fn glyphs_follow_style_swap_and_keyboard() {
        let ball = |style, button| vec![Glyph::Pad(pad::label(style, button))];
        for style in [PadKind::Xbox, PadKind::PlayStation] {
            let south = |cmd| glyphs(cmd, false, style, ConfirmWith::South);
            let east = |cmd| glyphs(cmd, false, style, ConfirmWith::East);
            assert_eq!(south(Cmd::Confirm), ball(style, Btn::South));
            assert_eq!(south(Cmd::Back), ball(style, Btn::East));
            assert_eq!(east(Cmd::Confirm), ball(style, Btn::East));
            assert_eq!(east(Cmd::Back), ball(style, Btn::South));
            assert_eq!(south(Cmd::Details), ball(style, Btn::West));
            assert_eq!(south(Cmd::Search), ball(style, Btn::North));
            assert_eq!(south(Cmd::Section).len(), 2);
        }
        let keys = glyphs(Cmd::Back, true, PadKind::Xbox, ConfirmWith::East);
        assert_eq!(keys, [Glyph::Key("Esc")]);
    }
}
