//! Orbe: lancador de jogos para Windows ao estilo do PlayOnline Viewer.
//!
//! Opcoes: `--demo` (biblioteca inventada, nada e aberto), `--fake N` (mais N jogos na
//! demonstracao), `--demo-session S`, `--db FICHEIRO`, `--size LxA`, `--mudo`,
//! `--minimizado` (arranque com o Windows), `--after-update` e `--update-failed` (postas pela atualizacao),
//! `--script FICHEIRO` (so em debug ou com a funcionalidade `script`; sem ela nao arranca),
//! `--monitor secondary` (janela de teste, em qualquer compilacao: nasce no outro monitor,
//! sem foco; sem um segundo monitor nao arranca).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod action;
mod app;
mod audio;
mod autostart;
mod brands;
#[cfg(test)]
mod checks;
mod commands;
mod cover;
mod data;
mod emblem;
mod form;
mod fx;
mod geom;
mod i18n;
mod images;
mod input;
mod instance;
mod intro;
mod layout;
mod library;
mod nav;
mod oscursor;
mod osk;
mod pad;
mod pointer;
mod screens;
#[cfg(any(debug_assertions, feature = "script"))]
mod script;
mod settings;
mod setup;
mod slider;
mod sys;
mod theme;
mod times;
mod titlebar;
mod tokens;
mod tray;
mod ui;
mod update;
mod vector;
mod view;
mod volume;

use orbe_core::update::Confirm;
use std::borrow::Cow;
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Bounds, TitlebarOptions, WindowAppearance, WindowBounds, WindowOptions, px, size};

use app::App;
use data::{Persist, Source};

struct Options {
    demo: bool,
    fake: usize,
    session: u64,
    db: Option<PathBuf>,
    size: (f32, f32),
    muted: bool,
    script: Option<PathBuf>,
    minimized: bool,
    /// Nome da instancia unica para testes.
    instance: Option<String>,
    /// Testes: abrir fora do monitor principal.
    aside: bool,
    /// Testes: fingir este idioma do Windows.
    locale: Option<String>,
    /// Arrancado por uma atualizacao: espera que o anterior saia.
    after_update: Option<String>,
    update_failed: bool,
    /// So tem efeito em debug e nos roteiros.
    update_test: Option<String>,
}

fn options() -> Options {
    let mut o = Options {
        demo: false,
        fake: 0,
        session: 20,
        db: None,
        // Os 720 dos ecras mais a barra de titulo.
        size: (1280.0, 747.0),
        muted: false,
        script: None,
        minimized: false,
        instance: None,
        aside: false,
        locale: None,
        after_update: None,
        update_failed: false,
        update_test: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--demo" => o.demo = true,
            "--fake" => o.fake = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--demo-session" => {
                o.session = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(o.session)
            }
            "--db" => o.db = args.next().map(PathBuf::from),
            "--size" => {
                if let Some((w, h)) = args.next().as_deref().and_then(|v| v.split_once('x'))
                    && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
                {
                    o.size = (w, h);
                }
            }
            "--mudo" => o.muted = true,
            "--instance" => o.instance = args.next(),
            "--locale" => o.locale = args.next(),
            "--after-update" => o.after_update = args.next(),
            "--update-failed" => o.update_failed = true,
            "--update-test" if cfg!(any(debug_assertions, feature = "script")) => {
                o.update_test = args.next()
            }
            "--monitor" => o.aside = args.next().as_deref() == Some("secondary"),
            autostart::FLAG => o.minimized = true,
            "--script" => o.script = args.next().map(PathBuf::from),
            _ => eprintln!("opção desconhecida: {a}"),
        }
    }
    o
}

fn dark_apps(window: &gpui::Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Traz o que ficou do nome antigo: a base de dados e o arranque com o Windows.
fn import_old_data(default_db: bool) {
    if default_db
        && let Some(base) = orbe_core::Store::data_base()
        && let Err(e) = orbe_core::import_legacy(&base)
    {
        log::error!("dados anteriores não copiados: {e}");
    }
    let moved = std::env::current_exe()
        .map_err(|e| e.to_string())
        .and_then(|exe| {
            autostart::migrate(
                &autostart::Registry::old_run_key(),
                &autostart::Registry::run_key(),
                &exe,
                std::path::Path::is_file,
            )
        });
    if let Err(e) = moved {
        log::warn!("arranque com o Windows: {e}");
    }
}

struct Log;

impl log::Log for Log {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            eprintln!("{}: {}", r.level(), r.args());
        }
    }
    fn flush(&self) {}
}

fn main() {
    if log::set_logger(&Log).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let o = options();
    // Uma atualizacao: o anterior espera escondido que este confirme.
    let confirm = o.after_update.as_deref().and_then(Confirm::open);
    #[cfg(any(debug_assertions, feature = "script"))]
    if let Some(how) = &o.update_test
        && confirm.is_none()
    {
        update::test_start(how, None);
    }
    // Um roteiro que este executavel nao sabe correr deixava uma janela aberta.
    if o.script.is_some() && !cfg!(any(debug_assertions, feature = "script")) {
        eprintln!("--script pede um executavel com a funcionalidade `script`");
        std::process::exit(2);
    }
    let source = if o.demo {
        Source::Demo {
            fake: o.fake,
            session_secs: o.session,
        }
    } else {
        Source::Real
    };
    // So o programa verdadeiro e unico; demonstracao e testes pedem um nome a parte.
    let name = o
        .instance
        .clone()
        .or_else(|| (!o.demo && o.script.is_none()).then(|| instance::NAME.into()));
    let single = match name.as_deref() {
        // O anterior ainda guarda o nome, para ninguem mais entrar entretanto.
        Some(n) if confirm.is_some() => Some(instance::adopt(n)),
        Some(n) => match instance::claim(n, !o.minimized) {
            instance::Claim::Second => return,
            instance::Claim::First(guard) => Some(guard),
        },
        None => None,
    };
    // Fica ate o processo acabar: a janela e criada e o mutex continua.
    let single: Option<&'static instance::Guard> = single.map(|g| &*Box::leak(Box::new(g)));
    let real = !o.demo && o.script.is_none();
    if real {
        import_old_data(o.db.is_none());
    }
    let path =
        o.db.clone()
            .or_else(|| (!o.demo).then(orbe_core::Store::default_path).flatten());
    let opened = path.as_deref().map(Persist::open);
    // As capas escolhidas ficam ao lado da base de dados (nos testes, a deles).
    let covers = path
        .as_deref()
        .and_then(|p| p.parent())
        .map(|dir| dir.join("covers"));
    // O idioma fingido so existe nos testes roteirizados.
    if cfg!(any(debug_assertions, feature = "script"))
        && let Some(tag) = &o.locale
    {
        i18n::inject_system(tag);
    }
    let (persist, storage_problem) = match opened {
        Some(Ok(p)) => (p, None),
        Some(Err(e)) => {
            log::error!("base de dados: {e}");
            (Persist::memory(), Some(Some(e)))
        }
        None if o.demo => (Persist::demo(), None),
        None => (Persist::memory(), Some(None)),
    };
    // O novo que nao abre a base de dados sai sem confirmar: volta o anterior.
    if confirm.as_ref().is_some_and(Confirm::needs_database) && storage_problem.is_some() {
        std::process::exit(1);
    }
    #[cfg(any(debug_assertions, feature = "script"))]
    if let Some(how) = &o.update_test
        && confirm.is_some()
    {
        update::test_start(how, Some(&persist));
    }
    // Sem a base de dados nao se sabe se a procura foi desligada: nao se procura.
    let automatic = storage_problem.is_none();
    let database = path.filter(|_| automatic);
    // Antes de tudo o que grava: quem ja tinha dados fica em portugues.
    setup::remember_language(&persist);
    // Sem a base de dados nao se sabe se e a primeira vez: nao se pergunta.
    if storage_problem.is_some() {
        persist.set_setting(setup::DONE, "1");
    }
    let Options {
        size: (w, h),
        muted,
        script,
        minimized,
        demo,
        aside,
        update_failed,
        ..
    } = o;
    let scripted = script.is_some() && cfg!(any(debug_assertions, feature = "script"));
    let updates = update::endpoint(demo, script.is_some());

    gpui_platform::application().run(move |cx| {
        let fonts = vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/MPLUSRounded1c-Bold.ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/MPLUSRounded1c-ExtraBold.ttf").as_slice(),
            ),
        ];
        if let Err(e) = cx.text_system().add_fonts(fonts) {
            log::error!("tipos de letra: {e}");
        }
        // O cursor e nosso: o GPUI nao o esconde nem o repoe.
        cx.set_cursor_hide_mode(gpui::CursorHideMode::Never);
        // Nenhuma saida deixa o icone orfao na bandeja.
        cx.on_app_quit(|_| {
            tray::remove();
            async {}
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        // Janela de teste (`--monitor secondary` ou roteiro): nunca se ativa nem toca
        // no que e de quem usa o PC.
        let quiet = scripted || aside;
        let primary = cx.primary_display().map(|d| d.id());
        let secondary = aside
            .then(|| {
                let primary = primary?;
                cx.displays().into_iter().find(|d| d.id() != primary)
            })
            .flatten()
            .map(|d| d.id());
        // Fora do ecra principal ou nada.
        if aside && secondary.is_none() {
            eprintln!("--monitor secondary: nao ha um segundo monitor");
            cx.quit();
            return;
        }
        let mut options = WindowOptions {
            display_id: secondary,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                secondary,
                size(px(w), px(h)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("Orbe".into()),
                // A barra de titulo e a nossa (`titlebar`).
                appears_transparent: true,
                traffic_light_position: None,
            }),
            window_min_size: Some(size(px(640.0), px(388.0))),
            // As janelas de teste nao roubam o foco.
            focus: !quiet && !minimized,
            ..Default::default()
        };
        // A janela dos testes nao tem o foco: sem isto o GPUI limita-a a 30 quadros.
        if quiet {
            options.inactive_frame_interval = None;
        }
        let opened = cx.open_window(options, move |window, cx| {
            if let Some(hwnd) = sys::hwnd(window) {
                sys::set_icons(hwnd);
                if let Some(single) = &single {
                    single.mark(hwnd);
                }
            }
            // A demonstracao e os testes nunca tocam no registo.
            let registry: Box<dyn autostart::Autostart> = if demo || quiet {
                Box::new(autostart::Fake::default())
            } else {
                Box::new(autostart::Registry::run_key())
            };
            let view = cx.new(|cx| App::new(source, persist, muted, registry, cx));
            view.update(cx, |app, cx| {
                if let Some(covers) = covers {
                    app.covers = covers;
                }
                // Um teste nunca abre a janela de ficheiros no ecra de ninguem.
                if quiet {
                    app.picker = form::Picker::Scripted(Default::default());
                }
                app.forced_active = scripted;
                app.update.endpoint = updates;
                app.update.automatic = automatic;
                app.update.database = database;
                app.update.instance = single;
                app.update.confirming = confirm.is_some();
                app.update.failed = update_failed;
                // Um teste nunca abre o navegador de ninguem.
                app.update.may_open = !quiet;
                app.active = window.is_window_active();
                app.system_dark = dark_apps(window);
                app.focus_window(window, cx);
                // Fechar (botao, Alt+F4 ou barra de tarefas) pergunta como o "Sair".
                let asking = cx.weak_entity();
                window.on_window_should_close(cx, move |window, cx| {
                    asking
                        .update(cx, |app, cx| app.close_requested(window, cx))
                        .unwrap_or(true)
                });
                let redraws = titlebar::redraws();
                cx.spawn(async move |this, cx| {
                    while redraws.recv().await.is_ok() {
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                // "Automatico" segue o modo dos programas do Windows, na hora.
                cx.observe_window_appearance(window, |app, window, cx| {
                    app.set_system_dark(dark_apps(window));
                    // O GPUI repos a barra de titulo: dizer de novo.
                    app.title_dark = None;
                    cx.notify();
                })
                .detach();
                cx.observe_window_activation(window, |app, window, cx| {
                    app.active = window.is_window_active();
                    app.system_motion = sys::animations_enabled();
                    app.window_changed(window);
                    app.focus_window(window, cx);
                    app.start_heartbeat(window, cx);
                    cx.notify();
                })
                .detach();
                cx.observe_window_visibility(window, |app, _, window, cx| {
                    app.visible = window.is_visible();
                    app.window_changed(window);
                    app.start_heartbeat(window, cx);
                    cx.notify();
                })
                .detach();
                cx.observe_window_bounds(window, |_, _, cx| cx.notify())
                    .detach();
                app.start_heartbeat(window, cx);
                // O que se faz no icone da bandeja.
                let tray = tray::events();
                cx.spawn_in(window, async move |this, cx| {
                    while let Ok(event) = tray.recv().await {
                        if this
                            .update_in(cx, |app, window, cx| app.tray_event(event, window, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                if let Some(e) = storage_problem {
                    let reason = e
                        .as_ref()
                        .map_or_else(i18n::strings::no_data_folder, i18n::storage);
                    app.show_toast(i18n::strings::not_saved(reason));
                }

                // Nos testes o controle verdadeiro fica de fora.
                if !quiet {
                    let (tx, rx) = async_channel::bounded(16);
                    pad::start(tx, app.pad_config.clone());
                    cx.spawn_in(window, async move |this, cx| {
                        while let Ok(event) = rx.recv().await {
                            if this
                                .update_in(cx, |app, window, cx| app.pad(event, window, cx))
                                .is_err()
                            {
                                break;
                            }
                        }
                    })
                    .detach();
                }

                app.start(window, quiet, minimized, cx);
                if let Some(confirm) = confirm {
                    // Os pedidos feitos no primeiro quadro so correm no segundo,
                    // ja com a primeira imagem no ecra.
                    let app = cx.weak_entity();
                    window.on_next_frame(move |window, _| {
                        window.on_next_frame(move |_, cx| {
                            confirm.send();
                            let _ = app.update(cx, |app, cx| app.confirmed(cx));
                        });
                    });
                }
                #[cfg(any(debug_assertions, feature = "script"))]
                if let Some(path) = script {
                    script::run(path, window, cx);
                }
                #[cfg(not(any(debug_assertions, feature = "script")))]
                let _ = script;
            });
            view
        });
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                log::error!("janela: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
