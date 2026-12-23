//! Os tempos das animacoes do cursor (rato e comando). So contas, sem estado.

/// Aperto ao carregar e ressalto ao largar, em ms.
pub const PRESS: u64 = 70;
pub const RELEASE: u64 = 160;
/// O anel que se abre no sitio do clique, em segundos.
pub const RIPPLE: f32 = 0.28;
/// Toque e recuo da marca do comando, em segundos.
pub const POKE: f32 = 0.14;
pub const RECOIL: f32 = 0.18;
/// Sem animacoes, quanto dura o quadro carregado da marca.
pub const BLINK: f32 = 0.09;

/// A forma do cursor do rato num instante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Rest,
    Press1,
    Press2,
    Over1,
    Over2,
    Hold,
}

impl Shape {
    pub const ALL: [Shape; 6] = [
        Shape::Rest,
        Shape::Press1,
        Shape::Press2,
        Shape::Over1,
        Shape::Over2,
        Shape::Hold,
    ];

    /// (ao longo do eixo do bico, atravessado)
    pub fn scale(self) -> (f32, f32) {
        match self {
            Shape::Rest => (1.0, 1.0),
            Shape::Press1 => (0.92, 1.03),
            Shape::Press2 => (0.83, 1.07),
            Shape::Over1 => (1.07, 0.97),
            Shape::Over2 => (1.03, 0.99),
            Shape::Hold => (0.9, 1.05),
        }
    }
}

/// O quadro a mostrar em `now`, dado o ultimo carregar e largar (ms) e se arrasta.
/// Devolve tambem se ainda falta mudar (para o temporizador parar).
pub fn cursor_shape(
    pressed: Option<u64>,
    released: Option<u64>,
    now: u64,
    dragging: bool,
    motion: bool,
) -> (Shape, bool) {
    let Some(down) = pressed else {
        return (Shape::Rest, false);
    };
    if !motion {
        let held = released.is_none();
        return (if held { Shape::Press2 } else { Shape::Rest }, false);
    }
    // Um toque curto ainda mostra o aperto todo.
    if let Some(up) = released.map(|up| up.max(down + PRESS))
        && now >= up
    {
        return match now - up {
            t if t < 60 => (Shape::Over1, true),
            t if t < 110 => (Shape::Over2, true),
            t if t < RELEASE => (Shape::Rest, true),
            _ => (Shape::Rest, false),
        };
    }
    match now.saturating_sub(down) {
        t if t < PRESS / 2 => (Shape::Press1, true),
        t if t < PRESS => (Shape::Press2, true),
        _ if dragging => (Shape::Hold, released.is_some()),
        _ => (Shape::Press2, released.is_some()),
    }
}

/// Quanto a marca avanca para o item (positivo) ou recua, em unidades.
pub fn marker_push(back: bool, t: f32) -> f32 {
    let (len, far) = if back { (RECOIL, -5.0) } else { (POKE, 3.5) };
    if !(0.0..len).contains(&t) {
        return 0.0;
    }
    (t / len * std::f32::consts::PI).sin() * far
}

/// Esticao (largura, altura) da marca a meio do deslize; `t` vai de 0 a 1.
pub fn stretch(dx: f32, dy: f32, t: f32) -> (f32, f32) {
    let far = dx.hypot(dy);
    if !(0.0..1.0).contains(&t) || far < 1.0 {
        return (1.0, 1.0);
    }
    let s = (t * std::f32::consts::PI).sin() * (far / 120.0).min(1.0) * 0.22;
    if dx.abs() >= dy.abs() {
        (1.0 + s, 1.0 - s * 0.45)
    } else {
        (1.0 - s * 0.45, 1.0 + s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_and_release_timing() {
        let at = |released, now| cursor_shape(Some(1000), released, now, false, true);
        assert_eq!(at(None, 1000), (Shape::Press1, true));
        assert_eq!(at(None, 1040), (Shape::Press2, true));
        // Segurado: parado no quadro apertado, sem temporizador.
        assert_eq!(at(None, 3000), (Shape::Press2, false));
        assert_eq!(at(Some(3000), 3000), (Shape::Over1, true));
        assert_eq!(at(Some(3000), 3070), (Shape::Over2, true));
        assert_eq!(at(Some(3000), 3130), (Shape::Rest, true));
        assert_eq!(at(Some(3000), 3160), (Shape::Rest, false));
        // Clique rapido: o aperto acaba antes do ressalto.
        assert_eq!(at(Some(1005), 1040), (Shape::Press2, true));
        assert_eq!(at(Some(1005), 1075), (Shape::Over1, true));
        assert_eq!(
            cursor_shape(Some(0), None, 500, true, true),
            (Shape::Hold, false)
        );
    }

    #[test]
    fn without_motion_only_an_instant_pressed_frame() {
        assert_eq!(
            cursor_shape(Some(0), None, 1, false, false),
            (Shape::Press2, false)
        );
        assert_eq!(
            cursor_shape(Some(0), Some(5), 6, false, false),
            (Shape::Rest, false)
        );
    }

    #[test]
    fn the_marker_settles() {
        assert_eq!(marker_push(false, POKE), 0.0);
        assert!(marker_push(false, POKE / 2.0) > 3.0);
        assert!(marker_push(true, RECOIL / 2.0) < -4.0);
        assert_eq!(stretch(100.0, 0.0, 1.0), (1.0, 1.0));
        let (w, h) = stretch(0.0, 80.0, 0.5);
        assert!(w < 1.0 && h > 1.0);
    }
}
