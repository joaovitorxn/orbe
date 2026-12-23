//! "Abrir com o Windows": o valor `Orbe` na chave `Run` do utilizador.
//! O acesso ao registo fica atras de uma interface; a demonstracao e os testes
//! roteirizados usam a falsa e nunca tocam na chave verdadeira.

use std::cell::{Cell, RefCell};
use std::path::Path;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "Orbe";
/// Argumento com que o Windows nos arranca: a janela fica minimizada.
pub const FLAG: &str = "--minimizado";

pub trait Autostart {
    /// O comando registado, se houver.
    fn read(&self) -> Result<Option<String>, String>;
    fn write(&self, command: &str) -> Result<(), String>;
    fn remove(&self) -> Result<(), String>;
}

/// `"C:\...\orbe.exe" --minimizado`
pub fn command(exe: &Path) -> String {
    format!("\"{}\" {FLAG}", exe.display())
}

pub fn set(registry: &dyn Autostart, on: bool) -> Result<(), String> {
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        registry.write(&command(&exe))
    } else {
        registry.remove()
    }
}

/// O valor e o nome do executavel antes de o programa passar a chamar-se Orbe.
const OLD_VALUE: &str = "Enseada";
const OLD_EXE: &str = "enseada.exe";

/// Passa o arranque registado pelo nome antigo para o novo. So se o valor antigo
/// for um comando nosso para um executavel que ainda existe. Devolve se mexeu.
pub fn migrate(
    old: &dyn Autostart,
    new: &dyn Autostart,
    exe: &Path,
    exists: impl Fn(&Path) -> bool,
) -> Result<bool, String> {
    let Some(registered) = old.read()? else {
        return Ok(false);
    };
    let ours = registered
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix(FLAG))
        .and_then(|r| r.strip_suffix("\" "))
        .map(Path::new)
        .is_some_and(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(OLD_EXE))
                && exists(p)
        });
    if !ours {
        return Ok(false);
    }
    // Primeiro o novo: se falhar, o antigo continua a valer.
    if new.read()?.is_none() {
        new.write(&command(exe))?;
    }
    old.remove()?;
    Ok(true)
}

pub struct Registry {
    key: String,
    value: &'static str,
}

impl Registry {
    pub fn run_key() -> Registry {
        Registry {
            key: RUN.into(),
            value: VALUE,
        }
    }

    /// O valor deixado pelo nome antigo.
    pub fn old_run_key() -> Registry {
        Registry {
            key: RUN.into(),
            value: OLD_VALUE,
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn error(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

impl Autostart for Registry {
    fn read(&self) -> Result<Option<String>, String> {
        let (key, value) = (wide(&self.key), wide(self.value));
        let mut data = vec![0u16; 2048];
        let mut bytes = (data.len() * 2) as u32;
        // SAFETY: os textos terminam em zero e `bytes` e o tamanho do buffer.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                data.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        match code {
            ERROR_SUCCESS => {
                data.truncate(bytes as usize / 2);
                while data.last() == Some(&0) {
                    data.pop();
                }
                Ok(Some(String::from_utf16_lossy(&data)))
            }
            ERROR_FILE_NOT_FOUND => Ok(None),
            e => Err(error(e)),
        }
    }

    fn write(&self, command: &str) -> Result<(), String> {
        let (key, value, data) = (wide(&self.key), wide(self.value), wide(command));
        // SAFETY: os textos terminam em zero e o tamanho vai em bytes.
        let code = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(error(code))
        }
    }

    fn remove(&self) -> Result<(), String> {
        let (key, value) = (wide(&self.key), wide(self.value));
        // SAFETY: os textos terminam em zero.
        let code = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
        match code {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            e => Err(error(e)),
        }
    }
}

/// So em memoria.
#[derive(Default)]
pub struct Fake {
    value: RefCell<Option<String>>,
    /// Faz falhar as escritas.
    pub broken: Cell<bool>,
}

impl Autostart for Fake {
    fn read(&self) -> Result<Option<String>, String> {
        Ok(self.value.borrow().clone())
    }

    fn write(&self, command: &str) -> Result<(), String> {
        if self.broken.get() {
            return Err("sem permissão".into());
        }
        *self.value.borrow_mut() = Some(command.into());
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        if self.broken.get() {
            return Err("sem permissão".into());
        }
        *self.value.borrow_mut() = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_the_path_and_starts_minimised() {
        assert_eq!(
            command(Path::new(r"C:\Os Meus\orbe.exe")),
            r#""C:\Os Meus\orbe.exe" --minimizado"#
        );
    }

    #[test]
    fn on_and_off_with_the_fake_registry() {
        let r = Fake::default();
        assert_eq!(r.read(), Ok(None));
        set(&r, true).unwrap();
        assert!(r.read().unwrap().unwrap().ends_with(FLAG));
        set(&r, false).unwrap();
        assert_eq!(r.read(), Ok(None));
        r.broken.set(true);
        assert!(set(&r, true).is_err());
        assert_eq!(r.read(), Ok(None));
    }

    fn holding(command: &str) -> Fake {
        let f = Fake::default();
        f.write(command).unwrap();
        f
    }

    const NEW_EXE: &str = r"C:\Orbe\orbe.exe";

    fn run(old: &Fake, new: &Fake, exists: bool) -> Result<bool, String> {
        migrate(old, new, Path::new(NEW_EXE), |_| exists)
    }

    #[test]
    fn moves_the_old_value_to_the_new_one() {
        let old = holding(r#""C:\Os Meus\Enseada.exe" --minimizado"#);
        let new = Fake::default();
        assert_eq!(run(&old, &new, true), Ok(true));
        assert_eq!(old.read(), Ok(None));
        assert_eq!(new.read(), Ok(Some(command(Path::new(NEW_EXE)))));
        assert_eq!(run(&old, &new, true), Ok(false));
    }

    #[test]
    fn keeps_a_new_value_already_there() {
        let old = holding(r#""C:\a\enseada.exe" --minimizado"#);
        let new = holding("outro");
        assert_eq!(run(&old, &new, true), Ok(true));
        assert_eq!(old.read(), Ok(None));
        assert_eq!(new.read(), Ok(Some("outro".into())));
    }

    #[test]
    fn leaves_what_is_not_ours_or_no_longer_exists() {
        for (value, exists) in [
            (r#""C:\a\enseada.exe" --minimizado"#, false),
            (r#""C:\a\outro.exe" --minimizado"#, true),
            (r"C:\a\enseada.exe", true),
        ] {
            let (old, new) = (holding(value), Fake::default());
            assert_eq!(run(&old, &new, exists), Ok(false), "{value}");
            assert_eq!(old.read(), Ok(Some(value.into())));
            assert_eq!(new.read(), Ok(None));
        }
    }

    #[test]
    fn a_failed_write_keeps_the_old_value() {
        let old = holding(r#""C:\a\enseada.exe" --minimizado"#);
        let new = Fake::default();
        new.broken.set(true);
        assert!(run(&old, &new, true).is_err());
        assert!(old.read().unwrap().is_some());
    }

    /// As chamadas ao registo, numa chave descartavel (nunca na `Run`).
    #[test]
    fn registry_calls_on_a_throwaway_key() {
        use windows_sys::Win32::System::Registry::RegDeleteKeyW;
        let key = format!(r"Software\OrbeTeste-{}", std::process::id());
        let r = Registry {
            key: key.clone(),
            value: VALUE,
        };
        assert_eq!(r.read(), Ok(None));
        r.write("\"C:\\a b\\x.exe\" --minimizado").unwrap();
        let read = r.read();
        let removed = r.remove();
        let after = r.read();
        // SAFETY: texto terminado em zero; apaga so a chave criada aqui.
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(&key).as_ptr()) };
        assert_eq!(read, Ok(Some("\"C:\\a b\\x.exe\" --minimizado".into())));
        assert_eq!(removed, Ok(()));
        assert_eq!(after, Ok(None));
    }
}
