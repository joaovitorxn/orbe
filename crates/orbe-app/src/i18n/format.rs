//! Numeros, unidades, datas, horas e ordenacao de cada idioma.

use super::{Lang, lang, strings as msg};

/// Separadores: (milhares, decimal).
fn marks(l: Lang) -> (char, char) {
    match l {
        Lang::Pt | Lang::Es => ('.', ','),
        _ => (',', '.'),
    }
}

/// Numero com no maximo uma casa decimal.
pub fn number(v: f64) -> String {
    let (group, point) = marks(lang());
    let tenths = (v * 10.0).round() as u64;
    let (int, frac) = (tenths / 10, tenths % 10);
    let digits = int.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(group);
        }
        out.push(c);
    }
    if frac != 0 {
        out.push(point);
        out.push(char::from(b'0' + frac as u8));
    }
    out
}

pub fn hours(seconds: u64) -> String {
    msg::hours_value(number(seconds as f64 / 3600.0))
}

pub fn size(bytes: Option<u64>) -> String {
    match bytes {
        None => "—".into(),
        Some(b) => {
            let gb = b as f64 / f64::from(1u32 << 30);
            // Acima de 1024 GB a coluna nao chega: passa a TB.
            if gb.round() >= 1024.0 {
                format!("{} TB", number(gb / 1024.0))
            } else if gb >= 10.0 {
                format!("{} GB", number(gb.round()))
            } else if gb >= 0.1 {
                format!("{} GB", number(gb))
            } else {
                format!("{} MB", number((b as f64 / f64::from(1u32 << 20)).round()))
            }
        }
    }
}

pub fn date(day: u16, month: u16, year: u16) -> String {
    match lang() {
        Lang::Pt | Lang::Es => format!("{day:02}/{month:02}/{year}"),
        Lang::En => format!("{month:02}/{day:02}/{year}"),
        Lang::Ja | Lang::Zh => format!("{year}/{month:02}/{day:02}"),
        Lang::Ko => format!("{year}. {month:02}. {day:02}."),
    }
}

/// `22:05`; no relogio de 12 horas, `10:05 PM`, `午後10:05`...
pub fn time(hour: u16, minute: u16, twelve: bool) -> String {
    if !twelve {
        return format!("{hour:02}:{minute:02}");
    }
    let clock = format!("{}:{minute:02}", (hour + 11) % 12 + 1);
    if hour < 12 {
        msg::time_am(clock)
    } else {
        msg::time_pm(clock)
    }
}

/// Domingo e 0.
pub fn weekday(day: u16) -> &'static str {
    let all = [
        msg::sunday,
        msg::monday,
        msg::tuesday,
        msg::wednesday,
        msg::thursday,
        msg::friday,
        msg::saturday,
    ];
    all[usize::from(day) % 7]()
}

/// Katakana de meia largura para a largura normal (com as marcas juntas).
pub fn widen_kana(s: &str) -> std::borrow::Cow<'_, str> {
    use windows_sys::Win32::Globalization::{LCMAP_FULLWIDTH, LCMapStringEx};
    if !s.chars().any(|c| ('\u{ff61}'..='\u{ff9f}').contains(&c)) {
        return s.into();
    }
    let wide: Vec<u16> = s.encode_utf16().collect();
    let locale: Vec<u16> = "ja-JP".encode_utf16().chain([0]).collect();
    let mut out = vec![0u16; wide.len() * 2];
    // SAFETY: os comprimentos sao os dos buffers.
    let n = unsafe {
        LCMapStringEx(
            locale.as_ptr(),
            LCMAP_FULLWIDTH,
            wide.as_ptr(),
            wide.len() as i32,
            out.as_mut_ptr(),
            out.len() as i32,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    };
    if n <= 0 {
        return s.into();
    }
    String::from_utf16_lossy(&out[..n as usize]).into()
}

/// Chave de ordenacao alfabetica do idioma atual (ja sem acentos nem maiusculas,
/// ver `library::normalize`): os bytes comparam-se diretamente.
pub fn sort_key(s: &str) -> Vec<u8> {
    use windows_sys::Win32::Globalization::{
        LCMAP_SORTKEY, LCMapStringEx, NORM_IGNOREKANATYPE, NORM_IGNOREWIDTH, SORT_DIGITSASNUMBERS,
    };
    if s.is_empty() {
        return Vec::new();
    }
    let wide: Vec<u16> = s.encode_utf16().collect();
    let locale: Vec<u16> = lang().locale().encode_utf16().chain([0]).collect();
    // Numeros pelo valor: "2" antes de "11".
    let flags = LCMAP_SORTKEY | NORM_IGNOREWIDTH | NORM_IGNOREKANATYPE | SORT_DIGITSASNUMBERS;
    let call = |out: *mut u8, len: i32| {
        // SAFETY: os comprimentos sao os dos buffers; com LCMAP_SORTKEY a saida
        // conta-se em bytes.
        unsafe {
            LCMapStringEx(
                locale.as_ptr(),
                flags,
                wide.as_ptr(),
                wide.len() as i32,
                out.cast(),
                len,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        }
    };
    let n = call(std::ptr::null_mut(), 0);
    if n <= 0 {
        return s.as_bytes().to_vec();
    }
    let mut key = vec![0u8; n as usize];
    call(key.as_mut_ptr(), n);
    key
}
