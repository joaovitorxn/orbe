//! Uma so janela: arrancar outra vez traz para a frente a que ja existe.
//! Um mutex com nome diz quem chegou primeiro; a janela dessa leva uma
//! propriedade com o mesmo nome, por onde a segunda a encontra.

use std::cell::Cell;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetPropW, RemovePropW, SetPropW};

use crate::{sys, tray};

pub const NAME: &str = "Orbe.Instancia";

pub enum Claim {
    First(Guard),
    Second,
}

/// Guarda o mutex enquanto o programa viver.
pub struct Guard {
    handle: Cell<HANDLE>,
    name: Vec<u16>,
}

impl Guard {
    pub fn mark(&self, hwnd: isize) {
        // SAFETY: a janela e nossa e o nome termina em zero; o valor nao e um ponteiro.
        unsafe { SetPropW(hwnd as HWND, self.name.as_ptr(), 1 as HANDLE) };
    }

    /// A janela deixa de ser a que um segundo arranque traz para a frente.
    pub fn unmark(&self, hwnd: isize) {
        // SAFETY: a janela e nossa e o nome termina em zero.
        unsafe { RemovePropW(hwnd as HWND, self.name.as_ptr()) };
    }

    /// Larga o nome antes de o processo acabar (quem vem a seguir ja e o primeiro).
    pub fn release(&self) {
        let handle = self.handle.replace(std::ptr::null_mut());
        if !handle.is_null() {
            // SAFETY: identificador criado aqui e fechado uma so vez.
            unsafe { CloseHandle(handle) };
        }
    }

    /// Volta a guardar o nome largado.
    pub fn retake(&self) {
        self.release();
        self.handle.set(create(&self.name).0);
    }
}

fn create(name: &[u16]) -> (HANDLE, bool) {
    // SAFETY: nome terminado em zero; o erro le-se logo a seguir a chamada.
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        (handle, GetLastError() == ERROR_ALREADY_EXISTS)
    }
}

fn wide(name: &str) -> Vec<u16> {
    format!("Local\\{name}").encode_utf16().chain([0]).collect()
}

/// Guarda o nome mesmo que outro o tenha: o programa novo de uma atualizacao,
/// enquanto o anterior o segura para ninguem mais entrar.
pub fn adopt(name: &str) -> Guard {
    let name = wide(name);
    let handle = Cell::new(create(&name).0);
    Guard { handle, name }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.release();
    }
}

/// Se ja houver dono do nome e `activate`, traz a janela dele para a frente.
pub fn claim(name: &str, activate: bool) -> Claim {
    let wide = wide(name);
    let (handle, existed) = create(&wide);
    let guard = Guard {
        handle: Cell::new(handle),
        name: wide,
    };
    // Sem mutex (nao devia acontecer) e melhor abrir do que nao abrir.
    if handle.is_null() || !existed {
        return Claim::First(guard);
    }
    if activate {
        // A primeira pode ainda estar a criar a janela.
        for _ in 0..50 {
            if let Some(hwnd) = find(&guard.name) {
                // Na bandeja esta escondida, e nao so minimizada.
                if tray::is_marked(hwnd) {
                    tray::wake(hwnd);
                } else {
                    sys::restore(hwnd, true);
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Claim::Second
}

struct Search<'a> {
    name: &'a [u16],
    found: Option<isize>,
}

fn find(name: &[u16]) -> Option<isize> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` e o `Search` de `find`, vivo durante a enumeracao.
        let search = unsafe { &mut *(data as *mut Search) };
        // SAFETY: o nome termina em zero.
        if unsafe { GetPropW(hwnd, search.name.as_ptr()) }.is_null() {
            return 1;
        }
        search.found = Some(hwnd as isize);
        0
    }
    let mut search = Search { name, found: None };
    // SAFETY: a funcao so usa `search` durante esta chamada.
    unsafe { EnumWindows(Some(visit), (&raw mut search) as LPARAM) };
    search.found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_claim_of_a_name_loses_until_the_first_is_gone() {
        let name = format!("Orbe.Teste.{}", std::process::id());
        let first = claim(&name, false);
        assert!(matches!(first, Claim::First(_)));
        assert!(matches!(claim(&name, false), Claim::Second));
        drop(first);
        assert!(matches!(claim(&name, false), Claim::First(_)));
    }

    #[test]
    fn a_new_program_holds_the_name_the_old_one_still_has() {
        let name = format!("Orbe.Teste.troca.{}", std::process::id());
        let Claim::First(old) = claim(&name, false) else {
            panic!("o nome ja estava tomado");
        };
        let new = adopt(&name);
        old.release();
        assert!(matches!(claim(&name, false), Claim::Second));
        drop(new);
        assert!(matches!(claim(&name, false), Claim::First(_)));
        old.retake();
        assert!(matches!(claim(&name, false), Claim::Second));
    }
}
