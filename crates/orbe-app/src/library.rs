//! Regras da biblioteca: juntar o mesmo jogo de varios launchers, filtrar,
//! ordenar, procurar e formatar. Sem interface, para poder ser testado.

use std::collections::HashMap;

use orbe_core::{Game, LauncherId, LauncherInfo, Library, Stats};

/// Um jogo como a interface o mostra: uma ou mais copias, uma por launcher.
#[derive(Debug, Clone)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub variants: Vec<Game>,
    pub chosen: usize,
    pub favorite: bool,
    pub hidden: bool,
    pub seconds: u64,
    pub last_played: Option<i64>,
    /// Os nomes que o jogo trazia, quando o utilizador o mudou: a procura acha-os.
    pub originals: Vec<String>,
}

impl Entry {
    pub fn game(&self) -> &Game {
        &self.variants[self.chosen.min(self.variants.len() - 1)]
    }
    pub fn launcher(&self) -> LauncherId {
        self.game().launcher
    }
    pub fn has(&self, id: LauncherId) -> bool {
        self.variants.iter().any(|g| g.launcher == id)
    }
    pub fn repeated(&self) -> bool {
        let first = self.variants[0].launcher;
        self.variants.iter().any(|g| g.launcher != first)
    }
    /// Os launchers deste jogo, sem repeticoes, na ordem fixa.
    pub fn launchers(&self) -> impl Iterator<Item = LauncherId> + '_ {
        LauncherId::EVERY.into_iter().filter(|&id| self.has(id))
    }
    pub fn cycle_launcher(&mut self) {
        let now = self.launcher();
        let n = self.variants.len();
        for step in 1..n {
            let i = (self.chosen + step) % n;
            if self.variants[i].launcher != now {
                self.chosen = i;
                return;
            }
        }
    }
}

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Minusculas, sem acentos nem pontuacao, espacos simples.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.chars().flat_map(char::to_lowercase) {
        // Marcas combinantes (texto decomposto) e apostrofos nao separam palavras.
        if ('\u{300}'..='\u{36f}').contains(&c) || matches!(c, '\'' | '’' | '™' | '®' | '©') {
            continue;
        }
        let c = fold(c);
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// `normalize` para procurar: tambem junta largura total e meia largura, e
/// katakana a hiragana. A chave guardada dos jogos continua a ser `normalize`.
pub fn search_form(s: &str) -> String {
    let wide = |c: char| ('\u{ff01}'..='\u{ff5e}').contains(&c);
    let narrowed: String = s
        .chars()
        .map(|c| match c {
            _ if wide(c) => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
            '\u{3000}' => ' ',
            c => c,
        })
        .collect();
    let narrowed = crate::i18n::format::widen_kana(&narrowed);
    normalize(&narrowed)
        .chars()
        .map(|c| match c {
            '\u{30a1}'..='\u{30f6}' => char::from_u32(u32::from(c) - 0x60).unwrap_or(c),
            c => c,
        })
        .collect()
}

fn rank(id: LauncherId) -> usize {
    LauncherId::EVERY
        .iter()
        .position(|&x| x == id)
        .unwrap_or(usize::MAX)
}

/// Como juntar e que copia mostrar.
pub struct Merge<'a> {
    /// Um so item por nome; senao, um por copia.
    pub join: bool,
    /// A escolha gravada para um jogo.
    pub saved: &'a dyn Fn(&str) -> Option<LauncherId>,
    /// Launcher preferido para os jogos sem escolha gravada.
    pub preferred: Option<LauncherId>,
    /// O nome que o utilizador deu a um jogo (pelo seu identificador).
    pub renamed: &'a dyn Fn(&str) -> Option<String>,
}

/// So os jogos dos launchers que aparecem no Orbe (nada se apaga).
pub fn visible(games: &[Game], shows: impl Fn(LauncherId) -> bool) -> Vec<Game> {
    games
        .iter()
        .filter(|g| shows(g.launcher))
        .cloned()
        .collect()
}

/// Junta copias com o mesmo nome normalizado.
pub fn merge(games: &[Game], stats: &HashMap<String, Stats>, how: &Merge) -> Vec<Entry> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<Game>> = HashMap::new();
    for g in games {
        let mut key = normalize(&g.name);
        if key.is_empty() || !how.join {
            key = g.id.clone();
        }
        groups
            .entry(key.clone())
            .or_insert_with(|| {
                order.push(key);
                Vec::new()
            })
            .push(g.clone());
    }
    order
        .into_iter()
        .map(|key| {
            let mut variants = groups.remove(&key).unwrap_or_default();
            variants.sort_by(|a, b| {
                rank(a.launcher)
                    .cmp(&rank(b.launcher))
                    .then(a.id.cmp(&b.id))
            });
            build(key, variants, stats, how)
        })
        .collect()
}

fn played_at(g: &Game, stats: &HashMap<String, Stats>) -> Option<i64> {
    g.last_played
        .max(stats.get(&g.id).and_then(|s| s.last_played))
}

fn build(
    key: String,
    mut variants: Vec<Game>,
    stats: &HashMap<String, Stats>,
    how: &Merge,
) -> Entry {
    // Um nome novo vale para todas as copias e nao mexe na chave, que vem dos
    // nomes originais; estes ficam para a busca.
    let mut originals = Vec::new();
    if let Some(name) = variants.iter().find_map(|g| (how.renamed)(&g.id)) {
        for game in &mut variants {
            originals.push(std::mem::replace(&mut game.name, name.clone()));
        }
    }
    let at = |want: Option<LauncherId>| {
        want.and_then(|want| variants.iter().position(|g| g.launcher == want))
    };
    let chosen = at((how.saved)(&key))
        .or_else(|| at(how.preferred))
        .unwrap_or_else(|| {
            // A copia jogada mais recentemente; em empate, a ordem dos launchers.
            let mut best = 0;
            for i in 1..variants.len() {
                if played_at(&variants[i], stats) > played_at(&variants[best], stats) {
                    best = i;
                }
            }
            best
        });
    let mine = || variants.iter().filter_map(|g| stats.get(&g.id));
    let favorite = mine().any(|s| s.favorite);
    let hidden = mine().any(|s| s.hidden);
    let seconds = variants
        .iter()
        .map(|g| {
            let own = stats.get(&g.id).map_or(0, |s| s.seconds);
            own.max(u64::from(g.launcher_minutes.unwrap_or(0)) * 60)
        })
        .sum();
    let last_played = variants.iter().filter_map(|g| played_at(g, stats)).max();
    Entry {
        name: variants[0].name.clone(),
        originals,
        key,
        variants,
        chosen,
        favorite,
        hidden,
        seconds,
        last_played,
    }
}

/// Os launchers a mostrar: os instalados e, no fim, os que mesmo sem cliente tem
/// jogos (a GOG sem o Galaxy).
pub fn present(launchers: &[LauncherInfo], games: &[Game]) -> Vec<LauncherId> {
    let installed = |id| launchers.iter().any(|l| l.id == id && l.installed);
    let mut out: Vec<LauncherId> = LauncherId::EVERY
        .into_iter()
        .filter(|&id| installed(id) || games.iter().any(|g| g.launcher == id))
        .collect();
    out.sort_by_key(|&id| !installed(id));
    out
}

/// Uma procura guardada por uma versao que conhecia menos launchers nao serve.
pub fn complete(library: &Library) -> bool {
    LauncherId::ALL
        .into_iter()
        .all(|id| library.launchers.iter().any(|l| l.id == id))
}

/// Os launchers com aba na biblioteca: so os que tem jogos a vista (e o do filtro
/// atual, para nao ficar escolhido um sem aba).
pub fn tab_launchers(
    found: &[LauncherId],
    entries: &[Entry],
    show_hidden: bool,
    current: Filter,
) -> Vec<LauncherId> {
    found
        .iter()
        .copied()
        .filter(|&id| {
            current == Filter::Launcher(id)
                || entries
                    .iter()
                    .any(|e| (show_hidden || !e.hidden) && e.has(id))
        })
        .collect()
}

/// A primeira de `count` abas a vista quando so cabem `rows`: a menor mudanca a
/// partir de `first` que deixa `keep` a vista.
pub fn first_visible(count: usize, rows: usize, keep: Option<usize>, first: usize) -> usize {
    let most = count.saturating_sub(rows);
    let mut first = first.min(most);
    if let Some(k) = keep {
        if k < first {
            first = k;
        } else if k >= first + rows {
            first = k + 1 - rows;
        }
    }
    first.min(most)
}

/// Os icones da coluna "Launcher": ate `max`, com o escolhido sempre entre eles, e
/// quantos ficam de fora.
pub fn icon_slots(all: &[LauncherId], chosen: LauncherId, max: usize) -> (Vec<LauncherId>, usize) {
    let mut shown: Vec<LauncherId> = all.iter().copied().take(max).collect();
    if !shown.contains(&chosen)
        && all.contains(&chosen)
        && let Some(last) = shown.last_mut()
    {
        *last = chosen;
    }
    let extra = all.len() - shown.len();
    (shown, extra)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Launcher(LauncherId),
    Favorites,
    Repeated,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Recent,
    Name,
    Hours,
}

impl SortBy {
    pub fn next(self) -> SortBy {
        match self {
            SortBy::Recent => SortBy::Name,
            SortBy::Name => SortBy::Hours,
            SortBy::Hours => SortBy::Recent,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            SortBy::Recent => "recentes",
            SortBy::Name => "nome",
            SortBy::Hours => "horas",
        }
    }
    pub fn from_id(s: &str) -> SortBy {
        match s {
            "nome" => SortBy::Name,
            "horas" => SortBy::Hours,
            _ => SortBy::Recent,
        }
    }
}

/// Indices das entradas a mostrar, ja ordenados. Os ocultos aparecem em
/// `Filter::Hidden`, e em todo o lado com `show_hidden`.
pub fn select(
    entries: &[Entry],
    filter: Filter,
    sort: SortBy,
    query: &str,
    show_hidden: bool,
) -> Vec<usize> {
    let q = search_form(query);
    let names: Vec<String> = entries.iter().map(|e| search_form(&e.name)).collect();
    // A ordem alfabetica e a do idioma.
    let keys: Vec<Vec<u8>> = entries
        .iter()
        .map(|e| crate::i18n::format::sort_key(&normalize(&e.name)))
        .collect();
    let mut out: Vec<usize> = (0..entries.len())
        .filter(|&i| {
            let e = &entries[i];
            let out = match filter {
                Filter::Hidden => !e.hidden,
                _ => e.hidden && !show_hidden,
            };
            if out {
                return false;
            }
            let ok = match filter {
                Filter::All | Filter::Hidden => true,
                Filter::Launcher(id) => e.has(id),
                Filter::Favorites => e.favorite,
                Filter::Repeated => e.repeated(),
            };
            if !ok || q.is_empty() {
                return ok;
            }
            let mut hay = names[i].clone();
            for original in &e.originals {
                hay.push(' ');
                hay.push_str(&search_form(original));
            }
            for id in e.launchers() {
                hay.push(' ');
                hay.push_str(&search_form(crate::i18n::name(id)));
            }
            hay.contains(&q)
        })
        .collect();
    out.sort_by(|&a, &b| {
        let (ea, eb) = (&entries[a], &entries[b]);
        let by_name = || keys[a].cmp(&keys[b]);
        match sort {
            SortBy::Name => by_name(),
            SortBy::Hours => eb.seconds.cmp(&ea.seconds).then_with(by_name),
            SortBy::Recent => eb.last_played.cmp(&ea.last_played).then_with(by_name),
        }
    });
    out
}

/// Destaque do Inicio: os jogados mais recentemente (ou os primeiros, se nenhum).
pub fn recent(entries: &[Entry], n: usize) -> Vec<usize> {
    let mut v = select(entries, Filter::All, SortBy::Recent, "", false);
    v.truncate(n);
    v
}

/// Jogo da faixa larga: um favorito, senao o mais jogado; de preferencia com arte grande.
pub fn banner(entries: &[Entry]) -> Option<usize> {
    let has_art = |e: &Entry| e.game().art.hero.is_some() || e.game().art.wide.is_some();
    let visible = || (0..entries.len()).filter(|&i| !entries[i].hidden);
    let best = |fav: bool, art: bool| {
        visible()
            .filter(|&i| (!fav || entries[i].favorite) && (!art || has_art(&entries[i])))
            .max_by(|&a, &b| {
                let (ea, eb) = (&entries[a], &entries[b]);
                ea.seconds
                    .cmp(&eb.seconds)
                    .then(ea.last_played.cmp(&eb.last_played))
                    .then(b.cmp(&a))
            })
    };
    best(true, true)
        .or_else(|| best(true, false))
        .or_else(|| best(false, true))
        .or_else(|| best(false, false))
}

pub use crate::i18n::format::{hours, size};

pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::format::number;
    use orbe_core::{Art, LaunchTarget};

    fn game(launcher: LauncherId, id: &str, name: &str) -> Game {
        Game {
            id: id.into(),
            launcher,
            name: name.into(),
            install_dir: Default::default(),
            size_bytes: None,
            last_played: None,
            launcher_minutes: None,
            launch: LaunchTarget::Uri(String::new()),
            art: Art::default(),
        }
    }

    fn how(preferred: Option<LauncherId>) -> Merge<'static> {
        Merge {
            join: true,
            saved: &|_| None,
            preferred,
            renamed: &|_| None,
        }
    }

    #[test]
    fn a_new_name_sorts_and_is_found_with_the_original_without_changing_the_merge() {
        let games = [
            game(LauncherId::Steam, "s", "Hades"),
            game(LauncherId::Epic, "e", "Hades"),
            game(LauncherId::Steam, "a", "Abrigo"),
        ];
        let renamed = |id: &str| (id != "a").then(|| "Zona Funda".to_string());
        let how = Merge {
            renamed: &renamed,
            ..how(None)
        };
        let entries = merge(&games, &HashMap::new(), &how);
        assert_eq!(entries.len(), 2);
        for query in ["zona", "hades"] {
            let found = select(&entries, Filter::All, SortBy::Name, query, false);
            assert_eq!(found.len(), 1, "{query}");
            assert_eq!(entries[found[0]].name, "Zona Funda");
            assert_eq!(entries[found[0]].variants.len(), 2);
        }
        let by_name = select(&entries, Filter::All, SortBy::Name, "", false);
        assert_eq!(entries[by_name[0]].name, "Abrigo");
    }

    fn sample() -> Vec<Entry> {
        let mut a = game(LauncherId::Steam, "steam:1", "Zênite: Ação");
        a.launcher_minutes = Some(600);
        a.last_played = Some(10);
        let b = game(LauncherId::Xbox, "xbox:1", "zenite acao");
        let mut c = game(LauncherId::Epic, "epic:1", "Abrigo");
        c.last_played = Some(50);
        let d = game(LauncherId::Steam, "steam:2", "Maré™");
        let mut stats = HashMap::new();
        stats.insert(
            "xbox:1".to_string(),
            Stats {
                seconds: 100,
                last_played: Some(90),
                ..Default::default()
            },
        );
        stats.insert(
            "steam:2".to_string(),
            Stats {
                favorite: true,
                ..Default::default()
            },
        );
        merge(&[a, b, c, d], &stats, &how(None))
    }

    #[test]
    fn normalize_strips_accents_marks_and_punctuation() {
        assert_eq!(
            normalize("Assassin's Creed® Mirage"),
            "assassins creed mirage"
        );
        assert_eq!(normalize("  Zênite:   AÇÃO!! "), "zenite acao");
    }

    #[test]
    fn same_game_from_two_launchers_is_one_entry() {
        let e = sample();
        assert_eq!(e.len(), 3);
        let z = &e[0];
        assert!(z.repeated());
        assert_eq!(
            z.launchers().collect::<Vec<_>>(),
            [LauncherId::Steam, LauncherId::Xbox]
        );
        // horas somadas, ultima sessao a mais recente e a copia escolhida a jogada por ultimo
        assert_eq!(z.seconds, 600 * 60 + 100);
        assert_eq!(z.last_played, Some(90));
        assert_eq!(z.launcher(), LauncherId::Xbox);
    }

    #[test]
    fn preference_wins_and_cycles() {
        let games = [
            game(LauncherId::Steam, "s", "X"),
            game(LauncherId::Epic, "e", "x"),
        ];
        let mut e = merge(&games, &HashMap::new(), &how(Some(LauncherId::Epic)));
        assert_eq!(e[0].launcher(), LauncherId::Epic);
        e[0].cycle_launcher();
        assert_eq!(e[0].launcher(), LauncherId::Steam);
    }

    #[test]
    fn saved_choice_beats_preferred_and_merging_can_be_off() {
        let games = [
            game(LauncherId::Steam, "s", "X"),
            game(LauncherId::Epic, "e", "x"),
        ];
        let merged = merge(
            &games,
            &HashMap::new(),
            &Merge {
                join: true,
                saved: &|_| Some(LauncherId::Steam),
                preferred: Some(LauncherId::Epic),
                renamed: &|_| None,
            },
        );
        assert_eq!(merged[0].launcher(), LauncherId::Steam);
        let split = merge(
            &games,
            &HashMap::new(),
            &Merge {
                join: false,
                ..how(None)
            },
        );
        assert_eq!(split.len(), 2);
        assert_eq!((split[0].key.as_str(), split[1].key.as_str()), ("s", "e"));
    }

    #[test]
    fn hidden_launchers_leave_the_list_and_merged_copies() {
        let games = [
            game(LauncherId::Steam, "s", "X"),
            game(LauncherId::Epic, "e", "x"),
            game(LauncherId::Epic, "e2", "So na Epic"),
        ];
        let only = visible(&games, |l| l != LauncherId::Epic);
        let e = merge(&only, &HashMap::new(), &how(Some(LauncherId::Epic)));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].launcher(), LauncherId::Steam);
        assert!(!e[0].repeated() && !e[0].has(LauncherId::Epic));
        assert!(select(&e, Filter::All, SortBy::Name, "epic", false).is_empty());
        assert!(visible(&games, |_| false).is_empty());
    }

    #[test]
    fn hidden_games_can_be_shown() {
        let mut e = sample();
        e[1].hidden = true;
        assert_eq!(select(&e, Filter::All, SortBy::Name, "", true).len(), 3);
        assert_eq!(select(&e, Filter::Hidden, SortBy::Name, "", true), [1]);
        assert_eq!(recent(&e, 9).len(), 2);
    }

    #[test]
    fn sort_orders() {
        let e = sample();
        let names = |v: Vec<usize>| {
            v.into_iter()
                .map(|i| normalize(&e[i].name))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(select(&e, Filter::All, SortBy::Name, "", false)),
            ["abrigo", "mare", "zenite acao"]
        );
        assert_eq!(
            names(select(&e, Filter::All, SortBy::Recent, "", false)),
            ["zenite acao", "abrigo", "mare"]
        );
        assert_eq!(
            names(select(&e, Filter::All, SortBy::Hours, "", false)),
            ["zenite acao", "abrigo", "mare"]
        );
    }

    #[test]
    fn search_ignores_accents_and_matches_launcher() {
        let e = sample();
        assert_eq!(
            select(&e, Filter::All, SortBy::Name, "ação", false).len(),
            1
        );
        assert_eq!(
            select(&e, Filter::All, SortBy::Name, "xbox", false).len(),
            1
        );
        assert_eq!(
            select(&e, Filter::All, SortBy::Name, "nada", false).len(),
            0
        );
    }

    #[test]
    fn hidden_only_in_hidden_and_filters() {
        let mut e = sample();
        e[1].hidden = true;
        assert_eq!(select(&e, Filter::All, SortBy::Name, "", false).len(), 2);
        assert_eq!(select(&e, Filter::Hidden, SortBy::Name, "", false), [1]);
        assert_eq!(select(&e, Filter::Favorites, SortBy::Name, "", false), [2]);
        assert_eq!(select(&e, Filter::Repeated, SortBy::Name, "", false), [0]);
    }

    #[test]
    fn banner_prefers_favourite() {
        let e = sample();
        assert_eq!(banner(&e), Some(2));
    }

    fn info(id: LauncherId, installed: bool) -> LauncherInfo {
        LauncherInfo {
            id,
            installed,
            problems: Vec::new(),
        }
    }

    #[test]
    fn tabs_only_for_launchers_with_visible_games() {
        use LauncherId::{Epic, Gog, Steam, Xbox};
        let games = [game(Steam, "s", "A"), game(Gog, "g", "B")];
        let infos = [
            info(Steam, true),
            info(Epic, true),
            info(Gog, false),
            info(Xbox, false),
        ];
        let found = present(&infos, &games);
        assert_eq!(found, [Steam, Epic, Gog]);
        let mut e = merge(&games, &HashMap::new(), &how(None));
        assert_eq!(tab_launchers(&found, &e, false, Filter::All), [Steam, Gog]);
        assert_eq!(
            tab_launchers(&found, &e, false, Filter::Launcher(Epic)),
            [Steam, Epic, Gog]
        );
        e[1].hidden = true;
        assert_eq!(tab_launchers(&found, &e, false, Filter::All), [Steam]);
        assert_eq!(tab_launchers(&found, &e, true, Filter::All), [Steam, Gog]);
    }

    #[test]
    fn tabs_scroll_only_as_much_as_needed() {
        assert_eq!(first_visible(10, 12, Some(9), 3), 0);
        assert_eq!(first_visible(10, 8, Some(9), 0), 2);
        assert_eq!(first_visible(10, 8, Some(4), 2), 2);
        assert_eq!(first_visible(10, 8, Some(0), 2), 0);
        assert_eq!(first_visible(10, 8, None, 9), 2);
    }

    #[test]
    fn many_launchers_become_three_icons_and_a_count() {
        let all = LauncherId::ALL;
        assert_eq!(icon_slots(&all[..2], all[0], 3), (all[..2].to_vec(), 0));
        assert_eq!(icon_slots(&all[..3], all[2], 3), (all[..3].to_vec(), 0));
        assert_eq!(icon_slots(&all, all[0], 3), (all[..3].to_vec(), 5));
        assert_eq!(
            icon_slots(&all, all[6], 3),
            (vec![all[0], all[1], all[6]], 5)
        );
    }

    #[test]
    fn one_game_in_four_launchers_cycles_through_all() {
        let games: Vec<Game> = LauncherId::ALL[..4]
            .iter()
            .map(|&l| game(l, l.key(), "Um"))
            .collect();
        let mut e = merge(&games, &HashMap::new(), &how(None));
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(e[0].launcher());
            e[0].cycle_launcher();
        }
        assert_eq!(seen, LauncherId::ALL[..4]);
    }

    #[test]
    fn a_launcher_seen_for_the_first_time_shows_up_and_choices_stay() {
        let old = Library {
            games: Vec::new(),
            launchers: LauncherId::ALL[..3]
                .iter()
                .map(|&l| info(l, true))
                .collect(),
        };
        assert!(!complete(&old));
        let new = Library {
            games: Vec::new(),
            launchers: LauncherId::ALL.iter().map(|&l| info(l, true)).collect(),
        };
        assert!(complete(&new));
        let saved = |k: &str| (k == "launchers_off").then(|| "epic".to_string());
        let settings = crate::settings::Settings::load(saved);
        for id in LauncherId::ALL {
            assert_eq!(settings.shows(id), id != LauncherId::Epic);
        }
    }

    #[test]
    fn formats() {
        assert_eq!(number(1234.56), "1.234,6");
        assert_eq!(hours(64 * 3600 + 1800), "64,5 h");
        assert_eq!(hours(0), "0 h");
        assert_eq!(size(Some(15 << 30)), "15 GB");
        assert_eq!(clock(75), "01:15");
    }
}
