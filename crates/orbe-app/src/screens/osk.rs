//! O teclado no ecra: uma janela com o campo por cima das teclas.

use super::Meta;
use super::dialogs::{input_box, veil};
use crate::action::{Action, Field};
use crate::app::{App, Dialog};
use crate::geom::rect;
use crate::i18n::strings as msg;
use crate::layout;
use crate::nav::Kind;
use crate::osk::{self, Key, rows};
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::widgets::{gel, inner, title, window};
use crate::ui::{Style, Text, Ui, rgba, white};

const KW: f32 = 30.0;
const KH: f32 = 25.0;
const GAP: f32 = 4.0;

pub fn draw(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let Some(state) = &app.osk else { return };
    let color = ui.theme.veil;
    veil(ui, color, 1.0);
    let grid = 10.0 * KW + 9.0 * GAP;
    let lines = rows(state.accents);
    // Titulo, campo, cinco filas de teclas e as margens.
    let head_h = tk::TITLE_H + tk::TITLE_GAP;
    let field_h = tk::FIELD_H + tk::TITLE_GAP;
    let height = tk::MARGIN_TOP + head_h + field_h + 5.0 * (KH + GAP) - GAP + tk::MARGIN;
    let win = layout::centered(ui.w, ui.h, grid + 2.0 * tk::MARGIN, height);
    window(ui, win);
    let c = inner(win);
    let (head, count) = match app.dialog {
        Some(Dialog::Search { .. }) => (msg::search(), Some(app.shown_games().len().to_string())),
        Some(Dialog::Rename(_)) => (msg::rename(), None),
        Some(Dialog::GameForm { .. }) => (
            match state.field {
                Some(Field::Path) => msg::file_label(),
                Some(Field::Args) => msg::args_label(),
                _ => msg::name(),
            },
            None,
        ),
        Some(_) => (msg::name(), None),
        None => (msg::your_name(), None),
    };
    title(ui, c, head, count);
    let placeholder = if app.setup.is_some() {
        msg::player()
    } else {
        ""
    };
    input_box(
        app,
        ui,
        rect(c.x, c.y + head_h, c.w, tk::FIELD_H),
        placeholder,
    );

    let t = ui.theme;
    let top = c.y + head_h + field_h;
    // A pagina dos acentos tem menos filas: a das teclas largas fica no mesmo sitio.
    let wide = lines.len() - 1;
    for (i, line) in lines.into_iter().enumerate() {
        let last = i == wide;
        let row = if last { 4 } else { i };
        let widths: Vec<f32> = line
            .iter()
            .map(|k| match k {
                Key::Space => grid - 4.0 * 56.0 - 4.0 * GAP,
                _ if last => 56.0,
                _ => KW,
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + (line.len() - 1) as f32 * GAP;
        let mut x = c.x + (c.w - total) / 2.0;
        for (key, w) in line.into_iter().zip(widths) {
            let r = rect(x, top + row as f32 * (KH + GAP), w, KH);
            x += w + GAP;
            let (id, label, desc) = match key {
                Key::Char(ch) => {
                    let shown = if state.shift { osk::upper(ch) } else { ch };
                    (format!("osk:{ch}"), shown.to_string(), msg::type_key_desc())
                }
                Key::Shift => ("osk:shift".into(), "⇧".into(), msg::shift_desc()),
                Key::Page => (
                    "osk:page".into(),
                    if state.accents { "abc" } else { "áã" }.into(),
                    msg::accents_desc(),
                ),
                Key::Space => ("osk:space".into(), msg::space().into(), msg::space_desc()),
                Key::Erase => ("osk:erase".into(), msg::erase().into(), msg::erase_desc()),
                Key::Ok => ("osk:ok".into(), msg::ok().into(), msg::confirm_desc()),
            };
            let on = key == Key::Shift && state.shift;
            let focused = ui.focused(&id);
            let style = if on {
                Style::vertical(&[(0.0, t.tab_sel[0]), (1.0, t.tab_sel[2])])
            } else {
                gel(&t)
            };
            ui.quad(r, style.radius(8.0).border(tk::B_CONTROL, t.button_rim));
            if focused {
                ui.quad(r, Style::solid(rgba(0xffffff, 0.22)).radius(8.0));
            }
            let size = if label.chars().count() > 1 {
                tk::TEXT_S
            } else {
                tk::TEXT_M
            };
            let text = Text::new(label, r, size).center();
            ui.text(if on {
                text.color(t.tab_sel_text)
            } else {
                text.color(white()).drop(1.0, rgba(0x0c1838, 0.9))
            });
            let shape = Shape::round(r, 8.0).halo().reach(2.0);
            ui.hit(id, shape, Action::Key(key), desc, Kind::Other);
        }
    }
    meta.default_key = Some(if state.accents { "osk:á" } else { "osk:q" }.into());
}
