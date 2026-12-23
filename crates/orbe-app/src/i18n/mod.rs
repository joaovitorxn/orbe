//! Idiomas: o atual, a escolha guardada, a deteção do Windows e as tabelas.
//! Tudo o que se mostra vem de `strings`; o que se grava e o que vai para o
//! registo nao depende do idioma.

pub mod format;
pub mod strings;

use std::cell::Cell;
#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};

use orbe_core::{LauncherId, Phrase, Problem, StoreError};

/// Os seis idiomas, pela ordem das colunas das tabelas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    Pt,
    En,
    Es,
    Ja,
    Ko,
    Zh,
}

impl Lang {
    pub const ALL: [Lang; 6] = [Lang::Pt, Lang::En, Lang::Es, Lang::Ja, Lang::Ko, Lang::Zh];

    /// Etiqueta guardada e usada nas chamadas ao Windows.
    pub fn tag(self) -> &'static str {
        ["pt-BR", "en", "es", "ja", "ko", "zh-CN"][self as usize]
    }

    /// Localidade para ordenar.
    pub fn locale(self) -> &'static str {
        ["pt-BR", "en-US", "es-ES", "ja-JP", "ko-KR", "zh-CN"][self as usize]
    }

    /// O nome do idioma, escrito nele proprio.
    pub fn own_name(self) -> &'static str {
        strings::OWN_NAMES[self as usize]
    }

    /// O idioma de uma etiqueta do Windows (`pt-PT`, `zh-Hans-CN`...). O chines
    /// tradicional e tudo o que nao ha ficam em ingles.
    pub fn from_tag(tag: &str) -> Lang {
        let mut parts = tag.split(['-', '_']);
        let primary = parts.next().unwrap_or("").to_ascii_lowercase();
        let rest: Vec<String> = parts.map(str::to_ascii_lowercase).collect();
        match primary.as_str() {
            "pt" => Lang::Pt,
            "es" => Lang::Es,
            "ja" => Lang::Ja,
            "ko" => Lang::Ko,
            "zh" => {
                let has = |w: &str| rest.iter().any(|r| r == w);
                let traditional =
                    has("hant") || !has("hans") && (has("tw") || has("hk") || has("mo"));
                if traditional { Lang::En } else { Lang::Zh }
            }
            _ => Lang::En,
        }
    }
}

/// O que se escolhe nos ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Choice {
    /// O idioma de apresentacao do Windows.
    #[default]
    Auto,
    Fixed(Lang),
}

impl Choice {
    pub const ALL: [Choice; 7] = [
        Choice::Auto,
        Choice::Fixed(Lang::Pt),
        Choice::Fixed(Lang::En),
        Choice::Fixed(Lang::Es),
        Choice::Fixed(Lang::Ja),
        Choice::Fixed(Lang::Ko),
        Choice::Fixed(Lang::Zh),
    ];

    pub fn id(self) -> &'static str {
        match self {
            Choice::Auto => "auto",
            Choice::Fixed(l) => l.tag(),
        }
    }

    pub fn from_id(s: &str) -> Option<Choice> {
        Choice::ALL.into_iter().find(|c| c.id() == s)
    }

    pub fn resolve(self, system: Lang) -> Lang {
        match self {
            Choice::Auto => system,
            Choice::Fixed(l) => l,
        }
    }

    /// Escolher `lang` na configuracao: o do Windows continua em "Automatico".
    pub fn picking(lang: Lang, system: Lang) -> Choice {
        if lang == system {
            Choice::Auto
        } else {
            Choice::Fixed(lang)
        }
    }

    pub fn step(self, d: i8) -> Choice {
        let n = Choice::ALL.len() as isize;
        let i = Choice::ALL.iter().position(|&c| c == self).unwrap_or(0) as isize;
        Choice::ALL[(i + isize::from(d)).rem_euclid(n) as usize]
    }
}

/// A chave guardada.
pub const KEY: &str = "language";

/// O que gravar numa base de dados que ainda nao diz o idioma: quem ja usava o
/// Orbe (em portugues) fica em portugues; quem chega agora segue o Windows.
pub fn initial(stored: Option<&str>, has_settings: bool) -> Option<Choice> {
    match stored {
        Some(_) => None,
        None if has_settings => Some(Choice::Fixed(Lang::Pt)),
        None => Some(Choice::Auto),
    }
}

// Um so no programa; nos testes um por thread, para cada teste ter o seu.
#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(0);
#[cfg(test)]
thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::Pt) };
}
thread_local! {
    static SYSTEM: Cell<Option<Lang>> = const { Cell::new(None) };
}

#[cfg(not(test))]
pub fn lang() -> Lang {
    Lang::ALL[usize::from(CURRENT.load(Ordering::Relaxed))]
}

#[cfg(not(test))]
pub fn set_lang(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

#[cfg(test)]
pub fn lang() -> Lang {
    CURRENT.get()
}

#[cfg(test)]
pub fn set_lang(lang: Lang) {
    CURRENT.set(lang);
}

/// Finge o idioma do Windows (testes e roteiros); o Windows fica como esta.
pub fn inject_system(tag: &str) {
    SYSTEM.set(Some(Lang::from_tag(tag)));
}

/// O idioma de apresentacao do Windows.
pub fn system() -> Lang {
    if let Some(l) = SYSTEM.get() {
        return l;
    }
    // Os testes nao dependem do Windows de quem os corre.
    if cfg!(test) {
        return Lang::Pt;
    }
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut name = [0u16; 85];
    // SAFETY: o segundo pedido escreve no maximo `name.len()` unidades no buffer.
    let n = unsafe {
        let id = u32::from(GetUserDefaultUILanguage());
        LCIDToLocaleName(id, name.as_mut_ptr(), name.len() as i32, 0)
    };
    if n <= 1 {
        return Lang::En;
    }
    Lang::from_tag(&String::from_utf16_lossy(&name[..n as usize - 1]))
}

/// O launcher dentro de uma frase: so o portugues leva artigo ("pela Steam"); os
/// outros idiomas usam o nome, e as frases sao escritas para isso.
pub fn launcher(id: LauncherId, phrase: Phrase) -> String {
    if lang() == Lang::Pt && id != LauncherId::Added {
        id.phrase(phrase)
    } else {
        name(id).into()
    }
}

/// O nome a mostrar: as marcas nao se traduzem, os "Adicionados" sim.
pub fn name(id: LauncherId) -> &'static str {
    match id {
        LauncherId::Added => strings::added_games(),
        other => other.name(),
    }
}

fn counted(n: usize, one: impl Fn(usize) -> String, many: impl Fn(usize) -> String) -> String {
    if n == 1 { one(n) } else { many(n) }
}

/// Um aviso da leitura de um launcher.
pub fn problem(id: LauncherId, p: &Problem) -> String {
    use strings as msg;
    let the = launcher(id, Phrase::The);
    match p {
        Problem::ScanFailed => msg::scan_failed(launcher(id, Phrase::Of)),
        Problem::NoClient { count } => counted(
            *count,
            |n| msg::one_client_missing(n, &the),
            |n| msg::many_client_missing(n, &the),
        ),
        Problem::BattleNetList => msg::battlenet_list().into(),
        Problem::EaData { count } | Problem::RiotData { count } => {
            let of = if lang() == Lang::Pt && matches!(p, Problem::EaData { .. }) {
                "do EA App"
            } else if lang() == Lang::Pt {
                "da Riot Games"
            } else {
                id.name()
            };
            counted(
                *count,
                |n| msg::one_data_unread(n, of),
                |n| msg::many_data_unread(n, of),
            )
        }
        Problem::EpicRead { error } => msg::epic_unread(error),
        Problem::EpicManifests { count } | Problem::SteamManifests { count } => {
            let of = match (lang(), id) {
                (Lang::Pt, LauncherId::Steam) => "da Steam",
                (Lang::Pt, _) => "da Epic Games",
                _ => id.name(),
            };
            counted(
                *count,
                |n| msg::one_manifest(n, of),
                |n| msg::many_manifests(n, of),
            )
        }
        Problem::GogFiles { count } => counted(*count, msg::one_game_file, msg::many_game_files),
        Problem::SteamLibrary { path } => msg::steam_library(path),
        Problem::SteamLibraryList => msg::steam_list().into(),
        Problem::XboxPackages { error } => msg::xbox_packages(error),
        // Frase antiga, em portugues: nos outros idiomas fica um aviso geral.
        Problem::Legacy(text) if lang() == Lang::Pt => text.clone(),
        Problem::Legacy(_) => msg::some_data_unread().into(),
    }
}

/// Todos os avisos de um launcher numa linha.
pub fn problems(id: LauncherId, list: &[Problem]) -> Option<String> {
    let gap = if matches!(lang(), Lang::Ja | Lang::Zh) {
        ""
    } else {
        " "
    };
    let all: Vec<String> = list.iter().map(|p| problem(id, p)).collect();
    (!all.is_empty()).then(|| all.join(gap))
}

/// Porque e que a base de dados nao abriu (o detalhe tecnico vai para o registo).
pub fn storage(e: &StoreError) -> &'static str {
    use strings as msg;
    match e {
        StoreError::Io(_) => msg::storage_access(),
        StoreError::Database(_) => msg::storage_database(),
        StoreError::NewerSchema(_) => msg::storage_newer(),
        StoreError::Unusable => msg::storage_backup(),
    }
}

/// O nome de um controle: os genericos sao guardados em portugues (`pad::info`).
pub fn controller(name: &str) -> String {
    match name {
        "Controle" => strings::controller_label().into(),
        "Controle Xbox" => strings::pad_named("Xbox"),
        "Controle PlayStation" => strings::pad_named("PlayStation"),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests;
