//! Teclado no ecra, para o controle: teclas, edicao do texto e limites.

/// Maximo de caracteres num campo (o mesmo do teclado fisico).
pub const LIMIT: usize = 40;
/// Um nome de jogo pode ser mais comprido.
pub const NAME_LIMIT: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Erase,
    Space,
    Shift,
    /// Passar das letras aos acentos e voltar.
    Page,
    Ok,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Osk {
    pub shift: bool,
    pub accents: bool,
    /// O texto (e a selecao) ao abrir, para cancelar.
    pub before: (String, bool),
    /// Abriu junto com a janela do campo: cancelar fecha as duas.
    pub with_dialog: bool,
    /// O campo da janela de juntar para onde se escreve.
    pub field: Option<crate::action::Field>,
}

const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjklç", "zxcvbnm"];
// Com os sinais de um caminho e dos parametros de um jogo juntado.
const ACCENTS: [&str; 4] = ["áàâã:\\/.", "éêíú-_=+", "óôõç\"'()", "ñü¿¡!?&%"];

/// As filas de teclas da pagina; a ultima e sempre a das teclas largas.
pub fn rows(accents: bool) -> Vec<Vec<Key>> {
    let chars: &[&str] = if accents { &ACCENTS } else { &LETTERS };
    let mut out: Vec<Vec<Key>> = chars
        .iter()
        .map(|row| row.chars().map(Key::Char).collect())
        .collect();
    out.push(vec![Key::Shift, Key::Page, Key::Space, Key::Erase, Key::Ok]);
    out
}

pub fn upper(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

/// Escreve no fim; o primeiro caracter substitui um texto selecionado.
pub fn insert(text: &mut String, selected: &mut bool, typed: &str, limit: usize) {
    if std::mem::take(selected) {
        text.clear();
    }
    for c in typed.chars().filter(|c| !c.is_control()) {
        if text.chars().count() < limit {
            text.push(c);
        }
    }
}

pub fn erase(text: &mut String, selected: &mut bool) {
    if std::mem::take(selected) {
        text.clear();
    } else {
        text.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_with_accents_and_limit() {
        let mut t = String::from("Ana");
        let mut sel = true;
        insert(&mut t, &mut sel, "I", LIMIT);
        insert(&mut t, &mut sel, "nês", LIMIT);
        assert_eq!((t.as_str(), sel), ("Inês", false));
        erase(&mut t, &mut sel);
        assert_eq!(t, "Inê");
        insert(&mut t, &mut sel, &"é".repeat(60), LIMIT);
        assert_eq!(t.chars().count(), LIMIT);
        sel = true;
        erase(&mut t, &mut sel);
        assert!(t.is_empty());
        assert_eq!(upper('ç'), 'Ç');
        assert_eq!(upper('ã'), 'Ã');
    }

    #[test]
    fn every_asked_key_is_there() {
        let all: Vec<Key> = rows(false)
            .into_iter()
            .chain(rows(true))
            .flatten()
            .collect();
        // Um caminho e os parametros tambem se escrevem so com o controle.
        for c in r"abcdefghijklmnopqrstuvwxyz0123456789áàâãéêíóôõúç:\/.-_=".chars() {
            assert!(all.contains(&Key::Char(c)), "{c}");
        }
        for k in [Key::Erase, Key::Space, Key::Shift, Key::Page, Key::Ok] {
            assert!(all.contains(&k));
        }
    }
}
