use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use super::format::{date, number, size, sort_key, time, weekday};
use super::strings as msg;
use super::*;
use crate::ui::scripts;

/// Os `{nomes}` de um molde.
fn placeholders(s: &str) -> BTreeSet<&str> {
    s.split('{')
        .skip(1)
        .filter_map(|p| p.split_once('}').map(|x| x.0))
        .collect()
}

#[test]
fn every_key_has_every_language_and_the_same_parameters() {
    let mut keys = HashSet::new();
    for e in msg::entries() {
        assert!(keys.insert(e.key), "{}: repetida", e.key);
        assert!(!e.context.is_empty(), "{}", e.key);
        let want: BTreeSet<&str> = e.params.iter().copied().collect();
        for (l, text) in Lang::ALL.iter().zip(e.text) {
            assert!(!text.trim().is_empty(), "{} {l:?}", e.key);
            // O portugues de "em falta" leva o artigo ja no nome.
            assert_eq!(placeholders(text), want, "{} {l:?}", e.key);
        }
    }
}

#[test]
fn portuguese_is_as_it_was() {
    set_lang(Lang::Pt);
    assert_eq!(msg::home(), "Início");
    assert_eq!(msg::settings(), "Ajustes");
    assert_eq!(msg::quit_question(), "Sair do Orbe?");
    assert_eq!(msg::restore_defaults(), "Restaurar padrão");
    assert_eq!(msg::player(), crate::settings::DEFAULT_NAME);
    assert_eq!(
        msg::play_by(launcher(LauncherId::Steam, Phrase::By)),
        "Jogar pela Steam."
    );
}

#[test]
fn counts_agree_with_the_number() {
    let cases = [
        (Lang::Pt, "1 jogo encontrado", "2 jogos encontrados"),
        (Lang::En, "1 game found", "2 games found"),
        (Lang::Es, "1 juego encontrado", "2 juegos encontrados"),
    ];
    for (l, one, two) in cases {
        set_lang(l);
        assert_eq!(msg::games_found(1), one);
        assert_eq!(msg::games_found(2), two);
    }
}

/// Particulas coreanas e japonesas que mudam com a ultima letra do nome nao
/// podem vir coladas a um nome: seriam precisas as duas formas.
#[test]
fn launcher_sentences_hold_for_all_eight() {
    for l in Lang::ALL {
        set_lang(l);
        for id in LauncherId::ALL {
            let lines = [
                msg::play_by(launcher(id, Phrase::By)),
                msg::opening_by(launcher(id, Phrase::By)),
                msg::open_failed(launcher(id, Phrase::By)),
                msg::games_of(launcher(id, Phrase::Of)),
                msg::launcher_missing(launcher(id, Phrase::Missing)),
                msg::reading_library(launcher(id, Phrase::The)),
                msg::scan_failed(launcher(id, Phrase::Of)),
            ];
            for line in lines {
                assert!(line.contains(id.name()), "{l:?} {line}");
                assert!(!line.contains('{'), "{l:?} {line}");
                if l == Lang::Ko {
                    for bad in ["은", "는", "이", "가", "을", "를", "로"] {
                        let glued = format!("{}{bad} ", id.name());
                        assert!(!line.contains(&glued), "{line}");
                    }
                }
            }
        }
    }
    set_lang(Lang::Pt);
    assert_eq!(launcher(LauncherId::Steam, Phrase::By), "pela Steam");
    assert_eq!(
        launcher(LauncherId::BattleNet, Phrase::By),
        "pelo Battle.net"
    );
    set_lang(Lang::Es);
    assert_eq!(
        msg::play_by(launcher(LauncherId::Steam, Phrase::By)),
        "Jugar en Steam."
    );
}

#[test]
fn old_warnings_are_not_shown_in_portuguese_elsewhere() {
    let old = [Problem::Legacy("Frase antiga.".into())];
    set_lang(Lang::Pt);
    assert_eq!(problems(LauncherId::Ea, &old).unwrap(), "Frase antiga.");
    set_lang(Lang::En);
    assert_ne!(problems(LauncherId::Ea, &old).unwrap(), "Frase antiga.");
    assert_eq!(problems(LauncherId::Ea, &[]), None);
}

#[test]
fn numbers_dates_and_clocks() {
    let cases = [
        (Lang::Pt, "1.234,5", "07/03/2026", "22:05", "10:05 PM"),
        (Lang::En, "1,234.5", "03/07/2026", "22:05", "10:05 PM"),
        (Lang::Es, "1.234,5", "07/03/2026", "22:05", "10:05 p. m."),
        (Lang::Ja, "1,234.5", "2026/03/07", "22:05", "午後10:05"),
        (Lang::Ko, "1,234.5", "2026. 03. 07.", "22:05", "오후 10:05"),
        (Lang::Zh, "1,234.5", "2026/03/07", "22:05", "下午10:05"),
    ];
    for (l, n, d, full, half) in cases {
        set_lang(l);
        assert_eq!(number(1234.46), n, "{l:?}");
        assert_eq!(date(7, 3, 2026), d, "{l:?}");
        assert_eq!(time(22, 5, false), full);
        assert_eq!(time(22, 5, true), half, "{l:?}");
        let week: HashSet<_> = (0..7).map(weekday).collect();
        assert_eq!(week.len(), 7, "{l:?}");
    }
    set_lang(Lang::Zh);
    assert_eq!(time(0, 0, true), "上午12:00");
}

#[test]
fn sorting_follows_the_language() {
    set_lang(Lang::Es);
    assert!(sort_key("nube") < sort_key("ñu"));
    assert!(sort_key("ñu") < sort_key("oso"));
    set_lang(Lang::Ja);
    assert_eq!(sort_key("テトリス"), sort_key("てとりす"));
    assert_eq!(format::widen_kana("ﾃﾄﾘｽﾞ"), "テトリズ");
}

#[test]
fn windows_languages_resolve() {
    let cases = [
        ("pt-BR", Lang::Pt),
        ("pt-PT", Lang::Pt),
        ("en-GB", Lang::En),
        ("es-419", Lang::Es),
        ("ja-JP", Lang::Ja),
        ("ko-KR", Lang::Ko),
        ("zh-CN", Lang::Zh),
        ("zh-Hans-SG", Lang::Zh),
        ("zh-TW", Lang::En),
        ("zh-Hant-HK", Lang::En),
        ("fr-FR", Lang::En),
        ("", Lang::En),
    ];
    for (tag, l) in cases {
        assert_eq!(Lang::from_tag(tag), l, "{tag}");
    }
    inject_system("ko-KR");
    assert_eq!(Choice::Auto.resolve(system()), Lang::Ko);
    assert_eq!(Choice::Fixed(Lang::Es).resolve(system()), Lang::Es);
    for c in Choice::ALL {
        assert_eq!(Choice::from_id(c.id()), Some(c));
    }
}

#[test]
fn who_already_used_orbe_stays_in_portuguese() {
    assert_eq!(initial(None, true), Some(Choice::Fixed(Lang::Pt)));
    assert_eq!(initial(None, false), Some(Choice::Auto));
    assert_eq!(initial(Some("auto"), true), None);
    assert_eq!(initial(Some("ja"), false), None);
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Os textos entre aspas de uma linha, sem os comentarios.
fn literals(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => break,
            '\'' => {
                // Um caracter ('"', '\'') ou o tempo de vida de uma referencia.
                let mut ahead = chars.clone();
                if ahead.next() == Some('\\') {
                    ahead.next();
                } else if ahead.peek() == Some(&'\'') {
                    chars = ahead;
                    continue;
                }
                if ahead.next() == Some('\'') {
                    chars = ahead;
                }
            }
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => drop(chars.next()),
                        '"' => break,
                        c => s.push(c),
                    }
                }
                out.push(s);
            }
            _ => {}
        }
    }
    out
}

/// Nada em portugues fora das tabelas. O que se grava, o registo e os testes
/// ficam como estao.
#[test]
fn no_portuguese_text_outside_the_tables() {
    let allowed = [
        "Jogador",
        "Controle",
        "Controle Xbox",
        "Controle PlayStation",
        "do EA App",
        "da Riot Games",
        "da Steam",
        "da Epic Games",
        "áàâã:/.",
        "éêíú-_=+",
        "óôõç'()",
        "ñü¿¡",
        // O teclado, a escrita falsa dos testes e o erro da linha de comandos.
        "asdfghjklç",
        "áã",
        "osk:á",
        "sem permissão",
        "opção desconhecida: {a}",
    ];
    set_lang(Lang::Pt);
    let words: HashSet<&str> = msg::entries()
        .filter(|e| e.params.is_empty() && e.text[0] != e.text[1] && e.text[0].len() > 3)
        .map(|e| e.text[0])
        .collect();
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut found = Vec::new();
    for file in files {
        let name = file.to_string_lossy().replace('\\', "/");
        if name.ends_with("i18n/strings.rs") || name.ends_with("tests.rs") {
            continue;
        }
        let code = std::fs::read_to_string(&file).unwrap().replace('\r', "");
        let code = code.split("#[cfg(test)]\nmod ").next().unwrap();
        for (n, line) in code.lines().enumerate() {
            if line.contains("log::") || line.contains(".expect(") {
                continue;
            }
            for s in literals(line) {
                let accented = s.chars().any(|c| "áàâãéêíóôõúçÁÉÍÓÚÂÊÔÃÕÇ".contains(c));
                if (accented || words.contains(s.as_str())) && !allowed.contains(&s.as_str()) {
                    found.push(format!("{name}:{} {s:?}", n + 1));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

fn be16(d: &[u8], at: usize) -> u32 {
    u32::from(u16::from_be_bytes([d[at], d[at + 1]]))
}

fn be32(d: &[u8], at: usize) -> u32 {
    be16(d, at) << 16 | be16(d, at + 2)
}

/// Os caracteres que um TTF (ou o primeiro de um TTC) sabe desenhar.
fn coverage(d: &[u8]) -> HashSet<u32> {
    let base = if &d[..4] == b"ttcf" {
        be32(d, 12) as usize
    } else {
        0
    };
    let cmap = (0..be16(d, base + 4) as usize)
        .map(|i| base + 12 + 16 * i)
        .find(|&r| &d[r..r + 4] == b"cmap")
        .map(|r| be32(d, r + 8) as usize)
        .expect("sem cmap");
    let mut out = HashSet::new();
    for i in 0..be16(d, cmap + 2) as usize {
        let t = cmap + be32(d, cmap + 8 + 8 * i) as usize;
        match be16(d, t) {
            4 => {
                let n = be16(d, t + 6) as usize / 2;
                for s in 0..n {
                    let end = be16(d, t + 14 + 2 * s);
                    let start = be16(d, t + 16 + 2 * n + 2 * s);
                    let delta = be16(d, t + 16 + 4 * n + 2 * s);
                    let offset_at = t + 16 + 6 * n + 2 * s;
                    let offset = be16(d, offset_at) as usize;
                    for c in start..=end.min(0xfffe) {
                        let glyph = if offset == 0 {
                            (c + delta) & 0xffff
                        } else {
                            be16(d, offset_at + offset + 2 * (c - start) as usize)
                        };
                        if glyph != 0 {
                            out.insert(c);
                        }
                    }
                }
            }
            12 => {
                for g in 0..be32(d, t + 12) as usize {
                    let r = t + 16 + 12 * g;
                    out.extend(be32(d, r)..=be32(d, r + 4));
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn every_character_has_a_glyph_in_its_font() {
    let read = |p: PathBuf| coverage(&std::fs::read(&p).unwrap_or_else(|e| panic!("{p:?}: {e}")));
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let windows = PathBuf::from(std::env::var_os("WINDIR").expect("WINDIR")).join("Fonts");
    let bold = read(assets.join("MPLUSRounded1c-Bold.ttf"));
    let heavy = read(assets.join("MPLUSRounded1c-ExtraBold.ttf"));
    let mplus: HashSet<u32> = bold.intersection(&heavy).copied().collect();
    let korean = read(windows.join("malgunbd.ttf"));
    let chinese = read(windows.join("msyhbd.ttc"));
    let check = |text: &str, l: Lang, key: &str| {
        for (range, font) in scripts::segments(text, l) {
            let has = match font.family {
                scripts::KOREAN => &korean,
                scripts::CHINESE => &chinese,
                _ => &mplus,
            };
            for c in text[range].chars().filter(|c| !c.is_control()) {
                assert!(has.contains(&u32::from(c)), "{key} {l:?}: {c:?} sem letra");
            }
        }
    };
    for e in msg::entries() {
        for (l, text) in Lang::ALL.into_iter().zip(e.text) {
            check(text, l, e.key);
        }
    }
    for l in Lang::ALL {
        check(l.own_name(), l, "own_name");
    }
    // Nomes de jogos: kana todo e o kanji mais corrente.
    check(
        "ドラゴンクエスト　龍が如く 東京 Ｆｉｎａｌ ñ ü ¿ ¡",
        Lang::Ja,
        "jogo",
    );
}

/// A folha para quem revê as traducoes:
/// `ORBE_STRINGS=caminho cargo test -p orbe-app export_strings -- --ignored`.
#[test]
#[ignore = "escreve um ficheiro"]
fn export_strings() {
    let path = std::env::var_os("ORBE_STRINGS").expect("ORBE_STRINGS");
    let mut out = String::from("key\tcontext\t");
    out.push_str(&Lang::ALL.map(Lang::tag).join("\t"));
    out.push('\n');
    for e in msg::entries() {
        out.push_str(&format!(
            "{}\t{}\t{}\n",
            e.key,
            e.context,
            e.text.join("\t")
        ));
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn big_disks_read_in_tb() {
    const GB: u64 = 1 << 30;
    set_lang(Lang::Pt);
    assert_eq!(size(Some(1023 * GB)), "1.023 GB");
    assert_eq!(size(Some(1024 * GB)), "1 TB");
    assert_eq!(size(Some(3347 * GB)), "3,3 TB");
    set_lang(Lang::En);
    assert_eq!(size(Some(5273 * GB)), "5.1 TB");
}

#[test]
fn numbers_in_names_sort_by_value() {
    for l in Lang::ALL {
        set_lang(l);
        assert!(sort_key("battlefield 2042 2") < sort_key("battlefield 2042 11"));
        assert!(sort_key("fifa 9") < sort_key("fifa 23"));
    }
}
