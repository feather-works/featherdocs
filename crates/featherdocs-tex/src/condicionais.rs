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
    /// `\ifabsnum`, `\ifabsdim` (do pdfTeX): compara os valores absolutos.
    NumAbs,
    DimAbs,
    Impar,
    Verdade,
    Falso,
    Caso,
    Definido,
    Csname,
    /// `\ifvoid n`.
    Vazia,
    /// `\ifhbox n`, `\ifvbox n`.
    CaixaH,
    CaixaV,
    /// `\ifvmode`, `\ifhmode`, `\ifmmode`, `\ifinner`.
    Modo(&'static str),
    /// `\ifeof n`: o arquivo do `\openin n` acabou (ou não foi aberto).
    FimDoArquivo,
    /// `\ifincsname`: dentro de um `\csname…\endcsname`.
    EmCsname,
    /// `\iffontchar\fonte n`: a fonte tem o caractere (toda fonte tem).
    CaractereDaFonte,
}

/// Um condicional na pilha: o teste ainda sendo lido, o ramo que o `\else`/`\or` fecha, ou já o do `\else`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Estado {
    Teste,
    Ramo,
    Else,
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
        // Entra na pilha antes do teste, como no TeX: os condicionais de dentro do teste são outros.
        self.condicionais.push(Estado::Teste);
        let proprio = self.condicionais.len();
        if teste == Teste::Caso {
            let n = self.inteiro();
            self.condicionais[proprio - 1] = Estado::Ramo;
            return self.caso(n, proprio);
        }
        // Verdadeiro: o ramo é lido até o `\else`/`\fi`; falso: pula até o `\else` (ou o `\fi`).
        let v = self.avaliar(teste);
        self.condicionais[proprio - 1] = Estado::Ramo;
        if !v {
            self.pular_ate_o_ramo(proprio);
        }
    }

    /// O `\unless`: o mesmo teste, com os ramos trocados.
    pub(crate) fn se_nao(&mut self, teste: Teste) {
        self.condicionais.push(Estado::Teste);
        let proprio = self.condicionais.len();
        let v = self.avaliar(teste);
        self.condicionais[proprio - 1] = Estado::Ramo;
        if v {
            self.pular_ate_o_ramo(proprio);
        }
    }

    /// O teste deu falso: pula até o `\else` (dali em diante só vale o `\fi`) ou até o `\fi` (fecha).
    fn pular_ate_o_ramo(&mut self, proprio: usize) {
        match self.pular_o_seu(false, proprio) {
            Some(Parada::Else) => self.marcar_no_else(),
            _ => {
                self.condicionais.pop();
            }
        }
    }

    /// O `pular` de um condicional que ocupa a posição `proprio` da pilha. Um condicional aberto dentro do
    /// teste dele (`\if e\if E\noexpand\x e\else\noexpand\x\fi`) ainda espera o `\fi`: esse `\fi` o fecha e o
    /// pulo continua, como no TeX (o `\else` dele fica de fora).
    fn pular_o_seu(&mut self, para_no_or: bool, proprio: usize) -> Option<Parada> {
        loop {
            let p = self.pular(para_no_or);
            if self.condicionais.len() <= proprio || p.is_none() {
                return p;
            }
            if p == Some(Parada::Fi) {
                self.condicionais.pop();
            }
        }
    }

    fn marcar_no_else(&mut self) {
        if let Some(c) = self.condicionais.last_mut() {
            *c = Estado::Else;
        }
    }

    /// O `\fi`: fecha o condicional aberto; sem nenhum, é o "Extra \fi" do TeX (ignorado).
    pub(crate) fn fi(&mut self, t: &Token) {
        match self.condicionais.last() {
            None => self.avisos.push("\\fi sobrando".into()),
            Some(Estado::Teste) => self.depois_do_teste(t),
            Some(_) => {
                self.condicionais.pop();
            }
        }
    }

    /// Um `\fi`/`\else`/`\or` lido enquanto o teste ainda é lido (o `\ifnum0=`{\fi` procurando o espaço depois
    /// do número): volta, atrás de um `\relax` que encerra o teste (o `insert_relax` do TeX).
    fn depois_do_teste(&mut self, t: &Token) {
        self.devolver(vec![Token::Cs(crate::motor::RELAX_CONGELADO.into()), t.clone()]);
    }

    fn avaliar(&mut self, teste: Teste) -> bool {
        match teste {
            Teste::Verdade => true,
            Teste::Falso | Teste::Caso => false,
            Teste::Num | Teste::Dim | Teste::NumAbs | Teste::DimAbs => {
                let medida = matches!(teste, Teste::Dim | Teste::DimAbs);
                let abs = matches!(teste, Teste::NumAbs | Teste::DimAbs);
                let ler = |m: &mut Motor| {
                    let v = if medida { m.medida() } else { m.inteiro() };
                    if abs { v.abs() } else { v }
                };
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
                // Um expansível que veio do `\noexpand` vale um `\relax` especial (o `\notexpanded:` do TeX), que
                // não é igual a ele mesmo: é o teste de "protegido" do `\cs_generate_variant:Nn`.
                let a = self.token().map(|t| (self.cru && self.expansivel(&t), t));
                let b = self.token().map(|t| (self.cru && self.expansivel(&t), t));
                match (a, b) {
                    (Some((true, _)), Some((nb, _))) | (Some((nb, _)), Some((true, _))) => nb,
                    (Some((_, a)), Some((_, b))) => self.mesmo_significado(&a, &b),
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
            Teste::Vazia => self.teste_de_caixa(None),
            Teste::CaixaH => self.teste_de_caixa(Some(false)),
            Teste::CaixaV => self.teste_de_caixa(Some(true)),
            Teste::Modo(m) => {
                use crate::modos::Modo;
                let (modo, interno) = self.modo();
                match m {
                    "ifvmode" => modo == Modo::Vertical,
                    "ifhmode" => modo == Modo::Horizontal,
                    "ifmmode" => matches!(modo, Modo::Matematica | Modo::Destaque),
                    _ => interno,
                }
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
            (Token::Cs(n), _) if Token::ativo_de(n).is_some() => (Token::ativo_de(n).map_or(0, |c| c as u32), Cat::Ativo as u8),
            _ => (256, 16),
        }
    }

    fn expansivel(&self, t: &Token) -> bool {
        match self.significado(t) {
            Some(Sig::Macro(_)) => true,
            Some(Sig::Prim(p)) => p.expansiva(),
            _ => false,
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
                t if self.espaco(&t) => {}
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
    fn caso(&mut self, mut n: i64, proprio: usize) {
        while n > 0 {
            match self.pular_o_seu(true, proprio) {
                Some(Parada::Or) => n -= 1,
                Some(Parada::Else) => return self.marcar_no_else(),
                _ => {
                    self.condicionais.pop();
                    return;
                }
            }
        }
    }

    /// Um `\else`/`\or` no fim do ramo que estava sendo lido: o resto, até o `\fi`, é pulado. Sem condicional
    /// aberto (ou já no ramo do `\else`), é o "Extra \else" do TeX: fica de fora.
    pub(crate) fn fim_do_ramo(&mut self, nome: &str, t: &Token) {
        match self.condicionais.last() {
            Some(Estado::Ramo) => {}
            Some(Estado::Teste) => return self.depois_do_teste(t),
            _ => {
                self.avisos.push(format!("\\{nome} sobrando"));
                return;
            }
        }
        self.condicionais.pop();
        while let Some(p) = self.pular(true) {
            if p == Parada::Fi {
                break;
            }
        }
    }
}
