//! As caixas: `\setbox n=\hbox{…}` guarda o que o conteúdo deu na saída (já executado), `\box`/`\copy` o
//! devolvem à saída, `\unhbox`/`\unvbox` sem o invólucro. O motor não compõe: as medidas (`\wd`, `\ht`,
//! `\dp`) de uma caixa nova são zero, e mudam só pela atribuição.

use std::rc::Rc;

use crate::motor::{Chave, Motor, Prim, Sig, Tipo, Valor};
use crate::token::{Cat, Token};

/// Onde ficam o `\wd`, o `\ht` e o `\dp` da caixa `n`: registradores de medida em `base + n`.
pub const WD: u32 = 1 << 21;
pub const HT: u32 = 2 << 21;
pub const DP: u32 = 3 << 21;

#[derive(Debug, PartialEq)]
pub struct Caixa {
    pub vertical: bool,
    /// O que o conteúdo deu na saída, com as chaves dos grupos de dentro.
    pub conteudo: Vec<Token>,
}

/// Para onde vai a caixa lida.
#[derive(Clone, Copy)]
pub(crate) enum Destino {
    /// `\setbox n` (com o `\global` de quando ele foi lido).
    Registro(u32, bool),
    /// A lista atual: a caixa vai para a saída.
    Saida,
}

/// Uma `\setbox n=\hbox{` à espera da chave que fecha.
pub(crate) struct CaixaAberta {
    destino: Destino,
    vertical: bool,
    /// Onde o conteúdo começa na saída.
    pub(crate) inicio: usize,
    /// O nível de grupo de dentro da caixa.
    nivel: usize,
}

impl Motor {
    /// `\setbox n = <caixa>`.
    pub(crate) fn setbox(&mut self) {
        let global = std::mem::take(&mut self.global);
        let n = u32::try_from(self.inteiro()).unwrap_or(0);
        self.igual_opcional();
        self.ler_caixa(Destino::Registro(n, global));
    }

    /// A `<caixa>` do TeX (depois de espaços e `\relax`): `\hbox`/`\vbox`/`\vtop` com o conteúdo, `\box n`,
    /// `\copy n`, `\lastbox` (vazia: o motor não guarda a lista) ou `\vsplit n to medida` (a caixa inteira).
    pub(crate) fn ler_caixa(&mut self, destino: Destino) {
        let t = loop {
            match self.token_x() {
                Some(t) if self.espaco(&t) || self.significado(&t) == Some(Sig::Prim(Prim::Relax)) => {}
                Some(t) => break t,
                None => return,
            }
        };
        match self.significado(&t) {
            Some(Sig::Prim(Prim::FazerCaixa(tipo))) => self.abrir_caixa(destino, tipo),
            Some(Sig::Prim(Prim::UsarCaixa(k @ (0 | 1)))) => {
                let c = self.tirar_caixa(k == 0);
                self.entregar(destino, c);
            }
            Some(Sig::Prim(Prim::Vsplit)) => {
                let c = self.tirar_caixa(true);
                self.palavra_chave("to");
                let _ = self.medida();
                self.entregar(destino, c);
            }
            Some(Sig::Prim(Prim::Lastbox)) => self.entregar(destino, None),
            // "A <box> was supposed to be here": o token volta.
            _ => {
                self.avisos.push("faltou a caixa".into());
                self.devolver(vec![t]);
            }
        }
    }

    /// `\hbox to 5pt {`: o conteúdo é lido num grupo; na saída de `Destino::Saida`, a caixa fica como está.
    fn abrir_caixa(&mut self, destino: Destino, tipo: u8) {
        if self.palavra_chave("to") || self.palavra_chave("spread") {
            let _ = self.medida();
        }
        // A chave (ou um `\bgroup`) depois de espaços e `\relax`.
        loop {
            match self.token_x() {
                Some(t) if self.espaco(&t) || self.significado(&t) == Some(Sig::Prim(Prim::Relax)) => {}
                Some(t) if t.e(Cat::Abre) || matches!(self.significado(&t), Some(Sig::Car(_, Cat::Abre))) => break,
                Some(t) => {
                    self.avisos.push("faltou a { da caixa".into());
                    self.devolver(vec![t]);
                    break;
                }
                None => return,
            }
        }
        use crate::modos::{Modo, HBOX, HBOX_AJUSTADA, VBOX, VTOP};
        let nome = ["hbox", "vbox", "vtop"][usize::from(tipo.min(2))];
        // A `\hbox` no vertical é a "ajustada" (o `\vadjust` de dentro sai dela).
        let grupo = match tipo {
            0 if self.modo().0 == Modo::Vertical => HBOX_AJUSTADA,
            0 => HBOX,
            1 => VBOX,
            _ => VTOP,
        };
        let modo = if tipo == 0 { Modo::Horizontal } else { Modo::Vertical };
        self.abrir_grupo(grupo, Some((modo, true)));
        if let Destino::Saida = destino {
            self.saida.push(Token::Cs(nome.into()));
            self.saida.push(Token::Car('{', Cat::Abre));
        } else {
            self.caixas_abertas.push(CaixaAberta { destino, vertical: tipo != 0, inicio: self.saida.len(), nivel: self.salvos.len() });
        }
        self.inserir_every(if tipo == 0 { "everyhbox" } else { "everyvbox" });
        // O `\afterassignment` do `\setbox` vem logo depois da chave (antes do `\everyhbox`), como no TeX.
        if let Destino::Registro(..) = destino {
            if let Some(t) = self.depois_da_atribuicao.take() {
                self.devolver(vec![t]);
            }
        }
    }

    /// A chave que fecha o grupo de uma `\setbox` aberta: a caixa fica pronta. `false` se não era.
    pub(crate) fn fechar_caixa(&mut self) -> bool {
        let Some(a) = self.caixas_abertas.last().filter(|a| a.nivel == self.salvos.len()) else { return false };
        let (destino, vertical, inicio) = (a.destino, a.vertical, a.inicio);
        self.caixas_abertas.pop();
        let conteudo = self.saida.split_off(inicio.min(self.saida.len()));
        self.fechar_grupo();
        self.entregar(destino, Some(Rc::new(Caixa { vertical, conteudo })));
        true
    }

    /// A caixa `n` (lida da entrada); `esvaziar`: o registrador fica vazio (o `\box`), direto, como no TeX.
    fn tirar_caixa(&mut self, esvaziar: bool) -> Option<Rc<Caixa>> {
        let n = u32::try_from(self.inteiro()).unwrap_or(0);
        if esvaziar { self.caixas.remove(&n) } else { self.caixas.get(&n).cloned() }
    }

    fn entregar(&mut self, destino: Destino, caixa: Option<Rc<Caixa>>) {
        match destino {
            Destino::Registro(n, global) => {
                for base in [WD, HT, DP] {
                    self.global = global;
                    self.atribuir(Chave::Reg(Tipo::Medida, base + n), Valor::Num(0));
                }
                self.global = global;
                self.atribuir(Chave::Caixa(n), Valor::Caixa(caixa));
            }
            Destino::Saida => {
                if let Some(c) = caixa {
                    self.saida.push(Token::Cs(if c.vertical { "vbox" } else { "hbox" }.into()));
                    self.saida.push(Token::Car('{', Cat::Abre));
                    self.saida.extend(c.conteudo.iter().cloned());
                    self.saida.push(Token::Car('}', Cat::Fecha));
                }
            }
        }
    }

    /// `\box`, `\copy` (`k` 0 e 1) na lista atual; `\unhbox`, `\unvbox`, `\unhcopy`, `\unvcopy` (2 a 5): o conteúdo, sem o invólucro.
    pub(crate) fn usar_caixa(&mut self, k: u8) {
        if k < 2 {
            let c = self.tirar_caixa(k == 0);
            return self.entregar(Destino::Saida, c);
        }
        if let Some(c) = self.tirar_caixa(k < 4) {
            self.saida.extend(c.conteudo.iter().cloned());
        }
    }

    /// O `\ifvoid` (`None`), o `\ifhbox` (`Some(false)`) e o `\ifvbox` (`Some(true)`) da caixa `n`.
    pub(crate) fn teste_de_caixa(&mut self, vertical: Option<bool>) -> bool {
        let n = u32::try_from(self.inteiro()).unwrap_or(0);
        match (self.caixas.get(&n), vertical) {
            (c, None) => c.is_none(),
            (Some(c), Some(v)) => c.vertical == v,
            (None, Some(_)) => false,
        }
    }

    /// `\hrule`/`\vrule` com `width`, `height` e `depth` (lidos e descartados; a regra vai para a saída).
    pub(crate) fn regra(&mut self, t: Token) {
        while ["width", "height", "depth"].iter().any(|p| self.palavra_chave(p)) {
            let _ = self.medida();
        }
        self.saida_de(t);
    }
}
