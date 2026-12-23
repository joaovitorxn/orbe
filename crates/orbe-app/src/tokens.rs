//! As medidas que se repetem, num sitio so: raios, bordas, barras, linhas, texto,
//! botoes, icones, sombras, veus e tempos. Tudo em unidades do palco 853x480.

use crate::ui::{Style, rgba};

/* ---------- janelas e pecas ---------- */

/// Raio das janelas (e da folha, que e uma janela).
pub const R_WINDOW: f32 = 16.0;
/// Raio das pecas que flutuam (menu do Inicio, toast, deslizante do som).
pub const R_PIECE: f32 = 14.0;
pub const B_WINDOW: f32 = 5.0;
pub const B_PIECE: f32 = 3.0;
pub const B_CONTROL: f32 = 1.5;

/// Barra de titulo de janela: altura, raio e recuo do texto. Sempre a esquerda.
pub const TITLE_H: f32 = 24.0;
pub const TITLE_INSET: f32 = 12.0;
/// Da barra de titulo ao conteudo.
pub const TITLE_GAP: f32 = 6.0;

/// Margem interna das janelas (lados e fundo) e a de cima.
pub const MARGIN: f32 = 15.0;
pub const MARGIN_TOP: f32 = 12.0;

/// Onde comeca o conteudo por baixo da barra de cima.
pub const CONTENT_TOP: f32 = 64.0;
/// A folga entre o conteudo e a faixa de baixo.
pub const CONTENT_BOTTOM: f32 = 8.0;

/// Larguras de janela.
pub const WIN_S: f32 = 380.0;
pub const WIN_M: f32 = 520.0;
pub const WIN_L: f32 = 660.0;

/* ---------- listas ---------- */

/// Cabecalho de coluna ou de grupo.
pub const HEAD_H: f32 = 21.0;
/// Linha densa (lista da biblioteca, detalhes, teclas).
pub const ROW_DENSE: f32 = 24.0;
/// Linha padrao (ajustes, menu, avisos).
pub const ROW: f32 = 28.0;
/// Linha com icone grande (launchers).
pub const ROW_BIG: f32 = 36.0;
/// Barra de rolagem: largura do trilho.
pub const SCROLL_W: f32 = 16.0;

/* ---------- texto ---------- */

pub const TEXT_XS: f32 = 11.0;
pub const TEXT_S: f32 = 13.0;
pub const TEXT_M: f32 = 15.0;
pub const TEXT_L: f32 = 18.0;
pub const TEXT_XL: f32 = 22.0;
/// O mais pequeno que um nome encolhe antes de levar reticencias.
pub const TEXT_MIN: f32 = 11.0;

/* ---------- botoes e icones ---------- */

pub const BUTTON_H: f32 = 26.0;
/// Caixa de texto.
pub const FIELD_H: f32 = 30.0;
/// Botao dentro de uma linha.
pub const BUTTON_ROW_H: f32 = 23.0;
pub const BUTTON_MIN_W: f32 = 90.0;
/// Entre botoes (nas bolas, diametro mais isto).
pub const GAP: f32 = 8.0;
pub const BALL_S: f32 = 22.0;
pub const BALL_TOOL: f32 = 28.0;
pub const ICON_S: f32 = 20.0;
pub const ICON_M: f32 = 28.0;
pub const ICON_L: f32 = 48.0;

/* ---------- abas de borda ---------- */

pub const TAB_STEP: f32 = 27.0;
pub const TAB_H: f32 = 23.0;
pub const TAB_R: f32 = 13.0;
pub const BACK_W: f32 = 110.0;

/* ---------- veus e tempos ---------- */

pub const VEIL_LIGHT: f32 = 0.5;
pub const VEIL_DARK: f32 = 0.55;
pub const VEIL_PLAY_LIGHT: f32 = 0.72;
pub const VEIL_PLAY_DARK: f32 = 0.76;

/// Transicoes: pecas, ecras e faixas.
pub const T_FAST: f32 = 0.18;
pub const T_MID: f32 = 0.3;
pub const T_SLOW: f32 = 0.4;

/* ---------- sombras ---------- */

/// A sombra de uma janela.
pub fn shadow_window(s: Style) -> Style {
    s.shadow(8.0, 18.0, 0.0, rgba(0x050c28, 0.42))
}

/// A sombra de uma peca que flutua.
pub fn shadow_piece(s: Style) -> Style {
    s.shadow(6.0, 14.0, 0.0, rgba(0x050c28, 0.4))
}

/// Os tamanhos de letra que se usam.
#[cfg(test)]
pub const TEXT_SCALE: [f32; 5] = [TEXT_XS, TEXT_S, TEXT_M, TEXT_L, TEXT_XL];
