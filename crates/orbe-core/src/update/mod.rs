//! Atualizacao do proprio Orbe: ver se ha uma versao nova nas releases do GitHub,
//! descarregar, conferir e trocar o executavel. Nada corre antes de tudo conferido,
//! e nada se descarrega sem quem usa o pedir (isso e com quem chama).

mod http;
mod install;
mod package;
mod release;
#[cfg(test)]
mod tests;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub use install::{
    Confirm, Failed, Pending, START_TIME, Swapped, cleanup, relaunch_failed, swap_in, writable,
};
pub use release::{Endpoint, Release, Version};

/// A pagina das releases, para quem tem de atualizar a mao. Nunca vem da resposta.
pub const PAGE: &str = "https://github.com/joaovitorxn/orbe/releases/latest";

/// Os textos que vao no zip ao lado do executavel.
pub(crate) const TEXTS: [&str; 3] = ["LICENSE", "THIRD-PARTY-LICENSES.txt", "LEIA-ME.txt"];
const PROGRAM: &str = "orbe.exe";

const MAX_JSON: u64 = 1 << 20;
const MAX_ZIP: u64 = 100 << 20;
const MAX_PROGRAM: usize = 200 << 20;
const MAX_TEXT: usize = 4 << 20;
const CHECK_TIME: Duration = Duration::from_secs(30);
const DOWNLOAD_TIME: Duration = Duration::from_secs(20 * 60);

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("sem ligação: {0}")]
    Offline(String),
    #[error("o servidor respondeu {0}")]
    Server(u32),
    #[error("release recusada: {0}")]
    Release(&'static str),
    #[error("endereço recusado")]
    Address,
    #[error("o tamanho não é o anunciado")]
    Size,
    #[error("o SHA-256 não confere")]
    Hash,
    #[error("zip recusado: {0}")]
    Archive(&'static str),
    #[error("executável recusado: {0}")]
    Program(&'static str),
    #[error("cancelado")]
    Cancelled,
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("a versão nova não arrancou")]
    Start,
}

/// O pedido leva so isto: nada que identifique o PC ou quem o usa.
fn agent(current: Version) -> String {
    format!("Orbe/{current}")
}

/// Ha uma versao mais nova do que `current`? Bloqueia.
pub fn check(endpoint: &Endpoint, current: Version) -> Result<Option<Release>, UpdateError> {
    let mut body = Vec::new();
    http::get(
        &endpoint.api()?,
        endpoint,
        &agent(current),
        MAX_JSON,
        &AtomicBool::new(false),
        Instant::now() + CHECK_TIME,
        &mut |part| {
            body.extend_from_slice(part);
            Ok(())
        },
    )?;
    release::parse(&body, current, endpoint)
}

/// Uma pasta so desta descarga; some-se com o que tem.
#[derive(Debug)]
struct Folder(PathBuf);

impl Folder {
    fn new(parent: &Path) -> Result<Folder, UpdateError> {
        std::fs::create_dir_all(parent)?;
        let path = parent.join(format!("{}{}", install::FOLDER, package::random_hex()?));
        // Falha se ja existir: ninguem a preparou antes.
        std::fs::create_dir(&path)?;
        Ok(Folder(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// O que se tirou de um zip ja conferido.
#[derive(Debug)]
pub struct Package {
    pub version: Version,
    program: Vec<u8>,
    texts: Vec<(&'static str, Vec<u8>)>,
    _folder: Folder,
}

/// Descarrega para uma pasta nova dentro de `parent` e confere: tamanho, SHA-256,
/// o zip, o executavel x64 e a sua versao. Bloqueia. `progress` recebe os bytes ja
/// recebidos.
pub fn download(
    endpoint: &Endpoint,
    release: &Release,
    current: Version,
    parent: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<Package, UpdateError> {
    let cancelled = || cancel.load(Ordering::Relaxed);
    let folder = Folder::new(parent)?;
    let zip = folder.0.join("download.zip");
    let mut file = std::fs::File::create_new(&zip)?;
    let mut total = 0;
    http::get(
        &release.url,
        endpoint,
        &agent(current),
        release.size,
        cancel,
        Instant::now() + DOWNLOAD_TIME,
        &mut |part| {
            file.write_all(part)?;
            total += part.len() as u64;
            progress(total);
            Ok(())
        },
    )?;
    drop(file);
    // O que se confere e o que se abre: os mesmos bytes em memoria.
    let bytes = std::fs::read(&zip)?;
    if bytes.len() as u64 != release.size {
        return Err(UpdateError::Size);
    }
    if package::sha256(&bytes)? != release.sha256 {
        return Err(UpdateError::Hash);
    }
    let program = package::entry(&bytes, PROGRAM, MAX_PROGRAM)?
        .ok_or(UpdateError::Archive("sem orbe.exe"))?;
    package::check_x64(&program)?;
    let path = folder.0.join(PROGRAM);
    std::fs::File::create_new(&path)?.write_all(&program)?;
    if package::file_version(&path) != Some(release.version) {
        return Err(UpdateError::Program("não é a versão anunciada"));
    }
    let mut texts = Vec::new();
    for name in TEXTS {
        if let Some(text) = package::entry(&bytes, name, MAX_TEXT)? {
            texts.push((name, text));
        }
    }
    if cancelled() {
        return Err(UpdateError::Cancelled);
    }
    Ok(Package {
        version: release.version,
        program,
        texts,
        _folder: folder,
    })
}

/// Abre a pagina das releases no navegador (sempre a mesma: `PAGE`).
pub fn open_page() -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let page = crate::win::wide(PAGE);
    // SAFETY: os textos terminam em zero e vivem durante a chamada.
    let done = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(page.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Acima de 32 e sucesso.
    done.0 as isize > 32
}
