//! Janelas por cima: detalhes, buscar, nome, avisos, balao "!" e "Em jogo".

use super::{Meta, ease};
use crate::action::{Action, Field};
use crate::app::{App, Dialog, UPDATE};
use crate::cover;
use crate::form::Cover;
use crate::geom::{Rect, rect};
use crate::i18n::{self, strings as msg};
use crate::layout;
use crate::library;
use crate::nav::Kind;
use crate::settings::Clock;
use crate::sys::local_from_unix;
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::scripts::wrap;
use crate::ui::widgets::{ball, button, button_width, inner, selection, title, window};
use crate::ui::{Face, Style, Text, Ui};
use orbe_core::{AddedGame, LauncherId, Phrase, clean_path};
use std::path::PathBuf;

pub(super) fn veil(ui: &mut Ui, color: gpui::Rgba, opacity: f32) {
    ui.layer(opacity, 0.0, 0.0);
    ui.modal();
    let full = rect(0.0, 0.0, ui.w, ui.h);
    ui.fill(full, color);
}

fn centered(ui: &Ui, w: f32, h: f32) -> Rect {
    layout::centered(ui.w, ui.h, w, h)
}

/// Botoes no canto de baixo da janela, da direita para a esquerda.
fn buttons(ui: &mut Ui, win: Rect, items: Vec<(&str, &'static str, Action, &str, bool)>) {
    let c = inner(win);
    let mut x = c.right();
    let y = c.bottom() - tk::BUTTON_H;
    for (key, label, action, desc, disabled) in items.into_iter().rev() {
        let w = button_width(ui, label);
        x -= w;
        let r = rect(x, y, w, tk::BUTTON_H);
        button(ui, key, r, label, action, desc, disabled);
        x -= tk::GAP;
    }
}

pub fn draw(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let Some(dialog) = &app.dialog else { return };
    let p = ease(app.anim.dialog, 0.0, tk::T_FAST);
    // Com o teclado no ecra, o campo e desenhado la.
    if app.osk.is_some() {
        return;
    }
    let color = ui.theme.veil;
    veil(ui, color, p);
    ui.layer(p, 0.0, 8.0 * (1.0 - p));
    match dialog {
        Dialog::Details(key) => details(app, ui, meta, key),
        Dialog::Search { .. } => field(
            app,
            ui,
            meta,
            msg::search(),
            Some(app.shown_games().len().to_string()),
        ),
        Dialog::Name => field(app, ui, meta, msg::name(), None),
        Dialog::Quit => balloon(
            ui,
            meta,
            msg::quit_question(),
            msg::quit(),
            Some(msg::stay()),
            1,
        ),
        Dialog::StopSession => balloon(
            ui,
            meta,
            msg::stop_question(),
            msg::stop(),
            Some(msg::keep_going()),
            1,
        ),
        Dialog::Message(text) => balloon(ui, meta, text, msg::ok(), None, 0),
        Dialog::Notices => notices(app, ui, meta),
        Dialog::Reset => balloon(
            ui,
            meta,
            msg::reset_question(),
            msg::restore(),
            Some(msg::cancel()),
            1,
        ),
        Dialog::GameForm { editing } => game_form(app, ui, meta, editing.is_some()),
        Dialog::Rename(_) => field(app, ui, meta, msg::rename(), None),
        Dialog::RemoveGame(key) => {
            let name = app.entry(key).map_or("", |e| e.name.as_str());
            balloon(
                ui,
                meta,
                &msg::remove_question(name),
                msg::remove(),
                Some(msg::cancel()),
                1,
            );
        }
        Dialog::Update => update(app, ui, meta),
        Dialog::UpdateByHand => balloon(
            ui,
            meta,
            msg::update_read_only(),
            msg::open_page(),
            Some(msg::cancel()),
            1,
        ),
        Dialog::MissingGame(_) => balloon(
            ui,
            meta,
            msg::missing_exe(),
            msg::edit(),
            Some(msg::cancel()),
            0,
        ),
    }
}

fn balloon(
    ui: &mut Ui,
    meta: &mut Meta,
    text: &str,
    yes: &'static str,
    no: Option<&'static str>,
    default: usize,
) {
    let size = tk::TEXT_L;
    let tw = ui.measure(text, size, Face::Extra, 0.02);
    // Uma frase comprida parte-se em linhas em vez de alargar o balao sem fim.
    let w = (tw + 24.0 + 60.0).clamp(tk::WIN_S, (ui.w - 80.0).min(tk::WIN_L));
    let lines = wrap(text, w - 69.0, |s| ui.measure(s, size, Face::Extra, 0.02));
    let more = lines.len().saturating_sub(1) as f32 * 24.0;
    let win = centered(ui, w, 116.0 + more);
    window(ui, win);
    for (i, line) in lines.into_iter().enumerate() {
        let y = win.y + 26.0 + i as f32 * 24.0;
        ui.text(Text::new(
            line,
            rect(win.x + 49.0, y, win.w - 69.0, 28.0),
            size,
        ));
    }
    // Os botoes ja dizem o que fazem: a faixa de baixo nao os repete.
    let mut items = vec![("dlg:sim", yes, Action::Confirm, "", false)];
    if let Some(no) = no {
        items.push(("dlg:nao", no, Action::CloseDialog, "", false));
    }
    buttons(ui, win, items);
    ui.vector(
        "bang",
        rect(win.x - 18.0 - 4.1, win.y - 36.0 - 4.1, 56.2, 84.2),
    );
    meta.default_key = Some(
        if default == 1 && no.is_some() {
            "dlg:nao"
        } else {
            "dlg:sim"
        }
        .into(),
    );
}

/// A versao nova: o que ha, o que se instala e que o Orbe reinicia.
fn update(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let Some(release) = &app.update.found else {
        return;
    };
    const LINE: f32 = 20.0;
    let width = tk::WIN_M.min(ui.w - 40.0);
    let room = width - 2.0 * tk::MARGIN - 16.0;
    let mut lines = vec![
        msg::installed_version(app.update.current),
        msg::new_version(release.version),
    ];
    lines.extend(wrap(msg::update_restarts(), room, |s| {
        ui.measure(s, tk::TEXT_M, Face::Extra, 0.02)
    }));
    let frame = tk::MARGIN_TOP + tk::TITLE_H + tk::TITLE_GAP + tk::BUTTON_H + tk::GAP + tk::MARGIN;
    let win = centered(ui, width, frame + LINE * lines.len() as f32 + tk::GAP);
    window(ui, win);
    let c = inner(win);
    title(ui, c, msg::update_title(), None);
    let mut y = c.y + tk::TITLE_H + tk::TITLE_GAP;
    for (i, line) in lines.into_iter().enumerate() {
        // O aviso de que reinicia fica um pouco afastado das versoes.
        if i == 2 {
            y += tk::GAP;
        }
        ui.text(Text::new(line, rect(c.x + 8.0, y, room, LINE), tk::TEXT_M).fit());
        y += LINE;
    }
    buttons(
        ui,
        win,
        vec![
            ("dlg:sim", msg::update_now(), Action::Confirm, "", false),
            ("dlg:nao", msg::later(), Action::CloseDialog, "", false),
        ],
    );
    // Um Enter a mais nunca instala nada.
    meta.default_key = Some("dlg:nao".into());
}

fn details(app: &App, ui: &mut Ui, meta: &mut Meta, key: &str) {
    let Some(e) = app.entry(key) else { return };
    let win = centered(ui, tk::WIN_L, 256.0);
    window(ui, win);
    let c = inner(win);
    title(ui, c, &e.name, None);

    // Numa janela estreita a imagem encolhe.
    let iw = (c.w * 0.43).min(270.0);
    let ih = (iw * 9.0 / 16.0).round();
    let img = rect(c.x + 8.0, c.y + 38.0 + (152.0 - ih) / 2.0, iw, ih);
    let th = ui.theme;
    ui.quad(img.inset(-4.0), Style::solid(th.card_edge).radius(9.0));
    ui.quad(img.inset(-3.0), Style::solid(th.card).radius(8.0));
    let src = cover::big(e.game(), th.button[1]);
    ui.art(Some(&src), img, 5.0, Some(&e.name), tk::TEXT_M);

    let lx = img.right() + 22.0;
    let mut y = c.y + 34.0;
    let last = e.last_played.map_or_else(
        || msg::none_yet().to_string(),
        |t| {
            let l = local_from_unix(t);
            format!("{} {}", l.date(), l.time(app.settings.clock == Clock::H12))
        },
    );
    let yes = |v: bool| if v { msg::yes() } else { msg::no() }.to_string();
    let launcher = e.launcher();
    let cycle = (e.variants.len() > 1).then(|| {
        (
            "det:launcher",
            Action::CycleLauncher(e.key.clone()),
            msg::change_launcher_desc(),
        )
    });
    let rows = [
        (
            msg::launcher_label(),
            i18n::name(launcher).to_string(),
            cycle,
        ),
        (msg::hours_label(), library::hours(e.seconds), None),
        (msg::last_session_label(), last, None),
        (msg::size_label(), library::size(e.game().size_bytes), None),
        (
            msg::favorite(),
            yes(e.favorite),
            Some((
                "det:favorito",
                Action::ToggleFavorite(e.key.clone()),
                msg::mark_favorite_desc(),
            )),
        ),
        (
            msg::hide(),
            yes(e.hidden),
            Some((
                "det:ocultar",
                Action::ToggleHidden(e.key.clone()),
                msg::hide_desc(),
            )),
        ),
    ];
    // A coluna dos valores depois da etiqueta mais larga.
    let column = rows
        .iter()
        .map(|r| ui.measure(r.0, tk::TEXT_M, Face::Extra, 0.02) + 12.0)
        .fold(125.0f32, f32::max);
    let vx = lx + column + 10.0;
    let row = tk::ROW_DENSE;
    for (i, (label, value, control)) in rows.into_iter().enumerate() {
        ui.text(Text::new(label, rect(lx, y, column, row), tk::TEXT_M).fit());
        let mut x = vx;
        if let Some((key, action, desc)) = control {
            let side = tk::BALL_S;
            ball(
                ui,
                key,
                rect(x, y + (row - side) / 2.0, side, side),
                "updown",
                false,
                action,
                desc,
            );
            // Entre duas linhas so ha 2: o contorno fica rente.
            ui.reach(1.0);
            x += side + tk::GAP;
        }
        if i == 0 {
            let side = tk::ICON_S;
            ui.launcher(launcher, rect(x, y + (row - side) / 2.0, side, side));
            x += side + 6.0;
        }
        ui.text(Text::new(value, rect(x, y, c.right() - x, row), tk::TEXT_M));
        y += row;
    }
    // A esquerda, o que muda o proprio jogo.
    let mut own = Vec::new();
    let id = e.game().id.clone();
    if e.game().launcher == LauncherId::Added {
        own.push((
            "det:editar",
            msg::edit(),
            Action::EditGame(id),
            msg::edit_desc(),
        ));
        own.push((
            "det:remover",
            msg::remove(),
            Action::RemoveGame(e.key.clone()),
            msg::remove_desc(),
        ));
    } else {
        own.push((
            "det:renomear",
            msg::rename(),
            Action::Rename(e.key.clone()),
            msg::rename_desc(),
        ));
        if !e.originals.is_empty() {
            own.push((
                "det:original",
                msg::original_name(),
                Action::OriginalName(e.key.clone()),
                msg::original_name_desc(),
            ));
        }
    }
    let mut x = c.x;
    for (key, label, action, desc) in own {
        let w = button_width(ui, label);
        let r = rect(x, c.bottom() - tk::BUTTON_H, w, tk::BUTTON_H);
        button(ui, key, r, label, action, desc, false);
        x += w + tk::GAP;
    }
    let desc = match launcher {
        LauncherId::Added => msg::play_added_desc().to_string(),
        l => msg::play_by(crate::i18n::launcher(l, Phrase::By)),
    };
    buttons(
        ui,
        win,
        vec![
            (
                "det:jogar",
                msg::play(),
                Action::Play(e.key.clone()),
                desc.as_str(),
                app.playing.is_some(),
            ),
            ("det:voltar", msg::back(), Action::CloseDialog, "", false),
        ],
    );
    meta.default_key = Some("det:jogar".into());
}

fn field(app: &App, ui: &mut Ui, meta: &mut Meta, head: &str, count: Option<String>) {
    let win = centered(ui, tk::WIN_S, 128.0);
    window(ui, win);
    let c = inner(win);
    title(ui, c, head, count);
    let input = rect(c.x, c.y + 34.0, c.w, tk::FIELD_H);
    input_box(app, ui, input, "");
    ui.hit(
        "field",
        Shape::round(input, tk::FIELD_H / 2.0).reach(4.0),
        Action::Ok,
        msg::type_confirm_desc(),
        Kind::Other,
    );
    let ok = match app.dialog {
        Some(Dialog::Search { .. }) => msg::search(),
        _ => msg::ok(),
    };
    buttons(
        ui,
        win,
        vec![
            ("dlg:ok", ok, Action::Ok, "", false),
            (
                "dlg:cancelar",
                msg::cancel(),
                Action::CloseDialog,
                "",
                false,
            ),
        ],
    );
    let idle = app.search_idle && matches!(app.dialog, Some(Dialog::Search { .. }));
    meta.default_key = Some(if idle { "dlg:ok" } else { "field" }.into());
}

/// A caixa do campo ativo, com o cursor; `placeholder` quando esta vazia.
pub(super) fn input_box(app: &App, ui: &mut Ui, input: Rect, placeholder: &str) {
    let key = app.typing_field().map_or("field", Field::key);
    let (typed, selected) = app.field_text();
    text_box(app, ui, input, key, typed, selected, true, placeholder);
}

/// Uma caixa de texto. So a ativa mostra o cursor e o que o IME compoe.
#[allow(clippy::too_many_arguments)]
fn text_box(
    app: &App,
    ui: &mut Ui,
    input: Rect,
    key: &str,
    typed: &str,
    selected: bool,
    active: bool,
    placeholder: &str,
) {
    let focused = ui.focused(key);
    let th = ui.theme;
    ui.quad(
        input,
        Style::solid(th.input)
            .radius(input.h / 2.0)
            .border(tk::B_CONTROL, th.frame),
    );
    let body = input.pad(12.0, 0.0, 12.0, 0.0);
    let size = tk::TEXT_M;
    // O que o IME compoe vem a seguir, sublinhado.
    let marked = app.marked.as_deref().filter(|_| active).unwrap_or("");
    let full = format!("{typed}{marked}");
    let width = |ui: &Ui, s: &str| ui.measure(s, size, Face::Extra, 0.02);
    // O que nao cabe corta-se por caracteres inteiros: a ativa mostra o fim; um
    // caminho parado, o nome do ficheiro; o resto, o principio.
    let room = body.w - 4.0;
    let text = if width(ui, &full) <= room {
        full
    } else if active {
        tail(&full, |s| width(ui, s) <= room)
    } else if key == Field::Path.key() {
        short_path(&full, |s| width(ui, s) <= room)
    } else {
        head(&full, |s| width(ui, s) <= room)
    };
    let tw = width(ui, &text);
    let done = (tw - width(ui, marked)).max(0.0);
    if active && selected && !typed.is_empty() {
        ui.quad(
            rect(body.x - 2.0, body.cy() - 10.0, tw + 4.0, 20.0),
            selection(&th).radius(10.0),
        );
    }
    ui.clip(body);
    if text.is_empty() {
        let faint = gpui::Rgba { a: 0.6, ..th.text2 };
        // Com o cursor na caixa, o exemplo afasta-se dele.
        let at = if active {
            body.pad(5.0, 0.0, 0.0, 0.0)
        } else {
            body
        };
        ui.text(
            Text::new(placeholder.to_string(), at, size)
                .color(faint)
                .fit(),
        );
    }
    ui.text(Text::new(
        text,
        rect(body.x, body.y, tw + body.w, body.h),
        size,
    ));
    if !marked.is_empty() {
        let under = rect(body.x + done, body.cy() + 10.0, tw - done, 1.5);
        ui.fill(under, th.text);
    }
    ui.unclip();
    if !active {
        return;
    }
    let caret = rect(
        (body.x + tw + 1.0).min(body.right()),
        body.cy() - 9.0,
        1.5,
        18.0,
    );
    ui.frame.caret = Some(caret);
    if (focused || app.osk.is_some())
        && !selected
        && (app.started.elapsed().as_millis() / 500).is_multiple_of(2)
    {
        ui.fill(caret, th.text);
    }
}

/// O fim de um texto comprido, com reticencias no principio.
fn tail(s: &str, fits: impl Fn(&str) -> bool) -> String {
    s.char_indices()
        .map(|(i, _)| format!("…{}", &s[i..]))
        .find(|t| fits(t))
        .unwrap_or_default()
}

/// O principio de um texto comprido, com reticencias no fim.
fn head(s: &str, fits: impl Fn(&str) -> bool) -> String {
    s.char_indices()
        .rev()
        .map(|(i, _)| format!("{}…", s[..i].trim_end()))
        .find(|t| fits(t))
        .unwrap_or_default()
}

/// "…\pasta\nome.exe": as ultimas pastas inteiras que couberem.
fn short_path(s: &str, fits: impl Fn(&str) -> bool) -> String {
    s.match_indices(['\\', '/'])
        .map(|(i, _)| format!("…{}", &s[i..]))
        .find(|t| fits(t))
        .unwrap_or_else(|| tail(s, fits))
}

/// Juntar um jogo (ou alterar um): o ficheiro, o nome, a capa e os parametros.
fn game_form(app: &App, ui: &mut Ui, meta: &mut Meta, editing: bool) {
    let Some(form) = &app.form else { return };
    let width = tk::WIN_M.min(ui.w - 40.0);
    // Numa area baixa as linhas apertam para a janela caber entre as barras.
    let tight = ui.h - layout::TOP - layout::FOOT < 280.0;
    let (row, tall, errors) = if tight {
        (32.0, 40.0, 18.0)
    } else {
        (tk::ROW_BIG, 46.0, 22.0)
    };
    let height = tk::MARGIN_TOP
        + tk::TITLE_H
        + tk::TITLE_GAP
        + 3.0 * row
        + tall
        + errors
        + tk::BUTTON_H
        + tk::MARGIN;
    let win = centered(ui, width, height);
    window(ui, win);
    let c = inner(win);
    let head = if editing {
        msg::edit_game()
    } else {
        msg::add_game()
    };
    title(ui, c, head, None);

    let labels = [
        msg::file_label(),
        msg::name(),
        msg::cover_label(),
        msg::args_label(),
    ];
    let column = labels
        .iter()
        .map(|l| ui.measure(l, tk::TEXT_M, Face::Extra, 0.02) + 6.0)
        .fold(70.0f32, f32::max);
    let x = c.x + 4.0 + column + tk::GAP;
    let end = c.right();
    let mut y = c.y + tk::TITLE_H + tk::TITLE_GAP;
    let field_h = tk::FIELD_H;
    let button_dy = (field_h - tk::BUTTON_H) / 2.0;
    let label = |ui: &mut Ui, i: usize, y: f32, h: f32| {
        ui.text(Text::new(labels[i], rect(c.x + 4.0, y, column, h), tk::TEXT_M).fit());
    };
    let text_field = |ui: &mut Ui, field: Field, r: Rect, hint: &str, desc: &str| {
        let active = app.typing_field() == Some(field);
        let selected = active && app.field_text().1;
        text_box(
            app,
            ui,
            r,
            field.key(),
            form.field(field),
            selected,
            active,
            hint,
        );
        ui.hit(
            field.key(),
            Shape::round(r, tk::FIELD_H / 2.0).reach(1.0),
            Action::Field(field),
            desc,
            Kind::Other,
        );
    };

    // Ficheiro.
    label(ui, 0, y, field_h);
    let browse_w = button_width(ui, msg::choose_image());
    let browse = rect(end - browse_w, y + button_dy, browse_w, tk::BUTTON_H);
    let path = rect(x, y, browse.x - tk::GAP - x, field_h);
    text_field(ui, Field::Path, path, msg::path_hint(), msg::path_desc());
    button(
        ui,
        "add:browse",
        browse,
        msg::choose_image(),
        Action::BrowseProgram,
        msg::browse_desc(),
        false,
    );
    ui.reach(3.0);
    y += row;

    label(ui, 1, y, field_h);
    let name = rect(x, y, end - x, field_h);
    text_field(ui, Field::Name, name, "", msg::name_desc());
    y += row;

    // Capa: a escolhida, ou a que se faz do icone do programa.
    let thumb_h = tall - 8.0;
    label(ui, 2, y, tall - 4.0);
    let thumb = rect(x + 3.0, y + 2.0, thumb_h * 16.0 / 9.0, thumb_h);
    let th = ui.theme;
    ui.quad(thumb.inset(-3.0), Style::solid(th.card_edge).radius(7.0));
    let src = match &form.cover {
        Cover::Saved(file) => app.covers.join(file),
        Cover::Chosen(file) => file.clone(),
        Cover::None => cover::tinted(preview(&form.path, &form.name), th.button[1]),
    };
    ui.art(Some(&src), thumb, 4.0, None, tk::TEXT_S);
    let by = thumb.cy() - tk::BUTTON_H / 2.0;
    let choose_w = button_width(ui, msg::choose_image());
    let choose = rect(thumb.right() + 12.0, by, choose_w, tk::BUTTON_H);
    button(
        ui,
        "add:cover",
        choose,
        msg::choose_image(),
        Action::BrowseCover,
        msg::cover_desc(),
        false,
    );
    if form.cover != Cover::None {
        let w = button_width(ui, msg::remove());
        button(
            ui,
            "add:nocover",
            rect(choose.right() + tk::GAP, by, w, tk::BUTTON_H),
            msg::remove(),
            Action::RemoveCover,
            msg::remove_cover_desc(),
            false,
        );
    }
    y += tall;

    label(ui, 3, y, field_h);
    let args = rect(x, y, end - x, field_h);
    text_field(ui, Field::Args, args, msg::optional(), msg::args_desc());
    y += row;

    // A linha do erro tem sempre o seu lugar: a janela nao salta.
    if let Some(error) = &form.error {
        ui.vector("gem-warn", rect(x, y + errors / 2.0 - 7.0, 13.0, 13.0));
        let at = rect(x + 20.0, y - 2.0, end - x - 20.0, errors);
        ui.text(Text::new(error.text(), at, tk::TEXT_S).fit());
    }
    let ok = if editing { msg::save() } else { msg::add() };
    buttons(
        ui,
        win,
        vec![
            ("add:ok", ok, Action::SubmitGame, "", false),
            ("add:cancel", msg::cancel(), Action::CloseDialog, "", false),
        ],
    );
    meta.default_key = Some(Field::Path.key().into());
}

/// A capa que se faz do icone, mal o caminho seja um programa deste disco.
fn preview(path: &str, name: &str) -> PathBuf {
    let exe = PathBuf::from(clean_path(path));
    let local = !exe.to_string_lossy().starts_with(r"\\");
    let program = exe
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if local && program && exe.is_file() {
        let game = AddedGame {
            id: String::new(),
            name: name.to_string(),
            exe,
            args: String::new(),
            cover: None,
            added: 0,
        };
        cover::wide(&game.to_game(std::path::Path::new("")))
    } else {
        cover::blank(name)
    }
}

fn notices(app: &App, ui: &mut Ui, meta: &mut Meta) {
    const LINE: f32 = 18.0;
    let width = tk::WIN_M.min(ui.w - 40.0);
    let ball_w = tk::BALL_S + tk::GAP;
    // A janela tem 15 de margem de cada lado; o icone leva mais 36 e o "✕" 30.
    let room = width - 2.0 * tk::MARGIN - 36.0 - ball_w;
    let mut list: Vec<_> = app
        .notices()
        .into_iter()
        .map(|n| {
            let lines = wrap(&n.text, room, |s| {
                ui.measure(s, tk::TEXT_S, Face::Extra, 0.02)
            });
            (n.id, n.launcher, lines)
        })
        .collect();
    let tall = |n: usize| tk::ROW + n.saturating_sub(1) as f32 * LINE;
    let frame = tk::MARGIN_TOP + tk::TITLE_H + tk::TITLE_GAP + tk::BUTTON_H + tk::GAP + tk::MARGIN;
    // Se nao couber entre as barras, cada aviso fica numa linha so.
    let space = ui.h - layout::TOP - layout::FOOT - 8.0 - frame;
    if list.iter().map(|n| tall(n.2.len())).sum::<f32>() > space {
        for (_, _, lines) in &mut list {
            if lines.len() > 1 {
                let all = lines.join(" ");
                *lines = vec![head(&all, |s| {
                    ui.measure(s, tk::TEXT_S, Face::Extra, 0.02) <= room
                })];
            }
        }
    }
    let body: f32 = list.iter().map(|n| tall(n.2.len())).sum();
    let win = centered(ui, width, frame + body);
    window(ui, win);
    let c = inner(win);
    title(ui, c, msg::notices_title(), None);
    let mut y = c.y + tk::TITLE_H + tk::TITLE_GAP;
    for (i, (id, launcher, lines)) in list.into_iter().enumerate() {
        if let Some(l) = launcher {
            let side = tk::ICON_S;
            ui.launcher(l, rect(c.x + 8.0, y + (tk::ROW - side) / 2.0, side, side));
        }
        let h = tall(lines.len());
        if id.starts_with(UPDATE) {
            let at = rect(c.x + 2.0, y + 2.0, room + 34.0, h - 4.0);
            if ui.focused("ntup") {
                let th = ui.theme;
                ui.quad(at, selection(&th).radius(at.h.min(tk::ROW) / 2.0));
            }
            ui.hit(
                "ntup",
                Shape::round(at, at.h / 2.0),
                Action::Update,
                msg::see_update_desc(),
                Kind::Other,
            );
        }
        for (j, line) in lines.into_iter().enumerate() {
            let at = rect(c.x + 36.0, y + j as f32 * LINE, room, tk::ROW);
            ui.text(Text::new(line, at, tk::TEXT_S));
        }
        let side = tk::BALL_S;
        ball(
            ui,
            &format!("ntx:{i}"),
            rect(c.right() - side, y + (tk::ROW - side) / 2.0, side, side),
            "close",
            false,
            Action::Dismiss(id),
            msg::dismiss_desc(),
        );
        ui.reach(3.0);
        y += h;
    }
    buttons(
        ui,
        win,
        vec![
            (
                "dlg:limpar",
                msg::clear_all(),
                Action::DismissAll,
                msg::clear_all_desc(),
                false,
            ),
            ("dlg:ok", msg::back(), Action::CloseDialog, "", false),
        ],
    );
    meta.default_key = Some("dlg:ok".into());
}

pub fn playing(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let Some(p) = &app.playing else { return };
    let color = ui.theme.veil_play;
    veil(ui, color, 1.0);
    if app.dialog.is_some() {
        return;
    }
    let win = centered(ui, tk::WIN_S, 150.0);
    window(ui, win);
    let c = inner(win);
    title(ui, c, msg::playing(), None);
    ui.text(
        Text::new(
            p.name.clone(),
            rect(c.x, c.y + 32.0, c.w, 32.0),
            tk::TEXT_XL,
        )
        .center()
        .fit(),
    );
    let time = match p.started {
        Some((_, at)) => library::clock(at.elapsed().as_secs()),
        None => msg::opening().into(),
    };
    ui.text(
        Text::new(time, rect(c.x, c.y + 62.0, c.w, 24.0), tk::TEXT_L)
            .center()
            .color(ui.theme.text2),
    );
    let w = button_width(ui, msg::stop());
    button(
        ui,
        "lend",
        rect(
            c.x + (c.w - w) / 2.0,
            c.bottom() - tk::BUTTON_H,
            w,
            tk::BUTTON_H,
        ),
        msg::stop(),
        Action::StopSession,
        msg::stop_timer_desc(),
        false,
    );
    meta.default_key = Some("lend".into());
}
