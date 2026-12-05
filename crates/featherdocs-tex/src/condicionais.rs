//! Os condicionais: o teste escolhe o ramo; o ramo falso é pulado sem expandir, contando os `\if…` de dentro.

use crate::motor::{Motor, Prim, Sig};
use crate::token::{Cat, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teste {
    Car,
    Cat,
    X,
    Num,
    Dim,
    Impar,
    Verdade,
    Falso,
    Caso,
    Definido,
    Csname,
    /// `\ifvoid n`: as caixas ainda não são guardadas, então toda caixa está vazia.
    Vazia,
    /// `\ifhbox n`, `\ifvbox n`.
    TipoDaCaixa,
    /// `\ifeof n`: o arquivo do `\openin n` acabou (ou não foi aberto).
    FimDoArquivo,
    /// `\ifincsname`: dentro de um `\csname…\endcsname`.
    EmCsname,
    /// `\iffontchar\fonte n`: a fonte tem o caractere (toda fonte tem).
    CaractereDaFonte,
}

/// O que o pulo encontrou no fim.
#[derive(PartialEq)]
enum Parada {
    Else,
    Or,
    Fi,
}

impl Motor {
    pub(crate) fn se(&mut self, teste: Teste) {
        if teste == Teste::Caso {
            let n = self.inteiro();
            return self.caso(n);
        }
        // Verdadeiro: o ramo é lido até o `\else`/`\fi`; falso: pula até o `\else` (ou o `\fi`).
        if !self.avaliar(teste) {
            self.pular(false);
        }
    }

    /// O `\unless`: o mesmo teste, com os ramos trocados.
    pub(crate) fn se_nao(&mut self, teste: Teste) {
        if self.avaliar(teste) {
            self.pular(false);
        }
    }

    fn avaliar(&mut self, teste: Teste) -> bool {
        match teste {
            Teste::Verdade => true,
            Teste::Falso | Teste::Caso => false,
            Teste::Num | Teste::Dim => {
                let ler = |m: &mut Motor| if teste == Teste::Dim { m.medida() } else { m.inteiro() };
                let a = ler(self);
                let op = self.relacao();
                let b = ler(self);
                match op {
                    '<' => a < b,
                    '=' => a == b,
                    _ => a > b,
                }
            }
            Teste::Impar => self.inteiro() % 2 != 0,
            Teste::Car | Teste::Cat => {
                let a = self.token_x().map(|t| self.codigo(&t));
                let b = self.token_x().map(|t| self.codigo(&t));
                match (a, b) {
                    (Some(a), Some(b)) if teste == Teste::Car => a.0 == b.0,
                    (Some(a), Some(b)) => a.1 == b.1,
                    _ => false,
                }
            }
            Teste::X => {
                let (a, b) = (self.token(), self.token());
                match (a, b) {
                    (Some(a), Some(b)) => self.mesmo_significado(&a, &b),
                    _ => false,
                }
            }
            Teste::Definido => match self.token() {
                Some(t @ Token::Cs(_)) => self.significado(&t).is_some(),
                _ => true,
            },
            Teste::Csname => {
                let nome = self.nome_ate_endcsname();
                self.significado(&Token::Cs(nome.into())).is_some()
            }
            Teste::Vazia | Teste::TipoDaCaixa => {
                let _ = self.inteiro();
                teste == Teste::Vazia
            }
            Teste::FimDoArquivo => {
                let n = u32::try_from(self.inteiro()).unwrap_or(u32::MAX);
                !self.leituras.contains_key(&n)
            }
            Teste::EmCsname => self.em_csname > 0,
            Teste::CaractereDaFonte => {
                let _ = self.token_x();
                let _ = self.inteiro();
                true
            }
        }
    }

    /// O caractere e a categoria para o `\if`/`\ifcat` (uma sequência de controle conta como (256, 16)).
    fn codigo(&self, t: &Token) -> (u32, u8) {
        match (t, self.significado(t)) {
            (Token::Car(c, k), _) => (*c as u32, *k as u8),
            (_, Some(Sig::Car(c, k))) => (c as u32, k as u8),
            // Um ativo que chegou aqui sem se expandir (o `\noexpand~`) é ele mesmo, de categoria 13.
            (Token::Cs(n), _) if n.starts_with('\0') => (n[1..].chars().next().map_or(0, |c| c as u32), Cat::Ativo as u8),
            _ => (256, 16),
        }
    }

    fn mesmo_significado(&self, a: &Token, b: &Token) -> bool {
        match (a, b) {
            (Token::Car(..), Token::Car(..)) => a == b,
            _ => self.significado_do_token(a) == self.significado_do_token(b),
        }
    }

    /// O `<`, `=` ou `>` do `\ifnum` (depois dos espaços).
    fn relacao(&mut self) -> char {
        while let Some(t) = self.token_x() {
            match t {
                Token::Car(c @ ('<' | '=' | '>'), _) => return c,
                t if t.e(Cat::Espaco) => {}
                t => {
                    self.devolver(vec![t]);
                    break;
                }
            }
        }
        '='
    }

    /// Os tokens até o `\endcsname`, expandidos, como um nome.
    pub(crate) fn nome_ate_endcsname(&mut self) -> String {
        let mut nome = String::new();
        self.em_csname += 1;
        while let Some(t) = self.token_x() {
            if self.significado(&t) == Some(Sig::Prim(Prim::Endcsname)) {
                break;
            }
            match t {
                Token::Car(c, _) => nome.push(c),
                // Um comando que não se expande encerra o nome, como o "Missing \endcsname" do TeX (que o devolve).
                t => {
                    let texto = crate::token::como_texto(std::slice::from_ref(&t));
                    self.avisos.push(format!("faltou o \\endcsname antes de {}", texto.trim_end()));
                    self.devolver(vec![t]);
                    break;
                }
            }
        }
        self.em_csname -= 1;
        self.ultimo_csname = nome.as_str().into();
        nome
    }

    /// Pula tokens sem expandir até o `\else` (ou o `\or`, no `\ifcase`) ou o `\fi` deste nível.
    fn pular(&mut self, para_no_or: bool) -> Option<Parada> {
        let mut nivel = 0usize;
        while let Some(t) = self.token() {
            match self.significado(&t) {
                Some(Sig::Prim(Prim::Se(_))) => nivel += 1,
                Some(Sig::Prim(Prim::Fi)) if nivel == 0 => return Some(Parada::Fi),
                Some(Sig::Prim(Prim::Fi)) => nivel -= 1,
                Some(Sig::Prim(Prim::Else)) if nivel == 0 => return Some(Parada::Else),
                Some(Sig::Prim(Prim::Or)) if nivel == 0 && para_no_or => return Some(Parada::Or),
                _ => {}
            }
        }
        None
    }

    /// `\ifcase n`: o ramo `n` (contando os `\or`), ou o do `\else`.
    fn caso(&mut self, mut n: i64) {
        while n > 0 {
            match self.pular(true) {
                Some(Parada::Or) => n -= 1,
                Some(Parada::Else) => break,
                _ => return,
            }
        }
    }

    /// Um `\else`/`\or` no fim do ramo que estava sendo lido: o resto, até o `\fi`, é pulado.
    pub(crate) fn fim_do_ramo(&mut self) {
        while let Some(p) = self.pular(true) {
            if p == Parada::Fi {
                break;
            }
        }
    }
}
