//! O que o TeX escreve: `\openout`/`\write`/`\closeout` (em arquivos na memória: o motor não grava no
//! disco) e o `\message`. O texto para o terminal fica em `Motor::mensagens` (os avisos do LaTeX).

use crate::motor::{Motor, Prim};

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
        match p {
            Prim::Openout => {
                self.igual_opcional();
                let mut nome = self.nome_de_arquivo();
                if !nome.contains('.') {
                    nome.push_str(".tex");
                }
                if imediato {
                    self.abertos.insert(n, (nome, String::new()));
                }
            }
            Prim::Closeout => {
                if let Some((nome, texto)) = self.abertos.remove(&n).filter(|_| imediato) {
                    self.escritos.insert(nome, texto);
                }
            }
            // Sem `\immediate`, o `\write` fica para quando a página sai: aqui, fora (sem expandir).
            _ if !imediato => {
                let _ = self.texto_geral();
            }
            _ => {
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
