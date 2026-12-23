//! Launchers e Ajustes.

use super::Meta;
use super::library::message;
use crate::action::Action;
use crate::app::{App, launcher_key};
use crate::geom::{Rect, rect};
use crate::i18n::{self, strings as msg};
use crate::layout;
use crate::library;
use crate::nav::Kind;
use crate::tokens as tk;
use crate::ui::Face;
use crate::ui::Shape;
use crate::ui::scripts::wrap;
use crate::ui::widgets::{
    TOGGLE_W, Tab, button, button_width, inner, scrollbar, selection, tab, title, toggle, window,
};
use crate::ui::{Op, Style, Text, Ui, white};
use orbe_core::{LauncherId, Phrase};

pub struct SideTab {
    key: String,
    label: String,
    action: Action,
    desc: String,
    selected: bool,
}

impl SideTab {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        action: Action,
        desc: impl Into<String>,
        selected: bool,
    ) -> Self {
        SideTab {
            key: key.into(),
            label: label.into(),
            action,
            desc: desc.into(),
            selected,
        }
    }
}

/// A lista de rolagem das abas (as outras usam `App::scroll`).
pub const TABS_SCROLL: u8 = 6;
pub const TAB_STEP: f32 = tk::TAB_STEP;

/// Abas coladas a borda esquerda, com "Voltar" no fim. Quando nao cabem todas,
/// rolam, e o "Voltar" fica.
pub fn side_tabs(app: &App, ui: &mut Ui, meta: &mut Meta, tabs: Vec<SideTab>) {
    let width = layout::side_width(ui.w);
    let top = layout::tabs_top(ui.w, ui.h);
    let n = tabs.len();
    let room = ui.h - layout::FOOT - top - tk::GAP - tk::TAB_H;
    let rows = ((room / TAB_STEP) as usize).max(1);
    let shown = n.min(rows);
    let view = rect(
        0.0,
        top,
        width + 6.0,
        shown as f32 * TAB_STEP - (TAB_STEP - tk::TAB_H),
    );
    let mut first = 0;
    if n > rows {
        let keep = match app.tab_scroll {
            Some(_) => None,
            None => tabs.iter().position(|t| t.selected),
        };
        let from = app
            .tab_scroll
            .map_or(0, |v| (v / TAB_STEP).round() as usize);
        first = library::first_visible(n, rows, keep, from);
        let most = (n - rows) as f32 * TAB_STEP;
        meta.tabs = Some((view, most, first as f32 * TAB_STEP));
        // Setas grandes: ha mais abas para cima ou para baixo.
        for (at, angle, more) in [
            (top - 11.0, std::f32::consts::PI, first > 0),
            (view.bottom() + 1.0, 0.0, first + rows < n),
        ] {
            if more {
                ui.op(Op::Svg {
                    name: "down",
                    r: rect(width / 2.0 - 8.0, at, 16.0, 10.0),
                    color: white(),
                    angle,
                });
            }
        }
        ui.begin_scroll(TABS_SCROLL, view);
    }
    let back = SideTab::new(
        "tab:voltar",
        msg::back(),
        Action::Back,
        msg::back_desc(),
        false,
    );
    let all = tabs.into_iter().enumerate().chain([(n, back)]);
    for (i, t) in all {
        let back = i == n;
        if back && n > rows {
            ui.end_scroll();
        }
        let r = if back {
            // Com seta por baixo, o "Voltar" desce um pouco mais.
            let gap = if n > rows { 12.0 } else { tk::GAP };
            let y = top + shown as f32 * TAB_STEP + gap;
            rect(width - tk::BACK_W, y, tk::BACK_W, tk::TAB_H)
        } else {
            let y = top + (i as f32 - first as f32) * TAB_STEP;
            rect(0.0, y, width, tk::TAB_H)
        };
        let selected = t.selected || app.flash.as_ref().is_some_and(|f| f.0 == t.key);
        tab(
            ui,
            r,
            Tab {
                key: &t.key,
                label: &t.label,
                action: t.action,
                desc: &t.desc,
                selected,
                back,
                login: false,
            },
        );
    }
}

fn launcher_stats(app: &App, id: LauncherId) -> (usize, Option<u64>) {
    let games = app.games().iter().filter(|g| g.launcher == id);
    let mut n = 0;
    let mut size = None;
    for g in games {
        n += 1;
        if let Some(b) = g.size_bytes {
            size = Some(size.unwrap_or(0) + b);
        }
    }
    (n, size)
}

fn problem(app: &App, id: LauncherId) -> Option<String> {
    app.launchers
        .iter()
        .find(|l| l.id == id)
        .and_then(|l| i18n::problems(id, &l.problems))
}

pub fn launchers(app: &App, ui: &mut Ui, meta: &mut Meta) {
    side_tabs(
        app,
        ui,
        meta,
        vec![
            SideTab::new(
                "tab:procurar",
                msg::scan_verb(),
                Action::Rescan,
                msg::scan_desc(),
                false,
            ),
            SideTab::new(
                "tab:adicionar",
                msg::add_game(),
                Action::AddGame,
                msg::add_game_desc(),
                false,
            ),
        ],
    );
    let win = layout::content(ui.w, ui.h);
    meta.win = win;
    window(ui, win);
    let c = inner(win);
    if let Some(id) = app.launcher_detail {
        detail(app, ui, meta, id, c);
        return;
    }
    let found = app.installed_launchers();
    let count = (!found.is_empty()).then(|| found.len().to_string());
    let head_h = title(ui, c, msg::launchers(), count);
    let head = rect(c.x, c.y + head_h, c.w, tk::HEAD_H);
    let th = ui.theme;
    ui.quad(head, Style::solid(th.header).radius(tk::HEAD_H / 2.0));
    let top = head.bottom() + 2.0;
    let fit = layout::rows_fit(c.bottom() - top, tk::ROW_BIG);
    let view = rect(c.x, top, c.w - tk::SCROLL_W - 2.0, fit as f32 * tk::ROW_BIG);
    // A coluna "Mostrar" fica a parte, depois da linha.
    const SHOW: f32 = 72.0;
    const SIZE: f32 = 70.0;
    const GAMES: f32 = 50.0;
    let row_w = view.w - SHOW;
    let size_x = view.x + row_w - 10.0 - SIZE;
    let games_x = size_x - 10.0 - GAMES;
    let name_x = view.x + 10.0 + tk::ICON_M + tk::GAP + 2.0;
    let column = |ui: &mut Ui, s: &str, r: Rect| {
        ui.text(
            Text::new(s.to_string(), r, tk::TEXT_S)
                .color(th.header_text)
                .right()
                .fit(),
        )
    };
    ui.text(
        Text::new(msg::name(), rect(name_x, head.y, 120.0, head.h), tk::TEXT_S)
            .color(th.header_text),
    );
    column(ui, msg::games(), rect(games_x, head.y, GAMES, head.h));
    column(ui, msg::space_column(), rect(size_x, head.y, SIZE, head.h));
    let show_x = view.x + row_w;
    ui.text(
        Text::new(msg::show(), rect(show_x, head.y, SHOW, head.h), tk::TEXT_S)
            .color(th.header_text)
            .center()
            .fit(),
    );
    if found.is_empty() {
        if app.scanning {
            message(ui, view, msg::scanning_ellipsis(), None);
            meta.default_key = Some("tab:procurar".into());
        } else {
            let step = (
                "empty:scan",
                msg::scan_verb(),
                Action::Rescan,
                msg::scan_desc(),
            );
            message(ui, view, msg::no_launcher_found_sentence(), Some(step));
            meta.default_key = Some("empty:scan".into());
        }
        return;
    }
    let content = found.len() as f32 * tk::ROW_BIG;
    meta.stops = layout::row_stops(found.len(), fit, tk::ROW_BIG);
    meta.scroll_max = (content - view.h).max(0.0);
    let scroll = layout::nearest(&meta.stops, app.scroll);
    meta.scroll = Some(scroll);
    ui.begin_scroll(4, view);
    for (n_row, id) in found.into_iter().enumerate() {
        let r = rect(
            view.x,
            view.y + n_row as f32 * tk::ROW_BIG - scroll,
            row_w,
            tk::ROW_BIG,
        );
        let visible = !r.intersect(&view).is_empty();
        let key = format!("ln:{}", launcher_key(id));
        let name = i18n::name(id);
        if visible {
            if ui.focused(&key) {
                ui.quad(r, selection(&th).radius(tk::ROW_BIG / 2.0));
            }
            let side = tk::ICON_M;
            ui.launcher(id, rect(r.x + 10.0, r.cy() - side / 2.0, side, side));
            let (n, size) = launcher_stats(app, id);
            let room = games_x - name_x - 8.0;
            ui.text(Text::new(name, rect(name_x, r.y, room, r.h), tk::TEXT_M).fit());
            // A gema do aviso fica junto do nome.
            if problem(app, id).is_some() {
                let used = ui
                    .measure(name, tk::TEXT_M, Face::Extra, 0.02)
                    .min(room - 19.0);
                ui.vector(
                    "gem-warn",
                    rect(name_x + used + 6.0, r.cy() - 6.5, 13.0, 13.0),
                );
            }
            ui.text(Text::new(n.to_string(), rect(games_x, r.y, GAMES, r.h), tk::TEXT_M).right());
            ui.text(
                Text::new(
                    library::size(size),
                    rect(size_x, r.y, SIZE, r.h),
                    tk::TEXT_M,
                )
                .right()
                .fit(),
            );
            if n_row as f32 * tk::ROW_BIG >= scroll - 1.0 {
                meta.default_key.get_or_insert_with(|| key.clone());
            }
        }
        ui.hit(
            key,
            Shape::round(r, tk::ROW_BIG / 2.0).inside(),
            Action::Launcher(Some(id)),
            msg::see(name),
            Kind::Row,
        );
        let shown = app.settings.shows(id);
        let show = format!("lshow:{}", launcher_key(id));
        let cell = rect(show_x + 8.0, r.y + 4.0, SHOW - 16.0, tk::ROW);
        if visible {
            if ui.focused(&show) {
                ui.quad(cell, selection(&th).radius(tk::ROW / 2.0));
            }
            toggle(ui, cell.cx() - TOGGLE_W / 2.0, cell.cy(), shown);
        }
        ui.hit(
            show,
            Shape::round(cell, tk::ROW / 2.0).reach(3.0),
            Action::ShowLauncher(id),
            msg::show_in_orbe(name),
            Kind::Other,
        );
    }
    ui.end_scroll();
    scrollbar(ui, rect(c.x, view.y, c.w, view.h), scroll, content);
}

/// A janela de um launcher, no mesmo sitio da lista.
fn detail(app: &App, ui: &mut Ui, meta: &mut Meta, id: LauncherId, c: Rect) {
    let installed = app.launchers.iter().any(|l| l.id == id && l.installed);
    let problem = problem(app, id);
    let head_h = title(ui, c, i18n::name(id), None);
    let top = c.y + head_h + tk::GAP;
    let labels = [msg::situation(), msg::games(), msg::space_column()];
    let column = labels
        .iter()
        .map(|l| ui.measure(l, tk::TEXT_M, Face::Extra, 0.02) + 12.0)
        .fold(130.0f32, f32::max);
    let side = tk::ICON_L;
    ui.launcher(id, rect(c.x + 14.0, top + 8.0, side, side));
    let label_x = c.x + 14.0 + side + 28.0;
    let value_x = label_x + column + 10.0;
    // Os juntados a mao nao tem cliente nem tamanho: so quantos sao.
    let by_hand = id == LauncherId::Added;
    let (n, size) = launcher_stats(app, id);
    let situation = if installed {
        msg::installed().to_string()
    } else if n > 0 {
        msg::without_client().to_string()
    } else {
        msg::launcher_missing(i18n::launcher(id, Phrase::Missing))
    };
    let rows = if by_hand {
        vec![(labels[1], n.to_string())]
    } else {
        vec![
            (labels[0], situation),
            (labels[1], n.to_string()),
            (labels[2], library::size(size)),
        ]
    };
    // So uma linha: fica a meio do icone.
    let mut ry = top + if by_hand { 18.0 } else { 0.0 };
    for (i, (label, value)) in rows.into_iter().enumerate() {
        ui.text(Text::new(label, rect(label_x, ry, column, tk::ROW), tk::TEXT_M).fit());
        let mut vx = value_x;
        if i == 0 && !by_hand {
            // A gema daqui so diz se esta instalado; o aviso tem a sua, mais abaixo.
            let gem = if installed { "gem-ok" } else { "gem-warn" };
            ui.vector(gem, rect(vx, ry + tk::ROW / 2.0 - 6.5, 13.0, 13.0));
            vx += 20.0;
        }
        let at = rect(vx, ry, c.right() - vx, tk::ROW);
        ui.text(Text::new(value, at, tk::TEXT_M).fit());
        ry += tk::ROW;
    }
    // O aviso tem a sua linha, a toda a largura, por baixo de tudo.
    if let Some(p) = problem.as_deref().filter(|_| !by_hand) {
        ry += tk::GAP;
        ui.fill(rect(c.x, ry, c.w, 2.0), ui.theme.rule);
        ry += tk::GAP;
        ui.vector("gem-warn", rect(c.x + 14.0, ry + 3.0, 13.0, 13.0));
        ui.text(Text::new(
            msg::warning(),
            rect(c.x + 34.0, ry, c.w - 34.0, 20.0),
            tk::TEXT_M,
        ));
        ry += 22.0;
        let room = c.w - 28.0;
        let lines = wrap(p, room, |s| ui.measure(s, tk::TEXT_S, Face::Extra, 0.02));
        for line in lines {
            if ry + 18.0 > c.bottom() - tk::BUTTON_H - 4.0 {
                break;
            }
            ui.text(Text::new(line, rect(c.x + 14.0, ry, room, 18.0), tk::TEXT_S).fit());
            ry += 18.0;
        }
    }
    let y = c.bottom() - tk::BUTTON_H;
    let back_w = button_width(ui, msg::back());
    let back = rect(c.right() - back_w, y, back_w, tk::BUTTON_H);
    let games_w = button_width(ui, msg::games());
    let games = rect(back.x - tk::GAP - games_w, y, games_w, tk::BUTTON_H);
    button(
        ui,
        "ld:jogos",
        games,
        msg::games(),
        Action::LauncherGames(id),
        &msg::games_of(i18n::launcher(id, Phrase::Of)),
        n == 0 || !app.settings.shows(id),
    );
    button(ui, "ld:voltar", back, msg::back(), Action::Back, "", false);
    meta.default_key = Some(if n == 0 { "ld:voltar" } else { "ld:jogos" }.into());
}
