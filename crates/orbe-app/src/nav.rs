//! Navegacao por setas entre retangulos (a mesma regra do mockup).

use crate::geom::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Other,
    /// Aba de borda (launchers, seccoes).
    Tab,
    /// Entrada da placa de menu do Inicio.
    Nav,
    /// Linha de lista ou ligacao.
    Row,
    /// Rodape da janela do programa: ultimo recurso.
    Footer,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Item {
    pub rect: Rect,
    pub kind: Kind,
    pub selected: bool,
    /// Lista com rolagem a que pertence, e a parte visivel dela.
    pub scroll: Option<(u8, Rect)>,
}

/// Devolve o indice do vizinho na direcao pedida.
pub fn step(items: &[Item], current: usize, dir: Dir) -> Option<usize> {
    let cur = items.get(current)?;
    let a = cur.rect;
    let (ax, ay) = (a.cx(), a.cy());
    // Linha escondida pela rolagem so conta para quem ja esta na mesma lista.
    let reachable = |c: &Item| match c.scroll {
        Some((id, view)) if cur.scroll.map(|s| s.0) != Some(id) => {
            c.rect.bottom() > view.y + 4.0 && c.rect.y < view.bottom() - 4.0
        }
        _ => true,
    };
    let candidates = || {
        items
            .iter()
            .enumerate()
            .filter(|(i, c)| *i != current && reachable(c))
    };

    // Esquerda sem vizinho na mesma linha: vai para a aba atual ou o menu.
    if dir == Dir::Left
        && cur.kind != Kind::Tab
        && !candidates().any(|(_, c)| {
            c.kind != Kind::Tab
                && c.rect.right() <= a.x + 4.0
                && a.bottom().min(c.rect.bottom()) - a.y.max(c.rect.y) > 4.0
        })
    {
        let home = candidates()
            .find(|(_, c)| c.kind == Kind::Tab && c.selected)
            .or_else(|| candidates().find(|(_, c)| matches!(c.kind, Kind::Tab | Kind::Nav)));
        if let Some((i, _)) = home {
            return Some(i);
        }
    }

    let mut best: Option<(f32, usize)> = None;
    for (i, c) in candidates() {
        let r = c.rect;
        let (dx, dy) = (r.cx() - ax, r.cy() - ay);
        // Desalinhamento medido ate a borda mais proxima: uma linha larga logo abaixo conta como alinhada.
        let offx = (ax - ax.clamp(r.x, r.right())).abs() + dx.abs() * 0.08;
        let offy = (ay - ay.clamp(r.y, r.bottom())).abs() + dy.abs() * 0.08;
        let (main, perp) = match dir {
            Dir::Right if dx > 4.0 => (dx, offy),
            Dir::Left if dx < -4.0 => (-dx, offy),
            Dir::Down if dy > 4.0 => (dy, offx),
            Dir::Up if dy < -4.0 => (-dy, offx),
            _ => continue,
        };
        let horizontal = matches!(dir, Dir::Left | Dir::Right);
        let overlap = if horizontal {
            a.bottom().min(r.bottom()) - a.y.max(r.y)
        } else {
            a.right().min(r.right()) - a.x.max(r.x)
        };
        if overlap <= 0.0 {
            let behind = match dir {
                Dir::Right => r.x < a.right() - 4.0,
                Dir::Left => r.right() > a.x + 4.0,
                Dir::Down => r.y < a.bottom() - 4.0,
                Dir::Up => r.bottom() > a.y + 4.0,
            };
            if behind || (horizontal && dy.abs() > dx.abs() * 0.35) {
                continue;
            }
        }
        let last_resort = c.kind == Kind::Footer && cur.kind != Kind::Footer;
        let score = main
            + perp * if overlap > 0.0 { 1.2 } else { 3.5 }
            + if last_resort { 4000.0 } else { 0.0 };
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::rect;

    fn item(x: f32, y: f32, w: f32, h: f32, kind: Kind) -> Item {
        Item {
            rect: rect(x, y, w, h),
            kind,
            ..Default::default()
        }
    }

    fn home() -> Vec<Item> {
        vec![
            item(0.0, 100.0, 180.0, 23.0, Kind::Tab),     // 0
            item(0.0, 127.0, 180.0, 23.0, Kind::Tab),     // 1
            item(220.0, 100.0, 100.0, 90.0, Kind::Other), // 2
            item(330.0, 100.0, 100.0, 90.0, Kind::Other), // 3
            item(220.0, 200.0, 100.0, 90.0, Kind::Other), // 4
            item(800.0, 450.0, 24.0, 24.0, Kind::Footer), // 5
        ]
    }

    #[test]
    fn grid_moves() {
        let v = home();
        assert_eq!(step(&v, 2, Dir::Right), Some(3));
        assert_eq!(step(&v, 2, Dir::Down), Some(4));
        assert_eq!(step(&v, 4, Dir::Up), Some(2));
        assert_eq!(step(&v, 0, Dir::Down), Some(1));
    }

    #[test]
    fn left_without_neighbour_returns_to_selected_tab() {
        let mut v = home();
        v[1].selected = true;
        assert_eq!(step(&v, 2, Dir::Left), Some(1));
        assert_eq!(step(&v, 3, Dir::Left), Some(2));
    }

    #[test]
    fn footer_is_last_resort() {
        let v = home();
        assert_eq!(step(&v, 3, Dir::Down), Some(4));
        assert_eq!(step(&v, 4, Dir::Down), Some(5));
    }

    #[test]
    fn hidden_rows_are_reachable_only_inside_their_list() {
        let view = rect(200.0, 100.0, 200.0, 60.0);
        let row = |y: f32| Item {
            rect: rect(200.0, y, 200.0, 24.0),
            kind: Kind::Row,
            selected: false,
            scroll: Some((1, view)),
        };
        let v = vec![
            row(100.0),
            row(124.0),
            row(148.0),
            row(172.0),
            item(200.0, 50.0, 40.0, 24.0, Kind::Other),
        ];
        assert_eq!(step(&v, 2, Dir::Down), Some(3));
        assert_eq!(step(&v, 4, Dir::Down), Some(0));
    }
}
