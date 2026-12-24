//! Os ecras montados sem janela, com as larguras da fonte a serio, para verificar o
//! que so se via a olho: foco, rolagem, a moldura do conteudo e o rodape.

use std::sync::OnceLock;
use std::time::Duration;

use orbe_core::LauncherId;
use orbe_core::update::{Release, UpdateError, Version};
use ttf_parser::Face as Font;

use crate::action::{Action, Section, View};
use crate::app::{Anim, App, BandKind, Dialog, Screen};
use crate::autostart;
use crate::commands::{self, Cmd, Confirm};
use crate::data::{Persist, Source};
use crate::geom::Rect;
use crate::i18n::{self, Lang, strings as msg};
use crate::layout;
use crate::library::Filter;
use crate::nav::Dir;
use crate::screens::{self, Meta, hint_ctx};
use crate::settings::{Motion, Row, rows};
use crate::setup::{Setup, Step};
use crate::tokens as tk;
use crate::ui::{Face, Hit, Op, Ui, widgets};

/// As areas em unidades: 100%, 125%, o minimo (150%) e um ecra grande.
const AREAS: [(f32, f32); 4] = [
    (853.3, 480.0),
    (682.7, 384.0),
    (600.0, 340.0),
    (1066.7, 600.0),
];

/// A largura de um texto com a fonte do programa; o que ela nao tem (japones,
/// coreano, chines) conta um quadrado por caractere.
fn measure(s: &str, size: f32, face: Face, spacing: f32) -> f32 {
    static FONTS: OnceLock<[Font<'static>; 2]> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let load = |bytes| Font::parse(bytes, 0).expect("fonte");
        [
            load(include_bytes!("../assets/fonts/MPLUSRounded1c-Bold.ttf")),
            load(include_bytes!(
                "../assets/fonts/MPLUSRounded1c-ExtraBold.ttf"
            )),
        ]
    });
    let font = &fonts[usize::from(face == Face::Extra)];
    let em = f32::from(font.units_per_em());
    s.chars()
        .map(|c| {
            let advance = font
                .glyph_index(c)
                .filter(|_| c < '\u{2e80}')
                .and_then(|g| font.glyph_hor_advance(g))
                .map_or(1.0, |a| f32::from(a) / em);
            (advance + spacing) * size
        })
        .sum()
}

fn program(fake: usize) -> App {
    let source = Source::Demo {
        fake,
        session_secs: 30,
    };
    let registry = Box::new(autostart::Fake::default());
    let mut app = App::assemble(source, Persist::demo(), true, registry, None);
    app.settings.animation = Motion::Off;
    app.anim = Anim::default();
    app.screen = Screen::Main;
    app
}

struct Shot {
    meta: Meta,
    texts: Vec<(String, f32, Rect)>,
    /// As caixas desenhadas.
    quads: Vec<Rect>,
    /// Onde ficaram as dicas do rodape.
    bar: Vec<Rect>,
}

/// Um quadro, como `view.rs` o monta.
fn render(app: &mut App, (w, h): (f32, f32)) -> Shot {
    let build = |app: &App| {
        let focus = app.focus.clone();
        let mut ui = Ui::new(w, h, 1.875, &focus, app.theme(), &measure);
        ui.keys = true;
        let meta = screens::build(app, &mut ui);
        (ui.frame, meta)
    };
    let (mut frame, mut meta) = build(app);
    if !frame.hits.iter().any(|h| h.key == app.focus) {
        let next = meta
            .default_key
            .clone()
            .filter(|d| frame.hits.iter().any(|h| &h.key == d))
            .or_else(|| frame.hits.first().map(|h| h.key.clone()));
        if let Some(next) = next {
            app.focus = next;
            (frame, meta) = build(app);
        }
    }
    app.keep_scroll(&mut meta);
    app.default_key.clone_from(&meta.default_key);
    let texts = frame
        .layers
        .iter()
        .flat_map(|l| &l.ops)
        .filter_map(|op| match op {
            Op::Text(t) => Some((t.s.to_string(), t.size, t.r)),
            _ => None,
        })
        .collect();
    app.hits = frame.hits;
    let bar = frame.bar.iter().map(|b| b.0).collect();
    let quads = frame
        .layers
        .iter()
        .flat_map(|l| &l.ops)
        .filter_map(|op| match op {
            Op::Quad(r, _) => Some(*r),
            _ => None,
        })
        .collect();
    Shot {
        meta,
        texts,
        bar,
        quads,
    }
}

#[derive(Debug, Clone, Copy)]
enum Place {
    Login,
    Home,
    EmptyHome,
    List,
    Covers,
    EmptyLibrary,
    Search,
    Launchers,
    Launcher,
    Settings(Section),
    Details,
    Quit,
    Reset,
    Notices,
    AddGame,
    Rename,
    Name,
    Setup(Step),
    /// Com uma versao nova achada.
    HomeUpdate,
    SettingsUpdate,
    NoticesUpdate,
    Update,
    UpdateByHand,
    Downloading,
    Installing,
}

fn places() -> Vec<Place> {
    let mut all = vec![
        Place::Login,
        Place::Home,
        Place::EmptyHome,
        Place::List,
        Place::Covers,
        Place::EmptyLibrary,
        Place::Search,
        Place::Launchers,
        Place::Launcher,
    ];
    all.extend(Section::ALL.map(Place::Settings));
    all.extend([
        Place::Details,
        Place::Quit,
        Place::Reset,
        Place::Notices,
        Place::AddGame,
        Place::Rename,
        Place::Name,
    ]);
    let steps = [
        Step::Language,
        Step::Name,
        Step::Avatar,
        Step::Theme,
        Step::Closing,
        Step::Launchers,
    ];
    all.extend(steps.map(Place::Setup));
    all.extend([
        Place::HomeUpdate,
        Place::SettingsUpdate,
        Place::NoticesUpdate,
        Place::Update,
        Place::UpdateByHand,
        Place::Downloading,
        Place::Installing,
    ]);
    all
}

/// Uma versao nova achada.
fn found(app: &mut App) {
    app.update.found = Some(Release::sample(Version(9, 9, 9), 1000));
}

fn open(place: Place, fake: usize) -> App {
    let mut app = program(fake);
    let first = app.entries.first().map(|e| e.key.clone()).expect("jogos");
    let empty = |app: &mut App| {
        app.found.clear();
        app.added.clear();
        app.rebuild();
        app.hero = None;
    };
    // As janelas abrem-se por cima da biblioteca.
    if matches!(
        place,
        Place::Details
            | Place::Quit
            | Place::Reset
            | Place::Notices
            | Place::AddGame
            | Place::Rename
            | Place::Name
            | Place::NoticesUpdate
            | Place::Update
            | Place::UpdateByHand
    ) {
        app.view = View::Biblioteca;
    }
    match place {
        Place::Login => app.screen = Screen::Login,
        Place::Home => app.view = View::Inicio,
        Place::EmptyHome => empty(&mut app),
        Place::List => app.view = View::Biblioteca,
        Place::Covers => {
            app.view = View::Biblioteca;
            app.settings.grid = true;
        }
        Place::EmptyLibrary => {
            empty(&mut app);
            app.view = View::Biblioteca;
        }
        Place::Search => {
            app.view = View::Biblioteca;
            let search = Dialog::Search {
                previous: String::new(),
                filter: Filter::All,
                from: View::Biblioteca,
            };
            app.open_dialog(search, true);
        }
        Place::Launchers => app.view = View::Launchers,
        Place::Launcher => {
            app.view = View::Launchers;
            app.launcher_detail = Some(LauncherId::Steam);
        }
        Place::Settings(section) => {
            app.view = View::Ajustes;
            app.section = section;
        }
        Place::Details => app.open_dialog(Dialog::Details(first), true),
        Place::Quit => app.open_dialog(Dialog::Quit, true),
        Place::Reset => app.open_dialog(Dialog::Reset, true),
        Place::Notices => app.open_dialog(Dialog::Notices, true),
        Place::AddGame => app.open_form(None),
        Place::Rename => app.open_dialog(Dialog::Rename(first), true),
        Place::Name => app.open_dialog(Dialog::Name, true),
        Place::HomeUpdate => {
            found(&mut app);
            app.view = View::Inicio;
        }
        Place::SettingsUpdate => {
            found(&mut app);
            app.view = View::Ajustes;
            app.section = Section::Geral;
        }
        Place::NoticesUpdate => {
            found(&mut app);
            app.open_dialog(Dialog::Notices, true);
        }
        Place::Update => {
            found(&mut app);
            app.open_dialog(Dialog::Update, true);
        }
        Place::UpdateByHand => app.open_dialog(Dialog::UpdateByHand, true),
        Place::Downloading | Place::Installing => {
            found(&mut app);
            app.view = View::Ajustes;
            app.open_band(BandKind::Download, Vec::new(), Duration::ZERO);
            app.update.set_received(450);
            if matches!(place, Place::Installing)
                && let Some(b) = &mut app.band
            {
                b.kind = BandKind::Install;
            }
        }
        Place::Setup(step) => {
            app.screen = Screen::Setup;
            let mut setup = Setup::new(&app.settings, false);
            setup.step = step;
            setup.library = Some(app.source.scan());
            app.setup = Some(setup);
        }
    }
    app.anim = Anim::default();
    app.focus.clear();
    app
}

fn hit<'a>(app: &'a App, key: &str) -> &'a Hit {
    app.hits.iter().find(|h| h.key == key).expect("alvo")
}

/// O alvo com o foco esta inteiro dentro da lista que rola.
fn assert_in_view(app: &App, at: &str) {
    let Some(h) = app.focused_hit() else {
        panic!("{at}: sem foco ({})", app.focus);
    };
    if let Some((_, view)) = h.scroll {
        assert!(
            h.r.y >= view.y - 0.5 && h.r.bottom() <= view.bottom() + 0.5,
            "{at}: {} {:?} fora de {view:?}",
            h.key,
            h.r
        );
    }
}

#[test]
fn keyboard_walks_every_settings_row_and_keeps_it_in_view() {
    for area in AREAS {
        for section in Section::ALL {
            let at = format!("{section:?} {area:?}");
            let mut app = open(Place::Settings(section), 0);
            app.focus = format!("tab:{}", section.id());
            render(&mut app, area);
            let rows: Vec<String> = app
                .hits
                .iter()
                .map(|h| h.key.clone())
                .filter(|k| k.starts_with("set:") || k.starts_with("kb:"))
                .collect();
            let mut seen = Vec::new();
            app.move_focus(Dir::Right);
            render(&mut app, area);
            // Ate ao topo, e depois para baixo ate ao fim.
            for dir in [Dir::Up, Dir::Down, Dir::Up] {
                for _ in 0..80 {
                    let before = app.focus.clone();
                    app.move_focus(dir);
                    render(&mut app, area);
                    if app.focus == before {
                        break;
                    }
                    assert_in_view(&app, &at);
                    seen.push(app.focus.clone());
                }
            }
            for row in &rows {
                assert!(seen.contains(row), "{at}: nunca se chega a {row}");
            }
            // De volta ao topo, o titulo do primeiro grupo tambem se ve.
            if let Some(h) = app.focused_hit()
                && let Some((_, view)) = h.scroll
            {
                assert!(h.r.y - h.lead >= view.y - 0.5, "{at}: titulo escondido");
            }
        }
    }
}

#[test]
fn the_content_window_never_moves_between_sections() {
    for area in AREAS {
        let frame = layout::content(area.0, area.1);
        let mut sections = vec![
            Place::List,
            Place::Covers,
            Place::Search,
            Place::Launchers,
            Place::Launcher,
        ];
        sections.extend(Section::ALL.map(Place::Settings));
        for place in sections {
            let mut app = open(place, 0);
            let shot = render(&mut app, area);
            assert_eq!(shot.meta.win, frame, "{place:?} {area:?}");
        }
    }
}

#[test]
fn setup_window_and_buttons_stay_put() {
    for area in AREAS {
        let mut seen: Vec<(Rect, f32)> = Vec::new();
        for place in places() {
            if let Place::Setup(_) = place {
                let mut app = open(place, 0);
                let shot = render(&mut app, area);
                let forward = app
                    .hits
                    .iter()
                    .find(|h| h.key == "setup:next")
                    .expect("avancar");
                seen.push((shot.meta.win, forward.r.y));
            }
        }
        assert!(seen.windows(2).all(|p| p[0] == p[1]), "{area:?} {seen:?}");
    }
}

#[test]
fn the_focus_ring_stays_on_screen_and_off_the_neighbours() {
    let mut bad = Vec::new();
    for area in AREAS {
        for place in places() {
            let mut app = open(place, 0);
            render(&mut app, area);
            let visible = |h: &Hit, r: Rect| h.scroll.map_or(r, |(_, v)| r.intersect(&v));
            for a in &app.hits {
                let ring = a.shape.ringed();
                let own = a.shape.r;
                if a.scroll.is_none()
                    && (own.x < -0.5
                        || own.y < -0.5
                        || own.right() > area.0 + 0.5
                        || own.bottom() > area.1 + 0.5)
                    && !matches!(place, Place::Login)
                {
                    bad.push(format!("{place:?} {area:?} {} fora: {own:?}", a.key));
                }
                // O que esta por fora da forma.
                let ring = match a.scroll {
                    Some((_, v)) => ring.intersect(&v.inset(-a.shape.reach)),
                    None => ring,
                };
                for b in &app.hits {
                    let other = visible(b, b.shape.r).inset(0.8);
                    let nested = holds(a.shape.r, b.shape.r) || holds(b.shape.r, a.shape.r);
                    if a.key == b.key || nested || other.is_empty() {
                        continue;
                    }
                    if !ring.intersect(&other).is_empty() {
                        bad.push(format!("{place:?} {area:?}: {} sobre {}", a.key, b.key));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
}

fn holds(a: Rect, b: Rect) -> bool {
    a.x <= b.x + 0.5
        && a.y <= b.y + 0.5
        && a.right() >= b.right() - 0.5
        && a.bottom() >= b.bottom() - 0.5
}

#[test]
fn lists_never_rest_on_a_cut_row() {
    let mut scrolled = 0;
    for area in AREAS {
        for place in places() {
            for asked in [0.0, 13.0, 61.0, 250.0, 100_000.0] {
                let mut app = open(place, 200);
                render(&mut app, area);
                app.scroll = asked;
                let shot = render(&mut app, area);
                scrolled += usize::from(shot.meta.scroll_max > 0.0);
                for h in &app.hits {
                    let Some((_, view)) = h.scroll else { continue };
                    let out = h.r.bottom() <= view.y + 0.5 || h.r.y >= view.bottom() - 0.5;
                    // Debaixo do esbatido pode ficar um bocado; no topo, nunca.
                    let whole = h.r.y >= view.y - 0.5
                        && (shot.meta.faded || h.r.bottom() <= view.bottom() + 0.5);
                    assert!(
                        out || whole,
                        "{place:?} {area:?} em {asked}: {} {:?} cortado por {view:?}",
                        h.key,
                        h.r
                    );
                }
            }
        }
    }
    assert!(scrolled > 50, "{scrolled}");
}

fn plain(s: &str) -> String {
    s.trim_end_matches(['.', '。']).to_lowercase()
}

/// A frase desenhada no rodape.
fn sentence(shot: &Shot, h: f32) -> Option<&str> {
    shot.texts
        .iter()
        .find(|t| t.2.y == h - layout::FOOT && t.1 == tk::TEXT_M)
        .map(|t| t.0.as_str())
}

#[test]
fn footer_sentences_fit_in_every_language() {
    let mut bad = Vec::new();
    for lang in Lang::ALL {
        for area in &AREAS[..2] {
            for place in places() {
                let mut app = open(place, 0);
                i18n::set_lang(lang);
                render(&mut app, *area);
                let keys: Vec<String> = app.hits.iter().map(|h| h.key.clone()).collect();
                for key in keys {
                    app.focus.clone_from(&key);
                    let shot = render(&mut app, *area);
                    let h = hit(&app, &key);
                    let desc = h.desc.clone();
                    let drawn = sentence(&shot, area.1);
                    assert!(!drawn.is_some_and(|s| s.ends_with('…')), "{drawn:?}");
                    if desc.is_empty() || drawn == Some(desc.as_str()) {
                        continue;
                    }
                    let short = match h.action {
                        Action::Details(_) => Some(msg::see_details_short()),
                        Action::Feature(_) => Some(msg::feature_short()),
                        _ => None,
                    };
                    if drawn.is_some() && drawn == short {
                        continue;
                    }
                    let hints = commands::hints(&hint_ctx(&app, &app.hits, &key));
                    let said = h.label.is_some_and(|l| plain(l) == plain(&desc))
                        || hints.iter().any(|x| plain(x.word) == plain(&desc));
                    if !said {
                        bad.push(format!("{lang:?} {:.0} {place:?} {key}: {desc}", area.0));
                    }
                }
            }
        }
    }
    bad.sort();
    bad.dedup_by_key(|b| b.split_once(": ").map(|x| x.1.to_string()));
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn the_toast_stays_in_the_footer_and_covers_nothing() {
    for area in AREAS {
        for lang in Lang::ALL {
            for place in places() {
                let at = format!("{place:?} {lang:?} {area:?}");
                let mut app = open(place, 0);
                i18n::set_lang(lang);
                let text = msg::scale_toast(150);
                app.show_toast(text.clone());
                let shot = render(&mut app, area);
                let (_, _, r) = shot
                    .texts
                    .iter()
                    .rfind(|t| t.0 == text)
                    .unwrap_or_else(|| panic!("{at}: sem toast"));
                let top = area.1 - layout::FOOT;
                assert!(r.y >= top && r.bottom() <= area.1, "{at}: {r:?}");
                for h in &app.hits {
                    // Do que rola so conta a parte que se ve.
                    let seen = h.scroll.map_or(h.r, |(_, view)| h.r.intersect(&view));
                    assert!(seen.intersect(r).is_empty(), "{at}: {} {r:?}", h.key);
                }
                for b in &shot.bar {
                    assert!(b.right() <= r.x + 0.5, "{at}: dica sob o toast");
                }
            }
        }
    }
    i18n::set_lang(Lang::Pt);
}

#[test]
fn hints_use_the_words_written_on_the_buttons() {
    let mut checked = 0;
    for lang in Lang::ALL {
        for place in places() {
            let mut app = open(place, 0);
            i18n::set_lang(lang);
            render(&mut app, AREAS[0]);
            let keys: Vec<(String, Option<&str>)> = app
                .hits
                .iter()
                .filter(|h| !h.disabled)
                .map(|h| (h.key.clone(), h.label))
                .collect();
            for (key, label) in keys {
                app.focus.clone_from(&key);
                render(&mut app, AREAS[0]);
                let ctx = hint_ctx(&app, &app.hits, &key);
                let hints = commands::hints(&ctx);
                let word = |cmd| hints.iter().find(|h| h.cmd == cmd).map(|h| h.word);
                let at = format!("{lang:?} {place:?} {key}");
                if let (Some(label), Some(said)) = (label, word(Cmd::Confirm))
                    && commands::confirm(&ctx) == Confirm::Activate
                {
                    assert_eq!(said, label, "{at}");
                    checked += 1;
                }
                if let (Some(label), Some(said)) = (ctx.cancel, word(Cmd::Back))
                    && app.dialog.is_some()
                    && app.field_text().0.is_empty()
                {
                    assert_eq!(said, label, "{at}");
                    checked += 1;
                }
                // Nada de "Seccao" com uma janela por cima (a busca e uma seccao).
                if !matches!(app.dialog, None | Some(Dialog::Search { .. })) {
                    assert_eq!(word(Cmd::Section), None, "{at}");
                }
                let mut words: Vec<&str> = hints.iter().map(|h| h.word).collect();
                words.sort_unstable();
                words.dedup();
                assert_eq!(words.len(), hints.len(), "{at}: repetidas {hints:?}");
            }
        }
    }
    assert!(checked > 100, "{checked}");
}

#[test]
fn text_and_buttons_use_the_tokens() {
    let mut bad = Vec::new();
    for place in places() {
        // Estes tem a marca, o nome do destaque e o banner, a escala do espaco.
        if matches!(
            place,
            Place::Login | Place::Home | Place::EmptyHome | Place::HomeUpdate | Place::Setup(_)
        ) {
            continue;
        }
        let mut app = open(place, 0);
        let shot = render(&mut app, AREAS[0]);
        for (s, size, _) in shot.texts {
            if !tk::TEXT_SCALE.contains(&size) {
                bad.push(format!("{place:?}: \"{s}\" a {size}"));
            }
        }
        for h in &app.hits {
            let button =
                h.label.is_some() && !h.key.starts_with("vol") && !h.key.starts_with("set:");
            if button && h.r.h != tk::BUTTON_H && h.r.h != tk::BUTTON_ROW_H {
                bad.push(format!("{place:?}: botao {} com {}", h.key, h.r.h));
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A area de cada escala da interface, de 80% a 150%.
const SCALES: [(f32, f32); 6] = [
    (1066.7, 600.0),
    (948.1, 533.3),
    (853.3, 480.0),
    (775.8, 436.4),
    (682.7, 384.0),
    (600.0, 340.0),
];

#[test]
fn no_more_than_a_row_stays_blank_while_more_rows_wait() {
    for area in SCALES {
        for section in Section::ALL {
            let mut app = open(Place::Settings(section), 0);
            let first = render(&mut app, area);
            // A 100% (e abaixo) a seccao Visual ve-se toda.
            if section == Section::Visual && area.1 >= 480.0 {
                assert_eq!(first.meta.scroll_max, 0.0, "{area:?}");
            }
            for stop in app.scroll_stops.clone() {
                app.scroll = stop;
                let shot = render(&mut app, area);
                if stop >= shot.meta.scroll_max - 0.5 || shot.meta.faded {
                    continue;
                }
                let view = app
                    .hits
                    .iter()
                    .find_map(|h| h.scroll.filter(|s| s.0 == 3))
                    .expect("folha")
                    .1;
                let floor = widgets::inner(shot.meta.win).bottom();
                assert!(
                    floor - view.bottom() <= tk::ROW + 0.01,
                    "{section:?} {area:?} em {stop}: sobram {}",
                    floor - view.bottom()
                );
            }
        }
        // Nas listas de linha certa sobra sempre menos do que uma linha.
        let lists = [
            (Place::Launchers, 4, tk::ROW_BIG),
            (Place::List, 1, tk::ROW_DENSE),
            (Place::Setup(Step::Launchers), 5, tk::ROW_BIG),
        ];
        for (place, id, row) in lists {
            let mut app = open(place, 40);
            let shot = render(&mut app, area);
            if shot.meta.scroll_max == 0.0 {
                continue;
            }
            let view = app
                .hits
                .iter()
                .find_map(|h| h.scroll.filter(|s| s.0 == id))
                .expect("lista")
                .1;
            // No assistente, o chao sao os botoes, com a sua folga.
            let floor = match place {
                Place::Setup(_) => hit(&app, "setup:next").r.y - 12.0,
                _ => widgets::inner(shot.meta.win).bottom(),
            };
            // Na biblioteca, a faixa dos recentes (37 e a folga) tambem e chao.
            let strip = app.hits.iter().any(|h| h.key.starts_with("rec:"));
            let floor = if matches!(place, Place::List) && strip {
                floor - 44.0
            } else {
                floor
            };
            assert!(
                floor - view.bottom() < row,
                "{place:?} {area:?}: sobram {}",
                floor - view.bottom()
            );
        }
    }
}

#[test]
fn settings_names_keep_their_distance_from_the_controls() {
    let mut checked = 0;
    for lang in Lang::ALL {
        for area in SCALES {
            for section in Section::ALL {
                let mut app = open(Place::Settings(section), 0);
                i18n::set_lang(lang);
                render(&mut app, area);
                for stop in app.scroll_stops.clone() {
                    app.scroll = stop;
                    let shot = render(&mut app, area);
                    for row in rows(section) {
                        let Row::Set(setting) = row else { continue };
                        let name = setting.text().0;
                        let key = format!("set:{setting:?}");
                        let Some(line) = app.hits.iter().find(|h| h.key == key) else {
                            continue;
                        };
                        let Some((_, size, r)) = shot.texts.iter().find(|t| {
                            t.0 == name && (t.2.y - line.r.y).abs() < 0.5 && t.2.x < line.r.x + 11.0
                        }) else {
                            continue;
                        };
                        // Uma linha fora da vista calha na altura do rodape.
                        let seen = line.scroll.is_none_or(|(_, v)| {
                            line.r.y >= v.y - 0.5 && line.r.y + tk::ROW <= v.bottom() + 0.5
                        });
                        if !seen {
                            continue;
                        }
                        let at = format!("{lang:?} {area:?} {name}");
                        // Inteiro e no tamanho normal: nao foi preciso encolher.
                        let wide = measure(name, *size, Face::Extra, 0.02);
                        assert!(wide <= r.w + 0.01, "{at}: {wide} em {}", r.w);
                        checked += 1;
                        // O que se desenha na linha a direita do nome.
                        let control = shot
                            .quads
                            .iter()
                            .filter(|q| q.y >= line.r.y && q.bottom() <= line.r.y + tk::ROW)
                            .filter(|q| q.x > r.x + 1.0 && q.w < 200.0)
                            .map(|q| q.x)
                            .fold(f32::MAX, f32::min);
                        assert!(
                            control - (r.x + wide) >= 10.0 - 0.01,
                            "{at}: a {} do controle",
                            control - (r.x + wide)
                        );
                    }
                }
            }
        }
    }
    i18n::set_lang(Lang::Pt);
    assert!(checked > 1000, "{checked}");
}

#[test]
fn a_settings_block_is_never_left_without_its_name() {
    for area in SCALES {
        for section in [Section::Geral, Section::Visual] {
            let mut app = open(Place::Settings(section), 0);
            render(&mut app, area);
            let mut stops = app.scroll_stops.clone();
            stops.push(100_000.0);
            for stop in stops {
                app.scroll = stop;
                render(&mut app, area);
                let blocks: Vec<&Hit> = app
                    .hits
                    .iter()
                    .filter(|h| h.key.starts_with("av:") || h.key == "set:Tint")
                    .collect();
                for h in &blocks {
                    let Some((_, view)) = h.scroll else { continue };
                    if h.r.intersect(&view).is_empty() {
                        continue;
                    }
                    // Se algo do bloco se ve, o seu principio (o nome) tambem.
                    let top = blocks
                        .iter()
                        .filter(|o| o.key[..3] == h.key[..3])
                        .map(|o| o.r.y)
                        .fold(f32::MAX, f32::min);
                    let name = if h.key == "set:Tint" { 0.0 } else { tk::ROW };
                    assert!(
                        // (a moldura do escolhido sai 3 para fora)
                        top - name >= view.y - 3.5,
                        "{section:?} {area:?} em {stop}: {} sem o nome",
                        h.key
                    );
                }
            }
        }
    }
}

#[test]
fn the_update_notice_leads_to_a_dialog_that_installs_only_on_request() {
    let mut app = open(Place::HomeUpdate, 0);
    let area = AREAS[0];
    render(&mut app, area);
    // O aviso esta na faixa e abre a janela.
    assert_eq!(app.shown_notice().expect("aviso").id, "update:9.9.9");
    assert_eq!(hit(&app, "tktext").action, Action::Update);
    assert_eq!(hit(&app, "tkinfo").action, Action::Update);
    app.ask_update();
    render(&mut app, area);
    assert_eq!(app.dialog, Some(Dialog::Update));
    // Um Enter sem mexer no foco nao instala.
    assert_eq!(app.focus, "dlg:nao");
    assert_eq!(hit(&app, "dlg:sim").action, Action::Confirm);
    // Com a seta chega-se ao "Atualizar", e de volta.
    app.move_focus(Dir::Left);
    assert_eq!(app.focus, "dlg:sim");
    app.move_focus(Dir::Right);
    assert_eq!(app.focus, "dlg:nao");
    app.back();
    assert_eq!(app.dialog, None);
}

#[test]
fn a_dismissed_version_leaves_the_notices_but_settings_still_offer_it() {
    let mut app = open(Place::NoticesUpdate, 0);
    let area = AREAS[0];
    render(&mut app, area);
    assert_eq!(hit(&app, "ntup").action, Action::Update);
    app.dismiss(vec!["update:9.9.9".into()]);
    assert!(app.notices().iter().all(|n| !n.id.starts_with("update:")));
    // A mesma versao, outra vez achada, continua dispensada; a seguinte nao.
    app.checked(Ok(Some(Release::sample(Version(9, 9, 9), 1000))));
    assert!(app.notices().iter().all(|n| !n.id.starts_with("update:")));
    app.checked(Ok(Some(Release::sample(Version(10, 0, 0), 1000))));
    assert_eq!(app.notices()[0].id, "update:10.0.0");
    // Pedida nos ajustes, abre a janela.
    app.close_dialog();
    app.view = View::Ajustes;
    render(&mut app, area);
    app.check_answer(Ok(Some(Release::sample(Version(9, 9, 9), 1000))));
    assert_eq!(app.dialog, Some(Dialog::Update));
}

#[test]
fn a_check_asked_for_says_what_it_found_and_an_automatic_one_is_silent() {
    for lang in Lang::ALL {
        i18n::set_lang(lang);
        let mut app = open(Place::Settings(Section::Geral), 0);
        i18n::set_lang(lang);
        app.checked(Err(UpdateError::Offline("x".into())));
        app.checked(Ok(None));
        assert_eq!(
            (app.dialog.clone(), app.toast.clone().map(|t| t.0)),
            (None, None)
        );
        for (answer, word) in [
            (Ok(None), msg::up_to_date()),
            (Err(UpdateError::Offline("x".into())), msg::no_connection()),
            (Err(UpdateError::Server(403)), msg::check_failed()),
        ] {
            app.check_answer(answer);
            assert_eq!(app.dialog, Some(Dialog::Message(word.into())), "{lang:?}");
            app.close_dialog();
        }
        // Ja noutro ecra: so no rodape.
        app.view = View::Biblioteca;
        app.check_answer(Ok(None));
        assert_eq!(app.dialog, None);
        assert_eq!(
            app.toast.take().map(|t| t.0),
            Some(msg::up_to_date().to_string())
        );
    }
}

#[test]
fn the_download_can_be_cancelled_and_the_swap_cannot() {
    for area in AREAS {
        let mut app = open(Place::Downloading, 0);
        render(&mut app, area);
        assert_eq!(app.focus, "bcancel");
        assert!((app.band_progress() - 0.45).abs() < 0.001);
        app.back();
        assert!(app.band.is_none());

        let mut app = open(Place::Installing, 0);
        render(&mut app, area);
        assert!(app.hits.iter().all(|h| h.key != "bcancel"));
        app.back();
        assert!(app.band.is_some());
        let hints = commands::hints(&hint_ctx(&app, &app.hits, &app.focus));
        // Os botoes de som ficam; o que nao pode haver e um "Cancelar".
        assert!(hints.iter().all(|h| h.cmd != Cmd::Back), "{hints:?}");
    }
}

#[test]
fn the_version_row_offers_the_check_and_stays_on_the_sheet() {
    for lang in Lang::ALL {
        for area in AREAS {
            let mut app = open(Place::Settings(Section::Geral), 0);
            i18n::set_lang(lang);
            app.focus = "set:versao".into();
            app.reveal_pending = true;
            render(&mut app, area);
            app.reveal();
            let shot = render(&mut app, area);
            let h = hit(&app, "set:versao");
            assert_eq!(h.action, Action::CheckUpdate);
            assert_eq!(h.label, Some(msg::check_update()));
            let button = shot
                .texts
                .iter()
                .find(|t| {
                    t.0.starts_with(msg::check_update().chars().next().unwrap())
                        && t.2.y >= h.r.y - 2.0
                        && t.2.bottom() <= h.r.bottom() + 2.0
                        && t.2.x > h.r.x + 100.0
                })
                .unwrap_or_else(|| panic!("{lang:?} {area:?}: sem botao"));
            assert!(button.2.right() <= h.r.right() + 0.5, "{lang:?} {area:?}");
        }
    }
}

#[test]
fn nothing_is_looked_for_on_its_own_without_the_settings() {
    let mut app = open(Place::Home, 0);
    app.update.endpoint = Some(orbe_core::update::Endpoint::github());
    // Como o programa fica quando a base de dados nao abre.
    assert!(!app.update.automatic && app.settings.check_updates);
    assert!(!app.wants_check());
    app.update.automatic = true;
    assert!(app.wants_check());
    app.settings.check_updates = false;
    assert!(!app.wants_check());
}

/// Avanca a configuracao ate ao passo pedido.
fn walk(app: &mut App, to: Step) {
    for _ in Step::ALL {
        if app.setup.as_ref().is_some_and(|s| s.step == to) {
            return;
        }
        app.setup_next();
    }
    panic!("nao se chegou a {to:?}");
}

fn step_of(app: &App) -> Option<Step> {
    app.setup.as_ref().map(|s| s.step)
}

#[test]
fn the_closing_step_comes_between_theme_and_scan_and_cancel_keeps_nothing() {
    let mut app = program(0);
    app.settings.close_to_tray = false;
    app.setup_replay();
    walk(&mut app, Step::Theme);
    app.setup_next();
    assert_eq!(step_of(&app), Some(Step::Closing));
    assert_eq!(app.focus, "cl:quit");
    let shot = render(&mut app, AREAS[0]);
    assert_eq!(shot.meta.default_key.as_deref(), Some("cl:quit"));
    let selected = |app: &App, key: &str| app.hits.iter().any(|h| h.key == key && h.selected);
    assert!(selected(&app, "cl:quit") && !selected(&app, "cl:tray"));
    // Com setas passa-se de uma para a outra.
    app.move_focus(Dir::Left);
    assert_eq!(app.focus, "cl:tray");
    app.move_focus(Dir::Right);
    assert_eq!(app.focus, "cl:quit");

    app.setup.as_mut().unwrap().close_to_tray = true;
    app.back();
    assert_eq!(step_of(&app), Some(Step::Theme));
    app.setup_next();
    // A escolha do rascunho fica ao voltar atras.
    assert_eq!(app.focus, "cl:tray");
    app.setup_next();
    assert_eq!(step_of(&app), Some(Step::Scan));
    walk_back(&mut app);
    assert!(app.setup.is_none());
    assert!(!app.settings.close_to_tray);
}

/// "Voltar" ate sair de uma repeticao.
fn walk_back(app: &mut App) {
    if let Some(s) = &mut app.setup
        && s.step == Step::Scan
    {
        s.step = Step::Closing;
    }
    for _ in Step::ALL {
        app.back();
    }
}

#[test]
fn with_launchers_already_read_the_closing_step_leads_to_them_and_the_end_saves() {
    let mut app = program(0);
    app.setup_replay();
    app.setup.as_mut().unwrap().library = Some(app.source.scan());
    walk(&mut app, Step::Closing);
    app.setup_next();
    assert_eq!(step_of(&app), Some(Step::Launchers));
    app.back();
    assert_eq!(step_of(&app), Some(Step::Closing));
    app.setup.as_mut().unwrap().close_to_tray = false;
    walk(&mut app, Step::Launchers);
    assert!(app.settings.close_to_tray);
    app.setup_next();
    assert!(app.setup.is_none());
    assert!(!app.settings.close_to_tray);
    assert_eq!(app.persist.setting("close_to_tray").as_deref(), Some("0"));
}

#[test]
fn the_first_setup_closes_as_before_and_a_replay_follows_the_setting() {
    let mut app = program(0);
    assert!(app.keeps_in_tray());
    app.setup = Some(Setup::new(&app.settings, false));
    assert!(!app.keeps_in_tray());
    app.setup = Some(Setup::new(&app.settings, true));
    assert!(app.keeps_in_tray());
    app.setup = None;
    app.settings.close_to_tray = false;
    assert!(!app.keeps_in_tray());
}
