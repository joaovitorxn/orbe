//! Abrir um jogo. O endereco vem de ficheiros alheios, por isso e validado
//! antes de chegar ao Windows; nunca passa por uma linha de comandos.
use std::path::{Path, PathBuf, Prefix};
use std::process::{Command, Stdio};

use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    CoAllowSetForegroundWindow, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, IApplicationActivationManager, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

use crate::epic::is_safe_id;
use crate::model::{Game, LaunchTarget};
use crate::win::{join_arguments, wide};

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("endereço de jogo inválido: {0}")]
    InvalidTarget(String),
    #[error("não foi possível abrir o jogo: {0}")]
    Failed(String),
}

/// Alvo ja validado.
#[derive(Debug, PartialEq, Eq)]
enum Action<'a> {
    Shell(&'a str),
    Activate(&'a str),
    Run {
        exe: &'a Path,
        args: &'a [String],
        dir: &'a Path,
    },
}

fn is_number(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}

fn is_valid_uri(uri: &str) -> bool {
    if let Some(id) = uri.strip_prefix("steam://rungameid/") {
        return is_number(id);
    }
    if let Some(rest) = uri.strip_prefix("uplay://launch/") {
        return rest.strip_suffix("/0").is_some_and(is_number);
    }
    if let Some(id) = uri.strip_prefix("battlenet://game/") {
        return is_safe_id(id);
    }
    if let Some(ids) = uri.strip_prefix("origin2://game/launch?offerIds=") {
        return ids.len() <= 1100
            && ids.split(',').all(|id| {
                !id.is_empty()
                    && id.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                    })
            });
    }
    uri.strip_prefix("com.epicgames.launcher://apps/")
        .and_then(|rest| rest.strip_suffix("?action=launch&silent=true"))
        .is_some_and(|ids| {
            let parts: Vec<&str> = ids.split("%3A").collect();
            matches!(parts.len(), 1 | 3) && parts.iter().all(|p| is_safe_id(p))
        })
}

fn is_valid_aumid(aumid: &str) -> bool {
    aumid.len() <= 130
        && aumid.split_once('!').is_some_and(|(family, app)| {
            family.contains('_') && is_safe_id(family) && is_safe_id(app)
        })
}

/// Um caminho com letra de disco: nada de partilhas de rede nem relativos.
pub(crate) fn is_local(path: &Path) -> bool {
    path.is_absolute()
        && matches!(
            path.components().next(),
            Some(std::path::Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))
        )
}

/// Um interprete que corre o que lhe derem (`name` em minusculas).
pub(crate) fn is_shell(name: &str) -> bool {
    const SHELLS: &[&str] = &[
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "wscript.exe",
        "cscript.exe",
        "mshta.exe",
        "rundll32.exe",
        "regsvr32.exe",
        "msiexec.exe",
    ];
    SHELLS.contains(&name)
}

/// So um `.exe` que exista, e nunca um interprete que corra o que lhe derem.
fn is_valid_program(exe: &Path, args: &[String], dir: &Path) -> bool {
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase());
    is_local(exe)
        && is_local(dir)
        && name.is_some_and(|n| n.ends_with(".exe") && !is_shell(&n))
        && args.len() <= 64
        && args.iter().all(|a| a.len() <= 4096 && !a.contains('\0'))
        && exe.is_file()
        && dir.is_dir()
}

fn validate(target: &LaunchTarget) -> Result<Action<'_>, LaunchError> {
    match target {
        LaunchTarget::Uri(uri) if is_valid_uri(uri) => Ok(Action::Shell(uri)),
        LaunchTarget::Aumid(aumid) if is_valid_aumid(aumid) => Ok(Action::Activate(aumid)),
        LaunchTarget::Exe { exe, args, dir } if is_valid_program(exe, args, dir) => {
            Ok(Action::Run { exe, args, dir })
        }
        LaunchTarget::Uri(bad) | LaunchTarget::Aumid(bad) => {
            Err(LaunchError::InvalidTarget(bad.clone()))
        }
        LaunchTarget::Exe { exe, .. } => Err(LaunchError::InvalidTarget(
            PathBuf::from(exe).display().to_string(),
        )),
    }
}

/// Pede ao Windows para abrir o jogo. Nao espera que ele arranque.
pub fn launch(game: &Game) -> Result<(), LaunchError> {
    let action = validate(&game.launch)?;
    // Thread propria: o COM desta chamada nao interfere com o de quem chama.
    std::thread::scope(|scope| {
        scope
            .spawn(move || execute(action))
            .join()
            .unwrap_or_else(|_| Err(LaunchError::Failed("falha interna".into())))
    })
}

/// Arranca o programa diretamente, cada argumento separado.
fn run(exe: &Path, args: &[String], dir: &Path) -> Result<(), LaunchError> {
    let started = Command::new(exe)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match started {
        Ok(_) => Ok(()),
        Err(e) if e.raw_os_error() == Some(ELEVATION_REQUIRED) => elevated(exe, args, dir),
        Err(e) => Err(LaunchError::Failed(e.to_string())),
    }
}

/// `ERROR_ELEVATION_REQUIRED`: o programa pede administrador no manifesto.
const ELEVATION_REQUIRED: i32 = 740;

/// Deixa o Windows fazer a pergunta de sempre (o utilizador pode recusar). So se
/// chega aqui por um pedido dele de jogar.
fn elevated(exe: &Path, args: &[String], dir: &Path) -> Result<(), LaunchError> {
    let file = wide(&exe.to_string_lossy());
    let parameters = wide(&join_arguments(args));
    let folder = wide(&dir.to_string_lossy());
    // SAFETY: os tres textos terminam em zero e vivem durante a chamada.
    let instance = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file.as_ptr()),
            PCWSTR(parameters.as_ptr()),
            PCWSTR(folder.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    let code = instance.0 as usize;
    if code > 32 {
        Ok(())
    } else {
        Err(LaunchError::Failed(format!(
            "o Windows não abriu o programa (código {code})"
        )))
    }
}

fn execute(action: Action<'_>) -> Result<(), LaunchError> {
    // SAFETY: thread nova; `CoUninitialize` so corre se a iniciacao teve sucesso.
    let initialised =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok() };
    let result = match action {
        Action::Shell(uri) => shell_open(uri),
        Action::Activate(aumid) => activate(aumid),
        Action::Run { exe, args, dir } => run(exe, args, dir),
    };
    if initialised {
        // SAFETY: equilibra o `CoInitializeEx` acima.
        unsafe { CoUninitialize() };
    }
    result
}

fn shell_open(uri: &str) -> Result<(), LaunchError> {
    let uri = wide(uri);
    // SAFETY: `uri` termina em zero e vive durante a chamada.
    let instance = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(uri.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // A API devolve um valor acima de 32 em caso de sucesso.
    let code = instance.0 as usize;
    if code > 32 {
        Ok(())
    } else {
        Err(LaunchError::Failed(format!(
            "o Windows recusou o endereço (código {code})"
        )))
    }
}

fn activate(aumid: &str) -> Result<(), LaunchError> {
    let aumid = wide(aumid);
    let failed = |e: windows::core::Error| LaunchError::Failed(e.message());
    // SAFETY: COM iniciado nesta thread e `aumid` termina em zero.
    unsafe {
        let manager: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)
                .map_err(failed)?;
        // Deixa o jogo passar para a frente; se falhar, abre na mesma.
        let _ = CoAllowSetForegroundWindow(&manager, None);
        manager
            .ActivateApplication(PCWSTR(aumid.as_ptr()), PCWSTR::null(), AO_NONE)
            .map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // So se testa a validacao: nenhum teste chega a abrir nada.

    #[test]
    fn accepts_the_targets_built_by_the_scanners() {
        for uri in [
            "steam://rungameid/570",
            "com.epicgames.launcher://apps/ns%3Aitem%3AApp?action=launch&silent=true",
        ] {
            let target = LaunchTarget::Uri(uri.into());
            assert_eq!(validate(&target).unwrap(), Action::Shell(uri));
        }
        let aumid = "Microsoft.MinecraftUWP_8wekyb3d8bbwe!Game";
        let target = LaunchTarget::Aumid(aumid.into());
        assert_eq!(validate(&target).unwrap(), Action::Activate(aumid));
    }

    #[test]
    fn accepts_the_addresses_of_the_other_launchers() {
        for uri in [
            "uplay://launch/635/0",
            "origin2://game/launch?offerIds=1011172,OFB-EAST:48217",
            "battlenet://game/wow_classic_era",
        ] {
            assert!(validate(&LaunchTarget::Uri(uri.into())).is_ok(), "{uri}");
        }
        for uri in [
            "uplay://launch/635/1",
            "uplay://launch/a/0",
            "origin2://game/launch?offerIds=1&autoDownload=1",
            "origin2://game/launch?offerIds=1 2",
            "origin2://game/launch?offerIds=",
            "battlenet://game/a/b",
        ] {
            assert!(validate(&LaunchTarget::Uri(uri.into())).is_err(), "{uri}");
        }
    }

    #[test]
    fn programs_must_be_existing_local_executables() {
        let temp = crate::testutil::TempDir::new("launch");
        let exe = temp.write("Pásta com espaços/jogo.exe", "x");
        let script = temp.write("Pásta com espaços/jogo.bat", "x");
        let shell = temp.write("Pásta com espaços/cmd.exe", "x");
        let dir = exe.parent().unwrap().to_path_buf();
        let target = |exe: &Path, dir: &Path| LaunchTarget::Exe {
            exe: exe.to_path_buf(),
            args: vec!["a & calc".into()],
            dir: dir.to_path_buf(),
        };
        // Os argumentos vao separados: nao ha interprete para os ler.
        assert!(validate(&target(&exe, &dir)).is_ok());
        for bad in [
            target(&script, &dir),
            target(&shell, &dir),
            target(&dir.join("falta.exe"), &dir),
            target(&exe, &dir.join("falta")),
            target(Path::new("jogo.exe"), &dir),
            target(Path::new(r"\\servidor\partilha\jogo.exe"), &dir),
        ] {
            assert!(validate(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn rejects_anything_else() {
        for uri in [
            "steam://rungameid/",
            "steam://rungameid/1 -applaunch",
            "steam://uninstall/570",
            "file:///C:/Windows/System32/calc.exe",
            r"C:\Windows\System32\calc.exe",
            "com.epicgames.launcher://apps/a%3Ab?action=launch&silent=true",
            "com.epicgames.launcher://apps/a&b?action=launch&silent=true",
            "com.epicgames.launcher://apps/a?action=uninstall",
        ] {
            assert!(validate(&LaunchTarget::Uri(uri.into())).is_err(), "{uri}");
        }
        for aumid in [
            "calc.exe",
            "a_b!",
            r"a_b!..\x y",
            "sem!sublinhado",
            "a_b!c!d",
        ] {
            assert!(
                validate(&LaunchTarget::Aumid(aumid.into())).is_err(),
                "{aumid}"
            );
        }
    }
}
