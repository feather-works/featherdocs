//! O olho e a boca do TeX (capítulo 7 do *TeX: The Program*): o texto vira tokens linha a linha,
//! com as categorias em vigor no momento da leitura (um `\catcode` vale já na linha seguinte do texto).

use crate::token::{Cat, Token};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Estado {
    /// Começo de linha: o fim de linha aqui é um `\par`.
    NovaLinha,
    /// Meio da linha: o espaço e o fim de linha viram um espaço.
    Meio,
    /// Depois de um espaço ou de uma palavra de controle: os espaços são pulados.
    PulandoEspacos,
}

pub struct Leitor {
    linhas: Vec<Vec<char>>,
    l: usize,
    c: usize,
    estado: Estado,
}

impl Leitor {
    pub fn novo(texto: &str) -> Leitor {
        // Cada linha sem os espaços do fim e com o `\endlinechar` (o `\r`).
        let linhas = texto
            .lines()
            .map(|l| {
                let mut v: Vec<char> = l.trim_end_matches(' ').chars().collect();
                v.push('\r');
                v
            })
            .collect();
        Leitor { linhas, l: 0, c: 0, estado: Estado::NovaLinha }
    }

    /// `\endinput`: o arquivo acaba no fim da linha atual.
    pub fn encerrar(&mut self) {
        self.linhas.truncate(self.l + 1);
    }

    fn proxima_linha(&mut self) {
        self.l += 1;
        self.c = 0;
        self.estado = Estado::NovaLinha;
    }

    /// O próximo token, com as categorias de `cat`; `None` no fim do texto.
    pub fn proximo(&mut self, cat: &dyn Fn(char) -> Cat) -> Option<Token> {
        loop {
            let linha = self.linhas.get(self.l)?;
            let Some(&ch) = linha.get(self.c) else {
                self.proxima_linha();
                continue;
            };
            self.c += 1;
            match cat(ch) {
                Cat::Escape => return Some(self.sequencia(cat)),
                Cat::FimDeLinha => {
                    let antes = self.estado;
                    self.proxima_linha();
                    match antes {
                        Estado::NovaLinha => return Some(Token::cs("par")),
                        Estado::Meio => return Some(Token::Car(' ', Cat::Espaco)),
                        Estado::PulandoEspacos => {}
                    }
                }
                Cat::Espaco if self.estado == Estado::Meio => {
                    self.estado = Estado::PulandoEspacos;
                    return Some(Token::Car(' ', Cat::Espaco));
                }
                Cat::Espaco | Cat::Ignorado | Cat::Invalido => {}
                Cat::Comentario => self.proxima_linha(),
                Cat::Ativo => {
                    self.estado = Estado::Meio;
                    return Some(Token::ativo(ch));
                }
                k => {
                    self.estado = Estado::Meio;
                    return Some(Token::Car(ch, k));
                }
            }
        }
    }

    /// Depois do `\`: a palavra de controle (letras, e os espaços seguintes pulados) ou o símbolo de controle.
    fn sequencia(&mut self, cat: &dyn Fn(char) -> Cat) -> Token {
        let linha = &self.linhas[self.l];
        let Some(&p) = linha.get(self.c) else { return Token::cs("") };
        if cat(p) == Cat::Letra {
            let ini = self.c;
            while linha.get(self.c).is_some_and(|&c| cat(c) == Cat::Letra) {
                self.c += 1;
            }
            self.estado = Estado::PulandoEspacos;
            return Token::Cs(linha[ini..self.c].iter().collect::<String>().into());
        }
        self.c += 1;
        self.estado = if cat(p) == Cat::Espaco { Estado::PulandoEspacos } else { Estado::Meio };
        Token::Cs(p.to_string().into())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::token::como_texto;

    fn tokens(s: &str) -> Vec<Token> {
        let mut l = Leitor::novo(s);
        std::iter::from_fn(|| l.proximo(&Cat::inicial)).collect()
    }

    #[test]
    fn palavras_de_controle_espacos_e_linhas() {
        let t = tokens("\\foo  bar\\%x % comentário\n\n a  b\n");
        assert_eq!(t[0], Token::cs("foo"));
        assert_eq!(como_texto(&t), "\\foo bar\\%x \\par a b ");
    }
}
