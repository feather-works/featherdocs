//! O `\meaning`: o significado escrito como o TeX escreve (`macro:#1->corpo`, `the letter A`, `\count12`…).

use crate::macros::Item;
use crate::motor::{Motor, Prim, Sig, Tipo};
use crate::token::{Cat, Token};

impl Motor {
    /// O texto do `\meaning` de `t`.
    pub(crate) fn texto_do_significado(&self, t: &Token) -> String {
        let escape: String = self.escape().into_iter().collect();
        let nome = |n: &str| format!("{escape}{n}");
        let tokens = |v: &[Token]| self.como_caracteres(v, true).iter().map(|t| if let Token::Car(c, _) = t { *c } else { ' ' }).collect::<String>();
        let s = match t {
            Token::Car(c, k) => return do_caractere(*c, *k),
            t => self.significado(t),
        };
        match s {
            None => "undefined".into(),
            Some(Sig::Car(c, k)) => do_caractere(c, k),
            Some(Sig::Macro(m)) => {
                let texto = |itens: &[Item]| {
                    let mut s = String::new();
                    for item in itens {
                        match item {
                            Item::P(n) => s.push_str(&format!("#{n}")),
                            // O caractere de parâmetro sai dobrado, como no TeX (`##`, ou `^^@^^@` se for o 0).
                            Item::T(t @ Token::Car(_, Cat::Parametro)) => s.push_str(&tokens(&[t.clone(), t.clone()])),
                            Item::T(t) => s.push_str(&tokens(std::slice::from_ref(t))),
                        }
                    }
                    s
                };
                let mut prefixo = String::new();
                if m.protegida {
                    prefixo.push_str(&nome("protected"));
                }
                if m.longa {
                    prefixo.push_str(&nome("long"));
                }
                if !prefixo.is_empty() {
                    prefixo.push(' ');
                }
                format!("{prefixo}macro:{}->{}", texto(&m.parametros), texto(&m.corpo))
            }
            Some(Sig::Prim(p)) => nome(crate::motor::nome_da_primitiva(p)),
            Some(Sig::Registro(tipo, n)) => match crate::parametros::nome(tipo, n) {
                Some(p) => nome(p),
                None => {
                    let r = match tipo {
                        Tipo::Contador => "count",
                        Tipo::Medida => "dimen",
                        Tipo::Espaco => "skip",
                        Tipo::Mu => "muskip",
                        _ => "toks",
                    };
                    format!("{}{n}", nome(r))
                }
            },
            Some(Sig::Constante(Prim::Chardef, v)) => format!("{}\"{v:X}", nome("char")),
            Some(Sig::Constante(_, v)) => format!("{}\"{v:X}", nome("mathchar")),
            Some(Sig::Fonte(f)) => format!("select font {f}"),
        }
    }

    /// O `\escapechar` como caractere (nenhum, se ele está fora dos caracteres).
    pub(crate) fn escape(&self) -> Option<char> {
        let (tipo, n) = crate::parametros::inteiro("escapechar");
        u32::try_from(self.numero_de(tipo, n)).ok().and_then(char::from_u32)
    }
}

fn do_caractere(c: char, k: Cat) -> String {
    let tipo = match k {
        Cat::Abre => "begin-group character",
        Cat::Fecha => "end-group character",
        Cat::Matematica => "math shift character",
        Cat::Alinha => "alignment tab character",
        Cat::Parametro => "macro parameter character",
        Cat::Sobrescrito => "superscript character",
        Cat::Subscrito => "subscript character",
        Cat::Espaco => "blank space",
        Cat::Letra => "the letter",
        _ => "the character",
    };
    format!("{tipo} {c}")
}
