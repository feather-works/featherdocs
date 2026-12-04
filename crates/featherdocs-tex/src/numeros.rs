//! Os números: ler um inteiro (com sinal, dígitos, contadores e `` `c ``), os contadores e o `\catcode`.

use crate::motor::{Chave, Motor, Prim, Sig, Valor};
use crate::token::{Cat, Token};

impl Motor {
    /// O `=` opcional depois de um registrador (e os espaços antes dele).
    pub(crate) fn igual_opcional(&mut self) {
        while let Some(t) = self.token_x() {
            if t.e(Cat::Espaco) {
                continue;
            }
            if t != Token::Car('=', Cat::Outro) {
                self.devolver(vec![t]);
            }
            return;
        }
    }

    fn espaco_opcional(&mut self) {
        if let Some(t) = self.token_x() {
            if !t.e(Cat::Espaco) {
                self.devolver(vec![t]);
            }
        }
    }

    /// Um inteiro do TeX: sinais, e dígitos (um espaço depois é engolido), `` `c `` ou um contador.
    pub(crate) fn inteiro(&mut self) -> i64 {
        let mut sinal = 1;
        while let Some(t) = self.token_x() {
            match &t {
                t if t.e(Cat::Espaco) => {}
                Token::Car('+', Cat::Outro) => {}
                Token::Car('-', Cat::Outro) => sinal = -sinal,
                Token::Car('`', Cat::Outro) => {
                    let v = match self.token() {
                        Some(Token::Car(c, _)) => c as i64,
                        Some(Token::Cs(n)) => n.chars().last().map_or(0, |c| c as i64),
                        None => 0,
                    };
                    self.espaco_opcional();
                    return sinal * v;
                }
                Token::Car(d, _) if d.is_ascii_digit() => return sinal * self.digitos(i64::from(*d as u8 - b'0')),
                _ => {
                    return match self.significado(&t) {
                        Some(Sig::Contador(n)) => sinal * self.contador(n),
                        Some(Sig::Prim(Prim::Count)) => {
                            let n = self.inteiro();
                            sinal * self.contador(u16::try_from(n).unwrap_or(0))
                        }
                        _ => {
                            self.devolver(vec![t]);
                            0
                        }
                    }
                }
            }
        }
        0
    }

    fn digitos(&mut self, mut v: i64) -> i64 {
        while let Some(t) = self.token_x() {
            match t {
                Token::Car(d, _) if d.is_ascii_digit() => v = v.saturating_mul(10).saturating_add(i64::from(d as u8 - b'0')),
                t if t.e(Cat::Espaco) => break,
                t => {
                    self.devolver(vec![t]);
                    break;
                }
            }
        }
        v
    }

    fn contador(&self, n: u16) -> i64 {
        self.contadores.get(&n).copied().unwrap_or(0)
    }

    /// O texto do `\the`: o valor do contador seguinte (o resto, por enquanto, nada).
    pub(crate) fn tokens_do_the(&mut self) -> Vec<Token> {
        let Some(t) = self.token_x() else { return Vec::new() };
        let v = match self.significado(&t) {
            Some(Sig::Contador(n)) => self.contador(n),
            Some(Sig::Prim(Prim::Count)) => {
                let n = self.inteiro();
                self.contador(u16::try_from(n).unwrap_or(0))
            }
            Some(Sig::Prim(Prim::Catcode)) => {
                let c = self.inteiro();
                char::from_u32(u32::try_from(c).unwrap_or(0)).map_or(12, |c| self.categoria(c) as i64)
            }
            _ => return Vec::new(),
        };
        texto(&v.to_string())
    }

    /// `\number`, `\romannumeral`, `\the`: o valor como caracteres, na entrada.
    pub(crate) fn valor(&mut self, p: Prim) {
        let tokens = match p {
            Prim::Number => texto(&self.inteiro().to_string()),
            Prim::Romannumeral => texto(&romano(self.inteiro())),
            _ => self.tokens_do_the(),
        };
        self.devolver(tokens);
    }

    /// `\count n = v`, `\countdef\x = n`, `\advance\x by v` (e `\multiply`, `\divide`), `\catcode c = k`.
    pub(crate) fn atribuicao_numerica(&mut self, p: Prim) {
        match p {
            Prim::Count => {
                let n = u16::try_from(self.inteiro()).unwrap_or(0);
                self.igual_opcional();
                let v = self.inteiro();
                self.atribuir(Chave::Cont(n), Valor::Cont(v));
            }
            Prim::Countdef => {
                let global = std::mem::take(&mut self.global);
                let Some(Token::Cs(nome)) = self.token() else { return };
                self.igual_opcional();
                let n = u16::try_from(self.inteiro()).unwrap_or(0);
                self.global = global;
                self.definir(nome, Sig::Contador(n));
            }
            Prim::Catcode => {
                let global = std::mem::take(&mut self.global);
                let c = char::from_u32(u32::try_from(self.inteiro()).unwrap_or(0)).unwrap_or('\0');
                self.igual_opcional();
                let k = self.inteiro();
                self.global = global;
                self.atribuir(Chave::Cat(c), Valor::Cat(Some(Cat::de(k))));
            }
            _ => self.conta(p),
        }
    }

    fn conta(&mut self, p: Prim) {
        let global = std::mem::take(&mut self.global);
        let n = match self.token_x().and_then(|t| self.significado(&t)) {
            Some(Sig::Contador(n)) => n,
            Some(Sig::Prim(Prim::Count)) => u16::try_from(self.inteiro()).unwrap_or(0),
            _ => return,
        };
        self.palavra_chave("by");
        let v = self.inteiro();
        let atual = self.contador(n);
        let novo = match p {
            Prim::Advance => atual.saturating_add(v),
            Prim::Multiply => atual.saturating_mul(v),
            _ if v != 0 => atual / v,
            _ => atual,
        };
        self.global = global;
        self.atribuir(Chave::Cont(n), Valor::Cont(novo));
    }

    /// Lê a palavra-chave (`by`, `to`…) se ela vier; senão devolve o que leu.
    fn palavra_chave(&mut self, palavra: &str) -> bool {
        let mut lidos = Vec::new();
        for esperado in palavra.chars() {
            loop {
                let Some(t) = self.token_x() else {
                    self.devolver(lidos);
                    return false;
                };
                if lidos.is_empty() && t.e(Cat::Espaco) {
                    continue;
                }
                let bate = matches!(&t, Token::Car(c, _) if c.eq_ignore_ascii_case(&esperado));
                lidos.push(t);
                if !bate {
                    self.devolver(lidos);
                    return false;
                }
                break;
            }
        }
        true
    }
}

fn texto(s: &str) -> Vec<Token> {
    s.chars().map(|c| Token::Car(c, Cat::Outro)).collect()
}

/// O `\romannumeral`: em minúsculas; zero ou negativo, nada.
fn romano(mut n: i64) -> String {
    let mut s = String::new();
    for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}
