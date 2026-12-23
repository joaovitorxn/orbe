//! Entrada (login) e Inicio.

use super::backdrop::sphere;
use super::chrome::FOOT;
use super::{Meta, ease};
use crate::action::{Action, View};
use crate::app::{App, UPDATE};
use crate::cover;
use crate::geom::{Rect, rect};
use crate::i18n::strings as msg;
use crate::images::{FRAME, PICTURE, SCREEN_MARGIN, SCREEN_W};
use crate::layout;
use crate::library::{self, Filter};
use crate::nav::Kind;
use crate::settings::Clock;
use crate::tokens as tk;
use crate::ui::Shape;
use crate::ui::widgets::{Tab, button, button_width, gel, inner, selection, tab, title, window};
use crate::ui::{Face, ImgKey, Op, Style, Text, Ui, rgb, white};
use crate::volume::Channel;

pub fn login(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let col1 = ((ui.w - 853.0) / 2.0 + 200.0).max(150.0);
    let member_w = 440.0f32.min(ui.w - col1 - 24.0);
    let x2 = (col1 + 80.0).min(ui.w - member_w - 10.0);
    let top = ((ui.h - FOOT - 230.0) / 2.0).max(4.0);
    let member_top = top + 64.0;
    let intro = app.anim.login_intro;
    let (base_op, base_dy) = (
        ui.frame.layers.last().map_or(1.0, |l| l.opacity),
        ui.frame.layers.last().map_or(0.0, |l| l.dy),
    );

    // Marca.
    let p = ease(intro, 0.1, 0.45);
    ui.layer(base_op * p, 0.0, base_dy - 24.0 * (1.0 - p));
    let tw = ui.measure("ORBE", 44.0, Face::Extra, 0.14);
    // O espacamento depois do ultimo E nao conta para o centro.
    let mx = x2 + (member_w - (50.0 + 12.0 + tw - 44.0 * 0.14)) / 2.0;
    ui.vector("haze", rect(mx - 40.0, top - 30.0, tw + 140.0, 104.0));
    ui.vector("logo", rect(mx, top - 1.0, 50.0, 50.0));
    let brand = rect(mx + 62.0, top, tw + 10.0, 44.0);
    let deep = ui.theme.deep;
    ui.text(
        Text::new("ORBE", brand, 44.0)
            .spacing(0.14)
            .color(white())
            .drop(2.0, deep),
    );

    // Abas.
    let tabs = [
        ("lg:entrar", msg::enter(), Action::Enter, msg::enter_desc()),
        (
            "lg:ajustes",
            msg::settings(),
            Action::LoginSettings,
            msg::open_settings_desc(),
        ),
        (
            "lg:som",
            if Channel::ALL.iter().any(|c| c.audible(&app.settings)) {
                msg::sound_on()
            } else {
                msg::sound_off()
            },
            Action::ToggleMute,
            msg::sound_toggle_desc(),
        ),
    ];
    for (i, (key, label, action, desc)) in tabs.into_iter().enumerate() {
        let p = ease(intro, 0.2 + i as f32 * 0.06, tk::T_SLOW);
        ui.layer(base_op * p, -60.0 * (1.0 - p), base_dy);
        let back = i == 2;
        let y = member_top + 10.0 + i as f32 * 34.0 + if back { 8.0 } else { 0.0 };
        let r = if back {
            rect(col1 - 140.0, y, 140.0, 30.0)
        } else {
            rect(0.0, y, col1, 30.0)
        };
        let selected = app.flash.as_ref().is_some_and(|f| f.0 == key);
        tab(
            ui,
            r,
            Tab {
                key,
                label,
                action,
                desc,
                selected,
                back,
                login: true,
            },
        );
    }
    meta.default_key = Some("lg:entrar".into());

    // Dados do membro. Com a faixa aberta nao ha janela por baixo dela.
    let covered = app.band.as_ref().map_or(0.0, |b| {
        (b.started.elapsed().as_secs_f32() / tk::T_MID).min(1.0)
    });
    if covered >= 1.0 {
        return;
    }
    let p = ease(intro, 0.3, 0.45) * (1.0 - covered);
    ui.layer(base_op * p, 0.0, base_dy + 30.0 * (1.0 - p));
    let counts = app.last_counts;
    let w = rect(
        x2,
        member_top,
        member_w,
        if counts.is_some() { 152.0 } else { 140.0 },
    );
    window(ui, w);
    let c = inner(w);
    title(ui, c, msg::member_data(), None);
    let avatar = rect(c.x + 5.0, c.y + 42.0, 80.0, 80.0);
    let th = ui.theme;
    ui.quad(avatar.inset(-1.5), Style::solid(th.card_edge).radius(15.5));
    ui.quad(avatar, Style::solid(white()).radius(14.0));
    ui.avatar(app.settings.avatar, avatar.inset(3.0), 11.0);
    let tx = avatar.right() + 20.0;
    let name = rect(tx, c.y + 46.0, c.right() - tx, 30.0);
    ui.text(Text::new(app.settings.shown_name().to_string(), name, tk::TEXT_XL).fit());
    if let Some((launchers, games)) = counts {
        let labels = [msg::launchers(), msg::games()];
        // A coluna dos numeros comeca depois da etiqueta mais larga.
        let gap = labels
            .iter()
            .map(|l| ui.measure(l, tk::TEXT_M, Face::Bold, 0.02) + 12.0)
            .fold(97.0f32, f32::max);
        for (i, (label, value)) in [(labels[0], launchers), (labels[1], games)]
            .into_iter()
            .enumerate()
        {
            let y = c.y + 80.0 + i as f32 * 22.0;
            ui.text(
                Text::new(label, rect(tx, y, gap - 7.0, 22.0), tk::TEXT_M)
                    .color(th.text2)
                    .face(Face::Bold),
            );
            ui.text(Text::new(
                value.to_string(),
                rect(tx + gap, y, 120.0, 22.0),
                tk::TEXT_M,
            ));
        }
    }
}

pub fn home(app: &App, ui: &mut Ui, meta: &mut Meta) {
    let m = layout::home(ui.w, ui.h, app.strip_amount());
    let intro = app.anim.home_intro;
    let (op, dy) = (
        ui.frame.layers.last().map_or(1.0, |l| l.opacity),
        ui.frame.layers.last().map_or(0.0, |l| l.dy),
    );

    // Esfera, por tras de tudo.
    ui.layer(op, 0.0, dy);
    let (cx, cy, radius) = m.sphere;
    sphere(ui, cx, cy, radius, app.clock);

    let p = ease(intro, 0.14, tk::T_SLOW);
    ui.layer(op * p, 0.0, dy - 20.0 * (1.0 - p));
    // Sem avisos a faixa sai, a subir, e o resto toma o lugar.
    let open = app.strip_amount();
    if open > 0.0 {
        ui.layer(
            op * p * open,
            0.0,
            dy - 20.0 * (1.0 - p) - 14.0 * (1.0 - open),
        );
        ticker(app, ui);
    }
    meta.default_key = Some("nav:biblioteca".into());

    let p = ease(intro, 0.22, tk::T_SLOW);
    ui.layer(op * p, -60.0 * (1.0 - p), dy);
    plate(ui, m.plate.0, m.plate.1);

    let p = ease(intro, 0.3, tk::T_SLOW);
    ui.layer(op * p, 60.0 * (1.0 - p), dy);
    if app.all_hidden() {
        let w = rect(m.hero.x, m.hero.y + 20.0, m.hero.w, 110.0);
        window(ui, w);
        super::library::all_hidden(ui, w.inset(10.0));
        return;
    }
    if app.entries.is_empty() && !app.scanning {
        meta.default_key = Some("empty:add".into());
    }
    hero(app, ui, &m);

    let p = ease(intro, 0.42, tk::T_SLOW);
    ui.layer(op * p, 0.0, dy + 40.0 * (1.0 - p));
    banner(app, ui, m.banner);
}

fn nbtn(ui: &mut Ui, key: &str, r: Rect, action: Action, desc: &str) {
    let th = ui.theme;
    ui.quad(
        r,
        gel(&th)
            .radius(r.w / 2.0)
            .border(tk::B_CONTROL, th.button_rim),
    );
    ui.hit(
        key,
        Shape::pill(r).halo().reach(2.0),
        action,
        desc,
        Kind::Other,
    );
}

fn ticker(app: &App, ui: &mut Ui) {
    let w = (ui.w - 16.0).min(1100.0);
    let r = rect((ui.w - w) / 2.0, 56.0, w, 26.0);
    let th = ui.theme;
    ui.quad(
        r,
        Style::vertical(&[(0.0, th.plate[0]), (1.0, th.plate[1])])
            .radius(r.h / 2.0)
            .border(tk::B_CONTROL, th.frame),
    );
    // Metal escovado: fios finos (invisiveis no claro).
    if th.brush.a > 0.0 {
        let mut y = r.y + 4.0;
        while y < r.bottom() - 3.0 {
            ui.fill(rect(r.x + 8.0, y, r.w - 16.0, 1.0 / ui.logical), th.brush);
            y += 3.0;
        }
    }
    // A fechar-se ja nao ha aviso nenhum: so a faixa vazia.
    let Some(notice) = app.shown_notice() else {
        return;
    };
    let side = tk::BALL_S;
    let next = rect(r.x + 6.0, r.y + 2.0, side, side);
    nbtn(ui, "tknext", next, Action::Tick, msg::next_notice_desc());
    ui.svg("down", next.inset(5.0), white());

    let mut x = next.right() + 8.0;
    if let Some(l) = notice.launcher {
        ui.launcher(l, rect(x, r.y + 3.0, tk::ICON_S, tk::ICON_S));
        x += tk::ICON_S + tk::GAP;
    }
    let close = rect(r.right() - side - 6.0, r.y + 2.0, side, side);
    let info = rect(close.x - side - tk::GAP, close.y, side, side);
    let body = rect(x, r.y, info.x - tk::GAP - x, r.h);
    let lit = body.pad(-4.0, 2.0, 0.0, 2.0);
    if ui.focused("tktext") {
        ui.quad(lit, selection(&th).radius(lit.h / 2.0));
    }
    ui.text(Text::new(notice.text.clone(), body, tk::TEXT_S).fit());
    // O aviso da versao nova abre logo a sua janela.
    let (open, desc) = if notice.id.starts_with(UPDATE) {
        (Action::Update, msg::see_update_desc())
    } else {
        (Action::Notices, msg::see_notices_desc())
    };
    ui.hit(
        "tktext",
        Shape::round(lit, lit.h / 2.0).reach(2.0),
        open.clone(),
        desc,
        Kind::Other,
    );
    nbtn(ui, "tkinfo", info, open, desc);
    ui.text(Text::new("i", info, tk::TEXT_S).color(white()).center());
    let dismiss = Action::Dismiss(notice.id);
    nbtn(ui, "tkx", close, dismiss, msg::dismiss_desc());
    ui.svg("close", close.inset(3.0), white());
}

fn plate(ui: &mut Ui, x: f32, y: f32) {
    let items = [
        (
            msg::library(),
            Action::Library(Filter::All),
            msg::open_library_desc(),
        ),
        (
            msg::launchers(),
            Action::Go(View::Launchers),
            msg::open_launchers_desc(),
        ),
        (
            msg::settings(),
            Action::Go(View::Ajustes),
            msg::open_settings_desc(),
        ),
        (msg::quit(), Action::Quit, msg::quit_desc()),
    ];
    // As linhas comecam por baixo do orbe.
    const FIRST: f32 = 20.0;
    let r = rect(x, y, 190.0, FIRST + tk::ROW * items.len() as f32 + tk::GAP);
    let th = ui.theme;
    ui.quad(
        r.inset(-1.0),
        tk::shadow_piece(
            Style::solid(if th.dark { th.deep } else { th.frame }).radius(tk::R_PIECE + 1.0),
        ),
    );
    ui.quad(
        r,
        Style::solid(th.menu)
            .radius(tk::R_PIECE)
            .border(tk::B_PIECE, th.menu_edge),
    );
    for (i, (label, action, desc)) in items.into_iter().enumerate() {
        let row = rect(
            r.x + 10.0,
            r.y + FIRST + i as f32 * tk::ROW,
            r.w - 20.0,
            tk::ROW,
        );
        // A chave nao depende do idioma, para o foco ficar ao troca-lo.
        let key = match action {
            Action::Library(_) => format!("nav:{}", View::Biblioteca.id()),
            Action::Go(view) => format!("nav:{}", view.id()),
            _ => "nav:sair".into(),
        };
        if ui.focused(&key) {
            ui.quad(row, selection(&th).radius(tk::ROW / 2.0));
        }
        ui.text(Text::new(label, row.pad(20.0, 0.0, 20.0, 0.0), tk::TEXT_M));
        ui.hit(
            key,
            Shape::round(row, tk::ROW / 2.0).inside(),
            action,
            desc,
            Kind::Nav,
        );
    }
    let orb = rect(x - 16.0, y - 14.0, 32.0, 32.0);
    ui.vector("orb", orb);
    ui.hit(
        "nav:orb",
        Shape::pill(orb).halo().reach(1.0),
        Action::Go(View::Inicio),
        msg::back_home_desc(),
        Kind::Other,
    );
}

/// A moldura em trapezio com a imagem do jogo, a `width` pixeis de ecra. Sem
/// jogos, a capa do Orbe na cor do tema.
pub fn hero_key(entry: Option<&library::Entry>, tint: gpui::Rgba, width: u32) -> ImgKey {
    let src = entry.map_or_else(
        || cover::tinted(cover::blank(""), tint),
        |e| cover::big(e.game(), tint),
    );
    ImgKey::Tapered {
        src: Some(src),
        w: width,
    }
}

fn hero(app: &App, ui: &mut Ui, m: &layout::Home) {
    let shot = m.hero;
    let s = shot.w / SCREEN_W;
    let entry = app.hero.as_deref().and_then(|k| app.entry(k));
    let width = ui.device(shot.w);
    let draw = |ui: &mut Ui, e: Option<&library::Entry>| {
        // A moldura esta sempre la; a imagem feita assenta por cima dela.
        let corners = |pts: [(f32, f32); 6], r: Rect| {
            pts.map(|(x, y)| (r.x + x * r.w, r.y + y * r.h)).to_vec()
        };
        ui.op(Op::Poly(corners(FRAME, shot), rgb(0xc9d1de)));
        ui.op(Op::Poly(
            corners(PICTURE, shot.inset(5.0 * s)),
            rgb(0x14224a),
        ));
        let tint = ui.theme.button[1];
        ui.image(
            hero_key(e, tint, width),
            shot.inset(-SCREEN_MARGIN * s),
            0.0,
        );
        let empty = if app.scanning {
            msg::looking_games()
        } else {
            msg::no_games()
        };
        let name = e.map_or_else(|| empty.to_string(), |e| e.name.clone());
        // Longe da moldura, mesmo quando o nome e comprido.
        let b = rect(
            shot.x + 36.0 * s,
            shot.bottom() - 42.0 * s,
            shot.w - 72.0 * s,
            32.0 * s,
        );
        let size = (28.0 * b.w / ui.measure(&name, 28.0, Face::Extra, 0.02).max(1.0))
            .min((28.0 * s).max(tk::TEXT_M))
            .max(tk::TEXT_S);
        ui.text(Text::new(name, b, size).center().outline());
    };
    draw(ui, entry);
    // A imagem anterior a desvanecer.
    if let Some((old, at)) = &app.anim.hero {
        let t = at.elapsed().as_secs_f32() / tk::T_SLOW;
        if t < 1.0
            && let Some(old) = app.entry(old)
        {
            let (op, dx, dy) = ui
                .frame
                .layers
                .last()
                .map_or((1.0, 0.0, 0.0), |l| (l.opacity, l.dx, l.dy));
            ui.layer(op * (1.0 - t), dx, dy);
            draw(ui, Some(old));
            ui.layer(op, dx, dy);
        }
    }
    let strip = rect(
        shot.cx() - m.strip / 2.0,
        shot.bottom() - 1.0,
        m.strip,
        36.0,
    );
    let Some(entry) = entry else {
        if app.entries.is_empty() && !app.scanning {
            strip_quad(ui, strip);
            let w = button_width(ui, msg::add_game());
            button(
                ui,
                "empty:add",
                rect(
                    strip.cx() - w / 2.0,
                    strip.cy() - tk::BUTTON_H / 2.0,
                    w,
                    tk::BUTTON_H,
                ),
                msg::add_game(),
                Action::AddGame,
                msg::add_game_desc(),
                false,
            );
        }
        return;
    };
    let key = entry.key.clone();
    // O ecra e um trapezio: o contorno segue-lhe os lados.
    let screen = FRAME.map(|(x, y)| (shot.x + x * shot.w, shot.y + y * shot.h));
    ui.hit(
        "hero",
        Shape::poly(shot, screen.to_vec()).halo().reach(4.0),
        Action::Details(key.clone()),
        msg::see_details(&entry.name),
        Kind::Other,
    );

    let th = ui.theme;
    strip_quad(ui, strip);
    let mut bx = strip.x + 10.0;
    for i in library::recent(&app.entries, 3) {
        let e = &app.entries[i];
        let fkey = format!("feat:{}", e.key);
        let r = rect(bx, strip.cy() - tk::BALL_S / 2.0, tk::BALL_S, tk::BALL_S);
        let pressed = e.key == key;
        let seen = if pressed { r.inset(-2.0) } else { r };
        if pressed {
            ui.quad(r.inset(-2.0), Style::solid(th.button_rim).radius(13.0));
            ui.quad(r, Style::solid(th.pick).radius(11.0));
        } else {
            ui.quad(
                r,
                gel(&th).radius(11.0).border(tk::B_CONTROL, th.button_rim),
            );
        }
        let c = if pressed { th.tab_focus_text } else { white() };
        ui.op(Op::Poly(
            vec![
                (r.cx() - 5.0, r.cy() + 3.0),
                (r.cx(), r.cy() - 5.0),
                (r.cx() + 5.0, r.cy() + 3.0),
            ],
            c,
        ));
        ui.hit(
            fkey,
            Shape::pill(seen).halo(),
            Action::Feature(e.key.clone()),
            msg::feature(&e.name),
            Kind::Other,
        );
        ui.reach(3.0);
        bx += tk::BALL_S + 6.0;
    }
    let groove = rect(bx, strip.y + 3.0, strip.right() - 10.0 - bx, 30.0);
    ui.quad(groove, Style::solid(th.groove).radius(groove.h / 2.0));
    let play_w = button_width(ui, msg::play());
    let play = rect(
        groove.right() - play_w - 2.0,
        groove.y + 2.0,
        play_w,
        tk::BUTTON_H,
    );
    let desc = match entry.launcher() {
        orbe_core::LauncherId::Added => msg::play_added_desc().to_string(),
        l => msg::play_by(crate::i18n::launcher(l, orbe_core::Phrase::By)),
    };
    button(
        ui,
        "playhero",
        play,
        msg::play(),
        Action::Play(key),
        &desc,
        app.playing.is_some(),
    );
    ui.reach(3.0);

    if !m.last_line {
        return;
    }
    let last = match entry.last_played {
        Some(t) => {
            let l = crate::sys::local_from_unix(t);
            let time = l.time(app.settings.clock == Clock::H12);
            msg::last_session(l.date(), time)
        }
        None => msg::no_session().into(),
    };
    // Ao meio da faixa de botoes, como ela.
    let line = rect(strip.cx() - 150.0, strip.bottom() + 3.0, 300.0, 18.0);
    ui.text(Text::new(last, line, tk::TEXT_S).center().outline());
}

/// A faixa de botoes por baixo do destaque.
fn strip_quad(ui: &mut Ui, strip: Rect) {
    let th = ui.theme;
    let r = tk::R_PIECE;
    ui.quad(
        strip,
        Style::vertical(&[(0.0, th.strip[0]), (1.0, th.strip[1])])
            .corners(0.0, 0.0, r, r)
            .border(tk::B_CONTROL, th.frame),
    );
}

fn banner(app: &App, ui: &mut Ui, r: Rect) {
    let Some(i) = library::banner(&app.entries) else {
        return;
    };
    let e = &app.entries[i];
    let th = ui.theme;
    ui.quad(
        r.inset(-1.5),
        tk::shadow_piece(
            Style::solid(if th.dark { th.deep } else { th.frame }).radius(tk::R_PIECE),
        ),
    );
    ui.quad(r, Style::solid(th.banner_frame).radius(tk::R_PIECE - 1.5));
    let img = r.inset(tk::B_WINDOW);
    let radius = tk::R_PIECE - 1.5 - tk::B_WINDOW;
    ui.quad(img, Style::solid(rgb(0x14224a)).radius(radius));
    let key = ImgKey::Art {
        src: cover::big(e.game(), th.button[1]),
        w: ui.device(img.w),
        h: ui.device(img.h),
    };
    ui.image(key, img, radius);
    // Como o nome do destaque: encolhe e, se ainda nao couber, leva reticencias.
    let area = img.pad(12.0, 0.0, 12.0, 0.0);
    let size = (34.0 * area.w / ui.measure(&e.name, 34.0, Face::Extra, 0.02).max(1.0))
        .min(34.0f32.min(img.h * 0.55))
        .max(tk::TEXT_L);
    ui.text(Text::new(e.name.clone(), area, size).center().outline());
    ui.hit(
        "banner",
        Shape::round(r.inset(-1.5), tk::R_PIECE).halo().reach(2.0),
        Action::Details(e.key.clone()),
        msg::see_details(&e.name),
        Kind::Other,
    );
}
