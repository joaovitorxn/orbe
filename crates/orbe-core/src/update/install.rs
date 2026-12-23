//! Trocar o executavel. A ordem, para uma falha (ou um corte de energia) deixar
//! sempre um programa que se possa abrir:
//!
//! 1. escreve-se `orbe.exe.new` e forca-se para o disco;
//! 2. `orbe.exe` (o que esta a correr) passa a `orbe.exe.old`;
//! 3. `orbe.exe.new` passa a `orbe.exe`;
//! 4. quem chama grava, fecha a base de dados e esconde a janela; a base de dados
//!    copia-se (o novo pode mudar-lhe o esquema, que o anterior ja nao le);
//! 5. arranca-se o novo e espera-se que confirme, com a base de dados aberta e a
//!    primeira imagem desenhada. Se sair ou demorar, e morto, a base de dados e o
//!    programa anterior voltam, e quem chama arranca-o;
//! 6. so entao se refrescam os textos; o `.old` apaga-se quando o novo ja corre.
//!
//! Um corte entre 2 e 3 deixa `orbe.exe.old` e `orbe.exe.new`, ambos inteiros,
//! e nenhum `orbe.exe`: e o unico instante em que se tem de renomear a mao.

use std::ffi::{OsStr, OsString};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject,
};
use windows::core::PCWSTR;

use super::{Package, TEXTS, UpdateError, package};
use crate::win::wide;

/// O principio do nome das pastas de descarga.
pub(super) const FOLDER: &str = "orbe-up-";
/// A opcao com que o novo arranca: `--after-update SINAL[:db]`.
const FLAG: &str = "--after-update";
/// A opcao com que o anterior, reposto, arranca: diz que a atualizacao falhou.
const FAILED_FLAG: &str = "--update-failed";
/// Quanto o novo tem para abrir e confirmar (o antivirus pode demorar).
pub const START_TIME: Duration = Duration::from_secs(60);
/// So numa pasta com um `LEIA-ME.txt` que aponta para o projeto se refrescam textos.
const OURS: &str = "github.com/joaovitorxn/orbe";
/// O ficheiro a meio de um texto; o nome nao se confunde com o de outro programa.
const TEXT_NEW: &str = ".orbe-new";

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(OsStr::to_os_string)
        .unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/// Pode-se escrever na pasta do programa?
pub fn writable(exe: &Path) -> bool {
    let Ok(name) = package::random_hex() else {
        return false;
    };
    let probe = exe.with_file_name(format!("orbe-probe-{name}.tmp"));
    let made = std::fs::File::create_new(&probe).is_ok();
    if made {
        let _ = std::fs::remove_file(&probe);
    }
    made
}

/// Muda o nome ja no disco; um antivirus pode segurar o ficheiro um instante.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let wide_path = |p: &Path| wide(&p.to_string_lossy());
    let (from, to) = (wide_path(from), wide_path(to));
    let mut tries = 0;
    loop {
        // SAFETY: os dois caminhos terminam em zero.
        let moved = unsafe {
            MoveFileExW(
                PCWSTR(from.as_ptr()),
                PCWSTR(to.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        match moved {
            Ok(()) => return Ok(()),
            Err(e) if tries == 20 => return Err(std::io::Error::other(e.message())),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
        tries += 1;
    }
}

fn write_new(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    let mut file = std::fs::File::create_new(path)?;
    file.write_all(data)?;
    file.sync_all()
}

/// Passos 1 a 3. Se falhar, `exe` fica como estava.
fn swap(exe: &Path, program: &[u8]) -> Result<(), UpdateError> {
    let (new, old) = (suffixed(exe, ".new"), suffixed(exe, ".old"));
    let done = (|| {
        write_new(&new, program)?;
        // O que ficou no disco e o que se conferiu.
        if std::fs::read(&new)? != program {
            return Err(UpdateError::Program("mudou ao gravar"));
        }
        rename(exe, &old)?;
        if let Err(e) = rename(&new, exe) {
            rename(&old, exe)?;
            return Err(e.into());
        }
        Ok(())
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done
}

/// Repoe o programa anterior.
fn rollback(exe: &Path) -> std::io::Result<()> {
    let (new, old) = (suffixed(exe, ".new"), suffixed(exe, ".old"));
    rename(exe, &new)?;
    rename(&old, exe)?;
    let _ = std::fs::remove_file(new);
    Ok(())
}

/// Os textos ao lado do programa. So numa pasta que e comprovadamente do Orbe: num
/// sitio qualquer, um `LICENSE` (mesmo GPL) pode ser de outro programa.
pub(super) fn refresh_texts(folder: &Path, texts: &[(&str, Vec<u8>)]) {
    let holds = |path: &Path, mark: &str| {
        std::fs::read(path).is_ok_and(|old| String::from_utf8_lossy(&old).contains(mark))
    };
    if !holds(&folder.join("LEIA-ME.txt"), OURS) {
        return;
    }
    for (name, data) in texts {
        let path = folder.join(name);
        let mark = match *name {
            "LICENSE" => "GNU GENERAL PUBLIC LICENSE",
            "LEIA-ME.txt" => OURS,
            _ => "Orbe",
        };
        if !holds(&path, mark) {
            continue;
        }
        let new = suffixed(&path, TEXT_NEW);
        if write_new(&new, data)
            .and_then(|()| rename(&new, &path))
            .is_err()
        {
            let _ = std::fs::remove_file(&new);
        }
    }
}

/// Copia da base de dados fechada, para o anterior a ter de volta.
struct Backup {
    database: PathBuf,
    folder: PathBuf,
}

impl Backup {
    /// O diario so existe se a base de dados nao fechou limpa.
    const FILES: [&str; 2] = ["", "-wal"];

    fn take(database: &Path, parent: &Path) -> Result<Backup, UpdateError> {
        let backup = Backup {
            database: database.to_path_buf(),
            folder: parent.join(format!("db-{}", package::random_hex()?)),
        };
        std::fs::create_dir_all(&backup.folder)?;
        for suffix in Backup::FILES {
            let from = suffixed(database, suffix);
            if from.exists() {
                std::fs::copy(from, backup.copy(suffix))?;
            }
        }
        Ok(backup)
    }

    fn copy(&self, suffix: &str) -> PathBuf {
        self.folder.join(format!("db{suffix}"))
    }

    /// Repoe o que havia. Se falhar, a copia fica na pasta.
    fn restore(self) -> std::io::Result<()> {
        // O diario do novo nao serve a copia: aplicado a ela, estragava-a.
        for suffix in ["-wal", "-shm"] {
            remove(&suffixed(&self.database, suffix))?;
        }
        for suffix in Backup::FILES {
            let from = self.copy(suffix);
            if !from.exists() {
                continue;
            }
            let to = suffixed(&self.database, suffix);
            let half = suffixed(&to, ".restore");
            std::fs::copy(from, &half)?;
            rename(&half, &to)?;
        }
        self.discard();
        Ok(())
    }

    fn discard(self) {
        let _ = std::fs::remove_dir_all(&self.folder);
        // So se ficou vazia.
        if let Some(parent) = self.folder.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// Apaga; um antivirus pode segurar o ficheiro um instante. Nao existir esta bem.
fn remove(path: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) if tries == 20 => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
        tries += 1;
    }
}

/// O programa ja trocado, por arrancar.
pub struct Swapped {
    exe: PathBuf,
    texts: Vec<(&'static str, Vec<u8>)>,
}

/// A atualizacao falhou depois da troca.
#[derive(Debug)]
pub struct Failed {
    pub error: UpdateError,
    /// O programa anterior voltou ao seu lugar: pode-se arranca-lo.
    pub restored: bool,
}

/// Passos 1 a 3: poe o programa do pacote no lugar de `exe`. Se falhar, nada muda.
/// Bloqueia.
pub fn swap_in(package: Package, exe: &Path) -> Result<Swapped, UpdateError> {
    swap(exe, &package.program)?;
    Ok(Swapped {
        exe: exe.to_path_buf(),
        texts: package.texts,
    })
}

/// Repoe o programa anterior depois de uma falha.
fn give_up(exe: &Path, error: UpdateError) -> Failed {
    let restored = rollback(exe)
        .map_err(|e| eprintln!("atualização: o programa anterior não voltou: {e}"))
        .is_ok();
    Failed { error, restored }
}

impl Swapped {
    /// Passos 4 e 5: copia `database` (ja fechada) para dentro de `backups` e
    /// arranca o programa novo com `args`. Se falhar, o anterior volta.
    pub fn start(
        self,
        args: &[OsString],
        database: Option<&Path>,
        backups: &Path,
    ) -> Result<Pending, Failed> {
        let backup = match database.map(|db| Backup::take(db, backups)).transpose() {
            Ok(b) => b,
            Err(e) => return Err(give_up(&self.exe, e)),
        };
        match spawn(&self.exe, args, database.is_some()) {
            Ok((child, event)) => Ok(Pending {
                swapped: self,
                backup,
                child,
                event,
            }),
            Err(e) => {
                if let Some(b) = backup {
                    b.discard();
                }
                Err(give_up(&self.exe, e))
            }
        }
    }
}

/// O programa novo arrancado, por confirmar.
pub struct Pending {
    swapped: Swapped,
    backup: Option<Backup>,
    child: Child,
    event: Owned,
}

impl Pending {
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Espera a confirmacao ate `limit`. Se o novo sair ou nao confirmar, e morto
    /// (so ele), e a base de dados e o programa anterior voltam. Bloqueia.
    pub fn wait(mut self, limit: Duration) -> Result<Child, Failed> {
        let deadline = Instant::now() + limit;
        loop {
            // SAFETY: o evento esta aberto.
            if unsafe { WaitForSingleObject(self.event.0, 50) } == WAIT_OBJECT_0 {
                if let Some(b) = self.backup {
                    b.discard();
                }
                if let Some(folder) = self.swapped.exe.parent() {
                    refresh_texts(folder, &self.swapped.texts);
                }
                return Ok(self.child);
            }
            let gone = !matches!(self.child.try_wait(), Ok(None));
            if gone || Instant::now() > deadline {
                break;
            }
        }
        let _ = self.child.kill();
        let until = Instant::now() + Duration::from_secs(10);
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        if let Some(b) = self.backup
            && let Err(e) = b.restore()
        {
            eprintln!("atualização: a base de dados anterior não voltou: {e}");
        }
        Err(give_up(&self.swapped.exe, UpdateError::Start))
    }
}

struct Owned(HANDLE);

// SAFETY: um identificador do Windows pode usar-se de qualquer thread.
unsafe impl Send for Owned {}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: identificador aberto aqui e fechado so aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn event_name(token: &str) -> Vec<u16> {
    wide(&format!("Local\\Orbe.Update.{token}"))
}

/// Um programa solto, sem consola nem tubos.
fn detached(exe: &Path, args: &[OsString]) -> Command {
    let mut command = Command::new(exe);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn spawn(exe: &Path, args: &[OsString], database: bool) -> Result<(Child, Owned), UpdateError> {
    let token = package::random_hex()?;
    let name = event_name(&token);
    // SAFETY: o nome termina em zero; o evento e nosso.
    let event = unsafe { CreateEventW(None, true, false, PCWSTR(name.as_ptr())) }
        .map(Owned)
        .map_err(|e| std::io::Error::other(e.message()))?;
    let value = if database {
        format!("{token}:db")
    } else {
        token
    };
    let child = detached(exe, args)
        .arg(FLAG)
        .arg(value)
        .spawn()
        .map_err(|_| UpdateError::Start)?;
    Ok((child, event))
}

/// Arranca o programa anterior, ja reposto, para dizer que a atualizacao falhou.
pub fn relaunch_failed(exe: &Path, args: &[OsString]) -> std::io::Result<u32> {
    let child = detached(exe, args).arg(FAILED_FLAG).spawn()?;
    Ok(child.id())
}

/// No programa novo: a confirmacao que o anterior espera.
pub struct Confirm {
    event: Owned,
    database: bool,
}

impl Confirm {
    /// `value` e o de `--after-update`. `None` se ninguem esta a espera.
    pub fn open(value: &str) -> Option<Confirm> {
        let (token, database) = match value.split_once(':') {
            Some((token, "db")) => (token, true),
            Some(_) => return None,
            None => (value, false),
        };
        if token.is_empty() || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let name = event_name(token);
        // SAFETY: nome terminado em zero; o identificador fecha-se com `Owned`.
        let event = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) };
        Some(Confirm {
            event: Owned(event.ok()?),
            database,
        })
    }

    /// O anterior tinha a base de dados aberta: sem ela, o novo nao serve.
    pub fn needs_database(&self) -> bool {
        self.database
    }

    /// Abriu e ja desenhou.
    pub fn send(&self) {
        // SAFETY: o evento esta aberto.
        let _ = unsafe { SetEvent(self.event.0) };
    }
}

/// Apaga o que uma atualizacao deixa: o programa anterior, o que ficou a meio e
/// as pastas de descarga em `updates`.
pub fn cleanup(exe: &Path, updates: &Path) {
    for suffix in [".old", ".new"] {
        let _ = std::fs::remove_file(suffixed(exe, suffix));
    }
    if let Some(folder) = exe.parent() {
        for name in TEXTS {
            let _ = std::fs::remove_file(suffixed(&folder.join(name), TEXT_NEW));
        }
    }
    let Ok(entries) = std::fs::read_dir(updates) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(FOLDER) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
    // So se ficou vazia.
    let _ = std::fs::remove_dir(updates);
}
