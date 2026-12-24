//! Chamadas ao Windows: hora local, efeitos de animacao e captura da propria janela.

use crate::i18n::format;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct Local {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub weekday: u16,
    pub hour: u16,
    pub minute: u16,
}

impl From<SYSTEMTIME> for Local {
    fn from(t: SYSTEMTIME) -> Self {
        Local {
            year: t.wYear,
            month: t.wMonth,
            day: t.wDay,
            weekday: t.wDayOfWeek,
            hour: t.wHour,
            minute: t.wMinute,
        }
    }
}

impl Local {
    pub fn date(&self) -> String {
        format::date(self.day, self.month, self.year)
    }
    pub fn time(&self, twelve: bool) -> String {
        format::time(self.hour, self.minute, twelve)
    }
    pub fn weekday_short(&self) -> &'static str {
        format::weekday(self.weekday)
    }
}

pub fn local_now() -> Local {
    // SAFETY: GetLocalTime so escreve na estrutura passada.
    let mut t = unsafe { std::mem::zeroed::<SYSTEMTIME>() };
    unsafe { GetLocalTime(&mut t) };
    t.into()
}

pub fn local_from_unix(secs: i64) -> Local {
    let ticks = (secs.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    // SAFETY: as duas funcoes recebem ponteiros para estruturas locais validas.
    unsafe {
        let mut utc = std::mem::zeroed::<SYSTEMTIME>();
        let mut local = std::mem::zeroed::<SYSTEMTIME>();
        if FileTimeToSystemTime(&ft, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
        {
            return Local::default();
        }
        local.into()
    }
}

/// Idade do processo em milissegundos.
#[cfg(any(debug_assertions, feature = "script"))]
pub fn process_age_ms() -> f32 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exit, mut kernel, mut user, mut now) = (zero, zero, zero, zero, zero);
    // SAFETY: todos os ponteiros apontam para FILETIME validos.
    unsafe {
        if GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exit,
            &mut kernel,
            &mut user,
        ) == 0
        {
            return 0.0;
        }
        GetSystemTimeAsFileTime(&mut now);
    }
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    ticks(now).saturating_sub(ticks(created)) as f32 / 10_000.0
}

/// "Efeitos de animacao" nas definicoes de acessibilidade do Windows.
pub fn animations_enabled() -> bool {
    let mut on: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION escreve um BOOL.
    let ok =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    ok == 0 || on != 0
}

/// Fotografa a area de cliente de uma janela deste processo (mesmo tapada por outras).
#[cfg(any(debug_assertions, feature = "script"))]
pub fn capture(hwnd: isize) -> Option<image::RgbaImage> {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleBitmap,
        CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect};

    const PW_RENDERFULLCONTENT: u32 = 2;
    let hwnd = hwnd as HWND;
    // SAFETY: os objetos GDI sao criados, usados e libertados aqui; os buffers tem o tamanho pedido.
    unsafe {
        let mut win = std::mem::zeroed::<RECT>();
        let mut client = std::mem::zeroed::<RECT>();
        let mut origin = POINT { x: 0, y: 0 };
        if GetWindowRect(hwnd, &mut win) == 0 || GetClientRect(hwnd, &mut client) == 0 {
            return None;
        }
        ClientToScreen(hwnd, &mut origin);
        let (w, h) = (win.right - win.left, win.bottom - win.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp);
        let ok = PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT);
        SelectObject(dc, old);
        let mut info = std::mem::zeroed::<BITMAPINFO>();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            px.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        if ok == 0 || lines == 0 {
            return None;
        }
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        let full = image::RgbaImage::from_raw(w as u32, h as u32, px)?;
        // Com a barra do Windows, a fotografia leva-a (o que se ve, sem as sombras).
        let mut seen = std::mem::zeroed::<RECT>();
        let framed = crate::titlebar::native()
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&raw mut seen).cast(),
                size_of::<RECT>() as u32,
            ) == 0
            && client.bottom < h;
        let (x, y, cw, ch) = if framed {
            (
                seen.left - win.left,
                seen.top - win.top,
                seen.right - seen.left,
                seen.bottom - seen.top,
            )
        } else {
            (
                origin.x - win.left,
                origin.y - win.top,
                client.right,
                client.bottom,
            )
        };
        Some(
            image::imageops::crop_imm(
                &full,
                x.max(0) as u32,
                y.max(0) as u32,
                cw.max(1) as u32,
                ch.max(1) as u32,
            )
            .to_image(),
        )
    }
}

/// Barra de titulo do Windows clara ou escura.
pub fn dark_title(hwnd: isize, dark: bool) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let on = i32::from(dark);
    // SAFETY: a janela e nossa e o atributo le um BOOL.
    unsafe {
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const on).cast(),
            size_of::<i32>() as u32,
        );
    }
}

/// A cor da barra do Windows e do seu texto (Windows 11; antes nao faz nada).
/// `None` devolve as do sistema.
pub fn caption_color(hwnd: isize, color: Option<u32>) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
    };
    const DEFAULT: u32 = 0xFFFF_FFFF;
    // COLORREF: 0x00BBGGRR.
    let bgr = color.map_or(DEFAULT, |rgb| {
        (rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16 & 0xff
    });
    let text = color.map_or(DEFAULT, |_| 0x00FF_FFFF);
    for (attribute, value) in [(DWMWA_CAPTION_COLOR, bgr), (DWMWA_TEXT_COLOR, text)] {
        // SAFETY: a janela e nossa e o atributo le um COLORREF.
        unsafe {
            DwmSetWindowAttribute(
                hwnd as HWND,
                attribute as u32,
                (&raw const value).cast(),
                size_of::<u32>() as u32,
            );
        }
    }
}

/// O identificador Win32 de uma janela do GPUI.
pub fn hwnd(window: &gpui::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Icone da janela e da barra de tarefas, do recurso 1 do executavel, no tamanho
/// certo para cada um.
pub fn set_icons(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON,
        SM_CXSMICON, SendMessageW, WM_SETICON,
    };
    // SAFETY: a janela e nossa; o icone partilhado nao se liberta.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let side = GetSystemMetrics(metric);
            let icon = LoadImageW(module, 1 as _, IMAGE_ICON, side, side, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(hwnd as HWND, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

/// Minimiza; sem tirar o foco a quem o tiver (o jogo que acabou de abrir).
pub fn minimize(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SW_MINIMIZE, SW_SHOWMINNOACTIVE, ShowWindowAsync,
    };
    let hwnd = hwnd as HWND;
    // SAFETY: o identificador e o da nossa janela.
    unsafe {
        let how = if GetForegroundWindow() == hwnd {
            SW_MINIMIZE
        } else {
            SW_SHOWMINNOACTIVE
        };
        ShowWindowAsync(hwnd, how);
    }
}

/// Esta minimizada?
pub fn minimized(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    // SAFETY: o identificador e o da nossa janela.
    unsafe { IsIconic(hwnd as windows_sys::Win32::Foundation::HWND) != 0 }
}

/// Repoe a janela e pede a frente. Se o Windows recusar, pisca na barra de tarefas;
/// nao se forca. Com `front` falso so a repoe, sem a ativar.
pub fn restore(hwnd: isize, front: bool) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SW_SHOWNOACTIVATE, SetForegroundWindow, ShowWindowAsync,
    };
    let hwnd = hwnd as HWND;
    // SAFETY: o identificador e o da nossa janela.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, if front { SW_RESTORE } else { SW_SHOWNOACTIVATE });
        }
        if front {
            SetForegroundWindow(hwnd);
        }
    }
}

/// Esconde a janela enquanto o programa novo nao confirma.
pub fn hide(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindowAsync};
    // SAFETY: o identificador e o da nossa janela.
    unsafe { ShowWindowAsync(hwnd as HWND, SW_HIDE) };
}

/// Mostra a janela escondida; com `front` falso, sem a ativar.
pub fn show(hwnd: isize, front: bool) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_SHOW, SW_SHOWNA, ShowWindowAsync};
    // SAFETY: o identificador e o da nossa janela.
    unsafe { ShowWindowAsync(hwnd as HWND, if front { SW_SHOW } else { SW_SHOWNA }) };
}

/// Deixa o processo `pid` (que arrancamos) vir para a frente.
pub fn allow_foreground(pid: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    // SAFETY: so recebe um numero.
    unsafe { AllowSetForegroundWindow(pid) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_clocks() {
        let at = |hour| Local {
            hour,
            minute: 5,
            ..Local::default()
        };
        assert_eq!(at(22).time(false), "22:05");
        assert_eq!(at(22).time(true), "10:05 PM");
        assert_eq!(at(0).time(true), "12:05 AM");
        assert_eq!(at(12).time(true), "12:05 PM");
    }
}
