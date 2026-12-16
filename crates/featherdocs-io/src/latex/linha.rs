//! Comandos em linha dos pacotes mais usados (`siunitx`, `\text`, `\textsc`, `\fontsize`, caixas…).

use featherdocs_core::modelo::{Marca, Trecho};

use super::{grupo, opcional, Inline};

impl Inline<'_> {
    /// Comandos em linha além dos básicos; devolve quantos bytes consumiu depois do nome.
    pub(super) fn extra(&mut self, nome: &str, depois: &str) -> Option<usize> {
        if let Some((t, k)) = super::unidades::ler(nome, depois, self.ctx.ponto_decimal) {
            self.texto(&t, 0);
            return Some(k);
        }
        match nome {
            // `mhchem` fora de `$…$`: a fórmula química é uma fórmula (o feather-math abre o `\ce`).
            "ce" | "cee" => {
                let (g, k) = grupo(depois)?;
                self.texto(&format!("\\ce{{{g}}}"), super::MATEMATICA);
                Some(k)
            }
            // O `\ifmmode` fora de fórmula: o segundo ramo.
            "featherseformula" => {
                let (g, k) = super::grupos(depois, 2)?;
                self.grupo(g[1]);
                Some(k)
            }
            // A data de hoje e o total de páginas são campos: o FeatherDocs os preenche ao compor.
            "today" => {
                self.campo("data");
                Some(0)
            }
            "pageref" => {
                let (g, k) = grupo(depois)?;
                if g.trim() != "LastPage" {
                    return None;
                }
                self.campo("paginas");
                Some(k)
            }
            // `csquotes`: as aspas do idioma (português: “…”, e ‘…’ dentro delas).
            "enquote" | "textquote" | "mkbibquote" | "foreignquote" | "hyphenquote" => {
                // `\foreignquote{idioma}{texto}`: o idioma não é texto.
                let k0 = if matches!(nome, "foreignquote" | "hyphenquote") { grupo(depois)?.1 } else { opcional(depois).map_or(0, |(_, n)| n) };
                let (arg, k) = grupo(&depois[k0..])?;
                let (abre, fecha) = if self.aspas > 0 { ("‘", "’") } else { ("“", "”") };
                self.texto(abre, 0);
                self.aspas += 1;
                self.grupo(arg);
                self.aspas -= 1;
                self.texto(fecha, 0);
                Some(k0 + k)
            }
            // `\hyperref[rótulo]{texto}`: link para o rótulo, com o texto que a pessoa escreveu.
            "hyperref" => {
                let (alvo, k0) = opcional(depois)?;
                let (texto, k) = grupo(&depois[k0..])?;
                self.com_link(&format!("#rotulo:{}", alvo.trim()), texto);
                Some(k0 + k)
            }
            // `\makebox[larg][pos]{texto}` e `\framebox[…]{…}`: só o texto (a moldura de uma linha não sai).
            "makebox" | "framebox" if depois.starts_with('[') => self.caixa_com_opcoes(depois, false),
            // `\parbox[pos]{largura}{texto}` no meio do texto: só o texto.
            "parbox" => self.caixa_com_opcoes(depois, true),
            // `\shortstack[l]{a\\b}`: o que o FeatherDocs grava na célula com quebra de linha.
            "shortstack" => self.caixa_com_opcoes(depois, false),
            // `makecell`: `\makecell[l]{a\\\\b}`, `\thead{…}` — o texto, com o `\\\\` de quebra de linha.
            "makecell" | "thead" | "Gape" => self.caixa_com_opcoes(depois, false),
            // `\fontsize{12}{14}\selectfont`: o corpo vale até o fim do grupo (a entrelinha não).
            "fontsize" => {
                let (corpo, a) = grupo(depois)?;
                let (_, b) = grupo(&depois[a..])?;
                if let Ok(pt) = corpo.trim().trim_end_matches("pt").trim().parse::<f32>() {
                    self.e.tamanho = pt;
                }
                Some(a + b)
            }
            // Texto como está (`amsmath`, `\mbox`): o argumento sai no estilo em volta.
            // `\so{…}` (letras espaçadas do `soul`) e `\textlarger{…}` (`relsize`): o texto, sem o efeito.
            "text" | "mbox" | "textrm" | "textnormal" | "textup" | "reflectbox" | "so" | "textlarger" | "textsmaller" | "detokenize" | "textls" => {
                let (arg, k) = grupo(depois)?;
                self.grupo(arg);
                Some(k)
            }
            // `soul`: `\sethlcolor{cor}` vale para os `\hl{…}` seguintes do grupo.
            "sethlcolor" => {
                let (nome, k) = grupo(depois)?;
                self.e.cor_do_realce = super::resolver_cor(&self.ctx.cores, nome.trim()).unwrap_or(0);
                Some(k)
            }
            // `relsize`: o corpo relativo não é aplicado (o `{n}` não é texto).
            "relsize" => Some(grupo(depois)?.1),
            "larger" | "smaller" | "lsstyle" => Some(0),
            // `\mintinline[opções]{linguagem}{código}` (ou `|código|`): o código como está.
            "mintinline" => self.mintinline(depois),
            // `\colorbox{fundo}{texto}`/`\fcolorbox{moldura}{fundo}{texto}` no meio da linha: o texto
            // realçado na cor do fundo (sem a moldura).
            "colorbox" | "fcolorbox" => {
                let mut k = opcional(depois).map_or(0, |o| o.1);
                if nome == "fcolorbox" {
                    k += grupo(&depois[k..])?.1;
                }
                let (cor, a) = grupo(&depois[k..])?;
                let (arg, b) = grupo(&depois[k + a..])?;
                let antes = self.e;
                self.e.realce = super::resolver_cor(&self.ctx.cores, cor.trim()).unwrap_or(0);
                self.corre(arg);
                self.e = antes;
                Some(k + a + b)
            }
            "hl" => {
                let (arg, k) = grupo(depois)?;
                let antes = self.e;
                self.e.realce = if self.e.cor_do_realce != 0 { self.e.cor_do_realce } else { 0xFFFF00FF };
                self.corre(arg);
                self.e = antes;
                Some(k)
            }
            "textsuperscript" | "textsubscript" => {
                let (arg, k) = grupo(depois)?;
                let antes = self.e;
                self.e.posicao = if nome == "textsuperscript" { 1 } else { -1 };
                self.corre(arg);
                self.e = antes;
                Some(k)
            }
            _ => None,
        }
    }

    fn mintinline(&mut self, depois: &str) -> Option<usize> {
        let k = opcional(depois).filter(|_| depois.starts_with('[')).map_or(0, |o| o.1);
        let k = k + grupo(&depois[k..])?.1;
        let r = &depois[k..];
        let (codigo, n) = match r.chars().next()? {
            '{' => grupo(r)?,
            c => {
                let f = r[c.len_utf8()..].find(c)?;
                (&r[c.len_utf8()..c.len_utf8() + f], f + 2 * c.len_utf8())
            }
        };
        self.texto(codigo, super::CODIGO);
        Some(k + n)
    }

    /// O texto de uma caixa depois dos `[…]` (e da `{largura}` do `\parbox`).
    fn caixa_com_opcoes(&mut self, depois: &str, largura: bool) -> Option<usize> {
        let mut k = 0;
        while let Some((_, n)) = opcional(&depois[k..]) {
            k += n;
        }
        if largura {
            k += grupo(&depois[k..])?.1;
        }
        let (arg, a) = grupo(&depois[k..])?;
        self.grupo(arg);
        Some(k + a)
    }

    fn campo(&mut self, campo: &str) {
        let estilo = self.e.estilo | self.ctx.classe.familia;
        self.saida.push(Trecho { estilo, fmt: self.fmt(estilo), ..Trecho::objeto(Marca::Campo { campo: campo.into() }) });
    }
}
