//! O que o TeX escreve: `\openout`/`\write`/`\closeout` (em arquivos na memória: o motor não grava no
//! disco) e o `\message`. O texto para o terminal fica em `Motor::mensagens` (os avisos do LaTeX).

use crate::motor::{Motor, Prim, Sig};
use crate::token::{Cat, Token};

/// Um `\openout`, `\write` (o texto sem expandir) ou `\closeout` do fluxo `n`.
pub(crate) enum Escrita {
    Abrir(i64, String),
    Escrever(i64, Vec<Token>),
    Fechar(i64),
}

impl Motor {
    /// `\openout n = nome`, `\write n {texto}`, `\closeout n`, `\message{texto}`.
    pub(crate) fn escrita(&mut self, p: Prim) {
        let imediato = std::mem::take(&mut self.imediato);
        if matches!(p, Prim::Message | Prim::Errmessage) {
            let texto = self.expandido();
            let texto = self.impresso(&texto);
            self.mensagens.push(texto);
            return;
        }
        let n = self.inteiro();
        let adiada = match p {
            Prim::Openout => {
                self.igual_opcional();
                let mut nome = self.nome_de_arquivo();
                if !nome.contains('.') {
                    nome.push_str(".tex");
                }
                Escrita::Abrir(n, nome)
            }
            Prim::Closeout => Escrita::Fechar(n),
            _ => Escrita::Escrever(n, self.texto_geral()),
        };
        if imediato {
            // O `\immediate\closeout` vem depois das páginas que já sairiam (o `\enddocument` fecha o `.aux` assim).
            if matches!(adiada, Escrita::Fechar(_)) {
                self.fazer_as_escritas_adiadas();
            }
            self.fazer(adiada);
        } else {
            self.escritas_adiadas.push(adiada);
        }
    }

    /// Sem `\immediate`, o TeX escreve quando a página sai, expandindo o texto ali (o `\protected@write` do
    /// LaTeX deixa o `\thepage` para essa hora). shortcut: o motor não monta páginas; as escritas adiadas são
    /// feitas antes de um `\immediate\closeout` e no `\end`, como se todas as páginas tivessem saído (também as
    /// de uma caixa que o TeX jogaria fora sem expedir).
    ///
    /// Num grupo com o `\protect` valendo `\noexpand`, como o `\@outputpage` do LaTeX expede a página (o
    /// `\protect\contentsline` do sumário fica como está no `.aux`).
    pub(crate) fn fazer_as_escritas_adiadas(&mut self) {
        if self.escritas_adiadas.is_empty() {
            return;
        }
        self.abrir_grupo(crate::modos::SEMI_SIMPLES, None);
        if self.significado(&Token::Cs("protect".into())).is_some() {
            self.definir("protect".into(), Sig::Prim(Prim::Noexpand));
        }
        for e in std::mem::take(&mut self.escritas_adiadas) {
            self.fazer(e);
        }
        self.fechar_grupo();
    }

    /// `\end`/`\dump`: a entrada acaba e as escritas adiadas são feitas.
    pub(crate) fn encerrar(&mut self) {
        self.entrada.clear();
        self.fazer_as_escritas_adiadas();
    }

    fn fazer(&mut self, e: Escrita) {
        match e {
            Escrita::Abrir(n, nome) => {
                self.abertos.insert(n, (nome, String::new()));
            }
            Escrita::Fechar(n) => {
                if let Some((nome, texto)) = self.abertos.remove(&n) {
                    self.escritos.insert(nome, texto);
                }
            }
            Escrita::Escrever(n, tokens) => {
                let mut v = vec![Token::Car('{', Cat::Abre)];
                v.extend(tokens);
                v.push(Token::Car('}', Cat::Fecha));
                self.inserir(v);
                let texto = self.expandido();
                let texto = self.impresso(&texto);
                match self.abertos.get_mut(&n) {
                    Some((_, arquivo)) => {
                        arquivo.push_str(&texto);
                        arquivo.push('\n');
                    }
                    None => self.mensagens.push(texto),
                }
            }
        }
    }

    /// Os tokens como o TeX os imprime: o `\newlinechar` vira quebra de linha e os caracteres de controle
    /// saem em `^^`.
    fn impresso(&self, tokens: &[crate::token::Token]) -> String {
        let (tipo, n) = crate::parametros::inteiro("newlinechar");
        let quebra = u32::try_from(self.numero_de(tipo, n)).ok().and_then(char::from_u32);
        let texto = crate::token::como_texto(&self.como_caracteres(tokens, true));
        let mut s = String::new();
        for c in texto.chars() {
            match c as u32 {
                _ if Some(c) == quebra => s.push('\n'),
                n @ 0..=31 => s.push_str(&format!("^^{}", char::from_u32(n + 64).unwrap_or('?'))),
                127 => s.push_str("^^?"),
                _ => s.push(c),
            }
        }
        s
    }

    /// O texto de um arquivo: um que o motor escreveu, ou o que `arquivos` abre (com `.tex` se o nome não acha).
    pub(crate) fn abrir_arquivo(&self, nome: &str) -> Option<String> {
        let nome = nome.trim_start_matches("./");
        let com_tex = format!("{nome}.tex");
        if let Some(t) = self.escritos.get(nome).or_else(|| self.escritos.get(&com_tex)) {
            return Some(t.clone());
        }
        let abrir = self.arquivos.as_ref()?;
        abrir(nome).or_else(|| abrir(&com_tex))
    }
}
