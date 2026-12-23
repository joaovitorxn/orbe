//! Leitor do formato de texto VDF/ACF (KeyValues) da Valve.
use std::borrow::Cow;

const MAX_DEPTH: usize = 64;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum VdfError {
    #[error("texto entre aspas sem fim")]
    UnterminatedString,
    #[error("chavetas desequilibradas")]
    UnbalancedBrace,
    #[error("chave sem valor")]
    MissingValue,
    #[error("chaveta sem chave")]
    MissingKey,
    #[error("niveis a mais")]
    TooDeep,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Str(String),
    Obj(Object),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Object(pub Vec<(String, Value)>);

impl Object {
    /// Chaves sao comparadas sem distinguir maiusculas, como faz o Steam.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Str(s) => Some(s),
            Value::Obj(_) => None,
        }
    }

    pub fn obj(&self, key: &str) -> Option<&Object> {
        match self.get(key)? {
            Value::Obj(o) => Some(o),
            Value::Str(_) => None,
        }
    }
}

enum Token<'a> {
    Str(Cow<'a, str>),
    Open,
    Close,
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn next(&mut self) -> Result<Option<Token<'a>>, VdfError> {
        loop {
            let rest = self.src[self.pos..].trim_start();
            self.pos = self.src.len() - rest.len();
            if rest.starts_with("//") {
                self.pos += rest.find('\n').unwrap_or(rest.len());
            } else if rest.starts_with('[') {
                // Condicoes como [$WIN32] sao ignoradas.
                self.pos += rest.find(']').map_or(rest.len(), |i| i + 1);
            } else {
                break;
            }
        }
        let rest = &self.src[self.pos..];
        let Some(first) = rest.chars().next() else {
            return Ok(None);
        };
        match first {
            '{' => {
                self.pos += 1;
                Ok(Some(Token::Open))
            }
            '}' => {
                self.pos += 1;
                Ok(Some(Token::Close))
            }
            '"' => self.quoted().map(|s| Some(Token::Str(s))),
            _ => {
                let end = rest
                    .find(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '"'))
                    .unwrap_or(rest.len());
                self.pos += end;
                Ok(Some(Token::Str(Cow::Borrowed(&rest[..end]))))
            }
        }
    }

    fn quoted(&mut self) -> Result<Cow<'a, str>, VdfError> {
        let body = &self.src[self.pos + 1..];
        let mut escaped = false;
        let mut chars = body.char_indices();
        while let Some((i, c)) = chars.next() {
            if c == '\\' {
                escaped = true;
                chars.next();
            } else if c == '"' {
                self.pos += i + 2;
                let raw = &body[..i];
                return Ok(if escaped {
                    Cow::Owned(unescape(raw))
                } else {
                    Cow::Borrowed(raw)
                });
            }
        }
        Err(VdfError::UnterminatedString)
    }
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(e @ ('\\' | '"')) => out.push(e),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

enum Event<'a, 'p> {
    Open(Cow<'a, str>),
    Close,
    Pair(&'p [Cow<'a, str>], Cow<'a, str>, Cow<'a, str>),
}

fn walk<'a>(src: &'a str, mut sink: impl FnMut(Event<'a, '_>)) -> Result<(), VdfError> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut lexer = Lexer { src, pos: 0 };
    let mut path: Vec<Cow<'a, str>> = Vec::new();
    while let Some(token) = lexer.next()? {
        match token {
            Token::Close => {
                path.pop().ok_or(VdfError::UnbalancedBrace)?;
                sink(Event::Close);
            }
            Token::Open => return Err(VdfError::MissingKey),
            Token::Str(key) => match lexer.next()? {
                Some(Token::Str(value)) => sink(Event::Pair(&path, key, value)),
                Some(Token::Open) => {
                    if path.len() >= MAX_DEPTH {
                        return Err(VdfError::TooDeep);
                    }
                    sink(Event::Open(key.clone()));
                    path.push(key);
                }
                Some(Token::Close) | None => return Err(VdfError::MissingValue),
            },
        }
    }
    if path.is_empty() {
        Ok(())
    } else {
        Err(VdfError::UnbalancedBrace)
    }
}

/// Le o documento inteiro para uma arvore.
pub(crate) fn parse(src: &str) -> Result<Object, VdfError> {
    let mut stack: Vec<(String, Object)> = vec![(String::new(), Object::default())];
    walk(src, |event| match event {
        Event::Open(key) => stack.push((key.into_owned(), Object::default())),
        Event::Close => {
            if let Some((key, object)) = stack.pop()
                && let Some((_, parent)) = stack.last_mut()
            {
                parent.0.push((key, Value::Obj(object)));
            }
        }
        Event::Pair(_, key, value) => {
            if let Some((_, parent)) = stack.last_mut() {
                parent
                    .0
                    .push((key.into_owned(), Value::Str(value.into_owned())));
            }
        }
    })?;
    Ok(stack.pop().map(|(_, o)| o).unwrap_or_default())
}

/// Percorre os pares sem guardar nada: serve para ficheiros que contem dados
/// sensiveis, dos quais so se querem alguns valores.
pub(crate) fn visit(
    src: &str,
    mut on_pair: impl FnMut(&[Cow<'_, str>], &str, &str),
) -> Result<(), VdfError> {
    walk(src, |event| {
        if let Event::Pair(path, key, value) = event {
            on_pair(path, &key, &value);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesting_comments_and_conditionals() {
        let doc = parse(
            "\u{feff}// cabecalho\n\"Root\"\n{\n  \"a\" \"1\" // fim\n  b two [$WIN32]\n  \"In\" { \"c\" \"3\" }\n  \"Empty\" {}\n}\n",
        )
        .unwrap();
        let root = doc.obj("root").unwrap();
        assert_eq!(root.str("A"), Some("1"));
        assert_eq!(root.str("b"), Some("two"));
        assert_eq!(root.obj("in").unwrap().str("c"), Some("3"));
        assert_eq!(root.obj("empty"), Some(&Object::default()));
    }

    #[test]
    fn escapes_and_accents() {
        let doc = parse(r#""p" "C:\\Jogos\\Ação" "q" "diz \"ola\"\tfim" "u" "// {}""#).unwrap();
        assert_eq!(doc.str("p"), Some(r"C:\Jogos\Ação"));
        assert_eq!(doc.str("q"), Some("diz \"ola\"\tfim"));
        assert_eq!(doc.str("u"), Some("// {}"));
    }

    #[test]
    fn malformed_input_is_an_error() {
        assert_eq!(parse("\"a"), Err(VdfError::UnterminatedString));
        assert_eq!(parse("\"a\" \"b\\\""), Err(VdfError::UnterminatedString));
        assert_eq!(parse("a { b c"), Err(VdfError::UnbalancedBrace));
        assert_eq!(parse("}"), Err(VdfError::UnbalancedBrace));
        assert_eq!(parse("\"a\""), Err(VdfError::MissingValue));
        assert_eq!(parse("a { b }"), Err(VdfError::MissingValue));
        assert_eq!(parse("{ }"), Err(VdfError::MissingKey));
        assert_eq!(parse(&"a {".repeat(100_000)), Err(VdfError::TooDeep));
    }

    #[test]
    fn arbitrary_truncations_never_panic() {
        let text = "\"Raiz\" { \"ç\" \"\\\\é\\\"\" [x] // ü\n n { } }";
        for (i, _) in text.char_indices() {
            let _ = parse(&text[..i]);
        }
    }

    #[test]
    fn visit_reports_the_path() {
        let mut seen = Vec::new();
        visit("a { b { c 1 } } d 2", |path, key, value| {
            seen.push(format!("{}:{key}={value}", path.join("/")));
        })
        .unwrap();
        assert_eq!(seen, ["a/b:c=1", ":d=2"]);
    }
}
