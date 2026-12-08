//! O `\halign`/`\valign` como o TeX faz (§768 em diante): o gabarito é lido sem expandir e partido no `#` de
//! cada coluna; cada célula é a parte de antes (`u`), o texto e a parte de depois (`v`). O fim da célula é o
//! `&`/`\cr` que chega com o `align_state` em zero (as chaves contadas como o TeX conta, o que deixa o
//! `{\ifnum0=`}\fi` do `\\` do LaTeX funcionar). Na saída: `\halign {` as células separadas por `&`, as
//! linhas por `\cr`, o `\noalign {…}` entre elas, e a `}`.

use crate::modos::{Modo, ALINHAMENTO, SEM_ALINHAMENTO};
use crate::motor::{Motor, Prim, Sig, Tipo};
use crate::token::{Cat, Token};

/// O `align_state` fora de qualquer alinhamento e depois de cada `v` (o `&` só conta quando ele volta a zero).
pub const FORA: i64 = 1_000_000;
/// O `align_state` enquanto o gabarito é lido.
const NO_GABARITO: i64 = -1_000_000;

/// O que encerrou a célula.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fim {
    Tab,
    Span,
    Cr,
}

/// Uma coluna do gabarito: a parte de antes e a de depois do `#`.
type Coluna = (Vec<Token>, Vec<Token>);

pub(crate) struct Alinhamento {
    /// As colunas do gabarito: a parte de antes e a de depois do `#`.
    colunas: Vec<Coluna>,
    /// O `&&`: as colunas daqui em diante se repetem.
    laco: Option<usize>,
    coluna: usize,
    vertical: bool,
    /// O `align_state` de fora, que volta no fim.
    estado_de_fora: i64,
    /// O que encerrou a célula atual.
    pub(crate) fim: Fim,
    /// Os modos antes da célula (a célula abre o seu).
    modos: usize,
}

impl Motor {
    /// O token encerra uma célula (`&`, `\cr`, `\crcr`, `\span`, ou um comando `\let` a eles)?
    pub(crate) fn tab_ou_cr(&self, t: &Token) -> Option<Fim> {
        let s = match t {
            Token::Car(_, Cat::Alinha) => return Some(Fim::Tab),
            Token::Car(..) => return None,
            t => self.significado(t),
        };
        match s? {
            Sig::Car(_, Cat::Alinha) => Some(Fim::Tab),
            Sig::Prim(Prim::Cr(_)) => Some(Fim::Cr),
            Sig::Prim(Prim::Span) => Some(Fim::Span),
            _ => None,
        }
    }

    /// O `&` com o `align_state` em zero: no lugar dele, a parte `v` da coluna e o fim da célula.
    pub(crate) fn inserir_v(&mut self, fim: Fim) {
        let Some(a) = self.alinhamentos.last_mut() else { return };
        a.fim = fim;
        let mut v = if self.celula_omitida { Vec::new() } else { a.colunas.get(a.coluna).map(|c| c.1.clone()).unwrap_or_default() };
        v.push(Token::Cs(crate::motor::FIM_DA_CELULA.into()));
        self.estado_alinhamento = FORA;
        self.inserir(v);
    }

    /// `\halign [to|spread medida] {gabarito\cr linhas}`.
    pub(crate) fn alinhar(&mut self, vertical: bool) {
        if self.palavra_chave("to") || self.palavra_chave("spread") {
            let _ = self.medida();
        }
        // A `{` de caractere já entrou na conta; o `align_state` de fora é o de antes dela.
        let chave = loop {
            match self.token_x() {
                Some(t) if self.espaco(&t) || self.significado(&t) == Some(Sig::Prim(Prim::Relax)) => {}
                Some(t) if t.e(Cat::Abre) || matches!(self.significado(&t), Some(Sig::Car(_, Cat::Abre))) => break t,
                t => {
                    self.avisos.push("faltou a { do alinhamento".into());
                    self.devolver(t.into_iter().collect());
                    return;
                }
            }
        };
        self.saida_de(Token::Cs(if vertical { "valign" } else { "halign" }.into()));
        self.saida.push(Token::Car('{', Cat::Abre));
        self.abrir_grupo(ALINHAMENTO, None);
        let estado_de_fora = self.estado_alinhamento - i64::from(chave.e(Cat::Abre));
        self.estado_alinhamento = NO_GABARITO;
        let (colunas, laco) = self.gabarito();
        self.alinhamentos.push(Alinhamento { colunas, laco, coluna: 0, vertical, estado_de_fora, fim: Fim::Cr, modos: self.modos.len() });
        // O grupo de cada célula (o TeX o fecha e abre de novo a cada uma).
        self.abrir_grupo(ALINHAMENTO, None);
        self.inserir_every("everycr");
        self.espiar_linha();
    }

    /// O gabarito até o `\cr`: as colunas (`u#v`) e onde começa o laço do `&&`. O `\tabskip` é atribuído ali
    /// mesmo, e o token depois do `\span` se expande uma vez.
    fn gabarito(&mut self) -> (Vec<Coluna>, Option<usize>) {
        let mut colunas = Vec::new();
        let mut laco = None;
        let tabskip = crate::parametros::espaco("tabskip");
        loop {
            let mut u = Vec::new();
            let mut v = Vec::new();
            let mut no_v = false;
            let fim = loop {
                let Some(t) = self.token_do_gabarito(tabskip) else { break Fim::Cr };
                let fim = if self.estado_alinhamento == NO_GABARITO { self.tab_ou_cr(&t) } else { None };
                if let Some(f) = fim {
                    // `&&` no começo: o laço.
                    if !no_v && u.is_empty() && f == Fim::Tab && laco.is_none() {
                        laco = Some(colunas.len());
                        continue;
                    }
                    break f;
                }
                // O `#` pelo significado: o LaTeX põe no gabarito o `\@sharp`, um `\let` a ele.
                if !no_v && (t.e(Cat::Parametro) || matches!(self.significado(&t), Some(Sig::Car(_, Cat::Parametro)))) {
                    no_v = true;
                } else if no_v {
                    v.push(t);
                } else if !(u.is_empty() && t.e(Cat::Espaco)) {
                    u.push(t);
                }
            };
            if !no_v {
                self.avisos.push("faltou o # no gabarito".into());
            }
            colunas.push((u, v));
            if fim != Fim::Tab {
                return (colunas, laco);
            }
        }
    }

    /// O `get_preamble_token` do TeX.
    fn token_do_gabarito(&mut self, tabskip: u32) -> Option<Token> {
        loop {
            let t = self.token()?;
            match self.significado(&t) {
                Some(Sig::Prim(Prim::Span)) => {
                    if let Some(u) = self.token() {
                        if !self.expandir(&u) {
                            self.devolver(vec![u]);
                        }
                    }
                }
                Some(Sig::Registro(Tipo::Espaco, n)) if n == tabskip => self.atribuir_registro(Tipo::Espaco, n),
                _ => return Some(t),
            }
        }
    }

    /// O `align_peek` do TeX: o que vem depois de um `\cr` (o `\noalign`, a `}` do fim, ou a próxima linha).
    pub(crate) fn espiar_linha(&mut self) {
        self.estado_alinhamento = FORA;
        let Some(t) = self.token_x_ou_protegido() else { return };
        match self.significado(&t) {
            Some(Sig::Prim(Prim::Noalign)) => {
                match self.token_x_sem_espaco() {
                    Some(u) if u.e(Cat::Abre) || matches!(self.significado(&u), Some(Sig::Car(_, Cat::Abre))) => {}
                    u => {
                        self.avisos.push("faltou a { do \\noalign".into());
                        self.devolver(u.into_iter().collect());
                    }
                }
                self.saida.push(Token::Cs("noalign".into()));
                self.saida.push(Token::Car('{', Cat::Abre));
                self.abrir_grupo(SEM_ALINHAMENTO, None);
            }
            Some(Sig::Prim(Prim::Cr(true))) => self.espiar_linha(),
            _ if t.e(Cat::Fecha) || matches!(self.significado(&t), Some(Sig::Car(_, Cat::Fecha))) => self.fim_do_alinhamento(),
            _ => {
                if let Some(a) = self.alinhamentos.last_mut() {
                    a.coluna = 0;
                }
                self.abrir_celula(t);
            }
        }
    }

    /// O `init_col` do TeX: o `\omit` tira a parte `u`; senão ela vem antes do token.
    fn abrir_celula(&mut self, t: Token) {
        let Some(a) = self.alinhamentos.last() else { return };
        let modo = if a.vertical { Modo::Vertical } else { Modo::Horizontal };
        let u = a.colunas.get(a.coluna).map(|c| c.0.clone()).unwrap_or_default();
        self.modos.push((modo, true));
        if self.significado(&t) == Some(Sig::Prim(Prim::Omit)) {
            self.celula_omitida = true;
            self.estado_alinhamento = 0;
        } else {
            self.celula_omitida = false;
            self.devolver(vec![t]);
            self.inserir_gabarito(u);
        }
    }

    /// O fim de uma célula (o `\endtemplate` depois da parte `v`): o `fin_col` do TeX.
    pub(crate) fn fim_da_celula(&mut self) {
        let Some(a) = self.alinhamentos.last() else { return };
        let (fim, modos) = (a.fim, a.modos);
        // O grupo da célula fecha e outro abre; os grupos que ficaram abertos dentro dela fecham antes.
        while self.salvos.last().is_some_and(|g| g.tipo != ALINHAMENTO) {
            self.avisos.push("grupo aberto no fim da célula".into());
            self.fechar_grupo();
        }
        self.fechar_grupo();
        self.modos.truncate(modos);
        self.abrir_grupo(ALINHAMENTO, None);
        if fim == Fim::Cr {
            self.saida.push(Token::Cs("cr".into()));
            self.inserir_every("everycr");
            return self.espiar_linha();
        }
        self.saida.push(if fim == Fim::Span { Token::Cs("span".into()) } else { Token::Car('&', Cat::Alinha) });
        let Some(a) = self.alinhamentos.last_mut() else { return };
        a.coluna += 1;
        // Depois da última coluna: o laço do `&&` a repete; sem ele, o `&` a mais vira `\cr`, como no TeX.
        if a.coluna >= a.colunas.len() {
            match a.laco {
                Some(k) => {
                    let repetidas: Vec<_> = a.colunas[k..].to_vec();
                    a.colunas.extend(repetidas);
                }
                None => {
                    self.avisos.push("& a mais na linha (vira \\cr)".into());
                    a.fim = Fim::Cr;
                    self.saida.pop();
                    self.saida.push(Token::Cs("cr".into()));
                    self.inserir_every("everycr");
                    return self.espiar_linha();
                }
            }
        }
        self.estado_alinhamento = FORA;
        let mut t = self.token_x_ou_protegido();
        while t.as_ref().is_some_and(|t| self.espaco(t)) {
            t = self.token_x_ou_protegido();
        }
        if let Some(t) = t {
            self.abrir_celula(t);
        }
    }

    /// A `}` que fecha o alinhamento: os dois grupos (o das células e o dele) e o `align_state` de fora.
    fn fim_do_alinhamento(&mut self) {
        let Some(a) = self.alinhamentos.pop() else { return };
        for _ in 0..2 {
            self.fechar_grupo();
        }
        self.estado_alinhamento = a.estado_de_fora;
        self.saida.push(Token::Car('}', Cat::Fecha));
    }

    /// A `}` do `\noalign`: o grupo fecha e a próxima linha é espiada.
    pub(crate) fn fim_do_noalign(&mut self) {
        // O parágrafo aberto dentro dele acaba (o `end_graf` do TeX).
        self.par();
        self.fechar_grupo();
        self.saida.push(Token::Car('}', Cat::Fecha));
        self.espiar_linha();
    }

    /// O próximo token que não é espaço, expandindo o que não é `\protected` (o `get_x_or_protected` do TeX).
    fn token_x_ou_protegido(&mut self) -> Option<Token> {
        loop {
            let t = self.token()?;
            if self.espaco(&t) {
                continue;
            }
            if self.cru {
                return Some(t);
            }
            match self.significado(&t) {
                Some(Sig::Macro(m)) if m.protegida => return Some(t),
                _ if self.expandir(&t) => {}
                _ => return Some(t),
            }
        }
    }
}
