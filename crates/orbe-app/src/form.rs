//! A janela de juntar um jogo: o que la esta escrito, o que se confere, a copia da
//! capa e a janela de ficheiros (falsa nos testes, que nunca abrem a verdadeira).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use orbe_core::{AddedGame, Refusal, Target, added_id, clean_path, default_name, inspect};

use crate::action::Field;
use crate::i18n::strings as msg;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Cover {
    /// Sem capa: o icone do programa.
    #[default]
    None,
    /// A que ja esta na pasta do Orbe.
    Saved(String),
    /// Uma imagem escolhida agora, ainda por copiar.
    Chosen(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormError {
    Refused(Refusal),
    Duplicate(String),
    Image,
}

impl FormError {
    pub fn text(&self) -> String {
        match self {
            FormError::Refused(r) => match r {
                Refusal::Empty => msg::err_empty(),
                Refusal::Missing => msg::err_missing(),
                Refusal::Folder => msg::err_folder(),
                Refusal::NotExe => msg::err_not_exe(),
                Refusal::Network => msg::err_network(),
                Refusal::Blocked => msg::err_blocked(),
                Refusal::Itself => msg::err_itself(),
                Refusal::Shortcut => msg::err_shortcut(),
            }
            .into(),
            FormError::Duplicate(name) => msg::err_duplicate(name),
            FormError::Image => msg::err_image().into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GameForm {
    pub path: String,
    pub name: String,
    pub args: String,
    /// O nome foi proposto e ninguem lhe mexeu: segue o caminho, e escrever substitui-o.
    pub name_fresh: bool,
    pub cover: Cover,
    pub error: Option<FormError>,
}

impl GameForm {
    pub fn edit(game: &AddedGame) -> GameForm {
        GameForm {
            path: game.exe.display().to_string(),
            name: game.name.clone(),
            args: game.args.clone(),
            name_fresh: false,
            cover: game.cover.clone().map_or(Cover::None, Cover::Saved),
            error: None,
        }
    }

    pub fn field(&self, field: Field) -> &str {
        match field {
            Field::Path => &self.path,
            Field::Name => &self.name,
            Field::Args => &self.args,
        }
    }

    pub fn field_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::Path => &mut self.path,
            Field::Name => &mut self.name,
            Field::Args => &mut self.args,
        }
    }

    /// Depois de se mexer num campo: o erro antigo sai e, se o caminho ja for um
    /// programa, propoem-se o nome e os parametros do atalho.
    pub fn changed(&mut self, field: Field, own: Option<&Path>) {
        self.error = None;
        if field == Field::Name {
            self.name_fresh = false;
            return;
        }
        if field != Field::Path || !(self.name.is_empty() || self.name_fresh) {
            return;
        }
        let path = clean_path(&self.path).to_ascii_lowercase();
        if (path.ends_with(".exe") || path.ends_with(".lnk"))
            && let Ok(target) = inspect(&self.path, own)
        {
            self.propose(&target);
        } else if self.name_fresh {
            self.name.clear();
            self.name_fresh = false;
        }
    }

    fn propose(&mut self, target: &Target) {
        if self.name.is_empty() || self.name_fresh {
            self.name = default_name(&target.exe)
                .chars()
                .take(Field::Name.limit())
                .collect();
            self.name_fresh = true;
        }
        if self.args.is_empty() {
            self.args = target.args.clone();
        }
    }

    /// Um programa escolhido na janela de ficheiros ou largado: confere logo.
    pub fn take_program(&mut self, path: &Path, own: Option<&Path>) {
        self.path = path.display().to_string();
        match inspect(&self.path, own) {
            Ok(target) => {
                self.error = None;
                self.propose(&target);
            }
            Err(r) => self.error = Some(FormError::Refused(r)),
        }
    }

    pub fn take_cover(&mut self, path: &Path) {
        if image::image_dimensions(path).is_ok() {
            self.cover = Cover::Chosen(path.into());
            self.error = None;
        } else {
            self.error = Some(FormError::Image);
        }
    }

    /// O programa a gravar, se puder entrar. `editing`: o jogo que se esta a alterar.
    pub fn check(
        &self,
        added: &[AddedGame],
        editing: Option<&str>,
        own: Option<&Path>,
    ) -> Result<Target, FormError> {
        let target = inspect(&self.path, own).map_err(FormError::Refused)?;
        let same = added_id(&target.exe);
        match added
            .iter()
            .find(|g| Some(g.id.as_str()) != editing && added_id(&g.exe) == same)
        {
            Some(g) => Err(FormError::Duplicate(g.name.clone())),
            None => Ok(target),
        }
    }
}

/// O identificador de um jogo novo. So difere do caminho se esse for o de um jogo
/// que entretanto se mudou de sitio (e que fica com as suas horas).
pub fn new_id(exe: &Path, added: &[AddedGame]) -> String {
    let base = added_id(exe);
    let taken = |id: &str| added.iter().any(|g| g.id == id);
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}#{n}"))
        .find(|id| !taken(id))
        .unwrap_or(base)
}

/// O maior lado de uma capa guardada.
const COVER_W: u32 = 1280;
const COVER_H: u32 = 720;

/// Copia a imagem, reduzida, para a pasta de capas; devolve o nome do ficheiro.
pub fn save_cover(source: &Path, covers: &Path, id: &str, stamp: u128) -> Option<String> {
    let image = image::ImageReader::open(source)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .map_err(|e| log::warn!("{e}"))
        .ok()?;
    let image = if image.width() > COVER_W || image.height() > COVER_H {
        image.resize(COVER_W, COVER_H, image::imageops::FilterType::Lanczos3)
    } else {
        image
    };
    // FNV-1a: so para um nome de ficheiro curto e sem caracteres do caminho.
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    let name = format!("{hash:016x}-{stamp}.png");
    std::fs::create_dir_all(covers).ok()?;
    image
        .to_rgba8()
        .save(covers.join(&name))
        .map_err(|e| log::warn!("{e}"))
        .ok()?;
    Some(name)
}

/// Apaga uma copia nossa (nunca o original).
pub fn delete_cover(covers: &Path, name: &str) {
    if let Err(e) = std::fs::remove_file(covers.join(name)) {
        log::warn!("{name}: {e}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Program,
    Cover,
}

/// Quem responde a "Procurar…".
#[derive(Debug, Default)]
pub enum Picker {
    /// A janela do Windows.
    #[default]
    Windows,
    /// Roteiros e testes: respostas preparadas; sem nenhuma, "Cancelar".
    Scripted(VecDeque<Option<PathBuf>>),
}

/// Abre a janela do Windows noutra thread; a resposta chega pelo canal.
pub fn ask_windows(owner: isize, pick: Pick) -> async_channel::Receiver<Option<PathBuf>> {
    let (tx, rx) = async_channel::bounded(1);
    let (title, label, patterns) = match pick {
        Pick::Program => (msg::add_game(), msg::program_files(), "*.exe;*.lnk"),
        Pick::Cover => (
            msg::cover_label(),
            msg::image_files(),
            "*.png;*.jpg;*.jpeg;*.webp",
        ),
    };
    // Se a thread nao arrancar, o canal fecha e o recetor percebe.
    let _ = std::thread::Builder::new()
        .name("orbe-picker".into())
        .spawn(move || {
            let chosen = orbe_core::pick_file(owner, title, label, patterns);
            let _ = tx.send_blocking(chosen);
        });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(tag: &str) -> Dir {
            let dir = std::env::temp_dir().join(format!("orbe-form-{tag}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
        fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, "x").unwrap();
            path
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn game(exe: &Path, name: &str) -> AddedGame {
        AddedGame {
            id: added_id(exe),
            name: name.into(),
            exe: exe.into(),
            args: String::new(),
            cover: None,
            added: 0,
        }
    }

    #[test]
    fn typing_a_path_proposes_the_name_until_it_is_edited() {
        let dir = Dir::new("name");
        let exe = dir.file("super_bolha.exe");
        let mut form = GameForm {
            path: format!("\"{}\"", exe.display()),
            ..GameForm::default()
        };
        form.changed(Field::Path, None);
        assert_eq!(form.name, "Super Bolha");
        assert!(form.name_fresh);
        // Um caminho incompleto retira a proposta.
        form.path.truncate(5);
        form.changed(Field::Path, None);
        assert_eq!(form.name, "");
        form.name = "Meu jogo".into();
        form.changed(Field::Name, None);
        form.path = exe.display().to_string();
        form.changed(Field::Path, None);
        assert_eq!(form.name, "Meu jogo");
    }

    #[test]
    fn a_path_already_added_is_refused_by_name() {
        let dir = Dir::new("dup");
        let exe = dir.file("Ação.exe");
        let added = [game(&exe, "Ação")];
        let form = GameForm {
            path: exe.display().to_string().to_uppercase(),
            ..GameForm::default()
        };
        assert_eq!(
            form.check(&added, None, None),
            Err(FormError::Duplicate("Ação".into()))
        );
        // Ao alterar esse mesmo jogo nao e repetido.
        assert!(form.check(&added, Some(&added[0].id), None).is_ok());
        let missing = GameForm {
            path: dir.0.join("nada.exe").display().to_string(),
            ..GameForm::default()
        };
        assert_eq!(
            missing.check(&added, None, None),
            Err(FormError::Refused(Refusal::Missing))
        );
    }

    #[test]
    fn a_new_game_never_takes_the_identity_of_a_moved_one() {
        let old = PathBuf::from(r"C:\J\a.exe");
        let mut moved = game(&old, "A");
        assert_eq!(new_id(&old, &[]), moved.id);
        moved.exe = r"D:\J\a.exe".into();
        assert_eq!(new_id(&old, &[moved.clone()]), format!("{}#2", moved.id));
    }

    #[test]
    fn covers_are_copied_smaller_and_the_original_stays() {
        let dir = Dir::new("cover");
        for ext in ["png", "jpg", "webp"] {
            let source = dir.0.join(format!("capa é.{ext}"));
            let big = image::RgbImage::from_pixel(2000, 1000, image::Rgb([10, 200, 90]));
            big.save(&source).unwrap();
            let covers = dir.0.join("covers");
            let name = save_cover(&source, &covers, "added:x", 7).expect(ext);
            let (w, h) = image::image_dimensions(covers.join(&name)).unwrap();
            assert_eq!((w, h), (1280, 640), "{ext}");
            assert!(source.exists());
            delete_cover(&covers, &name);
            assert!(!covers.join(&name).exists());
        }
        let mut form = GameForm::default();
        form.take_cover(&dir.file("nao-e-imagem.png"));
        assert_eq!(
            (form.cover, form.error),
            (Cover::None, Some(FormError::Image))
        );
    }
}
