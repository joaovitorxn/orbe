//! O que um alvo faz quando e ativado.

use crate::i18n::strings as msg;
use orbe_core::LauncherId;

use crate::library::Filter;
use crate::settings::{Avatar, Mode, Setting, Tint};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Inicio,
    Biblioteca,
    Launchers,
    Ajustes,
}

impl View {
    #[cfg(test)]
    pub const ALL: [View; 4] = [
        View::Inicio,
        View::Biblioteca,
        View::Launchers,
        View::Ajustes,
    ];
    pub fn label(self) -> &'static str {
        match self {
            View::Inicio => msg::home(),
            View::Biblioteca => msg::library(),
            View::Launchers => msg::launchers(),
            View::Ajustes => msg::settings(),
        }
    }
    /// Para as chaves de foco: nao muda com o idioma.
    pub fn id(self) -> &'static str {
        match self {
            View::Inicio => "inicio",
            View::Biblioteca => "biblioteca",
            View::Launchers => "launchers",
            View::Ajustes => "ajustes",
        }
    }
}

/// As cinco seccoes do seletor do topo, pela ordem em que se percorrem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hub {
    #[default]
    Home,
    Library,
    Search,
    Launchers,
    Settings,
}

impl Hub {
    pub const ALL: [Hub; 5] = [
        Hub::Home,
        Hub::Library,
        Hub::Search,
        Hub::Launchers,
        Hub::Settings,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Hub::Home => msg::home(),
            Hub::Library => msg::library(),
            Hub::Launchers => msg::launchers(),
            Hub::Search => msg::search_hub(),
            Hub::Settings => msg::settings(),
        }
    }
    /// A seccao em que se esta: os resultados de uma busca ainda sao a busca.
    pub fn of(view: View, searching: bool, query_empty: bool) -> Hub {
        match view {
            _ if searching => Hub::Search,
            View::Inicio => Hub::Home,
            View::Biblioteca if query_empty => Hub::Library,
            View::Biblioteca => Hub::Search,
            View::Launchers => Hub::Launchers,
            View::Ajustes => Hub::Settings,
        }
    }
    pub fn index(self) -> usize {
        Hub::ALL.iter().position(|&h| h == self).unwrap_or(0)
    }
    /// A vizinha, a dar a volta.
    pub fn step(self, d: isize) -> Hub {
        let n = Hub::ALL.len() as isize;
        Hub::ALL[(self.index() as isize + d).rem_euclid(n) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Geral,
    Biblioteca,
    Som,
    Visual,
    Controles,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Geral,
        Section::Biblioteca,
        Section::Som,
        Section::Visual,
        Section::Controles,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Section::Geral => msg::general(),
            Section::Biblioteca => msg::library(),
            Section::Som => msg::sound(),
            Section::Visual => msg::visual(),
            Section::Controles => msg::controls(),
        }
    }
    /// Para as chaves de foco: nao muda com o idioma.
    pub fn id(self) -> &'static str {
        match self {
            Section::Geral => "geral",
            Section::Biblioteca => "biblioteca",
            Section::Som => "som",
            Section::Visual => "visual",
            Section::Controles => "controles",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    None,
    Enter,
    LoginSettings,
    ToggleMute,
    /// Um botao de som do rodape: calar ou voltar a ouvir esse canal.
    Volume(crate::volume::Channel),
    Go(View),
    /// Um botao do seletor de seccoes do topo.
    Hub(Hub),
    Back,
    Quit,
    Layout {
        grid: bool,
    },
    SetFilter(Filter),
    /// Do menu do Inicio: a biblioteca, ja neste filtro.
    Library(Filter),
    SortStep,
    Search,
    RecentPage(i32),
    Details(String),
    Play(String),
    CycleLauncher(String),
    ToggleFavorite(String),
    ToggleHidden(String),
    Launcher(Option<LauncherId>),
    LauncherGames(LauncherId),
    Rescan,
    Feature(String),
    Tick,
    Notices,
    /// A janela "Atualizacao" da versao nova.
    Update,
    CheckUpdate,
    Section(Section),
    /// Uma linha de ajuste: Enter ou clique passam ao valor seguinte (a dar a volta).
    Cycle(Setting),
    /// Um controle deslizante: esquerda e direita, ou arrastar.
    Slide(Setting),
    /// Um idioma da lista, na configuracao inicial.
    PickLang(crate::i18n::Lang),
    /// Uma amostra de tema.
    Pick(Tint),
    /// Claro, escuro ou automatico, na configuracao inicial.
    PickMode(Mode),
    /// Fechar fica na bandeja (ou sai), na configuracao inicial.
    PickClosing(bool),
    PickAvatar(Avatar),
    /// O avatar do topo: ir a grelha nos ajustes.
    OpenAvatar,
    ResetSettings,
    EditName,
    CloseDialog,
    Ok,
    Confirm,
    /// A coluna "Mostrar" dos Launchers.
    ShowLauncher(LauncherId),
    /// Repetir a configuracao inicial.
    Setup,
    SetupNext,
    SetupBack,
    SetupScan,
    SetupToggle(LauncherId),
    Key(crate::osk::Key),
    CancelBand,
    StopSession,
    /// Dispensar um aviso (pela sua identidade), ou todos.
    Dismiss(String),
    DismissAll,
    /// Abrir a janela de juntar um jogo, ou a de o alterar.
    AddGame,
    EditGame(String),
    RemoveGame(String),
    /// Os botoes da janela de juntar: procurar o programa, a capa, tira-la, gravar.
    BrowseProgram,
    BrowseCover,
    RemoveCover,
    SubmitGame,
    /// Um campo de texto de uma janela com varios.
    Field(Field),
    Rename(String),
    OriginalName(String),
}

/// Os campos da janela de juntar um jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Path,
    Name,
    Args,
}

impl Field {
    /// A chave de foco.
    pub fn key(self) -> &'static str {
        match self {
            Field::Path => "add:path",
            Field::Name => "add:name",
            Field::Args => "add:args",
        }
    }
    pub fn from_key(key: &str) -> Option<Field> {
        [Field::Path, Field::Name, Field::Args]
            .into_iter()
            .find(|f| f.key() == key)
    }
    /// Quantos caracteres cabem.
    pub fn limit(self) -> usize {
        match self {
            Field::Name => crate::osk::NAME_LIMIT,
            Field::Path | Field::Args => 1024,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_cycle_in_order_and_wrap() {
        let mut h = Hub::Home;
        for want in [
            Hub::Library,
            Hub::Search,
            Hub::Launchers,
            Hub::Settings,
            Hub::Home,
        ] {
            h = h.step(1);
            assert_eq!(h, want);
        }
        assert_eq!(Hub::Home.step(-1), Hub::Settings);
    }

    #[test]
    fn every_screen_has_exactly_one_section() {
        for view in View::ALL {
            for searching in [false, true] {
                for empty in [false, true] {
                    let h = Hub::of(view, searching, empty);
                    assert_eq!(Hub::ALL.iter().filter(|&&x| x == h).count(), 1);
                    assert_eq!(searching, searching && h == Hub::Search);
                }
            }
        }
        assert_eq!(Hub::of(View::Biblioteca, false, false), Hub::Search);
        assert_eq!(Hub::of(View::Ajustes, false, false), Hub::Settings);
        assert_eq!(Hub::of(View::Inicio, true, true), Hub::Search);
    }
}
