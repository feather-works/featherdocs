//! Os modos do TeX (a pilha `nest`): vertical, horizontal (o parágrafo) e matemático. O motor não compõe, mas
//! o modo decide o que um comando faz: uma letra no vertical abre o parágrafo (com o `\everypar`, que o LaTeX
//! usa para os rótulos do `\item`), um `\vskip` no horizontal o fecha com um `\par`, o `$` abre a fórmula.

use std::collections::HashMap;

use crate::motor::{Motor, Prim, Sig};
use crate::token::{Cat, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Vertical,
    Horizontal,
    Matematica,
    /// A fórmula em destaque (`$$…$$`).
    Destaque,
}

/// O que o comando pede do modo.
#[derive(PartialEq)]
enum Classe {
    Horizontal,
    Vertical,
    Espaco,
    Neutro,
}

/// Um grupo aberto: o que desfazer no fim, os tokens do `\aftergroup`, o `\currentgrouptype` e, se ele abriu um
/// modo (caixa, fórmula, `\insert`), quantos modos havia antes.
#[derive(Default)]
pub(crate) struct Grupo {
    pub(crate) valores: HashMap<crate::motor::Chave, crate::motor::Valor>,
    pub(crate) depois: Vec<Token>,
    pub(crate) tipo: u8,
    pub(crate) modos: Option<usize>,
}

/// Os `\currentgrouptype` do TeX.
pub const SIMPLES: u8 = 1;
pub const HBOX: u8 = 2;
pub const HBOX_AJUSTADA: u8 = 3;
pub const VBOX: u8 = 4;
pub const VTOP: u8 = 5;
pub const ALINHAMENTO: u8 = 6;
pub const SEM_ALINHAMENTO: u8 = 7;
pub const MATEMATICA: u8 = 9;
pub const INSERCAO: u8 = 11;
pub const VCENTER: u8 = 12;
pub const SEMI_SIMPLES: u8 = 14;
pub const FORMULA: u8 = 15;

impl Motor {
    /// O modo atual e se ele é interno (dentro de uma caixa, ou a fórmula no meio do texto).
    pub(crate) fn modo(&self) -> (Modo, bool) {
        self.modos.last().copied().unwrap_or((Modo::Vertical, false))
    }

    /// Abre um grupo; `modo`: o grupo entra num modo novo, que acaba com ele.
    pub(crate) fn abrir_grupo(&mut self, tipo: u8, modo: Option<(Modo, bool)>) {
        let n = self.modos.len();
        self.salvos.push(Grupo { tipo, modos: modo.map(|_| n), ..Grupo::default() });
        if let Some(m) = modo {
            self.modos.push(m);
        }
    }

    /// Os tokens do parâmetro `\everypar` (e os outros `\every…`) na entrada.
    pub(crate) fn inserir_every(&mut self, nome: &str) {
        let v = self.listas.get(&crate::parametros::tokens(nome)).cloned().unwrap_or_default();
        self.inserir(v);
    }

    /// Antes de executar `t`, o que o modo pede (o `main_control` do TeX). `true`: `t` voltou para a entrada
    /// (depois do `\par` ou do começo do parágrafo) ou foi descartado (o espaço no vertical).
    pub(crate) fn mudar_de_modo(&mut self, t: &Token, s: Option<&Sig>) -> bool {
        let (modo, interno) = self.modo();
        match (modo, self.classe(t, s)) {
            (Modo::Vertical | Modo::Matematica | Modo::Destaque, Classe::Espaco) => true,
            (Modo::Vertical, Classe::Horizontal) => {
                self.devolver(vec![t.clone()]);
                self.novo_paragrafo();
                true
            }
            (Modo::Horizontal, Classe::Vertical) if !interno => {
                self.devolver(vec![Token::Cs("par".into()), t.clone()]);
                true
            }
            _ => false,
        }
    }

    fn classe(&self, t: &Token, s: Option<&Sig>) -> Classe {
        let cat = match (t, s) {
            (Token::Car(_, k), _) | (_, Some(Sig::Car(_, k))) => Some(*k),
            _ => None,
        };
        match cat {
            Some(Cat::Letra | Cat::Outro | Cat::Matematica) => return Classe::Horizontal,
            Some(Cat::Espaco) => return Classe::Espaco,
            Some(_) => return Classe::Neutro,
            None => {}
        }
        let nome = match s {
            Some(Sig::Constante(Prim::Chardef, _)) => return Classe::Horizontal,
            Some(Sig::Prim(p)) => crate::motor::nome_da_primitiva(*p),
            _ => return Classe::Neutro,
        };
        match nome {
            "char" | "unhbox" | "unhcopy" | "vrule" | "hskip" | "hfil" | "hfill" | "hss" | "hfilneg" | "accent" | "discretionary" | "-" | " " | "valign" | "noboundary" => Classe::Horizontal,
            "vskip" | "vfil" | "vfill" | "vss" | "vfilneg" | "hrule" | "unvbox" | "unvcopy" | "halign" | "end" | "dump" => Classe::Vertical,
            _ => Classe::Neutro,
        }
    }

    /// O `new_graf` do TeX: o modo horizontal, e o `\everypar` antes do que vem.
    pub(crate) fn novo_paragrafo(&mut self) {
        self.modos.push((Modo::Horizontal, false));
        self.inicio_do_paragrafo = self.saida.len();
        self.inserir_every("everypar");
    }

    /// `\par`: no horizontal de fora (o parágrafo), o fecha; nos outros modos não faz nada. O parágrafo que não
    /// deu nada some, como no TeX (o `\everypar` do LaTeX abre e fecha um assim a cada parágrafo).
    pub(crate) fn par(&mut self) {
        if self.modo() == (Modo::Horizontal, false) {
            self.modos.pop();
            if self.saida.len() > self.inicio_do_paragrafo {
                self.saida_de(Token::Cs("par".into()));
            }
        }
    }

    /// `\indent`/`\noindent`: no vertical, abrem o parágrafo. shortcut: a caixa do recuo não existe (o
    /// `\lastbox` a acharia); nenhum dos dois vai para a saída, porque o LaTeX usa o `\noindent` em todo parágrafo.
    pub(crate) fn recuo(&mut self) {
        if self.modo().0 == Modo::Vertical {
            self.novo_paragrafo();
        }
    }

    /// O `$`: no horizontal abre a fórmula (`$$` de fora do parágrafo-caixa: em destaque, com o
    /// `\everydisplay`; senão com o `\everymath`); na fórmula, a fecha.
    pub(crate) fn cifrao(&mut self, t: Token) {
        match self.modo() {
            (Modo::Matematica, _) | (Modo::Destaque, _) => {
                let destaque = self.modo().0 == Modo::Destaque;
                if destaque {
                    match self.token() {
                        Some(u) if u.e(Cat::Matematica) => {}
                        u => {
                            self.avisos.push("faltou o segundo $ do destaque".into());
                            self.devolver(u.into_iter().collect());
                        }
                    }
                }
                if self.salvos.last().map(|g| g.tipo) != Some(FORMULA) {
                    self.avisos.push("$ com um grupo aberto na fórmula".into());
                    return;
                }
                self.fechar_grupo();
                self.saida.push(t.clone());
                if destaque {
                    self.saida.push(t);
                    // Depois do destaque, um espaço é engolido (o `resume_after_display` do TeX).
                    if let Some(u) = self.token_x().filter(|u| !self.espaco(u)) {
                        self.devolver(vec![u]);
                    }
                }
            }
            (_, interno) => {
                let proximo = self.token();
                let destaque = !interno && proximo.as_ref().is_some_and(|u| u.e(Cat::Matematica));
                if !destaque {
                    self.devolver(proximo.into_iter().collect());
                }
                let modo = if destaque { Modo::Destaque } else { Modo::Matematica };
                self.abrir_grupo(FORMULA, Some((modo, !destaque)));
                self.saida.push(t.clone());
                if destaque {
                    self.saida.push(t);
                }
                self.inserir_every(if destaque { "everydisplay" } else { "everymath" });
            }
        }
    }

    /// `\insert n{…}`, `\vadjust{…}`, `\vcenter{…}`: o conteúdo no vertical interno, entre chaves na saída.
    pub(crate) fn insercao(&mut self, nome: &'static str) {
        if nome == "insert" {
            let _ = self.inteiro();
        }
        match self.token_x_sem_espaco() {
            Some(u) if u.e(Cat::Abre) || matches!(self.significado(&u), Some(Sig::Car(_, Cat::Abre))) => {}
            u => {
                self.avisos.push(format!("faltou a {{ do \\{nome}"));
                self.devolver(u.into_iter().collect());
                return;
            }
        }
        self.saida.push(Token::Cs(nome.into()));
        self.saida.push(Token::Car('{', Cat::Abre));
        self.abrir_grupo(if nome == "vcenter" { VCENTER } else { INSERCAO }, Some((Modo::Vertical, true)));
        if nome == "vcenter" {
            self.inserir_every("everyvbox");
        }
    }
}
