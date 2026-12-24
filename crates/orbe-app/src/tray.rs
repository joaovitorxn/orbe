//! O icone na bandeja do Windows. So existe enquanto a janela esta escondida nela:
//! "fechar" esconde a janela, um clique no icone (ou arrancar o Orbe outra vez)
//! mostra-a. As mensagens do icone chegam a propria janela, pela subclasse
//! (`oscursor`), e o que e preciso do programa segue por um canal.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NIN_SELECT,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetPropW, GetSystemMetrics, IMAGE_ICON,
    IsIconic, IsWindowVisible, LoadImageW, MF_STRING, PostMessageW, RegisterWindowMessageW,
    RemovePropW, SM_CXSMICON, SM_CYSMICON, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWMINNOACTIVE,
    SW_SHOWNA, SW_SHOWNOACTIVATE, SWP_SHOWWINDOW, SetForegroundWindow, SetMenuDefaultItem,
    SetPropW, ShowWindow, ShowWindowAsync, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu, WINDOWPOS, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_NULL, WM_WINDOWPOSCHANGED,
};

use crate::i18n::strings as msg;

/// O que o icone manda.
const CALLBACK: u32 = WM_APP + 0x0C1;
/// Pedido a nos proprios: abrir, mostrar o menu ou sair, ja fora de qualquer
/// chamada do GPUI ou do Explorer.
const DO: u32 = WM_APP + 0x0C2;
const OPEN: WPARAM = 1;
const MENU: WPARAM = 2;
const QUIT: WPARAM = 3;
/// O icone escolhido com o teclado (`NIN_SELECT | NINF_KEY`).
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
const ID: u32 = 1;

/// A janela com o icone na bandeja; 0: nenhuma.
static OWNER: AtomicIsize = AtomicIsize::new(0);
/// A mensagem "TaskbarCreated": o Explorer (re)fez a barra de tarefas.
static TASKBAR: AtomicU32 = AtomicU32::new(0);
static EVENTS: OnceLock<async_channel::Sender<Event>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A janela voltou e o icone saiu.
    Shown,
    /// "Sair" no menu do icone.
    Quit,
}

/// Onde o programa recebe o que acontece na bandeja.
pub fn events() -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    let _ = EVENTS.set(tx);
    rx
}

fn send(event: Event) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.try_send(event);
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A propriedade que diz a outro processo que a janela esta na bandeja.
fn property() -> Vec<u16> {
    wide("Orbe.Bandeja")
}

/// A janela esta na bandeja?
pub fn hidden() -> bool {
    OWNER.load(Relaxed) != 0
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    // SAFETY: estrutura de numeros e ponteiros; a zeros e valida.
    let mut data = unsafe { std::mem::zeroed::<NOTIFYICONDATAW>() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = ID;
    data
}

/// Poe o icone na bandeja, com o desenho do recurso 1 do executavel.
fn add(hwnd: HWND) -> bool {
    let mut data = data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = CALLBACK;
    for (to, from) in data.szTip.iter_mut().zip(wide("Orbe")) {
        *to = from;
    }
    // SAFETY: a janela e nossa e a estrutura e local; o icone e criado aqui e
    // libertado aqui (a barra de tarefas fica com uma copia).
    unsafe {
        if TASKBAR.load(Relaxed) == 0 {
            let name = wide("TaskbarCreated");
            TASKBAR.store(RegisterWindowMessageW(name.as_ptr()), Relaxed);
        }
        let icon = LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            1 as _,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            0,
        );
        if icon.is_null() {
            return false;
        }
        data.hIcon = icon;
        let added = Shell_NotifyIconW(NIM_ADD, &data) != 0;
        DestroyIcon(icon);
        if !added {
            return false;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        if Shell_NotifyIconW(NIM_SETVERSION, &data) == 0 {
            Shell_NotifyIconW(NIM_DELETE, &data);
            return false;
        }
    }
    true
}

fn delete(hwnd: HWND) {
    // SAFETY: a estrutura e local; identifica o icone que pusemos.
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd)) };
}

/// Esconde a janela na bandeja. Sem icone devolve `false` e nao a esconde (ficava
/// inacessivel).
pub fn close_to(hwnd: isize) -> bool {
    if hidden() {
        return true;
    }
    let window = hwnd as HWND;
    if !add(window) {
        log::warn!("bandeja: o icone nao pode ser criado");
        return false;
    }
    OWNER.store(hwnd, Relaxed);
    let name = property();
    // SAFETY: a janela e nossa e o nome termina em zero; o valor nao e um ponteiro.
    unsafe {
        SetPropW(window, name.as_ptr(), 1 as _);
        ShowWindowAsync(window, SW_HIDE);
    }
    true
}

/// Tira o icone, se houver um.
pub fn remove() {
    let hwnd = OWNER.swap(0, Relaxed) as HWND;
    if hwnd.is_null() {
        return;
    }
    delete(hwnd);
    let name = property();
    // SAFETY: a janela e nossa e o nome termina em zero.
    unsafe { RemovePropW(hwnd, name.as_ptr()) };
}

fn show_command(iconic: bool, front: bool) -> i32 {
    match (iconic, front) {
        (true, true) => SW_RESTORE,
        (true, false) => SW_SHOWNOACTIVATE,
        (false, true) => SW_SHOW,
        (false, false) => SW_SHOWNA,
    }
}

/// Mostra a janela que esta na bandeja (ao aparecer, o icone sai). Com
/// `front` falso, sem a ativar.
fn open(hwnd: HWND, front: bool) {
    if !hidden() {
        return;
    }
    // SAFETY: a janela e nossa e esta chamada vem do ciclo de mensagens dela.
    unsafe {
        ShowWindow(hwnd, show_command(IsIconic(hwnd) != 0, front));
        if front {
            SetForegroundWindow(hwnd);
        }
    }
}

/// A janela de outro Orbe, ja a correr, esta na bandeja?
pub fn is_marked(hwnd: isize) -> bool {
    let name = property();
    // SAFETY: so le; o nome termina em zero.
    !unsafe { GetPropW(hwnd as HWND, name.as_ptr()) }.is_null()
}

/// Um segundo arranque: mostra a janela do primeiro e traz-na para a frente. O
/// primeiro, ao ve-la aparecer, tira o icone.
pub fn wake(hwnd: isize) {
    let window = hwnd as HWND;
    // SAFETY: chamadas sem ponteiros sobre a janela do outro processo, sem esperar
    // por ela se estiver presa.
    unsafe {
        ShowWindowAsync(window, show_command(IsIconic(window) != 0, true));
        for _ in 0..100 {
            if IsWindowVisible(window) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        SetForegroundWindow(window);
    }
}

fn append(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, id: usize, text: &str) {
    let text = wide(text);
    // SAFETY: o menu e nosso; o texto termina em zero e e copiado.
    unsafe { AppendMenuW(menu, MF_STRING, id, text.as_ptr()) };
}

/// O menu do botao direito, no ponto do ecra pedido.
fn menu(hwnd: HWND, at: LPARAM) {
    if !hidden() {
        return;
    }
    // SAFETY: o menu e criado e destruido aqui; a janela e nossa.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        append(menu, OPEN, msg::tray_open());
        append(menu, QUIT, msg::quit());
        SetMenuDefaultItem(menu, OPEN as u32, 0);
        // Sem a frente, o menu nao fechava ao clicar fora dele.
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            i32::from(at as u32 as u16 as i16),
            i32::from((at as u32 >> 16) as u16 as i16),
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match chosen as usize {
            OPEN => open(hwnd, true),
            QUIT => send(Event::Quit),
            _ => {}
        }
    }
}

/// O Explorer refez a barra de tarefas: volta a por o icone. Se nao der, a janela
/// volta, minimizada, para nao ficar inacessivel.
fn restore_icon(hwnd: HWND) {
    // Tambem chega quando a escala muda, com o icone ainda la.
    delete(hwnd);
    if !add(hwnd) {
        // SAFETY: a janela e nossa.
        unsafe { ShowWindowAsync(hwnd, SW_SHOWMINNOACTIVE) };
    }
}

/// A janela acabou de aparecer? Ve-se pela posicao e nao pelo `WM_SHOWWINDOW`,
/// que nao chega ao repor uma janela escondida e minimizada.
fn shows(flags: u32) -> bool {
    flags & SWP_SHOWWINDOW != 0
}

/// Chamado pela subclasse da janela. `Some`: ja respondido.
///
/// # Safety
/// So pode ser chamado de dentro do procedimento desta janela.
pub unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let ours = OWNER.load(Relaxed) == hwnd as isize;
    match msg {
        CALLBACK => {
            let what = match u32::from(lp as u32 as u16) {
                NIN_SELECT | NIN_KEYSELECT => OPEN,
                WM_CONTEXTMENU => MENU,
                _ => return Some(0),
            };
            // SAFETY: mensagem sem ponteiros para a nossa janela; `wp` e o ponto.
            unsafe { PostMessageW(hwnd, DO, what, wp as LPARAM) };
            Some(0)
        }
        DO => {
            match wp {
                OPEN => open(hwnd, true),
                MENU => menu(hwnd, lp),
                QUIT => send(Event::Quit),
                _ => {}
            }
            Some(0)
        }
        // Mostrada por quem quer que seja: ja nao esta na bandeja.
        // SAFETY: nesta mensagem `lp` aponta a `WINDOWPOS`, valida ate voltar.
        WM_WINDOWPOSCHANGED if ours && shows(unsafe { (*(lp as *const WINDOWPOS)).flags }) => {
            remove();
            send(Event::Shown);
            None
        }
        WM_DESTROY if ours => {
            remove();
            None
        }
        _ => {
            if ours && msg != 0 && msg == TASKBAR.load(Relaxed) {
                restore_icon(hwnd);
            }
            None
        }
    }
}

/// Os ensaios roteirizados fazem de icone: abrir (sem ativar) ou "Sair".
#[cfg(any(debug_assertions, feature = "script"))]
pub fn pretend(hwnd: isize, quit: bool) {
    if quit {
        // SAFETY: mensagem sem ponteiros para a nossa janela.
        unsafe { PostMessageW(hwnd as HWND, DO, QUIT, 0) };
    } else {
        show_quietly(hwnd);
    }
}

/// Tira da bandeja sem roubar o foco (fim de um roteiro).
#[cfg(any(debug_assertions, feature = "script"))]
pub fn show_quietly(hwnd: isize) {
    let window = hwnd as HWND;
    if hidden() {
        // SAFETY: a janela e nossa.
        unsafe { ShowWindowAsync(window, show_command(IsIconic(window) != 0, false)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_show_takes_the_window_out_of_the_tray() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_FRAMECHANGED, SWP_HIDEWINDOW};
        assert!(shows(SWP_SHOWWINDOW));
        assert!(shows(SWP_SHOWWINDOW | SWP_FRAMECHANGED));
        assert!(!shows(SWP_HIDEWINDOW));
        assert!(!shows(SWP_FRAMECHANGED));
    }

    #[test]
    fn showing_keeps_a_minimized_window_restorable() {
        assert_eq!(show_command(false, true), SW_SHOW);
        assert_eq!(show_command(false, false), SW_SHOWNA);
        assert_eq!(show_command(true, true), SW_RESTORE);
        assert_eq!(show_command(true, false), SW_SHOWNOACTIVATE);
    }

    /// Poe e tira um icone verdadeiro (pisca na bandeja), sobre uma janela que
    /// nunca se mostra. So a pedido: `cargo test -- --ignored the_real_icon`.
    #[test]
    #[ignore = "mexe na bandeja de quem corre os testes"]
    fn the_real_icon_comes_and_goes() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
        let class = wide("STATIC");
        // SAFETY: janela escondida de uma classe do sistema, destruida no fim.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        assert!(!is_marked(hwnd as isize));
        assert!(close_to(hwnd as isize), "o icone nao foi criado");
        assert!(hidden() && is_marked(hwnd as isize));
        restore_icon(hwnd);
        remove();
        assert!(!hidden() && !is_marked(hwnd as isize));
        // SAFETY: criada acima.
        unsafe { DestroyWindow(hwnd) };
    }
}
