//! Monta o quadro inteiro a partir do estado. Medidas em unidades do palco 853x480,
//! tiradas do mockup (`index.html`).

pub mod backdrop;
mod band;
mod chrome;
mod dialogs;
mod home;
mod library;
mod osk;
pub mod panels;
mod settings;
mod setup;

use std::time::Instant;

#[cfg(test)]
pub use chrome::hint_ctx;

use crate::action::{Hub, View};
use crate::app::{App, Screen};
use crate::geom::Rect;
use crate::intro;
use crate::tokens as tk;
use crate::ui::{ImgKey, Ui};

#[derive(Default)]
pub struct Meta {
    /// Alvo a focar quando o atual desaparece.
    pub default_key: Option<String>,
    pub scroll_max: f32,
    /// A rolagem desenhada (parada num principio de linha) e onde pode parar.
    pub scroll: Option<f32>,
    pub stops: Vec<f32>,
    /// A vista acaba numa linha que se esbate: ha mais por baixo.
    pub faded: bool,
    /// Abas que rolam: (parte visivel, rolagem maxima, rolagem atual).
    pub tabs: Option<(Rect, f32, f32)>,
    /// Camadas do ecra atual (para o dissolver na troca).
    pub view: (usize, usize),
    /// Configuracao inicial: a janela no sitio final, o seu conteudo e o campo.
    pub win: Rect,
    pub content: (usize, usize),
    pub field: Rect,
    /// Camadas do fundo.
    pub backdrop: (usize, usize),
}

/// As imagens que a configuracao pode vir a pedir, a `px` pixeis por unidade.
pub fn setup_images(px: f32) -> Vec<ImgKey> {
    setup::images(px)
}

/// A imagem do destaque do Inicio, com o ecra a `width` unidades.
pub fn hero_image(app: &App, width: f32, px: f32) -> Option<ImgKey> {
    let entry = app.hero.as_deref().and_then(|k| app.entry(k))?;
    let width = (width * px).round().max(1.0) as u32;
    Some(home::hero_key(Some(entry), app.theme().button[1], width))
}

/// 0..1 com desaceleracao, a partir de `since` + `delay`.
pub fn ease(since: Option<Instant>, delay: f32, duration: f32) -> f32 {
    let Some(since) = since else { return 1.0 };
    let t = ((since.elapsed().as_secs_f32() - delay) / duration).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn build(app: &App, ui: &mut Ui) -> Meta {
    let mut meta = Meta::default();
    let login = app.screen == Screen::Login;
    backdrop::draw(app, ui);
    meta.backdrop = (0, ui.frame.layers.len());
    if let Some((layers, at)) = &app.intro.cover {
        let t = (at.elapsed().as_secs_f32() / tk::T_SLOW).min(1.0);
        for l in layers {
            let mut l = l.clone();
            l.opacity *= 1.0 - t;
            ui.frame.layers.push(l);
        }
    }

    if app.screen == Screen::Main {
        chrome::top(app, ui);
    }
    // Na abertura as barras chegam com a janela.
    let open = app.intro.opening_t();
    let bars = if app.screen == Screen::Setup && open < intro::OPENING {
        intro::span(open, 1.1, 0.25)
    } else {
        1.0
    };
    ui.layer(bars, 0.0, 0.0);
    chrome::footer(app, ui);

    // O ecra que sai.
    if let Some((layers, at)) = &app.anim.ghost {
        let t = (at.elapsed().as_secs_f32() / tk::T_FAST).min(1.0);
        for l in layers {
            let mut l = l.clone();
            l.opacity *= 1.0 - t;
            if app.anim.dir == 0.0 {
                l.dy -= 10.0 * t;
            } else {
                l.dx -= app.anim.dir * 16.0 * t;
            }
            ui.frame.layers.push(l);
        }
    }

    let enter = ease(app.anim.view, 0.0, tk::T_MID);
    let start = ui.frame.layers.len();
    if app.anim.dir == 0.0 {
        ui.layer(enter, 0.0, 10.0 * (1.0 - enter));
    } else {
        ui.layer(enter, app.anim.dir * 16.0 * (1.0 - enter), 0.0);
    }
    if app.screen == Screen::Setup {
        setup::draw(app, ui, &mut meta);
    } else {
        match (login, app.view) {
            (true, _) => home::login(app, ui, &mut meta),
            (false, View::Inicio) => home::home(app, ui, &mut meta),
            (false, View::Biblioteca) => library::draw(app, ui, &mut meta),
            (false, View::Launchers) => panels::launchers(app, ui, &mut meta),
            (false, View::Ajustes) => settings::draw(app, ui, &mut meta),
        }
    }
    meta.view = (start, ui.frame.layers.len());

    if let Some((layers, at)) = &app.anim.leave_login {
        let t = (at.elapsed().as_secs_f32() / tk::T_SLOW).min(1.0);
        for l in layers {
            let mut l = l.clone();
            l.opacity *= 1.0 - t;
            ui.frame.layers.push(l);
        }
    }
    chrome::title_flash(app, ui);

    if app.playing.as_ref().is_some_and(|p| p.shown) {
        dialogs::playing(app, ui, &mut meta);
    }
    if app.dialog.is_some() {
        dialogs::draw(app, ui, &mut meta);
    }
    if app.osk.is_some() {
        osk::draw(app, ui, &mut meta);
    }
    // Na busca o seletor fica por cima do veu: e uma seccao, nao uma janela qualquer.
    if app.screen == Screen::Main && app.hub() == Hub::Search && app.dialog.is_some() {
        ui.layer(1.0, 0.0, 0.0);
        chrome::sections(app, ui);
    }
    band::draw(app, ui, &mut meta);
    if app.screen == Screen::Setup {
        setup::dots(app, ui);
    }
    ui.layer(bars, 0.0, 0.0);
    chrome::sound(app, ui);
    let from = ui.frame.layers.len();
    chrome::commands_bar(app, ui);
    for l in &mut ui.frame.layers[from..] {
        l.opacity *= bars;
    }
    chrome::toast(app, ui);
    // Depois de tudo: o deslizante do som nunca e tapado.
    ui.layer(bars, 0.0, 0.0);
    chrome::volume_slider(app, ui);
    meta
}
