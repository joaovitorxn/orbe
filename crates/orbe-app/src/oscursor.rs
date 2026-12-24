//! O cursor do rato como cursor verdadeiro do Windows (sem atraso e sem redesenhos).
//! A janela e subclassada so para o `WM_SETCURSOR`: fora da area de cliente, sem o
//! foco ou desativada, responde o GPUI como sempre. Nada global e mexido, por isso
//! ao sair (ou num panico) o cursor do Windows volta sozinho.

use std::sync::OnceLock;
use std::time::Instant;

use std::sync::atomic::{
    AtomicBool, AtomicIsize, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed,
};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateBitmap, CreateDIBSection,
    DIB_RGB_COLORS, DeleteObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateIconIndirect, DestroyIcon, GWLP_WNDPROC, GetClientRect, GetCursor,
    GetCursorPos, GetForegroundWindow, HTCLIENT, ICONINFO, KillTimer, PostMessageW, SendMessageW,
    SetCursor, SetTimer, SetWindowLongPtrW, WM_APP, WM_DESTROY, WM_MOUSEMOVE, WM_SETCURSOR,
    WM_TIMER, WNDPROC, WindowFromPoint,
};

use crate::fx::{self, Shape};
use crate::pointer;
use crate::titlebar;

/// Pedido a nos proprios para aplicar o cursor fora de qualquer emprestimo do GPUI
/// (`WindowFromPoint` faz um `WM_NCHITTEST` sincrono).
const WM_REFRESH: u32 = WM_APP + 0x41;

static ORIGINAL: AtomicIsize = AtomicIsize::new(0);
static CURSOR: AtomicIsize = AtomicIsize::new(0);
static SIDE: AtomicU32 = AtomicU32::new(0);
/// Os quadros prontos: cada forma, fora e sobre algo clicavel.
const COUNT: usize = Shape::ALL.len() * 2;
static FRAMES: [AtomicIsize; COUNT] = [const { AtomicIsize::new(0) }; COUNT];
static SHOWN: AtomicUsize = AtomicUsize::new(0);
/// Instantes (ms do sistema) do ultimo carregar e largar; 0: nenhum.
static PRESSED: AtomicU64 = AtomicU64::new(0);
static RELEASED: AtomicU64 = AtomicU64::new(0);
static HOT: AtomicBool = AtomicBool::new(false);
/// Havia um botao da barra de titulo debaixo do rato.
static BAR: AtomicBool = AtomicBool::new(false);
static DRAGGING: AtomicBool = AtomicBool::new(false);
static MOTION: AtomicBool = AtomicBool::new(true);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// O temporizador so existe enquanto ha uma animacao a meio.
const TIMER: usize = 0x0b0b;
static TIMING: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Testes roteirizados: a janela nao tem o foco mas conta como se tivesse.
static FORCED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let cursor = CURSOR.load(Relaxed);
    // SAFETY: a janela e a nossa; `ORIGINAL` e o procedimento que ela tinha.
    unsafe {
        if msg == WM_REFRESH {
            if pointer_over(hwnd as isize) && WindowFromPoint(point()) == hwnd {
                ask(hwnd as isize);
            }
            return 0;
        }
        if msg == WM_TIMER && wp == TIMER {
            apply();
            return 0;
        }
        if msg == WM_DESTROY {
            KillTimer(hwnd, TIMER);
            SetCursor(std::ptr::null_mut());
            CURSOR.store(0, Relaxed);
            destroy(take(std::array::from_fn(|_| 0)));
        }
        if let Some(done) = crate::tray::message(hwnd, msg, wp, lp) {
            return done;
        }
        let original: WNDPROC = std::mem::transmute(ORIGINAL.load(Relaxed));
        let pass = || CallWindowProcW(original, hwnd, msg, wp, lp);
        if let Some(done) = titlebar::message(hwnd, msg, wp, lp, FORCED.load(Relaxed), pass) {
            return done;
        }
        if msg == WM_SETCURSOR
            && wp as HWND == hwnd
            && titlebar::own_cursor(lp as u32 & 0xffff)
            && cursor != 0
            && IsWindowEnabled(hwnd) != 0
            && (FORCED.load(Relaxed) || GetForegroundWindow() == hwnd)
        {
            SetCursor(if HIDDEN.load(Relaxed) {
                std::ptr::null_mut()
            } else {
                cursor as _
            });
            return 1;
        }
        pass()
    }
}

/// Subclassa a janela (uma so vez).
pub fn install(hwnd: isize, forced: bool) {
    force(forced);
    WINDOW.store(hwnd, Relaxed);
    if ORIGINAL.load(Relaxed) != 0 {
        return;
    }
    let ours = proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
    // SAFETY: a janela e nossa e esta chamada vem da sua thread.
    unsafe {
        let old = SetWindowLongPtrW(hwnd as HWND, GWLP_WNDPROC, ours as usize as isize);
        ORIGINAL.store(old, Relaxed);
    }
}

pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: GetCursorPos so escreve no ponto.
    (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
}

fn point() -> POINT {
    let (x, y) = cursor_pos().unwrap_or_default();
    POINT { x, y }
}

/// O rato esta dentro da area de cliente desta janela?
pub fn pointer_over(hwnd: isize) -> bool {
    let Some((x, y)) = cursor_pos() else {
        return false;
    };
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut o = POINT { x: 0, y: 0 };
    // SAFETY: so leituras sobre a nossa janela.
    unsafe {
        GetClientRect(hwnd as HWND, &mut r) != 0
            && ClientToScreen(hwnd as HWND, &mut o) != 0
            && (o.x..o.x + r.right).contains(&x)
            && (o.y..o.y + r.bottom).contains(&y)
    }
}

fn ask(hwnd: isize) {
    let lp = (HTCLIENT | (WM_MOUSEMOVE << 16)) as LPARAM;
    // SAFETY: mensagem sem ponteiros para a nossa janela.
    unsafe { SendMessageW(hwnd as HWND, WM_SETCURSOR, hwnd as WPARAM, lp) };
}

/// Aplica o cursor sem esperar que o rato se mexa.
pub fn refresh(hwnd: isize) {
    // SAFETY: mensagem sem ponteiros para a nossa janela.
    unsafe { PostMessageW(hwnd as HWND, WM_REFRESH, 0, 0) };
}

/// Testes: conta (ou nao) a janela como tendo o foco.
pub fn force(forced: bool) {
    FORCED.store(forced, Relaxed);
}

pub fn set_hidden(hidden: bool) {
    HIDDEN.store(hidden, Relaxed);
}

/// Um cursor com alfa a partir do desenho, com o bico como ponto ativo.
fn create(side: u32, shape: Shape, hot: bool) -> Option<isize> {
    let svg = pointer::mouse_svg(shape, hot);
    let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(side, side)?;
    let k = side as f32 / tree.size().width();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(k, k),
        &mut pm.as_mut(),
    );
    let image = crate::vector::straight(&pm);
    let (hx, hy) = pointer::hotspot(side);
    // SAFETY: o bitmap de 32 bits tem `side * side * 4` bytes; os objetos GDI sao
    // copiados por CreateIconIndirect e libertados aqui.
    unsafe {
        let mut info = std::mem::zeroed::<BITMAPINFO>();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = side as i32;
        info.bmiHeader.biHeight = -(side as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(
            std::ptr::null_mut(),
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if color.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (side * side * 4) as usize);
        for (d, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(image.pixels()) {
            *d = [s.0[2], s.0[1], s.0[0], s.0[3]];
        }
        let zeros = vec![0u8; (side.div_ceil(16) * 2 * side) as usize];
        let mask = CreateBitmap(side as i32, side as i32, 1, 1, zeros.as_ptr().cast());
        let icon = ICONINFO {
            fIcon: 0,
            xHotspot: hx,
            yHotspot: hy,
            hbmMask: mask,
            hbmColor: color,
        };
        let cursor = CreateIconIndirect(&icon);
        DeleteObject(color);
        DeleteObject(mask);
        (!cursor.is_null()).then_some(cursor as isize)
    }
}

fn take(new: [isize; COUNT]) -> [isize; COUNT] {
    std::array::from_fn(|i| FRAMES[i].swap(new[i], Relaxed))
}

fn destroy(frames: [isize; COUNT]) {
    for c in frames.into_iter().filter(|&c| c != 0) {
        // SAFETY: criado por nos e ja fora de uso.
        unsafe { DestroyIcon(c as _) };
    }
}

/// Milissegundos (nunca 0). O relogio do sistema so anda de 16 em 16.
fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Escolhe o quadro deste instante e liga ou desliga o temporizador.
fn apply() {
    let at = |a: &AtomicU64| Some(a.load(Relaxed)).filter(|&t| t != 0);
    let (shape, more) = fx::cursor_shape(
        at(&PRESSED),
        at(&RELEASED),
        now(),
        DRAGGING.load(Relaxed),
        MOTION.load(Relaxed),
    );
    let hot = HOT.load(Relaxed) || titlebar::hovered().is_some();
    let index = shape as usize * 2 + usize::from(hot);
    let new = FRAMES[index].load(Relaxed);
    let hwnd = WINDOW.load(Relaxed) as HWND;
    if new == 0 || hwnd.is_null() {
        return;
    }
    SHOWN.store(index, Relaxed);
    let old = CURSOR.swap(new, Relaxed);
    // SAFETY: janela e cursores nossos, na thread da janela.
    unsafe {
        // So se troca o que esta a vista se for um dos nossos.
        if old != new && !HIDDEN.load(Relaxed) && GetCursor() as isize == old {
            SetCursor(new as _);
        }
        // Rearmar um temporizador ligado adiava-o.
        if TIMING.swap(more, Relaxed) != more {
            if more {
                SetTimer(hwnd, TIMER, 10, None);
            } else {
                KillTimer(hwnd, TIMER);
            }
        }
    }
}

/// O botao esquerdo desceu.
pub fn press() {
    RELEASED.store(0, Relaxed);
    PRESSED.store(now(), Relaxed);
    apply();
}

pub fn release() {
    if PRESSED.load(Relaxed) != 0 && RELEASED.load(Relaxed) == 0 {
        RELEASED.store(now(), Relaxed);
        apply();
    }
}

/// Sobre algo clicavel, a arrastar, e se ha animacoes. Chamado tambem a cada
/// quadro: enquanto a janela se redesenha o `WM_TIMER`, o menos urgente das
/// mensagens, pode ficar a espera.
pub fn set_state(hot: bool, dragging: bool, motion: bool) {
    let changed = (HOT.swap(hot, Relaxed) != hot)
        | (DRAGGING.swap(dragging, Relaxed) != dragging)
        | (MOTION.swap(motion, Relaxed) != motion);
    if changed
        || TIMING.load(Relaxed)
        || titlebar::hovered().is_some() != BAR.swap(titlebar::hovered().is_some(), Relaxed)
    {
        apply();
    }
}

/// Refaz os cursores quando o DPI ou a escala mudam o tamanho.
pub fn set_size(hwnd: isize, side: u32) {
    if SIDE.load(Relaxed) == side {
        return;
    }
    let mut new = [0; COUNT];
    for (i, shape) in Shape::ALL.into_iter().enumerate() {
        for hot in [false, true] {
            let Some(c) = create(side, shape, hot) else {
                log::warn!("cursor não criado");
                destroy(new);
                return;
            };
            new[i * 2 + usize::from(hot)] = c;
        }
    }
    SIDE.store(side, Relaxed);
    WINDOW.store(hwnd, Relaxed);
    let old = take(new);
    let current = CURSOR.load(Relaxed);
    apply();
    // Se o cursor a vista era um dos antigos, troca-se antes de o destruir.
    // SAFETY: cursores nossos.
    unsafe {
        if current != 0 && GetCursor() as isize == current {
            SetCursor(CURSOR.load(Relaxed) as _);
        }
    }
    refresh(hwnd);
    destroy(old);
}

/// Prova para os testes: pede o cursor a janela como o Windows faria e devolve o que
/// ficou, com o ponto ativo e a imagem lida do proprio HCURSOR.
#[cfg(any(debug_assertions, feature = "script"))]
pub fn probe(hwnd: isize, file: &str) -> String {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetDIBits, ReleaseDC};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursor, GetIconInfo};

    ask(hwnd);
    let cursor = CURSOR.load(Relaxed);
    let side = SIDE.load(Relaxed);
    // SAFETY: os bitmaps devolvidos por GetIconInfo sao libertados aqui.
    unsafe {
        let current = GetCursor() as isize;
        let mut icon = std::mem::zeroed::<ICONINFO>();
        if GetIconInfo(cursor as _, &mut icon) == 0 {
            return "cursor=nenhum".into();
        }
        let mut info = std::mem::zeroed::<BITMAPINFO>();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = side as i32;
        info.bmiHeader.biHeight = -(side as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut px = vec![0u8; (side * side * 4) as usize];
        let dc = GetDC(std::ptr::null_mut());
        GetDIBits(
            dc,
            icon.hbmColor,
            0,
            side,
            px.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(std::ptr::null_mut(), dc);
        DeleteObject(icon.hbmColor);
        DeleteObject(icon.hbmMask);
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        if let Some(img) = image::RgbaImage::from_raw(side, side, px)
            && let Err(e) = img.save(file)
        {
            eprintln!("{file}: {e}");
        }
        format!(
            "quadro={:?}{} atual={} lado={side} bico=({},{}) cursor={}",
            Shape::ALL[SHOWN.load(Relaxed) / 2],
            if SHOWN.load(Relaxed) % 2 == 1 {
                "+sobre"
            } else {
                ""
            },
            if current == cursor {
                "proprio"
            } else if current == 0 {
                "escondido"
            } else {
                "windows"
            },
            icon.xHotspot,
            icon.yHotspot,
            icon.fIcon == 0,
        )
    }
}
