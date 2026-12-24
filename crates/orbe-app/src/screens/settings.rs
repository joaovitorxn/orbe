//! Ajustes: abas na borda e uma folha de grupos. Cada linha tem o nome, o controle
//! (interruptor, bolas, deslizante ou botao) e o valor, sempre nas mesmas colunas.

use super::Meta;
use super::library::sort_label;
use super::panels::{SideTab, side_tabs};
use crate::action::{Action, Section};
use crate::app::App;
use crate::geom::{Rect, rect};
use crate::i18n::{self, strings as msg};
use crate::layout;
use crate::nav::Kind;
use crate::pad::{self, Btn, Label, PadKind};
use crate::settings::{Avatar, Row, Setting, Tint, rows};
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::widgets::{
    TOGGLE_W, button_width, dpad, gel, glyph, inner, keycap, scrollbar, select_ring, selection,
    slider, swatch, title, toggle, window,
};
use crate::ui::{Face, Style, Text, Ui, rgba, white};
use crate::volume::Channel;

const LINE: f32 = tk::ROW;
/// Um grupo: folga, pilula e folga.
const HEAD: f32 = 28.0;
/// O primeiro grupo nao precisa da folga de cima: a da barra de titulo chega.
const HEAD_FIRST: f32 = HEAD - 5.0;
/// Altura do esbatido no fundo da folha.
const FADE: f32 = 12.0;
const BUTTON: f32 = 34.0;
const SWATCHES: f32 = 42.0;
const COLUMNS: f32 = 24.0;
const KEY_LINE: f32 = tk::ROW_DENSE;
const KEYS: usize = 10;
/// Coluna dos controles (a partir do inicio da linha), a mesma nas cinco seccoes.
const CONTROL: f32 = 232.0;
/// Do nome ao controle, pelo menos.
const NAME_GAP: f32 = 10.0;
/// Do controle ao valor.
const VALUE: f32 = TOGGLE_W + 10.0;
const TRACK: f32 = 176.0;

const THUMB: f32 = 40.0;
const THUMB_GAP: f32 = 7.0;

/// Colunas da grelha de avatares numa linha de largura `w`.
fn avatar_columns(w: f32) -> usize {
    let n = Avatar::ALL.len();
    let fit = ((w - 20.0 + THUMB_GAP) / (THUMB + THUMB_GAP)).max(1.0) as usize;
    // Ou uma fila, ou filas equilibradas.
    if fit >= n { n } else { fit.min(n.div_ceil(2)) }
}

fn height(row: Row, width: f32) -> f32 {
    match row {
        Row::Avatar => {
            let rows = Avatar::ALL.len().div_ceil(avatar_columns(width));
            LINE + rows as f32 * (THUMB + THUMB_GAP) + 6.0
        }
        Row::Head(_) => HEAD,
        Row::Set(Setting::Tint) => LINE + SWATCHES,
        Row::Reset => BUTTON,
        Row::Table => COLUMNS + KEYS as f32 * KEY_LINE + 4.0,
        _ => LINE,
    }
}

fn section_desc(s: Section) -> &'static str {
    match s {
        Section::Geral => msg::general_desc(),
        Section::Biblioteca => msg::library_options_desc(),
        Section::Som => msg::sound_options_desc(),
        Section::Visual => msg::visual_options_desc(),
        Section::Controles => msg::controls_desc(),
    }
}

/// Os nomes dos botoes a mostrar.
fn style(app: &App) -> PadKind {
    pad::style(
        app.settings.buttons,
        app.controller.as_ref().map(|c| c.kind),
    )
}

enum Value {
    Toggle(bool, &'static str),
    Choice(String),
    /// Um botao do controle.
    Button(Label),
    Slider(u8, String),
}

fn value(app: &App, setting: Setting) -> Value {
    let s = &app.settings;
    let toggle =
        |v: bool, on: &'static str, off: &'static str| Value::Toggle(v, if v { on } else { off });
    let on = |v: bool| toggle(v, msg::on_m(), msg::off_m());
    let choice = |t: &str| Value::Choice(t.to_string());
    match setting {
        Setting::AutoStart => on(app.autostart_on),
        Setting::StartAt => choice(s.start.label()),
        Setting::OnLaunch => choice(s.on_launch.label()),
        Setting::OnExit => choice(s.on_exit.label()),
        Setting::CloseToTray => on(s.close_to_tray),
        Setting::ConfirmQuit => on(s.confirm_quit),
        Setting::Clock => choice(s.clock.label()),
        Setting::CheckUpdates => on(s.check_updates),
        Setting::Language => choice(match s.language {
            i18n::Choice::Auto => msg::automatic(),
            i18n::Choice::Fixed(l) => l.own_name(),
        }),
        Setting::Layout => choice(if s.grid {
            msg::covers_view()
        } else {
            msg::list_view()
        }),
        Setting::Order => choice(sort_label(s.sort)),
        Setting::Join => on(s.join),
        Setting::Preferred => choice(
            s.preferred
                .filter(|&l| s.shows(l))
                .map_or(msg::last_used(), i18n::name),
        ),
        Setting::Hidden => toggle(s.show_hidden, msg::show(), msg::hide_value()),
        Setting::ScanOnStart => on(s.scan_on_start),
        Setting::Music => toggle(Channel::Music.audible(s), msg::on_f(), msg::off_f()),
        Setting::Sfx => toggle(Channel::Sfx.audible(s), msg::on_p(), msg::off_p()),
        Setting::Background => on(s.background_sound),
        Setting::Fullscreen => toggle(app.fullscreen_now, msg::on_f(), msg::off_f()),
        Setting::FullscreenStart => on(s.fullscreen_start),
        Setting::Animation => choice(s.animation.label()),
        Setting::Mode => choice(s.mode.label()),
        Setting::Tint => choice(s.tint.label()),
        Setting::Rotate => on(s.rotate),
        Setting::Buttons => choice(s.buttons.label()),
        Setting::ConfirmWith => {
            Value::Button(pad::label(style(app), pad::confirm_back(s.confirm).0))
        }
        Setting::Repeat => choice(s.repeat.label()),
        Setting::Bar => choice(s.bar.label()),
        Setting::Scale => {
            let v = app.level(setting);
            Value::Slider(v, format!("{v}%"))
        }
        Setting::Sensitivity => {
            let v = app.level(setting);
            Value::Slider(v, format!("{v}%"))
        }
        Setting::MusicVolume | Setting::SfxVolume => {
            let v = app.level(setting);
            Value::Slider(v, v.to_string())
        }
    }
}

/// Posicoes das colunas numa linha de largura `w`.
#[derive(Clone, Copy)]
struct Cols {
    control: f32,
    value: f32,
}

/// `names` e a largura pedida pelos nomes das linhas (depende do idioma). Numa
/// folha estreita a coluna encolhe ate ao nome mais largo; so depois encolhe o nome.
fn cols(w: f32, names: f32) -> Cols {
    let usual = CONTROL.min(w - VALUE - 130.0);
    let control = names.max(usual).min(w - VALUE - 96.0).max(150.0);
    Cols {
        control,
        value: control + VALUE,
    }
}

/// O que o nome mais largo de uma linha precisa, com a folga.
fn names_width(ui: &Ui) -> f32 {
    let rows = Section::ALL.into_iter().flat_map(rows);
    let names = rows.filter_map(|row| match row {
        Row::Set(s) => Some(s.text().0),
        Row::Setup => Some(msg::first_setup()),
        Row::Name => Some(msg::name()),
        Row::Avatar => Some(msg::avatar()),
        Row::Version => Some(msg::version()),
        Row::Controller => Some(msg::controller_label()),
        _ => None,
    });
    let widest = names
        .map(|n| ui.measure(n, tk::TEXT_M, Face::Extra, 0.02))
        .fold(0.0, f32::max);
    // O recuo do nome, a folga ate ao controle e um resto para os arredondamentos.
    widest + 10.0 + NAME_GAP + 1.0
}

fn label_text(ui: &mut Ui, r: Rect, c: Cols, label: &str) {
    ui.text(
        Text::new(
            label.to_string(),
            rect(r.x + 10.0, r.y, c.control - 10.0 - NAME_GAP, LINE),
            tk::TEXT_M,
        )
        .fit(),
    );
}

/// Uma linha focavel com o nome a esquerda.
fn line(ui: &mut Ui, key: &str, r: Rect, label: &str, action: Action, desc: &str) {
    if ui.focused(key) {
        let t = ui.theme;
        ui.quad(rect(r.x, r.y, r.w, LINE), selection(&t).radius(LINE / 2.0));
    }
    label_text(ui, r, cols(r.w, ui.column), label);
    let shape = Shape::round(rect(r.x, r.y, r.w, LINE), LINE / 2.0).inside();
    ui.hit(key, shape, action, desc, Kind::Other);
    // A zona de clique leva tambem o que esta por baixo da linha (os temas).
    if let Some(h) = ui.last_hit() {
        h.r.h = r.h;
    }
}

fn value_text(ui: &mut Ui, r: Rect, text: String) {
    let c = cols(r.w, ui.column);
    ui.text(
        Text::new(
            text,
            rect(r.x + c.value, r.y, r.w - c.value - 4.0, LINE),
            tk::TEXT_M,
        )
        .fit(),
    );
}

/// As bolas num so botao: em cima sobe, em baixo desce.
fn updown(ui: &mut Ui, r: Rect) {
    let t = ui.theme;
    let c = cols(r.w, ui.column);
    let side = tk::BALL_S;
    let b = rect(
        r.x + c.control + (TOGGLE_W - side) / 2.0,
        r.y + (LINE - side) / 2.0,
        side,
        side,
    );
    ui.quad(
        b,
        gel(&t)
            .radius(side / 2.0)
            .border(tk::B_CONTROL, t.button_rim),
    );
    ui.svg("updown", b.inset(2.5), white());
    if let Some(h) = ui.last_hit() {
        h.spin = Some(b);
    }
}

fn setting_row(app: &App, ui: &mut Ui, r: Rect, setting: Setting) {
    let (label, desc) = setting.text();
    let key = format!("set:{setting:?}");
    let action = if setting.range().is_some() {
        Action::Slide(setting)
    } else {
        Action::Cycle(setting)
    };
    line(ui, &key, r, label, action, desc);
    let c = cols(r.w, ui.column);
    let cy = r.y + LINE / 2.0;
    match value(app, setting) {
        Value::Toggle(on, word) => {
            toggle(ui, r.x + c.control, cy, on);
            value_text(ui, r, word.to_string());
        }
        Value::Choice(text) => {
            updown(ui, r);
            value_text(ui, r, text);
        }
        Value::Button(l) => {
            updown(ui, r);
            glyph(ui, l, r.x + c.value, cy);
        }
        Value::Slider(v, text) => {
            let Some(range) = setting.range() else { return };
            let width = TRACK.min(r.w - c.control - 56.0);
            let track = rect(r.x + c.control, cy - 5.0, width, 10.0);
            slider(ui, track, range, v);
            let at = rect(track.right() + 6.0, r.y, 44.0, LINE);
            ui.text(Text::new(text, at, tk::TEXT_M).right());
            if let Some(h) = ui.last_hit() {
                h.track = Some(track);
            }
        }
    }
    if setting == Setting::Tint {
        themes(app, ui, r);
    }
}

/// A fila de miniaturas por baixo da linha "Tema".
fn themes(app: &App, ui: &mut Ui, r: Rect) {
    const GAP: f32 = 7.0;
    let n = Tint::ALL.len() as f32;
    let w = ((r.w - 20.0 - (n - 1.0) * GAP) / n).min(46.0);
    let mut picks = Vec::new();
    for (i, &tint) in Tint::ALL.iter().enumerate() {
        let s = rect(r.x + 10.0 + i as f32 * (w + GAP), r.y + LINE + 4.0, w, 32.0);
        swatch(ui, s, tint, app.settings.tint == tint);
        picks.push((s, Action::Pick(tint)));
    }
    if let Some(h) = ui.last_hit() {
        h.picks = picks;
    }
}

/// O nome do avatar e as miniaturas, cada uma um alvo.
fn avatars(app: &App, ui: &mut Ui, r: Rect, lead: f32) {
    let c = cols(r.w, ui.column);
    label_text(ui, r, c, msg::avatar());
    ui.text(Text::new(
        app.settings.avatar.label(),
        rect(r.x + c.control, r.y, r.w - c.control, LINE),
        tk::TEXT_M,
    ));
    let t = ui.theme;
    let n = avatar_columns(r.w);
    for (i, &a) in Avatar::ALL.iter().enumerate() {
        let s = rect(
            r.x + 10.0 + (i % n) as f32 * (THUMB + THUMB_GAP),
            r.y + LINE + 2.0 + (i / n) as f32 * (THUMB + THUMB_GAP),
            THUMB,
            THUMB,
        );
        let key = format!("av:{}", a.id());
        ui.quad(s, Style::solid(white()).radius(8.0));
        ui.avatar(a, s.inset(2.0), 6.0);
        let chosen = app.settings.avatar == a;
        if chosen {
            select_ring(ui, s, 8.0);
        } else {
            ui.quad(
                s,
                Style::default()
                    .radius(8.0)
                    .border(tk::B_CONTROL, t.button_rim),
            );
        }
        // A moldura da escolha faz parte do que se ve.
        let shape = if chosen {
            Shape::round(s.inset(-3.0), 11.0)
        } else {
            Shape::round(s, 8.0)
        };
        ui.hit(
            key,
            shape.halo().reach(2.0),
            Action::PickAvatar(a),
            msg::use_avatar(a.label()),
            Kind::Other,
        );
        if let Some(h) = ui.last_hit() {
            h.selected = chosen;
            // A primeira fila traz consigo o nome.
            h.lead = if i < n { lead + LINE + 2.0 } else { 0.0 };
        }
    }
}

/// Acao, teclas e botoes do controle (`None`: nao ha; vazio: a cruzeta).
type KeyLine = (&'static str, &'static [&'static str], Option<Vec<Label>>);

/// Teclas e botoes, lado a lado. As linhas tem foco para a folha poder rolar.
fn table(app: &App, ui: &mut Ui, x: f32, y: f32, w: f32) {
    let style = style(app);
    let t = ui.theme;
    let (confirm, back) = pad::confirm_back(app.settings.confirm);
    let b = |btn: Btn| vec![pad::label(style, btn)];
    let lines: [KeyLine; KEYS] = [
        (msg::move_action(), &["↑", "↓", "←", "→"], Some(Vec::new())),
        (msg::confirm(), &["Enter"], Some(b(confirm))),
        (msg::back(), &["Esc"], Some(b(back))),
        (
            msg::change_section(),
            &["Q", "E"],
            Some(vec![pad::label(style, Btn::L), pad::label(style, Btn::R)]),
        ),
        (
            msg::change_tab(),
            &["PgUp", "PgDn"],
            Some(vec![pad::label(style, Btn::Lt), pad::label(style, Btn::Rt)]),
        ),
        (msg::search(), &["/"], Some(b(Btn::North))),
        (msg::details(), &["X"], Some(b(Btn::West))),
        (msg::fullscreen(), &["F11"], None),
        (msg::sound(), &["M"], None),
        (msg::scale_action(), &["Ctrl", "+", "−"], None),
    ];
    let second = x + cols(w, ui.column).control;
    let third = second + ((w - (second - x)) * 0.62).min(136.0);
    for (name, at) in [
        (msg::action_column(), x + 10.0),
        (msg::keyboard_column(), second),
        (msg::controller_label(), third),
    ] {
        ui.text(
            Text::new(name, rect(at, y, 90.0, COLUMNS - 3.0), tk::TEXT_S)
                .color(t.text2)
                .fit(),
        );
    }
    ui.fill(rect(x + 8.0, y + COLUMNS - 3.0, w - 16.0, 1.5), t.rule);
    let mut ry = y + COLUMNS;
    for (i, (action, keys, buttons)) in lines.into_iter().enumerate() {
        let r = rect(x, ry, w, KEY_LINE);
        let id = format!("kb:{i}");
        if ui.focused(&id) {
            ui.quad(r, selection(&t).radius(KEY_LINE / 2.0));
        }
        ui.text(
            Text::new(
                action,
                rect(x + 10.0, ry, second - x - 10.0 - NAME_GAP, r.h),
                tk::TEXT_S,
            )
            .fit(),
        );
        let mut kx = second;
        for key in keys {
            kx += keycap(ui, key, kx, r.cy() - 0.5) + 4.0;
        }
        let mut bx = third;
        match buttons {
            None => ui.text(Text::new("—", rect(bx, ry, 30.0, r.h), tk::TEXT_S).color(t.text2)),
            Some(list) if list.is_empty() => dpad(ui, bx, r.cy()),
            Some(list) => {
                for label in list {
                    bx += glyph(ui, label, bx, r.cy()) + 5.0;
                }
            }
        }
        let shape = Shape::round(r, KEY_LINE / 2.0).inside();
        ui.hit(id, shape, Action::None, "", Kind::Other);
        if i == 0
            && let Some(h) = ui.last_hit()
        {
            h.lead = COLUMNS + HEAD;
        }
        ry += KEY_LINE;
    }
}

/// Botao desenhado dentro de uma linha (a linha inteira e o alvo).
fn row_button(ui: &mut Ui, r: Rect, label: &str) -> Rect {
    let t = ui.theme;
    let c = cols(r.w, ui.column);
    let w = button_width(ui, label).min(r.w - c.control - 4.0);
    let h = tk::BUTTON_ROW_H;
    let b = rect(r.x + c.control, r.y + (LINE - h) / 2.0, w, h);
    ui.quad(
        b,
        gel(&t).radius(h / 2.0).border(tk::B_CONTROL, t.button_rim),
    );
    ui.text(
        Text::new(label.to_string(), b.pad(8.0, 0.0, 8.0, 0.0), tk::TEXT_S)
            .center()
            .color(t.button_text)
            .drop(1.0, rgba(0x0c1838, 0.9))
            .fit(),
    );
    b
}

/// A versao e, ao lado, o botao que procura uma nova.
fn version_row(app: &App, ui: &mut Ui, r: Rect) {
    let label = if app.update.checking {
        msg::checking_update()
    } else {
        msg::check_update()
    };
    line(
        ui,
        "set:versao",
        r,
        msg::version(),
        Action::CheckUpdate,
        msg::check_update_desc(),
    );
    if let Some(h) = ui.last_hit() {
        h.label = Some(label);
    }
    let c = cols(r.w, ui.column);
    let version = env!("CARGO_PKG_VERSION");
    let wide = ui.measure(version, tk::TEXT_M, Face::Extra, 0.02) + 2.0;
    ui.text(Text::new(
        version,
        rect(r.x + c.control, r.y, wide, LINE),
        tk::TEXT_M,
    ));
    let t = ui.theme;
    let x = r.x + c.control + wide + tk::GAP;
    let w = button_width(ui, label).min(r.right() - x - 2.0);
    let h = tk::BUTTON_ROW_H;
    let b = rect(x, r.y + (LINE - h) / 2.0, w, h);
    ui.quad(
        b,
        gel(&t).radius(h / 2.0).border(tk::B_CONTROL, t.button_rim),
    );
    ui.text(
        Text::new(label, b.pad(8.0, 0.0, 8.0, 0.0), tk::TEXT_S)
            .center()
            .color(t.button_text)
            .drop(1.0, rgba(0x0c1838, 0.9))
            .fit(),
    );
}

/// A altura da linha `i` da folha.
fn tall(list: &[Row], i: usize, width: f32) -> f32 {
    match list[i] {
        Row::Head(_) if i == 0 => HEAD_FIRST,
        row => height(row, width),
    }
}

/// Onde a folha pode parar: os principios e os fins das linhas inteiras, a contar
/// do topo do conteudo. Um titulo de grupo fica sempre com a sua primeira linha.
fn breaks(list: &[Row], width: f32, full: f32) -> (Vec<f32>, Vec<f32>) {
    let (mut starts, mut ends) = (Vec::new(), Vec::new());
    let mut y = 0.0;
    let mut headed = false;
    for (i, &row) in list.iter().enumerate() {
        let h = tall(list, i, width);
        if !headed {
            starts.push(y);
        }
        headed = matches!(row, Row::Head(_));
        // As linhas por dentro de um bloco alto.
        let (first, step, n) = match row {
            Row::Avatar => (
                LINE,
                THUMB + THUMB_GAP,
                Avatar::ALL.len().div_ceil(avatar_columns(width)),
            ),
            Row::Table => (COLUMNS, KEY_LINE, KEYS),
            _ => (0.0, 0.0, 0),
        };
        // Um bloco que cabe inteiro na vista e um so: nunca fica no topo sem o seu
        // nome. No fundo pode acabar entre as suas filas.
        for i in 1..n {
            if h > full {
                starts.push(y + first + i as f32 * step);
            }
            ends.push(y + first + i as f32 * step);
        }
        if !headed {
            ends.push(y + h);
        }
        y += h;
    }
    (starts, ends)
}

/// O que a folha mostra parada.
struct Page {
    stops: Vec<f32>,
    scroll: f32,
    /// Altura das linhas inteiras.
    shown: f32,
    /// Sobrava mais de uma linha em branco: a vista enche-se e o fundo esbate-se.
    faded: bool,
}

/// A rolagem parada (`at`) numa vista de `full` de altura.
fn page(list: &[Row], width: f32, full: f32, at: f32) -> Page {
    let (starts, ends) = breaks(list, width, full);
    let total = ends.last().copied().unwrap_or(0.0);
    let mut stops = Vec::new();
    for s in starts {
        stops.push(s);
        if total - s <= full + 0.01 {
            break;
        }
    }
    let scroll = layout::nearest(&stops, at);
    let shown = ends
        .iter()
        .map(|e| e - scroll)
        .filter(|h| *h > 0.0 && *h <= full + 0.01)
        .fold(0.0, f32::max);
    let more = total - scroll > full + 0.01;
    Page {
        stops,
        scroll,
        shown,
        faded: more && full - shown > LINE + 0.01,
    }
}

pub fn draw(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let tabs = Section::ALL
        .into_iter()
        .map(|s| {
            SideTab::new(
                format!("tab:{}", s.id()),
                s.label(),
                Action::Section(s),
                section_desc(s),
                app.section == s,
            )
        })
        .collect();
    side_tabs(app, ui, meta, tabs);
    meta.default_key = Some(format!("tab:{}", app.section.id()));

    let win = layout::content(ui.w, ui.h);
    meta.win = win;
    window(ui, win);
    let c = inner(win);
    let head_h = title(ui, c, app.section.label(), None);
    ui.column = names_width(ui);
    let t = ui.theme;
    let top = c.y + head_h;
    let full = rect(c.x, top, c.w - tk::SCROLL_W - 2.0, c.bottom() - top);
    let list = rows(app.section);
    let width = full.w;
    let Page {
        stops,
        scroll,
        shown,
        faded,
    } = page(list, width, full.h, app.scroll);
    meta.scroll_max = stops.last().copied().unwrap_or(0.0);
    meta.stops = stops;
    meta.scroll = Some(scroll);
    meta.faded = faded;
    let x = full.x;
    let mut y = full.y - scroll;

    if faded {
        ui.clip(full);
        // O que fica debaixo do esbatido nao conta como visto.
        ui.scroll_in(Some((3, rect(full.x, full.y, full.w, full.h - FADE))));
    } else {
        ui.begin_scroll(3, rect(full.x, full.y, full.w, shown));
    }
    // Altura do titulo do grupo que antecede a proxima linha com foco.
    let mut lead = 0.0;
    for (i, &row) in list.iter().enumerate() {
        let r = rect(x, y, width, tall(list, i, width));
        let hits = ui.frame.hits.len();
        match row {
            Row::Head(name) => {
                let pill = rect(x, y + if i == 0 { 0.0 } else { 5.0 }, width, tk::HEAD_H);
                ui.quad(pill, Style::solid(t.header).radius(tk::HEAD_H / 2.0));
                ui.text(
                    Text::new(name.label(), pill.pad(10.0, 0.0, 10.0, 0.0), tk::TEXT_S)
                        .color(t.header_text)
                        .face(Face::Extra),
                );
                lead = r.h;
            }
            Row::Set(setting) => setting_row(app, ui, r, setting),
            Row::Avatar => {
                avatars(app, ui, r, lead);
                lead = 0.0;
            }
            Row::Name => {
                line(
                    ui,
                    "set:nome",
                    r,
                    msg::name(),
                    Action::EditName,
                    msg::change_name_desc(),
                );
                row_button(ui, r, app.settings.shown_name());
            }
            Row::Setup => {
                line(
                    ui,
                    "set:Setup",
                    r,
                    msg::first_setup(),
                    Action::Setup,
                    msg::first_setup_desc(),
                );
                row_button(ui, r, msg::open());
                if let Some(h) = ui.last_hit() {
                    h.label = Some(msg::open());
                }
            }
            Row::Version => version_row(app, ui, r),
            Row::Reset => {
                ui.hit(
                    "set:padrao",
                    Shape::round(r, LINE / 2.0),
                    Action::ResetSettings,
                    msg::reset_desc(),
                    Kind::Other,
                );
                let at = rect(r.x, r.y + (BUTTON - LINE) / 2.0, r.w, LINE);
                // Sem realce de linha: o que se ve com foco e o botao.
                let b = row_button(ui, at, msg::restore_defaults());
                ui.reshape(Shape::pill(b).halo());
                if let Some(h) = ui.last_hit() {
                    h.label = Some(msg::restore_defaults());
                }
            }
            Row::Controller => {
                line(
                    ui,
                    "set:controle",
                    r,
                    msg::controller_label(),
                    Action::None,
                    msg::controller_desc(),
                );
                let name = app.controller.as_ref().map_or_else(
                    || msg::no_controller().to_string(),
                    |c| i18n::controller(&c.name),
                );
                value_text(ui, r, name);
            }
            Row::Table => table(app, ui, r.x, r.y, r.w),
        }
        if lead > 0.0 && ui.frame.hits.len() > hits && !matches!(row, Row::Table | Row::Avatar) {
            if let Some(h) = ui.last_hit() {
                h.lead = lead;
            }
            lead = 0.0;
        }
        y += r.h;
    }
    ui.end_scroll();
    if faded {
        let under = gpui::Rgba { a: 0.0, ..t.window };
        ui.quad(
            rect(full.x, full.bottom() - FADE, full.w, FADE),
            Style::vertical(&[(0.0, under), (1.0, t.window)]),
        );
    }
    let content = meta.scroll_max + full.h;
    scrollbar(ui, rect(c.x, full.y, c.w, full.h), scroll, content);
}
