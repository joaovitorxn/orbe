//! Biblioteca: lista ou capas, com as abas na borda.

use super::Meta;
use super::panels::{SideTab, side_tabs};
use crate::action::{Action, Hub};
use crate::app::{App, launcher_key};
use crate::cover;
use crate::geom::{Rect, rect};
use crate::i18n::{self, strings as msg};
use crate::layout;
use crate::library::{self, Entry, Filter, SortBy};
use crate::nav::Kind;
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::widgets::{ball, button, button_width, inner, scrollbar, selection, title, window};
use crate::ui::{Face, Style, Text, Ui};

const ROW: f32 = tk::ROW_DENSE;
/// Entre capas.
const GAP: f32 = 9.0;
/// Altura da faixa dos recentes, com a regua.
const RECENT: f32 = 43.0;

fn filter_label(f: Filter) -> &'static str {
    match f {
        Filter::All => msg::all(),
        Filter::Launcher(id) => i18n::name(id),
        Filter::Favorites => msg::favorites(),
        Filter::Repeated => msg::repeated(),
        Filter::Hidden => msg::hidden_filter(),
    }
}

pub fn draw(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let mut tabs = vec![SideTab::new(
        "tab:todos",
        msg::all(),
        Action::SetFilter(Filter::All),
        msg::show_all_desc(),
        app.filter == Filter::All,
    )];
    let found = app.found_launchers();
    let hidden = app.settings.show_hidden;
    for id in library::tab_launchers(&found, &app.entries, hidden, app.filter) {
        tabs.push(SideTab::new(
            format!("tab:{}", launcher_key(id)),
            i18n::name(id),
            Action::SetFilter(Filter::Launcher(id)),
            msg::see(i18n::name(id)),
            app.filter == Filter::Launcher(id),
        ));
    }
    tabs.push(SideTab::new(
        "tab:fav",
        msg::favorites(),
        Action::SetFilter(Filter::Favorites),
        msg::show_favorites_desc(),
        app.filter == Filter::Favorites,
    ));
    side_tabs(app, ui, meta, tabs);

    let win = layout::content(ui.w, ui.h);
    meta.win = win;
    window(ui, win);
    let c = inner(win);
    let shown = app.shown_games();
    let head = if app.query.is_empty() {
        filter_label(app.filter).to_string()
    } else {
        msg::search_title(&app.query)
    };
    let head_h = title(ui, c, &head, Some(shown.len().to_string()));

    let ty = c.y + head_h;
    let tools: [(&str, &'static str, bool, Action, String); 5] = [
        (
            "tool:lista",
            "list",
            !app.settings.grid,
            Action::Layout { grid: false },
            msg::show_list_desc().into(),
        ),
        (
            "tool:capas",
            "grid",
            app.settings.grid,
            Action::Layout { grid: true },
            msg::show_covers_desc().into(),
        ),
        (
            "tool:ordem",
            "sort",
            false,
            Action::SortStep,
            msg::order_is(sort_label(app.settings.sort).to_lowercase()),
        ),
        (
            "tool:buscar",
            "search",
            false,
            Action::Search,
            msg::search_game_desc().into(),
        ),
        (
            "tool:add",
            "plus",
            false,
            Action::AddGame,
            msg::add_game_desc().into(),
        ),
    ];
    for (i, (key, glyph, pressed, action, desc)) in tools.into_iter().enumerate() {
        ball(
            ui,
            key,
            rect(
                c.x + i as f32 * (tk::BALL_TOOL + tk::GAP),
                ty,
                tk::BALL_TOOL,
                tk::BALL_TOOL,
            ),
            glyph,
            pressed,
            action,
            &desc,
        );
    }

    let top = ty + tk::BALL_TOOL + 6.0;
    // Numa janela baixa (ou sem jogos recentes) a faixa da lugar a lista.
    let strip = win.h >= 300.0 && !app.all_hidden() && !library::recent(&app.entries, 1).is_empty();
    let bottom = if strip {
        c.bottom() - RECENT
    } else {
        c.bottom()
    };
    let area = rect(c.x, top, c.w, bottom - top);
    if app.all_hidden() {
        all_hidden(ui, area);
        meta.default_key = Some("empty:launchers".into());
    } else if shown.is_empty() {
        empty(app, ui, meta, area);
    } else if app.settings.grid {
        grid(app, ui, meta, &shown, area);
    } else {
        list(app, ui, meta, &shown, area);
    }
    if strip {
        recent(app, ui, c);
    }
}

/// Nada para listar: dizer o que se passa e oferecer o passo seguinte.
fn empty(app: &App, ui: &mut Ui, meta: &mut Meta, area: Rect) {
    let searching = !app.query.is_empty();
    let text = if searching {
        msg::nothing_found()
    } else if app.scanning {
        msg::looking_games()
    } else {
        msg::no_games()
    };
    let step = if app.scanning && !searching {
        None
    } else if searching {
        Some((
            "empty:clear",
            msg::clear_search(),
            Action::SetFilter(app.filter),
            "",
        ))
    } else if app.filter != Filter::All && !app.entries.is_empty() {
        Some((
            "empty:all",
            msg::see_all(),
            Action::SetFilter(Filter::All),
            "",
        ))
    } else {
        Some((
            "empty:add",
            msg::add_game(),
            Action::AddGame,
            msg::add_game_desc(),
        ))
    };
    message(ui, area, text, step);
    meta.default_key = Some(
        match app.filter {
            _ if app.scanning && !searching => "tool:lista",
            _ if searching => "empty:clear",
            Filter::All => "empty:add",
            _ if app.entries.is_empty() => "empty:add",
            _ => "empty:all",
        }
        .into(),
    );
}

/// Uma frase calma ao centro e, por baixo, um botao que ajuda.
pub fn message(
    ui: &mut Ui,
    area: Rect,
    text: &str,
    step: Option<(&str, &'static str, Action, &str)>,
) {
    let text2 = ui.theme.text2;
    let top = if step.is_some() {
        area.cy() - 30.0
    } else {
        area.cy() - 12.0
    };
    ui.text(
        Text::new(text, rect(area.x, top, area.w, 24.0), tk::TEXT_M)
            .center()
            .color(text2)
            .fit(),
    );
    if let Some((key, label, action, desc)) = step {
        let w = button_width(ui, label);
        button(
            ui,
            key,
            rect(area.cx() - w / 2.0, area.cy() + 2.0, w, tk::BUTTON_H),
            label,
            action,
            desc,
            false,
        );
    }
}

/// Todos os launchers escondidos: dizer e levar ate eles.
pub fn all_hidden(ui: &mut Ui, area: Rect) {
    let step = (
        "empty:launchers",
        msg::launchers(),
        Action::Hub(Hub::Launchers),
        msg::open_launchers_desc(),
    );
    message(ui, area, msg::all_launchers_hidden(), Some(step));
}

pub fn sort_label(s: SortBy) -> &'static str {
    match s {
        SortBy::Recent => msg::recents(),
        SortBy::Name => msg::name(),
        SortBy::Hours => msg::hours_label(),
    }
}

/// O indice (em `shown`) do jogo com o foco: tem de ter alvo mesmo fora de vista.
fn focused_row(app: &App, shown: &[usize]) -> Option<usize> {
    let key = app.focus.strip_prefix("g:")?;
    shown.iter().position(|&i| app.entries[i].key == key)
}

/// Os ocultos a mostra ficam esbatidos.
fn dim(app: &App, ui: &mut Ui, e: &Entry, r: Rect, radius: f32) {
    if e.hidden && app.filter != Filter::Hidden {
        let veil = gpui::Rgba {
            a: 0.6,
            ..ui.theme.window
        };
        ui.quad(r, Style::solid(veil).radius(radius));
    }
}

fn row_hit(ui: &mut Ui, key: String, shape: Shape, e: &Entry, meta: &mut Meta) {
    if meta.default_key.is_none() {
        meta.default_key = Some(key.clone());
    }
    ui.hit(
        key,
        shape,
        Action::Details(e.key.clone()),
        msg::see_details(&e.name),
        Kind::Row,
    );
}

fn list(app: &App, ui: &mut Ui, meta: &mut Meta, shown: &[usize], area: Rect) {
    let head = rect(area.x, area.y, area.w, tk::HEAD_H);
    let th = ui.theme;
    ui.quad(head, Style::solid(th.header).radius(tk::HEAD_H / 2.0));
    // Linhas inteiras, por baixo do cabecalho.
    let top = head.bottom() + 2.0;
    let fit = layout::rows_fit(area.bottom() - top, ROW);
    let view = rect(area.x, top, area.w - tk::SCROLL_W - 2.0, fit as f32 * ROW);
    // A coluna das horas cresce com a unidade e o titulo do idioma.
    let hours_w = [
        ui.measure(
            &library::hours(9999 * 3600 + 1800),
            tk::TEXT_S,
            Face::Extra,
            0.02,
        ),
        ui.measure(msg::hours_label(), tk::TEXT_S, Face::Extra, 0.02),
    ]
    .into_iter()
    .fold(64.0f32, f32::max);
    let hours_x = view.right() - 10.0 - hours_w;
    let lic_x = hours_x - 10.0 - 80.0;
    let name_x = view.x + 10.0 + tk::ICON_S + tk::GAP;
    let text = |ui: &mut Ui, s: &str, r: Rect| {
        ui.text(
            Text::new(s.to_string(), r, tk::TEXT_S)
                .color(th.header_text)
                .fit(),
        )
    };
    text(ui, msg::game_column(), rect(name_x, head.y, 120.0, head.h));
    text(ui, msg::launcher_label(), rect(lic_x, head.y, 80.0, head.h));
    ui.text(
        Text::new(
            msg::hours_label(),
            rect(hours_x, head.y, hours_w, head.h),
            tk::TEXT_S,
        )
        .color(th.header_text)
        .right(),
    );

    let content = shown.len() as f32 * ROW;
    meta.stops = layout::row_stops(shown.len(), fit, ROW);
    meta.scroll_max = (content - view.h).max(0.0);
    let scroll = layout::nearest(&meta.stops, app.scroll);
    meta.scroll = Some(scroll);
    // So as linhas a vista (e duas de folga, para o teclado).
    let first = ((scroll / ROW).round() as usize).saturating_sub(2);
    let last = (((scroll + view.h) / ROW).ceil() as usize + 2).min(shown.len());
    ui.begin_scroll(1, view);
    let mut rows: Vec<usize> = (first..last).collect();
    if let Some(n) = focused_row(app, shown)
        && !rows.contains(&n)
    {
        rows.push(n);
        rows.sort_unstable();
    }
    for n in rows {
        let i = shown[n];
        let e = &app.entries[i];
        let r = rect(view.x, view.y + n as f32 * ROW - scroll, view.w, ROW);
        let key = format!("g:{}", e.key);
        let visible = !r.intersect(&view).is_empty();
        if visible {
            if ui.focused(&key) {
                ui.quad(r, selection(&th).radius(ROW / 2.0));
            }
            let side = tk::ICON_S;
            let ic = rect(r.x + 10.0, r.cy() - side / 2.0, side, side);
            ui.game_icon(e.game(), ic);
            ui.text(Text::new(
                e.name.clone(),
                rect(name_x, r.y, lic_x - 10.0 - name_x, r.h),
                tk::TEXT_M,
            ));
            let all: Vec<_> = e.launchers().collect();
            let (icons, extra) = library::icon_slots(&all, e.launcher(), 3);
            for (j, &l) in icons.iter().enumerate() {
                let x = lic_x + j as f32 * (side + 2.0);
                ui.launcher(l, rect(x, r.cy() - side / 2.0, side, side));
            }
            if extra > 0 {
                let at = rect(lic_x + icons.len() as f32 * (side + 2.0), r.y, 22.0, r.h);
                ui.text(Text::new(format!("+{extra}"), at, tk::TEXT_S));
            }
            ui.text(
                Text::new(
                    library::hours(e.seconds),
                    rect(hours_x, r.y, hours_w, r.h),
                    tk::TEXT_S,
                )
                .right(),
            );
            dim(app, ui, e, r, ROW / 2.0);
        }
        row_hit(ui, key, Shape::round(r, ROW / 2.0).inside(), e, meta);
        // A primeira linha visivel e o alvo por omissao.
        if n == (scroll / ROW).round() as usize {
            meta.default_key = Some(format!("g:{}", e.key));
        }
    }
    ui.end_scroll();
    scrollbar(ui, rect(area.x, view.y, area.w, view.h), scroll, content);
}

fn grid(app: &App, ui: &mut Ui, meta: &mut Meta, shown: &[usize], area: Rect) {
    let room = area.w - tk::SCROLL_W - 2.0;
    let cols = (((room - 8.0 + GAP) / (118.0 + GAP)) as usize).max(2);
    let w = (room - 8.0 - (cols - 1) as f32 * GAP) / cols as f32;
    // A proporcao das capas largas (460x215): nenhuma perde o titulo nos lados.
    let ih = ((w - 8.0) * 215.0 / 460.0).round();
    let h = 4.0 + ih + 26.0 + 4.0;
    let step = h + GAP;
    let rows = shown.len().div_ceil(cols);
    let content = 8.0 + rows as f32 * step - GAP;
    // So fileiras inteiras.
    let fit = layout::rows_fit(area.h - 8.0 + GAP, step);
    let view = rect(
        area.x,
        area.y,
        room,
        (8.0 + fit as f32 * step - GAP).min(content),
    );
    meta.stops = layout::row_stops(rows, fit, step);
    meta.scroll_max = meta.stops.last().copied().unwrap_or(0.0);
    let scroll = layout::nearest(&meta.stops, app.scroll);
    meta.scroll = Some(scroll);
    let first = ((scroll / step).round() as usize).saturating_sub(1);
    let last = (((scroll + view.h) / step).ceil() as usize + 1).min(rows);
    ui.begin_scroll(2, view);
    let mut lines: Vec<usize> = (first..last).collect();
    if let Some(row) = focused_row(app, shown).map(|n| n / cols)
        && !lines.contains(&row)
    {
        lines.push(row);
        lines.sort_unstable();
    }
    for row in lines {
        for col in 0..cols {
            let Some(&i) = shown.get(row * cols + col) else {
                break;
            };
            let e = &app.entries[i];
            let r = rect(
                view.x + 4.0 + col as f32 * (w + GAP),
                view.y + 4.0 + row as f32 * step - scroll,
                w,
                h,
            );
            let key = format!("g:{}", e.key);
            if !r.intersect(&view).is_empty() {
                let focused = ui.focused(&key);
                let th = ui.theme;
                ui.quad(
                    r,
                    Style::solid(if focused { th.card_focus } else { th.card })
                        .radius(8.0)
                        .border(tk::B_CONTROL, th.card_edge),
                );
                let img = rect(r.x + 4.0, r.y + 4.0, r.w - 8.0, ih);
                let art = cover::tinted(cover::wide(e.game()), th.button[1]);
                ui.art(Some(&art), img, 4.0, Some(&e.name), tk::TEXT_S);
                ui.text(
                    Text::new(
                        e.name.clone(),
                        rect(r.x + 3.0, img.bottom(), r.w - 6.0, 26.0),
                        tk::TEXT_S,
                    )
                    .center()
                    .fit(),
                );
                dim(app, ui, e, r, 8.0);
            }
            row_hit(ui, key, Shape::round(r, 8.0).halo().reach(4.0), e, meta);
            if row == (scroll / step).round() as usize && col == 0 {
                meta.default_key = Some(format!("g:{}", e.key));
            }
        }
    }
    ui.end_scroll();
    scrollbar(ui, rect(area.x, view.y, area.w, view.h), scroll, content);
}

/// Faixa dos jogados ha pouco, ao fundo da janela.
fn recent(app: &App, ui: &mut Ui, c: Rect) {
    let th = ui.theme;
    ui.fill(rect(c.x, c.bottom() - 37.0, c.w, 2.0), th.rule);
    let side = tk::BALL_TOOL;
    let y = c.bottom() - side;
    ball(
        ui,
        "rec:prev",
        rect(c.x, y, side, side),
        "left",
        false,
        Action::RecentPage(-1),
        msg::previous_games_desc(),
    );
    ball(
        ui,
        "rec:next",
        rect(c.right() - side, y, side, side),
        "right",
        false,
        Action::RecentPage(1),
        msg::next_games_desc(),
    );
    let recent = library::recent(&app.entries, 8);
    let pages = recent.len().div_ceil(2) as i32;
    let page = app.recent_page.rem_euclid(pages) as usize;
    let w = (c.w - 2.0 * side - 3.0 * tk::GAP) / 2.0;
    for (j, &i) in recent.iter().skip(page * 2).take(2).enumerate() {
        let e = &app.entries[i];
        let r = rect(c.x + side + tk::GAP + j as f32 * (w + tk::GAP), y, w, side);
        let key = format!("slate:{j}");
        let focused = ui.focused(&key);
        ui.quad(
            r,
            Style::solid(if focused { th.slate_focus } else { th.slate }).radius(side / 2.0),
        );
        let icon = tk::ICON_S;
        let tw = ui
            .measure(&e.name, tk::TEXT_M, Face::Extra, 0.02)
            .min(w - icon - tk::GAP - 16.0);
        let x = r.cx() - (icon + tk::GAP + tw) / 2.0;
        ui.game_icon(e.game(), rect(x, r.cy() - icon / 2.0, icon, icon));
        ui.text(Text::new(
            e.name.clone(),
            rect(x + icon + tk::GAP, r.y, tw + 1.0, r.h),
            tk::TEXT_M,
        ));
        ui.hit(
            key,
            Shape::pill(r).halo(),
            Action::Details(e.key.clone()),
            msg::see_details(&e.name),
            Kind::Other,
        );
    }
}
