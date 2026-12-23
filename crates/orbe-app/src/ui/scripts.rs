//! Que tipo de letra escreve cada caracter, e onde se pode partir uma linha.
//! O M PLUS embutido cobre latim e japones; coreano e chines usam os do Windows.

use crate::i18n::Lang;

pub const MPLUS: &str = "Rounded Mplus 1c";
pub const KOREAN: &str = "Malgun Gothic";
pub const CHINESE: &str = "Microsoft YaHei UI";
/// Para o que o M PLUS embutido nao tem (nomes de jogos em qualquer escrita).
pub const JAPANESE_FALLBACK: &str = "Yu Gothic UI";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Font {
    pub family: &'static str,
    /// Escrita asiatica: sem espacamento entre letras.
    pub cjk: bool,
}

fn hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{a960}'..='\u{a97f}'
        | '\u{ac00}'..='\u{d7ff}' | '\u{ffa0}'..='\u{ffdc}')
}

fn kana(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff66}'..='\u{ff9f}')
}

/// Ideogramas, pontuacao CJK e formas de largura total: os que mudam de desenho
/// conforme o idioma.
fn han(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{303f}' | '\u{3200}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe4f}' | '\u{ff00}'..='\u{ff65}'
        | '\u{ffe0}'..='\u{ffe6}' | '\u{20000}'..='\u{3ffff}')
}

pub fn font(c: char, lang: Lang) -> Font {
    let cjk = |family| Font { family, cjk: true };
    if hangul(c) {
        cjk(KOREAN)
    } else if kana(c) {
        cjk(MPLUS)
    } else if han(c) {
        match lang {
            Lang::Zh => cjk(CHINESE),
            Lang::Ko => cjk(KOREAN),
            _ => cjk(MPLUS),
        }
    } else {
        Font {
            family: MPLUS,
            cjk: false,
        }
    }
}

/// Os pedacos seguidos com o mesmo tipo de letra. Os espacos ficam com o anterior.
pub fn segments(s: &str, lang: Lang) -> Vec<(std::ops::Range<usize>, Font)> {
    let mut out: Vec<(std::ops::Range<usize>, Font)> = Vec::new();
    for (i, c) in s.char_indices() {
        let end = i + c.len_utf8();
        match out.last_mut() {
            Some((r, f)) if c == ' ' || *f == font(c, lang) => r.end = end,
            _ => out.push((i..end, font(c, lang))),
        }
    }
    out
}

/// Nao comeca uma linha.
fn no_start(c: char) -> bool {
    "、。，．！？：；）」』】〉》”’…‥ー々ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ・%"
        .contains(c)
}

/// Nao acaba uma linha.
fn no_end(c: char) -> bool {
    "（「『【〈《“‘".contains(c)
}

/// Os pontos (em bytes) onde a linha pode partir: nos espacos, e entre caracteres
/// japoneses e chineses (o coreano parte nos espacos).
fn breaks(s: &str) -> Vec<usize> {
    let ideographic = |c: char| (kana(c) || han(c)) && !hangul(c);
    let mut out = Vec::new();
    let mut before: Option<char> = None;
    for (i, c) in s.char_indices() {
        if let Some(b) = before
            && c != ' '
            && (b == ' ' || (ideographic(b) || ideographic(c)) && !no_start(c) && !no_end(b))
        {
            out.push(i);
        }
        before = Some(c);
    }
    out
}

/// Parte `s` em linhas de largura ate `max`. Uma palavra maior do que a linha fica
/// sozinha (e leva reticencias ao desenhar).
pub fn wrap(s: &str, max: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let points = breaks(s);
    let mut start = 0;
    while start < s.len() {
        let rest = s[start..].trim_end();
        if width(rest) <= max {
            lines.push(rest.to_string());
            break;
        }
        let mut next = points.iter().copied().filter(|&p| p > start);
        let Some(mut cut) = next.next() else {
            lines.push(rest.to_string());
            break;
        };
        for p in next {
            if width(s[start..p].trim_end()) > max {
                break;
            }
            cut = p;
        }
        lines.push(s[start..cut].trim_end().to_string());
        start = cut;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_script_has_its_font() {
        let of = |s: &str, l| {
            segments(s, l)
                .into_iter()
                .map(|(r, f)| (s[r].to_string(), f.family))
                .collect::<Vec<_>>()
        };
        assert_eq!(of("Início 2", Lang::Pt), [("Início 2".into(), MPLUS)]);
        assert_eq!(
            of("설정 Orbe", Lang::Ko),
            [("설정 ".into(), KOREAN), ("Orbe".into(), MPLUS)]
        );
        assert_eq!(of("设置", Lang::Zh), [("设置".into(), CHINESE)]);
        assert_eq!(of("設定する", Lang::Ja), [("設定する".into(), MPLUS)]);
    }

    #[test]
    fn lines_break_at_spaces_and_between_ideographs() {
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(wrap("um dois tres", 7.0, w), ["um dois", "tres"]);
        // O ponto final nao abre linha.
        assert_eq!(wrap("設定を初期化。", 6.0, w), ["設定を初期", "化。"]);
        assert_eq!(wrap("게임 설정", 3.0, w), ["게임", "설정"]);
        assert_eq!(wrap("palavracomprida", 4.0, w), ["palavracomprida"]);
    }
}
