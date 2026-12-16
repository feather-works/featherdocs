//! Tabelas: `booktabs`, `\multicolumn`, `\multirow`, `\cline`, `longtable` e as cores de linha.

use std::collections::HashMap;

use featherdocs_core::modelo::{Celula, MesclagemTabela};

use super::avisos::TipoDeAviso;
use super::{comando, dividir_celulas, grupo, inline_em, opcional, Ctx};

/// Tira `\nome[…]{…}` (com `args` argumentos `{…}`) de todo o texto; devolve se achou algum.
fn sem_comando(s: &mut String, nome: &str, args: usize) -> bool {
    let alvo = format!("\\{nome}");
    let mut achou = false;
    let mut i = 0;
    while let Some(p) = s[i..].find(&alvo) {
        let ini = i + p;
        let mut j = ini + alvo.len();
        if s[j..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            i = j;
            continue;
        }
        // O `(lr)` do `\cmidrule(lr){2-3}`.
        if s[j..].trim_start().starts_with('(') {
            j += s[j..].find(')').map_or(0, |k| k + 1);
        }
        while let Some((_, k)) = opcional(&s[j..]) {
            j += k;
        }
        for _ in 0..args {
            j += grupo(&s[j..]).map_or(0, |g| g.1);
        }
        s.replace_range(ini..j, "");
        achou = true;
        i = ini;
    }
    achou
}

/// O texto de uma célula, quantas colunas e quantas linhas ela ocupa: `\multicolumn{2}{c|}{texto}`
/// ocupa 2 colunas; `\multirow{2}{*}{texto}`, 2 linhas para baixo (`{-2}`: para cima, o texto embaixo).
fn celula(src: &str) -> (&str, usize, i32) {
    let t = src.trim();
    if !t.starts_with('\\') {
        return (src, 1, 1);
    }
    let (nome, n) = comando(t);
    let mut r = &t[n..];
    let pular = |r: &mut &str| {
        while let Some((_, k)) = opcional(r) {
            *r = &r[k..];
        }
    };
    match nome {
        "multicolumn" => {
            let Some((cols, a)) = grupo(r) else { return (src, 1, 1) };
            r = &r[a..];
            let Some((_, b)) = grupo(r) else { return (src, 1, 1) };
            let Some((texto, _)) = grupo(&r[b..]) else { return (src, 1, 1) };
            // `\multicolumn{2}{c}{\multirow{2}{*}{x}}`: o bloco de 2×2.
            let (dentro, _, linhas) = celula(texto);
            (dentro, cols.trim().parse().unwrap_or(1).max(1), linhas)
        }
        "multirow" => {
            pular(&mut r);
            let Some((linhas, a)) = grupo(r) else { return (src, 1, 1) };
            r = &r[a..];
            pular(&mut r);
            let Some((_, b)) = grupo(r) else { return (src, 1, 1) };
            r = &r[b..];
            pular(&mut r);
            let linhas = linhas.trim().parse::<i32>().ok().filter(|n| *n != 0).unwrap_or(1);
            grupo(r).map_or((src, 1, 1), |(texto, _)| (texto, 1, linhas))
        }
        _ => (src, 1, 1),
    }
}

/// Os fios de um pedaço do `tabular` (entre dois `\\`), na ordem: `T`, `M`, `B`, `H`, `C2-3`, `c2-3`
/// (o formato de `Bloco::latex`).
fn fios_de(pedaco: &str) -> Vec<String> {
    let mut fios = Vec::new();
    for (p, _) in pedaco.match_indices('\\') {
        let (nome, n) = comando(&pedaco[p..]);
        let mut r = &pedaco[p + n..];
        let curto = match nome {
            "toprule" => "T",
            "midrule" => "M",
            "bottomrule" => "B",
            "hline" => "H",
            "cline" => "C",
            "cmidrule" => "c",
            _ => continue,
        };
        if matches!(curto, "C" | "c") {
            // O `(lr)` e o `[…]` do `\cmidrule(lr)[1pt]{2-3}`.
            if r.trim_start().starts_with('(') {
                r = &r[r.find(')').map_or(0, |k| k + 1)..];
            }
            while let Some((_, k)) = opcional(r) {
                r = &r[k..];
            }
            let Some((faixa, _)) = grupo(r) else { continue };
            fios.push(format!("{curto}{}", faixa.trim()));
        } else {
            fios.push(curto.to_string());
        }
    }
    fios
}

/// Linhas (`\\`) e células (`&`) de um `tabular`, sem as réguas, as mesclagens do `\multicolumn`, os
/// fios de cada divisa entre linhas (uma a mais que as linhas) e as mescladas do `\multirow`
/// (linha de cima, coluna, quantas linhas).
pub(super) fn linhas_de_tabela(corpo: &str, colunas: &str, ctx: &Ctx) -> (Vec<Vec<Celula>>, Vec<MesclagemTabela>, Vec<String>, Vec<(usize, usize, usize)>) {
    let em_volta = em_volta_das_colunas(colunas);
    let mut fios: Vec<Vec<String>> = vec![Vec::new()];
    let mut limpo = corpo.to_string();
    for regua in ["\\hline", "\\toprule", "\\midrule", "\\bottomrule", "\\endfirsthead", "\\endhead", "\\endfoot", "\\endlastfoot", "\\hfill"] {
        limpo = limpo.replace(regua, "");
    }
    for (nome, args) in [("cline", 1), ("cmidrule", 1), ("addlinespace", 0), ("specialrule", 3)] {
        sem_comando(&mut limpo, nome, args);
    }
    // A cor de uma linha ou de uma célula só ainda não é desenhada.
    for nome in ["rowcolor", "cellcolor"] {
        if sem_comando(&mut limpo, nome, 1) {
            ctx.avisos.anotar(TipoDeAviso::SemEfeito, &format!("\\{nome}"));
        }
    }
    let mut mesclagens = Vec::new();
    let mut verticais = Vec::new();
    let mut linhas: Vec<Vec<Celula>> = Vec::new();
    // Os fios vêm do código ainda com as réguas, pedaço a pedaço (os mesmos pedaços que o texto limpo).
    let crus = linhas_cruas(corpo);
    for (k, l) in linhas_cruas(&limpo).into_iter().enumerate() {
        if let Some(f) = fios.last_mut() {
            f.extend(crus.get(k).map(|c| fios_de(c)).unwrap_or_default());
        }
        // `\\[2pt]`: a medida é do espaço entre as linhas, não da célula seguinte.
        let l = opcional(l).filter(|_| l.trim_start().starts_with('[')).map_or(l, |(_, k)| &l[k..]);
        let l = l.strip_prefix('*').unwrap_or(l);
        if l.trim().is_empty() {
            continue;
        }
        let mut celulas = Vec::new();
        for c in dividir_celulas(l) {
            let (texto, colunas, altura) = celula(&c);
            if colunas > 1 {
                mesclagens.push(MesclagemTabela { linha: linhas.len(), coluna: celulas.len(), colunas });
            }
            if altura != 1 {
                verticais.push((linhas.len(), celulas.len(), altura));
            }
            // A célula mesclada tem a régua dela (a do `\multicolumn`); as outras, o `>{…}`/`<{…}` da coluna.
            let texto = match em_volta.get(celulas.len()).filter(|_| colunas == 1) {
                Some((antes, depois)) if !antes.is_empty() || !depois.is_empty() => format!("{{{antes} {texto}{depois}}}"),
                _ => texto.to_string(),
            };
            celulas.push(inline_em(&texto, ctx, &mut ctx.estado.clone()));
            celulas.extend(std::iter::repeat_with(Vec::new).take(colunas - 1));
        }
        linhas.push(celulas);
        fios.push(Vec::new());
    }
    let verticais = verticais.into_iter().filter_map(|(l, c, n)| mescla_vertical(&mut linhas, l, c, n)).collect();
    (linhas, mesclagens, fios.iter().map(|f| f.join(",")).collect(), verticais)
}

/// A mescla do `\multirow{n}` na linha `l`, coluna `c`: (linha de cima, coluna, linhas), cortada no fim
/// da tabela. Com `n` negativo ela sobe, e o texto vai para a célula de cima (a que o modelo mostra).
/// Ela só cobre células vazias: a de texto encoberta sumiria da tela.
fn mescla_vertical(linhas: &mut [Vec<Celula>], l: usize, c: usize, n: i32) -> Option<(usize, usize, usize)> {
    let vazia = |linhas: &[Vec<Celula>], k: usize| linhas[k].get(c).is_some_and(Vec::is_empty);
    if n < 0 {
        // Sobe enquanto as de cima estão vazias; a última delas recebe o texto.
        let topo = (l.saturating_sub(n.unsigned_abs() as usize - 1)..l).rev().take_while(|&k| vazia(linhas, k)).last()?;
        linhas[topo][c] = std::mem::take(&mut linhas[l][c]);
        return Some((topo, c, l - topo + 1));
    }
    let altura = 1 + (l + 1..linhas.len()).take(n as usize - 1).take_while(|&k| vazia(linhas, k)).count();
    (altura >= 2).then_some((l, c, altura))
}

/// O `>{…}` e o `<{…}` (`array`) de cada coluna da régua: `>{\\bfseries}l<{ kg}` = ("\\bfseries", " kg").
fn em_volta_das_colunas(regua: &str) -> Vec<(String, String)> {
    // `*{3}{c}` = `ccc`, aberto antes (senão as colunas depois dele ficam no lugar errado).
    let mut regua = regua.to_string();
    for _ in 0..16 {
        let Some(p) = regua.find('*') else { break };
        let Some((g, k)) = super::grupos(&regua[p + 1..], 2) else { break };
        let vezes = g[0].trim().parse::<usize>().unwrap_or(1).min(64);
        let aberta = g[1].repeat(vezes);
        regua.replace_range(p..p + 1 + k, &aberta);
    }
    let mut saida: Vec<(String, String)> = Vec::new();
    let mut antes = String::new();
    let mut r = regua.as_str();
    while let Some(c) = r.chars().next() {
        r = &r[c.len_utf8()..];
        let arg = grupo(r).filter(|_| r.trim_start().starts_with('{'));
        match c {
            '>' | '<' | '@' | '!' => {
                let Some((g, k)) = arg else { continue };
                r = &r[k..];
                if c == '>' {
                    antes.push_str(g);
                } else if let (Some(u), '<') = (saida.last_mut(), c) {
                    u.1.push_str(g);
                }
            }
            c if c.is_ascii_alphabetic() => {
                // `p{3cm}`, `m{…}`, `X`, `S`: o argumento da largura não é outra coluna.
                if let Some((_, k)) = arg.filter(|_| matches!(c, 'p' | 'm' | 'b' | 'w' | 'W')) {
                    r = &r[k..];
                }
                saida.push((std::mem::take(&mut antes), String::new()));
            }
            _ => {}
        }
    }
    saida
}

/// A régua sem os `>{…}`/`<{…}`: eles já foram para o texto das células (gravá-los de novo os dobraria).
pub(super) fn regua_sem_em_volta(regua: &str) -> String {
    let mut saida = String::new();
    let mut r = regua;
    while let Some(c) = r.chars().next() {
        r = &r[c.len_utf8()..];
        if matches!(c, '>' | '<') {
            if let Some((_, k)) = grupo(r).filter(|_| r.trim_start().starts_with('{')) {
                r = &r[k..];
                continue;
            }
        }
        saida.push(c);
    }
    saida
}

/// O corpo da tabela partido nos `\\\\` de fora de chaves: o de dentro (`\makecell{a\\\\b}`,
/// `\parbox{…}{a\\\\b}`) é a quebra de linha dentro da célula.
fn linhas_cruas(corpo: &str) -> Vec<&str> {
    let b = corpo.as_bytes();
    let (mut partes, mut ini, mut fundo, mut i) = (Vec::new(), 0, 0usize, 0);
    while i < b.len() {
        match b[i] {
            b'\\' if fundo == 0 && b.get(i + 1) == Some(&b'\\') => {
                partes.push(&corpo[ini..i]);
                i += 2;
                ini = i;
                continue;
            }
            // `\{`, `\}` e o `\\` de dentro das chaves não contam.
            b'\\' => i += 1,
            b'{' => fundo += 1,
            b'}' => fundo = fundo.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    partes.push(&corpo[ini..]);
    partes
}

/// A `longtable` repete cabeçalho e pé em cada página (o FeatherDocs não repete): fica o primeiro
/// cabeçalho (`\endfirsthead`, senão `\endhead`) no começo e o último pé (`\endlastfoot`, senão
/// `\endfoot`) no fim, depois das linhas.
pub(super) fn sem_cabecalho_repetido(corpo: &str) -> std::borrow::Cow<'_, str> {
    const MARCAS: [&str; 4] = ["\\endfirsthead", "\\endhead", "\\endfoot", "\\endlastfoot"];
    let mut partes: HashMap<&str, &str> = HashMap::new();
    let mut ini = 0;
    // `\endfoot` não pode ser achado dentro de `\endfirsthead` nem o contrário: os nomes não se contêm.
    while let Some((p, m)) = MARCAS.iter().filter_map(|m| corpo[ini..].find(m).map(|p| (p, *m))).min() {
        partes.insert(m, &corpo[ini..ini + p]);
        ini += p + m.len();
    }
    if partes.is_empty() {
        return corpo.into();
    }
    let cabeca = partes.get(MARCAS[0]).or(partes.get(MARCAS[1])).copied().unwrap_or("");
    let pe = partes.get(MARCAS[3]).or(partes.get(MARCAS[2])).copied().unwrap_or("");
    format!("{cabeca}{}{pe}", &corpo[ini..]).into()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn celulas_mescladas() {
        assert_eq!(regua_sem_em_volta(">{\\bfseries}l<{ kg}|p{2cm}"), "l|p{2cm}");
        assert_eq!(celula("\\multicolumn{2}{c|}{\\textbf{Geração}}"), ("\\textbf{Geração}", 2, 1));
        assert_eq!(celula(" \\multirow{2}{*}{Cenário} "), ("Cenário", 1, 2));
        assert_eq!(celula("\\multirow{-3}{*}{X}"), ("X", 1, -3));
        assert_eq!(celula("\\multicolumn{2}{c}{\\multirow{2}{*}{x}}"), ("x", 2, 2));
        let mut s = "a & b \\\\ \\cline{2-3} c".to_string();
        assert!(sem_comando(&mut s, "cline", 1));
        assert_eq!(s, "a & b \\\\  c");
        assert_eq!(fios_de(" \\midrule \\cmidrule(lr){2-3} \\hline\\cline{1-2} "), ["M", "c2-3", "H", "C1-2"]);
        assert_eq!(em_volta_das_colunas("*{2}{c}>{\\bfseries}l").len(), 3);
        assert_eq!(em_volta_das_colunas("*{2}{c}>{\\bfseries}l")[2].0, "\\bfseries");
        assert_eq!(em_volta_das_colunas(">{\\bfseries}l<{ kg}|p{2cm}@{}>{\\it}c"), [("\\bfseries".into(), " kg".into()), (String::new(), String::new()), ("\\it".into(), String::new())]);
        assert_eq!(linhas_cruas("a & \\makecell{b\\\\c} \\\\ \\{d\\\\ e"), ["a & \\makecell{b\\\\c} ", " \\{d", " e"]);
        assert_eq!(sem_cabecalho_repetido("A \\\\ \\endfirsthead A \\\\ \\endhead 1 \\\\"), "A \\\\  1 \\\\");
        assert_eq!(sem_cabecalho_repetido("\\toprule A \\\\ \\midrule \\endfirsthead A \\\\ \\endhead \\bottomrule \\endfoot 1 \\\\"), "\\toprule A \\\\ \\midrule  1 \\\\ \\bottomrule ");
    }
}
