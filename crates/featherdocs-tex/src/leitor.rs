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
    /// O `\endlinechar` posto no fim de cada linha quando ela começa a ser lida (nenhum: `None`).
    pub fim: Option<char>,
    /// A linha atual já recebeu o `fim`.
    pronta: bool,
}

impl Leitor {
    pub fn novo(texto: &str) -> Leitor {
        // Cada linha sem os espaços do fim; o `\endlinechar` entra quando ela começa a ser lida.
        let linhas = texto.lines().map(|l| l.trim_end_matches(' ').chars().collect()).collect();
        Leitor { linhas, l: 0, c: 0, estado: Estado::NovaLinha, fim: Some('\r'), pronta: false }
    }

    /// A linha que está sendo lida, contando de 1 (o `\inputlineno`).
    pub fn linha(&self) -> usize {
        self.l + 1
    }

    /// `\endinput`: o arquivo acaba no fim da linha atual.
    pub fn encerrar(&mut self) {
        self.linhas.truncate(self.l + 1);
    }

    fn proxima_linha(&mut self) {
        self.l += 1;
        self.c = 0;
        self.pronta = false;
        self.estado = Estado::NovaLinha;
    }

    /// `^^` (dois caracteres de expoente iguais): `^^41` (dois dígitos hexadecimais minúsculos) é o `A`,
    /// `^^M` é o caractere 13 (o código ±64). Troca na linha, como o TeX, e repete (`^^5e^5e…`).
    fn circunflexos(&mut self, i: usize, cat: &dyn Fn(char) -> Cat) {
        let linha = &mut self.linhas[self.l];
        while let (Some(&a), Some(&b), Some(&c)) = (linha.get(i), linha.get(i + 1), linha.get(i + 2)) {
            if a != b || cat(a) != Cat::Sobrescrito {
                return;
            }
            let hex = |x: char| x.is_ascii_digit() || ('a'..='f').contains(&x);
            let (novo, n) = match linha.get(i + 3) {
                Some(&d) if hex(c) && hex(d) => (u32::from_str_radix(&format!("{c}{d}"), 16).unwrap_or(0), 4),
                _ if (c as u32) < 64 => (c as u32 + 64, 3),
                _ if (c as u32) < 128 => (c as u32 - 64, 3),
                _ => return,
            };
            linha.splice(i..i + n, char::from_u32(novo));
        }
    }

    /// O próximo token, com as categorias de `cat`; `None` no fim do texto.
    pub fn proximo(&mut self, cat: &dyn Fn(char) -> Cat) -> Option<Token> {
        loop {
            if self.l < self.linhas.len() {
                if !self.pronta {
                    self.pronta = true;
                    if let Some(f) = self.fim {
                        self.linhas[self.l].push(f);
                    }
                }
                self.circunflexos(self.c, cat);
            }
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
        self.circunflexos(self.c, cat);
        let Some(&p) = self.linhas[self.l].get(self.c) else { return Token::cs("") };
        if cat(p) == Cat::Letra {
            let ini = self.c;
            loop {
                self.circunflexos(self.c, cat);
                if !self.linhas[self.l].get(self.c).is_some_and(|&c| cat(c) == Cat::Letra) {
                    break;
                }
                self.c += 1;
            }
            self.estado = Estado::PulandoEspacos;
            return Token::Cs(self.linhas[self.l][ini..self.c].iter().collect::<String>().into());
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

    #[test]
    fn circunflexos_viram_o_caractere() {
        assert_eq!(como_texto(&tokens(r"^^41^^5e^5e42 \^^41BC x^^Jy")), "A^42 \\ABC x\ny ");
        // Como no TeX: `^^` no fim da linha pega o caractere 13 do fim de linha e vira `M`; `^^z` é o `:`.
        assert_eq!(como_texto(&tokens("a^^\n^^z")), "aM: ");
    }
}
