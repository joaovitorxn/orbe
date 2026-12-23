//! Desenho de cada quadro: monta a lista, resolve imagens, poe a marca e pinta.

use std::ops::Range;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, ElementInputHandler, EntityInputHandler, ExternalPaths, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent,
    UTF16Selection, Window, canvas, div, point, px, size,
};

use crate::app::{App, Screen};
use crate::fx;
use crate::geom::rect;
use crate::images::{Lookup, decode, gutter, render_image};
use crate::input::{Mode, Moved};
use crate::layout;
use crate::oscursor;
use crate::pointer::{self, BOB};
use crate::screens::{self, backdrop};
use crate::setup::Step;
use crate::titlebar;
use crate::tokens as tk;
use crate::ui::{Face, ImgKey, Layer, Op, Style, Ui, focus, paint, rgba};
use crate::volume::Channel;

const GLIDE: f32 = 0.14;

/// Pixeis logicos por unidade do palco, com a escala escolhida (em %).
pub fn scale(window: &Window, percent: u8) -> f32 {
    let (w, h, _) = content(window, percent);
    layout::unit_scale(w, h, percent)
}

/// A area dos ecras, por baixo da barra de titulo: largura, altura e a altura da barra.
pub fn content(window: &Window, percent: u8) -> (f32, f32, f32) {
    let v = window.viewport_size();
    // Com a barra do Windows nao ha a nossa: a altura fica para os ecras.
    let none = window.is_fullscreen() || titlebar::native();
    let top = titlebar::strip(percent, window.scale_factor(), none);
    (f32::from(v.width), f32::from(v.height) - top, top)
}

impl App {
    fn update_mist(&mut self, window: &mut Window) {
        let (w, h, _) = content(window, self.settings.scale);
        let size = (
            (w / 9.0).clamp(1.0, 320.0) as u32,
            (h / 9.0).clamp(1.0, 200.0) as u32,
        );
        let color = self.theme().mist;
        let due = self.mist.image.is_none()
            || self.mist.color != Some(color)
            || self.mist.size != size
            || (self.clock - self.mist.at).abs() >= 0.045;
        if !due {
            return;
        }
        let image = render_image(gutter(&backdrop::mist(size.0, size.1, self.clock, color)));
        if let Some(old) = self.mist.image.replace(image)
            && let Err(e) = window.drop_image(old)
        {
            log::warn!("{e}");
        }
        self.mist.at = self.clock;
        self.mist.size = size;
        self.mist.color = Some(color);
        self.mist.serial += 1;
    }

    /// Na configuracao, o que se vai trocar ja esta feito antes de se pedir.
    fn prefetch(&mut self, window: &mut Window) {
        // Fora do Inicio (entrada e primeiro arranque) o destaque faz-se de antemao.
        if self.screen != Screen::Main {
            let (w, h, _) = content(window, self.settings.scale);
            let k = scale(window, self.settings.scale);
            let device = k * window.scale_factor();
            if let Some(key) =
                screens::hero_image(self, layout::home(w / k, h / k, 1.0).hero.w, device)
            {
                self.images.get(&key);
            }
        }
        let Some(s) = &self.setup else { return };
        if matches!(s.step, Step::Name | Step::Launchers) {
            return;
        }
        for key in screens::setup_images(scale(window, self.settings.scale) * window.scale_factor())
        {
            self.images.get(&key);
        }
    }

    fn resolve_images(&mut self, layers: &mut [Layer]) {
        for layer in layers {
            for op in &mut layer.ops {
                if let Op::Image {
                    key, data, failed, ..
                } = op
                    && data.is_none()
                    && !matches!(key, ImgKey::Mist(_))
                {
                    match self.images.show(key) {
                        Lookup::Ready(img) => *data = Some(img),
                        Lookup::Failed => *failed = true,
                        Lookup::Loading => {}
                    }
                }
            }
        }
    }

    fn load_images(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(key) = self.images.take_job() {
            let job = key.clone();
            let task = cx.background_spawn(async move { decode(&job).map(render_image) });
            cx.spawn(async move |this, cx| {
                let img = task.await;
                let _ = this.update(cx, |app, cx| {
                    app.images.running -= 1;
                    app.images.put(key, img);
                    cx.notify();
                });
            })
            .detach();
        }
        for img in self.images.evict() {
            if let Err(e) = window.drop_image(img) {
                log::warn!("{e}");
            }
        }
    }

    /// Guarda o que o ecra disse sobre a rolagem e as abas.
    pub(crate) fn keep_scroll(&mut self, meta: &mut screens::Meta) {
        self.scroll_max = meta.scroll_max;
        self.scroll = self.scroll.clamp(0.0, meta.scroll_max);
        self.scroll_drawn = meta.scroll.unwrap_or(self.scroll);
        self.scroll_stops = std::mem::take(&mut meta.stops);
        self.tab_view = meta.tabs;
    }

    /// Monta o quadro; repete se o alvo com foco desapareceu.
    fn compose(&mut self, window: &mut Window) -> (Vec<Layer>, f32) {
        let k = scale(window, self.settings.scale);
        let (w, h, _) = content(window, self.settings.scale);
        let (w, h) = (w / k, h / k);
        // Area nova (janela ou escala): o foco tem de continuar a vista.
        if self.area != (w, h) {
            self.area = (w, h);
            self.reveal_pending = true;
        }
        let device = k * window.scale_factor();
        let (mut frame, mut meta) = self.build(window, w, h, k, device);
        if !frame.hits.iter().any(|h| h.key == self.focus) {
            let next = meta
                .default_key
                .as_ref()
                .filter(|d| frame.hits.iter().any(|h| &h.key == *d))
                .cloned()
                // Os botoes de som nunca recebem o foco sozinhos.
                .or_else(|| {
                    let mut keys = frame.hits.iter().map(|h| &h.key);
                    keys.find(|k| Channel::from_key(k).is_none()).cloned()
                });
            if let Some(next) = next {
                self.focus = next;
                (frame, meta) = self.build(window, w, h, k, device);
            }
        }
        self.keep_scroll(&mut meta);
        self.hits = frame.hits;
        self.bar = frame.bar;
        self.popover = frame.popover;
        let top = content(window, self.settings.scale).2;
        self.caret = frame
            .caret
            .map(|c| rect(c.x * k, c.y * k + top, c.w * k, c.h * k));
        if !self.text_field() {
            self.marked = None;
        }
        if std::mem::take(&mut self.reveal_pending) {
            let before = (self.scroll, self.tab_scroll);
            self.reveal();
            if (self.scroll, self.tab_scroll) != before {
                (frame, meta) = self.build(window, w, h, k, device);
                self.keep_scroll(&mut meta);
                self.hits = frame.hits;
                self.bar = frame.bar;
                self.popover = frame.popover;
            }
        }
        self.default_key = meta.default_key;
        let mut layers = frame.layers;
        self.resolve_images(&mut layers);
        self.view_layers = layers[meta.view.0..meta.view.1].to_vec();
        if self.screen == Screen::Setup {
            self.intro.win = meta.win;
            self.intro.field = meta.field;
            self.intro.content = layers[meta.content.0..meta.content.1].to_vec();
        }
        if self.intro.entering && self.screen == Screen::Login {
            self.intro.backdrop = layers[meta.backdrop.0..meta.backdrop.1].to_vec();
        }
        if let Some(cursor) = self.focus_layer(w, h, k, device) {
            let mut cursor = [cursor];
            self.resolve_images(&mut cursor);
            layers.extend(cursor);
        }
        if let Some(ring) = self.ripple_layer(w, h, k, device) {
            layers.push(ring);
        }
        (layers, k)
    }

    /// A barra de titulo, em pixeis logicos; nada em ecra inteiro.
    fn strip_layer(&self, window: &Window, width: f32, top: f32) -> Vec<Layer> {
        if top <= 0.0 {
            return Vec::new();
        }
        let measure = |s: &str, size: f32, face: Face, spacing: f32| {
            paint::measure(window, s, size, face, spacing)
        };
        let mut ui = Ui::new(
            width,
            top,
            window.scale_factor(),
            "",
            self.theme(),
            &measure,
        );
        ui.logical = 1.0;
        titlebar::draw(
            &mut ui,
            titlebar::State {
                active: self.active || self.forced_active,
                maximized: window.is_maximized(),
                login: self.screen != Screen::Main,
                hovered: titlebar::hovered(),
                pressed: titlebar::pressed(),
            },
        );
        ui.frame.layers
    }

    /// O anel claro que se abre onde se clicou ou onde a marca tocou.
    fn ripple_layer(&self, w: f32, h: f32, k: f32, device: f32) -> Option<Layer> {
        let (x, y, at) = self.ripple?;
        let t = at.elapsed().as_secs_f32() / fx::RIPPLE;
        if t >= 1.0 || !self.motion() {
            return None;
        }
        let measure = |_: &str, _: f32, _: Face, _: f32| 0.0;
        let mut ui = Ui::new(w, h, device, "", self.theme(), &measure);
        ui.logical = k;
        let radius = 4.0 + 13.0 * (1.0 - (1.0 - t).powi(2));
        let fade = 1.0 - t * t;
        let r = rect(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
        // Um fio escuro por baixo para se ver nas janelas claras.
        ui.quad(
            r.inset(-0.8),
            Style::default()
                .radius(radius + 0.8)
                .border(3.6, rgba(0x2a6f97, 0.35 * fade)),
        );
        ui.quad(
            r,
            Style::default()
                .radius(radius)
                .border(2.0, rgba(0xdffbff, 0.95 * fade)),
        );
        ui.frame.layers.pop()
    }

    fn build(
        &self,
        window: &Window,
        w: f32,
        h: f32,
        k: f32,
        device: f32,
    ) -> (crate::ui::Frame, screens::Meta) {
        let measure = |s: &str, size: f32, face: Face, spacing: f32| {
            paint::measure(window, s, size, face, spacing)
        };
        let mut ui = Ui::new(w, h, device, &self.focus, self.theme(), &measure);
        ui.logical = k;
        ui.keys = self.mode() == Mode::Keyboard;
        let meta = screens::build(self, &mut ui);
        (ui.frame, meta)
    }

    /// Por cima de tudo: o contorno do foco no teclado; com o rato o aro branco, e
    /// com o comando o aro e a marca. O popover do som vai depois, ver `screens`.
    fn focus_layer(&mut self, w: f32, h: f32, k: f32, device: f32) -> Option<Layer> {
        // A meio de uma passagem o contorno chegava antes do que contorna.
        let scanning = self.screen == Screen::Setup && self.band.is_some();
        if self.intro.moving() || self.intro.cover.is_some() || scanning {
            self.marker.visible = false;
            return None;
        }
        let mode = self.mode();
        let shown = self.focused_hit().cloned().filter(|hit| {
            !hit.scroll
                .is_some_and(|(_, view)| hit.r.intersect(&view).is_empty())
        });
        if mode != Mode::Pad || shown.is_none() {
            // Ao voltar ao comando a marca aparece no sitio, sem deslizar.
            self.marker.visible = false;
        }
        let hit = shown?;
        let measure = |_: &str, _: f32, _: Face, _: f32| 0.0;
        let mut ui = Ui::new(w, h, device, "", self.theme(), &measure);
        ui.logical = k;
        if let Some((_, view)) = hit.scroll {
            ui.clip(view.inset(-hit.shape.reach.max(0.0)));
        }
        let stage = rect(0.0, 0.0, w, h);
        match mode {
            Mode::Keyboard => focus::outline(&mut ui, &hit.shape, stage),
            _ if hit.shape.halo => focus::halo(&mut ui, &hit.shape, stage),
            _ => {}
        }
        if hit.scroll.is_some() {
            ui.unclip();
        }
        match mode {
            Mode::Mouse | Mode::Keyboard => {}
            Mode::Pad => {
                // Numa linha com miniaturas por baixo a marca fica na faixa do nome.
                let mut r = hit.r;
                if !hit.picks.is_empty() {
                    r.h = r.h.min(28.0);
                }
                let spot = pointer::place(hit.kind, r, w, h);
                let now = Instant::now();
                let to = spot.tip;
                if !self.marker.visible || !self.motion() {
                    self.marker.from = to;
                    self.marker.to = to;
                    self.marker.since = now - std::time::Duration::from_secs(1);
                    self.marker.visible = true;
                } else if (to.0 - self.marker.to.0).abs() > 0.5
                    || (to.1 - self.marker.to.1).abs() > 0.5
                {
                    self.marker.from = self.marker_position();
                    self.marker.to = to;
                    self.marker.since = now;
                }
                // Parada, afasta-se e volta ao longo do proprio eixo.
                let away = if self.motion() {
                    let t = self.started.elapsed().as_secs_f32();
                    (1.0 - (t * std::f32::consts::TAU / 0.9).cos()) * BOB / 2.0
                } else {
                    0.0
                };
                let (x, y) = self.marker_position();
                let (ax, ay) = spot.aim.vector();
                // Toque ao confirmar, recuo ao voltar; sem animacoes, um quadro so.
                let push = self.push.map_or(0.0, |(back, since)| {
                    let t = since.elapsed().as_secs_f32();
                    if self.motion() {
                        fx::marker_push(back, t)
                    } else if t < fx::BLINK {
                        fx::marker_push(back, if back { fx::RECOIL } else { fx::POKE } / 2.0)
                    } else {
                        0.0
                    }
                });
                let at = pointer::Spot {
                    tip: (x - ax * (away - push), y - ay * (away - push)),
                    aim: spot.aim,
                };
                // Estica na direcao do salto, a volta do bico. A imagem e a mesma:
                // so muda o retangulo onde se pinta.
                let c = &self.marker;
                let (sx, sy) = if self.motion() {
                    fx::stretch(
                        c.to.0 - c.from.0,
                        c.to.1 - c.from.1,
                        c.since.elapsed().as_secs_f32() / (GLIDE * 1.3),
                    )
                } else {
                    (1.0, 1.0)
                };
                let img = at.image();
                let key = ImgKey::Vector {
                    name: spot.aim.name(),
                    w: ui.device(img.w),
                    h: ui.device(img.h),
                };
                let r = rect(
                    at.tip.0 + (img.x - at.tip.0) * sx,
                    at.tip.1 + (img.y - at.tip.1) * sy,
                    img.w * sx,
                    img.h * sy,
                );
                ui.image(key, r, 0.0);
            }
        }
        ui.frame.layers.pop()
    }

    fn marker_position(&self) -> (f32, f32) {
        let c = &self.marker;
        let t = (c.since.elapsed().as_secs_f32() / GLIDE).min(1.0);
        let t = 1.0 - (1.0 - t).powi(2);
        (
            c.from.0 + (c.to.0 - c.from.0) * t,
            c.from.1 + (c.to.1 - c.from.1) * t,
        )
    }

    /// Ha uma transicao a meio? (Pede quadros seguidos.)
    fn in_transition(&mut self) -> bool {
        fn done(slot: &mut Option<Instant>, secs: f32) {
            if slot.is_some_and(|t| t.elapsed().as_secs_f32() > secs) {
                *slot = None;
            }
        }
        if self
            .fade
            .as_ref()
            .is_some_and(|f| f.1.elapsed().as_secs_f32() > crate::app::FADE)
        {
            self.fade = None;
        }
        if self
            .ripple
            .is_some_and(|r| r.2.elapsed().as_secs_f32() > fx::RIPPLE)
        {
            self.ripple = None;
        }
        if self.motion()
            && self
                .push
                .is_some_and(|p| p.1.elapsed().as_secs_f32() > fx::RECOIL)
        {
            self.push = None;
        }
        let pushing = self.push.is_some() && self.motion();
        let a = &mut self.anim;
        done(&mut a.view, tk::T_MID);
        if a.hub
            .is_some_and(|h| h.1.elapsed().as_secs_f32() > tk::T_FAST)
        {
            a.hub = None;
        }
        done(&mut a.dialog, tk::T_FAST);
        done(&mut a.login_intro, 0.8);
        done(&mut a.home_intro, 0.85);
        done(&mut a.band_close, tk::T_MID);
        if a.ghost
            .as_ref()
            .is_some_and(|g| g.1.elapsed().as_secs_f32() > tk::T_FAST)
        {
            a.ghost = None;
        }
        if a.title
            .is_some_and(|t| t.1.elapsed().as_secs_f32() > tk::T_SLOW)
        {
            a.title = None;
        }
        if a.leave_login
            .as_ref()
            .is_some_and(|g| g.1.elapsed().as_secs_f32() > 0.4)
        {
            a.leave_login = None;
        }
        if a.hero
            .as_ref()
            .is_some_and(|g| g.1.elapsed().as_secs_f32() > 0.5)
        {
            a.hero = None;
        }
        a.view.is_some()
            || self.fade.is_some()
            || self.ripple.is_some()
            || pushing
            || a.dialog.is_some()
            || a.login_intro.is_some()
            || a.home_intro.is_some()
            || a.band_close.is_some()
            || a.ghost.is_some()
            || a.title.is_some()
            || a.leave_login.is_some()
            || a.hero.is_some()
            || a.hub.is_some()
            || self.intro.busy()
            || (self.marker.visible && self.marker.since.elapsed().as_secs_f32() < GLIDE * 1.3)
            || (self.band.is_some() && self.motion())
            || self
                .toast
                .as_ref()
                .is_some_and(|t| t.1.elapsed().as_secs_f32() > 2.3)
    }

    fn units(&self, window: &Window, p: Point<Pixels>) -> (f32, f32) {
        let (_, _, top) = content(window, self.settings.scale);
        let k = scale(window, self.settings.scale);
        (f32::from(p.x) / k, (f32::from(p.y) - top) / k)
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.control && !k.modifiers.alt && !k.modifiers.platform {
            if k.key == "v" && self.text_field() {
                // Um caminho copiado do Explorador traz aspas e, as vezes, a linha.
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.commit_text(text.trim());
                    cx.stop_propagation();
                    cx.notify();
                }
                return;
            }
            if self.key_ctrl(&k.key) {
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return;
        }
        if self.key(&k.key, k.modifiers.shift, event.is_held, window, cx) {
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let start = Instant::now();
        self.fullscreen_now = window.is_fullscreen();
        self.advance_clock();
        self.advance_intro();
        self.images.next_frame();
        // O seletor de seccoes alarga a nova e encolhe a anterior.
        let hub = self.hub();
        if hub != self.last_hub {
            self.anim.hub = (self.screen == Screen::Main && self.motion())
                .then(|| (self.last_hub, Instant::now()));
            self.last_hub = hub;
        }
        self.strip_open();
        if self.screen == Screen::Main {
            self.update_mist(window);
        } else {
            self.prefetch(window);
        }
        let (layers, k) = self.compose(window);
        self.load_images(window, cx);
        // O fim de uma passagem ainda precisa de um quadro.
        let fading = self.fade.is_some();
        if self.in_transition() || fading || self.strip_moving() {
            window.request_animation_frame();
        }
        if let Some(hwnd) = self.hwnd {
            let side = pointer::cursor_side(window.scale_factor(), self.settings.scale);
            oscursor::set_size(hwnd, side);
        }
        oscursor::set_state(self.over_clickable(), self.dragging(), self.motion());
        let (width, _, top) = content(window, self.settings.scale);
        titlebar::set_strip(top * window.scale_factor());
        let strip = self.strip_layer(window, width, top);
        // A moldura e o menu do sistema acompanham o modo escuro.
        // A do Windows, a vista, e do modo do Orbe e da cor do tema.
        let native = titlebar::native();
        let dark = self.is_dark() || !native && self.system_dark;
        let color = native.then(|| {
            let c = self.theme().bg[0];
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
            byte(c.r) << 16 | byte(c.g) << 8 | byte(c.b)
        });
        if self.title_dark != Some((dark, color))
            && let Some(hwnd) = crate::sys::hwnd(window)
        {
            crate::sys::dark_title(hwnd, dark);
            crate::sys::caption_color(hwnd, color);
            self.title_dark = Some((dark, color));
        }

        let typing = self.text_field();
        let entity = cx.entity();
        // So os testes montam o programa sem janela, e esses nao desenham por aqui.
        let focus = self.focus_handle.clone().expect("janela");
        let times = self.frame_times.clone();
        let mut root = div()
            .size_full()
            .relative()
            .bg(self.theme().bg[3])
            .track_focus(&focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_drop(cx.listener(|app, files: &ExternalPaths, _, cx| {
                app.dropped(files.paths());
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|app, e: &MouseMoveEvent, window, cx| {
                if app.forced_active {
                    return;
                }
                let (x, y) = app.units(window, e.position);
                // A posicao no ecra distingue o rato de um evento sintetico.
                let at = oscursor::cursor_pos().unwrap_or_else(|| {
                    (
                        f32::from(e.position.x) as i32,
                        f32::from(e.position.y) as i32,
                    )
                });
                let moved = app.mouse_moved(at);
                if moved == Moved::Switch {
                    cx.notify();
                }
                oscursor::set_state(app.over_clickable(), app.dragging(), app.motion());
                if app.dragging() {
                    // O botao pode ter sido largado fora da janela.
                    let held = e.pressed_button == Some(MouseButton::Left);
                    if held && app.drag_to(x, y) || !held && app.release() {
                        cx.notify();
                    }
                } else if moved != Moved::Ignore && app.hover(x, y) {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _: &MouseUpEvent, _, cx| {
                    oscursor::release();
                    if app.release() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|app, _: &MouseUpEvent, _, cx| {
                    oscursor::release();
                    if app.release() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, e: &MouseDownEvent, window, cx| {
                    let (x, y) = app.units(window, e.position);
                    app.click(x, y, window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|app, _: &MouseDownEvent, _, cx| {
                    app.settle();
                    app.used(Mode::Mouse);
                    app.back();
                    cx.notify();
                }),
            )
            .on_scroll(cx.listener(|app, e: &ScrollEvent, window, cx| {
                let k = scale(window, app.settings.scale);
                let dy = f32::from(e.delta.pixel_delta(px(24.0 * k)).y) / k;
                let (x, y) = app.units(window, e.position);
                app.wheel_at(x, y, dy);
                cx.notify();
            }));
        // Os ecras ficam por baixo da barra e nada deles lhe passa por cima.
        let mut stage = div()
            .absolute()
            .top(px(top))
            .left_0()
            .right_0()
            .bottom_0()
            .overflow_hidden();
        for layer in layers {
            if layer.ops.is_empty() || layer.opacity <= 0.0 {
                continue;
            }
            let opacity = layer.opacity;
            stage = stage.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .opacity(opacity)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                paint::layer(&layer, bounds.origin, k, window, cx)
                            },
                        )
                        .size_full(),
                    ),
            );
        }
        root = root.child(stage);
        for layer in strip {
            root = root.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(top))
                    .opacity(layer.opacity)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                paint::layer(&layer, bounds.origin, 1.0, window, cx)
                            },
                        )
                        .size_full(),
                    ),
            );
        }
        root.child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, cx| {
                    if typing {
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, entity.clone()),
                            cx,
                        );
                    }
                    times.push(start.elapsed().as_secs_f32() * 1000.0);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// O campo de texto e sempre escrito no fim (ou substituido quando esta selecionado).
impl EntityInputHandler for App {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let marked = self.marked.as_deref().unwrap_or("");
        let units: Vec<u16> = self
            .field_text()
            .0
            .encode_utf16()
            .chain(marked.encode_utf16())
            .collect();
        units
            .get(range.start.min(units.len())..range.end.min(units.len()))
            .map(String::from_utf16_lossy)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (text, selected) = self.field_text();
        let end = utf16_len(text) + self.marked.as_deref().map_or(0, utf16_len);
        let start = if selected { 0 } else { end };
        Some(UTF16Selection {
            range: start..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let start = utf16_len(self.field_text().0);
        self.marked.as_deref().map(|m| start..start + utf16_len(m))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.marked.take() {
            self.commit_text(&text);
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_text(text);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compose_text(text);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // A janela de candidatos do IME abre junto ao cursor do campo.
        Some(self.caret.map_or_else(
            || Bounds {
                origin: point(bounds.center().x, bounds.center().y),
                size: size(px(1.0), px(20.0)),
            },
            |c| Bounds {
                origin: point(bounds.origin.x + px(c.x), bounds.origin.y + px(c.y)),
                size: size(px(1.0), px(c.h)),
            },
        ))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
