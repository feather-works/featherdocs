//! Os tokens do TeX: um caractere com a sua categoria, ou uma sequência de controle.

use std::rc::Rc;

/// As 16 categorias (catcodes) do TeX.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cat {
    Escape,
    Abre,
    Fecha,
    Matematica,
    Alinha,
    FimDeLinha,
    Parametro,
    Sobrescrito,
    Subscrito,
    Ignorado,
    Espaco,
    Letra,
    Outro,
    Ativo,
    Comentario,
    Invalido,
}

impl Cat {
    /// A categoria do número `n` (o `\catcode`); fora de 0–15, `Outro`.
    pub fn de(n: i64) -> Cat {
        use Cat::*;
        [Escape, Abre, Fecha, Matematica, Alinha, FimDeLinha, Parametro, Sobrescrito, Subscrito, Ignorado, Espaco, Letra, Outro, Ativo, Comentario, Invalido]
            .get(usize::try_from(n).unwrap_or(12))
            .copied()
            .unwrap_or(Outro)
    }

    /// A categoria inicial do caractere: a do IniTeX, com as letras do Unicode como letras (como no XeTeX)
    /// e o `~` ativo (como no plain e no LaTeX).
    pub fn inicial(c: char) -> Cat {
        match c {
            '\\' => Cat::Escape,
            '{' => Cat::Abre,
            '}' => Cat::Fecha,
            '$' => Cat::Matematica,
            '&' => Cat::Alinha,
            '\r' => Cat::FimDeLinha,
            '#' => Cat::Parametro,
            '^' => Cat::Sobrescrito,
            '_' => Cat::Subscrito,
            '\0' => Cat::Ignorado,
            ' ' | '\t' => Cat::Espaco,
            '~' => Cat::Ativo,
            '%' => Cat::Comentario,
            '\u{7f}' => Cat::Invalido,
            c if c.is_alphabetic() => Cat::Letra,
            _ => Cat::Outro,
        }
    }
}

/// Um token. O caractere ativo (`~`) é uma sequência de controle com o nome `"\0~"`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    Car(char, Cat),
    Cs(Rc<str>),
}

impl Token {
    pub fn cs(nome: &str) -> Token {
        Token::Cs(nome.into())
    }

    /// O nome da sequência de controle do caractere ativo `c`.
    pub fn ativo(c: char) -> Token {
        Token::Cs(format!("\0{c}").into())
    }

    /// O caractere de um nome de ativo (`"\0~"`). O `\^^@` (nome `"\0"`, um caractere só) não é ativo.
    pub fn ativo_de(nome: &str) -> Option<char> {
        let mut c = nome.chars();
        if c.next() != Some('\0') {
            return None;
        }
        c.next().filter(|_| c.next().is_none())
    }

    pub fn e(&self, cat: Cat) -> bool {
        matches!(self, Token::Car(_, k) if *k == cat)
    }
}

/// Os tokens como texto, para ler e para os testes: `\nome ` para as sequências de controle.
pub fn como_texto(tokens: &[Token]) -> String {
    let mut s = String::new();
    for t in tokens {
        match t {
            Token::Car(c, _) => s.push(*c),
            Token::Cs(n) if Token::ativo_de(n).is_some() => s.push_str(&n[1..]),
            Token::Cs(n) => {
                s.push('\\');
                s.push_str(n);
                if n.chars().all(char::is_alphabetic) {
                    s.push(' ');
                }
            }
        }
    }
    s
}
