//! Lista de desenho: cada ecra descreve-se em unidades do palco, e `paint` executa.

pub mod focus;
pub mod paint;
pub mod scripts;
pub mod widgets;

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{RenderImage, Rgba, SharedString};

use crate::action::Action;
use crate::commands::Cmd;
use crate::geom::Rect;
use crate::nav::Kind;
use crate::theme::Theme;
use crate::volume::Channel;

pub use focus::Shape;

pub fn rgb(hex: u32) -> Rgba {
    rgba(hex, 1.0)
}

pub fn rgba(hex: u32, a: f32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 255) as f32 / 255.0,
        g: ((hex >> 8) & 255) as f32 / 255.0,
        b: (hex & 255) as f32 / 255.0,
        a,
    }
}

pub fn white() -> Rgba {
    rgb(0xffffff)
}

#[derive(Debug, Clone)]
pub enum Fill {
    Solid(Rgba),
    /// Paragens (posicao 0..1, cor), de cima para baixo.
    V(Vec<(f32, Rgba)>),
    /// Da esquerda para a direita.
    H(Vec<(f32, Rgba)>),
}

#[derive(Debug, Clone, Copy)]
pub struct Shadow {
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

#[derive(Debug, Clone, Default)]
pub struct Style {
    pub fill: Option<Fill>,
    /// Cantos: cima-esquerda, cima-direita, baixo-direita, baixo-esquerda.
    pub radius: [f32; 4],
    pub border: Option<(f32, Rgba)>,
    pub shadows: Vec<Shadow>,
}

impl Style {
    pub fn solid(c: Rgba) -> Style {
        Style {
            fill: Some(Fill::Solid(c)),
            ..Default::default()
        }
    }
    pub fn vertical(stops: &[(f32, Rgba)]) -> Style {
        Style {
            fill: Some(Fill::V(stops.to_vec())),
            ..Default::default()
        }
    }
    pub fn horizontal(stops: &[(f32, Rgba)]) -> Style {
        Style {
            fill: Some(Fill::H(stops.to_vec())),
            ..Default::default()
        }
    }
    pub fn radius(mut self, r: f32) -> Style {
        self.radius = [r; 4];
        self
    }
    pub fn corners(mut self, tl: f32, tr: f32, br: f32, bl: f32) -> Style {
        self.radius = [tl, tr, br, bl];
        self
    }
    pub fn border(mut self, w: f32, c: Rgba) -> Style {
        self.border = Some((w, c));
        self
    }
    pub fn shadow(mut self, dy: f32, blur: f32, spread: f32, color: Rgba) -> Style {
        self.shadows.push(Shadow {
            dy,
            blur,
            spread,
            color,
        });
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Bold,
    Extra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub enum Edge {
    None,
    /// Contorno marinho com sombra (`--outline` do mockup).
    Outline,
    Drop(f32, Rgba),
}

#[derive(Debug, Clone)]
pub struct Text {
    pub s: SharedString,
    /// Caixa: o texto fica centrado na vertical e alinhado na horizontal.
    pub r: Rect,
    pub size: f32,
    pub face: Face,
    pub color: Rgba,
    pub align: Align,
    /// Espacamento entre letras, em em.
    pub spacing: f32,
    pub edge: Edge,
    /// Cor do contorno (`Edge::Outline`); o tema preenche.
    pub edge_color: Rgba,
    /// Encolher a letra antes de cortar com reticencias (etiquetas).
    pub fit: bool,
    /// Escrever com os tipos de outro idioma (o nome de cada um na lista).
    pub lang: Option<crate::i18n::Lang>,
}

impl Text {
    pub fn new(s: impl Into<SharedString>, r: Rect, size: f32) -> Text {
        Text {
            s: s.into(),
            r,
            size,
            face: Face::Extra,
            // Sem cor propria, `Ui::text` usa a do tema.
            color: rgba(0, -1.0),
            align: Align::Left,
            spacing: 0.02,
            edge: Edge::None,
            edge_color: rgb(0x0e1c44),
            fit: false,
            lang: None,
        }
    }
    pub fn fit(mut self) -> Text {
        self.fit = true;
        self
    }
    pub fn lang(mut self, l: crate::i18n::Lang) -> Text {
        self.lang = Some(l);
        self
    }
    pub fn color(mut self, c: Rgba) -> Text {
        self.color = c;
        self
    }
    pub fn face(mut self, f: Face) -> Text {
        self.face = f;
        self
    }
    pub fn center(mut self) -> Text {
        self.align = Align::Center;
        self
    }
    pub fn right(mut self) -> Text {
        self.align = Align::Right;
        self
    }
    pub fn spacing(mut self, v: f32) -> Text {
        self.spacing = v;
        self
    }
    pub fn outline(mut self) -> Text {
        self.edge = Edge::Outline;
        self.color = white();
        self
    }
    pub fn drop(mut self, dy: f32, c: Rgba) -> Text {
        self.edge = Edge::Drop(dy, c);
        self
    }
}

/// Imagem pedida por um ecra; `images` resolve-a (em segundo plano quando precisa).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImgKey {
    /// PNG embutido em `assets/img`.
    Asset(&'static str),
    /// Um avatar, a `side` pixeis de lado.
    Avatar {
        id: &'static str,
        side: u32,
    },
    /// Capa cortada a `w`x`h` pixeis.
    Art {
        src: PathBuf,
        w: u32,
        h: u32,
    },
    /// Ecra em trapezio do destaque, com moldura e sombra; `w` e a largura do ecra em pixeis.
    Tapered {
        src: Option<PathBuf>,
        w: u32,
    },
    /// PNG embutido, recolorido para o tema.
    Tinted {
        name: &'static str,
        ramp: [u32; 3],
        mix: u8,
    },
    /// SVG de varias cores, rasterizado.
    Vector {
        name: &'static str,
        w: u32,
        h: u32,
    },
    Mist(u64),
}

#[derive(Debug, Clone)]
pub enum Op {
    Quad(Rect, Box<Style>),
    Text(Box<Text>),
    Image {
        key: ImgKey,
        r: Rect,
        radius: f32,
        /// Nome a mostrar se a imagem falhar.
        name: Option<SharedString>,
        data: Option<Arc<RenderImage>>,
        failed: bool,
    },
    Svg {
        name: &'static str,
        r: Rect,
        color: Rgba,
        angle: f32,
    },
    Poly(Vec<(f32, f32)>, Rgba),
    Stroke {
        pts: Vec<(f32, f32)>,
        width: f32,
        color: Rgba,
        closed: bool,
    },
    PushClip(Rect),
    PopClip,
}

#[derive(Debug, Clone)]
pub struct Layer {
    pub ops: Vec<Op>,
    pub opacity: f32,
    pub dx: f32,
    pub dy: f32,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            ops: Vec::new(),
            opacity: 1.0,
            dx: 0.0,
            dy: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub key: String,
    /// Onde se clica.
    pub r: Rect,
    /// O que se ve: e isto que o contorno do foco segue.
    pub shape: Shape,
    pub action: Action,
    /// Frase da faixa de contexto.
    pub desc: String,
    pub kind: Kind,
    pub selected: bool,
    pub scroll: Option<(u8, Rect)>,
    pub disabled: bool,
    /// As bolas de um ajuste: a metade de cima sobe, a de baixo desce.
    pub spin: Option<Rect>,
    /// Calha de um controle deslizante.
    pub track: Option<Rect>,
    /// Zonas com acao propria dentro do alvo (amostras de tema).
    pub picks: Vec<(Rect, Action)>,
    /// Espaco acima que tambem deve ficar a vista (a pilula do grupo).
    pub lead: f32,
    /// A palavra escrita no botao, que a dica do rodape repete.
    pub label: Option<&'static str>,
}

#[derive(Default)]
pub struct Frame {
    /// O cursor do campo de texto, se houver um.
    pub caret: Option<Rect>,
    pub layers: Vec<Layer>,
    pub hits: Vec<Hit>,
    /// Dicas clicaveis da barra de comandos. Fora de `hits`: nao tiram o foco.
    pub bar: Vec<(Rect, Cmd)>,
    /// Deslizante de som aberto: canal, zona em que o rato o segura, e a calha.
    pub popover: Option<(Channel, Rect, Rect)>,
}

pub type Measure<'a> = dyn Fn(&str, f32, Face, f32) -> f32 + 'a;

pub struct Ui<'a> {
    /// Tamanho da janela em unidades.
    pub w: f32,
    pub h: f32,
    /// Pixeis logicos por unidade.
    pub logical: f32,
    /// Pixeis do ecra por unidade.
    pub px: f32,
    pub frame: Frame,
    /// Chave com o foco.
    pub focus: &'a str,
    pub theme: Theme,
    measure: &'a Measure<'a>,
    /// A largura que os nomes das linhas dos ajustes pedem, neste idioma.
    pub column: f32,
    scroll: Option<(u8, Rect)>,
    /// Os alvos ficam no sitio final, mesmo com a camada ainda a deslizar.
    pub anchor: bool,
    /// Com o teclado o contorno laranja basta: nada de um segundo por dentro.
    pub keys: bool,
}

impl<'a> Ui<'a> {
    pub fn new(
        w: f32,
        h: f32,
        px: f32,
        focus: &'a str,
        theme: Theme,
        measure: &'a Measure<'a>,
    ) -> Ui<'a> {
        let mut frame = Frame::default();
        frame.layers.push(Layer::default());
        Ui {
            w,
            h,
            logical: 1.0,
            px,
            frame,
            focus,
            theme,
            measure,
            column: 0.0,
            scroll: None,
            anchor: false,
            keys: false,
        }
    }

    fn top(&mut self) -> &mut Layer {
        if self.frame.layers.is_empty() {
            self.frame.layers.push(Layer::default());
        }
        let n = self.frame.layers.len() - 1;
        &mut self.frame.layers[n]
    }

    /// Comeca uma camada com opacidade e deslocamento proprios (animacoes).
    pub fn layer(&mut self, opacity: f32, dx: f32, dy: f32) {
        self.frame.layers.push(Layer {
            ops: Vec::new(),
            opacity,
            dx,
            dy,
        });
    }

    pub fn op(&mut self, op: Op) {
        self.top().ops.push(op);
    }

    pub fn quad(&mut self, r: Rect, style: Style) {
        self.op(Op::Quad(r, Box::new(style)));
    }

    pub fn fill(&mut self, r: Rect, c: Rgba) {
        self.quad(r, Style::solid(c));
    }

    pub fn text(&mut self, mut t: Text) {
        if t.color.a < 0.0 {
            t.color = self.theme.text;
        }
        t.edge_color = self.theme.deep;
        self.op(Op::Text(Box::new(t)));
    }

    pub fn image(&mut self, key: ImgKey, r: Rect, radius: f32) {
        self.op(Op::Image {
            key,
            r,
            radius,
            name: None,
            data: None,
            failed: false,
        });
    }

    /// O avatar escolhido (ou uma miniatura).
    pub fn avatar(&mut self, avatar: crate::settings::Avatar, r: Rect, radius: f32) {
        let side = self.device(r.w.max(r.h));
        self.image(
            ImgKey::Avatar {
                id: avatar.id(),
                side,
            },
            r,
            radius,
        );
    }

    /// Capa de um jogo, ou o azulejo de ardosia com o nome quando nao ha arte.
    pub fn art(
        &mut self,
        src: Option<&PathBuf>,
        r: Rect,
        radius: f32,
        name: Option<&str>,
        size: f32,
    ) {
        self.quad(r, Style::solid(self.theme.placeholder).radius(radius));
        let name = name.map(|n| SharedString::from(n.to_string()));
        match src {
            Some(src) => {
                let key = ImgKey::Art {
                    src: src.clone(),
                    w: self.device(r.w),
                    h: self.device(r.h),
                };
                self.op(Op::Image {
                    key,
                    r,
                    radius,
                    name,
                    data: None,
                    failed: false,
                });
            }
            None => {
                if let Some(name) = name {
                    self.text(Text::new(name, r.inset(3.0), size).color(white()).center());
                }
            }
        }
    }

    /// O icone de um jogo; quem nao tem um leva o do Orbe.
    pub fn game_icon(&mut self, game: &orbe_core::Game, r: Rect) {
        match crate::cover::icon(game) {
            Some(src) => self.art(Some(&src), r, 4.0, None, crate::tokens::TEXT_XS),
            None => {
                let name = crate::brands::game(self.device(r.w), self.theme.dark);
                self.vector(name, r);
            }
        }
    }

    pub fn device(&self, u: f32) -> u32 {
        (u * self.px).round().max(1.0) as u32
    }

    pub fn svg(&mut self, name: &'static str, r: Rect, color: Rgba) {
        self.op(Op::Svg {
            name,
            r,
            color,
            angle: 0.0,
        });
    }

    /// O icone de um launcher, no nivel de detalhe que o tamanho aguenta.
    pub fn launcher(&mut self, id: orbe_core::LauncherId, r: Rect) {
        self.vector(
            crate::brands::name(id, self.device(r.w), self.theme.dark),
            r,
        );
    }

    pub fn vector(&mut self, name: &'static str, r: Rect) {
        let key = ImgKey::Vector {
            name,
            w: self.device(r.w),
            h: self.device(r.h),
        };
        self.image(key, r, 0.0);
    }

    pub fn measure(&self, s: &str, size: f32, face: Face, spacing: f32) -> f32 {
        (self.measure)(s, size, face, spacing)
    }

    pub fn clip(&mut self, r: Rect) {
        self.op(Op::PushClip(r));
    }

    pub fn unclip(&mut self) {
        self.op(Op::PopClip);
    }

    /// Daqui ate `end_scroll`, os alvos pertencem a lista `id`, visivel em `view`.
    pub fn begin_scroll(&mut self, id: u8, view: Rect) {
        self.scroll = Some((id, view));
        self.clip(view);
    }

    /// So os alvos: para quem desenha a lista em varias camadas e recorta cada uma.
    pub fn scroll_in(&mut self, list: Option<(u8, Rect)>) {
        self.scroll = list;
    }

    pub fn end_scroll(&mut self) {
        self.scroll = None;
        self.unclip();
    }

    pub fn focused(&self, key: &str) -> bool {
        self.focus == key
    }

    /// Um alvo, com a forma do que se ve dele.
    pub fn hit(
        &mut self,
        key: impl Into<String>,
        shape: Shape,
        action: Action,
        desc: impl Into<String>,
        kind: Kind,
    ) {
        let shape = self.settled(shape);
        let scroll = self.scroll;
        self.frame.hits.push(Hit {
            key: key.into(),
            r: shape.r,
            shape,
            action,
            desc: desc.into(),
            kind,
            selected: false,
            scroll,
            disabled: false,
            spin: None,
            track: None,
            picks: Vec::new(),
            lead: 0.0,
            label: None,
        });
    }

    fn settled(&mut self, shape: Shape) -> Shape {
        if self.anchor {
            return shape;
        }
        let layer = self.top();
        let (dx, dy) = (layer.dx, layer.dy);
        shape.offset(dx, dy)
    }

    /// O ultimo alvo ve-se menor do que a zona onde se clica.
    pub fn reshape(&mut self, shape: Shape) {
        let shape = self.settled(shape);
        if let Some(h) = self.frame.hits.last_mut() {
            h.shape = shape;
        }
    }

    /// O contorno do ultimo alvo sai so isto para fora.
    pub fn reach(&mut self, reach: f32) {
        if let Some(h) = self.frame.hits.last_mut() {
            h.shape.reach = reach;
        }
    }

    pub fn last_hit(&mut self) -> Option<&mut Hit> {
        self.frame.hits.last_mut()
    }

    /// Janela modal: a partir daqui so os alvos de cima contam.
    pub fn modal(&mut self) {
        self.frame.hits.clear();
        self.scroll = None;
    }
}
