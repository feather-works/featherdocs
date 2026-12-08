//! As macros: o `\def` (com o texto de parâmetros do TeX, inclusive os delimitados) e a chamada.

use std::rc::Rc;

use crate::motor::{Motor, Prim, Sig};
use crate::token::{Cat, Token};

/// Um pedaço do texto de parâmetros ou do corpo: um token, ou o parâmetro `#n`.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    T(Token),
    P(u8),
}

#[derive(Debug, PartialEq, Default)]
pub struct Macro {
    pub parametros: Vec<Item>,
    pub corpo: Vec<Item>,
    /// `\protected\def`: não se abre no `\edef`.
    pub protegida: bool,
    /// `\long\def`: o argumento pode ter `\par` (o motor não recusa; só o `\meaning` mostra).
    pub longa: bool,
}

impl Motor {
    /// `\def\nome<parâmetros>{corpo}`; com `expandir`, o `\edef` (o corpo expandido agora).
    pub(crate) fn definir_macro(&mut self, expandir: bool) {
        let global = std::mem::take(&mut self.global);
        let protegida = std::mem::take(&mut self.protegida);
        let longa = std::mem::take(&mut self.longa);
        let Some(Token::Cs(nome)) = self.token() else { return };
        let mut parametros = Vec::new();
        loop {
            let Some(t) = self.token() else { return };
            if t.e(Cat::Abre) {
                break;
            }
            if t.e(Cat::Parametro) {
                match self.token() {
                    Some(Token::Car(d, _)) if d.is_ascii_digit() => parametros.push(Item::P(d as u8 - b'0')),
                    // `#{`: o último parâmetro vai até a chave (que fica).
                    Some(t) if t.e(Cat::Abre) => {
                        parametros.push(Item::T(t));
                        break;
                    }
                    Some(t) => parametros.push(Item::T(t)),
                    None => return,
                }
            } else {
                parametros.push(Item::T(t));
            }
        }
        let mut corpo = self.corpo(expandir);
        // `#{`: o último argumento vai até a chave, que é lida e volta no fim do corpo (o `\meaning` mostra as duas).
        if let Some(Item::T(t)) = parametros.last().filter(|p| matches!(p, Item::T(t) if t.e(Cat::Abre))) {
            corpo.push(Item::T(t.clone()));
        }
        self.global = global;
        self.definir(nome, Sig::Macro(Rc::new(Macro { parametros, corpo, protegida, longa })));
    }

    /// O corpo até a chave que fecha: `#n` é o parâmetro, `##` é um `#`.
    fn corpo(&mut self, expandir: bool) -> Vec<Item> {
        let mut corpo = Vec::new();
        let mut nivel = 0usize;
        loop {
            let t = if expandir { self.token_x_no_edef() } else { self.token() };
            let Some(t) = t else { break };
            if t.e(Cat::Fecha) {
                if nivel == 0 {
                    break;
                }
                nivel -= 1;
            } else if t.e(Cat::Abre) {
                nivel += 1;
            } else if t.e(Cat::Parametro) && !self.cru {
                match self.token() {
                    Some(Token::Car(d, _)) if d.is_ascii_digit() => {
                        corpo.push(Item::P(d as u8 - b'0'));
                        continue;
                    }
                    Some(t2) if t2.e(Cat::Parametro) => {
                        corpo.push(Item::T(t2));
                        continue;
                    }
                    Some(t2) => self.devolver(vec![t2]),
                    None => {}
                }
            }
            corpo.push(Item::T(t));
        }
        corpo
    }

    /// No `\edef`, o `\the` dá os tokens que não são expandidos de novo, e o `\noexpand` segura o seguinte.
    pub(crate) fn token_x_no_edef(&mut self) -> Option<Token> {
        loop {
            let t = self.token()?;
            if self.cru {
                return Some(t);
            }
            let crus = match self.significado(&t) {
                Some(Sig::Prim(Prim::The)) => self.tokens_do_the(),
                Some(Sig::Prim(Prim::Unexpanded)) => self.texto_geral(),
                Some(Sig::Macro(m)) if m.protegida => return Some(t),
                _ => {
                    if !self.expandir(&t) {
                        return Some(t);
                    }
                    continue;
                }
            };
            // Cada um é lido sem expandir; na ordem (a pilha devolve o último primeiro).
            for v in crus.into_iter().rev() {
                self.devolver_cru(v);
            }
        }
    }

    /// Chama a macro `m`: lê os argumentos como o texto de parâmetros pede e põe o corpo na entrada.
    pub(crate) fn chamar(&mut self, m: &Macro) {
        let mut args: Vec<Vec<Token>> = vec![Vec::new(); 9];
        let mut i = 0;
        while i < m.parametros.len() {
            match &m.parametros[i] {
                // Os tokens antes do primeiro parâmetro (e entre eles, quando não delimitam) têm de vir iguais.
                Item::T(esperado) => {
                    if self.token().as_ref() != Some(esperado) {
                        return;
                    }
                    i += 1;
                }
                Item::P(n) => {
                    let delimitador: Vec<Token> = m.parametros[i + 1..].iter().map_while(|p| if let Item::T(t) = p { Some(t.clone()) } else { None }).collect();
                    let arg = if delimitador.is_empty() { self.argumento_simples() } else { self.argumento_delimitado(&delimitador) };
                    if let Some(slot) = args.get_mut(usize::from(*n).saturating_sub(1)) {
                        *slot = arg;
                    }
                    i += 1 + delimitador.len();
                }
            }
        }
        let mut saida = Vec::with_capacity(m.corpo.len());
        for item in &m.corpo {
            match item {
                Item::T(t) => saida.push(t.clone()),
                Item::P(n) => saida.extend(args.get(usize::from(*n).saturating_sub(1)).into_iter().flatten().cloned()),
            }
        }
        self.devolver(saida);
    }

    /// O argumento sem delimitador: pula os espaços; um token, ou o grupo `{…}` sem as chaves de fora.
    fn argumento_simples(&mut self) -> Vec<Token> {
        loop {
            let Some(t) = self.token() else { return Vec::new() };
            if t.e(Cat::Espaco) {
                continue;
            }
            if t.e(Cat::Abre) {
                return self.grupo_ate_fechar();
            }
            return vec![t];
        }
    }

    /// Os tokens até a chave que fecha o grupo já aberto (sem ela).
    pub(crate) fn grupo_ate_fechar(&mut self) -> Vec<Token> {
        let mut v = Vec::new();
        let mut nivel = 0usize;
        while let Some(t) = self.token() {
            if t.e(Cat::Fecha) {
                if nivel == 0 {
                    break;
                }
                nivel -= 1;
            } else if t.e(Cat::Abre) {
                nivel += 1;
            }
            v.push(t);
        }
        v
    }

    /// O argumento que vai até o `delimitador` (fora de chaves). Se ele é um grupo só, sem as chaves.
    fn argumento_delimitado(&mut self, delimitador: &[Token]) -> Vec<Token> {
        let mut v: Vec<Token> = Vec::new();
        let mut casados = 0;
        while let Some(t) = self.token() {
            if t == delimitador[casados] {
                casados += 1;
                if casados == delimitador.len() {
                    break;
                }
                continue;
            }
            // O delimitador não se confirmou: o primeiro token dele é do argumento, e o resto volta para ser
            // lido de novo (`aab` em `aaab` casa a partir do segundo `a`, como no TeX).
            if casados > 0 {
                v.push(delimitador[0].clone());
                let mut de_novo: Vec<Token> = delimitador[1..casados].to_vec();
                de_novo.push(t);
                self.devolver(de_novo);
                casados = 0;
                continue;
            }
            if t.e(Cat::Abre) {
                v.push(t);
                v.extend(self.grupo_ate_fechar());
                v.push(Token::Car('}', Cat::Fecha));
            } else {
                v.push(t);
            }
        }
        // `{abc}` inteiro: as chaves de fora saem.
        if v.len() >= 2 && v[0].e(Cat::Abre) && v[v.len() - 1].e(Cat::Fecha) && fecha_no_fim(&v) {
            v.pop();
            v.remove(0);
        }
        v
    }
}

/// A primeira chave fecha só no último token.
fn fecha_no_fim(v: &[Token]) -> bool {
    let mut nivel = 0i32;
    for (i, t) in v.iter().enumerate() {
        if t.e(Cat::Abre) {
            nivel += 1;
        } else if t.e(Cat::Fecha) {
            nivel -= 1;
            if nivel == 0 {
                return i == v.len() - 1;
            }
        }
    }
    false
}
