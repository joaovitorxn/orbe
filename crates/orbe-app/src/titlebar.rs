//! A barra de titulo do Orbe, no lugar da do Windows. O desenho e do Orbe; o
//! comportamento continua a ser o do Windows: as mensagens "fora da area de cliente"
//! da janela sao respondidas aqui (arrastar, maximizar, encaixar, menu do sistema,
//! redimensionar e a janelinha de disposicoes do Windows 11 sobre o maximizar).
//!
//! Com a barra do Windows escolhida nos ajustes, essas mensagens vao diretas ao
//! `DefWindowProc`, sem passar pelo GPUI (que continua convencido de que nao ha
//! barra), e a moldura volta a ser a de sempre, sem recriar a janela.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::{ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, APPBARDATA};
use windows_sys::Win32::UI::Shell::{ABM_GETAUTOHIDEBAREX, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, EnableMenuItem, GWL_STYLE, GetClientRect, GetSystemMenu, GetWindowLongW,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTCLOSE, HTLEFT, HTMAXBUTTON,
    HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsZoomed, MF_ENABLED, MF_GRAYED,
    NCCALCSIZE_PARAMS, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE,
    SC_SIZE, SM_CXPADDEDBORDER, SM_CYSIZEFRAME, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetMenuDefaultItem, SetWindowLongW, SetWindowPos,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
    WM_NCMBUTTONDBLCLK, WM_NCMBUTTONDOWN, WM_NCMBUTTONUP, WM_NCMOUSEMOVE, WM_NCRBUTTONDBLCLK,
    WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WM_SYSCOMMAND, WS_CAPTION, WS_SYSMENU, WS_THICKFRAME,
};

use crate::geom::{Rect, rect};
use crate::ui::{Style, Text, Ui, rgb, rgba, white};

const WM_NCMOUSELEAVE: u32 = 0x02A2;
/// Refazer a moldura, a partir do ciclo de mensagens (fora de qualquer chamada do GPUI).
const APPLY_FRAME: u32 = WM_APP + 0x0B1;

/// A barra e a do Windows.
static NATIVE: AtomicBool = AtomicBool::new(false);

pub fn native() -> bool {
    NATIVE.load(Relaxed)
}

/// Troca de barra. A moldura muda no proximo passo do ciclo de mensagens: aqui o
/// GPUI esta a meio de uma atualizacao e perderia o novo tamanho.
pub fn set_native(hwnd: isize, on: bool) {
    if NATIVE.swap(on, Relaxed) == on {
        return;
    }
    // SAFETY: mensagem sem dados para a nossa janela.
    unsafe { PostMessageW(hwnd as HWND, APPLY_FRAME, 0, 0) };
}

fn apply_frame(hwnd: HWND) {
    set(&HOVER, None);
    set(&PRESSED, None);
    // SAFETY: a janela e nossa; so se mexe na moldura, sem a mover nem a ativar.
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        // Em ecra inteiro o GPUI tira a moldura toda, e e ele que a repoe.
        if native() && style & WS_SYSMENU != 0 && style & WS_CAPTION != WS_CAPTION {
            SetWindowLongW(hwnd, GWL_STYLE, (style | WS_CAPTION) as i32);
        }
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_NOOWNERZORDER
                | SWP_NOACTIVATE,
        );
    }
}

/// Altura da barra em pixeis logicos: segue a escala da interface, com juizo.
pub fn height(percent: u8) -> f32 {
    (27.0 * f32::from(percent) / 100.0)
        .clamp(26.0, 32.0)
        .round()
}

/// A altura arredondada a pixeis fisicos inteiros; 0 em ecra inteiro.
pub fn strip(percent: u8, scale_factor: f32, fullscreen: bool) -> f32 {
    if fullscreen {
        0.0
    } else {
        (height(percent) * scale_factor).round() / scale_factor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Min,
    Max,
    Close,
}

impl Button {
    pub const ALL: [Button; 3] = [Button::Min, Button::Max, Button::Close];

    fn code(self) -> u32 {
        match self {
            Button::Min => HTMINBUTTON,
            Button::Max => HTMAXBUTTON,
            Button::Close => HTCLOSE,
        }
    }

    fn from_code(code: u32) -> Option<Button> {
        Button::ALL.into_iter().find(|b| b.code() == code)
    }

    /// O comando do sistema: o mesmo caminho do menu da janela e do Alt+F4.
    pub fn command(self, maximized: bool) -> u32 {
        match self {
            Button::Min => SC_MINIMIZE,
            Button::Max if maximized => SC_RESTORE,
            Button::Max => SC_MAXIMIZE,
            Button::Close => SC_CLOSE,
        }
    }
}

/// A area de clique de um botao, encostada a direita e da altura toda da barra.
pub fn button_area(button: Button, width: f32, strip: f32) -> Rect {
    let w = (strip * 1.25).round();
    let from_right = match button {
        Button::Min => 3.0,
        Button::Max => 2.0,
        Button::Close => 1.0,
    };
    rect(width - from_right * w, 0.0, w, strip)
}

/// O codigo de teste de um ponto da area de cliente (pixeis fisicos). `frame` e a
/// largura da margem de redimensionar; maximizada, nao ha margem nenhuma.
pub fn hit(x: f32, y: f32, width: f32, strip: f32, frame: f32, maximized: bool) -> u32 {
    if strip <= 0.0 || y < 0.0 {
        return HTCLIENT;
    }
    let button = Button::ALL
        .into_iter()
        .find(|&b| button_area(b, width, strip).contains(x, y.min(strip - 0.5)))
        .filter(|_| y < strip);
    if !maximized {
        // Sobre os botoes a margem de cima e so metade, para nao os comer.
        let edge = if button.is_some() {
            (frame / 2.0).floor()
        } else {
            frame
        };
        if y < edge || (y < frame && (x < frame || x >= width - frame)) {
            return if x < frame {
                HTTOPLEFT
            } else if x >= width - frame {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
    }
    match button {
        Some(b) => b.code(),
        None if y < strip => HTCAPTION,
        None => HTCLIENT,
    }
}

/// A barra em pixeis fisicos (0: sem barra), dita a cada quadro.
static STRIP: AtomicU32 = AtomicU32::new(0);
/// Codigo de teste do botao debaixo do rato e do carregado (0: nenhum).
static HOVER: AtomicU8 = AtomicU8::new(0);
static PRESSED: AtomicU8 = AtomicU8::new(0);
/// Instantaneo da margem usada no ultimo teste, para os ensaios.
static FRAME: AtomicI32 = AtomicI32::new(0);
static REDRAW: OnceLock<async_channel::Sender<()>> = OnceLock::new();

/// Recebe um aviso sempre que um botao muda de estado.
pub fn redraws() -> async_channel::Receiver<()> {
    let (tx, rx) = async_channel::bounded(1);
    let _ = REDRAW.set(tx);
    rx
}

pub fn set_strip(px: f32) {
    STRIP.store(px.round().max(0.0) as u32, Relaxed);
}

/// Nenhum botao debaixo do rato nem carregado.
pub fn let_go() {
    set(&HOVER, None);
    set(&PRESSED, None);
}

pub fn hovered() -> Option<Button> {
    Button::from_code(HOVER.load(Relaxed).into())
}

pub fn pressed() -> Option<Button> {
    Button::from_code(PRESSED.load(Relaxed).into())
}

fn set(state: &AtomicU8, button: Option<Button>) -> bool {
    let code = button.map_or(0, |b| b.code() as u8);
    let changed = state.swap(code, Relaxed) != code;
    if changed && let Some(tx) = REDRAW.get() {
        let _ = tx.try_send(());
    }
    changed
}

/// Codigos em que o ponteiro continua a ser o do Orbe (nas margens fica o do Windows,
/// com as setas de redimensionar).
pub fn own_cursor(code: u32) -> bool {
    if native() {
        return code == HTCLIENT;
    }
    matches!(
        code,
        HTCLIENT | HTCAPTION | HTMINBUTTON | HTMAXBUTTON | HTCLOSE
    )
}

fn resizable(hwnd: HWND) -> bool {
    // SAFETY: leitura do estilo da nossa janela. Em ecra inteiro o GPUI tira a moldura.
    unsafe { GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0 }
}

fn frame(hwnd: HWND) -> i32 {
    // SAFETY: consultas sem ponteiros.
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

fn hit_test(hwnd: HWND, lp: LPARAM) -> u32 {
    // Os lados e o fundo tem as margens do Windows, fora da area de cliente.
    // SAFETY: a janela e nossa; as estruturas sao locais.
    unsafe {
        let code = DefWindowProcW(hwnd, WM_NCHITTEST, 0, lp) as u32;
        if matches!(
            code,
            HTLEFT | HTRIGHT | HTBOTTOM | HTBOTTOMLEFT | HTBOTTOMRIGHT
        ) {
            return code;
        }
        let mut p = POINT {
            x: i32::from(lp as u32 as u16 as i16),
            y: i32::from((lp as u32 >> 16) as u16 as i16),
        };
        let mut client = std::mem::zeroed::<RECT>();
        if ScreenToClient(hwnd, &mut p) == 0 || GetClientRect(hwnd, &mut client) == 0 {
            return code;
        }
        if p.x < 0 || p.x >= client.right || p.y >= client.bottom {
            return code;
        }
        let frame = frame(hwnd);
        FRAME.store(frame, Relaxed);
        hit(
            p.x as f32,
            p.y as f32,
            client.right as f32,
            STRIP.load(Relaxed) as f32,
            frame as f32,
            IsZoomed(hwnd) != 0,
        )
    }
}

/// Com a barra de tarefas escondida automaticamente, uma janela maximizada deixa-lhe
/// 2 pixeis para ela poder voltar.
fn keep_taskbar_reachable(hwnd: HWND, params: &mut NCCALCSIZE_PARAMS) {
    // SAFETY: as estruturas sao locais e do tamanho indicado.
    unsafe {
        let mut info = std::mem::zeroed::<MONITORINFO>();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return;
        }
        let client = &mut params.rgrc[0];
        for edge in [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM] {
            let mut bar = std::mem::zeroed::<APPBARDATA>();
            bar.cbSize = size_of::<APPBARDATA>() as u32;
            bar.uEdge = edge;
            bar.rc = info.rcMonitor;
            if SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut bar) == 0 {
                continue;
            }
            match edge {
                ABE_LEFT => client.left += 2,
                ABE_TOP => client.top += 2,
                ABE_RIGHT => client.right -= 2,
                _ => client.bottom -= 2,
            }
        }
    }
}

fn track_leave(hwnd: HWND) {
    let mut t = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: a estrutura e local e a janela e nossa.
    unsafe { TrackMouseEvent(&mut t) };
}

/// O menu da janela no ponto do ecra pedido. Numa barra propria o Windows nao o abre
/// sozinho com o botao direito.
fn system_menu(hwnd: HWND, at: LPARAM) {
    // SAFETY: o menu e o da nossa janela; o comando escolhido e-lhe devolvido.
    unsafe {
        let menu = GetSystemMenu(hwnd, 0);
        if menu.is_null() {
            return;
        }
        let zoomed = IsZoomed(hwnd) != 0;
        for (command, on) in [
            (SC_RESTORE, zoomed),
            (SC_MOVE, !zoomed),
            (SC_SIZE, !zoomed),
            (SC_MAXIMIZE, !zoomed),
            (SC_MINIMIZE, true),
        ] {
            EnableMenuItem(menu, command, if on { MF_ENABLED } else { MF_GRAYED });
        }
        SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            i32::from(at as u32 as u16 as i16),
            i32::from((at as u32 >> 16) as u16 as i16),
            0,
            hwnd,
            std::ptr::null(),
        );
        if chosen != 0 {
            PostMessageW(hwnd, WM_SYSCOMMAND, chosen as WPARAM, 0);
        }
    }
}

/// Chamado pela subclasse da janela. `Some`: ja respondido. `original` e o
/// procedimento que a janela tinha; `forced` e um ensaio (sem rato verdadeiro).
///
/// # Safety
/// So pode ser chamado de dentro do procedimento desta janela.
pub unsafe fn message(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    forced: bool,
    original: impl Fn() -> LRESULT,
) -> Option<LRESULT> {
    let code = wp as u32;
    // SAFETY: a janela e nossa e as mensagens sao as que o Windows acabou de entregar.
    unsafe {
        if msg == APPLY_FRAME {
            apply_frame(hwnd);
            return Some(0);
        }
        if native() {
            return match msg {
                WM_NCCALCSIZE | WM_NCHITTEST | WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN
                | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP | WM_NCRBUTTONDOWN | WM_NCRBUTTONUP
                | WM_NCRBUTTONDBLCLK | WM_NCMBUTTONDOWN | WM_NCMBUTTONUP | WM_NCMBUTTONDBLCLK => {
                    Some(DefWindowProcW(hwnd, msg, wp, lp))
                }
                _ => None,
            };
        }
        match msg {
            WM_NCHITTEST if resizable(hwnd) => Some(hit_test(hwnd, lp) as LRESULT),
            WM_NCCALCSIZE if wp != 0 => {
                let result = original();
                if resizable(hwnd) && IsZoomed(hwnd) != 0 {
                    keep_taskbar_reachable(hwnd, &mut *(lp as *mut NCCALCSIZE_PARAMS));
                }
                Some(result)
            }
            WM_NCMOUSEMOVE => {
                set(&HOVER, Button::from_code(code));
                if !forced {
                    track_leave(hwnd);
                }
                None
            }
            WM_NCMOUSELEAVE => {
                // Num ensaio o rato verdadeiro esta noutro sitio e nao conta.
                if !forced {
                    set(&HOVER, None);
                    set(&PRESSED, None);
                    crate::oscursor::release();
                }
                None
            }
            WM_MOUSEMOVE => {
                set(&HOVER, None);
                None
            }
            WM_LBUTTONUP => {
                set(&PRESSED, None);
                None
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => match Button::from_code(code) {
                // Os botoes sao nossos: o Windows desenharia os dele por cima.
                Some(b) => {
                    set(&PRESSED, Some(b));
                    crate::oscursor::press();
                    Some(0)
                }
                // Arrastar, maximizar e redimensionar sao do Windows, sem passar pelo
                // GPUI (que tomaria isto por um clique no ecra).
                None => Some(DefWindowProcW(hwnd, msg, wp, lp)),
            },
            WM_NCLBUTTONUP => {
                let was = pressed();
                set(&PRESSED, None);
                crate::oscursor::release();
                match Button::from_code(code) {
                    Some(b) => {
                        if was == Some(b) {
                            let command = b.command(IsZoomed(hwnd) != 0);
                            PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, lp);
                        }
                        Some(0)
                    }
                    None => Some(DefWindowProcW(hwnd, msg, wp, lp)),
                }
            }
            // Botao direito na barra: o menu do sistema (e nunca "voltar" no ecra).
            WM_NCRBUTTONUP if code == HTCAPTION => {
                system_menu(hwnd, lp);
                Some(0)
            }
            WM_NCRBUTTONDOWN | WM_NCRBUTTONUP | WM_NCRBUTTONDBLCLK | WM_NCMBUTTONDOWN
            | WM_NCMBUTTONUP | WM_NCMBUTTONDBLCLK => Some(DefWindowProcW(hwnd, msg, wp, lp)),
            _ => None,
        }
    }
}

/// O que fazer a um pedido de fecho (botao, Alt+F4 ou barra de tarefas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    Now,
    /// Esconder na bandeja: o programa continua.
    Tray,
    /// Abrir a pergunta do "Sair".
    Ask,
    /// A pergunta ja esta a vista: a janela fica a espera da resposta.
    Wait,
}

/// `tray` manda em tudo: ir para a bandeja nao se confirma.
pub fn on_close(tray: bool, confirm: bool, asking: bool) -> Close {
    match (tray, confirm, asking) {
        (true, _, _) => Close::Tray,
        (false, false, _) => Close::Now,
        (false, true, false) => Close::Ask,
        (false, true, true) => Close::Wait,
    }
}

/// O que a barra precisa de saber para se desenhar.
#[derive(Debug, Clone, Copy, Default)]
pub struct State {
    pub active: bool,
    pub maximized: bool,
    /// Entrada e configuracao: o cabecalho por baixo e o azul vivo do fundo.
    pub login: bool,
    pub hovered: Option<Button>,
    pub pressed: Option<Button>,
}

fn mix(a: gpui::Rgba, b: gpui::Rgba, t: f32) -> gpui::Rgba {
    crate::theme::Mix::mix(a, b, t)
}

/// Desenha em pixeis logicos; `ui` tem a largura da janela e a altura da barra.
pub fn draw(ui: &mut Ui, s: State) {
    let th = ui.theme;
    let (w, h) = (ui.w, ui.h);
    // Aco escovado no tom do topo dos ecras, para parecer parte do cabecalho.
    let base = if s.login {
        mix(th.bg[0], th.login_base, 0.65)
    } else {
        th.bg[0]
    };
    let base = if s.active {
        base
    } else {
        let grey = (base.r + base.g + base.b) / 3.0;
        mix(
            base,
            gpui::Rgba {
                r: grey,
                g: grey,
                b: grey,
                a: 1.0,
            },
            0.7,
        )
    };
    let lift = if th.dark { 0.6 } else { 1.0 };
    ui.quad(
        rect(0.0, 0.0, w, h),
        Style::vertical(&[
            (0.0, mix(base, white(), 0.34 * lift)),
            (0.45, mix(base, white(), 0.16 * lift)),
            (0.55, mix(base, white(), 0.07 * lift)),
            (1.0, mix(base, white(), 0.01)),
        ]),
    );
    // O escovado: fios finos, claros e escuros, alternados sem regularidade.
    let line = 1.0 / ui.px;
    let mut y = 2.0 * line;
    let mut i = 0usize;
    while y < h - 2.0 {
        let a = [0.07, 0.02, 0.045, 0.0, 0.055, 0.015, 0.03][i % 7];
        ui.fill(rect(0.0, y, w, line), rgba(0xffffff, a));
        ui.fill(rect(0.0, y + line, w, line), rgba(0x0a1430, a * 0.55));
        y += 3.0 * line;
        i += 1;
    }
    ui.fill(rect(0.0, 0.0, w, line), rgba(0xffffff, 0.45 * lift));
    ui.fill(rect(0.0, h - 1.0, w, 1.0), rgba(0x0e1c44, 0.75));

    let dim = if s.active { 1.0 } else { 0.55 };
    ui.layer(dim, 0.0, 0.0);
    let side = 16.0;
    ui.svg(
        "logo",
        rect(9.0, (h - 1.0 - side) / 2.0, side, side),
        white(),
    );
    ui.text(Text::new("Orbe", rect(31.0, 0.0, 80.0, h - 1.0), 13.0).outline());

    for button in Button::ALL {
        draw_button(ui, s, button, button_area(button, w, h));
    }
}

fn draw_button(ui: &mut Ui, s: State, button: Button, area: Rect) {
    let th = ui.theme;
    let hover = s.hovered == Some(button);
    let down = s.pressed == Some(button) && hover;
    let d = (area.h - 8.0).round();
    let r = rect(
        area.cx() - d / 2.0,
        ((area.h - 1.0 - d) / 2.0).round() + if down { 0.8 } else { 0.0 },
        d,
        d,
    );
    let mut body = th.button;
    if button == Button::Close && (hover || down) {
        body = [rgb(0xcb7a80), rgb(0xa9464f), rgb(0x8c343e)];
    } else if hover {
        body = body.map(|c| mix(c, white(), 0.24));
    }
    if down {
        body = body.map(|c| mix(c, rgb(0x0a1230), 0.3));
    }
    // Aro marinho grosso, corpo de gel e a luz de cima.
    let ring = if hover {
        rgb(0xd8f3ff)
    } else {
        rgba(0xffffff, 0.45)
    };
    ui.quad(r.inset(-2.0), Style::solid(ring).radius(d / 2.0 + 2.0));
    ui.quad(
        r.inset(-1.0),
        Style::solid(rgb(0x10214d)).radius(d / 2.0 + 1.0),
    );
    ui.quad(
        r.inset(0.5),
        Style::vertical(&[(0.0, body[0]), (0.5, body[1]), (1.0, body[2])]).radius(d / 2.0),
    );
    let gloss = rect(r.x + d * 0.18, r.y + 1.0, d * 0.64, d * 0.36);
    ui.quad(
        gloss,
        Style::vertical(&[
            (0.0, rgba(0xffffff, if down { 0.2 } else { 0.55 })),
            (1.0, rgba(0xffffff, 0.04)),
        ])
        .radius(gloss.h / 2.0),
    );
    let (cx, cy) = (r.cx(), r.cy());
    let u = d / 18.0;
    let stroke = |ui: &mut Ui, pts: Vec<(f32, f32)>, closed: bool| {
        ui.op(crate::ui::Op::Stroke {
            pts: pts
                .into_iter()
                .map(|(x, y)| (cx + x * u, cy + y * u))
                .collect(),
            width: 1.7 * u,
            color: white(),
            closed,
        });
    };
    let square = |x: f32, y: f32, side: f32| {
        vec![(x, y), (x + side, y), (x + side, y + side), (x, y + side)]
    };
    match button {
        Button::Min => stroke(ui, vec![(-4.0, 2.6), (4.0, 2.6)], false),
        Button::Max if s.maximized => {
            stroke(ui, square(-4.2, -1.6, 5.8), true);
            stroke(
                ui,
                vec![
                    (-1.6, -1.8),
                    (-1.6, -4.2),
                    (4.2, -4.2),
                    (4.2, 1.6),
                    (1.8, 1.6),
                ],
                false,
            );
        }
        Button::Max => stroke(ui, square(-3.6, -3.6, 7.2), true),
        Button::Close => {
            stroke(ui, vec![(-3.4, -3.4), (3.4, 3.4)], false);
            stroke(ui, vec![(3.4, -3.4), (-3.4, 3.4)], false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 1280 pixeis de largo, barra de 27, margem de 8.
    fn at(x: f32, y: f32, maximized: bool) -> u32 {
        hit(x, y, 1280.0, 27.0, 8.0, maximized)
    }

    #[test]
    fn restored_window_has_edges_caption_and_buttons() {
        assert_eq!(at(0.0, 0.0, false), HTTOPLEFT);
        assert_eq!(at(7.0, 7.0, false), HTTOPLEFT);
        assert_eq!(at(640.0, 2.0, false), HTTOP);
        assert_eq!(at(1279.0, 0.0, false), HTTOPRIGHT);
        assert_eq!(at(1279.0, 6.0, false), HTTOPRIGHT);
        assert_eq!(at(3.0, 12.0, false), HTCAPTION);
        assert_eq!(at(640.0, 8.0, false), HTCAPTION);
        assert_eq!(at(640.0, 26.0, false), HTCAPTION);
        assert_eq!(at(640.0, 27.0, false), HTCLIENT);
        let w = (27.0f32 * 1.25).round();
        let middle = |from_right: f32| 1280.0 - w * from_right + w / 2.0;
        assert_eq!(at(middle(3.0), 14.0, false), HTMINBUTTON);
        assert_eq!(at(middle(2.0), 14.0, false), HTMAXBUTTON);
        assert_eq!(at(middle(1.0), 14.0, false), HTCLOSE);
        // Sobre os botoes a margem de cima e mais fina.
        assert_eq!(at(middle(2.0), 3.0, false), HTTOP);
        assert_eq!(at(middle(2.0), 4.0, false), HTMAXBUTTON);
        assert_eq!(at(middle(1.0), 30.0, false), HTCLIENT);
    }

    #[test]
    fn maximized_window_has_no_edges_and_the_corner_closes() {
        assert_eq!(at(0.0, 0.0, true), HTCAPTION);
        assert_eq!(at(640.0, 0.0, true), HTCAPTION);
        assert_eq!(at(1279.0, 0.0, true), HTCLOSE);
        assert_eq!(at(1279.0 - 34.0, 0.0, true), HTMAXBUTTON);
    }

    #[test]
    fn fullscreen_has_no_strip() {
        assert_eq!(strip(100, 1.0, true), 0.0);
        assert_eq!(hit(640.0, 0.0, 1280.0, 0.0, 8.0, false), HTCLIENT);
        assert_eq!(hit(1279.0, 5.0, 1280.0, 0.0, 8.0, true), HTCLIENT);
    }

    #[test]
    fn height_follows_the_scale_within_limits() {
        assert_eq!(height(80), 26.0);
        assert_eq!(height(100), 27.0);
        assert_eq!(height(150), 32.0);
        for sf in [1.0, 1.25, 1.5, 1.75] {
            let px = strip(100, sf, false) * sf;
            assert!((px - px.round()).abs() < 1e-3);
        }
    }

    #[test]
    fn buttons_send_the_system_commands() {
        assert_eq!(Button::Min.command(false), SC_MINIMIZE);
        assert_eq!(Button::Max.command(false), SC_MAXIMIZE);
        assert_eq!(Button::Max.command(true), SC_RESTORE);
        assert_eq!(Button::Close.command(false), SC_CLOSE);
        assert_eq!(Button::Close.command(true), SC_CLOSE);
    }

    #[test]
    fn closing_asks_only_when_the_setting_says_so() {
        assert_eq!(on_close(false, false, false), Close::Now);
        assert_eq!(on_close(false, false, true), Close::Now);
        assert_eq!(on_close(false, true, false), Close::Ask);
        assert_eq!(on_close(false, true, true), Close::Wait);
    }

    #[test]
    fn closing_to_the_tray_never_asks() {
        for confirm in [false, true] {
            for asking in [false, true] {
                assert_eq!(on_close(true, confirm, asking), Close::Tray);
            }
        }
    }

    #[test]
    fn screens_still_fit_under_the_strip() {
        use crate::layout::{MIN_H, MIN_W, unit_scale};
        // A menor janela (640x388) e as duas de sempre.
        for (w, h) in [(640.0f32, 388.0f32), (1280.0, 747.0), (1920.0, 1032.0)] {
            for percent in (80..=150).step_by(5) {
                let under = h - height(percent);
                let k = unit_scale(w, under, percent);
                assert!(w / k >= MIN_W - 0.01 && under / k >= MIN_H - 0.01);
            }
        }
    }

    #[test]
    fn resize_edges_keep_the_windows_arrows() {
        for c in [HTTOP, HTTOPLEFT, HTTOPRIGHT, HTLEFT, HTBOTTOMRIGHT] {
            assert!(!own_cursor(c));
        }
        for c in [HTCLIENT, HTCAPTION, HTMINBUTTON, HTMAXBUTTON, HTCLOSE] {
            assert!(own_cursor(c));
        }
    }
}
