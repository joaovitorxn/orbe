//! A versao nova do lado da interface: quando se procura, o que se diz e a
//! descarga. A rede e os ficheiros sao do nucleo (`orbe_core::update`). Nada se
//! descarrega nem se instala sem se carregar em "Atualizar".

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use gpui::Context;
use orbe_core::update::{
    self as core, Endpoint, Failed, Package, Release, Swapped, UpdateError, Version,
};

use crate::action::View;
use crate::app::{App, BandKind, Dialog, Notice, Screen, UPDATE};
use crate::audio::Sfx;
use crate::data::Persist;
use crate::i18n::strings as msg;
use crate::instance;
use crate::settings::Setting;
use crate::sys;

/// Depois de abrir: a procura nao disputa o arranque.
const CHECK_AFTER: Duration = Duration::from_secs(2);
/// So com o programa ja a correr se apaga o anterior.
const CLEAN_AFTER: Duration = Duration::from_secs(5);

/// De onde se procura; `None` = nunca ha rede (demonstracao e testes). O servidor
/// local dos testes nao existe no programa publicado.
pub fn endpoint(demo: bool, scripted: bool) -> Option<Endpoint> {
    #[cfg(any(debug_assertions, feature = "script"))]
    if let Ok(url) = std::env::var("ORBE_UPDATE_TEST") {
        return Endpoint::local(&url);
    }
    (!demo && !scripted).then(Endpoint::github)
}

/// Os argumentos com que o programa novo arranca: os deste, menos os que so
/// valem para este arranque.
pub fn relaunch_args(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut args = args.into_iter();
    let mut out = Vec::new();
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--after-update" | "--script") => {
                args.next();
            }
            Some("--update-failed" | crate::autostart::FLAG) => {}
            _ => out.push(a),
        }
    }
    out
}

/// Nos testes (`--update-test COMO`): `hold` fica parado desde o inicio, sem
/// janela; `crash` e `hang` sao um programa novo que ja mexeu na base de dados e
/// nao chega a confirmar.
#[cfg(any(debug_assertions, feature = "script"))]
pub fn test_start(how: &str, updating: Option<&Persist>) {
    match (how, updating) {
        ("hold", None) => {}
        ("crash" | "hang", Some(persist)) => {
            if let Persist::Db(store) = persist {
                persist.set_setting("name", "do novo");
                let _ = store.pretend_newer_schema();
            }
            if how == "crash" {
                std::process::exit(3);
            }
        }
        _ => return,
    }
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

pub struct Updates {
    pub endpoint: Option<Endpoint>,
    /// Procurar ao abrir: so quando se leu o ajuste (a base de dados abriu).
    pub automatic: bool,
    /// A base de dados aberta, para a largar e retomar na troca.
    pub database: Option<PathBuf>,
    /// O nome da instancia unica.
    pub instance: Option<&'static instance::Guard>,
    /// Este programa e o novo e ainda nao confirmou: o anterior nao se apaga.
    pub confirming: bool,
    /// Este programa e o anterior, reposto: diz-se ao abrir.
    pub failed: bool,
    pub current: Version,
    /// A versao mais nova que a ultima procura achou.
    pub found: Option<Release>,
    pub checking: bool,
    /// A resposta que vem a caminho foi pedida nos ajustes.
    asked: bool,
    cancelled: Arc<AtomicBool>,
    received: Arc<AtomicU64>,
    /// Os testes nunca abrem o navegador.
    pub may_open: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Updates {
            endpoint: None,
            automatic: false,
            database: None,
            instance: None,
            confirming: false,
            failed: false,
            current: Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version(0, 0, 0)),
            found: None,
            checking: false,
            asked: false,
            cancelled: Arc::default(),
            received: Arc::default(),
            may_open: false,
        }
    }
}

impl Updates {
    /// 0..1 da descarga.
    pub fn progress(&self) -> f32 {
        let total = self.found.as_ref().map_or(0, |r| r.size).max(1);
        (self.received.load(Ordering::Relaxed) as f32 / total as f32).min(1.0)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn set_received(&self, bytes: u64) {
        self.received.store(bytes, Ordering::Relaxed);
    }
}

/// O trabalho que bloqueia corre numa thread propria; a interface espera sem parar.
fn background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> async_channel::Receiver<T> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(work());
    });
    rx
}

impl App {
    /// As descargas ficam ao lado da base de dados (nos testes, a deles).
    fn updates_folder(&self) -> PathBuf {
        self.covers
            .parent()
            .map_or_else(std::env::temp_dir, Path::to_path_buf)
            .join("update")
    }

    pub(crate) fn wants_check(&self) -> bool {
        self.update.endpoint.is_some() && self.update.automatic && self.settings.check_updates
    }

    /// Ao abrir: a procura (se nao se desligou), a limpeza do que ficou e, no
    /// programa anterior reposto, o aviso de que a atualizacao falhou.
    pub(crate) fn start_updates(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.update.failed) {
            self.message(msg::update_failed(self.update.current));
        }
        if self.update.endpoint.is_none() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CHECK_AFTER).await;
            let _ = this.update(cx, |app, cx| {
                if app.wants_check() {
                    app.check_for_update(false, cx);
                }
            });
            cx.background_executor()
                .timer(CLEAN_AFTER - CHECK_AFTER)
                .await;
            let _ = this.update(cx, |app, _| app.clean_up());
        })
        .detach();
    }

    /// O programa novo ja confirmou: o anterior pode ser apagado.
    pub fn confirmed(&mut self, cx: &mut Context<Self>) {
        self.update.confirming = false;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CLEAN_AFTER).await;
            let _ = this.update(cx, |app, _| app.clean_up());
        })
        .detach();
    }

    fn clean_up(&mut self) {
        let busy = self
            .band
            .as_ref()
            .is_some_and(|b| matches!(b.kind, BandKind::Download | BandKind::Install));
        if self.update.endpoint.is_some()
            && !self.update.confirming
            && !busy
            && let Ok(exe) = std::env::current_exe()
        {
            core::cleanup(&exe, &self.updates_folder());
        }
    }

    /// `asked`: pedida nos ajustes, e a resposta diz-se; a automatica cala as falhas.
    pub fn check_for_update(&mut self, asked: bool, cx: &mut Context<Self>) {
        let Some(endpoint) = self.update.endpoint.clone() else {
            if asked {
                self.tell(msg::demo_no_updates().into());
            }
            return;
        };
        self.update.asked |= asked;
        if asked {
            self.sfx(Sfx::Select);
        }
        if std::mem::replace(&mut self.update.checking, true) {
            return;
        }
        let current = self.update.current;
        let answer = background(move || core::check(&endpoint, current));
        cx.spawn(async move |this, cx| {
            if let Ok(result) = answer.recv().await {
                let _ = this.update(cx, |app, cx| {
                    app.checked(result);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Como `checked`, com a procura pedida nos ajustes.
    #[cfg(test)]
    pub(crate) fn check_answer(&mut self, result: Result<Option<Release>, UpdateError>) {
        self.update.asked = true;
        self.checked(result);
    }

    pub(crate) fn checked(&mut self, result: Result<Option<Release>, UpdateError>) {
        self.update.checking = false;
        let asked = std::mem::take(&mut self.update.asked);
        match result {
            Ok(Some(release)) => {
                let version = release.version;
                let new = self
                    .update
                    .found
                    .as_ref()
                    .is_none_or(|r| r.version != version);
                self.update.found = Some(release);
                if new {
                    // A faixa mostra-o primeiro.
                    self.tick = 0;
                }
                if asked {
                    if self.on_settings() {
                        self.sfx(Sfx::Open);
                        self.open_dialog(Dialog::Update, true);
                    } else {
                        self.show_toast(msg::update_available(version));
                    }
                }
            }
            Ok(None) => {
                self.update.found = None;
                if asked {
                    self.tell(msg::up_to_date().into());
                }
            }
            Err(e) => {
                log::warn!("atualização: {e}");
                if asked {
                    let text = match e {
                        UpdateError::Offline(_) => msg::no_connection(),
                        _ => msg::check_failed(),
                    };
                    self.tell(text.into());
                }
            }
        }
    }

    /// Ainda nos ajustes, sem nada por cima.
    fn on_settings(&self) -> bool {
        self.screen == Screen::Main
            && self.view == View::Ajustes
            && self.dialog.is_none()
            && self.band.is_none()
    }

    /// Uma resposta: num balao se ainda se espera por ela, senao no rodape.
    fn tell(&mut self, text: String) {
        if self.on_settings() {
            self.open_dialog(Dialog::Message(text), true);
        } else {
            self.show_toast(text);
        }
    }

    /// O aviso da versao nova, dispensado ou nao.
    pub(crate) fn update_notice(&self) -> Option<Notice> {
        let version = self.update.found.as_ref()?.version;
        Some(Notice {
            id: format!("{UPDATE}{version}"),
            launcher: None,
            text: msg::update_available(version),
        })
    }

    /// A janela "Atualizacao".
    pub(crate) fn ask_update(&mut self) {
        if self.update.found.is_none() {
            return;
        }
        self.sfx(Sfx::Open);
        if self.dialog.is_some() {
            self.open_over(Dialog::Update);
        } else {
            self.open_dialog(Dialog::Update, true);
        }
    }

    pub(crate) fn open_update_page(&mut self) {
        if self.update.may_open && !core::open_page() {
            log::warn!("atualização: a página não abriu");
        }
    }

    fn message(&mut self, text: String) {
        self.sfx(Sfx::Alert);
        self.open_dialog(Dialog::Message(text), true);
    }

    /// Carregou-se em "Atualizar".
    pub(crate) fn start_update(&mut self, cx: &mut Context<Self>) {
        let (Some(endpoint), Some(release)) =
            (self.update.endpoint.clone(), self.update.found.clone())
        else {
            return;
        };
        if self.playing.is_some() {
            self.message(msg::update_game_running().into());
            return;
        }
        if !std::env::current_exe().is_ok_and(|exe| core::writable(&exe)) {
            self.sfx(Sfx::Alert);
            self.open_dialog(Dialog::UpdateByHand, true);
            return;
        }
        self.update.cancelled = Arc::default();
        self.update.received = Arc::default();
        self.open_band(BandKind::Download, Vec::new(), Duration::ZERO);
        let (cancelled, received) = (self.update.cancelled.clone(), self.update.received.clone());
        let (current, folder) = (self.update.current, self.updates_folder());
        let mine = cancelled.clone();
        let answer = background(move || {
            core::download(&endpoint, &release, current, &folder, &cancelled, &|n| {
                received.store(n, Ordering::Relaxed)
            })
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = answer.recv().await {
                let _ = this.update(cx, |app, cx| {
                    app.downloaded(&mine, result, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn downloaded(
        &mut self,
        mine: &Arc<AtomicBool>,
        result: Result<Package, UpdateError>,
        cx: &mut Context<Self>,
    ) {
        // Desistiu-se (ou ja ha outra descarga): o pacote apaga-se ao cair.
        if mine.load(Ordering::Relaxed) || !Arc::ptr_eq(mine, &self.update.cancelled) {
            return;
        }
        match result {
            Ok(package) if self.playing.is_none() => self.install(package, cx),
            Ok(_) => {
                self.leave_update();
                self.message(msg::update_game_running().into());
            }
            Err(e) => {
                log::warn!("atualização: {e}");
                self.leave_update();
                let text = match e {
                    UpdateError::Offline(_) | UpdateError::Server(_) => msg::download_failed(),
                    UpdateError::Io(_) => {
                        return self.message(msg::update_failed(self.update.current));
                    }
                    _ => msg::verify_failed(),
                };
                self.message(text.into());
            }
        }
    }

    /// Fecha a faixa e devolve o foco.
    fn leave_update(&mut self) {
        if let Some(band) = self.close_band() {
            self.focus = band.opener().to_string();
        }
    }

    fn install(&mut self, package: Package, cx: &mut Context<Self>) {
        let Ok(exe) = std::env::current_exe() else {
            self.leave_update();
            return self.message(msg::update_failed(self.update.current));
        };
        if let Some(band) = &mut self.band {
            band.kind = BandKind::Install;
        }
        // Gravar o que falta antes de o novo arrancar.
        if let Some((value, _)) = self.pending_scale {
            self.apply_level(Setting::Scale, value);
        }
        self.save_settings();
        let target = exe.clone();
        let answer = background(move || core::swap_in(package, &target));
        cx.spawn(async move |this, cx| {
            if let Ok(result) = answer.recv().await {
                let _ = this.update(cx, |app, cx| {
                    match result {
                        Ok(swapped) => app.start_new(swapped, exe, cx),
                        Err(e) => {
                            log::warn!("atualização: {e}");
                            app.leave_update();
                            app.message(msg::update_failed(app.update.current));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Fecha a base de dados, arranca o novo e esconde a janela ate ele confirmar.
    fn start_new(&mut self, swapped: Swapped, exe: PathBuf, cx: &mut Context<Self>) {
        let args = relaunch_args(std::env::args_os().skip(1));
        let database = self.update.database.clone();
        if database.is_some() {
            self.persist = Persist::memory();
        }
        // O nome fica guardado (ninguem mais entra), mas a janela ja nao responde.
        if let (Some(guard), Some(hwnd)) = (self.update.instance, self.hwnd) {
            guard.unmark(hwnd);
        }
        let pending = match swapped.start(&args, database.as_deref(), &self.updates_folder()) {
            Ok(p) => p,
            Err(failed) => return self.take_back(failed, &exe, &args, cx),
        };
        sys::allow_foreground(pending.id());
        if let Some(hwnd) = self.hwnd {
            sys::hide(hwnd);
        }
        let answer = background(move || pending.wait(core::START_TIME).map(drop));
        cx.spawn(async move |this, cx| {
            let result = answer.recv().await.unwrap_or(Err(Failed {
                error: UpdateError::Start,
                restored: false,
            }));
            let _ = this.update(cx, |app, cx| {
                match result {
                    Ok(()) => cx.quit(),
                    Err(failed) => app.take_back(failed, &exe, &args, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// O novo nao confirmou. Arranca-se o anterior reposto; se nem isso der, este
    /// continua: a janela nunca fica escondida.
    fn take_back(&mut self, failed: Failed, exe: &Path, args: &[OsString], cx: &mut Context<Self>) {
        log::warn!("atualização: {}", failed.error);
        let guard = self.update.instance;
        if failed.restored {
            if let Some(g) = guard {
                g.release();
            }
            match core::relaunch_failed(exe, args) {
                Ok(pid) => {
                    sys::allow_foreground(pid);
                    return cx.quit();
                }
                Err(e) => log::error!("atualização: {e}"),
            }
            if let Some(g) = guard {
                g.retake();
            }
        }
        if let Some(path) = &self.update.database {
            match Persist::open(path) {
                Ok(p) => self.persist = p,
                Err(e) => log::error!("base de dados: {e}"),
            }
        }
        if let Some(hwnd) = self.hwnd {
            if let Some(g) = guard {
                g.mark(hwnd);
            }
            sys::show(hwnd, self.update.may_open);
        }
        self.leave_update();
        self.message(msg::update_failed(self.update.current));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_program_gets_the_same_arguments_without_the_one_off_ones() {
        let args = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        let out = relaunch_args(args(&[
            "--db",
            r"C:\Pasta com espaço\orbe.db",
            "--minimizado",
            "--update-failed",
            "--mudo",
            "--script",
            "r.txt",
            "--after-update",
            "1:ab",
            "--size",
            "1280x747",
        ]));
        assert_eq!(
            out,
            args(&[
                "--db",
                r"C:\Pasta com espaço\orbe.db",
                "--mudo",
                "--size",
                "1280x747"
            ])
        );
    }

    #[test]
    fn the_plain_demo_never_has_an_endpoint() {
        // A variavel dos testes so existe nos roteiros; aqui nao esta.
        if std::env::var_os("ORBE_UPDATE_TEST").is_none() {
            assert!(endpoint(true, false).is_none());
            assert!(endpoint(false, true).is_none());
            assert!(endpoint(false, false).is_some());
        }
    }
}
