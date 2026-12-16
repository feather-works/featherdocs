//! LaTeX (o subconjunto de documento) para a árvore de blocos: seções, listas
//! (aninhadas), tabelas `tabular`, figuras, fórmulas (`$…$`, `\[…\]`, `equation`,
//! `align`…), código (`verbatim`, `lstlisting`, `minted`), citações e o texto em
//! linha (`\textbf`, `\emph`, `\texttt`, `\href`, acentos, travessões).
//!
//! Não é um compilador completo de TeX, mas expande macros do usuário (`\newcommand`,
//! `\renewcommand`), reconhece cores (`xcolor`, `\definecolor`, `\color`, `\textcolor`, `\colorbox`),
//! `minipage` e `tabularx`.

use std::collections::HashMap;

use featherdocs_core::inline::texto_puro;
use featherdocs_core::modelo::{
    Alinhamento, Atrib, Bloco, Celula, Conteudo, Documento, EstiloDeCitacao, Faixas, Fmt, Marca, Vertical, Numeracao, Trecho, CODIGO, ITALICO, MATEMATICA, NEGRITO, SERIFA, SUBLINHADO, TACHADO,
};

#[derive(Clone, Debug, Default)]
struct MacroDef {
    args: usize,
    corpo: String,
    /// O padrão de cada argumento opcional (`[…]` no uso); vazio = todos obrigatórios.
    padroes: Vec<Option<String>>,
    /// Num ambiente (`\newenvironment`), o código do `\end{…}`.
    fim: Option<String>,
}

/// A chave de um ambiente no mapa das macros (um comando nunca começa com `@`).
fn chave_de_ambiente(nome: &str) -> String {
    format!("@env:{nome}")
}

/// Guarda a definição; a do `\providecommand` não troca a que já existe.
fn definir(macros: &mut HashMap<String, MacroDef>, codigo: &str, chave: String, def: MacroDef) {
    if codigo.starts_with("\\provide") || codigo.starts_with("\\ProvideDocument") {
        macros.entry(chave).or_insert(def);
    } else {
        macros.insert(chave, def);
    }
}

/// `\newcommand`/`\newenvironment` (e as variantes `re…`, `provide…`, `…x` do `xargs`): a chave no mapa,
/// a definição e quanto foi lido. As definições dentro do corpo (com `##1`) vêm em `dentro`.
fn definicao_latex(r: &str) -> Option<(String, MacroDef, usize)> {
    if !r.starts_with('\\') {
        return None;
    }
    let (cmd, n) = comando(r);
    let xparse = cmd.contains("Document");
    let ambiente = match cmd.trim_end_matches('x') {
        "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => false,
        "NewDocumentCommand" | "NewExpandableDocumentCommand" | "RenewDocumentCommand" | "ProvideDocumentCommand" | "DeclareDocumentCommand" => false,
        "newenvironment" | "renewenvironment" | "NewDocumentEnvironment" | "RenewDocumentEnvironment" => true,
        _ => return None,
    };
    let x = cmd.ends_with('x');
    let mut p = n;
    let nome = if let Some((g, k)) = grupo(&r[p..]) {
        p += k;
        g.trim().trim_start_matches('\\').to_string()
    } else {
        let depois = r[p..].trim_start();
        if !depois.starts_with('\\') {
            return None;
        }
        let (c, k) = comando(depois);
        p += r[p..].len() - depois.len() + k;
        c.to_string()
    };
    // Parâmetros do LaTeX (`\arraystretch`, `\bibname`…) não são texto: o leitor os trata onde
    // são mudados; expandidos, o `\renewcommand{\arraystretch}{1.5}` viraria `{1.5}{1.5}`.
    if !ambiente && PARAMETROS.contains(&nome.as_str()) {
        return None;
    }
    let (mut args, mut padroes) = if xparse {
        let (spec, k) = grupo(&r[p..])?;
        p += k;
        especificacao_xparse(spec)?
    } else {
        (0, Vec::new())
    };
    if let Some((o, k)) = opcional(&r[p..]).filter(|_| !xparse) {
        args = o.trim().parse::<usize>().unwrap_or(0);
        padroes = vec![None; args];
        p += k;
    }
    if let Some((o, k)) = opcional(&r[p..]).filter(|_| !xparse) {
        p += k;
        if x {
            for (i, v) in opcoes_chave_valor(o) {
                if let Some(slot) = i.parse::<usize>().ok().and_then(|i| padroes.get_mut(i.wrapping_sub(1))) {
                    *slot = Some(v.strip_prefix('{').and_then(|v| v.strip_suffix('}')).unwrap_or(&v).to_string());
                }
            }
        } else if let Some(slot) = padroes.first_mut() {
            *slot = Some(o.to_string());
        }
    }
    if padroes.iter().all(Option::is_none) {
        padroes.clear();
    }
    let (corpo, k) = grupo(&r[p..])?;
    p += k;
    let fim = if ambiente {
        let (f, k) = grupo(&r[p..])?;
        p += k;
        Some(f.to_string())
    } else {
        None
    };
    let chave = if ambiente { chave_de_ambiente(&nome) } else { nome };
    Some((chave, MacroDef { args, corpo: corpo.to_string(), padroes, fim }, p))
}

/// O padrão que marca o argumento `s` (estrela) do `xparse`: vira `\\BooleanTrue`/`\\BooleanFalse`.
const ESTRELA: &str = "\u{E001}estrela";

/// A especificação do `xparse` (`{m O{azul} m}`): `m` obrigatório, `o` opcional (vazio sem ele), `O{…}`
/// opcional com padrão. `None` com outro tipo (`s`, `t`, `r`, `d`, `v`…): a macro não é definida.
fn especificacao_xparse(spec: &str) -> Option<(usize, Vec<Option<String>>)> {
    let mut padroes = Vec::new();
    let mut r = spec.trim();
    while let Some(c) = r.chars().next() {
        r = &r[c.len_utf8()..];
        match c {
            'm' => padroes.push(None),
            // A estrela só no começo (`\\cmd*`), que é como se usa.
            's' if padroes.is_empty() => padroes.push(Some(ESTRELA.to_string())),
            'o' => padroes.push(Some(String::new())),
            'O' => {
                let (g, k) = grupo(r)?;
                padroes.push(Some(g.to_string()));
                r = &r[k..];
            }
            ' ' | '\t' | '\n' => {}
            _ => return None,
        }
        r = r.trim_start();
    }
    let args = padroes.len();
    if padroes.iter().all(Option::is_none) {
        padroes.clear();
    }
    Some((args, padroes))
}

/// O corpo com `#1`…`#9` trocados pelos argumentos; o `##` (de uma definição de dentro) vira `#`.
fn substituir_argumentos(corpo: &str, args: &[String]) -> String {
    let mut saida = String::with_capacity(corpo.len());
    let mut cs = corpo.chars().peekable();
    while let Some(c) = cs.next() {
        if c != '#' {
            saida.push(c);
            // `\#2` é o "#" escrito seguido de 2, não o argumento; o `\\#1` é quebra e argumento.
            if c == '\\' && matches!(cs.peek(), Some('#' | '\\')) {
                saida.extend(cs.next());
            }
            continue;
        }
        match cs.peek().copied() {
            Some('#') => {
                cs.next();
                saida.push('#');
            }
            Some(d) if d.is_ascii_digit() => {
                cs.next();
                let i = d.to_digit(10).unwrap_or(0) as usize;
                // `\centering#1` com "Modelo": no TeX são dois tokens.
                colar(&mut saida, args.get(i.wrapping_sub(1)).map_or("", String::as_str));
            }
            _ => saida.push('#'),
        }
    }
    saida
}

/// Os argumentos de um uso: o opcional (`[…]`, ou o padrão) e os obrigatórios (`{…}`). `None` se faltou um.
fn argumentos_do_uso(m: &MacroDef, texto: &str) -> Option<(Vec<String>, usize)> {
    let mut pos = 0;
    let mut args = Vec::with_capacity(m.args);
    for i in 0..m.args {
        match m.padroes.get(i).cloned().flatten() {
            Some(padrao) if padrao == ESTRELA => {
                let tem = texto[pos..].starts_with('*');
                args.push(if tem { "\\BooleanTrue" } else { "\\BooleanFalse" }.to_string());
                pos += usize::from(tem);
            }
            Some(padrao) => match opcional(&texto[pos..]) {
                Some((o, k)) => {
                    args.push(o.to_string());
                    pos += k;
                }
                None => args.push(padrao),
            },
            None => {
                let (g, k) = grupo(&texto[pos..]).or_else(|| um_token(&texto[pos..]))?;
                args.push(g.to_string());
                pos += k;
            }
        }
    }
    Some((args, pos))
}

/// O argumento sem chaves (`\p ab` dá `a` e `b`; `\p\x y`, `\x` e `y`): um caractere ou um comando,
/// depois dos espaços.
fn um_token(t: &str) -> Option<(&str, usize)> {
    let esp = t.len() - t.trim_start().len();
    let r = &t[esp..];
    let n = match r.chars().next()? {
        '}' | '{' => return None,
        '\\' => comando(r).1,
        c => c.len_utf8(),
    };
    Some((&r[..n], esp + n))
}

mod avisos;
mod exam;
mod icones;
mod linha;
mod pacotes;
pub mod projeto;
mod tabelas;
mod tikz;
mod unidades;

pub use avisos::{Aviso, Leitura, TipoDeAviso};
pub use pacotes::fonte_tikz;

/// Lê um arquivo `.tex`.
pub fn ler(fonte: &str) -> Documento {
    ler_com_avisos(fonte).documento
}

/// Lê um `.tex` e diz o que não entendeu (o aviso de compatibilidade). Sem pasta, o `\input` não
/// é resolvido (e entra no aviso).
pub fn ler_com_avisos(fonte: &str) -> Leitura {
    ler_na_pasta(fonte, None)
}

/// Como `ler_com_avisos`, com os arquivos de `pasta` (a do `.tex`): `\input`, `.bib` e imagens.
pub fn ler_na_pasta(fonte: &str, pasta: Option<&std::path::Path>) -> Leitura {
    match pasta {
        Some(p) => ler_projeto(fonte, &projeto::da_pasta(p)),
        None => ler_sem_projeto(fonte),
    }
}

/// Lê o `.tex` principal de um projeto, pegando os outros arquivos em `arquivos`.
pub fn ler_projeto(fonte: &str, arquivos: projeto::Arquivos) -> Leitura {
    let coletor = avisos::Coletor::default();
    let fonte_inteira = projeto::classes_e_pacotes(&projeto::incluir(fonte, arquivos, &coletor, 0), arquivos);
    let mut documento = ler_texto(&fonte_inteira, &coletor, Some(arquivos), &[]);
    projeto::embutir_imagens(&mut documento, arquivos, &coletor);
    Leitura { avisos: coletor.consolidar(&fonte_inteira), documento }
}

/// O texto sozinho (colado, ou o do painel de código): sem pasta, as imagens e o `.bib` de fora
/// ficam pelo nome, sem aviso; o `\input` sem arquivo continua no aviso.
fn ler_sem_projeto(fonte: &str) -> Leitura {
    let coletor = avisos::Coletor::default();
    let fonte_inteira = projeto::incluir(fonte, &|_| None, &coletor, 0);
    let mut documento = ler_texto(&fonte_inteira, &coletor, None, &[]);
    projeto::sem_escala(&mut documento);
    Leitura { avisos: coletor.consolidar(&fonte_inteira), documento }
}

/// Relê o código do painel: sem os arquivos do projeto à mão, o `.bib` de fora (`\bibliography`)
/// vem das `fontes` que o documento já tem, e o `\citeauthor` escreve o mesmo autor de antes.
pub fn ler_com_fontes(fonte: &str, fontes: &[featherdocs_core::modelo::Fonte]) -> Leitura {
    let coletor = avisos::Coletor::default();
    let inteira = projeto::incluir(fonte, &|_| None, &coletor, 0);
    let mut documento = ler_texto(&inteira, &coletor, None, fontes);
    projeto::sem_escala(&mut documento);
    Leitura { avisos: coletor.consolidar(&inteira), documento }
}

/// Os nomes de macro montados (`\csname nome\endcsname`, `\@namedef{nome}`, `\@nameuse{nome}`) como o
/// comando comum, quando o nome é só de letras; e o `\expandafter` que só servia para montar o nome
/// antes de um `\def`/`\let` sai junto.
/// shortcut: o nome com número ou espaço (`\csname item 2\endcsname`) fica como está; um `\expandafter` que
/// expande outra coisa também.
fn nomes_montados(s: &str) -> String {
    if !s.contains("\\csname") && !s.contains("\\Arrobaname") {
        return s.to_string();
    }
    let letras = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphabetic());
    let mut saida = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(p) = resto.find('\\') {
        saida.push_str(&resto[..p]);
        let r = &resto[p..];
        let (nome, n) = comando(r);
        let montado = match nome {
            "csname" => r[n..].find("\\endcsname").map(|f| (r[n..n + f].trim(), n + f + "\\endcsname".len())).filter(|(m, _)| letras(m)).map(|(m, k)| (format!("\\{m}"), k)),
            "Arrobanamedef" | "Arrobanameuse" => grupo(&r[n..]).filter(|(m, _)| letras(m.trim())).map(|(m, k)| (format!("{}\\{}", if nome == "Arrobanamedef" { "\\def" } else { "" }, m.trim()), n + k)),
            _ => None,
        };
        match montado {
            Some((t, k)) => {
                saida.push_str(&t);
                resto = &r[k..];
            }
            None => {
                saida.push_str(&r[..n.max(1)]);
                resto = &r[n.max(1)..];
            }
        }
    }
    saida.push_str(resto);
    // `\expandafter\def\nome` (depois da troca acima): o `\expandafter` não tem mais o que fazer.
    for def in ["def", "gdef", "edef", "xdef", "let", "newcommand", "renewcommand", "providecommand"] {
        saida = saida.replace(&format!("\\expandafter\\{def}\\"), &format!("\\{def}\\"));
    }
    saida
}

fn ler_texto(fonte: &str, coletor: &avisos::Coletor, arquivos: Option<projeto::Arquivos>, reserva: &[featherdocs_core::modelo::Fonte]) -> Documento {
    let limpo = nomes_montados(&projeto::arroba_entre_makeat(&sem_comentarios(fonte))).replace("\\resizebox*", "\\resizebox");
    let (preambulo, corpo) = separar(&limpo);
    pacotes::avisar_preambulo(preambulo, coletor);
    let (legenda_negrito, separador_legenda) = legenda_do_preambulo(preambulo, coletor);
    let (cores, macros) = extrair_definicoes(&limpo);
    let mut doc = Documento::vazio();
    doc.extras.composicao_tex = true;
    // O `\titulo`/`\autor` do `abntex2` também são o título e o autor do documento.
    // A quebra de linha do `\\` (no título da capa) é um espaço nas propriedades.
    let numa_linha = |t: String| t.replace(featherdocs_core::modelo::QUEBRA_DE_LINHA, " ");
    doc.meta.titulo = argumento_de(preambulo, "\\title", &cores).or_else(|| argumento_de(preambulo, "\\titulo", &cores)).or_else(|| argumento_de(corpo, "\\title", &cores)).map(numa_linha).unwrap_or_default();
    doc.meta.autor = argumento_de(preambulo, "\\author", &cores).or_else(|| argumento_de(preambulo, "\\autor", &cores)).or_else(|| argumento_de(corpo, "\\author", &cores)).map(numa_linha).unwrap_or_default();
    // O preâmbulo passa pela expansão antes do corpo, na ordem: o que ele faz (`\participante{…}` enchendo
    // uma lista) vale no texto. Só o corpo fica.
    const INICIO_DO_CORPO: &str = "\u{E000}corpo\u{E000}";
    let junto = expandir_macros(format!("{preambulo}{INICIO_DO_CORPO}{corpo}"), &macros);
    let corpo_expandido = junto.split_once(INICIO_DO_CORPO).map_or(junto.clone(), |(_, c)| c.to_string());
    let corpo_expandido = if avisos::classe_do_preambulo(preambulo).as_deref() == Some("exam") { exam::reescrever(&corpo_expandido, preambulo, Classe::do_preambulo(preambulo)) } else { corpo_expandido };
    let corpo_expandido = pacotes::tabulary(&pacotes::hangparas(&pacotes::alltt(&pacotes::scshape(&pacotes::tabbing(&pacotes::paralist(&pacotes::nomenclatura(&pacotes::lista_de_siglas(&notas_por_rotulo(&notas_separadas(&bibliografia_manual(&corpo_expandido, preambulo))), &limpo))))))));
    // Para contar títulos, rótulos e capítulos: sem o código de exemplo (o `\\section` dentro de `verbatim`).
    let estrutura = sem_literais(&corpo_expandido);
    // As fontes antes do texto: o `\citeauthor`/`\citeyear` escrevem o autor e o ano delas.
    fontes_do_documento(&mut doc, &limpo, preambulo, arquivos, coletor, reserva);
    let fontes = autor_e_ano_das_fontes(&doc);
    let classe = Classe::do_preambulo(preambulo);
    configurar_pagina(&mut doc, preambulo);
    cabecalho_e_rodape(&mut doc, preambulo, corpo, &cores, &macros, classe);
    capa_sem_cabecalho(&mut doc, &corpo_expandido);
    extras_da_pagina(&mut doc, preambulo, corpo, &cores);
    let colunas = colunas_do_documento(preambulo, &corpo_expandido);
    doc.extras.documento.colunas = colunas.0;
    let (itemsep, cor_marcador) = listas_do_preambulo(preambulo, &cores, classe);
    let teoremas = pacotes::teoremas_do_preambulo(preambulo);
    let (rotulos, numeros_teoremas) = numeros_dos_rotulos(&estrutura, &teoremas);
    let ctx = Ctx {
        separador_legenda,
        multicols_no_corpo: colunas.1,
        capitulo: estrutura.contains("\\chapter"),
        titulo: doc.meta.titulo.clone(),
        autor: doc.meta.autor.clone(),
        classe,
        // O `\parskip` do LaTeX é 0 (só estica para encher a página); o pacote `parskip` põe meia linha.
        parskip: comprimento_definido(preambulo, "\\parskip", classe).or(Some(if preambulo.contains("{parskip}") { 0.6 * classe.tamanhos[4] } else { 0.0 })),
        itemsep,
        cor_marcador,
        cores,
        // O LaTeX justifica o texto por padrão; `\raggedright` no preâmbulo (ou `ragged2e`) tira.
        fontes: std::rc::Rc::new(fontes),
        rotulos: std::rc::Rc::new(rotulos),
        nomes_rotulos: std::rc::Rc::new(nomes_dos_rotulos(&estrutura)),
        siglas: std::rc::Rc::new(pacotes::siglas(&limpo)),
        teoremas: std::rc::Rc::new(teoremas),
        numeros_teoremas: std::rc::Rc::new(std::cell::RefCell::new(numeros_teoremas)),
        caixas: std::rc::Rc::new(pacotes::caixas_do_preambulo(preambulo)),
        listas_novas: std::rc::Rc::new(listas_novas(preambulo)),
        // O `listings` do pdfLaTeX não aceita letra acentuada sem `literate` (no XeLaTeX/LuaLaTeX, sim).
        estilos_lst: std::rc::Rc::new(estilos_lst(preambulo)),
        tikz: std::rc::Rc::new(tikz::definicoes(preambulo)),
        tipos_de_coluna: std::rc::Rc::new(tipos_de_coluna(preambulo)),
        rotulos_do_preambulo: rotulos_do_preambulo(preambulo),
        estilo_url: preambulo.rfind("\\urlstyle").and_then(|i| grupo(&preambulo[i + 9..])).map_or(String::new(), |(g, _)| g.trim().to_string()),
        listings_utf8: ["literate", "inputencoding", "listingsutf8", "fontspec"].iter().any(|c| preambulo.contains(c)),
        ponto_decimal: ponto_decimal(preambulo),
        idioma: idioma_do_preambulo(preambulo).map_or(String::new(), |f| f.nome().to_string()),
        tabulacao: preambulo.find("tabsize=").and_then(|p| preambulo[p + 8..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).filter(|t| *t > 0).unwrap_or(8),
        // As macros do texto (`\title{\hmwkClass}`) abertas: o `\maketitle` compõe depois da expansão do corpo.
        titulo_fonte: fonte_do_argumento(preambulo, "\\title").or_else(|| fonte_do_argumento(corpo, "\\title")).map_or_else(String::new, |t| expandir_macros(t.to_string(), &macros)),
        autor_fonte: fonte_do_argumento(preambulo, "\\author").or_else(|| fonte_do_argumento(corpo, "\\author")).map_or_else(String::new, |t| expandir_macros(t.to_string(), &macros)),
        // O `\subtitle` (beamer, KOMA) e o `\institute` (beamer) também vão na capa.
        subtitulo_fonte: fonte_do_argumento(preambulo, "\\subtitle").map_or_else(String::new, |t| expandir_macros(t.to_string(), &macros)),
        instituicao_fonte: fonte_do_argumento(preambulo, "\\institute").map_or_else(String::new, |t| expandir_macros(t.to_string(), &macros)),
        data_fonte: fonte_do_argumento(preambulo, "\\date").or_else(|| fonte_do_argumento(corpo, "\\date")).map(|t| expandir_macros(t.to_string(), &macros)),
        espaco: espaco_do(preambulo),
        largura_util: doc.pagina.largura_util(),
        legenda_negrito,
        estica_tabela: estica_do(preambulo),
        // Só o `\raggedright` solto vale para o documento; dentro de `{…}` é de uma coluna ou de um comando.
        alinhamento: if ["\\raggedright", "\\RaggedRight"].iter().any(|c| fora_de_grupo(preambulo, c)) { Alinhamento::Esquerda } else { Alinhamento::Justificado },
        avisos: coletor.clone(),
        ..Ctx::default()
    };
    let capitulo = ctx.capitulo;
    let formatos = formatos_dos_titulos(preambulo, ctx.classe, &ctx.cores, capitulo);
    let cores_do_documento = ctx.cores.clone();
    let recuo = recuo_de_paragrafo(preambulo, classe);
    let mut topo = Analisador::novo(&corpo_expandido, ctx);
    topo.recuo = recuo;
    let blocos = topo.executar();
    ligar_rotulos(&mut doc, blocos, coletor);
    cores_dos_links(&mut doc, preambulo, &cores_do_documento);
    numerar_como_o_fonte(&mut doc, &estrutura, capitulo);
    apendices_do_abntex2(&mut doc, &estrutura, capitulo);
    idioma_do_documento(&mut doc, preambulo);
    titulos_em_maiusculas(&mut doc, preambulo, capitulo);
    titulos_alinhados(&mut doc, preambulo, capitulo);
    for b in &mut doc.blocos {
        if let Conteudo::Titulo { nivel, .. } = b.conteudo {
            b.latex = formatos[usize::from(nivel.clamp(1, 6))].clone();
        }
    }
    titulos_em_bloco(&mut doc, preambulo, capitulo);
    profundidade_do_sumario(&mut doc, preambulo, capitulo);
    lista_de_referencias_inteira(&mut doc, &corpo_expandido);
    paginas(&mut doc);
    doc
}

/// O acabamento das páginas: as seções sem faixas e as quebras repetidas.
fn paginas(doc: &mut Documento) {
    secoes_sem_faixas(doc);
    sem_quebras_repetidas(doc);
}

/// Como no LaTeX, a quebra logo depois de outra (`\\clearpage\\newpage`) ou no começo do documento não
/// faz página em branco.
fn sem_quebras_repetidas(doc: &mut Documento) {
    let mut antes_quebra = true;
    doc.blocos.retain(|b| {
        let quebra = matches!(b.conteudo, Conteudo::QuebraDePagina);
        let fica = !(quebra && antes_quebra);
        antes_quebra = matches!(b.conteudo, Conteudo::QuebraDePagina | Conteudo::QuebraDeSecao { .. });
        fica
    });
}

/// A seção que a quebra do `\\textual` fecha (a pré-textual) tem o papel do documento e nem cabeçalho nem rodapé.
fn secoes_sem_faixas(doc: &mut Documento) {
    let pagina = doc.pagina;
    for b in doc.blocos.iter_mut().filter(|b| matches!(b.conteudo, Conteudo::QuebraDeSecao { .. }) && b.secao.is_none()) {
        b.secao = Some(Box::new(featherdocs_core::modelo::Secao { pagina, ..Default::default() }));
    }
}

/// `\setcounter{tocdepth}{n}`: o sumário vai até o nível n (0 = capítulo nas classes que o têm).
fn profundidade_do_sumario(doc: &mut Documento, preambulo: &str, capitulo: bool) {
    let Some(n) = preambulo.find("\\setcounter{tocdepth}").and_then(|p| grupo(&preambulo[p + 21..])).and_then(|(g, _)| g.trim().parse::<i8>().ok()) else { return };
    for b in &mut doc.blocos {
        if let Conteudo::Sumario { niveis, lista: 0, .. } = &mut b.conteudo {
            *niveis = u8::try_from((n + i8::from(capitulo)).clamp(1, 6)).unwrap_or(3);
        }
    }
}

/// O preâmbulo troca o marcador ou o número das listas (`\\labelitemi`, `\\setlist{label=…}`)?
fn rotulos_do_preambulo(preambulo: &str) -> bool {
    preambulo.contains("\\labelitem") || preambulo.contains("\\labelenum") || preambulo.match_indices("\\setlist").any(|(i, _)| {
        let r = &preambulo[i + 8..];
        let (alvo, k) = opcional(r).unwrap_or(("", 0));
        (alvo.is_empty() || alvo.contains("itemize") || alvo.contains("enumerate")) && grupo(&r[k..]).is_some_and(|(g, _)| g.contains("label"))
    })
}

/// Os blocos entram no documento com o id de verdade. O bloco com `\label` chega com um id
/// provisório; o `\ref` aponta para `#rotulo:<nome>` e passa a apontar para `#bloco:<id>`.
fn ligar_rotulos(doc: &mut Documento, blocos: Vec<Bloco>, coletor: &avisos::Coletor) {
    let mut destinos: HashMap<String, u64> = HashMap::new();
    for mut b in blocos {
        if b.id & avisos::MARCA_DE_ROTULO != 0 {
            let indice = (b.id & !avisos::MARCA_DE_ROTULO) as usize;
            for nome in coletor.0.borrow().rotulos.get(indice).into_iter().flatten() {
                destinos.entry(nome.clone()).or_insert(doc.proximo_id);
            }
        }
        b.id = doc.proximo_id;
        doc.proximo_id += 1;
        doc.blocos.push(b);
    }
    for b in &mut doc.blocos {
        b.conteudo.cada_trecho_mut(&mut |t| {
            if let Some(nome) = t.link.as_deref().and_then(|l| l.strip_prefix("#rotulo:")) {
                t.link = destinos.get(nome).map(|id| format!("#bloco:{id}"));
            } else if let Some(nome) = t.link.as_deref().and_then(|l| l.strip_prefix("#rotulopagina:")) {
                t.link = destinos.get(nome).map(|id| format!("#ref:{id}:pagina"));
            }
        });
    }
}

/// Do `\captionsetup` só o `font=bf` e o `labelsep` são reproduzidos (o resto vai para o aviso): a
/// legenda em negrito e o separador depois do número.
fn legenda_do_preambulo(preambulo: &str, coletor: &avisos::Coletor) -> (bool, &'static str) {
    let opcoes_legenda: Vec<(String, String)> = preambulo.find("\\captionsetup").and_then(|p| grupo(&preambulo[p + 13..])).map(|(g, _)| opcoes_chave_valor(g)).unwrap_or_default();
    let negrito = opcoes_legenda.iter().any(|(k, v)| k == "font" && v.split(',').any(|x| x.trim() == "bf"));
    if opcoes_legenda.iter().any(|(k, v)| match k.as_str() {
        "font" => v.split(',').any(|x| x.trim() != "bf"),
        "labelsep" => !matches!(v.trim(), "colon" | "period" | "endash"),
        _ => true,
    }) {
        coletor.anotar(TipoDeAviso::SemEfeito, "\\captionsetup");
    }
    let separador = match opcoes_legenda.iter().find(|(k, _)| k == "labelsep").map(|(_, v)| v.trim()) {
        Some("colon") => ":",
        Some("period") => ".",
        Some(_) => "",
        None if matches!(avisos::classe_do_preambulo(preambulo).as_deref(), Some("article" | "report" | "book") | None) => ":",
        None => "",
    };
    (negrito, separador)
}

/// Chave → (autores, ano, autores no texto) de cada fonte, como o `\citeauthor`/`\citeyear` e o
/// `\citeauthoronline` do `abntex2cite` (sem maiúsculas) os escrevem.
fn autor_e_ano_das_fontes(doc: &Documento) -> HashMap<String, (String, String, String)> {
    // Na ABNT (`abntex2cite`) o `\citeauthor` sai em maiúsculas: "OLIVEIRA (2020)".
    let maiusculas = doc.bibliografia.estilo == EstiloDeCitacao::Abnt;
    doc.bibliografia
        .fontes
        .iter()
        .map(|f| {
            let a = autores_no_texto(&f.autores, if maiusculas { "; " } else { " e " });
            let no_texto = autores_no_texto(&f.autores, " e ");
            (f.chave.clone(), (if maiusculas { a.to_uppercase().replace(" ET AL.", " et al.") } else { a }, f.ano.clone(), no_texto))
        })
        .collect()
}

/// `\nocite{*}` lista todas as fontes. O `\citeauthor`/`\citeyear` viram texto (sem a marca de
/// citação), então a lista não as veria: fica a lista toda, só com as fontes que o código cita, como o
/// BibTeX faria.
fn lista_de_referencias_inteira(doc: &mut Documento, corpo: &str) {
    if !corpo.contains("\\nocite{*}") {
        if !(corpo.contains("\\citeauthor") || corpo.contains("\\citeyear")) {
            return;
        }
        let citadas = chaves_no_codigo(corpo);
        doc.bibliografia.fontes.retain(|f| citadas.contains(&f.chave));
    }
    for b in &mut doc.blocos {
        if let Conteudo::Bibliografia { todas } = &mut b.conteudo {
            *todas = true;
        }
    }
}

/// As chaves de todo `\cite…{a,b}` do código (`\cite`, `\citeauthor`, `\citeonline`, `\nocite`…).
fn chaves_no_codigo(corpo: &str) -> std::collections::HashSet<String> {
    let mut v = std::collections::HashSet::new();
    let mut resto = corpo;
    while let Some(i) = [resto.find("\\cite"), resto.find("\\nocite")].into_iter().flatten().min() {
        let depois = &resto[i + 1..];
        let Some(a) = depois.find('{') else { break };
        // Só letras entre o nome e a chave (o `[p. 4]` da página é pulado).
        let nome_ok = depois[..a].split('[').next().is_some_and(|n| n.chars().all(|c| c.is_ascii_alphabetic() || c == '*'));
        let Some(f) = depois[a..].find('}') else { break };
        if nome_ok {
            v.extend(depois[a + 1..a + f].split(',').map(|k| k.trim().to_string()));
        }
        resto = &depois[a + f..];
    }
    v
}

/// As fontes do `filecontents` (o `.bib` dentro do próprio `.tex`) e o estilo do `biblatex` ou do
/// `\bibliographystyle`. Um `.bib` de fora não dá para ler daqui (o leitor só recebe o texto).
/// A bibliografia escrita à mão (`\\begin{thebibliography}{9}` com `\\bibitem{chave}`): o título e a lista
/// numerada [1], [2]…, como o LaTeX compõe; o `\\cite{chave}` dessas chaves vira o número entre colchetes.
/// shortcut: o texto de cada item fica como o autor escreveu (não vira fonte da bibliografia do documento).
/// `\footref{x}` (`footmisc`, `scrextend`): o número da nota que tem o `\label{x}`, sobrescrito (a mesma
/// nota citada de novo). As notas contam em ordem, como o FeatherDocs as numera.
fn notas_por_rotulo(corpo: &str) -> String {
    if !corpo.contains("\\footref") {
        return corpo.to_string();
    }
    let mut numeros = HashMap::new();
    for (n, (p, _)) in corpo.match_indices("\\footnote").filter(|(p, _)| !corpo[p + 9..].starts_with(char::is_alphabetic)).enumerate() {
        let r = &corpo[p + 9..];
        let r = opcional(r).filter(|_| r.starts_with('[')).map_or(r, |(_, k)| &r[k..]);
        let Some((nota, _)) = grupo(r) else { continue };
        if let Some((rotulo, _)) = nota.find("\\label").and_then(|l| grupo(&nota[l + 6..])) {
            numeros.insert(rotulo.trim().to_string(), n + 1);
        }
    }
    let mut saida = String::with_capacity(corpo.len());
    let mut resto = corpo;
    while let Some(p) = resto.find("\\footref") {
        saida.push_str(&resto[..p]);
        let depois = &resto[p + 8..];
        match grupo(depois).and_then(|(g, k)| numeros.get(g.trim()).map(|n| (n, k))) {
            Some((n, k)) => {
                saida.push_str(&format!("\\textsuperscript{{{n}}}"));
                resto = &depois[k..];
            }
            None => {
                saida.push_str("\\footref");
                resto = depois;
            }
        }
    }
    saida + resto
}

/// `\footnotemark` … `\footnotetext{…}` (a nota dentro da tabela ou do título, com o texto depois):
/// cada `\footnotetext` vira a nota no lugar do `\footnotemark` mais antigo ainda sem texto.
/// shortcut: o número dado (`\footnotemark[3]`) não é seguido; a nota continua a contagem.
fn notas_separadas(corpo: &str) -> String {
    let achar = |nome: &str| -> Vec<(usize, usize, Option<String>)> {
        corpo.match_indices(nome).filter(|(p, _)| !corpo[p + nome.len()..].starts_with(char::is_alphabetic)).map(|(p, _)| {
            let mut fim = p + nome.len();
            if corpo[fim..].starts_with('[') {
                fim += opcional(&corpo[fim..]).map_or(0, |o| o.1);
            }
            let texto = (nome == "\\footnotetext").then(|| grupo(&corpo[fim..]).map(|(g, k)| (g.to_string(), k))).flatten();
            let k = texto.as_ref().map_or(0, |t| t.1);
            (p, fim + k, texto.map(|t| t.0))
        }).collect()
    };
    let marcas = achar("\\footnotemark");
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut livres = marcas.iter().peekable();
    let mut pendentes = std::collections::VecDeque::new();
    for (p, fim, texto) in achar("\\footnotetext") {
        let Some(texto) = texto else { continue };
        while let Some(m) = livres.next_if(|m| m.0 < p) {
            pendentes.push_back(m);
        }
        if let Some(m) = pendentes.pop_front() {
            trocas.push((m.0, m.1, format!("\\footnote{{{texto}}}")));
            trocas.push((p, fim, String::new()));
        }
    }
    if trocas.is_empty() {
        return corpo.to_string();
    }
    trocas.sort_by_key(|t| t.0);
    let mut saida = String::with_capacity(corpo.len());
    let mut i = 0;
    for (p, fim, novo) in trocas {
        saida.push_str(&corpo[i..p]);
        saida.push_str(&novo);
        i = fim;
    }
    saida.push_str(&corpo[i..]);
    saida
}

fn bibliografia_manual(corpo: &str, preambulo: &str) -> String {
    let Some(ini) = corpo.find("\\begin{thebibliography}") else { return corpo.to_string() };
    let Some(fim) = corpo[ini..].find("\\end{thebibliography}").map(|f| ini + f) else { return corpo.to_string() };
    let dentro = &corpo[ini + "\\begin{thebibliography}".len()..fim];
    let dentro = grupo(dentro).map_or(dentro, |(_, k)| &dentro[k..]);
    // Os itens na ordem: o número (ou o rótulo do `\\bibitem[rótulo]{chave}`) de cada chave.
    let mut rotulos: HashMap<String, String> = HashMap::new();
    let mut itens = String::new();
    let mut resto = dentro;
    while let Some(p) = resto.find("\\bibitem") {
        itens.push_str(&resto[..p]);
        let depois = &resto[p + 8..];
        let (rotulo, o) = opcional(depois).map_or((None, 0), |(r, k)| (Some(r.trim().to_string()), k));
        let Some((chave, g)) = grupo(&depois[o..]) else {
            itens.push_str("\\item ");
            resto = depois;
            continue;
        };
        let n = rotulos.len() + 1;
        itens.push_str(&rotulo.as_ref().map_or_else(|| "\\item ".to_string(), |r| format!("\\item[[{r}]] ")));
        rotulos.insert(chave.trim().to_string(), rotulo.unwrap_or_else(|| n.to_string()));
        resto = &depois[o + g..];
    }
    itens.push_str(resto);
    let p = preambulo.to_lowercase();
    let livro = p.contains("{book}") || p.contains("{report}");
    let titulo = match (["brazil", "portug"].iter().any(|l| p.contains(l)), p.contains("spanish"), livro) {
        (true, ..) => "Referências",
        (_, true, true) => "Bibliografía",
        (_, true, false) => "Referencias",
        (.., true) => "Bibliography",
        _ => "References",
    };
    let lista = format!("\\section*{{{titulo}}}\\begin{{enumerate}}[label={{[\\arabic*]}}]{}\\end{{enumerate}}", itens.replace("\\newblock", " "));
    let mut saida = format!("{}{lista}{}", &corpo[..ini], &corpo[fim + "\\end{thebibliography}".len()..]);
    // `\\cite{a,b}` com todas as chaves na lista: [1, 2].
    for cmd in ["\\cite{", "\\citep{"] {
        let mut feito = String::with_capacity(saida.len());
        let mut r = saida.as_str();
        while let Some(i) = r.find(cmd) {
            let Some((chaves, g)) = grupo(&r[i + cmd.len() - 1..]) else { break };
            let nums: Option<Vec<&str>> = chaves.split(',').map(|c| rotulos.get(c.trim()).map(String::as_str)).collect();
            feito.push_str(&r[..i]);
            match nums {
                Some(n) => feito.push_str(&format!("[{}]", n.join(", "))),
                None => feito.push_str(&r[i..i + cmd.len() - 1 + g]),
            }
            r = &r[i + cmd.len() - 1 + g..];
        }
        feito.push_str(r);
        saida = feito;
    }
    saida
}

fn ler_fontes(doc: &mut Documento, fonte: &str, preambulo: &str) {
    for abre in ["\\begin{filecontents*}", "\\begin{filecontents}"] {
        if let Some(i) = fonte.find(abre) {
            let depois = &fonte[i + abre.len()..];
            let fim = depois.find("\\end{filecontents").unwrap_or(depois.len());
            doc.bibliografia.fontes.extend(crate::bib::ler(&depois[..fim]));
        }
    }
    let p = preambulo.to_lowercase();
    let estilo = if p.contains("biblatex-chicago") || p.contains("style=chicago") {
        Some(EstiloDeCitacao::Chicago)
    } else if p.contains("style=abnt") || p.contains("abntex2") {
        Some(EstiloDeCitacao::Abnt)
    } else if p.contains("style=apa") || p.contains("{apalike}") || p.contains("{apa}") {
        Some(EstiloDeCitacao::Apa)
    } else if p.contains("style=ieee") || p.contains("{ieeetr}") || p.contains("{ieeetran}") {
        Some(EstiloDeCitacao::Ieee)
    } else if p.contains("style=vancouver") || p.contains("{vancouver}") || p.contains("{unsrt}") {
        Some(EstiloDeCitacao::Vancouver)
    } else {
        None
    };
    if let Some(e) = estilo {
        doc.bibliografia.estilo = e;
    }
    doc.bibliografia.sem_sl_sn = p.contains("noslsn");
}

/// `\section{…}` numera e `\section*{…}` não: com alguma divisão sem estrela, a numeração dos títulos
/// liga (de capítulos, se há `\chapter`) e os títulos com estrela ficam fora dela. As divisões do fonte
/// e os títulos do documento saem na mesma ordem.
/// Os comandos que viram um título: as divisões e o `\part`.
fn e_titulo_do_fonte(nome: &str) -> bool {
    nome == "part" || DIVISOES.iter().any(|d| d.0 == nome)
}

/// Os apêndices e anexos do `abntex2` (`apendicesenv`, `anexosenv`, `\apendices`, `\anexos`): cada capítulo
/// sai como no PDF, "APÊNDICE A – Título", no meio da linha e sem o número do motor.
/// shortcut: o rótulo fica escrito no título; um apêndice novo inserido depois não renumera os outros.
fn apendices_do_abntex2(doc: &mut Documento, corpo: &str, capitulo: bool) {
    let topo = if capitulo { "chapter" } else { "section" };
    let (mut modo, mut conta, mut k) = (None, 0, 0);
    let mut rotulos: HashMap<usize, String> = HashMap::new();
    for (i, _) in corpo.match_indices('\\') {
        let (nome, n) = comando(&corpo[i..]);
        let ambiente = grupo(&corpo[i + n..]).map(|(g, _)| g.trim());
        match (nome, ambiente) {
            ("begin", Some("apendicesenv")) | ("apendices", _) => (modo, conta) = (Some("APÊNDICE"), 0),
            ("begin", Some("anexosenv")) | ("anexos", _) => (modo, conta) = (Some("ANEXO"), 0),
            ("end", Some("apendicesenv" | "anexosenv")) => modo = None,
            _ if e_titulo_do_fonte(nome) => {
                if let Some(m) = modo.filter(|_| nome == topo && !corpo[i..i + n].ends_with('*')) {
                    conta += 1;
                    rotulos.insert(k, format!("{m} {} – ", featherdocs_core::paginacao::letra(conta)));
                }
                k += 1;
            }
            _ => {}
        }
    }
    let titulos = doc.blocos.iter_mut().filter(|b| matches!(b.conteudo, Conteudo::Titulo { .. }));
    for (k, b) in titulos.enumerate() {
        let (Some(rotulo), Conteudo::Titulo { texto, .. }) = (rotulos.get(&k), &mut b.conteudo) else { continue };
        let primeiro = texto.first().cloned().unwrap_or_default();
        texto.insert(0, Trecho { texto: rotulo.clone(), link: None, marca: None, ..primeiro });
        b.atrib.sem_numero = true;
        b.atrib.alinhamento = Alinhamento::Centro;
    }
}

fn numerar_como_o_fonte(doc: &mut Documento, corpo: &str, capitulo: bool) {
    let estrelas: Vec<bool> = corpo
        .match_indices('\\')
        .filter_map(|(i, _)| {
            let (nome, n) = comando(&corpo[i..]);
            // O título que o `\printbibliography[title=…]` escreve não tem número.
            if nome == "printbibliography" {
                return opcional(&corpo[i + n..]).and_then(|(o, _)| titulo_da_bibliografia(o)).map(|_| true);
            }
            if nome == "part" {
                return Some(true);
            }
            DIVISOES.iter().any(|d| d.0 == nome).then(|| corpo[i..i + n].ends_with('*'))
        })
        .collect();
    if estrelas.iter().all(|e| *e) {
        return;
    }
    doc.estilos.numeracao = if capitulo { Numeracao::Capitulo } else { Numeracao::Decimal };
    // O `\appendix`: o primeiro título depois dele marca onde as letras começam.
    let e_divisao = |i: usize| e_titulo_do_fonte(comando(&corpo[i..]).0);
    let apendice = corpo.match_indices('\\').find(|(i, _)| comando(&corpo[*i..]).0 == "appendix").map(|(p, _)| corpo[..p].match_indices('\\').filter(|(i, _)| e_divisao(*i)).count());
    let titulos = doc.blocos.iter_mut().filter(|b| matches!(b.conteudo, Conteudo::Titulo { .. }));
    for (k, (b, estrela)) in titulos.zip(estrelas).enumerate() {
        b.atrib.sem_numero = estrela;
        b.atrib.apendice = Some(k) == apendice;
    }
}

/// As colunas do documento: 2 com `\documentclass[twocolumn]`; `n` quando um `\begin{multicols}{n}`
/// envolve o corpo todo (depois do `\maketitle`), e aí o `bool` diz que foi pelo `multicols`.
fn colunas_do_documento(preambulo: &str, corpo: &str) -> (u8, bool) {
    let corpo = corpo.trim();
    let corpo = corpo.strip_prefix("\\maketitle").unwrap_or(corpo).trim_start();
    for nome in ["multicols*", "multicols"] {
        let (abre, fecha) = (format!("\\begin{{{nome}}}"), format!("\\end{{{nome}}}"));
        if let Some(resto) = corpo.strip_prefix(&abre) {
            let n = grupo(resto).and_then(|(g, _)| g.trim().parse::<u8>().ok()).filter(|n| (2..=4).contains(n));
            if let (Some(n), true, 1) = (n, corpo.ends_with(&fecha), corpo.matches("\\begin{multicols").count()) {
                return (n, true);
            }
        }
    }
    let opcoes = preambulo.find("\\documentclass").and_then(|i| opcional(&preambulo[i + 14..])).map_or("", |(o, _)| o);
    (if opcoes.split(',').any(|o| o.trim() == "twocolumn") { 2 } else { 0 }, false)
}

/// Um comprimento do TeX em pontos (`8pt`, `13mm`, `1.4em`, `-2pt`); `None` se não é um.
fn dimensao(s: &str, classe: Classe) -> Option<f32> {
    let s = s.trim();
    let fim = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == ',')).unwrap_or(s.len());
    let n: f32 = s[..fim].replace(',', ".").parse().ok()?;
    let corpo = if classe.corpo > 0.0 { classe.corpo } else { 10.0 };
    let unidade = s[fim..].trim_start();
    let fator = match unidade.get(..2).unwrap_or(unidade) {
        "pt" | "bp" | "" => 1.0,
        "mm" => 72.0 / 25.4,
        "cm" => 72.0 / 2.54,
        "in" => 72.0,
        "em" => corpo,
        "ex" => corpo * 0.43,
        "pc" => 12.0,
        _ => return None,
    };
    Some(n * fator)
}

/// `\setlength{\nome}{valor}` no preâmbulo.
fn comprimento_definido(preambulo: &str, nome: &str, classe: Classe) -> Option<f32> {
    let mut resto = preambulo;
    let mut achado = None;
    while let Some(i) = resto.find("\\setlength") {
        resto = &resto[i + 10..];
        if let Some((alvo, k)) = grupo(resto) {
            if alvo.trim() == nome {
                achado = grupo(&resto[k..]).and_then(|(v, _)| dimensao(v, classe));
            }
        }
    }
    achado
}

/// O `\parindent` (15, 17 ou 18 pt conforme o corpo da classe; 1,3 cm no abnTeX2; 0 com o pacote
/// `parskip`) e se o primeiro parágrafo depois de um título recua também (`indentfirst`, abnTeX2).
fn recuo_de_paragrafo(preambulo: &str, classe: Classe) -> (f32, bool) {
    let abntex = avisos::classe_do_preambulo(preambulo).is_some_and(|c| c.starts_with("abntex2"));
    let padrao = if abntex {
        1.3 * 72.0 / 2.54
    } else if preambulo.contains("{parskip}") {
        0.0
    } else {
        match classe.tamanhos[4] as u32 {
            12 => 18.0,
            10 if classe.tamanhos[4] > 10.5 => 17.0,
            _ => 15.0,
        }
    };
    (comprimento_definido(preambulo, "\\parindent", classe).unwrap_or(padrao), abntex || preambulo.contains("indentfirst"))
}

/// O argumento de `\comando[opções]{argumento}` (a última vez que aparece), pulando as opções.
fn fonte_do_argumento_opcional<'a>(texto: &'a str, comando: &str) -> Option<&'a str> {
    let i = texto.rfind(comando)?;
    let resto = &texto[i + comando.len()..];
    let o = opcional(resto).map_or(0, |(_, k)| k);
    grupo(&resto[o..]).map(|(g, _)| g.trim())
}

/// As opções `chave=valor` de um `[…]` ou `{…}`.
fn opcoes_chave_valor(s: &str) -> Vec<(String, String)> {
    let mut saida = Vec::new();
    let (mut prof, mut atual) = (0, String::new());
    for c in s.chars().chain(std::iter::once(',')) {
        match c {
            '{' => prof += 1,
            '}' => prof -= 1,
            ',' if prof == 0 => {
                let (k, v) = atual.split_once('=').unwrap_or((atual.as_str(), ""));
                saida.push((k.trim().to_string(), v.trim().to_string()));
                atual.clear();
                continue;
            }
            _ => {}
        }
        atual.push(c);
    }
    saida
}

/// Papel e margens (`geometry`, `a4paper`/`letterpaper`) e o estilo de página (`\pagestyle{empty}`).
fn configurar_pagina(doc: &mut Documento, preambulo: &str) {
    let classe = Classe::do_preambulo(preambulo);
    let mut opcoes = Vec::new();
    if let Some(i) = preambulo.find("\\documentclass") {
        opcoes.extend(opcional(&preambulo[i + 14..]).map(|(o, _)| opcoes_chave_valor(o)).unwrap_or_default());
    }
    for (marca, abre) in [("{geometry}", None), ("\\geometry", Some('{'))] {
        let Some(i) = preambulo.find(marca) else { continue };
        let texto = match abre {
            Some(_) => grupo(&preambulo[i + marca.len()..]).map(|(g, _)| g),
            // `\usepackage[opções]{geometry}`: as opções vêm antes do nome.
            None => preambulo[..i].rfind('[').map(|a| &preambulo[a + 1..preambulo[..i].rfind(']').unwrap_or(a + 1).max(a + 1)]),
        };
        opcoes.extend(texto.map(opcoes_chave_valor).unwrap_or_default());
    }
    let p = &mut doc.pagina;
    // A abnTeX2 já vem com as margens da ABNT: 3 cm em cima e à esquerda, 2 cm embaixo e à direita.
    if avisos::classe_do_preambulo(preambulo).as_deref() == Some("abntex2") {
        let (tres, dois) = (3.0 / 2.54 * 72.0, 2.0 / 2.54 * 72.0);
        (p.margem_sup, p.margem_esq, p.margem_inf, p.margem_dir) = (tres, tres, dois, dois);
    }
    let mut deitado = false;
    for (k, v) in opcoes {
        let d = || dimensao(&v, classe);
        match k.as_str() {
            "a4paper" => (p.largura, p.altura) = (595.28, 841.89),
            "letterpaper" => (p.largura, p.altura) = (612.0, 792.0),
            "paperwidth" => p.largura = d().unwrap_or(p.largura),
            "paperheight" => p.altura = d().unwrap_or(p.altura),
            "landscape" => deitado = true,
            "top" | "tmargin" => p.margem_sup = d().unwrap_or(p.margem_sup),
            "bottom" | "bmargin" => p.margem_inf = d().unwrap_or(p.margem_inf),
            "left" | "lmargin" | "inner" => p.margem_esq = d().unwrap_or(p.margem_esq),
            "right" | "rmargin" | "outer" => p.margem_dir = d().unwrap_or(p.margem_dir),
            "margin" => {
                if let Some(m) = d() {
                    (p.margem_sup, p.margem_inf, p.margem_esq, p.margem_dir) = (m, m, m, m);
                }
            }
            "hmargin" => {
                if let Some(m) = d() {
                    (p.margem_esq, p.margem_dir) = (m, m);
                }
            }
            "vmargin" => {
                if let Some(m) = d() {
                    (p.margem_sup, p.margem_inf) = (m, m);
                }
            }
            _ => {}
        }
    }
    if deitado && p.largura < p.altura {
        (p.largura, p.altura) = (p.altura, p.largura);
    }
    let estilo = preambulo.find("\\pagestyle").and_then(|i| grupo(&preambulo[i + 10..])).map(|(g, _)| g.trim().to_string());
    if matches!(estilo.as_deref(), Some("empty")) {
        doc.extras.cabecalho = Faixas::default();
        doc.extras.rodape = Faixas::default();
    }
}

/// O resto do que vale para a página: cor do papel (`\pagecolor`), marca d'água (`draftwatermark`),
/// números de linha (`lineno`), capa sem cabeçalho (`\thispagestyle{empty}` no começo), o texto
/// no meio ou embaixo da página (`\vspace*{\fill}`) e a forma do número das notas.
fn extras_da_pagina(doc: &mut Documento, preambulo: &str, corpo: &str, cores: &HashMap<String, u32>) {
    let x = &mut doc.extras;
    let cor_de = |cmd: &str, onde: &str| -> Option<u32> {
        let i = onde.find(cmd)?;
        let depois = &onde[i + cmd.len()..];
        match opcional(depois) {
            Some((m, k)) => parsear_cor(m, grupo(&depois[k..])?.0),
            None => resolver_cor(cores, grupo(depois)?.0),
        }
    };
    let tudo = format!("{preambulo}{corpo}");
    if let Some(c) = cor_de("\\pagecolor", &tudo) {
        x.cor_pagina = c;
    }
    if let Some(i) = tudo.find("\\SetWatermarkText") {
        x.marca = grupo(&tudo[i + "\\SetWatermarkText".len()..]).map(|(g, _)| texto_puro(&inline(g, cores)).trim().to_string()).unwrap_or_default();
        x.marca_cor = cor_de("\\SetWatermarkColor", &tudo).unwrap_or(0);
    }
    if tudo.contains("\\pagewiselinenumbers") {
        x.numerar_linhas = featherdocs_core::modelo::NumeracaoDeLinhas::PorPagina;
    } else if tudo.contains("\\linenumbers") {
        x.numerar_linhas = featherdocs_core::modelo::NumeracaoDeLinhas::Continua;
    }
    // O começo do corpo, depois do que o FeatherDocs escreve antes do texto.
    let mut inicio = corpo.trim_start();
    while let Some((c, r)) = ["\\maketitle", "\\thispagestyle{empty}", "\\linenumbers", "\\pagewiselinenumbers"].iter().find_map(|c| inicio.strip_prefix(c).map(|r| (*c, r))) {
        x.primeira_diferente |= c == "\\thispagestyle{empty}";
        inicio = r.trim_start();
    }
    let fill = "\\vspace*{\\fill}";
    if inicio.starts_with(fill) {
        x.vertical = if corpo.trim_end().ends_with(fill) { Vertical::Centro } else { Vertical::Base };
    }
    for (forma, n) in [("\\alph{footnote}", 1), ("\\roman{footnote}", 2), ("\\fnsymbol{footnote}", 3)] {
        if preambulo.contains(&format!("\\renewcommand{{\\thefootnote}}{{{forma}}}")) {
            x.formato_notas = n;
        }
    }
}

/// O `fancyhdr`: com `\pagestyle{fancy}` (no preâmbulo ou no corpo), o `\fancyhead[R]{…}`, o
/// `\fancyfoot[C]{…}`, o `\lhead{…}`… viram o cabeçalho e o rodapé; `\thepage` é o número da página.
/// Um estilo do `\fancypagestyle{nome}{…}` vale quando o `\pagestyle{nome}` o escolhe, e o do
/// `\thispagestyle{nome}` fica só na primeira página.
fn cabecalho_e_rodape(doc: &mut Documento, preambulo: &str, corpo: &str, cores: &HashMap<String, u32>, macros: &HashMap<String, MacroDef>, classe: Classe) {
    let tudo = format!("{preambulo}{corpo}");
    let definicoes = estilos_do_fancy(&tudo);
    // O `\pagestyle` de dentro de um `\fancypagestyle` não escolhe nada.
    let fora = definicoes.iter().fold(tudo.clone(), |t, (_, def)| t.replace(def.as_str(), ""));
    let memoir = estilos_do_memoir(&tudo);
    // No memoir, sem `\pagestyle`, vale o `headings`.
    let padrao = (!memoir.is_empty()).then(|| "headings".to_string());
    let definicoes = definicoes.into_iter().chain(memoir);
    // O mesmo nome definido de novo (o `.tex` pondo o logo no estilo da classe) soma ao anterior.
    let mut estilos: HashMap<String, String> = HashMap::new();
    for (nome, def) in definicoes {
        estilos.entry(nome).or_default().push_str(&def);
    }
    let estilo = |nome: &str| fora.find(nome).and_then(|i| grupo(&fora[i + nome.len()..])).map(|(g, _)| g.trim().to_string());
    let linha = doc.pagina.largura - doc.pagina.margem_esq - doc.pagina.margem_dir;
    let imagens = imagens_declaradas(&tudo);
    let x = &mut doc.extras;
    match estilo("\\pagestyle").or(padrao).as_deref() {
        Some("empty") => {
            x.cabecalho = Faixas::default();
            x.rodape = Faixas::default();
            return;
        }
        Some(nome) if estilos.contains_key(nome) => {
            (x.cabecalho, x.rodape) = faixas_do_fancy(&estilos[nome], cores, macros, classe, &imagens, linha);
        }
        Some("fancy") => (x.cabecalho, x.rodape) = faixas_do_fancy(&fora, cores, macros, classe, &imagens, linha),
        // Os da classe `exam` (`\\lfoot{…}`, `\\rfoot{…}`): sem fio, a não ser com `\\runningheadrule`.
        Some("headandfoot" | "head" | "foot") => {
            (x.cabecalho, x.rodape) = faixas_do_fancy(&fora, cores, macros, classe, &imagens, linha);
            x.cabecalho.fio = if fora.contains("\\runningheadrule") { 0.4 } else { 0.0 };
        }
        // O `plain` (o padrão): só o número no pé, na letra do texto.
        _ => letra_do_texto(&mut x.rodape, classe),
    }
    if let Some(def) = estilo("\\thispagestyle").and_then(|n| estilos.get(&n)) {
        (x.cabecalho_primeira, x.rodape_primeira) = faixas_do_fancy(def, cores, macros, classe, &imagens, linha);
        x.primeira_diferente = true;
    }
}

/// Os `\fancypagestyle{nome}{definição}`, na ordem do texto.
fn estilos_do_fancy(texto: &str) -> Vec<(String, String)> {
    let mut estilos = Vec::new();
    let mut resto = texto;
    while let Some(i) = resto.find("\\fancypagestyle") {
        resto = &resto[i + "\\fancypagestyle".len()..];
        let Some((nome, k)) = grupo(resto) else { continue };
        let Some((def, j)) = grupo(&resto[k..]) else { continue };
        estilos.push((nome.trim().to_string(), def.to_string()));
        resto = &resto[k + j..];
    }
    estilos
}

/// Os estilos do memoir (`\makepagestyle{nome}`, `\makeoddhead{nome}{esq}{centro}{dir}`,
/// `\makeoddfoot`) escritos como os do `fancyhdr`, na ordem do texto. A página par (`\makeevenhead`)
/// fica de fora: o documento não tem página par diferente.
fn estilos_do_memoir(texto: &str) -> Vec<(String, String)> {
    let mut estilos = Vec::new();
    for (i, _) in texto.match_indices("\\make") {
        let resto = &texto[i + 5..];
        let Some((cmd, r)) = ["pagestyle", "oddhead", "oddfoot"].iter().find_map(|c| resto.strip_prefix(c).map(|r| (*c, r))) else { continue };
        let Some((nome, k)) = grupo(r) else { continue };
        let nome = nome.trim().to_string();
        // Na primeira vez do nome, o estilo começa vazio e sem o fio sob o cabeçalho (o memoir não põe).
        if !estilos.iter().any(|(n, _)| *n == nome) {
            estilos.push((nome.clone(), "\\fancyhf{}\\renewcommand{\\headrulewidth}{0pt}".to_string()));
        }
        if cmd == "pagestyle" {
            continue;
        }
        let mut r = &r[k..];
        let mut campos = String::new();
        let faixa = if cmd == "oddhead" { "\\fancyhead" } else { "\\fancyfoot" };
        for lado in ["L", "C", "R"] {
            let Some((g, k)) = grupo(r) else { break };
            campos.push_str(&format!("{faixa}[{lado}]{{{g}}}"));
            r = &r[k..];
        }
        estilos.push((nome, campos));
    }
    estilos
}

/// O `\pgfdeclareimage[opções]{nome}{arquivo}`: o arquivo e as opções de cada nome.
fn imagens_declaradas(texto: &str) -> HashMap<String, (String, String)> {
    let mut imagens = HashMap::new();
    let mut resto = texto;
    while let Some(i) = resto.find("\\pgfdeclareimage") {
        resto = &resto[i + "\\pgfdeclareimage".len()..];
        let (opcoes, o) = opcional(resto).unwrap_or(("", 0));
        let Some((nome, k)) = grupo(&resto[o..]) else { continue };
        let Some((arquivo, j)) = grupo(&resto[o + k..]) else { continue };
        imagens.insert(nome.trim().to_string(), (arquivo.trim().to_string(), opcoes.to_string()));
        resto = &resto[o + k + j..];
    }
    imagens
}

/// O cabeçalho e o rodapé que os comandos do `fancyhdr` em `texto` montam (o documento todo ou a
/// definição de um `\fancypagestyle`). `linha` é a largura do texto, para o `width=1.27\linewidth`.
fn faixas_do_fancy(texto: &str, cores: &HashMap<String, u32>, macros: &HashMap<String, MacroDef>, classe: Classe, imagens: &HashMap<String, (String, String)>, linha: f32) -> (Faixas, Faixas) {
    // O `fancy` sem nada definido: o número no centro do rodapé.
    let mut cabecalho = Faixas::default();
    let mut rodape = Faixas { centro: "{pagina}".to_string(), ..Faixas::default() };
    if texto.contains("\\fancyhf{}") {
        rodape = Faixas::default();
    }
    // O texto do campo e o tamanho da letra dele (`\begin{tiny}…\end{tiny}`, `{\footnotesize …}`).
    let em_texto = |g: &str| -> (String, Option<f32>) {
        // Os campos passam pelo leitor como caracteres privados: as chaves de `{pagina}` seriam um grupo,
        // e a expansão leria o `\thepage` como contador.
        let mut g = g.replace("\\thepage", "\u{E000}").replace("\\pageref{LastPage}", "\u{E001}").replace("\\numpages", "\u{E001}");
        let mut tamanho = None;
        for nome in DECLARACOES_DE_TAMANHO {
            let antes = g.len();
            g = g.replace(&format!("\\begin{{{nome}}}"), "").replace(&format!("\\end{{{nome}}}"), "");
            let cmd = format!("\\{nome}");
            while let Some(i) = g.match_indices(&cmd).map(|(i, _)| i).find(|&i| !g[i + cmd.len()..].starts_with(|c: char| c.is_alphabetic())) {
                g.replace_range(i..i + cmd.len(), "");
            }
            if g.len() != antes {
                tamanho = classe.tamanho_de(nome).filter(|t| *t > 0.0);
            }
        }
        let g = expandir_macros(g, macros);
        (texto_puro(&inline(&g, cores)).trim().replace('\u{E000}', "{pagina}").replace('\u{E001}', "{total}"), tamanho)
    };
    // `\pgfuseimage{logo}` ou `\includegraphics[width=…]{arquivo}`: o arquivo, a largura e a altura
    // (0 = da proporção da imagem), e o texto sem a imagem.
    let imagem_de = |g: &str| -> Option<(String, f32, f32, String)> {
        // O `\pgfdeclareimage` mede no preâmbulo, onde o `\linewidth` ainda é o da classe (o `geometry`
        // só muda a página no `\begin{document}`): 345, 360 ou 390 pt no corpo 10, 11 ou 12.
        let (arquivo, opcoes, inicio, fim, linha) = if let Some(i) = g.find("\\pgfuseimage") {
            let (nome, k) = grupo(&g[i + 12..])?;
            let (arquivo, opcoes) = imagens.get(nome.trim())?;
            let da_classe = match classe.tamanhos[4] {
                12.0 => 390.0,
                10.95 => 360.0,
                _ => 345.0,
            };
            (arquivo.clone(), opcoes.clone(), i, i + 12 + k, da_classe)
        } else {
            let i = g.find("\\includegraphics")?;
            let depois = &g[i + 16..];
            let (opcoes, o) = opcional(depois).unwrap_or(("", 0));
            let (arquivo, k) = grupo(&depois[o..])?;
            (arquivo.trim().to_string(), opcoes.to_string(), i, i + 16 + o + k, linha)
        };
        let medida = |chave: &str| {
            opcoes_chave_valor(&opcoes).into_iter().find(|(k, _)| k == chave).map_or(0.0, |(_, v)| {
                let v = v.trim();
                ["\\linewidth", "\\textwidth", "\\columnwidth"].iter().find_map(|l| v.strip_suffix(l)).map_or_else(|| dimensao(v, classe).unwrap_or(0.0), |f| f.trim().parse::<f32>().unwrap_or(1.0) * linha)
            })
        };
        Some((arquivo, medida("width"), medida("height"), format!("{}{}", &g[..inicio], &g[fim..])))
    };
    let (mut tamanho_cabecalho, mut tamanho_rodape) = (None, None);
    for (cmd, no_rodape, lados) in [("\\fancyhead", false, ""), ("\\fancyfoot", true, ""), ("\\lhead", false, "L"), ("\\chead", false, "C"), ("\\rhead", false, "R"), ("\\lfoot", true, "L"), ("\\cfoot", true, "C"), ("\\rfoot", true, "R")] {
        let mut resto = texto;
        while let Some(i) = resto.find(cmd) {
            let mut depois = &resto[i + cmd.len()..];
            if depois.starts_with(|c: char| c.is_alphabetic()) {
                resto = depois;
                continue;
            }
            let mut quais = lados.to_string();
            if let Some((o, k)) = opcional(depois) {
                quais = o.to_uppercase();
                depois = &depois[k..];
            } else if quais.is_empty() {
                quais = "LCR".to_string();
            }
            let Some((g, k)) = grupo(depois) else { break };
            let f = if no_rodape { &mut rodape } else { &mut cabecalho };
            let (t, tamanho) = match imagem_de(g) {
                Some((arquivo, w, h, sem)) => {
                    (f.imagem, f.imagem_largura, f.imagem_altura) = (arquivo, w, h);
                    em_texto(&sem)
                }
                None => em_texto(g),
            };
            if tamanho.is_some() {
                *(if no_rodape { &mut tamanho_rodape } else { &mut tamanho_cabecalho }) = tamanho;
            }
            // `[LE,RO]`: só o lado (o documento não tem página par diferente).
            for lado in quais.chars() {
                match lado {
                    'L' => f.esquerda = t.clone(),
                    'C' => f.centro = t.clone(),
                    'R' => f.direita = t.clone(),
                    _ => {}
                }
            }
            resto = &depois[k..];
        }
    }
    // Como o `fancyhdr` desenha: a letra do texto, em preto, e o fio de 0,4 pt sob o cabeçalho
    // (o do rodapé é 0) que o `\renewcommand{\headrulewidth}` muda.
    let fio = |nome: &str, padrao: f32| {
        let chave = format!("\\renewcommand{{\\{nome}}}");
        texto.rfind(&chave).and_then(|i| grupo(&texto[i + chave.len()..])).and_then(|(g, _)| dimensao(g, classe)).unwrap_or(padrao)
    };
    for (f, nome, padrao, tamanho) in [(&mut cabecalho, "headrulewidth", 0.4, tamanho_cabecalho), (&mut rodape, "footrulewidth", 0.0, tamanho_rodape)] {
        f.fio = fio(nome, padrao);
        letra_do_texto(f, classe);
        // shortcut: um tamanho só por faixa (o último campo com tamanho), os três lados juntos.
        f.tamanho = tamanho.unwrap_or(f.tamanho);
    }
    (cabecalho, rodape)
}

/// A faixa na letra do corpo do texto, em preto (o cabeçalho e o rodapé do LaTeX).
fn letra_do_texto(f: &mut Faixas, classe: Classe) {
    f.estilo = classe.familia;
    f.tamanho = if classe.corpo > 0.0 { classe.corpo } else { 10.0 };
    f.cor = 0x000000FF;
}

/// O `\setlist[itemize]{…}` do `enumitem`: o espaço entre itens e a cor do marcador (`label=\textcolor{x}{…}`).
/// `\newlist{nome}{enumerate}{n}` e os `\setlist[nome,k]{opções}` dele: numerada e as opções por nível.
/// As listas que a classe `abntex2` define (`abntex2.cls`), antes das do preâmbulo, que podem trocá-las.
const LISTAS_ABNTEX2: &str = "\\newlist{alineas}{enumerate}{2}\\setlist[alineas,1]{label={\\alph*)}}\\setlist[alineas,2]{label={--}}\\newlist{subalineas}{enumerate}{1}\\setlist[subalineas,1]{label={--}}\\newlist{incisos}{enumerate}{1}\\setlist[incisos,1]{label={--}}";

fn listas_novas(preambulo: &str) -> HashMap<String, (bool, Vec<String>)> {
    let preambulo = &format!("{LISTAS_ABNTEX2}{preambulo}");
    let mut listas: HashMap<String, (bool, Vec<String>)> = HashMap::new();
    let mut resto = preambulo.as_str();
    while let Some(i) = resto.find("\\newlist") {
        resto = &resto[i + 8..];
        let Some((nome, k1)) = grupo(resto) else { continue };
        let Some((tipo, k2)) = grupo(&resto[k1..]) else { continue };
        let niveis = grupo(&resto[k1 + k2..]).and_then(|(n, _)| n.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, 9);
        listas.insert(nome.trim().to_string(), (tipo.trim() == "enumerate", vec![String::new(); niveis]));
    }
    let mut resto = preambulo.as_str();
    while let Some(i) = resto.find("\\setlist[") {
        resto = &resto[i + 8..];
        let Some((alvo, k)) = opcional(resto) else { continue };
        let Some((opcoes, _)) = grupo(&resto[k..]) else { continue };
        let (nome, nivel) = alvo.split_once(',').map_or((alvo, None), |(n, k)| (n, k.trim().parse::<usize>().ok()));
        if let Some((_, niveis)) = listas.get_mut(nome.trim()) {
            for (k, o) in niveis.iter_mut().enumerate() {
                if nivel.map_or(true, |n| n == k + 1) {
                    *o = opcoes.to_string();
                }
            }
        }
    }
    listas
}

/// O rótulo curto do pacote `enumerate` (`[(a)]`, `[i.]`, `[{Passo} 1:]`) no formato do `enumitem`: a primeira
/// das letras `1 a A i I` fora de chaves é o contador; o resto (e o que está entre chaves) é texto.
fn rotulo_do_pacote_enumerate(opcao: &str, ordenado: bool) -> String {
    // `[noitemsep]`, `[resume]`, `[nosep,…]` são opções do `enumitem`: o rótulo tem no máximo uma letra fora de chaves.
    let mut fora = 0;
    let letras = opcao.chars().filter(|c| {
        fora += i32::from(*c == '{') - i32::from(*c == '}');
        fora == 0 && c.is_ascii_alphabetic()
    });
    if !ordenado || opcao.contains(['=', ',']) || letras.count() > 1 {
        return String::new();
    }
    let (mut saida, mut prof, mut achou) = (String::new(), 0, false);
    for c in opcao.trim().chars() {
        match c {
            '{' => prof += 1,
            '}' => prof -= 1,
            '1' | 'a' | 'A' | 'i' | 'I' if prof == 0 && !achou => {
                achou = true;
                saida.push_str(match c {
                    '1' => "\\arabic*",
                    'a' => "\\alph*",
                    'A' => "\\Alph*",
                    'i' => "\\roman*",
                    _ => "\\Roman*",
                });
            }
            _ => saida.push(c),
        }
    }
    if achou { saida } else { String::new() }
}

/// O `label=` do `enumitem` como rótulo do FeatherDocs: o tipo de lista e, se não for um dos simples
/// (1. a) I. i.), o modelo de texto para `Bloco::latex` (ver `paginacao::rotulo_do_modelo`). `resume`
/// continua a contagem entre listas.
fn modelo_de_rotulo(rotulo: &str, resume: bool, alinhado: bool) -> (featherdocs_core::modelo::Lista, Option<String>) {
    use featherdocs_core::modelo::Lista;
    let negrito = rotulo.contains("\\textbf") || rotulo.contains("\\bfseries");
    let mut m = rotulo.replace("\\textbf", "").replace("\\bfseries", "");
    for (de, para) in [("\\arabic*", "#1"), ("\\alph*", "#a"), ("\\Alph*", "#A"), ("\\roman*", "#i"), ("\\Roman*", "#I"), ("\\ordcard*", "#o"), ("~", " "), ("\\,", " "), ("\\ ", " ")] {
        m = m.replace(de, para);
    }
    let m: String = m.chars().filter(|c| !matches!(c, '{' | '}')).collect();
    let m = m.trim();
    let lista = if m.contains("#a") || m.contains("#A") {
        Lista::Alfabetica
    } else if m.contains("#I") {
        Lista::Romana
    } else if m.contains("#i") {
        Lista::RomanaMinuscula
    } else if m.contains('#') {
        Lista::Numerica
    } else {
        Lista::Padrao
    };
    // `align=left` põe o rótulo no começo do nível: só o caminho do rótulo de texto faz isso.
    let simples = !alinhado && !negrito && !resume && matches!(m, "#1." | "#a)" | "#I." | "#i.");
    let entende = !m.is_empty() && !m.contains(['\\', '$']);
    let estilo = format!("{}{}{}", if negrito { "b" } else { "" }, if resume { "r" } else { "" }, if alinhado { "" } else { "d" });
    (lista, (entende && !simples).then(|| format!("{estilo}|{m}")))
}

fn listas_do_preambulo(preambulo: &str, cores: &HashMap<String, u32>, classe: Classe) -> ([f32; 2], [u32; 2]) {
    // O vão entre itens é `\itemsep` + `\parsep`: 4 pt + 4 pt no corpo 10, 4,5 + 4,5 no 11, 5 + 5 no 12.
    let corpo = classe.tamanhos[4];
    let padrao = if corpo >= 12.0 { 5.0 } else if corpo > 10.0 { 4.5 } else { 4.0 };
    // [itemize, enumerate]: (itemsep, parsep).
    let mut vaos = [(padrao, padrao); 2];
    // A cor do marcador também é por tipo: `\setlist[itemize]{label=\textcolor{…}}` não pinta o enumerate.
    let mut cor = [0u32; 2];
    for (i, _) in preambulo.match_indices("\\setlist") {
        let resto = &preambulo[i + 8..];
        let alvo = opcional(resto).map(|(o, _)| o.trim().to_string());
        let resto = opcional(resto).map_or(resto, |(_, k)| &resto[k..]);
        let Some((g, _)) = grupo(resto) else { continue };
        for (k, (itemsep, parsep)) in vaos.iter_mut().enumerate() {
            if alvo.as_deref().is_some_and(|a| !a.split(',').any(|a| a.trim() == ["itemize", "enumerate"][k])) {
                continue;
            }
            for (chave, v) in opcoes_chave_valor(g) {
                match chave.as_str() {
                    "itemsep" => *itemsep = dimensao(&v, classe).unwrap_or(*itemsep),
                    "parsep" => *parsep = dimensao(&v, classe).unwrap_or(*parsep),
                    "noitemsep" | "nosep" => (*itemsep, *parsep) = (0.0, 0.0),
                    _ => {}
                }
            }
        }
        for (k, v) in opcoes_chave_valor(g) {
            if k != "label" {
                continue;
            }
            let achada = if let Some(j) = v.find("\\textcolor") {
                grupo(&v[j + 10..]).and_then(|(c, _)| resolver_cor(cores, c)).unwrap_or(0)
            } else if let Some(j) = v.find("\\color") {
                grupo(&v[j + 6..]).and_then(|(c, _)| resolver_cor(cores, c)).unwrap_or(0)
            } else {
                continue;
            };
            for (t, c) in cor.iter_mut().enumerate() {
                if alvo.as_deref().map_or(true, |a| a.split(',').any(|a| a.trim() == ["itemize", "enumerate"][t])) {
                    *c = achada;
                }
            }
        }
    }
    (vaos.map(|(a, b)| a + b), cor)
}

/// Corta o que vem depois de um `%` não escapado, linha a linha.
fn sem_comentarios(fonte: &str) -> String {
    let mut saida = String::with_capacity(fonte.len());
    // Dentro de um código (`lstlisting`, `verbatim`, `minted`) o `%` é texto.
    let mut codigo: Option<&str> = None;
    for linha in fonte.lines() {
        if let Some(fim) = codigo {
            if linha.contains(fim) {
                codigo = None;
            } else {
                saida.push_str(linha);
                saida.push('\n');
                continue;
            }
        } else if let Some(amb) = ["lstlisting", "verbatim", "minted", "Verbatim"].into_iter().find(|a| linha.contains(&format!("\\begin{{{a}}}")) && !linha.contains(&format!("\\end{{{a}}}"))) {
            codigo = Some(match amb {
                "lstlisting" => "\\end{lstlisting}",
                "verbatim" => "\\end{verbatim}",
                "minted" => "\\end{minted}",
                _ => "\\end{Verbatim}",
            });
        }
        let mut anterior = ' ';
        let mut fim = linha.len();
        let mut pular = 0;
        for (i, c) in linha.char_indices() {
            if i < pular {
                continue;
            }
            if c == '%' && anterior != '\\' {
                fim = i;
                break;
            }
            // O `%` dentro de `\verb|…|` é texto.
            if c == '\\' && anterior != '\\' {
                let resto = &linha[i + 1..];
                let nome = resto.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("");
                if let Some(k) = verbatim_na_linha(nome, &resto[nome.len()..]) {
                    pular = i + 1 + nome.len() + k;
                }
                // O `%` no endereço do `\url{…}`/`\href{…}` é parte dele (`%20`), não comentário.
                if matches!(nome, "url" | "href" | "nolinkurl" | "path") {
                    if let Some((_, k)) = grupo(&resto[nome.len()..]) {
                        pular = i + 1 + nome.len() + k;
                    }
                }
            }
            anterior = c;
        }
        saida.push_str(&linha[..fim]);
        saida.push('\n');
    }
    saida
}

/// O tamanho do `*|código|` depois de `\verb`/`\lstinline` (o delimitador é o primeiro caractere,
/// que não pode ser `{` nem espaço; o `\lstinline{…}` é argumento comum).
fn verbatim_na_linha(nome: &str, depois: &str) -> Option<usize> {
    if !matches!(nome, "verb" | "Verb" | "lstinline") {
        return None;
    }
    let d = if nome != "lstinline" { depois.strip_prefix('*').unwrap_or(depois) } else { depois };
    let delim = d.chars().next().filter(|c| !matches!(c, '{' | '[') && !c.is_whitespace() && !c.is_ascii_alphabetic())?;
    let a = delim.len_utf8();
    let f = d[a..].find(delim).filter(|f| !d[a..a + f].contains('\n'))?;
    Some(depois.len() - d.len() + a + f + a)
}

fn separar(src: &str) -> (&str, &str) {
    let Some(ini) = src.find("\\begin{document}") else { return ("", src) };
    let corpo = &src[ini + "\\begin{document}".len()..];
    (&src[..ini], corpo.rfind("\\end{document}").map_or(corpo, |f| &corpo[..f]))
}

/// O argumento `{…}` do primeiro `comando` encontrado, já como texto puro.
fn argumento_de(src: &str, comando: &str, cores: &HashMap<String, u32>) -> Option<String> {
    Some(texto_puro(&inline(fonte_do_argumento(src, comando)?, cores)).trim().to_string())
}

/// As fontes da bibliografia: as do `.tex` (`filecontents`, `thebibliography`), as do `.bib` do projeto
/// e, sem nenhuma, as que o documento já tinha (`reserva`).
fn fontes_do_documento(doc: &mut Documento, limpo: &str, preambulo: &str, arquivos: Option<projeto::Arquivos>, coletor: &avisos::Coletor, reserva: &[featherdocs_core::modelo::Fonte]) {
    ler_fontes(doc, limpo, preambulo);
    if let Some(a) = arquivos {
        projeto::fontes_de_fora(doc, limpo, a, coletor);
    }
    if doc.bibliografia.fontes.is_empty() {
        doc.bibliografia.fontes = reserva.to_vec();
    }
}

/// A capa (`titlepage`) sai sem cabeçalho e sem rodapé.
fn capa_sem_cabecalho(doc: &mut Documento, corpo: &str) {
    if corpo.trim_start().starts_with("\\begin{titlepage}") {
        let x = &mut doc.extras;
        (x.cabecalho_primeira, x.rodape_primeira, x.primeira_diferente) = (Faixas::default(), Faixas::default(), true);
        // E não conta: o `titlepage` volta o contador, a página seguinte é a 1.
        x.pagina_inicial = 0;
    }
}

/// O `output-decimal-marker` do último `\sisetup` do preâmbulo que o diz é o ponto?
/// shortcut: o `\sisetup` no meio do texto não muda o separador; fazer quando aparecer.
fn ponto_decimal(preambulo: &str) -> bool {
    let mut ponto = false;
    for (i, _) in preambulo.match_indices("\\sisetup") {
        let Some((g, _)) = grupo(&preambulo[i + 8..]) else { continue };
        if let Some((_, v)) = opcoes_chave_valor(g).into_iter().rev().find(|(k, _)| k == "output-decimal-marker") {
            ponto = v.trim().trim_matches(['{', '}']).trim() == ".";
        }
    }
    ponto
}

/// O `{…}` do primeiro `comando` inteiro (o `\title`, não o `\titleformat`), como está no código.
fn fonte_do_argumento<'a>(src: &'a str, comando: &str) -> Option<&'a str> {
    let mut i = 0;
    while let Some(p) = src[i..].find(comando) {
        i += p + comando.len();
        if !src[i..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            // `\title[curto]{longo}` (beamer, memoir, KOMA): o longo.
            let r = &src[i..];
            let r = opcional(r).filter(|_| r.trim_start().starts_with('[')).map_or(r, |(_, k)| &r[k..]);
            return grupo(r).map(|(g, _)| g);
        }
    }
    None
}

/// `{…}` no começo de `s` (espaços antes são aceitos): o interior e quantos bytes consumiu.
fn grupo(s: &str) -> Option<(&str, usize)> {
    delimitado(s, '{', '}')
}

/// `[…]` opcional.
fn opcional(s: &str) -> Option<(&str, usize)> {
    delimitado(s, '[', ']')
}

fn delimitado(s: &str, abre: char, fecha: char) -> Option<(&str, usize)> {
    let inicio = s.len() - s.trim_start().len();
    let resto = &s[inicio..];
    if !resto.starts_with(abre) {
        return None;
    }
    let mut prof = 0;
    let mut escapou = false;
    for (i, c) in resto.char_indices() {
        if escapou {
            escapou = false;
        } else if c == '\\' {
            escapou = true;
        } else if c == abre {
            prof += 1;
        } else if c == fecha {
            prof -= 1;
            if prof == 0 {
                return Some((&resto[1..i], inicio + i + 1));
            }
        }
    }
    None
}

/// O nome do comando que começa em `s` (`s` começa com `\`) e o tamanho total, com a barra e o `*`.
fn comando(s: &str) -> (&str, usize) {
    let resto = &s[1..];
    let letras = resto.chars().take_while(char::is_ascii_alphabetic).count();
    if letras == 0 {
        let n = resto.chars().next().map_or(0, char::len_utf8);
        return (&resto[..n], 1 + n);
    }
    let estrela = usize::from(resto[letras..].starts_with('*'));
    (&resto[..letras], 1 + letras + estrela)
}

fn parsear_cor(modelo: &str, espec: &str) -> Option<u32> {
    let mod_limpo = modelo.trim().to_ascii_uppercase();
    let esp = espec.trim();
    if mod_limpo == "HTML" || mod_limpo == "HEX" {
        let hex = esp.trim_start_matches('#');
        if hex.len() == 6 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            return Some((v << 8) | 0xFF);
        }
    } else if modelo.trim() == "rgb" {
        // `rgb` (minúsculo) do `xcolor` vai de 0 a 1; `RGB`, de 0 a 255.
        let partes: Vec<f32> = esp.split(',').filter_map(|p| p.trim().parse::<f32>().ok()).collect();
        if let [r, g, b] = partes[..] {
            let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
            return Some((c(r) << 24) | (c(g) << 16) | (c(b) << 8) | 0xFF);
        }
    } else if mod_limpo == "RGB" {
        let partes: Vec<&str> = esp.split(',').collect();
        if partes.len() == 3 {
            let r = partes[0].trim().parse::<u8>().ok()?;
            let g = partes[1].trim().parse::<u8>().ok()?;
            let b = partes[2].trim().parse::<u8>().ok()?;
            return Some(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 0xFF);
        }
    } else if mod_limpo == "GRAY" {
        let g = esp.parse::<f32>().ok()?;
        let v = (g.clamp(0.0, 1.0) * 255.0) as u8;
        return Some(((v as u32) << 24) | ((v as u32) << 16) | ((v as u32) << 8) | 0xFF);
    }
    None
}

fn resolver_cor(cores: &HashMap<String, u32>, nome: &str) -> Option<u32> {
    let limpo = nome.trim();
    // `xcolor`: `azul!80` = 80% azul e 20% branco; `azul!30!preto` = 30% azul e 70% preto.
    if let Some((a, resto)) = limpo.split_once('!') {
        let (p, b) = resto.split_once('!').unwrap_or((resto, "white"));
        let (ca, cb, p) = (resolver_cor(cores, a)?, resolver_cor(cores, b)?, p.trim().parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0);
        let canal = |c: u32, k: u32| ((c >> k) & 0xFF) as f32;
        let mistura = |k: u32| ((canal(ca, k) * p + canal(cb, k) * (1.0 - p)).round() as u32) << k;
        return Some(mistura(24) | mistura(16) | mistura(8) | 0xFF);
    }
    if let Some(&c) = cores.get(limpo) {
        return Some(c);
    }
    match limpo.to_ascii_lowercase().as_str() {
        "white" | "branco" => Some(0xFFFFFFFF),
        "black" | "preto" => Some(0x000000FF),
        "red" | "vermelho" => Some(0xE03030FF),
        "green" | "verde" => Some(0x20A040FF),
        "blue" | "azul" => Some(0x2060D0FF),
        "magenta" => Some(0xFF00FFFF),
        "cyan" => Some(0x00FFFFFF),
        // Do `dvipsnames` (CMYK → RGB como o `xcolor` converte), os que aparecem em `hypersetup`.
        "navyblue" => Some(0x0F75FFFF),
        "royalblue" => Some(0x0080FFFF),
        "midnightblue" => Some(0x00708FFF),
        "forestgreen" => Some(0x00E000FF),
        "olivegreen" => Some(0x009900FF),
        "maroon" => Some(0xAD0000FF),
        "brickred" => Some(0xB80000FF),
        "darkblue" => Some(0x1A3A5CFF),
        "midblue" => Some(0x2E6DA4FF),
        "lightblue" => Some(0xD6E8F7FF),
        "lightgray" | "lightgrey" => Some(0xF4F6F9FF),
        "gray" | "grey" => Some(0x808080FF),
        // O resto das cores de base do `xcolor` (com os valores RGB dele).
        "yellow" | "amarelo" => Some(0xFFFF00FF),
        "orange" | "laranja" => Some(0xFF8000FF),
        "purple" | "roxo" => Some(0xBF0040FF),
        "brown" | "marrom" => Some(0xBF8040FF),
        "olive" => Some(0x808000FF),
        "teal" => Some(0x008080FF),
        "violet" | "violeta" => Some(0x800080FF),
        "pink" | "rosa" => Some(0xFFBFBFFF),
        "lime" => Some(0xBFFF00FF),
        "darkgray" | "darkgrey" => Some(0x404040FF),
        "graytext" => Some(0x555555FF),
        "darktext" => Some(0x1C1C1CFF),
        _ => {
            let hex = limpo.trim_start_matches('#');
            if hex.len() == 6 {
                if let Ok(v) = u32::from_str_radix(hex, 16) {
                    return Some((v << 8) | 0xFF);
                }
            }
            None
        }
    }
}

fn extrair_definicoes(src: &str) -> (HashMap<String, u32>, HashMap<String, MacroDef>) {
    let mut cores = HashMap::new();
    let mut macros = HashMap::new();
    let mut i = 0;
    // A redefinição feita no corpo vale dali em diante: a expansão a registra quando chega nela.
    let corpo = src.find("\\begin{document}").unwrap_or(src.len());
    while i < src.len() {
        let r = &src[i..];
        if let Some(k) = literal_inteiro(r) {
            i += k;
            continue;
        }
        if i > corpo && r.starts_with("\\renewcommand") {
            i += "\\renewcommand".len();
            continue;
        }
        if r.starts_with("\\definecolor") {
            let mut p = 12;
            if let Some((nome, k1)) = grupo(&r[p..]) {
                p += k1;
                if let Some((modelo, k2)) = grupo(&r[p..]) {
                    p += k2;
                    if let Some((espec, k3)) = grupo(&r[p..]) {
                        if let Some(c) = parsear_cor(modelo, espec) {
                            cores.insert(nome.trim().to_string(), c);
                        }
                        i += p + k3;
                        continue;
                    }
                }
            }
        } else if let Some((nome, args, corpo, k)) = definicao_tex(r) {
            macros.insert(nome.to_string(), MacroDef { args, corpo: corpo.to_string(), ..MacroDef::default() });
            i += k;
            continue;
        } else if let Some(resto) = r.strip_prefix("\\newcounter") {
            // O contador e o pai que o zera (`\newcounter{caso}[section]`), para a expansão.
            if let Some((nome, k)) = grupo(resto) {
                let (pai, o) = opcional(&resto[k..]).unwrap_or(("", 0));
                macros.insert(format!("@contador:{}", nome.trim()), MacroDef { corpo: pai.trim().to_string(), ..MacroDef::default() });
                i += 11 + k + o;
                continue;
            }
            i += 11;
            continue;
        } else if let Some((nome, def, k)) = definicao_tcbox(r) {
            macros.insert(nome, def);
            i += k;
            continue;
        } else if let Some(campo) = ["\\title", "\\author", "\\date"].into_iter().find(|c| r.starts_with(c) && !r[c.len()..].starts_with(char::is_alphabetic)) {
            // O `\@title` que a classe usa no `\maketitle` dela.
            if let Some((g, k)) = grupo(&r[campo.len()..]) {
                macros.insert(format!("Arroba{}", &campo[1..]), MacroDef { corpo: g.to_string(), ..MacroDef::default() });
                i += campo.len() + k;
                continue;
            }
        } else if let Some((chave, def, k)) = definicao_latex(r) {
            // As definições de dentro (o `\newcommand{\atorPrimario}` de um ambiente) valem também.
            for corpo in [Some(&def.corpo), def.fim.as_ref()].into_iter().flatten() {
                let (c, m) = extrair_definicoes(&corpo.replace("##", "#"));
                cores.extend(c);
                for (n, d) in m {
                    macros.entry(n).or_insert(d);
                }
            }
            definir(&mut macros, r, chave, def);
            i += k;
            continue;
        } else if r.starts_with('\\') {
            // Um "setter" usado no preâmbulo (`\subtitle{…}` = `\gdef\@subtitle{#1}`): a definição vale já.
            let (nome, n) = comando(r);
            let setter = macros.get(nome).filter(|m| m.args > 0 && m.fim.is_none() && m.corpo.trim_start().starts_with(['\\']) && definicao_tex(m.corpo.trim_start()).is_some());
            if let Some((corpo, k)) = setter.and_then(|m| argumentos_do_uso(m, &r[n..]).map(|(a, k)| (substituir_argumentos(&m.corpo, &a), k))) {
                if let Some((alvo, args, def, _)) = definicao_tex(corpo.trim_start()) {
                    macros.insert(alvo.to_string(), MacroDef { args, corpo: def.to_string(), ..MacroDef::default() });
                }
                i += n + k;
                continue;
            }
        }
        let c = r.chars().next().unwrap_or(' ');
        i += c.len_utf8();
    }
    (cores, macros)
}

/// `\newtcbox{\nome}[n][padrão]{opções}` do `tcolorbox`: a caixa em linha vira um `\colorbox` com o
/// `colback` (os `n` argumentos ficam nas opções; o texto é o último).
fn definicao_tcbox(r: &str) -> Option<(String, MacroDef, usize)> {
    let mut p = "\\newtcbox".len();
    if !r.starts_with("\\newtcbox") {
        return None;
    }
    let (nome, k) = grupo(&r[p..])?;
    p += k;
    let mut args = 0;
    if let Some((o, k)) = opcional(&r[p..]) {
        args = o.trim().parse::<usize>().unwrap_or(0);
        p += k;
    }
    let mut padroes = vec![None; args + 1];
    if let Some((o, k)) = opcional(&r[p..]) {
        padroes[0] = Some(o.to_string());
        p += k;
    }
    let (opcoes, k) = grupo(&r[p..])?;
    p += k;
    let fundo = opcoes_chave_valor(opcoes).into_iter().find(|(c, _)| c == "colback").map_or("white".to_string(), |(_, v)| v);
    if padroes.iter().all(Option::is_none) {
        padroes.clear();
    }
    let corpo = format!("\\colorbox{{{fundo}}}{{#{}}}", args + 1);
    Some((nome.trim().trim_start_matches('\\').to_string(), MacroDef { args: args + 1, corpo, padroes, fim: None }, p))
}

/// `\def\nome#1#2{corpo}` (e `\let\a\b`, que vira `\a` = `\b`): o nome, quantos argumentos,
/// o corpo e quanto foi lido.
fn definicao_tex(r: &str) -> Option<(&str, usize, &str, usize)> {
    if !r.starts_with('\\') {
        return None;
    }
    let (cmd, n) = comando(r);
    if !matches!(cmd, "def" | "gdef" | "edef" | "xdef" | "let") {
        return None;
    }
    let depois = r[n..].trim_start();
    let mut k = r.len() - depois.len();
    if !depois.starts_with('\\') {
        return None;
    }
    let (nome, m) = comando(depois);
    k += m;
    if cmd == "let" {
        let alvo = r[k..].trim_start().trim_start_matches('=').trim_start();
        k = r.len() - alvo.len();
        if !alvo.starts_with('\\') {
            return None;
        }
        let (_, a) = comando(alvo);
        return Some((nome, 0, &alvo[..a], k + a));
    }
    let parametros = &r[k..r[k..].find('{').map_or(k, |p| k + p)];
    if !parametros.chars().all(|c| c == '#' || c.is_ascii_digit() || c.is_whitespace()) {
        return None;
    }
    k += parametros.len();
    let (corpo, g) = grupo(&r[k..])?;
    Some((nome, parametros.matches('#').count(), corpo, k + g))
}

/// O `\ifx` compara as duas macros sem abri-las: elas passam como estão. Onde elas acabam, de `k` em diante.
fn fim_do_ifx(texto: &str, mut k: usize) -> usize {
    for _ in 0..2 {
        let t = &texto[k..];
        let espacos = t.len() - t.trim_start().len();
        let t = t.trim_start();
        k += espacos + if t.starts_with('\\') { comando(t).1 } else { t.chars().next().map_or(0, char::len_utf8) };
    }
    k
}

/// `\begin{x}`/`\end{x}` de um ambiente do `\newenvironment`: o código de abrir (com os argumentos)
/// ou o de fechar, e quantos bytes depois do nome do comando ele ocupa.
fn ambiente_novo(nome: &str, depois: &str, macros: &HashMap<String, MacroDef>) -> Option<(String, usize)> {
    if !matches!(nome, "begin" | "end") {
        return None;
    }
    let (amb, g) = grupo(depois)?;
    let m = macros.get(&chave_de_ambiente(amb.trim()))?;
    if nome == "end" {
        return Some((substituir_argumentos(m.fim.as_deref().unwrap_or(""), &[]), g));
    }
    let (args, k) = argumentos_do_uso(m, &depois[g..])?;
    Some((substituir_argumentos(&m.corpo, &args), g + k))
}

/// A capa, a folha de rosto e as listas de siglas e de símbolos do `abntex2`, como o `abntex2.cls` as
/// monta: `\titulo{…}` e os outros guardam o valor que o `\imprimirtitulo` escreve.
/// shortcut: o coorientador e a ficha catalográfica não saem na folha de rosto.
/// O pseudocódigo do `algpseudocode` (e do `algorithmic`, em maiúsculas): cada `\\State` é uma linha,
/// e o que abre um bloco (`\\If`, `\\For`, `\\Function`) desce um nível, numa lista sem marcador.
fn pseudocodigo(macros: &mut HashMap<String, MacroDef>) {
    const ABRE: &str = "\\begin{itemize}[label={}]";
    const FECHA: &str = "\\end{itemize}";
    let m = |args: usize, corpo: String| MacroDef { args, corpo, ..MacroDef::default() };
    let negrito = |p: &str| format!("\\textbf{{{p}}}");
    let mut defs: Vec<(String, String, MacroDef)> = [
        ("State", "STATE", m(0, "\\item ".into())),
        ("Statex", "STATEx", m(0, "\\item ".into())),
        ("Return", "RETURN", m(0, format!("{} ", negrito("return")))),
        ("Require", "REQUIRE", m(0, format!("\\item {} ", negrito("Require:")))),
        ("Ensure", "ENSURE", m(0, format!("\\item {} ", negrito("Ensure:")))),
        ("Call", "CALL", m(2, "\\textsc{#1}(#2)".into())),
        ("Comment", "COMMENT", m(1, "\\quad$\\triangleright$ #1".into())),
        ("Else", "ELSE", m(0, format!("{FECHA}\\item {}{ABRE}", negrito("else")))),
        ("ElsIf", "ELSIF", m(1, format!("{FECHA}\\item {} #1 {}{ABRE}", negrito("else if"), negrito("then")))),
        ("Repeat", "REPEAT", m(0, format!("\\item {}{ABRE}", negrito("repeat")))),
        ("Until", "UNTIL", m(1, format!("{FECHA}\\item {} #1", negrito("until")))),
    ]
    .into_iter()
    .map(|(a, b, d)| (a.to_string(), b.to_string(), d))
    .collect();
    // O que abre e fecha: `\\If{c}` … `\\EndIf`.
    for (abre, maiuscula, args, antes, depois, fim) in [
        ("If", "IF", 1, "if", "then", "end if"),
        ("For", "FOR", 1, "for", "do", "end for"),
        ("ForAll", "FORALL", 1, "for all", "do", "end for"),
        ("While", "WHILE", 1, "while", "do", "end while"),
        ("Loop", "LOOP", 0, "loop", "", "end loop"),
        ("Function", "FUNCTION", 2, "function", "", "end function"),
        ("Procedure", "PROCEDURE", 2, "procedure", "", "end procedure"),
    ] {
        let corpo = match args {
            0 => format!("\\item {}{ABRE}", negrito(antes)),
            1 => format!("\\item {} #1 {}{ABRE}", negrito(antes), negrito(depois)),
            _ => format!("\\item {} \\textsc{{#1}}(#2){ABRE}", negrito(antes)),
        };
        defs.push((abre.into(), maiuscula.into(), m(args, corpo)));
        defs.push((format!("End{abre}"), format!("END{maiuscula}"), m(0, format!("{FECHA}\\item {}", negrito(fim)))));
    }
    for (nome, maiuscula, def) in defs {
        macros.entry(maiuscula).or_insert_with(|| def.clone());
        macros.entry(nome).or_insert(def);
    }
    macros.entry(chave_de_ambiente("algorithmic")).or_insert_with(|| MacroDef { args: 1, corpo: ABRE.into(), padroes: vec![Some(String::new())], fim: Some(FECHA.into()) });
    macros.entry(chave_de_ambiente("algorithm")).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{featherbloco}".into(), padroes: vec![Some(String::new())], fim: Some("\\end{featherbloco}".into()) });
}

/// O que a classe `altacv` define: o cabeçalho, as seções com ícone, os eventos, as etiquetas e as referências.
fn altacv(macros: &mut HashMap<String, MacroDef>) {
    let m = |args: usize, corpo: &str| MacroDef { args, corpo: corpo.into(), ..MacroDef::default() };
    for campo in ["cvnome", "cvtagline", "cvcontato"] {
        macros.entry(format!("feather{campo}")).or_default();
    }
    for nome in ["email", "phone", "mailaddress", "location", "homepage", "xtwitter", "twitter", "linkedin", "github", "orcid", "gitlab", "cvtag"] {
        macros.entry(nome.into()).or_insert_with(|| m(1, "#1\\quad "));
    }
    for (nome, def) in [
        ("name", m(1, "\\def\\feathercvnome{#1}")),
        ("tagline", m(1, "\\def\\feathercvtagline{#1}")),
        ("personalinfo", m(1, "\\def\\feathercvcontato{#1}")),
        // O `[prefixo do link]` que vem depois do último argumento some.
        ("featherignorar", MacroDef { args: 1, corpo: String::new(), padroes: vec![Some(String::new())], fim: None }),
        ("printinfo", m(2, "#2\\quad\\featherignorar")),
        ("mastodon", m(2, "#1\\quad ")),
        // shortcut: a foto do cabeçalho e o gráfico de pizza (`\wheelchart`) não saem.
        ("photoR", m(2, "")),
        ("photoL", m(2, "")),
        ("NewInfoField", m(2, "\\featherignorar")),
        ("columnratio", m(1, "")),
        ("switchcolumn", m(0, "")),
        ("makecvheader", m(0, "\\begin{center}{\\Huge\\textbf{\\feathercvnome}}\\par{\\large\\feathercvtagline}\\par \\feathercvcontato\\end{center}")),
        ("cvsection", MacroDef { args: 2, corpo: "\\section*{#2}".into(), padroes: vec![Some(String::new())], fim: None }),
        ("cvevent", m(4, "\\par\\textbf{#1}\\par\\textbf{#2}\\quad #3\\quad #4\\par ")),
        ("divider", m(0, "\\par ")),
        ("cvachievement", m(3, "\\par\\textbf{#2}\\par #3\\par ")),
        ("cvskill", m(2, "\\par #1: #2/5\\par ")),
        ("cvref", m(4, "\\par\\textbf{#1}\\par #2\\par #3\\par #4\\par ")),
    ] {
        macros.entry(nome.into()).or_insert(def);
    }
    macros.entry(chave_de_ambiente("paracol")).or_insert_with(|| MacroDef { args: 1, fim: Some(String::new()), ..MacroDef::default() });
}

/// O que a classe `moderncv` define: o cabeçalho com nome e contatos, as linhas do currículo e a carta.
fn moderncv(macros: &mut HashMap<String, MacroDef>) {
    let m = |args: usize, corpo: &str, opcional: bool| MacroDef { args, corpo: corpo.into(), padroes: if opcional { vec![Some(String::new())] } else { Vec::new() }, fim: None };
    for campo in ["cvnome", "cvendereco", "cvfone", "cvemail", "cvsite", "cvnasc", "cvdest", "cvassunto", "cvabertura", "cvfecho", "cvps", "cvanexo", "cvsocial", "cvextra", "cvcitacao"] {
        macros.entry(format!("feather{campo}")).or_default();
    }
    macros.entry("Arrobatitle".into()).or_default();
    for (nome, def) in [
        ("name", m(2, "\\def\\feathercvnome{#1 #2}", false)),
        ("address", m(3, "\\def\\feathercvendereco{#1 \\quad #2 \\quad #3}", false)),
        // Vários `\phone`/`\social`: todos, na ordem (cada um apagava o anterior).
        ("phone", m(2, "\\gappto\\feathercvfone{#2\\quad }", true)),
        ("social", m(2, "\\gappto\\feathercvsocial{#2\\quad }", true)),
        // A matriz de habilidades (moderncv 2.2): `\cvskillentry[espaço]{categoria}{nível}{habilidade}{anos}{comentário}`.
        ("cvskillentry", m(6, "\\par\\textbf{#2}\\quad #4\\quad #3/5\\quad #5\\quad\\textit{#6}\\par ", true)),
        ("cvskill", m(1, "#1/5", false)),
        ("cvskilllegend", m(2, "", true)),
        ("cvskillhead", m(1, "", true)),
        ("email", m(1, "\\def\\feathercvemail{#1}", false)),
        ("homepage", m(1, "\\def\\feathercvsite{#1}", false)),
        ("extrainfo", m(1, "\\def\\feathercvextra{#1}", false)),
        // `\quote{…}` do moderncv é um comando (a frase em itálico debaixo do cabeçalho), não o ambiente.
        ("quote", m(1, "\\def\\feathercvcitacao{\\par\\textit{#1}}", false)),
        ("born", m(1, "\\def\\feathercvnasc{#1}", false)),
        ("makecvtitle", m(0, "\\begin{center}{\\Huge\\textbf{\\feathercvnome}}\\par{\\large\\Arrobatitle}\\par \\feathercvendereco\\par \\feathercvfone\\feathercvemail\\quad\\feathercvsite\\quad\\feathercvnasc\\quad\\feathercvextra\\par \\feathercvsocial\\feathercvcitacao\\end{center}", false)),
        // `\cventry[espaço]{anos}{cargo}{empresa}{cidade}{nota}{descrição}`.
        ("cventry", m(7, "\\par\\textbf{#2}\\quad\\textbf{#3}\\quad\\textit{#4}\\quad #5\\quad #6\\par #7\\par ", true)),
        ("cvitem", m(3, "\\par\\textbf{#2}\\quad #3\\par ", true)),
        ("cvitemwithcomment", m(4, "\\par\\textbf{#2}\\quad #3\\quad\\textit{#4}\\par ", true)),
        ("cvdoubleitem", m(5, "\\par\\textbf{#2}\\quad #3\\par\\textbf{#4}\\quad #5\\par ", true)),
        ("cvtripleitem", m(7, "\\par\\textbf{#2}\\quad #3\\par\\textbf{#4}\\quad #5\\par\\textbf{#6}\\quad #7\\par ", true)),
        ("cvlistitem", m(2, "\\begin{itemize}\\item #2\\end{itemize}", true)),
        ("cvlistdoubleitem", m(3, "\\begin{itemize}\\item #2\\item #3\\end{itemize}", true)),
        ("cvcolumn", m(3, "\\par\\textbf{#2}\\par #3\\par ", true)),
        // A carta: os campos são guardados e saem no `\makelettertitle` e no `\makeletterclosing`.
        ("recipient", m(2, "\\def\\feathercvdest{\\textbf{#1}\\\\#2}", false)),
        ("subject", m(1, "\\def\\feathercvassunto{#1}", false)),
        ("opening", m(1, "\\def\\feathercvabertura{#1}", false)),
        ("closing", m(1, "\\def\\feathercvfecho{#1}", false)),
        ("postscript", m(1, "\\def\\feathercvps{#1}", false)),
        ("enclosure", MacroDef { args: 2, corpo: "\\def\\feathercvanexo{#1: #2}".into(), padroes: vec![Some("Enclosure".into())], fim: None }),
        // shortcut: a assinatura em imagem (`\signature{escala}{arquivo}`) não sai; o nome assina.
        ("signature", m(2, "", false)),
        ("makelettertitle", m(0, "\\begin{flushleft}\\feathercvdest\\end{flushleft}\\begin{flushright}\\Arrobadate\\end{flushright}\\par\\textbf{\\feathercvassunto}\\par \\feathercvabertura\\par ", false)),
        ("makeletterclosing", m(0, "\\par \\feathercvfecho\\par\\bigskip \\feathercvnome\\par \\feathercvanexo\\par \\feathercvps\\par ", false)),
    ] {
        macros.entry(nome.into()).or_insert(def);
    }
    macros.entry(chave_de_ambiente("cvcolumns")).or_insert_with(|| MacroDef { fim: Some(String::new()), ..MacroDef::default() });
}

fn abntex2_capa_e_listas(macros: &mut HashMap<String, MacroDef>) {
    let curta = |corpo: &str| MacroDef { corpo: corpo.into(), ..MacroDef::default() };
    for campo in ["titulo", "autor", "local", "data", "orientador", "coorientador", "instituicao", "tipotrabalho", "preambulo"] {
        macros.entry(format!("imprimir{campo}")).or_default();
        macros.entry(campo.into()).or_insert_with(|| MacroDef { args: 1, corpo: format!("\\def\\imprimir{campo}{{#1}}"), ..MacroDef::default() });
    }
    for (nome, corpo) in [
        ("imprimircapa", "\\begin{center}{\\large\\textbf{\\imprimirautor}}\\par\\vfill{\\LARGE\\textbf{\\imprimirtitulo}}\\par\\vfill{\\large\\imprimirlocal}\\par{\\large\\imprimirdata}\\end{center}\\clearpage "),
        ("imprimirfolhaderosto", "\\begin{center}{\\large\\textbf{\\imprimirautor}}\\par\\vfill{\\Large\\textbf{\\imprimirtitulo}}\\par\\vfill\\end{center}\\begin{flushright}\\begin{minipage}{0.5\\textwidth}\\imprimirpreambulo\\end{minipage}\\end{flushright}\\vfill\\begin{center}\\imprimirinstituicao\\par\\vfill{\\large Orientador: \\imprimirorientador}\\par\\vfill{\\large\\imprimirlocal}\\par{\\large\\imprimirdata}\\end{center}\\clearpage "),
        ("contentsname", "Sumário"),
        ("listfigurename", "Lista de figuras"),
        ("listtablename", "Lista de tabelas"),
        ("ABNTEXfontereduzida", "\\footnotesize "),
    ] {
        macros.entry(nome.into()).or_insert_with(|| curta(corpo));
    }
    macros.entry("chapterprecis".into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\par\\textit{#1}\\par ".into(), ..MacroDef::default() });
    // Os elementos pré-textuais: cada um na sua página; os com título levam um capítulo sem número no meio.
    // shortcut: o título opcional da dedicatória e da epígrafe (`[Dedicatória]`) não sai.
    let centrado = |t: &str| format!("\\begin{{center}}\\chapter*{{{t}}}\\end{{center}}");
    for (amb, padrao) in [("agradecimentos", Some("Agradecimentos")), ("resumo", Some("Resumo")), ("errata", Some("Errata")), ("dedicatoria", None), ("epigrafe", None), ("folhadeaprovacao", None)] {
        let (args, titulo, padroes) = padrao.map_or((0, String::new(), Vec::new()), |p| (1, centrado("#1"), vec![Some(p.to_string())]));
        // O `featherbloco` é um grupo: o `\centering` de dentro não passa para o resto do documento.
        let corpo = format!("{titulo}\\begin{{featherbloco}}");
        macros.entry(chave_de_ambiente(amb)).or_insert_with(|| MacroDef { args, corpo, padroes, fim: Some("\\end{featherbloco}\\clearpage ".into()) });
    }
    // `\assinatura{Nome}`: a linha para assinar e o nome embaixo, no meio.
    macros.entry("assinatura".into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{center}\\rule{0.6\\textwidth}{0.4pt}\\par #1\\end{center}".into(), ..MacroDef::default() });
    for (amb, titulo) in [("siglas", "Lista de abreviaturas e siglas"), ("simbolos", "Lista de símbolos")] {
        macros.entry(chave_de_ambiente(amb)).or_insert_with(|| MacroDef { corpo: format!("\\chapter*{{{titulo}}}\\begin{{description}}"), fim: Some("\\end{description}\\clearpage ".into()), ..MacroDef::default() });
    }
}

/// Pacote `comment`: os ambientes do `\excludecomment`, `\includecomment` e `\specialcomment`.
fn ambientes_do_comment(macros: &mut HashMap<String, MacroDef>, texto: &str) {
    // `comment`: o `\excludecomment{x}` esconde o ambiente `x`; o `\includecomment{x}` o mostra.
    for (cmd, abre, fecha) in [("\\excludecomment", "\\begin{comment}", "\\end{comment}"), ("\\includecomment", "\\begin{featherbloco}", "\\end{featherbloco}")] {
        for (p, _) in texto.match_indices(cmd) {
            if let Some((nome, _)) = grupo(&texto[p + cmd.len()..]) {
                macros.insert(chave_de_ambiente(nome.trim()), MacroDef { corpo: abre.into(), fim: Some(fecha.into()), ..MacroDef::default() });
            }
        }
    }
    // `\specialcomment{x}{antes}{depois}`: o ambiente `x` aparece entre o `antes` e o `depois`.
    for (p, _) in texto.match_indices("\\specialcomment") {
        if let Some((g, _)) = grupos(&texto[p + 15..], 3) {
            macros.insert(chave_de_ambiente(g[0].trim()), MacroDef { corpo: g[1].into(), fim: Some(g[2].into()), ..MacroDef::default() });
        }
    }
}

/// Primitivas do TeX que dão um valor ou escolhem um ramo: `\ifcase`, `\ifdim`, `\numexpr`, `\romannumeral`;
/// e as que não mudam o texto aqui (`\begingroup`, `\protected`, `\noexpand`, `\number`).
/// shortcut: o `\begingroup` não isola as definições de dentro (como o `{…}` daqui também não).
fn primitivas(nome: &str, depois: &str) -> Option<Passo> {
    let inteiro = |t: &str| -> Option<(i64, usize)> {
        let esp = t.len() - t.trim_start().len();
        let r = &t[esp..];
        let n = r.char_indices().take_while(|&(i, c)| c.is_ascii_digit() || (i == 0 && c == '-')).count();
        Some((r[..n].parse().ok()?, esp + n))
    };
    match nome {
        "begingroup" | "endgroup" | "protected" | "noexpand" | "number" => Some(Passo::Pular(0)),
        "romannumeral" => {
            let (n, k) = inteiro(depois)?;
            let k = k + usize::from(depois[k..].starts_with(' '));
            Some(Passo::Trocar(u32::try_from(n).map_or(String::new(), |n| featherdocs_core::paginacao::romano(n).to_lowercase()), k))
        }
        "numexpr" => {
            let fim = depois.find("\\relax").map_or_else(|| depois.find(|c: char| !(c.is_ascii_digit() || " +-*/()".contains(c))).unwrap_or(depois.len()), |f| f);
            let expr = &depois[..fim];
            if !expr.chars().all(|c| c.is_ascii_digit() || " +-*/()".contains(c)) {
                return None;
            }
            let v = conta_inteira(expr)?;
            let k = fim + if depois[fim..].starts_with("\\relax") { 6 } else { 0 };
            Some(Passo::Trocar(v.to_string(), k))
        }
        "ifdim" => {
            let op = depois.find(['<', '=', '>'])?;
            let a = dimensao(depois[..op].trim(), Classe::default())?;
            let r = &depois[op + 1..];
            let esp = r.len() - r.trim_start().len();
            let fim = r[esp..].find(|c: char| c.is_whitespace() || c == '\\').map_or(r.len(), |f| esp + f);
            let b = dimensao(&r[esp..fim], Classe::default())?;
            let verdade = match &depois[op..=op] {
                "<" => a < b,
                "=" => (a - b).abs() < 0.01,
                _ => a > b,
            };
            ramo_do_if(depois, op + 1 + fim, verdade).map(|(ramo, k)| Passo::Trocar(ramo, k))
        }
        "ifcase" => {
            let (n, k) = inteiro(depois)?;
            ramo_do_ifcase(depois, k, n).map(|(ramo, k)| Passo::Trocar(ramo, k))
        }
        _ => None,
    }
}

/// Uma conta de inteiros do `\numexpr` (`+ - * /` e parênteses; a divisão arredonda, como no TeX).
fn conta_inteira(expr: &str) -> Option<i64> {
    fn soma(t: &[u8], i: &mut usize) -> Option<i64> {
        let mut v = produto(t, i)?;
        while let Some(&op) = t.get(*i).filter(|c| matches!(c, b'+' | b'-')) {
            *i += 1;
            let w = produto(t, i)?;
            v = if op == b'+' { v.checked_add(w)? } else { v.checked_sub(w)? };
        }
        Some(v)
    }
    fn produto(t: &[u8], i: &mut usize) -> Option<i64> {
        let mut v = fator(t, i)?;
        while let Some(&op) = t.get(*i).filter(|c| matches!(c, b'*' | b'/')) {
            *i += 1;
            let w = fator(t, i)?;
            v = if op == b'*' { v.checked_mul(w)? } else if w == 0 { return None } else { (v as f64 / w as f64).round() as i64 };
        }
        Some(v)
    }
    fn fator(t: &[u8], i: &mut usize) -> Option<i64> {
        match t.get(*i)? {
            b'(' => {
                *i += 1;
                let v = soma(t, i)?;
                (t.get(*i) == Some(&b')')).then(|| *i += 1)?;
                Some(v)
            }
            b'-' => {
                *i += 1;
                fator(t, i).map(|v| -v)
            }
            _ => {
                let n = t[*i..].iter().take_while(|c| c.is_ascii_digit()).count();
                let v = std::str::from_utf8(&t[*i..*i + n]).ok()?.parse().ok()?;
                *i += n;
                Some(v)
            }
        }
    }
    let t: Vec<u8> = expr.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let mut i = 0;
    let v = soma(&t, &mut i)?;
    (i == t.len()).then_some(v)
}

/// O ramo `n` do `\ifcase n … \or … \or … \else … \fi` (o `\else` quando não há esse ramo).
fn ramo_do_ifcase(texto: &str, inicio: usize, n: i64) -> Option<(String, usize)> {
    let (mut prof, mut j, mut ramos, mut ini, mut senao) = (0, inicio, Vec::new(), inicio, None);
    while j < texto.len() {
        if texto[j..].starts_with('\\') {
            let (c, k) = comando(&texto[j..]);
            match c {
                _ if c.starts_with("if") && !texto[j + k..].starts_with('{') => prof += 1,
                "fi" if prof == 0 => {
                    let fim = senao.unwrap_or(j);
                    ramos.push(&texto[ini..fim]);
                    let ramo = usize::try_from(n).ok().and_then(|n| ramos.get(n).copied()).unwrap_or_else(|| senao.map_or("", |e| &texto[e + 5..j]));
                    return Some((ramo.to_string(), j + 3));
                }
                "fi" => prof -= 1,
                "or" if prof == 0 && senao.is_none() => {
                    ramos.push(&texto[ini..j]);
                    ini = j + k;
                }
                "else" if prof == 0 => senao = Some(j),
                _ => {}
            }
            j += k;
            continue;
        }
        j += texto[j..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// As árvores de pastas e de nós (`\dirtree{…}`, o `forest`): listas aninhadas.
fn arvore(nome: &str, depois: &str) -> Option<Passo> {
    let nos = match nome {
        "dirtree" => nos_do_dirtree(grupo(depois)?.0),
        "featherforest" => nos_do_forest(grupo(depois)?.0),
        _ => return None,
    };
    Some(Passo::Trocar(lista_aninhada(&nos), grupo(depois)?.1))
}

/// `\dirtree{.1 raiz. .2 a. .3 b.}`: (nível, texto) de cada linha.
fn nos_do_dirtree(g: &str) -> Vec<(usize, String)> {
    let mut nos = Vec::new();
    let mut resto = g.trim_start();
    while let Some(r) = resto.strip_prefix('.') {
        let n = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
        let Ok(nivel) = r[..n].parse::<usize>() else { break };
        let r = &r[n..];
        // O texto vai até o `.` que vem antes do próximo `.n ` (ou do fim).
        let mut fim = r.len();
        let mut i = 0;
        while let Some(p) = r[i..].find('.') {
            let j = i + p;
            let depois = r[j + 1..].trim_start();
            if depois.is_empty() || (depois.starts_with('.') && depois[1..].starts_with(|c: char| c.is_ascii_digit())) {
                fim = j;
                break;
            }
            i = j + 1;
        }
        nos.push((nivel.saturating_sub(1), r[..fim].trim().to_string()));
        resto = r.get(fim + 1..).unwrap_or("").trim_start();
    }
    nos
}

/// `forest`: `[A [B] [C [D]]]` (as opções do nó, depois da vírgula, e o `for tree={…}` de antes ficam de fora).
fn nos_do_forest(g: &str) -> Vec<(usize, String)> {
    let mut nos = Vec::new();
    let mut nivel = 0usize;
    let mut texto = String::new();
    let mut chaves = 0usize;
    let mut aberto = false;
    let fechar = |texto: &mut String, nos: &mut Vec<(usize, String)>, nivel: usize| {
        let t = texto.split(',').next().unwrap_or("").trim().trim_matches(|c| c == '{' || c == '}').trim().to_string();
        if !t.is_empty() {
            nos.push((nivel.saturating_sub(1), t));
        }
        texto.clear();
    };
    for c in g.chars() {
        match c {
            '{' => chaves += 1,
            '}' => chaves = chaves.saturating_sub(1),
            _ => {}
        }
        match c {
            '[' if chaves == 0 => {
                if aberto {
                    fechar(&mut texto, &mut nos, nivel);
                }
                nivel += 1;
                aberto = true;
            }
            ']' if chaves == 0 => {
                if aberto {
                    fechar(&mut texto, &mut nos, nivel);
                }
                aberto = false;
                nivel = nivel.saturating_sub(1);
            }
            _ if aberto => texto.push(c),
            _ => {}
        }
    }
    nos
}

/// Os nós de uma árvore como `itemize` aninhados.
fn lista_aninhada(nos: &[(usize, String)]) -> String {
    let mut s = String::new();
    let mut abertos = 0usize;
    for (nivel, texto) in nos {
        let nivel = (*nivel).min(abertos);
        while abertos <= nivel {
            s.push_str("\\begin{itemize}");
            abertos += 1;
        }
        while abertos > nivel + 1 {
            s.push_str("\\end{itemize}");
            abertos -= 1;
        }
        s.push_str(&format!("\\item {texto} "));
    }
    s.push_str(&"\\end{itemize}".repeat(abertos));
    s
}

/// Caixas e marcas de pacotes pequenos (`boxedminipage`, `\tcbox`, `draftwatermark`) e os `\babeltags`.
fn caixas_e_idiomas(macros: &mut HashMap<String, MacroDef>, texto: &str) {
    // `boxedminipage{largura}`: a moldura (a largura é a do texto); `\tcbox[opções]{texto}` em linha: o texto.
    macros.entry(chave_de_ambiente("boxedminipage")).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{framed}".into(), fim: Some("\\end{framed}".into()), ..MacroDef::default() });
    macros.entry("tcbox".into()).or_insert_with(|| MacroDef { args: 2, corpo: "#2".into(), padroes: vec![Some(String::new())], fim: None });
    // Comandos que são outro já conhecido: `\includesvg` e `\includestandalone` são a imagem, o `\todo` é a nota
    // da margem, a parte de baixo do `tcolorbox` começa parágrafo; a fonte da matemática e o `\newcites` não são texto.
    for (nome, args, corpo) in [("includesvg", 2, "\\includegraphics[#1]{#2}"), ("includestandalone", 2, "\\includegraphics[#1]{#2}"), ("todo", 2, "\\marginpar{#2}"), ("setmathfont", 2, ""), ("newcites", 3, "")] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args, corpo: corpo.into(), padroes: vec![Some(String::new())], fim: None });
    }
    // Ambientes que só embrulham o conteúdo (o efeito deles não muda o texto), e os que têm um nome fixo em cima.
    for (amb, args, abre, fecha) in [
        ("adjustbox", 1, "\\begin{featherbloco}", "\\end{featherbloco}"),
        ("subequations", 0, "\\begin{featherbloco}", "\\end{featherbloco}"),
        ("samepage", 0, "\\begin{featherbloco}", "\\end{featherbloco}"),
        ("leftbar", 0, "\\begin{framed}", "\\end{framed}"),
        ("shaded", 0, "\\begin{framed}", "\\end{framed}"),
        ("appendices", 0, "\\appendix ", ""),
        ("tasks", 0, "\\begin{enumerate}", "\\end{enumerate}"),
        ("checklist", 0, "\\begin{itemize}", "\\end{itemize}"),
        ("keywords", 0, "\\par\\textbf{Keywords:} ", "\\par "),
        ("IEEEkeywords", 0, "\\par\\textit{\\textbf{Index Terms}}---", "\\par "),
        ("acknowledgments", 0, "\\section*{Acknowledgments}", ""),
        ("acknowledgements", 0, "\\section*{Acknowledgements}", ""),
    ] {
        macros.entry(chave_de_ambiente(amb)).or_insert_with(|| MacroDef { args, corpo: abre.into(), fim: Some(fecha.into()), ..MacroDef::default() });
    }
    // `\adjustbox{opções}{texto}` e o `\task` do `tasks` (um item).
    macros.entry("adjustbox".into()).or_insert_with(|| MacroDef { args: 2, corpo: "#2".into(), ..MacroDef::default() });
    macros.entry("task".into()).or_insert_with(|| MacroDef { corpo: "\\item ".into(), ..MacroDef::default() });
    macros.entry(chave_de_ambiente("forest")).or_insert_with(|| MacroDef { corpo: "\\featherforest{".into(), fim: Some("}".into()), ..MacroDef::default() });
    macros.entry("tcblower".into()).or_insert_with(|| MacroDef { corpo: "\\par \\hrule\\par ".into(), ..MacroDef::default() });
    macros.entry(chave_de_ambiente("tcblisting")).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{verbatim}".into(), fim: Some("\\end{verbatim}".into()), ..MacroDef::default() });
    // A marca-d'água do `draftwatermark` não sai (o texto dela não é do documento).
    for nome in ["SetWatermarkText", "SetWatermarkScale", "SetWatermarkAngle", "SetWatermarkLightness", "SetWatermarkFontSize", "SetWatermarkColor"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 1, ..MacroDef::default() });
    }
    // `\babeltags{en=english}`: `\texten{…}` e `\begin{en}` são o texto (o idioma não muda a escrita).
    if let Some(p) = texto.find("\\babeltags") {
        macros.entry("babeltags".into()).or_insert_with(|| MacroDef { args: 1, ..MacroDef::default() });
        for (k, _) in grupo(&texto[p + 10..]).map(|(g, _)| opcoes_chave_valor(g)).unwrap_or_default() {
            let k = k.trim();
            macros.entry(format!("text{k}")).or_insert_with(|| MacroDef { args: 1, corpo: "#1".into(), ..MacroDef::default() });
            macros.entry(chave_de_ambiente(k)).or_insert_with(|| MacroDef { corpo: "\\begin{featherbloco}".into(), fim: Some("\\end{featherbloco}".into()), ..MacroDef::default() });
        }
    }
}

/// As macros do preâmbulo mais as do LaTeX que a expansão precisa, e as listas do `etoolbox`.
fn macros_iniciais(macros: &HashMap<String, MacroDef>, texto: &str) -> (HashMap<String, MacroDef>, std::collections::HashSet<String>) {
    // As definições feitas no texto (`\def` de um "setter" como o `\disposicao{…}`) valem dali em diante.
    let mut macros = macros.clone();
    macros.entry("Arrobaempty".into()).or_default();
    macros.entry("Arrobadate".into()).or_insert_with(|| MacroDef { corpo: "\\today".into(), ..MacroDef::default() });
    // `\languagename`: o último idioma do `\usepackage[…]{babel}` (o `\selectlanguage` o troca depois).
    let idioma = texto.match_indices("\\usepackage[").filter_map(|(i, _)| {
        let (opcoes, k) = opcional(&texto[i + 11..])?;
        (grupo(&texto[i + 11 + k..])?.0.trim() == "babel").then(|| opcoes.split(',').map(str::trim).filter(|o| idioma_do_babel(o).is_some()).last()).flatten()
    }).last();
    macros.entry("languagename".into()).or_insert_with(|| MacroDef { corpo: idioma.unwrap_or("english").into(), ..MacroDef::default() });
    ambientes_do_comment(&mut macros, texto);
    // `epigraph`: o texto e a fonte embaixo, encostados à direita; a dedicatória do mesmo jeito, em itálico.
    // `\\rotatebox[origin=c]{90}{…}` e `\\resizebox{larg}{alt}{…}`: o conteúdo no tamanho e na direção dele
    // (uma tabela larga cabe pela largura das colunas; o texto girado fica deitado).
    // shortcut: o giro e a escala não são desenhados; fazer quando o motor tiver caixa girada.
    // `rotating`: a tabela e a figura deitadas saem em pé, como as comuns.
    for (amb, como) in [("sidewaystable", "table"), ("sidewaysfigure", "figure")] {
        macros.entry(chave_de_ambiente(amb)).or_insert_with(|| MacroDef { corpo: format!("\\begin{{{como}}}"), fim: Some(format!("\\end{{{como}}}")), ..MacroDef::default() });
    }
    // `subfig`: o `\\subfloat[legenda]{…}` é uma `subfigure` de meia largura, com a legenda "(a) …" embaixo.
    // O `\\subfigure[…]{…}` do pacote `subfigure` (antigo) é igual.
    for nome in ["subfloat", "subfigure"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 2, corpo: "\\begin{subfigure}{0.48\\textwidth}\\centering #2\\caption{#1}\\end{subfigure}".into(), padroes: vec![Some(String::new())], fim: None });
    }
    // `\\newlistof{quadros}{loq}{Lista de Quadros}` (`tocloft`) só declara; o `\\listofquadros` fica no aviso.
    macros.entry("newlistof".into()).or_insert_with(|| MacroDef { args: 3, ..MacroDef::default() });
    macros.entry("rotatebox".into()).or_insert_with(|| MacroDef { args: 3, corpo: "#3".into(), padroes: vec![Some(String::new())], fim: None });
    macros.entry("resizebox".into()).or_insert_with(|| MacroDef { args: 3, corpo: "#3".into(), ..MacroDef::default() });
    // `lettrine`: a capitular grande e o resto da palavra em versalete, na linha.
    // shortcut: a letra não desce as `lines=` linhas (o motor não desenha capitular); fazer junto com a do .docx.
    macros.entry("lettrine".into()).or_insert_with(|| MacroDef { args: 3, corpo: "{\\LARGE #2}\\textsc{#3}".into(), padroes: vec![Some(String::new())], fim: None });
    macros.entry("epigraph".into()).or_insert_with(|| MacroDef { args: 2, corpo: "\\begin{flushright}#1\\par #2\\end{flushright}".into(), ..MacroDef::default() });
    macros.entry("dedication".into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{flushright}\\emph{#1}\\end{flushright}".into(), ..MacroDef::default() });
    macros.entry("mdfsubtitle".into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\par\\textbf{#1}\\par ".into(), ..MacroDef::default() });
    // O que a classe `abntex2` define (`abntex2.cls`), se o documento não definiu outra coisa.
    let curta = |corpo: &str| MacroDef { corpo: corpo.into(), ..MacroDef::default() };
    for (nome, corpo) in [("subsubsubsection", "\\paragraph"), ("cleardoublepage", "\\clearpage"), ("clearemptydoublepage", "\\clearpage"), ("partapendices", "\\part*{Apêndices}"), ("partanexos", "\\part*{Anexos}"), ("phantompart", ""), ("textual", "\\feathertextual "), ("pretextual", ""), ("postextual", "")] {
        macros.entry(nome.into()).or_insert_with(|| curta(corpo));
    }
    // `\fonte[Fonte]{texto}` e `\nota[Nota]{texto}`: a linha embaixo da figura ou da tabela, em letra reduzida.
    for (nome, rotulo) in [("fonte", "Fonte"), ("nota", "Nota")] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 2, corpo: "\\par{\\footnotesize #1: #2}\\par ".into(), padroes: vec![Some(rotulo.into())], fim: None });
    }
    macros.entry("legend".into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\par #1\\par ".into(), ..MacroDef::default() });
    abntex2_capa_e_listas(&mut macros);
    // As notas na margem do `tufte` e do `marginnote` viram notas de rodapé; os `[…]` são número e deslocamento.
    // shortcut: a nota de margem ganha número como a de rodapé; um tipo de nota sem número, se pedirem.
    macros.entry("sidenote".into()).or_insert_with(|| MacroDef { args: 3, corpo: "\\footnote{#3}".into(), padroes: vec![Some(String::new()), Some(String::new())], fim: None });
    // `babel`: trocar o idioma das datas e dos títulos não muda o texto aqui (o idioma vem do preâmbulo);
    // o texto em grego ou cirílico já chega nas letras dele.
    for nome in ["datebrazil", "datebrazilian", "dateportuguese", "dateenglish", "captionsbrazil", "captionsbrazilian", "captionsportuguese", "captionsenglish"] {
        macros.entry(nome.into()).or_insert_with(|| curta(""));
    }
    for nome in ["textgreek", "textcyrillic", "textlatin"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 1, corpo: "#1".into(), ..MacroDef::default() });
    }
    // `fancybox`: as molduras de uma linha são como o `\fbox` (o conteúdo); `soul`: a cor do sublinhado
    // e do tachado não é guardada (a do realce, `\sethlcolor`, é: `linha.rs`).
    for nome in ["shadowbox", "doublebox", "ovalbox", "Ovalbox"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\fbox{#1}".into(), ..MacroDef::default() });
    }
    for nome in ["setulcolor", "setstcolor"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 1, ..MacroDef::default() });
    }
    // `pdfpages`: o `\includepdf[pages=…]{anexo.pdf}` é uma página só com o PDF, como imagem na largura do texto.
    // shortcut: só a primeira página do PDF; as `pages=` e o `nup=` não são seguidos.
    // `geometry`: o `\newgeometry{…}` e o `\restoregeometry` começam página nova; as margens do meio do
    // documento não são seguidas (as do preâmbulo valem para tudo).
    macros.entry("raggedcolumns".into()).or_insert_with(|| curta(""));
    macros.entry("newgeometry".into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\clearpage ".into(), ..MacroDef::default() });
    macros.entry("restoregeometry".into()).or_insert_with(|| curta("\\clearpage "));
    macros.entry("includepdf".into()).or_insert_with(|| MacroDef { args: 2, corpo: "\\clearpage\\begin{center}\\includegraphics[width=\\linewidth]{#2}\\end{center}\\clearpage ".into(), padroes: vec![Some(String::new())], fim: None });
    macros.entry("marginpar".into()).or_insert_with(|| MacroDef { args: 2, corpo: "\\footnote{#2}".into(), padroes: vec![Some(String::new())], fim: None });
    for nome in ["reversemarginpar", "normalmarginpar"] {
        macros.entry(nome.into()).or_insert_with(|| curta(""));
    }
    macros.entry("marginnote".into()).or_insert_with(|| MacroDef { args: 2, corpo: "\\footnote{#2}".into(), padroes: vec![Some(String::new())], fim: None });
    for nome in ["newthought", "smallcaps", "allcaps"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 1, corpo: "\\textsc{#1}".into(), ..MacroDef::default() });
    }
    macros.entry("ABNTEXchapterfont".into()).or_default();
    for (amb, abre, fecha) in [("fichacatalografica", "\\begin{featherbloco}", "\\end{featherbloco}\\clearpage "), ("verse", "\\begin{quote}", "\\end{quote}")] {
        macros.entry(chave_de_ambiente(amb)).or_insert_with(|| MacroDef { corpo: abre.into(), fim: Some(fecha.into()), ..MacroDef::default() });
    }
    // `\begin{list}{rótulo}{declarações}`: uma lista de marcadores (shortcut: o rótulo próprio vira o marcador
    // padrão; ler o `{rótulo}` se aparecer lista com rótulo que importa). `paracol`: as colunas uma depois da outra.
    macros.entry(chave_de_ambiente("list")).or_insert_with(|| MacroDef { args: 2, corpo: "\\begin{itemize}".into(), fim: Some("\\end{itemize}".into()), ..MacroDef::default() });
    macros.entry(chave_de_ambiente("paracol")).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{featherbloco}".into(), fim: Some("\\end{featherbloco}".into()), ..MacroDef::default() });
    macros.entry("switchcolumn".into()).or_insert_with(|| MacroDef { corpo: "\\par ".into(), ..MacroDef::default() });
    // `setspace`: os ambientes são a declaração num bloco (a entrelinha volta no fim).
    for (amb, args, decl) in [("spacing", 1, "\\setstretch{#1}"), ("singlespace", 0, "\\singlespacing"), ("onehalfspace", 0, "\\onehalfspacing"), ("doublespace", 0, "\\doublespacing")] {
        macros.entry(chave_de_ambiente(amb)).or_insert_with(|| MacroDef { args, corpo: format!("\\begin{{featherbloco}}{decl} "), fim: Some("\\end{featherbloco}".into()), ..MacroDef::default() });
    }
    macros.entry("resumoname".into()).or_insert_with(|| MacroDef { corpo: "Resumo".into(), ..MacroDef::default() });
    macros.entry(chave_de_ambiente("resumoumacoluna")).or_insert_with(|| MacroDef { corpo: "\\begin{center}\\textbf{\\resumoname}\\end{center}\\begin{featherbloco}".into(), fim: Some("\\end{featherbloco}".into()), ..MacroDef::default() });
    // O `framed` por dentro (`\MakeFramed{…}` … `\endMakeFramed`, de um ambiente novo): a moldura, com o
    // título que o ambiente guardou no `\FrameCommand`.
    // shortcut: só o título do padrão mais copiado (`\def\Frame@Lab{…}`, do MathOverflow); outro `\FrameCommand` não sai.
    macros.entry("FrameArrobaLab".into()).or_default();
    macros.entry("endMakeFramed".into()).or_insert_with(|| MacroDef { corpo: "\\end{framed}".into(), ..MacroDef::default() });
    macros.entry("FrameRestore".into()).or_default();
    caixas_e_idiomas(&mut macros, texto);
    // `\raisebox{altura}[alto][fundo]{texto}`: só o texto (o deslocamento é de poucos pontos).
    macros.entry("raisebox".into()).or_insert_with(|| MacroDef { args: 4, corpo: "#4".into(), padroes: vec![None, Some(String::new()), Some(String::new())], fim: None });
    if texto.contains("{moderncv}") {
        moderncv(&mut macros);
    }
    if texto.contains("{algpseudocode}") || texto.contains("{algorithmic}") {
        pseudocodigo(&mut macros);
    }
    if texto.contains("{altacv}") {
        altacv(&mut macros);
    }
    // A carta (`letter`, `scrlttr2`): destinatário em cima (e o autor do `IEEEtran`: nome, quebra, instituição), a data à direita, o assunto, e a assinatura no fim.
    macros.entry("feathersignature".into()).or_default();
    for (nome, corpo) in [("signature", "\\def\\feathersignature{#1}"), ("opening", "\\begin{flushright}\\Arrobadate\\end{flushright}\\par #1\\par "), ("closing", "\\par #1\\par\\bigskip\\feathersignature\\par "), ("subject", "\\par\\textbf{#1}\\par "), ("IEEEauthorblockN", "#1\\\\"), ("IEEEauthorblockA", "#1"), ("frametitle", "\\subsection*{#1}"), ("framesubtitle", "\\textit{#1}\\par "), ("alert", "\\textbf{#1}"), ("inst", "\\textsuperscript{#1}")] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 1, corpo: corpo.into(), ..MacroDef::default() });
    }
    macros.entry(chave_de_ambiente("letter")).or_insert_with(|| MacroDef { args: 1, corpo: "\\begin{flushleft}#1\\end{flushleft}".into(), padroes: Vec::new(), fim: Some(String::new()) });
    // `\IBGEtab{legenda}{tabela}{fonte}`: tudo no meio, um embaixo do outro.
    // shortcut: a tabela fica na letra do texto (no PDF ela sai reduzida); sem o grupo, o `tabular` é bloco.
    for nome in ["IBGEtab", "ibgetab"] {
        macros.entry(nome.into()).or_insert_with(|| MacroDef { args: 3, corpo: "\\centering #1\\par #2\\par #3".into(), ..MacroDef::default() });
    }
    // As listas do `etoolbox` (`\eappto\lista{…}`) mudam ao longo do texto: só são abertas na
    // passada que decide, na ordem em que aparecem.
    let mut variaveis: std::collections::HashSet<String> = alvos_de_appto(texto);
    for m in macros.values() {
        variaveis.extend(alvos_de_appto(&m.corpo));
    }
    (macros, variaveis)
}

/// Quantos bytes a releitura na mesma passada pode copiar ao todo: a macro que chama a si mesma (e
/// cresce a cada volta) não trava a leitura; passado isso, o resto é aberto na passada seguinte.
const RELEITURAS: usize = 256 << 20;
/// O que, no texto de uma macro ou do começo de um ambiente, lê ou anda um contador.
const COM_CONTADOR: [&str; 7] = ["stepcounter", "\\arabic{", "\\roman{", "\\Roman{", "\\alph{", "\\Alph{", "\\the"];

/// `s` sem os blocos de `verbatim`/`lstlisting`/`minted` (o código passa como está, não conta).
fn sem_literais(s: &str) -> String {
    let mut saida = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(p) = s[i..].find("\\begin{") {
        saida.push_str(&s[i..i + p]);
        i += p;
        let k = literal_inteiro(&s[i..]).unwrap_or(1);
        if k == 1 {
            saida.push('\\');
        } else if let Some(r) = s[i..i + k].strip_prefix("\\begin{lstlisting}") {
            // As opções ficam (sem o código): a `caption` e o `label=` numeram a listagem para o `\ref`.
            let o = opcional(r).map_or(0, |o| o.1);
            saida.push_str(&s[i..i + k - r.len() + o]);
            saida.push_str("\\end{lstlisting}");
        }
        i += k;
    }
    saida.push_str(&s[i..]);
    saida
}

/// O tamanho de um `\\begin{verbatim}…\\end{verbatim}` (e `Verbatim`, `lstlisting`, `minted`) no começo de `s`.
fn literal_inteiro(s: &str) -> Option<usize> {
    let nome = ["verbatim", "Verbatim", "lstlisting", "minted"].into_iter().find(|n| s.strip_prefix("\\begin{").is_some_and(|r| r.starts_with(n) && r[n.len()..].starts_with('}')))?;
    let fim = format!("\\end{{{nome}}}");
    s.find(&fim).map(|f| f + fim.len())
}

fn expandir_macros(mut texto: String, macros: &HashMap<String, MacroDef>) -> String {
    let (mut macros, variaveis) = macros_iniciais(macros, &texto);
    let mut contadores: HashMap<String, u32> = HashMap::new();
    // O `\ifx` só é decidido quando o texto parou de mudar: antes disso um `\def` ainda pode aparecer.
    let mut decidir = false;
    // A macro que chama a si mesma várias vezes cresce sem fim: passado o teto, o resto fica sem expandir.
    let teto = (texto.len() * 16).clamp(256 << 10, 8 << 20);
    let mut estourou = false;
    let mut relidos = 0usize;
    let preambulo = texto[..texto.find("\\begin{document}").unwrap_or(texto.len())].to_string();
    for _ in 0..20 {
        let mut mudou = false;
        let mut saida = String::with_capacity(texto.len());
        let mut i = 0;
        // As divisões são contadas de novo a cada passada, na ordem do texto.
        for d in ["chapter", "section", "subsection"] {
            contadores.insert(d.into(), 0);
        }
        while i < texto.len() {
            if saida.len() > teto {
                saida.push_str(&texto[i..]);
                estourou = true;
                break;
            }
            let resto = &texto[i..];
            if resto.starts_with('\\') {
                let definicao = definicao_tex(resto).map(|(nome, args, corpo, k)| (nome.to_string(), MacroDef { args, corpo: corpo.to_string(), ..MacroDef::default() }, k));
                if let Some((chave, def, k)) = definicao.or_else(|| definicao_latex(resto)) {
                    definir(&mut macros, resto, chave, def);
                    i += k;
                    continue;
                }
                let (nome, n) = comando(resto);
                // O código de `verbatim`/`lstlisting` passa como está (o `\renewcommand` de um exemplo não vale), e
                // as listas do `etoolbox` só são abertas na passada que decide.
                if let Some(k) = literal_inteiro(resto).or_else(|| (variaveis.contains(nome) && !decidir).then_some(n)) {
                    saida.push_str(&resto[..k]);
                    i += k;
                    continue;
                }
                if matches!(nome, "chapter" | "section" | "subsection") && !texto[i + n..].starts_with('*') {
                    passar_contador(&mut contadores, &macros, nome);
                }
                if let Some(passo) = registrador(nome, &texto[i + n..], &mut contadores).or_else(|| contador(nome, &texto[i + n..], &mut contadores, &macros)).or_else(|| etoolbox(nome, &texto[i + n..], &mut macros, decidir)).or_else(|| condicional_xparse(nome, &texto[i + n..])).or_else(|| condicional_newif(nome, &texto[i + n..], &mut macros)).or_else(|| xstring(nome, &texto[i + n..])).or_else(|| laco(nome, &texto[i + n..], &macros)).or_else(|| testes_do_kernel(nome, &texto[i + n..], &macros, &preambulo, decidir)).or_else(|| caixa_guardada(nome, &texto[i + n..], &mut macros)).or_else(|| arvore(nome, &texto[i + n..])).or_else(|| primitivas(nome, &texto[i + n..])) {
                    match passo {
                        Passo::Pular(k) => i += n + k,
                        Passo::Copiar(k) => {
                            saida.push_str(&texto[i..i + n + k]);
                            i += n + k;
                            continue;
                        }
                        // O que saiu é lido de novo já nesta passada, na ordem (o TeX também faz assim).
                        Passo::Trocar(novo, k) => texto.replace_range(i..i + n + k, &novo),
                    }
                    mudou = true;
                    continue;
                }
                if nome == "ifx" {
                    if let Some((ramo, k)) = decidir.then(|| decidir_ifx(&texto[i + n..], &macros)).flatten() {
                        saida.push_str(&ramo);
                        i += n + k;
                        mudou = true;
                        continue;
                    }
                    let k = fim_do_ifx(&texto, i + n);
                    saida.push_str(&texto[i..k]);
                    i = k;
                    continue;
                }
                let aberto = ambiente_novo(nome, &texto[i + n..], &macros).map(|(t, k)| (t, k, nome == "end", nome == "begin")).or_else(|| {
                    let m = macros.get(nome).filter(|m| m.fim.is_none())?;
                    // O `*` do `s` do xparse: o nome já o comeu; os argumentos são lidos a partir dele.
                    let estrela = usize::from(m.padroes.first().is_some_and(|p| p.as_deref() == Some(ESTRELA)) && texto[i..i + n].ends_with('*'));
                    // `\newcommand\f{\@ifstar{…}{…}}`: o `*` de `\f*` fica para o `\@ifstar` do corpo.
                    let devolve = if m.args == 0 && texto[i..i + n].ends_with('*') && m.corpo.contains("\\Arrobaifstar") { "*" } else { "" };
                    argumentos_do_uso(m, &texto[i + n - estrela..]).map(|(args, k)| (substituir_argumentos(&m.corpo, &args) + devolve, k - estrela, false, false))
                });
                if let Some((novo, k, fim, comeco)) = aberto {
                    mudou = true;
                    // Lido já nesta passada, na ordem (como o TeX): o começo de um ambiente (o `\resumoname` dele é
                    // o daquele ponto), a macro que define outra e a que mexe num contador.
                    let agora = comeco || novo.contains("\\def") || COM_CONTADOR.iter().any(|c| novo.contains(c));
                    if !fim && relidos < RELEITURAS && agora {
                        relidos += texto.len();
                        texto.replace_range(i..i + n + k, &novo);
                        continue;
                    }
                    if fim {
                        saida.push_str(&novo);
                    } else {
                        colar(&mut saida, &novo);
                    }
                    i += n + k;
                    continue;
                }
            }
            let c = resto.chars().next().unwrap_or(' ');
            saida.push(c);
            i += c.len_utf8();
        }
        texto = saida;
        if estourou {
            break;
        }
        match (mudou, decidir) {
            (false, true) => break,
            (false, false) => decidir = true,
            (true, _) => decidir = false,
        }
    }
    texto
}

/// O código com cada tabulação trocada por espaços até a próxima parada (a cada `passo` colunas).
fn sem_tabulacao(codigo: &str, passo: usize) -> String {
    if !codigo.contains('\t') {
        return codigo.to_string();
    }
    let passo = if passo == 0 { 8 } else { passo };
    let mut saida = String::with_capacity(codigo.len());
    let mut coluna = 0;
    for c in codigo.chars() {
        match c {
            '\t' => {
                let n = passo - coluna % passo;
                saida.extend(std::iter::repeat(' ').take(n));
                coluna += n;
            }
            '\n' => {
                saida.push(c);
                coluna = 0;
            }
            _ => {
                saida.push(c);
                coluna += 1;
            }
        }
    }
    saida
}

/// `comando` aparece em `texto` fora de qualquer `{…}`.
fn fora_de_grupo(texto: &str, comando: &str) -> bool {
    let mut prof = 0i32;
    let mut escapado = false;
    for (i, c) in texto.char_indices() {
        // `\{` e `\}` são as chaves escritas (o `literate=` do `listings`), não grupo.
        if std::mem::take(&mut escapado) {
            continue;
        }
        match c {
            '{' => prof += 1,
            '}' => prof -= 1,
            '\\' if prof == 0 && texto[i..].starts_with(comando) && !texto[i + comando.len()..].starts_with(char::is_alphabetic) => return true,
            '\\' => escapado = true,
            _ => {}
        }
    }
    false
}

/// O que fazer com um comando lido na expansão.
enum Passo {
    /// Some com `k` bytes depois do comando.
    Pular(usize),
    /// Passa como está (o comando e `k` bytes).
    Copiar(usize),
    /// Vira o texto dado, lido de novo.
    Trocar(String, usize),
}

/// As listas que o `\appto`/`\eappto` do `etoolbox` vão enchendo.
fn alvos_de_appto(s: &str) -> std::collections::HashSet<String> {
    let mut alvos = std::collections::HashSet::new();
    for (p, _) in s.match_indices("appto") {
        let depois = s[p + 5..].trim_start();
        if s[..p].ends_with(['\\', 'e', 'g', 'x']) && depois.starts_with('\\') {
            alvos.insert(comando(depois).0.to_string());
        }
    }
    alvos
}

/// Um contador que andou zera os filhos (`\newcounter{caso}[section]` e as divisões abaixo).
fn passar_contador(contadores: &mut HashMap<String, u32>, macros: &HashMap<String, MacroDef>, nome: &str) {
    *contadores.entry(nome.to_string()).or_default() += 1;
    let filhos: Vec<String> = macros.iter().filter(|(k, m)| k.starts_with("@contador:") && m.corpo == nome).map(|(k, _)| k[10..].to_string()).collect();
    for f in filhos {
        contadores.insert(f, 0);
    }
    let abaixo: &[&str] = match nome {
        "chapter" => &["section", "subsection"],
        "section" => &["subsection"],
        _ => &[],
    };
    for f in abaixo {
        contadores.insert(f.to_string(), 0);
    }
}

/// Os registradores de número do TeX: `\newcount\n`, `\n=5`, `\advance\n by 2`, `\multiply`, `\divide`
/// e o valor no `\the\n`/`\number\n`. Guardados com os contadores, com a `\` no nome.
/// shortcut: sem valores negativos (o contador é sem sinal); usar `i64` se aparecer conta abaixo de zero.
fn registrador(nome: &str, depois: &str, contadores: &mut HashMap<String, u32>) -> Option<Passo> {
    let esp = |t: &str| t.len() - t.trim_start().len();
    let registro = |t: &str| -> Option<(String, usize)> {
        let e = esp(t);
        t[e..].starts_with('\\').then(|| comando(&t[e..])).map(|(n, k)| (format!("\\{n}"), e + k))
    };
    let inteiro = |t: &str| -> Option<(i64, usize)> {
        let e = esp(t);
        let r = t[e..].strip_prefix('=').unwrap_or(&t[e..]);
        let e = t.len() - r.len() + esp(r);
        let n = t[e..].char_indices().take_while(|&(i, c)| c.is_ascii_digit() || (i == 0 && c == '-')).count();
        let k = e + n;
        Some((t[e..k].parse().ok()?, k + usize::from(t[k..].starts_with(' '))))
    };
    let guardar = |v: i64| u32::try_from(v.max(0)).unwrap_or(u32::MAX);
    match nome {
        "newcount" => {
            let (r, k) = registro(depois)?;
            contadores.insert(r, 0);
            Some(Passo::Pular(k))
        }
        "advance" | "multiply" | "divide" => {
            let (r, mut k) = registro(depois)?;
            let atual = i64::from(*contadores.get(&r)?);
            let e = esp(&depois[k..]);
            if depois[k + e..].starts_with("by") {
                k += e + 2;
            }
            let (v, n) = inteiro(&depois[k..])?;
            let novo = match nome {
                "advance" => atual + v,
                "multiply" => atual * v,
                _ if v != 0 => atual / v,
                _ => atual,
            };
            contadores.insert(r, guardar(novo));
            Some(Passo::Pular(k + n))
        }
        "the" | "number" => {
            let (r, k) = registro(depois)?;
            let v = contadores.get(&r)?;
            let espaco = if depois[k..].starts_with(char::is_alphabetic) { " " } else { "" };
            Some(Passo::Trocar(format!("{v}{espaco}"), k))
        }
        // `\n=5`/`\n 5`: só um comando seguido de `=` ou de número pode ser a atribuição (o nome só é montado aí).
        _ if depois.trim_start().starts_with(|c: char| c == '=' || c == '-' || c.is_ascii_digit()) && contadores.contains_key(&format!("\\{nome}")) => {
            let (v, k) = inteiro(depois)?;
            contadores.insert(format!("\\{nome}"), guardar(v));
            Some(Passo::Pular(k))
        }
        _ => None,
    }
}

/// `\refstepcounter{c}`, `\arabic{c}` (e `\roman`, `\alph`…) e `\thec` de um contador do texto.
fn contador(nome: &str, depois: &str, contadores: &mut HashMap<String, u32>, macros: &HashMap<String, MacroDef>) -> Option<Passo> {
    let existe = |c: &str| contadores.contains_key(c) || macros.contains_key(&format!("@contador:{c}"));
    match nome {
        // A moldura do `framed` por dentro, lida já nesta passada: o título é o do `\def` logo antes dela,
        // não o do último ambiente do texto.
        "MakeFramed" => grupo(depois).map(|(_, k)| Passo::Trocar("\\begin{framed}\\textbf{\\FrameArrobaLab}\\par ".into(), k)),
        // O ramo escolhido é lido já nesta passada: o `\setcounter` dele vem antes do `\arabic` seguinte.
        "ifnum" => decidir_ifnum(depois).map(|(ramo, k)| Passo::Trocar(ramo, k)),
        // O valor escrito (`\setcounter{c}{1}`); outro (`\value{x}`) só some.
        "setcounter" | "addtocounter" => {
            let (g, k) = grupos(depois, 2)?;
            let c = g[0].trim();
            existe(c).then_some(())?;
            if let Ok(v) = g[1].trim().parse::<i64>() {
                let atual = contadores.entry(c.to_string()).or_default();
                *atual = u32::try_from(if nome == "setcounter" { v } else { i64::from(*atual) + v }).unwrap_or(0);
            }
            Some(Passo::Pular(k))
        }
        // `\the\value{c}` = o número, como `\arabic{c}`.
        "the" if depois.starts_with("\\value") => grupo(&depois[6..]).map(|(c, k)| Passo::Trocar(format!("\\arabic{{{c}}}"), 6 + k)),
        "refstepcounter" | "stepcounter" => {
            let (c, k) = grupo(depois)?;
            existe(c.trim()).then_some(())?;
            passar_contador(contadores, macros, c.trim());
            Some(Passo::Pular(k))
        }
        "arabic" | "roman" | "Roman" | "alph" | "Alph" | "fnsymbol" => {
            let (c, k) = grupo(depois)?;
            existe(c.trim()).then_some(())?;
            let v = contadores.get(c.trim()).copied().unwrap_or(0);
            // Os símbolos das notas do LaTeX, na ordem dele.
            if nome == "fnsymbol" {
                let simbolo = ["*", "†", "‡", "§", "¶", "‖", "**", "††", "‡‡"].get((v as usize).wrapping_sub(1)).copied().unwrap_or("");
                return Some(Passo::Trocar(simbolo.to_string(), k));
            }
            let marca = match nome {
                "arabic" => "#1",
                "roman" => "#i",
                "Roman" => "#I",
                "alph" => "#a",
                _ => "#A",
            };
            Some(Passo::Trocar(featherdocs_core::paginacao::rotulo_do_modelo(&format!("|{marca}"), v)?, k))
        }
        _ => {
            let c = nome.strip_prefix("the")?;
            if macros.contains_key(nome) || !existe(c) {
                return None;
            }
            // `\thesubsection` = "seção.subseção", como no `article`.
            let v = match c {
                "subsection" => format!("{}.{}", contadores.get("section").copied().unwrap_or(0), contadores.get(c).copied().unwrap_or(0)),
                _ => contadores.get(c).copied().unwrap_or(0).to_string(),
            };
            let espaco = if depois.starts_with(char::is_alphabetic) { " " } else { "" };
            Some(Passo::Trocar(format!("{v}{espaco}"), 0))
        }
    }
}

/// Os registros do TeX que um pacote muda com `\parskip=…`; o FeatherDocs tem os próprios espaços.
const REGISTROS: &[&str] = &[
    "hbadness", "vbadness", "hfuzz", "vfuzz", "overfullrule", "parskip", "parindent", "baselineskip", "tolerance", "pretolerance", "emergencystretch",
    "clubpenalty", "widowpenalty", "displaywidowpenalty", "interlinepenalty", "brokenpenalty", "hyphenpenalty", "exhyphenpenalty", "linepenalty", "lineskip",
    "lineskiplimit", "topskip", "footskip", "headheight", "headsep", "abovedisplayskip", "belowdisplayskip", "columnsep", "marginparwidth",
    // As medidas da página e das tabelas mudadas no meio do texto (`\topmargin=0pt`): o valor não é texto.
    "topmargin", "evensidemargin", "oddsidemargin", "hoffset", "voffset", "pdfpagewidth", "pdfpageheight", "pdfminorversion", "pdfcompresslevel",
    "columnseprule", "multicolsep", "marginparsep", "tabcolsep", "arraycolsep", "arrayrulewidth", "doublerulesep", "fboxsep", "fboxrule", "textheight", "textwidth",
    "leftskip", "rightskip", "parfillskip",
];

/// O valor de uma atribuição do TeX (`=0.3\baselineskip`, `by 0pt plus 2pt`, `=10000`): quantos bytes.
fn valor_tex(s: &str) -> Option<usize> {
    let pular = |s: &str, k: usize| k + s[k..].len() - s[k..].trim_start().len();
    let mut k = pular(s, 0);
    for prefixo in ["=", "by "] {
        if s[k..].starts_with(prefixo) {
            k = pular(s, k + prefixo.len());
        }
    }
    let dimensao = |k: usize| -> Option<usize> {
        let t = &s[k..];
        let num = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'))).unwrap_or(t.len());
        let resto = &t[num..];
        if resto.starts_with('\\') {
            return Some(k + num + comando(resto).1);
        }
        if num == 0 {
            return None;
        }
        let unidade = resto.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(resto.len());
        let unidade = if matches!(&resto[..unidade], "pt" | "mm" | "cm" | "in" | "em" | "ex" | "bp" | "pc" | "sp" | "fil" | "fill" | "filll") { unidade } else { 0 };
        Some(k + num + unidade)
    };
    k = dimensao(k)?;
    for extra in ["plus", "minus"] {
        let j = pular(s, k);
        if s[j..].starts_with(extra) {
            if let Some(f) = dimensao(pular(s, j + extra.len())) {
                k = f;
            }
        }
    }
    Some(k)
}

/// O texto de uma condição do `ifthen` com as macros sem argumento abertas (`\listadepresentes`).
fn valor_de(s: &str, macros: &HashMap<String, MacroDef>) -> String {
    let mut v = s.to_string();
    for _ in 0..10 {
        let mut novo = String::with_capacity(v.len());
        let mut i = 0;
        while i < v.len() {
            let r = &v[i..];
            if r.starts_with('\\') {
                let (nome, n) = comando(r);
                if let Some(m) = macros.get(nome).filter(|m| m.args == 0 && m.fim.is_none()) {
                    novo.push_str(&m.corpo);
                    i += n;
                    continue;
                }
            }
            let c = r.chars().next().unwrap_or(' ');
            novo.push(c);
            i += c.len_utf8();
        }
        if novo == v {
            break;
        }
        v = novo;
    }
    v.trim().to_string()
}

/// `\equal{a}{b}`, `\isempty{x}`, `\isodd{n}`, `n<m`/`n=m`/`n>m`, com `\not`, `\and` e `\or`, do
/// `ifthen`; `None` se a condição não é dessas.
fn condicao(c: &str, macros: &HashMap<String, MacroDef>) -> Option<bool> {
    let c = c.trim();
    for (op, e) in [("\\or", false), ("\\OR", false), ("\\and", true), ("\\AND", true)] {
        if let Some((a, b)) = c.split_once(op).filter(|(_, b)| !b.starts_with(char::is_alphabetic)) {
            let (a, b) = (condicao(a, macros)?, condicao(b, macros)?);
            return Some(if e { a && b } else { a || b });
        }
    }
    if let Some(resto) = c.strip_prefix("\\NOT").or_else(|| c.strip_prefix("\\not")) {
        return condicao(resto, macros).map(|v| !v);
    }
    if !c.starts_with('\\') {
        let p = c.find(['<', '=', '>'])?;
        let (a, b) = (valor_de(&c[..p], macros).trim().parse::<i64>().ok()?, valor_de(&c[p + 1..], macros).trim().parse::<i64>().ok()?);
        return Some(match &c[p..=p] {
            "<" => a < b,
            "=" => a == b,
            _ => a > b,
        });
    }
    let (nome, n) = comando(c);
    let depois = &c[n..];
    match nome {
        "equal" => {
            let (a, k) = grupo(depois)?;
            let (b, j) = grupo(&depois[k..])?;
            depois[k + j..].trim().is_empty().then(|| valor_de(a, macros) == valor_de(b, macros))
        }
        "isodd" => {
            let (a, k) = grupo(depois)?;
            depois[k..].trim().is_empty().then_some(valor_de(a, macros).trim().parse::<i64>().ok()? % 2 != 0)
        }
        "isempty" => {
            let (a, k) = grupo(depois)?;
            depois[k..].trim().is_empty().then(|| valor_de(a, macros).is_empty())
        }
        // `\lengthtest{1cm < 20pt}`: só com medidas escritas (não `\textwidth`).
        "lengthtest" => {
            let (t, k) = grupo(depois)?;
            let p = t.find(['<', '=', '>'])?;
            let (a, b) = (dimensao(&t[..p], Classe::default())?, dimensao(&t[p + 1..], Classe::default())?);
            depois[k..].trim().is_empty().then(|| match &t[p..=p] {
                "<" => a < b,
                "=" => (a - b).abs() < 0.01,
                _ => a > b,
            })
        }
        "boolean" => {
            let (b, k) = grupo(depois)?;
            depois[k..].trim().is_empty().then_some(!macros.get(&format!("@if:{}", b.trim()))?.corpo.is_empty())
        }
        _ => None,
    }
}

/// `n` grupos `{…}` seguidos.
fn grupos(s: &str, n: usize) -> Option<(Vec<&str>, usize)> {
    let mut k = 0;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let (g, j) = grupo(&s[k..])?;
        v.push(g);
        k += j;
    }
    Some((v, k))
}

/// Texto de enchimento do `\lipsum`: o parágrafo `n` tem o tamanho (em letras) do `n` do pacote, para
/// a página quebrar no mesmo lugar; as palavras são as nossas, a partir de um ponto que muda com `n`.
fn lipsum(n: usize) -> String {
    const PARAGRAFOS: [&str; 5] = [
        "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Integer posuere erat a ante venenatis dapibus, sed vehicula nisi tincidunt. Curabitur blandit tempus porttitor, nulla vitae elit libero, a pharetra augue. Donec ullamcorper nulla non metus auctor fringilla.",
        "Nulla facilisi. Aenean lacinia bibendum nulla sed consectetur. Praesent commodo cursus magna, vel scelerisque nisl consectetur et. Maecenas faucibus mollis interdum, cras mattis consectetur purus sit amet fermentum. Etiam porta sem malesuada magna mollis euismod.",
        "Vestibulum id ligula porta felis euismod semper. Morbi leo risus, porta ac consectetur ac, vestibulum at eros. Fusce dapibus, tellus ac cursus commodo, tortor mauris condimentum nibh, ut fermentum massa justo sit amet risus. Sed posuere consectetur est at lobortis.",
        "Cum sociis natoque penatibus et magnis dis parturient montes, nascetur ridiculus mus. Duis mollis, est non commodo luctus, nisi erat porttitor ligula, eget lacinia odio sem nec elit. Nullam quis risus eget urna mollis ornare vel eu leo.",
        "Pellentesque ornare sem lacinia quam venenatis vestibulum. Vivamus sagittis lacus vel augue laoreet rutrum faucibus dolor auctor. Integer posuere erat a ante venenatis dapibus posuere velit aliquet. Donec id elit non mi porta gravida at eget metus.",
    ];
    // O tamanho de cada um dos 150 parágrafos do `lipsum.ltd.tex` (só a medida, não o texto).
    const TAMANHOS: [usize; 150] = [
        867, 550, 711, 488, 711, 552, 634, 646, 867, 564, 397, 573, 412, 820, 614, 629, 511, 712, 490, 570, 683, 594, 453, 544, 734, 554, 471, 487,
        856, 673, 602, 549, 614, 442, 650, 770, 858, 634, 439, 787, 637, 710, 430, 1058, 928, 566, 360, 558, 447, 527, 600, 567, 758, 525, 576, 425,
        398, 579, 759, 802, 611, 513, 580, 625, 355, 313, 723, 405, 523, 832, 719, 619, 589, 555, 305, 825, 857, 408, 486, 1041, 621, 649, 487, 599,
        571, 787, 543, 508, 518, 948, 621, 449, 695, 963, 535, 911, 777, 884, 1040, 576, 313, 550, 344, 568, 580, 853, 603, 446, 877, 462, 563, 745,
        658, 376, 380, 607, 501, 559, 586, 889, 335, 546, 662, 770, 931, 757, 496, 439, 613, 398, 481, 495, 324, 520, 708, 508, 450, 458, 663, 443,
        567, 647, 478, 393, 575, 643, 904, 556, 597, 491
    ];
    let palavras: Vec<&str> = PARAGRAFOS.iter().flat_map(|p| p.split(' ')).collect();
    let i = n.saturating_sub(1) % TAMANHOS.len();
    let mut texto = String::new();
    for w in palavras.iter().cycle().skip(i * 37 % palavras.len()) {
        if !texto.is_empty() && texto.len() + 1 + w.len() > TAMANHOS[i] {
            break;
        }
        if !texto.is_empty() {
            texto.push(' ');
        }
        texto.push_str(w);
    }
    let texto = texto.trim_end_matches([',', '.']);
    let mut c = texto.chars();
    c.next().map_or(String::new(), |p| format!("{}{}.", p.to_uppercase(), c.as_str()))
}

/// Os comandos do `etoolbox`/`ifthen`/`lipsum`, as atribuições do TeX e os erros de pacote, que mudam
/// o texto antes da leitura. `depois` é o que vem logo depois do comando.
/// `\\IfValueTF{#1}{sim}{não}`, `\\IfNoValueTF`, `\\IfBlankTF` (e as formas `T`/`F` de um ramo só) do
/// `xparse`. O `o` sem valor chega vazio (ver `especificacao_xparse`): vazio = sem valor.
fn condicional_xparse(nome: &str, depois: &str) -> Option<Passo> {
    let resto = nome.strip_prefix("If")?;
    let (teste, ramos) = ["NoValue", "Value", "Blank", "Boolean"].iter().find_map(|t| resto.strip_prefix(t).map(|r| (*t, r)))?;
    if !matches!(ramos, "TF" | "T" | "F") {
        return None;
    }
    let (arg, mut k) = grupo(depois)?;
    let (sim, a) = if ramos.contains('T') { grupo(&depois[k..])? } else { ("", 0) };
    k += a;
    let (nao, b) = if ramos.contains('F') { grupo(&depois[k..])? } else { ("", 0) };
    k += b;
    let vazio = arg.trim().is_empty();
    let verdade = match teste {
        "Value" => !vazio,
        "Boolean" => arg.trim() == "\\BooleanTrue",
        _ => vazio,
    };
    Some(Passo::Trocar(if verdade { sim } else { nao }.to_string(), k))
}

fn etoolbox(nome: &str, depois: &str, macros: &mut HashMap<String, MacroDef>, decidir: bool) -> Option<Passo> {
    let alvo = |t: &str| -> Option<(String, usize)> {
        let s = t.trim_start();
        let espacos = t.len() - s.len();
        if s.starts_with('\\') {
            let (n, k) = comando(s);
            return Some((n.to_string(), espacos + k));
        }
        let (g, k) = grupo(t)?;
        Some((g.trim().trim_start_matches('\\').to_string(), k))
    };
    Some(match nome {
        "PackageError" | "ClassError" | "GenericError" => Passo::Pular(grupos(depois, 3)?.1),
        "PackageWarning" | "ClassWarning" | "PackageInfo" | "ClassInfo" | "PackageWarningNoLine" => Passo::Pular(grupos(depois, 2)?.1),
        // O `\date{…}` redefine o `\@date` dali em diante (a classe que fez `\def\@date{\today}` antes perde).
        "date" | "title" | "author" => {
            let o = opcional(depois).filter(|_| depois.trim_start().starts_with('[')).map_or(0, |o| o.1);
            let (g, k) = grupo(&depois[o..])?;
            macros.insert(format!("Arroba{nome}"), MacroDef { corpo: g.to_string(), ..MacroDef::default() });
            Passo::Pular(o + k)
        }
        // A capa do `beamer` é a do `\maketitle`.
        // (O `\titlepage` que o documento redefine vale o dele.)
        "titlepage" if !macros.contains_key("titlepage") => Passo::Trocar("\\maketitle ".into(), 0),
        // Os ganchos do começo valem como escritos ali (depois do `\begin{document}`, rodam na hora).
        "AtBeginDocument" | "AtEndPreamble" | "AfterEndPreamble" => grupo(depois).map(|(g, k)| Passo::Trocar(g.to_string(), k))?,
        // shortcut: o `\AtEndDocument{…}` é descartado; tratar se aparecer conteúdo visível no fim.
        "AtEndDocument" => Passo::Pular(grupo(depois)?.1),
        // `\scalebox{h}[v]{…}`: a escala vertical à parte não muda o texto.
        "scalebox" => {
            let (f, a) = grupo(depois)?;
            let (_, b) = opcional(&depois[a..]).filter(|_| depois[a..].starts_with('['))?;
            Passo::Trocar(format!("\\scalebox{{{f}}}"), a + b)
        }
        "advance" => {
            let (_, k) = alvo(depois)?;
            Passo::Pular(k + valor_tex(&depois[k..])?)
        }
        _ if REGISTROS.contains(&nome) && depois.trim_start().starts_with(|c: char| c == '=' || c.is_ascii_digit()) => Passo::Pular(valor_tex(depois)?),
        // `\lower2pt\hbox{…}`: só a caixa fica (o deslocamento é de poucos pontos).
        "lower" | "raise" | "moveleft" | "moveright" | "vskip" | "hskip" => Passo::Pular(valor_tex(depois)?),
        // As sobreposições do `beamer` (`\uncover<2->{…}`, `\onslide<3>`): o conteúdo, de uma vez.
        "uncover" | "only" | "visible" | "invisible" | "onslide" | "alert" if depois.starts_with('<') => {
            let f = depois.find('>')? + 1;
            match nome {
                "onslide" => Passo::Pular(f),
                "alert" => Passo::Trocar("\\alert".into(), f),
                _ => grupo(&depois[f..]).map(|(g, k)| Passo::Trocar(g.to_string(), f + k))?,
            }
        }
        // `\rule[elevação]{l}{a}`: a elevação não muda o traço no FeatherDocs.
        "rule" if depois.starts_with('[') => Passo::Trocar("\\rule".into(), opcional(depois)?.1),
        // `\pagebreak[2]`: a força da sugestão não muda a quebra; `\nopagebreak`/`\nolinebreak` somem.
        // shortcut: `\footnote[3]{…}` sai com o número da vez (o `[3]` não é guardado); guardar se aparecer nota numerada à mão.
        "footnote" | "endnote" if depois.starts_with('[') => Passo::Trocar(format!("\\{nome}"), opcional(depois)?.1),
        "pagebreak" if depois.starts_with('[') => Passo::Trocar("\\pagebreak".into(), opcional(depois)?.1),
        "nopagebreak" | "nolinebreak" => Passo::Pular(opcional(depois).filter(|_| depois.starts_with('[')).map_or(0, |o| o.1)),
        "lipsum" => {
            let (faixa, k) = opcional(depois).unwrap_or(("1-7", 0));
            let (a, b) = faixa.split_once('-').unwrap_or((faixa, faixa));
            let a: usize = a.trim().parse().unwrap_or(1);
            let b: usize = b.trim().parse().unwrap_or(a).clamp(a, a + 50);
            let texto: Vec<String> = (a..=b).map(lipsum).collect();
            Passo::Trocar(format!("{}\\par ", texto.join("\\par ")), k)
        }
        // `blindtext`: o texto de enchimento é o do `lipsum` (qualquer um serve); `\Blindtext[n][m]`, n parágrafos.
        "blindtext" | "Blindtext" => {
            let (n, mut k) = opcional(depois).map_or((if nome == "blindtext" { 1 } else { 5 }, 0), |(o, k)| (o.trim().parse().unwrap_or(1).clamp(1, 50), k));
            k += opcional(&depois[k..]).filter(|_| depois[k..].starts_with('[')).map_or(0, |o| o.1);
            Passo::Trocar(format!("\\lipsum[1-{n}]"), k)
        }
        "blinddocument" | "Blinddocument" => Passo::Trocar("\\section{Lorem ipsum}\\lipsum[1-2]\\subsection{Dolor sit amet}\\lipsum[3]\\begin{itemize}\\item Lorem\\item Ipsum\\end{itemize}\\lipsum[4]".into(), 0),
        "csuse" => {
            let (g, k) = grupo(depois)?;
            let espaco = if depois[k..].starts_with(char::is_alphabetic) { " " } else { "" };
            Passo::Trocar(format!("\\{}{espaco}", g.trim()), k)
        }
        "csdef" | "csgdef" | "csedef" | "csxdef" => {
            let (v, k) = grupos(depois, 2)?;
            macros.insert(v[0].trim().to_string(), MacroDef { corpo: v[1].to_string(), ..MacroDef::default() });
            Passo::Pular(k)
        }
        "appto" | "eappto" | "gappto" | "xappto" => {
            let (n, k) = alvo(depois)?;
            let (g, j) = grupo(&depois[k..])?;
            macros.entry(n).or_default().corpo.push_str(g);
            Passo::Pular(k + j)
        }
        "ifdefempty" | "ifcsempty" | "ifdefvoid" | "ifcsvoid" => {
            let (n, k) = alvo(depois)?;
            let (ramos, j) = grupos(&depois[k..], 2)?;
            if !decidir {
                return Some(Passo::Copiar(k + j));
            }
            let vazio = macros.get(&n).map_or(true, |m| m.corpo.trim().is_empty());
            Passo::Trocar(ramos[if vazio { 0 } else { 1 }].to_string(), k + j)
        }
        "ifthenelse" => {
            let (v, k) = grupos(depois, 3)?;
            if !decidir {
                return Some(Passo::Copiar(k));
            }
            // A condição que não sabemos decidir fica como está (e vai para o aviso).
            let Some(sim) = condicao(v[0], macros) else { return Some(Passo::Copiar(k)) };
            Passo::Trocar(v[if sim { 1 } else { 2 }].to_string(), k)
        }
        _ => return None,
    })
}

/// Junta `texto` ao fim de `saida`: se ela acaba num comando (`\noindent`) e o texto começa com letra,
/// um espaço os mantém separados (no TeX já eram dois tokens).
fn colar(saida: &mut String, texto: &str) {
    let antes = saida.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if antes.ends_with('\\') && antes.len() + 1 < saida.len() && texto.starts_with(|c: char| c.is_alphabetic()) {
        saida.push(' ');
    }
    saida.push_str(texto);
}

/// `\ifx\a\b sim\else não\fi` (o texto começa logo depois do `\ifx`): iguais se as duas macros, abertas
/// até o fim, dão o mesmo texto. Devolve o ramo e quanto foi lido; `None` se não achou o `\fi`.
fn decidir_ifx(texto: &str, macros: &HashMap<String, MacroDef>) -> Option<(String, usize)> {
    let token = |t: &str| -> Option<(String, usize)> {
        let espacos = t.len() - t.trim_start().len();
        let t = t.trim_start();
        if t.starts_with('\\') {
            let (nome, n) = comando(t);
            let mut valor = format!("\\{nome}");
            // Abre as macros sem argumento (o `\let` vira um apelido) até chegar no texto.
            for _ in 0..10 {
                let Some(m) = valor.strip_prefix('\\').filter(|v| v.chars().all(|c| c.is_ascii_alphabetic())).and_then(|v| macros.get(v)).filter(|m| m.args == 0 && m.fim.is_none()) else { break };
                valor = m.corpo.trim().to_string();
            }
            Some((valor, espacos + n))
        } else {
            let c = t.chars().next()?;
            Some((c.to_string(), espacos + c.len_utf8()))
        }
    };
    let (a, ka) = token(texto)?;
    let (b, kb) = token(&texto[ka..])?;
    ramo_do_if(texto, ka + kb, a == b)
}

/// `\ifnum3>0 sim\else não\fi` com os dois números já escritos (o `#1` aberto); `None` se um lado
/// é registrador ou contador, que fica como está.
fn decidir_ifnum(texto: &str) -> Option<(String, usize)> {
    let numero = |t: &str| -> Option<(i64, usize)> {
        let espacos = t.len() - t.trim_start().len();
        let t = t.trim_start();
        let n = t.char_indices().take_while(|&(i, c)| c.is_ascii_digit() || (i == 0 && c == '-')).count();
        Some((t[..n].parse().ok()?, espacos + n))
    };
    let (a, ka) = numero(texto)?;
    let espacos = texto[ka..].len() - texto[ka..].trim_start().len();
    let op = texto[ka + espacos..].chars().next().filter(|c| matches!(c, '<' | '=' | '>'))?;
    let (b, kb) = numero(&texto[ka + espacos + 1..])?;
    let verdade = match op {
        '<' => a < b,
        '=' => a == b,
        _ => a > b,
    };
    ramo_do_if(texto, ka + espacos + 1 + kb, verdade)
}

/// As caixas guardadas: `\newsavebox{\c}`, `\sbox{\c}{…}`/`\savebox{\c}[larg]{…}` e o ambiente `lrbox`
/// guardam o conteúdo; o `\usebox{\c}` o escreve ali.
/// shortcut: a largura do `\savebox` não é seguida; o conteúdo sai no tamanho dele.
fn caixa_guardada(nome: &str, depois: &str, macros: &mut HashMap<String, MacroDef>) -> Option<Passo> {
    let chave = |c: &str| format!("@caixa:{}", c.trim().trim_start_matches('\\'));
    match nome {
        "newsavebox" => Some(Passo::Pular(grupo(depois)?.1)),
        "sbox" | "savebox" => {
            let (c, a) = grupo(depois)?;
            let o = opcional(&depois[a..]).filter(|_| depois[a..].trim_start().starts_with('[')).map_or(0, |o| o.1);
            let (conteudo, b) = grupo(&depois[a + o..])?;
            macros.insert(chave(c), MacroDef { corpo: conteudo.to_string(), ..MacroDef::default() });
            Some(Passo::Pular(a + o + b))
        }
        "begin" if depois.starts_with("{lrbox}") => {
            let r = &depois[7..];
            let (c, a) = grupo(r)?;
            let fim = r[a..].find("\\end{lrbox}")?;
            macros.insert(chave(c), MacroDef { corpo: r[a..a + fim].trim().to_string(), ..MacroDef::default() });
            Some(Passo::Pular(7 + a + fim + "\\end{lrbox}".len()))
        }
        "usebox" => {
            let (c, k) = grupo(depois)?;
            Some(Passo::Trocar(macros.get(&chave(c))?.corpo.clone(), k))
        }
        _ => None,
    }
}

/// `xstring`: `\\IfSubStr{texto}{pedaço}{sim}{não}`, `\\IfStrEq`/`\\IfEq`, `\\IfBeginWith`, `\\IfEndWith`
/// (o `#1` de uma macro já chega trocado; uma macro dentro do argumento não é aberta antes) e `\\StrBefore`/`\\StrBehind{texto}{pedaço}`.
/// shortcut: o `\\IfEq` compara como texto (o `xstring` compara números como números: "1.0" = "1").
fn xstring(nome: &str, depois: &str) -> Option<Passo> {
    let testes = ["IfSubStr", "IfStrEq", "IfEq", "IfBeginWith", "IfEndWith"];
    if testes.contains(&nome) {
        let (g, k) = grupos(depois, 4)?;
        let (a, b) = (g[0].trim(), g[1].trim());
        let verdade = match nome {
            "IfSubStr" => a.contains(b),
            "IfBeginWith" => a.starts_with(b),
            "IfEndWith" => a.ends_with(b),
            _ => a == b,
        };
        return Some(Passo::Trocar(if verdade { g[2] } else { g[3] }.to_string(), k));
    }
    if matches!(nome, "StrBefore" | "StrBehind") && !depois.trim_start().starts_with('[') {
        let (g, k) = grupos(depois, 2)?;
        let parte = match g[0].split_once(g[1]) {
            Some((antes, _)) if nome == "StrBefore" => antes,
            Some((_, resto)) => resto,
            None => "",
        };
        return Some(Passo::Trocar(parte.to_string(), k));
    }
    // shortcut: o `[\\nome]` do fim (guardar o resultado numa macro) e o `[n]` de ocorrência ficam sem tratar.
    let n_args = match nome {
        "StrLen" => 1,
        "StrLeft" | "StrRight" | "StrGobbleLeft" | "StrGobbleRight" | "StrDel" | "StrChar" | "StrCount" => 2,
        "StrMid" | "StrSubstitute" => 3,
        _ => return None,
    };
    if depois.trim_start().starts_with('[') {
        return None;
    }
    let (g, k) = grupos(depois, n_args)?;
    if depois[k..].starts_with('[') {
        return None;
    }
    let c: Vec<char> = g[0].trim().chars().collect();
    let num = |i: usize| g[i].trim().parse::<usize>().unwrap_or(0);
    let fatia = |a: usize, b: usize| c[a.min(c.len())..b.min(c.len()).max(a.min(c.len()))].iter().collect::<String>();
    let saida = match nome {
        "StrLen" => c.len().to_string(),
        "StrLeft" => fatia(0, num(1)),
        "StrRight" => fatia(c.len().saturating_sub(num(1)), c.len()),
        "StrGobbleLeft" => fatia(num(1), c.len()),
        "StrGobbleRight" => fatia(0, c.len().saturating_sub(num(1))),
        "StrMid" => fatia(num(1).saturating_sub(1), num(2)),
        "StrChar" => fatia(num(1).saturating_sub(1), num(1)),
        "StrDel" => g[0].trim().replace(g[1], ""),
        "StrCount" => if g[1].is_empty() { 0 } else { g[0].matches(g[1]).count() }.to_string(),
        _ if g[1].is_empty() => g[0].trim().to_string(),
        _ => g[0].trim().replace(g[1], g[2]),
    };
    Some(Passo::Trocar(saida, k))
}

/// `\foreach \x in {1,2,3}{…}` (`pgffor`, também o `1,...,5`) e `\forcsvlist{\cmd}{a,b}` (`etoolbox`):
/// o corpo repetido para cada item.
fn laco(nome: &str, depois: &str, macros: &HashMap<String, MacroDef>) -> Option<Passo> {
    if nome == "forcsvlist" {
        let (g, k) = grupos(depois, 2)?;
        let saida: String = g[1].split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| format!("{}{{{x}}}", g[0].trim())).collect();
        return Some(Passo::Trocar(saida, k));
    }
    if nome == "docsvlist" {
        let (g, k) = grupo(depois)?;
        return Some(Passo::Trocar(format!("\\forcsvlist{{\\do}}{{{g}}}"), k));
    }
    // `\forloop[passo]{c}{início}{condição}{corpo}`: o corpo uma vez por valor, com o contador já nele.
    if nome == "forloop" {
        let (passo, a) = opcional(depois).filter(|_| depois.starts_with('[')).unwrap_or(("1", 0));
        let (g, k) = grupos(&depois[a..], 4)?;
        let (c, passo) = (g[0].trim(), passo.trim().parse::<i64>().ok().filter(|p| *p != 0)?);
        let mut v = valor_de(g[1], macros).trim().parse::<i64>().ok()?;
        let mut saida = String::new();
        for _ in 0..1000 {
            let teste = g[2].replace(&format!("\\value{{{c}}}"), &v.to_string()).replace(&format!("\\arabic{{{c}}}"), &v.to_string());
            if !condicao(&teste, macros)? {
                break;
            }
            saida += &format!("\\setcounter{{{c}}}{{{v}}}{}", g[3]);
            v = v.checked_add(passo)?;
        }
        return Some(Passo::Trocar(saida + &format!("\\setcounter{{{c}}}{{{v}}}"), a + k));
    }
    if nome != "foreach" {
        return None;
    }
    let t = depois.trim_start();
    let ini = depois.len() - t.len();
    // `\x`, ou `\x/\y` (cada item `a/b` dá um valor a cada uma), e o `[count=\i]` (1, 2, 3…).
    let mut vars = Vec::new();
    let mut r = t;
    loop {
        let (var, a) = r.starts_with('\\').then(|| comando(r))?;
        vars.push(var);
        r = r[a..].trim_start();
        match r.strip_prefix('/') {
            Some(x) => r = x.trim_start(),
            None => break,
        }
    }
    let mut conta = None;
    if let Some((o, a)) = opcional(r) {
        conta = opcoes_chave_valor(o).into_iter().find(|(c, _)| c == "count").and_then(|(_, v)| v.strip_prefix('\\').map(str::to_string));
        r = r[a..].trim_start();
    }
    let r = r.strip_prefix("in")?;
    let mut k = ini + t.len() - r.len();
    let (lista, b) = grupo(r)?;
    k += b;
    let resto = &depois[k..];
    let sp = resto.len() - resto.trim_start().len();
    let (corpo, c) = match grupo(&resto[sp..]) {
        Some((g, c)) => (g, c),
        None => {
            let f = resto.find(';')? + 1;
            (&resto[sp..f], f - sp)
        }
    };
    k += sp + c;
    let mut itens: Vec<String> = Vec::new();
    for x in lista.split(',').map(str::trim) {
        if x == "..." || x == "\\ldots" {
            itens.push("...".into());
        } else if itens.last().is_some_and(|u| u == "...") {
            // `a,b,...,z`: o passo vem dos dois primeiros (ou 1).
            itens.pop();
            let (Some(Ok(u)), Ok(fim)) = (itens.last().map(|u| u.parse::<i128>()), x.parse::<i128>()) else { return None };
            let passo = itens.len().checked_sub(2).and_then(|i| itens[i].parse::<i128>().ok()).map_or(1, |p| u - p).max(1);
            itens.extend((1..=(fim - u) / passo).map(|j| (u + j * passo).to_string()).take(1000));
        } else if !x.is_empty() {
            itens.push(x.to_string());
        }
    }
    // `\x` vira o valor só quando não segue letra (`\xmax` é outra macro).
    let trocar = |texto: &str, var: &str, valor: &str| {
        let marca = format!("\\{var}");
        let mut o = String::new();
        let mut resto = texto;
        while let Some(p) = resto.find(&marca) {
            let depois_da_marca = &resto[p + marca.len()..];
            o.push_str(&resto[..p]);
            o.push_str(if depois_da_marca.starts_with(|c: char| c.is_ascii_alphabetic()) { &marca } else { valor });
            resto = depois_da_marca;
        }
        o + resto
    };
    let saida: String = itens.iter().enumerate().map(|(j, item)| {
        let valores: Vec<&str> = if vars.len() > 1 { item.split('/').map(str::trim).collect() } else { vec![item.as_str()] };
        let mut o = corpo.to_string();
        for (v, var) in vars.iter().enumerate() {
            o = trocar(&o, var, valores.get(v).copied().unwrap_or(""));
        }
        match &conta {
            Some(c) => trocar(&o, c, &(j + 1).to_string()),
            None => o,
        }
    }).collect();
    Some(Passo::Trocar(saida, k))
}

/// Os testes do LaTeX (com `\makeatletter`): `\@ifstar{com}{sem}` e `\@ifnextchar[{sim}{não}` olham
/// o que vem depois; `\@ifundefined{nome}`, `\@ifpackageloaded{p}` e `\@ifclassloaded{c}` escolhem o
/// ramo; `\IfFileExists{f}` escolhe o "existe" (o arquivo que falta entra no aviso da imagem/`\input`).
fn testes_do_kernel(nome: &str, depois: &str, macros: &HashMap<String, MacroDef>, preambulo: &str, decidir: bool) -> Option<Passo> {
    // Os dois ramos depois de `pular` bytes, `{sim}{não}` ou `\sim\nao` (um comando sem chaves).
    let ramos = |pular: usize| -> Option<([&str; 2], usize)> {
        let (a, k) = grupo_ou_comando(&depois[pular..])?;
        let (b, j) = grupo_ou_comando(&depois[pular + k..])?;
        Some(([a, b], pular + k + j))
    };
    let escolher = |pular: usize, sim: bool| ramos(pular).map(|(g, k)| Passo::Trocar(g[usize::from(!sim)].to_string(), k));
    match nome {
        "Arrobaifstar" => {
            let (g, k) = ramos(0)?;
            let resto = depois[k..].trim_start();
            match resto.strip_prefix('*') {
                Some(r) => Some(Passo::Trocar(g[0].to_string(), depois.len() - r.len())),
                None => Some(Passo::Trocar(g[1].to_string(), k)),
            }
        }
        "Arrobaifnextchar" => {
            let c = depois.trim_start().chars().next()?;
            let pular = depois.len() - depois.trim_start().len() + c.len_utf8();
            let k = ramos(pular)?.1;
            escolher(pular, depois[k..].trim_start().starts_with(c))
        }
        "Arrobaifundefined" | "Arrobaifpackageloaded" | "Arrobaifclassloaded" | "IfFileExists" => {
            let (alvo, a) = grupo(depois)?;
            let alvo = alvo.trim();
            let sim = match nome {
                // Um `\def` ainda pode aparecer: só decide quando o texto parou de mudar (como o `\ifx`).
                "Arrobaifundefined" if !decidir => return ramos(a).map(|(_, k)| Passo::Copiar(k)),
                "Arrobaifundefined" => !macros.contains_key(alvo),
                "Arrobaifpackageloaded" => avisos::pacotes_do_preambulo(preambulo).iter().any(|p| p == alvo),
                "Arrobaifclassloaded" => avisos::classe_do_preambulo(preambulo).as_deref() == Some(alvo),
                _ => true,
            };
            escolher(a, sim)
        }
        _ => None,
    }
}

/// Um argumento: o `{grupo}` ou, sem chaves, o comando (`\\x`) ou a letra seguinte.
fn grupo_ou_comando(s: &str) -> Option<(&str, usize)> {
    let t = s.trim_start();
    let ini = s.len() - t.len();
    if t.starts_with('{') {
        return grupo(s);
    }
    // O `comando` come o `*` do nome; aqui ele é do que vem depois (o `\\@ifstar\\a\\b*`).
    let n = match comando(t).1 {
        n if t.starts_with('\\') => n - usize::from(n > 2 && t[..n].ends_with('*')),
        _ => t.chars().next()?.len_utf8(),
    };
    Some((&t[..n], ini + n))
}

/// `\\newif\\ifrascunho`, `\\rascunhotrue`/`\\rascunhofalse` e o `\\ifrascunho … \\else … \\fi` (e o
/// `\\iftrue`/`\\iffalse`): o valor fica no mapa das macros, na ordem do texto.
fn condicional_newif(nome: &str, depois: &str, macros: &mut HashMap<String, MacroDef>) -> Option<Passo> {
    let chave = |base: &str| format!("@if:{base}");
    if nome == "newif" {
        let espacos = depois.len() - depois.trim_start().len();
        let (cond, k) = comando(depois.trim_start());
        macros.insert(chave(cond.strip_prefix("if")?), MacroDef::default());
        return Some(Passo::Pular(espacos + k));
    }
    // Os booleanos do `ifthen` são os do `\newif`: `\newboolean{b}` = `\newif\ifb`.
    if matches!(nome, "newboolean" | "provideboolean") {
        let (b, k) = grupo(depois)?;
        macros.entry(chave(b.trim())).or_default();
        return Some(Passo::Pular(k));
    }
    if nome == "setboolean" {
        let (g, k) = grupos(depois, 2)?;
        macros.insert(chave(g[0].trim()), MacroDef { corpo: if g[1].trim().eq_ignore_ascii_case("true") { "1".into() } else { String::new() }, ..MacroDef::default() });
        return Some(Passo::Pular(k));
    }
    if nome == "selectlanguage" {
        let (g, _) = grupo(depois)?;
        macros.insert("languagename".into(), MacroDef { corpo: g.trim().into(), ..MacroDef::default() });
        return None;
    }
    if nome == "iflanguage" {
        let (g, k) = grupos(depois, 3)?;
        let sim = macros.get("languagename").is_some_and(|m| m.corpo == g[0].trim());
        return Some(Passo::Trocar(g[if sim { 1 } else { 2 }].to_string(), k));
    }
    // O `\iffalse` termina em "false" mas é um teste, não um "setter".
    let setter = Some(nome).filter(|n| !n.starts_with("if"));
    if let Some((base, valor)) = setter.and_then(|n| n.strip_suffix("true").map(|b| (b, true)).or_else(|| n.strip_suffix("false").map(|b| (b, false)))) {
        let m = macros.get_mut(&chave(base))?;
        m.corpo = if valor { "1".into() } else { String::new() };
        return Some(Passo::Pular(0));
    }
    // `\ifdefined\x` e `\ifcsname x\endcsname`: se a macro existe (as do LaTeX que o leitor
    // conhece por dentro contam como não definidas).
    let (verdade, inicio) = match nome {
        "iftrue" => (true, 0),
        "iffalse" => (false, 0),
        "ifdefined" => {
            let t = depois.trim_start().strip_prefix('\\')?;
            let (alvo, k) = comando(&depois[depois.len() - t.len() - 1..]);
            (macros.contains_key(alvo), depois.len() - t.len() - 1 + k)
        }
        "ifcsname" => {
            let fim = depois.find("\\endcsname")?;
            (macros.contains_key(depois[..fim].trim()), fim + "\\endcsname".len())
        }
        // `\ifmmode`: só quem lê sabe se está numa fórmula; vão os dois ramos, e o texto escolhe o
        // de fora e o feather-math o de dentro (`\featherseformula{fórmula}{texto}`).
        "ifmmode" => {
            let (formula, k) = ramo_do_if(depois, 0, true)?;
            let (texto, _) = ramo_do_if(depois, 0, false)?;
            return Some(Passo::Trocar(format!("\\featherseformula{{{formula}}}{{{texto}}}"), k));
        }
        // Fora de fórmula, no meio do parágrafo.
        "ifvmode" | "ifinner" => (false, 0),
        "ifhmode" => (true, 0),
        _ => (!macros.get(&chave(nome.strip_prefix("if")?))?.corpo.is_empty(), 0),
    };
    ramo_do_if(depois, inicio, verdade).map(|(ramo, k)| Passo::Trocar(ramo, k))
}

/// O ramo do `\if` cujo teste acabou em `inicio`: até o `\else` ou o `\fi` dele, pulando os de dentro.
fn ramo_do_if(texto: &str, inicio: usize, verdade: bool) -> Option<(String, usize)> {
    let (mut prof, mut j, mut senao) = (0, inicio, None);
    while j < texto.len() {
        if texto[j..].starts_with('\\') {
            let (n, k) = comando(&texto[j..]);
            // `\ifdefempty{…}`, `\iflanguage{…}`, `\ifthenelse{…}`: testes com argumentos, sem `\fi`.
            if n.starts_with("if") && !texto[j + k..].starts_with('{') {
                prof += 1;
            } else if n == "fi" {
                if prof == 0 {
                    let ramo = if verdade { &texto[inicio..senao.unwrap_or(j)] } else { senao.map_or("", |e| &texto[e + 5..j]) };
                    return Some((ramo.to_string(), j + 3));
                }
                prof -= 1;
            } else if n == "else" && prof == 0 {
                senao = Some(j);
            }
            j += k;
            continue;
        }
        j += texto[j..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

// ---------------------------------------------------------------------------
// Texto em linha
// ---------------------------------------------------------------------------

/// O estado das declarações em vigor (`\bfseries`, `\small`, `\color{…}`): vale até o fim do grupo
/// `{…}` ou do ambiente em que foi feita, e atravessa parágrafos, como no TeX.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Estado {
    estilo: u8,
    cor: u32,
    /// Marca-texto do `\hl` e a cor do `\sethlcolor` em vigor (0 = o amarelo do `soul`).
    realce: u32,
    cor_do_realce: u32,
    /// `\textsuperscript` = 1, `\textsubscript` = -1.
    posicao: i8,
    /// Corpo em pontos; 0 = o normal do documento.
    tamanho: f32,
    /// O fator do `\scalebox` em volta (0 = 1); vale para os desenhos do `\tikz`.
    escala: f32,
    /// `\sffamily`/`\textsf` = `Some(0)`, `\rmfamily`/`\textrm` = `Some(SERIFA)`; `None` = a da classe.
    familia: Option<u8>,
    /// O idioma do `\selectlanguage`/`\foreignlanguage` (vazio = o do documento).
    idioma: featherdocs_core::modelo::Familia,
}

/// A classe do documento: o corpo (`10pt`, `11pt`, `12pt`) e a família padrão.
#[derive(Clone, Copy, Debug)]
struct Classe {
    /// Os corpos de `\tiny` a `\Huge` nesta classe.
    tamanhos: [f32; 10],
    /// O corpo do texto normal, quando a classe o diz (0 = o do FeatherDocs).
    corpo: f32,
    /// `SERIFA` se a família padrão é a romana (o padrão do LaTeX), 0 se é `\sfdefault`.
    familia: u8,
    /// O `scale=` da letra sem serifa (`\usepackage[scale=0.88]{tgheros}`): muda o desenho da letra, não
    /// a entrelinha.
    escala: f32,
}

impl Default for Classe {
    fn default() -> Self {
        Self { tamanhos: TAMANHOS_10PT, corpo: 0.0, familia: 0, escala: 1.0 }
    }
}

const TAMANHOS_10PT: [f32; 10] = [5.0, 7.0, 8.0, 9.0, 10.0, 12.0, 14.4, 17.28, 20.74, 24.88];
const TAMANHOS_11PT: [f32; 10] = [6.0, 8.0, 9.0, 10.0, 10.95, 12.0, 14.4, 17.28, 20.74, 24.88];
const TAMANHOS_12PT: [f32; 10] = [6.0, 8.0, 10.0, 10.95, 12.0, 14.4, 17.28, 20.74, 24.88, 24.88];
const DECLARACOES_DE_TAMANHO: [&str; 10] = ["tiny", "scriptsize", "footnotesize", "small", "normalsize", "large", "Large", "LARGE", "huge", "Huge"];

impl Classe {
    /// A classe pelo `\documentclass[…]` e pelo preâmbulo (`\renewcommand{\familydefault}{\sfdefault}`).
    fn do_preambulo(preambulo: &str) -> Self {
        let opcoes = preambulo.find("\\documentclass").and_then(|i| opcional(&preambulo[i + 14..])).map_or("", |(o, _)| o);
        let tem = |o: &str| opcoes.split(',').any(|x| x.trim() == o);
        let (tamanhos, corpo) = if tem("12pt") {
            (TAMANHOS_12PT, 12.0)
        } else if tem("11pt") {
            (TAMANHOS_11PT, 0.0)
        } else if tem("10pt") {
            (TAMANHOS_10PT, 10.0)
        } else {
            (TAMANHOS_10PT, 0.0)
        };
        // `\sfdefault`, um `\sffamily` solto no preâmbulo (fora de grupo: o de um título não conta) ou o
        // `\setmainfont` de uma fonte sem serifa.
        let solto = preambulo.match_indices("\\sffamily").any(|(i, _)| preambulo[..i].matches('{').count() <= preambulo[..i].matches('}').count());
        let fonte_principal = fonte_do_argumento_opcional(preambulo, "\\setmainfont").unwrap_or_default().to_lowercase();
        let sem_serifa_principal = ["heros", "helvet", "arial", "inter", "roboto", "open sans", "lato", "source sans", "noto sans", "dejavu sans", "liberation sans", "fira sans", "montserrat"].iter().any(|f| fonte_principal.contains(f));
        let sem_serifa = preambulo.contains("\\sfdefault") || solto || sem_serifa_principal;
        let escala = ["{tgheros}", "{helvet}", "{heros}"]
            .iter()
            .filter_map(|p| preambulo.find(p))
            .find_map(|i| {
                let opcoes = &preambulo[preambulo[..i].rfind('[')? + 1..preambulo[..i].rfind(']')?];
                opcoes.split(',').find_map(|o| o.trim().strip_prefix("scaled=").or_else(|| o.trim().strip_prefix("scale="))?.trim().parse::<f32>().ok())
            })
            // No XeLaTeX/LuaLaTeX: o `Scale=` do `\setmainfont` (o mesmo que dá a fonte principal).
            .or_else(|| {
                let i = preambulo.rfind("\\setmainfont")?;
                let (o, _) = opcional(&preambulo[i + 12..])?;
                opcoes_chave_valor(o).into_iter().find(|(k, _)| k.trim() == "Scale").and_then(|(_, v)| v.trim().parse().ok())
            })
            .filter(|e| sem_serifa && (0.5..=1.5).contains(e))
            .unwrap_or(1.0);
        Self { tamanhos, corpo, familia: if sem_serifa { 0 } else { SERIFA }, escala }
    }

    /// A entrelinha do LaTeX nesta classe, na medida do FeatherDocs (1,15 = 1,4 × o corpo): o
    /// `\baselineskip` é 12 pt no corpo 10, 13,6 no 11 e 14,5 no 12.
    fn entrelinha(&self) -> f32 {
        let (linha, corpo) = match self.tamanhos[4] {
            c if c >= 12.0 => (14.5, 12.0),
            c if c > 10.0 => (13.6, 10.95),
            _ => (12.0, 10.0),
        };
        linha / corpo / 1.4 * 1.15 / self.escala
    }

    /// O `\partopsep` (2 pt no corpo 10, 3 no 11 e no 12): soma ao `\topsep` da lista que começa parágrafo.
    fn partopsep(&self) -> f32 {
        if self.tamanhos[4] > 10.0 { 3.0 } else { 2.0 }
    }

    /// O recuo do texto do item de `nivel` (0 = o de fora), da margem: o `\leftmargin` de cada nível
    /// somado (2,5em, 2,2em, 1,87em, 1,7em, 1em, 1em).
    fn recuo_da_lista(&self, nivel: u8) -> f32 {
        [2.5, 2.2, 1.87, 1.7, 1.0, 1.0].iter().take(usize::from(nivel.min(5)) + 1).sum::<f32>() * self.tamanhos[4]
    }

    /// O corpo de uma declaração de tamanho; `Some(0)` = o normal.
    fn tamanho_de(&self, nome: &str) -> Option<f32> {
        let i = DECLARACOES_DE_TAMANHO.iter().position(|d| *d == nome)?;
        Some(if i == 4 { 0.0 } else { self.tamanhos[i] })
    }
}

/// Texto em linha de LaTeX para trechos, sem contexto (título e autor do preâmbulo).
fn inline(src: &str, cores: &HashMap<String, u32>) -> Vec<Trecho> {
    let ctx = Ctx { cores: cores.clone(), ..Ctx::default() };
    let mut e = Estado::default();
    inline_em(src, &ctx, &mut e)
}

/// Texto em linha no contexto do documento: começa no estado `e` e o deixa como as declarações do texto o deixaram.
fn inline_em(src: &str, ctx: &Ctx, e: &mut Estado) -> Vec<Trecho> {
    let mut i = Inline { saida: Vec::new(), e: *e, link: None, ctx, aspas: 0 };
    i.corre(src);
    *e = i.e;
    aparar(i.saida)
}

/// Até onde vai o `\tikz` no meio do texto: o `{…}` dele ou o `;` fora de chaves (com ele).
fn fim_do_tikz(s: &str) -> usize {
    let mut k = opcional(s).map_or(0, |o| o.1);
    let resto = &s[k..];
    if let Some((_, g)) = grupo(resto).filter(|_| resto.trim_start().starts_with('{')) {
        return k + g;
    }
    let mut prof = 0;
    for (i, c) in resto.char_indices() {
        match c {
            '{' | '[' => prof += 1,
            '}' | ']' => prof -= 1,
            ';' if prof == 0 => return k + i + 1,
            _ => {}
        }
    }
    k += resto.len();
    k
}

/// Sem espaço nas pontas nem em volta de tabulação (`\hfill`).
fn aparar(mut saida: Vec<Trecho>) -> Vec<Trecho> {
    while saida.last().is_some_and(|t| t.texto.trim().is_empty() && !t.texto.contains('\t')) {
        saida.pop();
    }
    if let Some(p) = saida.first_mut() {
        // O espaço inquebrável (`~`, `\hspace`) fica: no LaTeX ele não some no começo da linha.
        p.texto = p.texto.trim_start_matches(|c: char| c.is_whitespace() && c != '\u{a0}').to_string();
    }
    if let Some(u) = saida.last_mut() {
        u.texto = u.texto.trim_end_matches([' ', featherdocs_core::modelo::QUEBRA_DE_LINHA]).to_string();
    }
    for k in 0..saida.len() {
        if let Some(t) = saida[k].texto.find('\t') {
            let (antes, depois) = saida[k].texto.split_at(t);
            saida[k].texto = format!("{}\t{}", antes.trim_end_matches(' '), depois[1..].trim_start_matches(' '));
            if saida[k].texto.starts_with('\t') && k > 0 {
                let a = saida[k - 1].texto.trim_end_matches(' ').len();
                saida[k - 1].texto.truncate(a);
            }
            if saida[k].texto.ends_with('\t') {
                if let Some(prox) = saida.get_mut(k + 1) {
                    prox.texto = prox.texto.trim_start_matches(' ').to_string();
                }
            }
        }
    }
    saida.retain(|t| !t.texto.is_empty());
    saida
}

struct Inline<'a> {
    saida: Vec<Trecho>,
    e: Estado,
    link: Option<String>,
    ctx: &'a Ctx,
    /// Quantos `\enquote` estão abertos (o de dentro usa as aspas simples).
    aspas: u8,
}

impl Inline<'_> {
    /// A cor, o tamanho e a posição do que sai agora com o `estilo`.
    fn fmt(&self, estilo: u8) -> Fmt {
        let mut tamanho = if self.e.tamanho > 0.0 { self.e.tamanho } else { self.ctx.classe.corpo };
        // A monoespaçada vai na mesma escala (o `\setmonofont[Scale=…]` do mesmo preâmbulo).
        if self.ctx.classe.escala != 1.0 && estilo & SERIFA == 0 {
            tamanho = if tamanho > 0.0 { tamanho } else { self.ctx.classe.tamanhos[4] } * self.ctx.classe.escala;
        }
        let mut f = Fmt { cor: self.e.cor, tamanho, realce: self.e.realce, posicao: self.e.posicao, ..Fmt::default() };
        f.mais.idioma = self.e.idioma;
        f
    }

    fn texto(&mut self, t: &str, extra: u8) {
        if t.is_empty() {
            return;
        }
        let estilo = (self.e.estilo & !SERIFA) | self.e.familia.unwrap_or(self.ctx.classe.familia) | extra;
        let fmt = self.fmt(estilo);
        if let Some(u) = self.saida.last_mut() {
            if u.marca.is_none() && u.estilo == estilo && u.link == self.link && u.fmt == fmt {
                u.texto.push_str(t);
                return;
            }
        }
        self.saida.push(Trecho { texto: t.to_string(), estilo, link: self.link.clone(), fmt, ..Trecho::default() });
    }

    /// O mesmo que `texto`, mas sem espaço duplo.
    fn texto_colapsado(&mut self, t: &str) {
        if t == " " && self.saida.last().is_some_and(|u| u.texto.ends_with(' ')) {
            return;
        }
        self.texto(t, 0);
    }

    /// Corre `arg` num grupo: o que ele declarar não vaza.
    fn grupo(&mut self, arg: &str) {
        let antes = self.e;
        self.corre(arg);
        self.e = antes;
    }

    fn com_estilo(&mut self, bit: u8, arg: &str) {
        let antes = self.e;
        self.e.estilo |= bit;
        self.corre(arg);
        self.e = antes;
    }

    fn corre(&mut self, src: &str) {
        // Cada grupo `{…}` corre de novo aqui dentro: fundo demais estoura a pilha. Passado o limite,
        // o miolo entra como texto.
        thread_local!(static FUNDO: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if FUNDO.get() >= 64 {
            self.texto(src, 0);
            return;
        }
        FUNDO.set(FUNDO.get() + 1);
        self.corre_dentro(src);
        FUNDO.set(FUNDO.get() - 1);
    }

    fn corre_dentro(&mut self, src: &str) {
        let mut i = 0;
        while i < src.len() {
            let resto = &src[i..];
            let c = resto.chars().next().unwrap_or(' ');
            i += match c {
                '\\' => self.barra(resto),
                '$' => self.matematica(resto),
                '~' => {
                    self.texto("\u{a0}", 0);
                    1
                }
                '{' => {
                    if let Some((dentro, k)) = delimitado(resto, '{', '}') {
                        self.grupo(dentro);
                        k
                    } else {
                        1
                    }
                }
                '}' => 1,
                '-' | '`' | '\'' => self.pontuacao(resto),
                c if c.is_whitespace() => {
                    let n = resto.len() - resto.trim_start().len();
                    self.texto_colapsado(" ");
                    n
                }
                _ => {
                    // Até o primeiro especial ou espaço numa busca só (buscar o especial no resto todo a cada
                    // palavra deixava um parágrafo longo quadrático).
                    let n = resto.find(|c: char| matches!(c, '\\' | '$' | '~' | '{' | '}' | '-' | '`' | '\'') || c.is_whitespace()).filter(|&n| n > 0).unwrap_or(resto.len());
                    self.texto(&resto[..n], 0);
                    n
                }
            };
        }
    }

    fn pontuacao(&mut self, resto: &str) -> usize {
        for (de, para) in [("---", "—"), ("--", "–"), ("``", "“"), ("''", "”")] {
            if resto.starts_with(de) {
                self.texto(para, 0);
                return de.len();
            }
        }
        let c = resto.chars().next().unwrap_or(' ');
        self.texto(&c.to_string(), 0);
        c.len_utf8()
    }

    fn matematica(&mut self, resto: &str) -> usize {
        let abre = if resto.starts_with("$$") { 2 } else { 1 };
        let corpo = &resto[abre..];
        match corpo.find(&resto[..abre]) {
            Some(f) => {
                // `$$…$$` no meio do parágrafo: fica no texto, mas no estilo display (o feather-math compõe).
                let formula = unidades::em_formula(corpo[..f].trim(), self.ctx.ponto_decimal);
                let formula = formula.as_str();
                if abre == 2 {
                    self.texto(&format!("\\displaystyle {formula}"), MATEMATICA);
                } else {
                    self.texto(formula, MATEMATICA);
                }
                abre + f + abre
            }
            None => {
                self.texto("$", 0);
                1
            }
        }
    }

    /// `\(…\)`: fórmula em linha, como `$…$`; `resto` começa logo depois do `\(`.
    fn matematica_parenteses(&mut self, resto: &str) -> usize {
        match resto.find("\\)") {
            Some(f) => {
                self.texto(&unidades::em_formula(resto[..f].trim(), self.ctx.ponto_decimal), MATEMATICA);
                f + 2
            }
            None => 0,
        }
    }

    /// Declarações (valem até o fim do grupo): tamanho, série, forma e família. `true` se era uma.
    fn declaracao(&mut self, nome: &str) -> bool {
        if let Some(t) = self.ctx.classe.tamanho_de(nome) {
            self.e.tamanho = t;
            return true;
        }
        let e = &mut self.e.estilo;
        match nome {
            "bfseries" | "bf" => *e |= NEGRITO,
            "mdseries" => *e &= !NEGRITO,
            "itshape" | "it" | "slshape" | "sl" | "em" => *e |= ITALICO,
            "upshape" => *e &= !ITALICO,
            "ttfamily" | "tt" => *e |= CODIGO,
            "normalfont" | "rm" => *e &= !(NEGRITO | ITALICO | CODIGO),
            "sffamily" | "sf" => self.e.familia = Some(0),
            "rmfamily" => self.e.familia = Some(SERIFA),
            _ => return false,
        }
        true
    }

    /// Trata um comando em linha; devolve quantos bytes consumiu.
    fn barra(&mut self, resto: &str) -> usize {
        let (nome, n) = comando(resto);
        let depois = &resto[n..];
        if nome == "(" {
            return n + self.matematica_parenteses(depois);
        }
        if nome == "ensuremath" {
            if let Some((g, k)) = grupo(depois) {
                self.texto(g.trim(), MATEMATICA);
                return n + k;
            }
        }
        if let Some(k) = self.espacamento(nome, depois) {
            return n + k;
        }
        if self.declaracao(nome) {
            return n;
        }
        if let Some((_, args)) = IGNORADOS.iter().find(|d| d.0 == nome) {
            let mut k = n;
            while let Some((_, len)) = opcional(&resto[k..]) {
                k += len;
            }
            for _ in 0..*args {
                if let Some((_, len)) = grupo(&resto[k..]) {
                    k += len;
                }
            }
            return k;
        }
        // O recuo suspenso é lido pelo parágrafo (`recuo_suspenso`); no texto, some.
        if matches!(nome, "hangindent" | "hangafter") {
            return n + valor_tex(depois).unwrap_or(0);
        }
        if nome == "hangpara" {
            return n + grupos(depois, 2).map_or(0, |g| g.1);
        }
        if nome == "char" {
            if let Some((c, k)) = codigo_tex(depois) {
                self.texto(&c.to_string(), 0);
                return n + k;
            }
        }
        if let Some(r) = self.simbolo(nome, depois) {
            return n + r;
        }
        if let Some(r) = acento(nome, depois) {
            self.texto(&r.0, 0);
            return n + r.1;
        }
        if nome == "color" {
            if let Some((arg, g)) = grupo(depois) {
                match resolver_cor(&self.ctx.cores, arg) {
                    Some(c) => self.e.cor = c,
                    None => self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, &format!("\\color{{{arg}}}")),
                }
                return n + g;
            }
        }
        // `\verb|x|`, `\verb*+y+`, `\lstinline!z!`: o código vai até o mesmo delimitador, sem ler comandos.
        if let Some(k) = verbatim_na_linha(nome, depois) {
            let d = depois.strip_prefix('*').unwrap_or(depois);
            let a = d.chars().next().map_or(0, char::len_utf8);
            self.texto(&d[a..k - a - (depois.len() - d.len())], CODIGO);
            return n + k;
        }
        if nome == "textcolor" {
            if let Some(k) = self.textcolor(depois) {
                return n + k;
            }
        }
        if matches!(nome, "cite" | "citep" | "citet" | "parencite" | "textcite" | "autocite" | "footcite" | "citeonline" | "apud" | "citealp" | "citealt") {
            if let Some(k) = self.citacao(depois) {
                return n + k;
            }
        }
        if let Some(k) = self.extra(nome, depois) {
            return n + k;
        }
        if let Some(k) = self.desenho_na_linha(nome, depois) {
            return n + k;
        }
        let Some((arg, g)) = grupo(depois) else {
            self.ctx.avisos.comando(nome);
            // O `[…]` de um comando que não sabemos (`\faLightbulb[regular]`) é opção, não texto.
            return n + if depois.starts_with('[') { opcional(depois).map_or(0, |o| o.1) } else { 0 };
        };
        if self.com_argumento(nome, arg, &depois[g..]) {
            return n + g + extra_depois(nome, &depois[g..]);
        }
        // Comando desconhecido: o texto do argumento continua saindo, e o aviso diz o que faltou.
        self.ctx.avisos.comando(nome);
        self.grupo(arg);
        n + g
    }

    /// `\\`, `\hspace`, `\vspace`, `\setlength`: quantos bytes depois do nome o comando consumiu.
    fn espacamento(&mut self, nome: &str, depois: &str) -> Option<usize> {
        if matches!(nome, "\\" | "newline" | "linebreak") {
            let mut k = opcional(depois).map_or(0, |(_, len)| len);
            // `\\!` no fim do verso (`verse`): o fim da estrofe, não um "!".
            let resto = depois.get(k + 1..).unwrap_or("").trim_start_matches([' ', '\t']);
            if nome == "\\" && depois[k..].starts_with('!') && (resto.is_empty() || resto.starts_with('\n')) {
                k += 1;
            }
            // A quebra de linha fica no parágrafo (Shift+Enter); a do começo ou do fim o `aparar` tira.
            if let Some(u) = self.saida.last_mut() {
                let a = u.texto.trim_end_matches(' ').len();
                u.texto.truncate(a);
            }
            self.texto(&featherdocs_core::modelo::QUEBRA_DE_LINHA.to_string(), 0);
            return Some(k + depois[k..].len() - depois[k..].trim_start_matches([' ', '\n']).len());
        }
        if matches!(nome, "hspace" | "hspace*") {
            // O espaço vira espaços inquebráveis da mesma largura (o FeatherDocs não tem espaço medido).
            let k = opcional(depois).map_or(0, |(_, len)| len);
            if let Some((g, len)) = grupo(&depois[k..]) {
                if let Some(d) = dimensao(g, self.ctx.classe).filter(|d| *d > 0.0) {
                    // Sem `10pt`/`12pt` na classe, o corpo é 0 (o padrão): 10 pt, senão a conta vai ao infinito (200 espaços).
                    let corpo = [self.e.tamanho, self.ctx.classe.corpo, 10.0].into_iter().find(|t| *t > 0.0).unwrap_or(10.0);
                    let espacos = (d / (corpo * featherdocs_core::medida::largura(" ", 0, 1.0))).round().max(1.0) as usize;
                    self.texto(&"\u{a0}".repeat(espacos.min(200)), 0);
                }
                return Some(k + len);
            }
            return Some(k);
        }
        if matches!(nome, "vspace" | "setlength") {
            let mut k = 0;
            if let Some((_, len)) = opcional(&depois[k..]) {
                k += len;
            }
            // `\setlength\tabcolsep{4pt}`: o nome sem chaves.
            let r = depois[k..].trim_start();
            if nome == "setlength" && r.starts_with('\\') {
                k += depois[k..].len() - r.len() + comando(r).1;
            } else if let Some((_, len)) = grupo(&depois[k..]) {
                k += len;
            }
            if nome == "setlength" {
                if let Some((_, len)) = grupo(&depois[k..]) {
                    k += len;
                }
            }
            return Some(k);
        }
        None
    }

    /// Os ícones (`\faCircleInfo`) e o `\tikz` no meio do texto.
    fn desenho_na_linha(&mut self, nome: &str, depois: &str) -> Option<usize> {
        // `\faCircleInfo`, `\faLightbulb[regular]`: o ícone, do tamanho da letra e na cor do texto.
        let cor = if self.e.cor == 0 { 0x000000FF } else { self.e.cor };
        // `\faIcon[regular]{map-marker-alt}` (fontawesome5/6): o mesmo que `\faMapMarkerAlt`.
        let mut extra = 0;
        let pelo_nome;
        let nome = if nome == "faIcon" {
            extra = opcional(depois).filter(|_| depois.starts_with('[')).map_or(0, |o| o.1);
            let (g, k) = grupo(&depois[extra..])?;
            extra += k;
            pelo_nome = std::iter::once("fa".to_string()).chain(g.trim().split('-').map(maiuscula_inicial)).collect::<String>();
            pelo_nome.as_str()
        } else {
            nome
        };
        if let Some(svg) = icones::svg(nome, &format!("#{:06x}", cor >> 8)) {
            let lado = 0.9 * if self.e.tamanho > 0.0 { self.e.tamanho } else { self.ctx.classe.tamanhos[4] };
            let origem = crate::base64::para_data_url("image/svg+xml", svg.as_bytes());
            self.saida.push(Trecho { estilo: self.e.estilo | self.ctx.classe.familia, ..Trecho::objeto(Marca::Imagem { origem, largura: lado, altura: lado }) });
            return Some(if extra > 0 { extra } else if depois.starts_with('[') { opcional(depois).map_or(0, |o| o.1) } else { 0 });
        }
        // `\tikz[opções] …;` ou `\tikz{…}` no meio do texto: o desenho vira imagem na linha.
        if nome == "tikz" {
            let k = fim_do_tikz(depois);
            let codigo = depois[..k].trim();
            let codigo = grupo(codigo).filter(|(_, g)| *g == codigo.len()).map_or(codigo.to_string(), |(g, _)| g.to_string());
            let cores = self.ctx.cores.clone();
            let cor = move |c: &str| resolver_cor(&cores, c);
            match tikz::svg(&tikz::com_definicoes(&codigo, &self.ctx.tikz), &cor) {
                Some((svg, largura, altura, faltou)) => {
                    if faltou {
                        self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, "tikz");
                    }
                    let escala = if self.e.escala > 0.0 { self.e.escala } else { 1.0 };
                    let origem = crate::base64::para_data_url("image/svg+xml", svg.as_bytes());
                    self.saida.push(Trecho::objeto(Marca::Imagem { origem, largura: largura * escala, altura: altura * escala }));
                }
                None => self.ctx.avisos.comando(nome),
            }
            return Some(k);
        }
        None
    }

    /// `\cite[antes][p.~4]{chave1,chave2}`: a citação vira objeto (a última opção é a página).
    fn citacao(&mut self, depois: &str) -> Option<usize> {
        let mut k = 0;
        let mut pagina = "";
        while let Some((o, len)) = opcional(&depois[k..]) {
            pagina = o;
            k += len;
        }
        let (chaves, g) = grupo(&depois[k..])?;
        let pagina = pagina.trim().trim_start_matches("pp.").trim_start_matches("p.").trim_start_matches('~').trim().replace('~', " ");
        let chaves = chaves.split(',').map(str::trim).filter(|c| !c.is_empty()).map(str::to_string).collect();
        let estilo = self.e.estilo | self.ctx.classe.familia;
        // Na letra do texto em volta (sem isto a citação sai no corpo padrão, fora da escala da letra).
        self.saida.push(Trecho { estilo, fmt: self.fmt(estilo), ..Trecho::objeto(Marca::Citacao { chaves, pagina }) });
        Some(k + g)
    }

    /// `\textcolor[modelo]{cor}{texto}`.
    fn textcolor(&mut self, depois: &str) -> Option<usize> {
        let (modelo, offset) = opcional(depois).map_or((None, 0), |(o, k)| (Some(o), k));
        let (cor_nome, g1) = grupo(&depois[offset..])?;
        let (texto, g2) = grupo(&depois[offset + g1..])?;
        let antes = self.e;
        let c = match modelo {
            Some(m) => parsear_cor(m, cor_nome),
            None => resolver_cor(&self.ctx.cores, cor_nome),
        };
        match c {
            Some(cor) => self.e.cor = cor,
            None => self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, &format!("\\textcolor{{{cor_nome}}}")),
        }
        self.corre(texto);
        self.e = antes;
        Some(offset + g1 + g2)
    }

    /// Comandos sem argumento que viram um texto.
    fn simbolo(&mut self, nome: &str, depois: &str) -> Option<usize> {
        let t = match nome {
            "newline" | "linebreak" => " ",
            "ldots" | "dots" | "textellipsis" => "…",
            "LaTeX" => "LaTeX",
            "TeX" => "TeX",
            "abnTeX" => "abnTeX2",
            "S" => "§",
            "copyright" => "©",
            "texttrademark" => "™",
            "textregistered" => "®",
            "P" | "textparagraph" => "¶",
            "dag" | "textdagger" => "†",
            "ddag" | "textdaggerdbl" => "‡",
            "LaTeXe" => "LaTeX2ε",
            "XeLaTeX" | "LuaLaTeX" | "XeTeX" | "LuaTeX" | "BibTeX" | "pdfLaTeX" => nome,
            "textbackslash" => "\\",
            "textbullet" => "•",
            "ae" => "æ",
            "AE" => "Æ",
            "oe" => "œ",
            "OE" => "Œ",
            "ss" => "ß",
            "o" => "ø",
            "O" => "Ø",
            "aa" => "å",
            "AA" => "Å",
            "l" => "ł",
            "L" => "Ł",
            "textbar" => "|",
            "glsresetall" | "acresetall" => {
                self.ctx.siglas_usadas.borrow_mut().clear();
                ""
            }
            "textendash" => "–",
            "textemdash" => "—",
            "quad" | "qquad" | " " | "," | ";" | "!" | ":" | "enspace" | "thinspace" => " ",
            "hfill" | "hfil" | "hrulefill" | "dotfill" => "\t",
            "&" | "%" | "$" | "#" | "_" | "{" | "}" => nome,
            "noindent" | "indent" | "centering" | "raggedright" | "raggedleft" | "par" | "label" | "protect" | "relax" | "strut" | "null" | "nobreak" | "/" | "vrule" | "columnbreak" => "",
            _ => SIMBOLOS_DE_TEXTO.iter().find(|(n, _)| *n == nome)?.1,
        };
        if t == "\t" {
            self.texto(t, 0);
        } else {
            self.texto_colapsado(t);
        }
        // Como no TeX, o espaço depois do nome do símbolo (`\\texteuro 10`) é engolido.
        let espaco = if SIMBOLOS_DE_TEXTO.iter().any(|(n, _)| *n == nome) { depois.len() - depois.trim_start_matches([' ', '\t']).len() } else { 0 };
        Some(if nome == "label" { grupo(depois).map_or(0, |g| g.1) } else { espaco })
    }

    /// `\\textcircled{a}` e `\\ding{n}`: um caractere só (o `\\ding` desconhecido vai para o aviso).
    fn caractere_de(&mut self, nome: &str, arg: &str) {
        if nome != "ding" && nome != "textcircled" {
            // `\symbol{65}`, `\unichar{"263A}`: o caractere pelo código.
            return match codigo_tex(arg) {
                Some((c, _)) => self.texto(&c.to_string(), 0),
                None => self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, &format!("\\{nome}{{{arg}}}")),
            };
        }
        if nome == "textcircled" {
            return self.texto(&circulado(arg), 0);
        }
        match arg.parse().ok().and_then(ding) {
            Some(c) => self.texto(&c.to_string(), 0),
            None => self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, &format!("\\ding{{{arg}}}")),
        }
    }

    /// Comandos com um argumento `{…}`. `true` se tratou (e já consumiu o argumento).
    fn com_argumento(&mut self, nome: &str, arg: &str, depois: &str) -> bool {
        match nome {
            "textbf" | "mathbf" => self.com_estilo(NEGRITO, arg),
            "emph" | "textit" | "textsl" | "mathit" => self.com_estilo(ITALICO, arg),
            "underline" | "uline" | "uuline" | "dashuline" | "dotuline" | "uwave" | "ul" => self.com_estilo(SUBLINHADO, arg),
            "sout" | "st" | "xout" => self.com_estilo(TACHADO, arg),
            // O primeiro argumento é o que aparece no texto; o segundo é só para o marcador do PDF.
            "texorpdfstring" => self.grupo(arg),
            "textcircled" | "ding" | "symbol" | "unichar" | "textunicode" => self.caractere_de(nome, arg.trim()),
            "textsc" | "caps" => self.versalete(arg),
            // `\rule{largura}{altura}` no meio do texto: o traço para preencher ("Nome: ____").
            // `\\rule{largura}{altura}`: o traço desenhado, na linha de base.
            "rule" => {
                let largura = self.medida_na_linha(arg);
                let altura = grupo(depois).and_then(|(h, _)| dimensao(h, self.ctx.classe)).unwrap_or(0.4).max(0.1);
                if largura > 0.0 {
                    let cor = format!("#{:06x}", if self.e.cor == 0 { 0 } else { self.e.cor >> 8 });
                    self.desenho(&format!("<rect width='{largura}' height='{altura}' fill='{cor}'/>"), largura, altura);
                }
            }
            // As linhas e a caixa da resposta da classe `exam` (ver `exam.rs`).
            // `{altura}{passo}`: as linhas inteiras que cabem na altura (o `\\fillwithlines`), o resto em branco.
            "featherexamlinhas" => {
                let altura = arg.trim().parse::<f32>().unwrap_or(72.0).clamp(1.0, 2000.0);
                let passo = grupo(depois).and_then(|(p, _)| p.trim().parse::<f32>().ok()).unwrap_or(18.0).max(1.0);
                let n = ((altura / passo) - 1e-3).floor().max(1.0) as usize;
                let largura = self.medida_na_linha("\\linewidth");
                let fios: String = (1..=n).map(|k| format!("<rect y='{}' width='{largura}' height='0.4'/>", k as f32 * passo - 0.4)).collect();
                self.desenho(&fios, largura, altura.max(n as f32 * passo));
            }
            "featherexamcaixa" => {
                let altura = arg.trim().parse::<f32>().unwrap_or(72.0);
                let largura = self.medida_na_linha("\\linewidth");
                self.desenho(&format!("<rect x='0.2' y='0.2' width='{}' height='{}' fill='none' stroke='#000' stroke-width='0.4'/>", largura - 0.4, altura - 0.4), largura, altura);
            }
            // `\fbox` no meio do texto: o conteúdo (a moldura de uma linha não tem como sair).
            "fbox" | "framebox" | "mbox" | "makebox" => self.corre(arg),
            // `\scalebox{fator}{…}`: o texto no tamanho dele; o fator vale para o desenho do `\tikz`.
            "scalebox" => {
                let antes = self.e.escala;
                self.e.escala = if antes > 0.0 { antes } else { 1.0 } * arg.trim().parse::<f32>().unwrap_or(1.0);
                self.corre(grupo(depois).map_or("", |g| g.0));
                self.e.escala = antes;
            }
            // `censor`: a tarja preta por cima do texto.
            "censor" => {
                let antes = self.e;
                (self.e.realce, self.e.cor) = (0x000000FF, 0x000000FF);
                self.corre(arg);
                self.e = antes;
            }
            "textsf" | "textrm" => {
                let antes = self.e;
                self.e.familia = Some(if nome == "textrm" { SERIFA } else { 0 });
                self.corre(arg);
                self.e = antes;
            }
            // O `\\texttt` com comando dentro (`\\texttt{$\\backslash$}`) se lê; sem, fica como está (o `--` não vira travessão).
            "texttt" if arg.contains(['\\', '$']) => self.com_estilo(CODIGO, arg),
            // `\nolinkurl`/`\path` (`url`): o endereço como no `\url`, sem o link.
            "texttt" | "code" | "verb" | "Verb" | "lstinline" | "nolinkurl" | "path" => self.texto(arg, CODIGO),
            "MakeUppercase" | "uppercase" => self.trocar_caixa(arg, true),
            "MakeLowercase" | "lowercase" => self.trocar_caixa(arg, false),
            "url" => {
                let (antes, familia) = (self.link.replace(arg.to_string()), self.e.familia);
                match self.ctx.estilo_url.as_str() {
                    "same" => self.texto(arg, 0),
                    "sf" | "rm" => {
                        self.e.familia = Some(if self.ctx.estilo_url == "rm" { SERIFA } else { 0 });
                        self.texto(arg, 0);
                    }
                    _ => self.texto(arg, CODIGO),
                }
                (self.link, self.e.familia) = (antes, familia);
            }
            "href" => {
                let texto = grupo(depois).map_or("", |g| g.0);
                self.com_link(arg, texto);
            }
            // O alvo prende o nome ao parágrafo (em `paragrafo`); aqui só o texto aparece.
            "hypertarget" => self.grupo(grupo(depois).map_or("", |g| g.0)),
            "hyperlink" => self.com_link(&format!("#rotulo:{}", arg.trim()), grupo(depois).map_or("", |g| g.0)),
            "ref" | "eqref" | "autoref" | "Autoref" | "cref" | "Cref" | "pageref" | "autopageref" | "nameref" | "gls" | "Gls" | "glspl" | "Glspl" | "ac" | "Ac" | "acp" | "Acp" | "acs" | "acsp" | "acl" | "Acl" | "aclp" | "acf" | "Acf" | "acfp" | "acrshort" | "acrlong" | "Acrlong" | "acrfull" | "Acrfull" | "glsdesc" | "Glsdesc" | "glssymbol" | "glsunset" | "glstext" | "Glstext" | "glsname" | "glsentrytext" | "Glsentrytext" | "glsentryname" | "Glsentryname" | "glsentryshort" | "glsentrylong" | "Glsentrylong" | "glsentrydesc" | "Glsentrydesc" => return self.referencia(nome, arg),
            "citeauthor" | "citeyear" | "citeauthoronline" | "citeyearpar" if arg.split(',').all(|k| self.ctx.fontes.contains_key(k.trim())) => self.autor_ou_ano(nome, arg),
            "cite" | "citep" | "citet" | "citeauthor" | "citeyear" | "citeauthoronline" | "citeyearpar" => self.texto(&format!("[{arg}]"), 0),
            "footnote" | "endnote" | "thanks" => {
                let mut nota = Inline { saida: Vec::new(), e: Estado::default(), link: None, ctx: self.ctx, aspas: 0 };
                nota.corre(arg);
                let texto = aparar(nota.saida);
                self.saida.push(Trecho { estilo: self.e.estilo | self.ctx.classe.familia, ..Trecho::objeto(Marca::Nota { fim: nome == "endnote", texto }) });
            }
            "index" => {
                let (termo, sub) = arg.split_once('!').unwrap_or((arg, ""));
                self.saida.push(Trecho::objeto(Marca::Indice { termo: termo.trim().to_string(), sub: sub.trim().to_string() }));
            }
            "label" | "phantom" | "hphantom" | "vphantom" => {}
            // O idioma vale até o fim do grupo (`\selectlanguage`) ou só no texto do segundo argumento.
            "selectlanguage" => self.e.idioma = idioma_do_babel(arg).map_or(self.e.idioma, featherdocs_core::modelo::Familia::de),
            "foreignlanguage" => {
                let antes = self.e.idioma;
                self.e.idioma = idioma_do_babel(arg).map_or(antes, featherdocs_core::modelo::Familia::de);
                self.corre(grupo(depois).map_or("", |g| g.0));
                self.e.idioma = antes;
            }
            _ => return false,
        }
        true
    }

    /// Versalete: as minúsculas viram maiúsculas menores (80%).
    fn versalete(&mut self, arg: &str) {
        let n = self.saida.len();
        let ja = self.saida.last().map_or(0, |t| t.texto.len());
        self.corre(arg);
        // O texto do argumento pode ter sido colado no último trecho de antes ("Ver " + "Souza"): separa.
        if let Some(t) = n.checked_sub(1).and_then(|i| self.saida.get_mut(i)).filter(|t| t.texto.len() > ja) {
            let novo = Trecho { texto: t.texto.split_off(ja), ..t.clone() };
            self.saida.insert(n, novo);
        }
        let novos: Vec<Trecho> = self.saida.drain(n..).collect();
        for t in novos {
            if t.marca.is_some() || t.estilo & MATEMATICA != 0 {
                self.saida.push(t);
                continue;
            }
            let base = if t.fmt.tamanho > 0.0 { t.fmt.tamanho } else { featherdocs_core::layout::CORPO };
            let mut atual = String::new();
            let mut minuscula = false;
            let empurrar = |texto: &mut String, minuscula: bool, saida: &mut Vec<Trecho>| {
                if !texto.is_empty() {
                    let mut novo = Trecho { texto: std::mem::take(texto), ..t.clone() };
                    if minuscula {
                        novo.texto = novo.texto.to_uppercase();
                        novo.fmt.tamanho = (base * 0.8 * 10.0).round() / 10.0;
                    }
                    saida.push(novo);
                }
            };
            for c in t.texto.chars() {
                if c.is_lowercase() != minuscula && !atual.is_empty() {
                    empurrar(&mut atual, minuscula, &mut self.saida);
                }
                minuscula = c.is_lowercase();
                atual.push(c);
            }
            empurrar(&mut atual, minuscula, &mut self.saida);
        }
    }

    /// `\citeauthor`, `\citeyear`, `\citeauthoronline` e `\citeyearpar` das fontes que o documento tem.
    fn autor_ou_ano(&mut self, nome: &str, arg: &str) {
        let partes: Vec<String> = arg.split(',').map(|k| {
            let (autores, ano, no_texto) = &self.ctx.fontes[k.trim()];
            match nome {
                "citeauthor" => autores.clone(),
                "citeauthoronline" => no_texto.clone(),
                _ => ano.clone(),
            }
        }).collect();
        let texto = partes.join("; ");
        // Como o hyperref: o autor citado leva à lista de referências.
        self.com_link("#rotulo:@referencias", &if nome == "citeyearpar" { format!("({texto})") } else { texto });
    }

    /// `\ref`, `\eqref`, `\cref`, `\autoref`, `\nameref`, `\pageref`. `false`: não tratou.
    fn referencia(&mut self, nome: &str, arg: &str) -> bool {
        match nome {
            "ref" if self.ctx.rotulos.contains_key(arg.trim()) => self.com_link(&format!("#rotulo:{}", arg.trim()), &self.ctx.rotulos[arg.trim()].0.clone()),
            "eqref" if self.ctx.rotulos.contains_key(arg.trim()) => self.com_link(&format!("#rotulo:{}", arg.trim()), &format!("({})", self.ctx.rotulos[arg.trim()].0)),
            // `cleveref` (e o `\autoref` do hyperref): o nome do que o rótulo numera vem junto ("seção 3").
            "cref" | "Cref" | "autoref" | "Autoref" if arg.split(',').all(|k| self.ctx.rotulos.contains_key(k.trim())) => {
                let partes: Vec<String> = arg.split(',').map(|k| {
                    let (n, tipo) = &self.ctx.rotulos[k.trim()];
                    // O `\autoref` do `hyperref` (com o `babel`) dá "Figura 1", "Seção 2", "Subseção 1.1".
                    let tipo = &if nome.eq_ignore_ascii_case("autoref") {
                        let fundo = n.matches('.').count().saturating_sub(usize::from(self.ctx.capitulo));
                        let tipo = if tipo == "seção" { format!("{}seção", "sub".repeat(fundo.min(2))) } else { tipo.clone() };
                        maiuscula_inicial(&tipo)
                    } else {
                        tipo.clone()
                    };
                    // Na língua do `babel` ("Figure 1", "sección 2").
                    let nome_do_tipo = palavra(lingua(self.ctx, self.e.idioma), tipo);
                    if tipo == "equação" { format!("{nome_do_tipo} ({n})") } else if tipo.is_empty() { n.clone() } else { format!("{nome_do_tipo} {n}") }
                }).collect();
                let e = match lingua(self.ctx, self.e.idioma).get(..2) {
                    Some("en") => " and ",
                    Some("es") => " y ",
                    _ => " e ",
                };
                let mut texto = partes.join(e);
                if nome.starts_with(char::is_uppercase) {
                    texto = maiuscula_inicial(&texto);
                }
                // O link vai para o primeiro rótulo (o `cleveref` liga cada número ao seu).
                self.com_link(&format!("#rotulo:{}", arg.split(',').next().unwrap_or("").trim()), &texto);
            }
            // `\nameref`: o título da divisão (ou a legenda) do rótulo.
            "nameref" if self.ctx.nomes_rotulos.contains_key(arg.trim()) => self.com_link(&format!("#rotulo:{}", arg.trim()), &self.ctx.nomes_rotulos[arg.trim()].clone()),
            // `\pageref`/`\autopageref` ("página 5"): a referência de página do motor, que a sessão
            // preenche ao abrir (a página só existe depois de paginar).
            "pageref" | "autopageref" if self.ctx.nomes_rotulos.contains_key(arg.trim()) => {
                if nome == "autopageref" {
                    self.texto_colapsado(&format!("{} ", palavra(lingua(self.ctx, self.e.idioma), "página")));
                }
                self.com_link(&format!("#rotulopagina:{}", arg.trim()), "?");
            }
            // O rótulo que não existe sai como no LaTeX ("??") e vai para o aviso.
            "ref" | "eqref" | "autoref" | "cref" | "Cref" | "pageref" | "autopageref" | "nameref" => {
                self.ctx.avisos.anotar(TipoDeAviso::Comando, &format!("\\{nome}{{{}}}", arg.trim()));
                self.texto("??", NEGRITO);
            }
            _ if self.ctx.siglas.contains_key(arg.trim()) => self.sigla(nome, arg.trim()),
            _ => return false,
        }
        true
    }

    /// `\gls`/`\ac` (a primeira vez "longa (curta)", depois a curta), `\acs`/`\acrshort`, `\acl`/`\acrlong`,
    /// `\acf`/`\acrfull`; com `p`/`pl` no plural e com maiúscula no começo (`\Gls`, `\Ac`).
    fn sigla(&mut self, nome: &str, chave: &str) {
        let s = &self.ctx.siglas[chave];
        let (curta, longa) = (&s.curta, &s.longa);
        let plural = if nome.ends_with('p') || nome.ends_with("pl") { "s" } else { "" };
        let base = nome.to_ascii_lowercase();
        // Só o `\gls`/`\ac` e o `\acf` contam como uso (o `\acs` e o `\acrfull` não gastam a primeira vez).
        // O `\glstext` e os `\glsentry…` também não (são o texto da entrada, como está).
        let conta = !matches!(base.as_str(), "acs" | "acsp" | "acrshort" | "acl" | "aclp" | "acrlong" | "acrfull" | "glsdesc" | "glssymbol") && !base.starts_with("glsentry") && !matches!(base.as_str(), "glstext" | "glsname");
        let primeira = conta && self.ctx.siglas_usadas.borrow_mut().insert(chave.to_string());
        let mut texto = match base.as_str() {
            // `\glsunset`: conta como usada, sem escrever nada.
            "glsunset" => return,
            "glsdesc" | "glsentrydesc" => s.descricao.clone(),
            "glssymbol" => s.simbolo.clone(),
            // A entrada de glossário (sem forma longa) é sempre o nome.
            _ if longa.is_empty() => format!("{curta}{plural}"),
            "acs" | "acsp" | "acrshort" | "glstext" | "glsname" | "glsentrytext" | "glsentryname" | "glsentryshort" => format!("{curta}{plural}"),
            "acl" | "aclp" | "acrlong" | "glsentrylong" => format!("{longa}{plural}"),
            "acf" | "acfp" | "acrfull" => format!("{longa}{plural} ({curta}{plural})"),
            _ if primeira => format!("{longa}{plural} ({curta}{plural})"),
            _ => format!("{curta}{plural}"),
        };
        if nome.starts_with(char::is_uppercase) {
            texto = maiuscula_inicial(&texto);
        }
        self.grupo(&texto);
    }

    /// `\MakeUppercase{…}`: o argumento é lido normalmente (comandos e tudo) e só o texto que ele
    /// produziu muda de caixa.
    fn trocar_caixa(&mut self, arg: &str, maiusculas: bool) {
        let n = self.saida.len();
        let ja = self.saida.last().map_or(0, |t| t.texto.len());
        self.grupo(arg);
        let trocar = |t: &str| if maiusculas { t.to_uppercase() } else { t.to_lowercase() };
        for (k, t) in self.saida.iter_mut().enumerate().skip(n.saturating_sub(1)) {
            if t.estilo & MATEMATICA != 0 {
                continue;
            }
            if k + 1 == n {
                let (fica, muda) = t.texto.split_at(ja.min(t.texto.len()));
                t.texto = format!("{fica}{}", trocar(muda));
            } else {
                t.texto = trocar(&t.texto);
            }
        }
    }

    /// Uma medida do texto (`3cm`, `.5\\linewidth`); o `\\linewidth` dentro de lista desconta o recuo dela.
    fn medida_na_linha(&self, v: &str) -> f32 {
        match v.trim().strip_suffix("\\linewidth") {
            Some(f) => {
                let recuo = if self.ctx.nivel_lista > 0 { self.ctx.classe.recuo_da_lista(self.ctx.nivel_lista - 1) } else { 0.0 };
                f.trim().parse::<f32>().unwrap_or(1.0) * (self.ctx.largura_util - recuo)
            }
            None => comprimento(v, self.ctx).unwrap_or(0.0),
        }
        .max(0.0)
    }

    /// Um desenho SVG (`corpo` em pontos) de `largura` × `altura` na linha, como imagem.
    fn desenho(&mut self, corpo: &str, largura: f32, altura: f32) {
        let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{largura}' height='{altura}' viewBox='0 0 {largura} {altura}'>{corpo}</svg>");
        let origem = crate::base64::para_data_url("image/svg+xml", svg.as_bytes());
        self.saida.push(Trecho::objeto(Marca::Imagem { origem, largura, altura }));
    }

    fn com_link(&mut self, url: &str, texto: &str) {
        let antes = self.link.replace(url.to_string());
        self.grupo(texto);
        self.link = antes;
    }
}

/// O caractere do `\\ding{n}` (`pifont`, a fonte Zapf Dingbats): a numeração segue a do Unicode
/// a partir de U+2700 nos números em círculo e nas setas; o resto vem da tabela da fonte.
fn ding(n: u32) -> Option<char> {
    match n {
        // 172–211: ①…⑩, ❶…❿, ➀…➉, ➊…➓ (U+2460 e U+2776…U+2793).
        172..=181 => char::from_u32(0x2460 + n - 172),
        182..=211 => char::from_u32(0x2776 + n - 182),
        51 => Some('✓'),
        52 => Some('✔'),
        54 => Some('✖'),
        55 => Some('✗'),
        56 => Some('✘'),
        72 => Some('★'),
        108 => Some('●'),
        110 => Some('■'),
        117 => Some('◆'),
        213 => Some('→'),
        214 => Some('↔'),
        215 => Some('↕'),
        // 212–254: as setas do Zapf Dingbats (U+2794…U+27BE).
        212..=254 => char::from_u32(0x2794 + n - 212),
        // 33–126 com o mesmo deslocamento do Unicode (U+2701 = 33).
        33..=126 => char::from_u32(0x2700 + n - 32),
        _ => None,
    }
}

/// `\\textcircled{a}` → ⓐ (letra ou algarismo); o resto entre parênteses.
fn circulado(arg: &str) -> String {
    let mut c = arg.chars();
    let circulado = match (c.next(), c.next()) {
        (Some(l @ 'a'..='z'), None) => char::from_u32(0x24D0 + (l as u32 - 'a' as u32)),
        (Some(l @ 'A'..='Z'), None) => char::from_u32(0x24B6 + (l as u32 - 'A' as u32)),
        (Some(d @ '1'..='9'), None) => char::from_u32(0x2460 + (d as u32 - '1' as u32)),
        (Some('0'), None) => Some('⓪'),
        _ => None,
    };
    circulado.map_or_else(|| format!("({arg})"), String::from)
}

/// Os símbolos do `textcomp`, do `babel`, do `gensymb` e do `pifont`/`amssymb` que viram um caractere.
const SIMBOLOS_DE_TEXTO: &[(&str, &str)] = &[
    ("textquoteleft", "‘"), ("textquoteright", "’"), ("textquotedblleft", "“"), ("textquotedblright", "”"), ("textquotesingle", "'"), ("textasciigrave", "`"), ("textquotedbl", "\""),
    ("guilsinglleft", "‹"), ("guilsinglright", "›"), ("quotesinglbase", "‚"), ("quotedblbase", "„"), ("glqq", "„"), ("grqq", "“"), ("flqq", "«"), ("frqq", "»"), ("guillemotleft", "«"), ("guillemotright", "»"),
    ("pounds", "£"), ("textsterling", "£"), ("texteuro", "€"), ("euro", "€"), ("yen", "¥"), ("textyen", "¥"), ("textdollar", "$"), ("textcent", "¢"), ("textcurrency", "¤"),
    ("textcolonmonetary", "₡"), ("textlira", "₤"), ("textnaira", "₦"), ("textwon", "₩"), ("textbaht", "฿"), ("textflorin", "ƒ"),
    ("textdegree", "°"), ("degree", "°"), ("textcelsius", "℃"), ("celsius", "℃"), ("textohm", "Ω"), ("ohm", "Ω"), ("textmu", "µ"), ("micro", "µ"),
    ("textperthousand", "‰"), ("perthousand", "‰"), ("textpertenthousand", "‱"),
    ("textpm", "±"), ("texttimes", "×"), ("textdiv", "÷"), ("textminus", "−"), ("textonehalf", "½"), ("textonequarter", "¼"), ("textthreequarters", "¾"),
    ("textordfeminine", "ª"), ("textordmasculine", "º"), ("textnumero", "№"), ("textreferencemark", "※"),
    ("textless", "<"), ("textgreater", ">"), ("textleftarrow", "←"), ("textrightarrow", "→"), ("textuparrow", "↑"), ("textdownarrow", "↓"),
    ("textlnot", "¬"), ("textbrokenbar", "¦"), ("textlozenge", "◊"), ("textinterrobang", "‽"), ("textborn", "*"), ("textdied", "†"), ("texttildelow", "˜"), ("textbardbl", "‖"),
    ("checkmark", "✓"), ("cmark", "✓"), ("xmark", "✗"),
    ("i", "ı"), ("j", "ȷ"), ("SS", "SS"), ("dh", "ð"), ("DH", "Ð"), ("th", "þ"), ("TH", "Þ"), ("ng", "ŋ"), ("NG", "Ŋ"), ("dj", "đ"), ("DJ", "Đ"), ("slash", "/"),
];

/// Um código de caractere do TeX: `65`, `"41` (hexa), `'101` (octal) ou `` `A ``. Devolve o caractere e os bytes lidos.
fn codigo_tex(s: &str) -> Option<(char, usize)> {
    let t = s.trim_start();
    let pulado = s.len() - t.len();
    let (base, resto) = match t.chars().next()? {
        '"' => (16, &t[1..]),
        '\'' => (8, &t[1..]),
        '`' => {
            let c = t[1..].trim_start_matches('\\').chars().next()?;
            return Some((c, pulado + t.len() - t[1..].trim_start_matches('\\').len() + c.len_utf8()));
        }
        _ => (10, t),
    };
    let fim = resto.find(|c: char| !c.is_digit(base)).unwrap_or(resto.len());
    let c = char::from_u32(u32::from_str_radix(&resto[..fim], base).ok()?)?;
    Some((c, pulado + t.len() - resto.len() + fim + usize::from(resto[fim..].starts_with(' '))))
}

/// `\href{url}{texto}` consome o segundo grupo também.
fn extra_depois(nome: &str, depois: &str) -> usize {
    if matches!(nome, "href" | "hypertarget" | "hyperlink" | "texorpdfstring") || nome == "rule" || nome == "scalebox" || nome == "featherexamlinhas" || nome == "foreignlanguage" {
        grupo(depois).map_or(0, |g| g.1)
    } else {
        0
    }
}

/// Acentos: `\'a`, `\'{a}`, `\~a`, `\c{c}`, `\c c`… Devolve o caractere e quantos bytes leu depois do comando.
fn acento(nome: &str, depois: &str) -> Option<(String, usize)> {
    let marca = match nome {
        "'" => '\u{301}',
        "`" => '\u{300}',
        "^" => '\u{302}',
        "\"" => '\u{308}',
        "~" => '\u{303}',
        "c" => '\u{327}',
        "u" => '\u{306}',
        "v" => '\u{30C}',
        "H" => '\u{30B}',
        "r" => '\u{30A}',
        "k" => '\u{328}',
        "=" => '\u{304}',
        "." => '\u{307}',
        "d" => '\u{323}',
        "b" => '\u{331}',
        "t" => '\u{361}',
        _ => return None,
    };
    // `\t{oo}`: a ligadura vai entre as duas letras.
    if marca == '\u{361}' {
        let (g, k) = grupo(depois)?;
        let mut c = g.chars();
        return Some((format!("{}{marca}{}", c.next()?, c.as_str()), k));
    }
    // `\'{\i}` e `\'\i`: o "i sem pingo" leva o acento (í).
    let sem_pingo = |t: &str| ["\\i", "\\j"].iter().find(|p| t.starts_with(**p) && !t[2..].starts_with(|c: char| c.is_ascii_alphabetic())).map(|p| if *p == "\\i" { 'i' } else { 'j' });
    let (base, lido) = if let Some((g, n)) = grupo(depois) { (sem_pingo(g.trim()).or_else(|| g.chars().next())?, n) } else {
        let t = depois.trim_start();
        match sem_pingo(t) {
            Some(c) => (c, depois.len() - t.len() + 2),
            None => (t.chars().next()?, depois.len() - t.len() + t.chars().next()?.len_utf8()),
        }
    };
    Some((compor(base, marca), lido))
}

/// Letra + acento já composta (á, ç, ñ…); sem forma pronta, devolve só a letra.
fn compor(base: char, marca: char) -> String {
    let tabela = [
        ("aáàâäã", 'a'),
        ("eéèêë~", 'e'),
        ("iíìîï~", 'i'),
        ("oóòôöõ", 'o'),
        ("uúùûü~", 'u'),
        ("AÁÀÂÄÃ", 'A'),
        ("EÉÈÊË~", 'E'),
        ("IÍÌÎÏ~", 'I'),
        ("OÓÒÔÖÕ", 'O'),
        ("UÚÙÛÜ~", 'U'),
    ];
    let posicao = match marca {
        '\u{301}' => 1,
        '\u{300}' => 2,
        '\u{302}' => 3,
        '\u{308}' => 4,
        '\u{303}' => 5,
        _ => 0,
    };
    if marca == '\u{327}' {
        return match base {
            'c' => "ç".into(),
            'C' => "Ç".into(),
            _ => base.to_string(),
        };
    }
    // Breve, caron, trema húngaro, anel e ogonek: a forma pronta das línguas que os usam; sem ela, a marca combinante.
    let pares = match marca {
        '\u{30C}' => "cčsšzžrřeěnňdďtťCČSŠZŽRŘEĚNŇDĎTŤ",
        '\u{306}' => "aăgğuŭAĂGĞUŬ",
        '\u{328}' => "aąeęAĄEĘ",
        '\u{30A}' => "aåuůAÅUŮ",
        '\u{30B}' => "oőuűOŐUŰ",
        '\u{304}' => "aāeēiīoōuūAĀEĒIĪOŌUŪ",
        '\u{307}' => "zżeėgġcċZŻEĖIİ",
        _ => "",
    };
    if !pares.is_empty() || matches!(marca, '\u{323}' | '\u{331}') {
        let v: Vec<char> = pares.chars().collect();
        return v.chunks(2).find(|p| p[0] == base).map_or_else(|| format!("{base}{marca}"), |p| p[1].to_string());
    }
    if marca == '\u{303}' && (base == 'n' || base == 'N') {
        return if base == 'n' { "ñ".into() } else { "Ñ".into() };
    }
    for (letras, b) in tabela {
        if b == base && posicao > 0 {
            return letras.chars().nth(posicao).filter(|&c| c != '~').map_or_else(|| base.to_string(), |c| c.to_string());
        }
    }
    base.to_string()
}

// ---------------------------------------------------------------------------
// Blocos
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Ctx {
    /// O `multicols` envolve o corpo todo: as colunas já valem no documento (sem aviso).
    multicols_no_corpo: bool,
    capitulo: bool,
    /// O separador depois de "Tabela 1" nas legendas: `:` nas classes padrão (e no `labelsep` do
    /// `\captionsetup`); vazio = o " –" do FeatherDocs (a ABNT).
    separador_legenda: &'static str,
    nivel_lista: u8,
    titulo: String,
    autor: String,
    fundo: u32,
    alinhamento: Alinhamento,
    cores: HashMap<String, u32>,
    classe: Classe,
    /// As declarações em vigor neste grupo.
    estado: Estado,
    /// `\parskip`, quando o documento o define.
    parskip: Option<f32>,
    /// O vão entre itens (`\itemsep` + `\parsep`) de `itemize` e de `enumerate`.
    itemsep: [f32; 2],
    cor_marcador: [u32; 2],
    /// `\vspace` em espera: vira o espaço antes do próximo bloco.
    vspace: f32,
    /// `\vfill` em espera: o próximo bloco ganha o espaço elástico antes (`Atrib::encher`).
    encher: bool,
    /// O espaço do fim da lista ou do `center` que acabou de fechar (o `\addvspace` do LaTeX).
    fim_de_ambiente: f32,
    /// O que o leitor não entendeu (compartilhado com os analisadores filhos).
    avisos: avisos::Coletor,
    /// Chave da fonte → (autores como o texto os cita, ano).
    fontes: std::rc::Rc<HashMap<String, (String, String, String)>>,
    /// Rótulo do `\label` → o número que o `\ref` mostra e o nome do que ele numera ("seção", "figura").
    rotulos: std::rc::Rc<HashMap<String, (String, String)>>,
    /// O título que cada rótulo nomeia, em LaTeX (o `\nameref`).
    nomes_rotulos: std::rc::Rc<HashMap<String, String>>,
    /// Sigla (`\newacronym`, `\DeclareAcronym`, `\acro`) → (curta, longa), e as já usadas: o `\gls`
    /// da primeira vez sai por extenso.
    siglas: std::rc::Rc<HashMap<String, pacotes::Sigla>>,
    siglas_usadas: std::rc::Rc<std::cell::RefCell<std::collections::HashSet<String>>>,
    /// A largura do texto em pontos (o `\linewidth` das imagens).
    largura_util: f32,
    /// `\captionsetup{font=bf}`: a legenda inteira ("Figura 1 – …") em negrito.
    legenda_negrito: bool,
    /// `\renewcommand{\arraystretch}{1.5}`: quanto as linhas da tabela esticam (0 = o normal).
    estica_tabela: f32,
    /// `\rowcolors{2}{a}{b}`: a cor que pinta uma linha sim, outra não, e se são as pares.
    zebra: Option<(u32, bool)>,
    /// `\title`, `\author` e `\date` como estão no código (o `\maketitle` os compõe).
    titulo_fonte: String,
    autor_fonte: String,
    subtitulo_fonte: String,
    instituicao_fonte: String,
    data_fonte: Option<String>,
    /// `\setstretch`, `\onehalfspacing`, `\doublespacing`: quanto a entrelinha do texto estica.
    espaco: f32,
    /// Dentro de `figure`: o `\caption` é de figura; dentro de `subfigure`, a letra dela.
    em_figura: bool,
    subfigura: Option<char>,
    proxima_subfigura: std::rc::Rc<std::cell::Cell<u8>>,
    /// Dentro do `quadro` do `abntex2`: a legenda sai "Quadro N – …", com a contagem dos quadros.
    em_quadro: bool,
    quadros: std::rc::Rc<std::cell::Cell<u32>>,
    /// `\newtheorem` e `\newtcolorbox` do preâmbulo, e os números dos teoremas na ordem do texto.
    teoremas: std::rc::Rc<HashMap<String, pacotes::Teorema>>,
    numeros_teoremas: std::rc::Rc<std::cell::RefCell<std::collections::VecDeque<String>>>,
    caixas: std::rc::Rc<HashMap<String, pacotes::Caixa>>,
    /// As listas do `\newlist` (o `artigo` de uma norma): numerada ou não e as opções de cada nível.
    listas_novas: std::rc::Rc<HashMap<String, (bool, Vec<String>)>>,
    /// As listas do `\newlist` abertas em volta (o nível de cada uma conta à parte, como no `enumitem`).
    listas_abertas: Vec<String>,
    /// Quantos `itemize` e quantos `enumerate` estão abertos (o rótulo padrão do LaTeX vai por eles).
    profundidade: [u8; 2],
    /// A parte do `vspace` em espera que veio no meio do parágrafo (`texto\\bigskip`): o TeX a põe
    /// depois da linha, e o `\\topsep` da lista seguinte soma a ela em vez de ficar com o maior.
    vspace_em_linha: f32,
    /// O preâmbulo troca os rótulos padrão (`\\labelitemi`, `\\setlist[itemize]{label=…}`): o FeatherDocs não põe os do LaTeX.
    rotulos_do_preambulo: bool,
    /// O número de cada `lstlisting` com legenda, na ordem do texto.
    listagens: std::rc::Rc<std::cell::Cell<u32>>,
    listings_utf8: bool,
    /// A linguagem de cada estilo do `\lstdefinestyle{bash}{language=bash,…}`.
    estilos_lst: std::rc::Rc<(String, HashMap<String, String>)>,
    /// Os estilos, `pics` e variáveis que o preâmbulo define para os desenhos TikZ.
    tikz: std::rc::Rc<tikz::Definicoes>,
    /// Os tipos de coluna do `\newcolumntype`: a letra → (argumentos, o que ela vale).
    tipos_de_coluna: std::rc::Rc<HashMap<char, (usize, String)>>,
    /// O `\urlstyle{…}` do preâmbulo; vazio = o `tt` do pacote `url`.
    estilo_url: String,
    /// O `tabsize` do `listings` (8 se o preâmbulo não diz).
    tabulacao: usize,
    /// O `\sisetup{output-decimal-marker={.}}`: o `siunitx` escreve o número com ponto (sem ele, vírgula).
    ponto_decimal: bool,
    /// A língua do `babel`/`polyglossia` ("en-US", "es-ES"; vazio = português): as palavras que o
    /// LaTeX escreve sozinho ("Figure", "Listado") vão nela.
    idioma: String,
}

/// O quanto a entrelinha estica pelo `setspace` (`\onehalfspacing`, `\doublespacing`, `\setstretch{x}`)
/// ou pelo `\linespread{x}`; 0 se nada a muda. Vale o último.
fn espaco_do(s: &str) -> f32 {
    let mut espaco = 0.0;
    let mut i = 0;
    while let Some(p) = s[i..].find('\\') {
        i += p;
        let (nome, n) = comando(&s[i..]);
        i += n;
        espaco = match nome {
            "onehalfspacing" | "OnehalfSpacing" => 1.25,
            "doublespacing" | "DoubleSpacing" => 1.667,
            "singlespacing" | "SingleSpacing" => 1.0,
            "setstretch" | "linespread" => grupo(&s[i..]).and_then(|(g, _)| g.trim().parse().ok()).unwrap_or(espaco),
            _ => espaco,
        };
    }
    espaco
}

/// O `\arraystretch` de um `\renewcommand{\arraystretch}{1.5}` (ou sem chaves no nome); 0 se não há.
fn estica_do(s: &str) -> f32 {
    let Some(p) = s.find("\\arraystretch") else { return 0.0 };
    let depois = s[p + 13..].trim_start_matches('}');
    grupo(depois).and_then(|(g, _)| g.trim().parse().ok()).unwrap_or(0.0)
}

/// A largura do `\includegraphics[width=…]` em pontos (0 = a natural); `0.8\linewidth` é fração da largura do texto.
/// A largura e a altura (`height=`, 0 sem ela) do `\includegraphics[…]`. Com só a altura, a largura
/// sai da proporção do arquivo (`projeto::embutir_imagens`). Com as duas e `keepaspectratio`, a altura
/// vai negativa: é a caixa onde a imagem cabe sem deformar, resolvida com a proporção do arquivo.
fn tamanho_da_imagem(opcoes: &str, ctx: &Ctx) -> (f32, f32) {
    let o = opcoes_chave_valor(opcoes);
    let altura = o.iter().find(|(k, _)| k == "height").and_then(|(_, v)| comprimento(v, ctx)).unwrap_or(0.0).max(0.0);
    let largura = largura_da_imagem(opcoes, ctx);
    let caixa = largura > 0.0 && altura > 0.0 && o.iter().any(|(k, v)| k == "keepaspectratio" && v.trim() != "false");
    (largura, if caixa { -altura } else { altura })
}

fn largura_da_imagem(opcoes: &str, ctx: &Ctx) -> f32 {
    let o = opcoes_chave_valor(opcoes);
    let Some((_, v)) = o.iter().find(|(k, _)| k == "width") else {
        // `scale=0.7`: a fração do tamanho natural, que só o arquivo diz (vai negativa até lá).
        return o.iter().find(|(k, _)| k == "scale").and_then(|(_, v)| v.trim().parse::<f32>().ok()).filter(|e| *e > 0.0).map_or(0.0, |e| -e);
    };
    let v = v.clone();
    // `0.8\textwidth` é como o FeatherDocs escreve a imagem sem tamanho próprio (a do arquivo).
    if v.replace(' ', "") == "0.8\\textwidth" {
        return 0.0;
    }
    comprimento(&v, ctx).unwrap_or(0.0)
}

/// Uma medida em pontos: `0.48\textwidth` (a largura do texto em volta), `3cm`, `12pt`.
fn comprimento(v: &str, ctx: &Ctx) -> Option<f32> {
    for linha in ["\\linewidth", "\\textwidth", "\\columnwidth", "\\hsize"] {
        if let Some(f) = v.trim().strip_suffix(linha) {
            return Some(f.trim().parse::<f32>().unwrap_or(1.0) * ctx.largura_util);
        }
    }
    dimensao(v, ctx.classe)
}

/// Os títulos que o preâmbulo põe em maiúsculas: a opção `section=TITLE` da abnTeX2 ou o
/// `\titleformat{\section}{…\MakeUppercase}` do `titlesec`.
fn titulos_em_maiusculas(doc: &mut Documento, preambulo: &str, capitulo: bool) {
    let opcoes = preambulo.find("\\documentclass").and_then(|i| opcional(&preambulo[i + 14..])).map_or(String::new(), |(o, _)| o.replace([' ', '\n', '\t'], ""));
    let mut niveis = Vec::new();
    for (k, divisao) in ["chapter", "section", "subsection", "subsubsection"].iter().enumerate() {
        let pelo_titlesec = formato_do_titulo(preambulo, divisao).is_some_and(|g| g.contains("\\MakeUppercase"));
        if opcoes.contains(&format!("{divisao}=TITLE")) || pelo_titlesec {
            // O nível do título no documento: com `\chapter`, a seção é o nível 2.
            niveis.push(u8::try_from(k).unwrap_or(0) + u8::from(capitulo || k == 0));
        }
    }
    for b in &mut doc.blocos {
        if let Conteudo::Titulo { nivel, texto } = &mut b.conteudo {
            if niveis.contains(nivel) {
                for t in texto.iter_mut().filter(|t| t.marca.is_none() && t.estilo & MATEMATICA == 0) {
                    t.texto = t.texto.to_uppercase();
                }
            }
        }
    }
}

/// O estilo do `\titleformat{\divisao}[forma]{estilo}…` ou do `\titleformat*{\divisao}{estilo}` do `titlesec`.
fn formato_do_titulo<'a>(preambulo: &'a str, divisao: &str) -> Option<&'a str> {
    [format!("\\titleformat{{\\{divisao}}}"), format!("\\titleformat*{{\\{divisao}}}")].iter().find_map(|forma| {
        // O último vale, como no LaTeX (o modelo define e o documento troca depois).
        let r = &preambulo[preambulo.rfind(forma.as_str())? + forma.len()..];
        let r = opcional(r).filter(|_| r.trim_start().starts_with('[')).map_or(r, |(_, k)| &r[k..]);
        grupo(r).map(|g| g.0)
    })
}

/// O `\centering`/`\filcenter` (ou `\raggedleft`/`\filleft`) no estilo do `\titleformat`: o título
/// daquela divisão centrado (ou à direita).
fn titulos_alinhados(doc: &mut Documento, preambulo: &str, capitulo: bool) {
    let mut alinhamentos: [Option<Alinhamento>; 7] = Default::default();
    for (divisao, sem, com) in DIVISOES {
        let nivel = usize::from(if capitulo { com } else if divisao == "chapter" { continue } else { sem });
        let Some(estilo) = formato_do_titulo(preambulo, divisao) else { continue };
        alinhamentos[nivel] = if estilo.contains("\\centering") || estilo.contains("\\filcenter") {
            Some(Alinhamento::Centro)
        } else if estilo.contains("\\raggedleft") || estilo.contains("\\filleft") {
            Some(Alinhamento::Direita)
        } else {
            None
        };
    }
    for b in &mut doc.blocos {
        if let Conteudo::Titulo { nivel, .. } = b.conteudo {
            if let Some(a) = alinhamentos[usize::from(nivel.min(6))] {
                b.atrib.alinhamento = a;
            }
        }
    }
}

/// O `\titleformat{\chapter}[display]{…\centering}{\MakeUppercase{\chaptertitlename}\ \thechapter}…` do
/// `titlesec`: o rótulo ("CAPÍTULO I") numa linha e o nome na de baixo. O rótulo entra no texto do título,
/// que sai sem o número do motor; só quando todas as divisões numeradas são assim, senão a contagem do
/// motor ficaria sem os capítulos.
fn titulos_em_bloco(doc: &mut Documento, preambulo: &str, capitulo: bool) {
    let mut rotulos: [Option<(String, bool)>; 7] = Default::default();
    for (divisao, sem, com) in DIVISOES {
        let nivel = usize::from(if capitulo { com } else if divisao == "chapter" { continue } else { sem });
        let formato = format!("\\titleformat{{\\{divisao}}}");
        let Some(i) = preambulo.find(&formato) else { continue };
        let resto = &preambulo[i + formato.len()..];
        let Some((_, n)) = opcional(resto).filter(|(f, _)| f.trim() == "display") else { continue };
        let resto = &resto[n..];
        let Some((estilo, n)) = grupo(resto) else { continue };
        let Some((rotulo, _)) = grupo(&resto[n..]) else { continue };
        rotulos[nivel] = Some((rotulo_da_divisao(rotulo, preambulo), estilo.contains("\\centering")));
    }
    let todos = doc.blocos.iter().all(|b| match &b.conteudo {
        Conteudo::Titulo { nivel, .. } => b.atrib.sem_numero || rotulos[usize::from((*nivel).min(6))].is_some(),
        _ => true,
    });
    if !todos || rotulos.iter().all(Option::is_none) {
        return;
    }
    let compacto = preambulo.replace([' ', '\n'], "");
    let mut contadores = [0u32; 7];
    for i in 0..doc.blocos.len() {
        let depois_do_anterior = i.checked_sub(1).and_then(|j| doc.blocos[j].atrib.depois).unwrap_or(0.0);
        let b = &mut doc.blocos[i];
        let Conteudo::Titulo { nivel, texto } = &mut b.conteudo else { continue };
        let n = usize::from((*nivel).min(6));
        let Some((modelo, centro)) = &rotulos[n] else { continue };
        if *centro {
            b.atrib.alinhamento = Alinhamento::Centro;
        }
        // O `\chapter` do `titlesec` abre com `\vspace*`: o espaço de antes soma com o do bloco de cima.
        if capitulo && n == 1 {
            let antes = featherdocs_core::modelo::Estilo::do_latex(1, &b.latex).and_then(|e| e.antes).unwrap_or(0.0);
            b.atrib.antes = Some(antes + depois_do_anterior.max(b.atrib.antes.unwrap_or(0.0)));
        }
        if b.atrib.sem_numero {
            continue;
        }
        contadores[n] += 1;
        for c in &mut contadores[n + 1..] {
            *c = 0;
        }
        let mut rotulo = modelo.clone();
        for (divisao, sem, com) in DIVISOES {
            let k = usize::from(if capitulo { com } else if divisao == "chapter" { continue } else { sem });
            let estilo = ["Roman", "roman", "Alph", "alph"].into_iter().find(|e| compacto.contains(&format!("\\the{divisao}}}{{\\{e}{{{divisao}}}}}")) || compacto.contains(&format!("\\the{divisao}{{\\{e}{{{divisao}}}}}")));
            let c = contadores[k];
            let numero = match estilo {
                Some("Roman") => featherdocs_core::paginacao::romano(c),
                Some("roman") => featherdocs_core::paginacao::romano(c).to_lowercase(),
                Some("Alph") => featherdocs_core::paginacao::letra(c),
                Some("alph") => featherdocs_core::paginacao::letra(c).to_lowercase(),
                _ => c.to_string(),
            };
            rotulo = rotulo.replace(&format!("\\the{divisao}"), &numero);
        }
        let primeiro = texto.first().cloned().unwrap_or_default();
        texto.insert(0, Trecho { texto: format!("{}{}", rotulo.trim(), featherdocs_core::modelo::QUEBRA_DE_LINHA), link: None, marca: None, ..primeiro });
        b.atrib.sem_numero = true;
    }
}

/// O rótulo do `\titleformat` em texto, com o `\the…` da divisão ainda por trocar pelo número.
fn rotulo_da_divisao(rotulo: &str, preambulo: &str) -> String {
    let nome = if ["brazil", "portugu", "spanish"].iter().any(|l| preambulo.contains(l)) { "Capítulo" } else { "Chapter" };
    let mut r = rotulo.replace("\\chaptertitlename", nome).replace("\\chaptername", nome).replace("\\ ", " ").replace('~', " ");
    while let Some(i) = r.find("\\MakeUppercase") {
        let fim = grupo(&r[i + 14..]).map_or(i + 14, |(_, k)| i + 14 + k);
        let dentro = grupo(&r[i + 14..]).map_or(String::new(), |(g, _)| g.to_uppercase());
        r.replace_range(i..fim, &dentro);
    }
    r.replace(['{', '}'], "")
}

/// `\newcolumntype{R}[1]{>{\RaggedLeft\arraybackslash}p{#1}}`: a letra, quantos argumentos e o que ela vale.
fn tipos_de_coluna(preambulo: &str) -> HashMap<char, (usize, String)> {
    let mut saida = HashMap::new();
    for (i, _) in preambulo.match_indices("\\newcolumntype") {
        let resto = &preambulo[i + 14..];
        let Some((letra, mut k)) = grupo(resto) else { continue };
        let args = opcional(&resto[k..]).map_or(0, |(n, len)| {
            k += len;
            n.trim().parse().unwrap_or(0)
        });
        if let (Some(c), Some((def, _))) = (letra.trim().chars().next(), grupo(&resto[k..])) {
            saida.insert(c, (args, def.to_string()));
        }
    }
    saida
}

/// O `{l p{2cm} R{6cm}}` do começo do corpo com os tipos do `\newcolumntype` trocados pelo que valem.
fn expandir_tipos_de_coluna(corpo: &str, tipos: &HashMap<char, (usize, String)>) -> String {
    let Some((spec, k)) = grupo(corpo).filter(|_| !tipos.is_empty() && corpo.starts_with('{')) else { return corpo.to_string() };
    let mut saida = String::new();
    let mut j = 0;
    while let Some(c) = spec[j..].chars().next() {
        j += c.len_utf8();
        match tipos.get(&c) {
            Some((args, def)) => {
                let mut def = def.clone();
                for n in 1..=*args {
                    let Some((a, len)) = grupo(spec[j..].trim_start()) else { break };
                    j += spec[j..].len() - spec[j..].trim_start().len() + len;
                    def = def.replace(&format!("#{n}"), a);
                }
                saida.push_str(&def);
            }
            None => {
                // O que vem num `{…}` (`p{2cm}`, `@{}`) não é tipo de coluna.
                saida.push(c);
                if let Some((g, len)) = grupo(&spec[j..]).filter(|_| spec[j..].starts_with('{')) {
                    saida.push_str(&format!("{{{g}}}"));
                    j += len;
                }
            }
        }
    }
    format!("{{{saida}}}{}", &corpo[k..])
}

/// `\lstdefinestyle{nome}{language=bash,…}`: a linguagem de cada estilo (o que herda de outro estilo
/// sem dizer a linguagem fica de fora).
/// Uma declaração de letra (`\\footnotesize\\bfseries\\color{x}`): o corpo, `NEGRITO`/`ITALICO`, a
/// família (`0` sem serifa, `SERIFA`, `CODIGO`) e a cor, cada um só se a declaração o diz.
fn letra(f: &str, classe: Classe, cores: &HashMap<String, u32>) -> (Option<f32>, u8, Option<u8>, Option<u32>) {
    let (mut tamanho, mut bits, mut familia, mut cor) = (None, 0, None, None);
    let mut k = 0;
    while let Some(p) = f[k..].find('\\') {
        k += p;
        let (nome, n) = comando(&f[k..]);
        k += n.max(1);
        match nome {
            "bfseries" => bits |= NEGRITO,
            "itshape" | "slshape" => bits |= ITALICO,
            "sffamily" => familia = Some(0),
            "rmfamily" => familia = Some(SERIFA),
            "ttfamily" => familia = Some(CODIGO),
            "color" => cor = grupo(&f[k..]).and_then(|(c, _)| resolver_cor(cores, c)).or(cor),
            _ => tamanho = classe.tamanho_de(nome).map(|t| if t == 0.0 { classe.tamanhos[4] } else { t }).or(tamanho),
        }
    }
    (tamanho, bits, familia, cor)
}

/// Os `\\lstset{…}` do preâmbulo, juntos, e as opções de cada `\\lstdefinestyle{nome}{…}`.
fn estilos_lst(preambulo: &str) -> (String, HashMap<String, String>) {
    let mut estilos = HashMap::new();
    for (i, _) in preambulo.match_indices("\\lstdefinestyle") {
        let resto = &preambulo[i + 15..];
        let Some((nome, k)) = grupo(resto) else { continue };
        let Some((o, _)) = grupo(&resto[k..]) else { continue };
        estilos.insert(nome.trim().to_string(), o.to_string());
    }
    let global = preambulo.match_indices("\\lstset").filter_map(|(i, _)| grupo(&preambulo[i + 7..]).map(|(o, _)| o)).collect::<Vec<_>>().join(",");
    (global, estilos)
}

/// As opções em vigor numa listagem, na ordem (a última vale): as do `\\lstset` e depois as dela,
/// com cada `style=` trocado pelas opções do estilo.
fn opcoes_lst(estilos: &(String, HashMap<String, String>), locais: &str) -> Vec<(String, String)> {
    fn abrir(o: &str, estilos: &HashMap<String, String>, saida: &mut Vec<(String, String)>, nivel: u8) {
        for (k, v) in opcoes_chave_valor(o) {
            match estilos.get(v.trim_matches(['{', '}']).trim()) {
                Some(e) if k == "style" && nivel < 8 => abrir(e, estilos, saida, nivel + 1),
                _ if k.is_empty() => {}
                _ => saida.push((k, v)),
            }
        }
    }
    let mut saida = Vec::new();
    abrir(&estilos.0, &estilos.1, &mut saida, 0);
    abrir(locais, &estilos.1, &mut saida, 0);
    saida
}

/// A letra de cada nível de título (índice = nível) como a classe `article`/`report` a faz: `\Large`
/// na seção, `\large` na subseção, negrito, na família do texto, com os espaços de antes e depois
/// (`3.5ex`/`2.3ex` na seção, `3.25ex`/`1.5ex` abaixo dela); o `\titleformat{…}{…}` troca tamanho,
/// negrito, itálico, família e cor. Formato de `Estilo::do_latex`.
fn formatos_dos_titulos(preambulo: &str, classe: Classe, cores: &HashMap<String, u32>, capitulo: bool) -> [String; 7] {
    let mut saida: [String; 7] = Default::default();
    let ex = classe.tamanhos[4] * 0.43;
    for (divisao, sem, com) in DIVISOES {
        let nivel = usize::from(if capitulo { com } else if divisao == "chapter" { continue } else { sem });
        let (mut tamanho, mut bits, mut cor) = (match divisao {
            "chapter" => classe.tamanhos[9],
            "section" => classe.tamanhos[6],
            "subsection" => classe.tamanhos[5],
            _ => classe.tamanhos[4],
        }, NEGRITO | classe.familia, 0u32);
        if let Some(f) = formato_do_titulo(preambulo, divisao) {
            let (t, b, familia, c) = letra(f, classe, cores);
            (tamanho, bits, cor) = (t.unwrap_or(tamanho), familia.unwrap_or(classe.familia) | b, c.unwrap_or(cor));
        }
        let (mut antes, mut depois) = match divisao {
            "chapter" => (50.0, 40.0),
            "section" => (3.5 * ex, 2.3 * ex),
            _ => (3.25 * ex, 1.5 * ex),
        };
        // `\titlespacing*{\chapter}{recuo}{antes}{depois}`.
        for espaco in [format!("\\titlespacing*{{\\{divisao}}}"), format!("\\titlespacing{{\\{divisao}}}")] {
            if let Some(i) = preambulo.find(&espaco) {
                let resto = &preambulo[i + espaco.len()..];
                let Some((_, a)) = grupo(resto) else { continue };
                let Some((v1, b)) = grupo(&resto[a..]) else { continue };
                antes = dimensao(v1, classe).unwrap_or(antes);
                depois = grupo(&resto[a + b..]).and_then(|(v2, _)| dimensao(v2, classe)).unwrap_or(depois);
            }
        }
        saida[nivel] = format!("{tamanho} {bits} {cor:08x} {antes} {depois}");
    }
    saida
}

/// "Silva", "Silva e Souza" (na ABNT, "SILVA; SOUZA"), "Silva et al.".
fn autores_no_texto(autores: &[featherdocs_core::modelo::Autor], entre: &str) -> String {
    match autores {
        [] => String::new(),
        [a] => a.sobrenome.clone(),
        [a, b] => format!("{}{entre}{}", a.sobrenome, b.sobrenome),
        [a, ..] => format!("{} et al.", a.sobrenome),
    }
}

/// O número de cada `\label`, contado como o LaTeX conta: o da última seção, figura, tabela ou
/// equação numerada aberta antes dele.
/// Os links como o `hyperref` os pinta com `colorlinks`: cada tipo na sua cor (`linkcolor`, `citecolor`,
/// `urlcolor`) e sem sublinhado. O `\textcolor` escrito à mão fica.
fn cores_dos_links(doc: &mut Documento, preambulo: &str, cores: &HashMap<String, u32>) {
    let mut opcoes = String::new();
    if let Some(p) = preambulo.find("{hyperref}") {
        if let Some(a) = preambulo[..p].rfind("\\usepackage") {
            opcoes.push_str(opcional(&preambulo[a + 11..p]).map_or("", |(o, _)| o));
        }
    }
    for (i, _) in preambulo.match_indices("\\PassOptionsToPackage") {
        if let Some((g, n)) = grupo(&preambulo[i + 21..]) {
            if preambulo[i + 21 + n..].trim_start().starts_with("{hyperref}") {
                opcoes.push(',');
                opcoes.push_str(g);
            }
        }
    }
    for (i, _) in preambulo.match_indices("\\hypersetup") {
        if let Some((g, _)) = grupo(&preambulo[i + 11..]) {
            opcoes.push(',');
            opcoes.push_str(g);
        }
    }
    let valor = |chave: &str| {
        opcoes.split(',').filter_map(|o| o.split_once('=').map(|(k, v)| (k.trim(), v.trim())).or(Some((o.trim(), "true")))).filter(|(k, _)| *k == chave).last().map(|(_, v)| v.to_string())
    };
    // Sem `colorlinks` (o `pdfborder={0 0 0}` da exportação, ou o `hyperref` puro, que só põe moldura na
    // tela) o link fica com a cor padrão: assim o código exportado volta igual.
    if !valor("colorlinks").is_some_and(|v| v != "false") {
        // O `hidelinks` escrito no documento deixa o link igual ao texto: preto e sem sublinhado.
        if valor("hidelinks").is_some() {
            for t in doc.blocos.iter_mut().flat_map(|b| b.conteudo.textos_mut()).flatten() {
                if t.link.is_some() && t.fmt.cor == 0 {
                    t.fmt.cor = 0x000000FF;
                }
            }
        }
        return;
    }
    let cor = |chave: &str, padrao: &str| valor(chave).and_then(|v| resolver_cor(cores, &v)).or_else(|| resolver_cor(cores, padrao)).unwrap_or(0x000000FF);
    let (interno, citacao, endereco) = (cor("linkcolor", "red"), cor("citecolor", "green"), cor("urlcolor", "magenta"));
    for t in doc.blocos.iter_mut().flat_map(|b| b.conteudo.textos_mut()).flatten() {
        if t.fmt.cor != 0 {
            continue;
        }
        t.fmt.cor = match (&t.marca, t.link.as_deref()) {
            (Some(m), _) if matches!(**m, Marca::Citacao { .. }) => citacao,
            (_, Some(l)) if l.starts_with("http") || l.starts_with("mailto:") => endereco,
            (_, Some(_)) => interno,
            _ => continue,
        };
    }
}

/// O número que cada `\label` mostra e o nome do que ele numera ("seção", "figura", "definição"),
/// e os números dos teoremas na ordem em que aparecem.
fn numeros_dos_rotulos(corpo: &str, teoremas: &HashMap<String, pacotes::Teorema>) -> (HashMap<String, (String, String)>, std::collections::VecDeque<String>) {
    let mut saida = HashMap::new();
    let mut fila = std::collections::VecDeque::new();
    let (mut secoes, mut figuras, mut tabelas, mut equacoes, mut listagens, mut sub) = ([0u32; 4], 0u32, 0u32, 0u32, 0u32, 0u8);
    let (mut apendice, mut quadros, mut flutuante, mut legendas, mut em_sub) = (false, 0u32, "", 0u32, false);
    // Contador de teorema → (seção em que contou por último, número).
    let mut contadores: HashMap<String, (u32, u32)> = HashMap::new();
    let mut atual = (String::new(), String::new());
    // Com capítulos, a seção é "2.14" (o número do capítulo na frente), como o `\\ref` do LaTeX escreve.
    let divisoes: &[&str] = if corpo.contains("\\chapter") { &["chapter", "section", "subsection", "subsubsection"] } else { &["section", "subsection", "subsubsection"] };
    let mut i = 0;
    while let Some(k) = corpo[i..].find('\\') {
        i += k;
        let (nome, n) = comando(&corpo[i..]);
        let depois = &corpo[i + n..];
        let nivel = divisoes.iter().position(|d| *d == nome);
        let ambiente = grupo(depois).map(|(g, _)| g.trim());
        if nome == "appendix" {
            apendice = true;
            secoes.fill(0);
        } else if let Some(nv) = nivel.filter(|_| !corpo[i..i + n].ends_with('*')) {
            secoes[nv] += 1;
            secoes[nv + 1..].fill(0);
            let mut partes: Vec<String> = secoes[..=nv].iter().map(u32::to_string).collect();
            if apendice {
                partes[0] = featherdocs_core::paginacao::letra(secoes[0]);
            }
            atual = (partes.join("."), if nome == "chapter" { "capítulo" } else { "seção" }.into());
        } else if nome == "begin" {
            match ambiente {
                Some("figure" | "figure*") => {
                    figuras += 1;
                    (sub, legendas) = (0, 0);
                    flutuante = "figura";
                    atual = (figuras.to_string(), "figura".into());
                }
                Some("subfigure") => {
                    atual = (format!("{figuras}{}", char::from(b'a' + sub)), "figura".into());
                    sub += 1;
                    em_sub = true;
                }
                // A tabela e o quadro ganham número no `\\caption` (a tabela sem legenda não conta), como no LaTeX.
                Some(t @ ("table" | "table*" | "longtable" | "quadro")) => flutuante = if t == "quadro" { "quadro" } else { "tabela" },
                Some("equation" | "align" | "gather" | "multline") => {
                    equacoes += 1;
                    atual = (equacoes.to_string(), "equação".into());
                }
                Some("lstlisting") => rotulo_da_listagem(depois, &mut listagens, &mut saida),
                Some(t) if teoremas.get(t).is_some_and(|t| t.numerado) => {
                    let t = &teoremas[t];
                    let numero = numero_do_teorema(t, secoes[0], &mut contadores);
                    fila.push_back(numero.clone());
                    atual = (numero, t.nome.to_lowercase());
                }
                _ => {}
            }
        } else if nome == "caption" && corpo[i..i + n].ends_with('*') {
            // `\caption*`: legenda sem número, não conta.
        } else if nome == "caption" && flutuante == "figura" {
            // A segunda legenda da mesma figura (uma em cada `minipage`) é outra figura, como no LaTeX.
            if !em_sub {
                legendas += 1;
                figuras += u32::from(legendas > 1);
                atual = (figuras.to_string(), "figura".into());
            }
        } else if nome == "caption" && !flutuante.is_empty() {
            let c = if flutuante == "quadro" { &mut quadros } else { &mut tabelas };
            *c += 1;
            atual = (c.to_string(), flutuante.into());
        } else if nome == "end" && matches!(ambiente, Some("figure" | "figure*")) {
            // A figura sem legenda nem subfigura não leva número.
            figuras -= u32::from(legendas == 0 && sub == 0);
            flutuante = "";
        } else if nome == "end" && matches!(ambiente, Some("table" | "table*" | "longtable" | "quadro")) {
            flutuante = "";
        } else if nome == "end" && ambiente == Some("subfigure") {
            em_sub = false;
            atual = (figuras.to_string(), "figura".into());
        } else if nome == "label" {
            if let Some((g, _)) = grupo(depois) {
                saida.entry(g.trim().to_string()).or_insert_with(|| atual.clone());
            }
        }
        i += n.max(1);
    }
    (saida, fila)
}

/// A listagem com `caption=` conta; o `label=` dela vem nas opções.
fn rotulo_da_listagem(depois: &str, listagens: &mut u32, saida: &mut HashMap<String, (String, String)>) {
    let opcoes = opcoes_chave_valor(opcional(&depois[grupo(depois).map_or(0, |g| g.1)..]).map_or("", |o| o.0));
    // Só a chave `caption` numera (o `captionpos=b` sozinho não), como em `codigo`.
    if opcoes.iter().any(|(k, _)| k == "caption") {
        *listagens += 1;
        if let Some((_, r)) = opcoes.into_iter().find(|(k, _)| k == "label") {
            saida.entry(r.trim_matches(['{', '}']).trim().to_string()).or_insert((listagens.to_string(), "listagem".to_string()));
        }
    }
}

/// O número do teorema numerado: o contador dele (zerado a cada seção, se for por seção).
fn numero_do_teorema(t: &pacotes::Teorema, secao: u32, contadores: &mut HashMap<String, (u32, u32)>) -> String {
    let c = contadores.entry(t.contador.clone()).or_insert((secao, 0));
    if t.por_secao && c.0 != secao {
        *c = (secao, 0);
    }
    c.1 += 1;
    if t.por_secao { format!("{}.{}", secao, c.1) } else { c.1.to_string() }
}

/// O título que cada `\label` nomeia (o `\nameref`): o da última divisão ou legenda antes dele.
fn nomes_dos_rotulos(corpo: &str) -> HashMap<String, String> {
    let mut saida = HashMap::new();
    let mut atual = "";
    let mut i = 0;
    while let Some(k) = corpo[i..].find('\\') {
        i += k;
        let (nome, n) = comando(&corpo[i..]);
        let depois = &corpo[i + n..];
        if matches!(nome, "part" | "chapter" | "section" | "subsection" | "subsubsection" | "paragraph" | "subparagraph" | "caption") {
            let d = depois.strip_prefix('*').unwrap_or(depois);
            let d = opcional(d).filter(|_| d.starts_with('[')).map_or(d, |(_, k)| &d[k..]);
            if let Some((g, _)) = grupo(d) {
                atual = g.trim();
            }
        } else if nome == "label" {
            if let Some((g, _)) = grupo(depois) {
                saida.entry(g.trim().to_string()).or_insert_with(|| atual.to_string());
            }
        }
        i += n.max(1);
    }
    saida
}

/// O idioma do documento: o principal do `babel` (a última opção) ou do `polyglossia`
/// (`\setmainlanguage`); se o texto todo ficou num idioma só (o `\selectlanguage` do começo), esse.
/// Os trechos no idioma do documento não repetem a marca. O português do Brasil é o vazio.
fn idioma_do_documento(doc: &mut Documento, preambulo: &str) {
    use featherdocs_core::modelo::Familia;
    let mut idioma = idioma_do_preambulo(preambulo).unwrap_or_default();
    let textos = || doc.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().filter(|t| !t.texto.trim().is_empty());
    let mut usados = textos().map(|t| t.fmt.mais.idioma);
    if let Some(primeiro) = usados.next().filter(|p| !p.vazia()) {
        if usados.all(|u| u == primeiro) {
            idioma = primeiro;
        }
    }
    for t in doc.blocos.iter_mut().flat_map(|b| b.conteudo.textos_mut()).flatten() {
        if t.fmt.mais.idioma == idioma {
            t.fmt.mais.idioma = Familia::default();
        }
    }
    // Um trecho sem marca num documento em outro idioma está em português (o `\selectlanguage{brazil}`).
    doc.extras.documento.idioma = if idioma.vazia() || idioma.nome() == "pt-BR" { String::new() } else { idioma.nome().to_string() };
}

/// A língua principal do `babel` (a última opção) ou do `\setmainlanguage` do `polyglossia`; `None` sem
/// nenhum dos dois.
fn idioma_do_preambulo(preambulo: &str) -> Option<featherdocs_core::modelo::Familia> {
    let do_babel = preambulo.match_indices("\\usepackage[").filter_map(|(i, _)| {
        let (opcoes, k) = opcional(&preambulo[i + 11..])?;
        (grupo(&preambulo[i + 11 + k..])?.0.trim() == "babel").then(|| opcoes.split(',').filter_map(idioma_do_babel).last()).flatten()
    }).last();
    let do_polyglossia = fonte_do_argumento(preambulo, "\\setmainlanguage").and_then(idioma_do_babel);
    do_polyglossia.or(do_babel).map(featherdocs_core::modelo::Familia::de)
}

/// O nome do `babel` (`english`, `brazil`) como etiqueta de idioma (`en-US`, `pt-BR`).
fn idioma_do_babel(nome: &str) -> Option<&'static str> {
    Some(match nome.trim() {
        "english" | "american" | "USenglish" | "canadian" => "en-US",
        "british" | "UKenglish" => "en-GB",
        "brazil" | "brazilian" => "pt-BR",
        "portuguese" | "portuges" => "pt-PT",
        "spanish" => "es-ES",
        "french" | "francais" => "fr-FR",
        "german" | "ngerman" => "de-DE",
        "italian" => "it-IT",
        _ => return None,
    })
}

/// A palavra que o LaTeX escreve sozinho ("figura", "Seção", "Listagem") na língua do `babel` do
/// documento, com a mesma caixa na primeira letra; em português (ou noutra língua) fica como está.
fn palavra(idioma: &str, pt: &str) -> String {
    let Some(t) = featherdocs_core::paginacao::rotulo_no_idioma(idioma, &maiuscula_inicial(pt)) else { return pt.to_string() };
    if pt.starts_with(char::is_lowercase) {
        let mut c = t.chars();
        c.next().map_or(String::new(), |p| p.to_lowercase().chain(c).collect())
    } else {
        t.to_string()
    }
}

/// A língua que vale no trecho: a do `\selectlanguage`/`\foreignlanguage` em volta (`e`, o estado
/// do texto) ou, sem ela, a do `babel` do preâmbulo.
fn lingua(ctx: &Ctx, e: featherdocs_core::modelo::Familia) -> &str {
    if e.vazia() { &ctx.idioma } else { e.nome() }
}

/// "seção 3" → "Seção 3".
fn maiuscula_inicial(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect())
}

/// A entrelinha do LaTeX (`\baselineskip` = 1,2 × o corpo) no múltiplo do FeatherDocs (1,4 × o corpo = 1,15).
/// A entrelinha é a de uma classe do LaTeX (corpo 10, 11 ou 12): na exportação não precisa de `\baselineskip`.
pub(crate) fn e_entrelinha_latex(v: f32) -> bool {
    [TAMANHOS_10PT, TAMANHOS_11PT, TAMANHOS_12PT].into_iter().any(|tamanhos| (Classe { tamanhos, ..Classe::default() }.entrelinha() - v).abs() < 0.01)
}

struct Analisador<'a> {
    s: &'a str,
    i: usize,
    ctx: Ctx,
    saida: Vec<Bloco>,
    /// O `\parindent` dos parágrafos do corpo (0 dentro de ambientes) e se o primeiro depois do
    /// título também recua (`indentfirst`).
    recuo: (f32, bool),
    /// O ambiente que está sendo lido começou parágrafo (ver `ambiente`).
    vertical: bool,
    /// A última `minipage` (ou a fila delas lado a lado): a próxima colada nela entra na mesma linha.
    minipages: Option<Minipages>,
    /// Os `\label` lidos antes de qualquer bloco (no começo de um ambiente): vão para o primeiro.
    rotulos_no_comeco: Vec<String>,
}

/// As `minipage` seguidas, sem linha em branco entre elas: no LaTeX ficam lado a lado, e aqui viram
/// uma tabela sem fios de uma linha, uma célula (com os blocos de dentro) por caixa.
struct Minipages {
    /// Onde os blocos delas começam e acabam na saída (outro bloco depois = não estão mais coladas).
    inicio: usize,
    fim: usize,
    larguras: Vec<f32>,
    caixas: Vec<Vec<Bloco>>,
}

/// Reparte os blocos de um `multicols` em `n` colunas de altura parecida (pela quantidade de linhas
/// que cada bloco deve ocupar na `largura`), sem partir bloco. `None` se o texto passa de uma página.
// shortcut: as linhas são estimadas (5 pt por letra, 45 linhas por coluna); medir com o motor se o equilíbrio ficar ruim.
fn colunas_equilibradas(blocos: &[Bloco], n: usize, largura: f32) -> Option<Vec<Vec<Bloco>>> {
    let por_linha = (largura / 5.0).max(10.0);
    let linhas: Vec<f32> = blocos
        .iter()
        .map(|b| match &b.conteudo {
            Conteudo::Imagem { .. } => 12.0,
            c => (featherdocs_core::alvo::texto_alvo(c, None).map_or(0, |t| featherdocs_core::inline::texto_puro(&t).chars().count()) as f32 / por_linha).ceil().max(1.0),
        })
        .collect();
    let total: f32 = linhas.iter().sum();
    if blocos.is_empty() || total / n as f32 > 45.0 {
        return None;
    }
    let alvo = total / n as f32;
    let mut caixas: Vec<Vec<Bloco>> = vec![Vec::new()];
    let mut soma = 0.0;
    for (b, &h) in blocos.iter().zip(&linhas) {
        // Fecha a coluna quando pôr o bloco nela a deixaria mais longe do alvo do que deixá-lo para a seguinte.
        let k = caixas.len();
        if k < n && !caixas[k - 1].is_empty() && soma + h - alvo * k as f32 > alvo * k as f32 - soma {
            caixas.push(Vec::new());
        }
        soma += h;
        if let Some(c) = caixas.last_mut() {
            c.push(b.clone());
        }
    }
    Some(caixas)
}

/// Níveis das divisões: `(comando, nível sem \chapter, nível com \chapter)`.
const DIVISOES: [(&str, u8, u8); 6] = [("chapter", 1, 1), ("section", 1, 2), ("subsection", 2, 3), ("subsubsection", 3, 4), ("paragraph", 4, 5), ("subparagraph", 5, 6)];

/// Comandos que o `\renewcommand` muda e que são parâmetros, não macros de texto.
const PARAMETROS: &[&str] = &["arraystretch", "baselinestretch", "bibname", "refname", "headrulewidth", "footrulewidth", "familydefault", "contentsname", "figurename", "tablename", "listfigurename", "listtablename", "thefootnote"];

/// Dos [`IGNORADOS`], os que mudariam o resultado e o FeatherDocs não reproduz (vão para o aviso);
/// os outros já foram lidos noutro lugar (`\pagestyle`, `\linenumbers`) ou não mudam nada.
const SEM_EFEITO: &[&str] = &["captionsetup", "arrayrulecolor", "renewcommand", "pagenumbering", "setlist", "dimexpr"];

/// Comandos que somem sozinhos, com quantos argumentos `{…}` levam junto.
const IGNORADOS: &[(&str, usize)] = &[
    ("documentclass", 1),
    ("usepackage", 1),
    ("label", 1),
    ("setlength", 2),
    ("pagestyle", 1),
    ("thispagestyle", 1),
    ("bibliographystyle", 1),
    ("bibliography", 1),
    ("noindent", 0),
    ("indent", 0),
    ("bigskip", 0),
    ("medskip", 0),
    ("smallskip", 0),
    ("par", 0),
    ("newline", 0),
    ("arraybackslash", 0),
    ("vfill", 0),
    ("relax", 0),
    ("clearpage", 0),
    ("pagebreak", 0),
    ("setlist", 1),
    ("dimexpr", 0),
    ("arrayrulecolor", 1),
    ("microtype", 0),
    ("pagenumbering", 1),
    ("captionsetup", 1),
    ("fancyhf", 1),
    ("selectfont", 0),
    // `\fontfamily{ppl}\selectfont`: a família pelo código do NFSS (a fonte do documento fica).
    ("fontfamily", 1),
    ("fontspec", 1),
    ("extramarks", 2),
    // O contador que a expansão não conhece (`\setcounter{secnumdepth}{0}`) não vira texto.
    ("setcounter", 2),
    ("addtocounter", 2),
    ("stepcounter", 1),
    ("refstepcounter", 1),
    ("newcounter", 1),
    // O marcador do PDF (`\pdfbookmark[0]{Sumário}{toc}`) não aparece na página.
    ("pdfbookmark", 2),
    ("fontseries", 1),
    ("fontshape", 1),
    // No corpo, `\renewcommand{\arraystretch}{1.5}` só muda a arrumação (as macros já foram lidas antes).
    ("renewcommand", 2),
    ("citebrackets", 0),
    ("linenumbers", 0),
    ("pagewiselinenumbers", 0),
    ("pagecolor", 1),
    ("nopagecolor", 0),
    ("hypersetup", 1),
    ("newlength", 1),
    ("addtolength", 2),
    ("settowidth", 2),
    ("crefname", 3),
    ("Crefname", 3),
    ("theoremstyle", 1),
    ("qedhere", 0),
    ("lstset", 1),
    ("sisetup", 1),
];

/// Junta `nome` aos rótulos do bloco (o id marcado aponta para a lista deles nos avisos).
fn rotular_bloco(ctx: &Ctx, b: &mut Bloco, nome: String) {
    if b.id & avisos::MARCA_DE_ROTULO != 0 {
        let indice = (b.id & !avisos::MARCA_DE_ROTULO) as usize;
        if let Some(v) = ctx.avisos.0.borrow_mut().rotulos.get_mut(indice) {
            v.push(nome);
        }
    } else {
        b.id = ctx.avisos.rotular(vec![nome]);
    }
}

impl<'a> Analisador<'a> {
    /// O `\topsep` da classe (8, 9 ou 10 pt): o espaço em volta de listas e teoremas.
    fn topsep(&self) -> f32 {
        (self.ctx.classe.tamanhos[4] * 0.8).round()
    }

    /// O vão entre os itens de uma lista de `nivel` (`\itemsep` + `\parsep`): o do preâmbulo no nível
    /// de fora; dentro, o da classe (`\@listii` 2 + 2 pt, `\@listiii` 2 + 0), a não ser que o
    /// `\setlist` tenha mudado o vão.
    fn vao_entre_itens(&self, ordenado: bool, nivel: u8) -> f32 {
        let vao = self.ctx.itemsep[usize::from(ordenado)];
        let corpo = self.ctx.classe.tamanhos[4];
        let padrao = 2.0 * if corpo >= 12.0 { 5.0 } else if corpo > 10.0 { 4.5 } else { 4.0 };
        let grande = corpo >= 12.0;
        match nivel {
            0 => vao,
            _ if (vao - padrao).abs() > 0.01 => vao,
            1 => if grande { 5.0 } else { 4.0 },
            _ => if grande { 2.5 } else { 2.0 },
        }
    }

    /// Espaço antes do bloco `de` e depois do último lido (o maior, se já tinham um).
    fn espaco_em_volta(&mut self, de: usize, espaco: f32) {
        if let Some(b) = self.saida.get_mut(de) {
            b.atrib.antes = Some(b.atrib.antes.unwrap_or(0.0).max(espaco));
        }
        if de >= self.saida.len() {
            return;
        }
        if let Some(b) = self.saida.last_mut() {
            b.atrib.depois = Some(b.atrib.depois.unwrap_or(0.0).max(espaco));
        }
    }

    fn novo(s: &'a str, ctx: Ctx) -> Self {
        Self { s, i: 0, ctx, saida: Vec::new(), recuo: (0.0, false), vertical: false, minipages: None, rotulos_no_comeco: Vec::new() }
    }

    /// Prende o `\label{nome}` ao último bloco lido (o título logo antes, a imagem da figura). Antes de
    /// qualquer bloco (`\begin{theorem}\label{t}`), espera o primeiro do ambiente.
    fn rotular(&mut self, nome: String) {
        match self.saida.last_mut() {
            Some(b) => rotular_bloco(&self.ctx, b, nome),
            None => self.rotulos_no_comeco.push(nome),
        }
    }

    fn push_bloco(&mut self, c: Conteudo) {
        let atrib = self.atrib_para(&c);
        self.saida.push(Bloco { id: 0, conteudo: c, atrib, mesclagens: Vec::new(), latex: String::new(), tabela: Default::default(), secao: None, revisao: None, imagem: Default::default(), curto: String::new() });
    }

    /// Os atributos que o contexto dá ao bloco: fundo, alinhamento, entrelinha, espaços
    /// (`\parskip`, `itemsep`, o `\vspace` em espera), cor do marcador e da régua.
    fn atrib_para(&mut self, c: &Conteudo) -> Atrib {
        let mut a = Atrib { fundo: self.ctx.fundo, alinhamento: self.ctx.alinhamento, ..Atrib::default() };
        let texto = matches!(c, Conteudo::Titulo { .. } | Conteudo::Paragrafo { .. } | Conteudo::Item { .. } | Conteudo::Citacao { .. });
        if texto {
            a.entrelinha = self.ctx.classe.entrelinha() * if self.ctx.espaco > 0.0 { self.ctx.espaco } else { 1.0 };
        }
        match c {
            Conteudo::Tabela { .. } => {
                if self.ctx.estica_tabela > 0.0 {
                    a.entrelinha = 1.15 * self.ctx.estica_tabela;
                }
                // Na tabela, o fundo pinta uma linha sim, outra não; `marcado` diz se são as pares.
                if let Some((cor, pares)) = self.ctx.zebra {
                    (a.fundo, a.marcado) = (cor, pares);
                }
            }
            Conteudo::Paragrafo { .. } => a.depois = self.ctx.parskip,
            Conteudo::Item { ordenado, nivel, .. } => {
                a.depois = Some(self.vao_entre_itens(*ordenado, *nivel));
                a.cor_marcador = self.ctx.cor_marcador[usize::from(matches!(c, Conteudo::Item { ordenado: true, .. }))];
            }
            Conteudo::Regua => {
                a.cor_borda = self.ctx.estado.cor;
                a.antes = Some(0.0);
                a.depois = Some(0.0);
            }
            _ => {}
        }
        a.encher = std::mem::take(&mut self.ctx.encher);
        // O fim da lista ou do `center` (o `\addvspace`) soma ao `\vspace` que vem logo depois; sem ele,
        // vale o maior, como já faz o "depois" do último bloco.
        let fim = std::mem::take(&mut self.ctx.fim_de_ambiente);
        if self.ctx.vspace != 0.0 && (texto || matches!(c, Conteudo::Regua)) {
            a.antes = Some((self.ctx.vspace + fim).max(0.0));
            self.ctx.vspace = 0.0;
        }
        self.ctx.vspace_em_linha = 0.0;
        a
    }

    /// Texto em linha com as declarações em vigor, que ficam como o texto as deixou.
    fn inline_aqui(&mut self, src: &str) -> Vec<Trecho> {
        let mut e = self.ctx.estado;
        let t = inline_em(src, &self.ctx, &mut e);
        self.ctx.estado = e;
        t
    }

    fn resto(&self) -> &'a str {
        &self.s[self.i..]
    }

    fn executar(self) -> Vec<Bloco> {
        // Cada ambiente (lista, grupo, tabela) lê o miolo com outro analisador: fundo demais estoura a
        // pilha. Passado o limite, o miolo fica como texto corrido.
        thread_local!(static FUNDO: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if FUNDO.get() >= 48 {
            return vec![Bloco::novo(0, Conteudo::Paragrafo { texto: vec![Trecho::simples(self.s.trim())] })];
        }
        FUNDO.set(FUNDO.get() + 1);
        let blocos = self.executar_dentro();
        FUNDO.set(FUNDO.get() - 1);
        blocos
    }

    fn executar_dentro(mut self) -> Vec<Bloco> {
        loop {
            let n = self.resto().len() - self.resto().trim_start().len();
            self.i += n;
            if self.i >= self.s.len() {
                break;
            }
            if !self.bloco() {
                self.paragrafo();
            }
        }
        if let Some(b) = self.saida.first_mut() {
            for nome in std::mem::take(&mut self.rotulos_no_comeco) {
                rotular_bloco(&self.ctx, b, nome);
            }
        }
        // O espaço pedido no fim (o `\\[8ex]` antes do `\end{center}`) fica embaixo do último bloco.
        if self.ctx.vspace > 0.0 {
            if let Some(b) = self.saida.last_mut() {
                b.atrib.depois = Some(b.atrib.depois.unwrap_or(0.0) + self.ctx.vspace);
            }
        }
        self.saida
    }

    /// Tenta tratar um bloco que começa aqui; `false` se é texto corrido.
    fn bloco(&mut self) -> bool {
        let r = self.resto();
        if r.starts_with("$$") {
            return self.equacao_de("$$", "$$");
        }
        if r.starts_with('{') {
            return self.grupo_com_blocos();
        }
        if !r.starts_with('\\') {
            return false;
        }
        // `\textcolor{cor}{\begin{tabular}…}`: a cor vale para os blocos de dentro.
        if let Some((g, k)) = r.strip_prefix("\\textcolor").and_then(|d| grupos(d, 2)).filter(|(g, _)| tem_bloco(g[1])) {
            let dentro = format!("\\color{{{}}}{}", g[0], g[1]);
            let filhos = Analisador::novo(&dentro, self.ctx.clone()).executar();
            self.saida.extend(filhos);
            self.i += "\\textcolor".len() + k;
            return true;
        }
        // `\fbox{\begin{minipage}…}`: a moldura preta em volta de blocos (em linha, só o texto sai).
        if r.starts_with("\\fbox") && grupo(&r[5..]).is_some_and(|(g, _)| g.contains("\\begin{minipage}") || g.contains("\\par")) {
            if let Some(feito) = self.caixa_colorida(None) {
                return feito;
            }
        }
        if r.starts_with("\\colorbox") || r.starts_with("\\fcolorbox") {
            if let Some(feito) = self.caixa_colorida(Some(r.starts_with("\\f"))) {
                return feito;
            }
        }
        let (nome, n) = comando(r);
        if nome == "[" {
            return self.equacao_de("\\[", "\\]");
        }
        if let Some(feito) = self.declaracao_de_bloco(nome, n) {
            return feito;
        }
        if let Some((_, a, b)) = DIVISOES.iter().find(|d| d.0 == nome) {
            return self.divisao(n, if self.ctx.capitulo { *b } else { *a });
        }
        if nome == "part" || nome == "part*" {
            return self.parte(n);
        }
        match nome {
            "begin" => self.ambiente(n),
            "maketitle" => {
                self.i += n;
                self.titulo_do_documento();
                true
            }
            // Numa página que acabou de começar a quebra não faz nada (o `\clearpage` depois da capa).
            "newpage" | "clearpage" | "pagebreak" if self.saida.last().map_or(true, |b| matches!(b.conteudo, Conteudo::QuebraDePagina)) => {
                self.i += n;
                true
            }
            "newpage" | "clearpage" | "pagebreak" => self.simples(n, Conteudo::QuebraDePagina),
            // O `\\textual` do `abntex2`: as páginas de antes (capa, resumo, sumário) contam, mas sem número.
            "feathertextual" => {
                self.i += n;
                if let Some(b) = self.saida.last_mut().filter(|b| matches!(b.conteudo, Conteudo::QuebraDePagina)) {
                    b.conteudo = Conteudo::QuebraDeSecao { inicio: featherdocs_core::modelo::InicioDeSecao::ProximaPagina };
                } else if !self.saida.is_empty() {
                    self.push_bloco(Conteudo::QuebraDeSecao { inicio: featherdocs_core::modelo::InicioDeSecao::ProximaPagina });
                }
                true
            }
            "printbibliography" | "bibliography" | "printindex" | "nocite" => self.referencias(nome, n),
            "tableofcontents" => self.simples(n, Conteudo::Sumario { niveis: 3, sem_numeros: false, sem_pontilhado: false, lista: 0, latex: true }),
            "listoffigures" => self.simples(n, Conteudo::Sumario { niveis: 1, sem_numeros: false, sem_pontilhado: false, lista: 1, latex: true }),
            "listoftables" => self.simples(n, Conteudo::Sumario { niveis: 1, sem_numeros: false, sem_pontilhado: false, lista: 2, latex: true }),
            "hrule" => {
                self.i += n;
                // `\hrule height 1pt width …`: só as medidas da régua; o texto depois continua.
                let r = self.resto();
                let mut k = 0;
                while let Some(p) = ["height", "width", "depth"].iter().find(|p| r[k..].trim_start().starts_with(**p)) {
                    let j = k + r[k..].len() - r[k..].trim_start().len() + p.len();
                    k = j + valor_tex(&r[j..]).unwrap_or(0);
                }
                self.i += k;
                self.push_bloco(Conteudo::Regua);
                true
            }
            "includegraphics" => self.imagem_solta(n),
            "caption" | "captionof" => self.legenda_solta(n),
            "label" => {
                self.i += n;
                if let Some((g, k)) = grupo(self.resto()) {
                    self.i += k;
                    self.rotular(g.trim().to_string());
                }
                true
            }
            "title" | "author" | "date" => self.guardar_meta(nome, n),
            _ => self.ignorado(nome, n),
        }
    }

    /// `{…}` que tem bloco dentro (`{\color{x}\hrule}`): é um grupo, o que ele declara não vaza.
    /// Sem bloco dentro, é texto (`false`).
    fn grupo_com_blocos(&mut self) -> bool {
        let Some((dentro, k)) = grupo(self.resto()) else { return false };
        // `{\Huge Título \par}` (o título de uma capa) também é um parágrafo só dele.
        if !tem_bloco(dentro) && !dentro.trim_end().ends_with("\\par") {
            return false;
        }
        let filhos = Analisador::novo(dentro, self.ctx.clone()).executar();
        // O espaço pendente (`\vspace`, `\\[7cm]`) foi para o primeiro bloco de dentro.
        if !filhos.is_empty() {
            self.ctx.vspace = 0.0;
        }
        self.saida.extend(filhos);
        self.i += k;
        true
    }

    /// `\colorbox[modelo]{fundo}{…}` e `\fcolorbox[modelo]{moldura}{fundo}{…}` com blocos dentro (o
    /// `\parbox` de dentro é só o que ele guarda); `None` se falta argumento.
    fn caixa_colorida(&mut self, moldura: Option<bool>) -> Option<bool> {
        let r = self.resto();
        let fbox = moldura.is_none();
        let moldura = moldura.unwrap_or(false);
        let mut p = if fbox { 5 } else if moldura { 10 } else { 9 };
        let modelo = opcional(&r[p..]).map(|(o, k)| {
            p += k;
            o
        });
        let cor = |nome: &str| match modelo {
            Some(m) => parsear_cor(m, nome),
            None => resolver_cor(&self.ctx.cores, nome),
        };
        let mut cor_moldura = 0;
        if moldura {
            let (c, k) = grupo(&r[p..])?;
            cor_moldura = cor(c).unwrap_or(0x000000FF);
            p += k;
        }
        let (cor_nome, k1) = if fbox { ("", 0) } else { grupo(&r[p..])? };
        if fbox {
            cor_moldura = 0x000000FF;
        }
        p += k1;
        let (mut conteudo, k2) = grupo(&r[p..])?;
        // A `minipage` de dentro só dá a largura: o conteúdo é o que importa.
        if let Some(dentro) = conteudo.trim().strip_prefix("\\begin{minipage}") {
            let mut k = 0;
            while let Some((_, n)) = opcional(&dentro[k..]) {
                k += n;
            }
            k += grupo(&dentro[k..]).map_or(0, |g| g.1);
            conteudo = dentro[k..].trim_end().strip_suffix("\\end{minipage}").unwrap_or(&dentro[k..]);
        }
        let fundo = cor(cor_nome).unwrap_or(0);
        self.i += p + k2;
        if let Some(dentro) = conteudo.trim().strip_prefix("\\parbox") {
            let mut k = 0;
            while let Some((_, n)) = opcional(&dentro[k..]) {
                k += n;
            }
            k += grupo(&dentro[k..]).map_or(0, |g| g.1);
            conteudo = grupo(&dentro[k..]).map_or(conteudo, |g| g.0);
        }
        let mut ctx = self.ctx.clone();
        ctx.fundo = fundo;
        if conteudo.contains("\\centering") {
            ctx.alinhamento = Alinhamento::Centro;
        }
        let filhos = Analisador::novo(conteudo, ctx).executar();
        self.caixa_de_blocos(filhos, fundo, cor_moldura);
        Some(true)
    }

    /// `\vspace`, `\centering`, `\raggedright`, `\raggedleft` entre blocos.
    fn declaracao_de_bloco(&mut self, nome: &str, n: usize) -> Option<bool> {
        match nome {
            "vspace" | "vspace*" => {
                let resto = &self.resto()[n..];
                let (g, k) = grupo(resto)?;
                if let Some(d) = dimensao(g, self.ctx.classe) {
                    self.ctx.vspace += d;
                }
                self.ctx.encher |= matches!(g.trim(), "\\fill" | "\\vfill" | "\\stretch{1}");
                self.i += n + k;
            }
            "vfill" | "vfil" => {
                self.ctx.encher = true;
                self.i += n;
            }
            // `\\bigskipamount` e companhia (12, 6 e 3 pt); no fim do parágrafo, o espaço é depois dele.
            "bigskip" | "medskip" | "smallskip" => {
                let d = match nome {
                    "bigskip" => 12.0,
                    "medskip" => 6.0,
                    _ => 3.0,
                };
                self.ctx.vspace += d;
                let antes = &self.s[..self.i];
                if !self.saida.is_empty() && antes[antes.trim_end().len()..].matches('\n').count() < 2 {
                    self.ctx.vspace_em_linha += d;
                }
                self.i += n;
            }
            "centering" => {
                self.ctx.alinhamento = Alinhamento::Centro;
                self.i += n;
            }
            // `\selectlanguage{english}` entre parágrafos: o texto daqui em diante fica nesse idioma.
            "selectlanguage" => {
                let (g, k) = grupo(&self.resto()[n..])?;
                if let Some(tag) = idioma_do_babel(g) {
                    self.ctx.estado.idioma = featherdocs_core::modelo::Familia::de(tag);
                }
                self.i += n + k;
            }
            "onehalfspacing" | "doublespacing" | "singlespacing" | "setstretch" | "linespread" => {
                let k = if matches!(nome, "setstretch" | "linespread") { grupo(&self.resto()[n..]).map_or(0, |g| g.1) } else { 0 };
                self.ctx.espaco = espaco_do(&self.resto()[..n + k]);
                self.i += n + k;
            }
            // `\rowcolors{2}{a}{b}`: da linha 2 em diante, as ímpares com `a` e as pares com `b`.
            // shortcut: uma cor só (a que não é branca), contada da segunda linha; duas cores pedem o motor.
            "rowcolors" => {
                let r = &self.resto()[n..];
                let k0 = opcional(r).map_or(0, |o| o.1);
                let (_, a) = grupo(&r[k0..])?;
                let (impar, b) = grupo(&r[k0 + a..])?;
                let (par, c) = grupo(&r[k0 + a + b..])?;
                let cor = |nome: &str| resolver_cor(&self.ctx.cores, nome).filter(|&c| c != 0xFFFFFFFF && c != 0);
                self.ctx.zebra = cor(impar).map(|c| (c, false)).or_else(|| cor(par).map(|c| (c, true)));
                self.i += n + k0 + a + b + c;
            }
            "raggedright" => {
                self.ctx.alinhamento = Alinhamento::Esquerda;
                self.i += n;
            }
            "raggedleft" => {
                self.ctx.alinhamento = Alinhamento::Direita;
                self.i += n;
            }
            _ => return None,
        }
        Some(true)
    }

    fn simples(&mut self, n: usize, c: Conteudo) -> bool {
        self.i += n;
        self.push_bloco(c);
        true
    }

    /// `\printbibliography[…]` (ou `\bibliography{…}`) e `\printindex` viram as listas geradas;
    /// o `\nocite{…}` só some (o `\nocite{*}` liga "todas" depois, em `ler`).
    fn referencias(&mut self, nome: &str, n: usize) -> bool {
        self.i += n;
        let mut opcoes = String::new();
        while let Some((o, k)) = opcional(self.resto()) {
            opcoes.push_str(o);
            self.i += k;
        }
        if nome != "printbibliography" && nome != "printindex" {
            if let Some((_, k)) = grupo(self.resto()) {
                self.i += k;
            }
        }
        // Com capítulos, as referências e o índice são um `\\chapter*`: começam numa página nova.
        if nome != "nocite" && self.ctx.capitulo {
            self.push_bloco(Conteudo::QuebraDePagina);
        }
        match nome {
            "printindex" => self.push_bloco(Conteudo::IndiceRemissivo),
            "nocite" => {}
            _ => {
                if let Some(titulo) = titulo_da_bibliografia(&opcoes) {
                    let mut ctx = self.ctx.clone();
                    ctx.classe.corpo = 0.0;
                    // O título fica no tamanho do estilo dele (a escala da letra não o troca pelo do corpo).
                    ctx.classe.escala = 1.0;
                    let texto = inline_em(&titulo, &ctx, &mut Estado::default());
                    self.push_bloco(Conteudo::Titulo { nivel: 1, texto });
                }
                self.push_bloco(Conteudo::Bibliografia { todas: false });
                // Só as fontes com a palavra-chave (`keyword=basica`, o `keywords` do `.bib`).
                if let Some((_, k)) = opcoes_chave_valor(&opcoes).into_iter().find(|(c, _)| c == "keyword") {
                    if let Some(b) = self.saida.last_mut() {
                        b.latex = format!("keyword={}", k.trim().trim_matches(['{', '}']));
                    }
                }
                self.rotular("@referencias".into());
            }
        }
        true
    }

    fn ignorado(&mut self, nome: &str, n: usize) -> bool {
        let Some((_, args)) = IGNORADOS.iter().find(|d| d.0 == nome) else { return false };
        // `\pagenumbering{arabic}` é o que o FeatherDocs já faz; os outros (roman…) não.
        let mut feito = nome == "pagenumbering" && grupo(&self.resto()[n..]).is_some_and(|(g, _)| g.trim() == "arabic");
        if nome == "renewcommand" {
            let r = &self.resto()[n..];
            if let Some((alvo, k)) = grupo(r) {
                let valor = grupo(&r[k..]).map_or("", |g| g.0).trim();
                match alvo.trim() {
                    // Vale para as tabelas deste grupo (o ambiente `table`), como no LaTeX.
                    "\\arraystretch" => {
                        self.ctx.estica_tabela = valor.parse().unwrap_or(0.0);
                        feito = true;
                    }
                    // Sem título na lista: ela já vem logo depois do título escrito pela pessoa.
                    "\\bibname" | "\\refname" => feito = valor.is_empty(),
                    _ => {}
                }
            }
        }
        if SEM_EFEITO.contains(&nome) && !feito {
            self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, &format!("\\{nome}"));
        }
        self.i += n;
        while let Some((_, k)) = opcional(self.resto()) {
            self.i += k;
        }
        for _ in 0..*args {
            if let Some((_, k)) = grupo(self.resto()) {
                self.i += k;
            }
        }
        true
    }

    fn guardar_meta(&mut self, nome: &str, n: usize) -> bool {
        let Some((g, k)) = grupo(&self.resto()[n..]) else { return false };
        let t = texto_puro(&inline(g, &self.ctx.cores)).trim().to_string();
        match nome {
            "title" => (self.ctx.titulo, self.ctx.titulo_fonte) = (t, g.to_string()),
            "author" => (self.ctx.autor, self.ctx.autor_fonte) = (t, g.to_string()),
            _ => self.ctx.data_fonte = Some(g.to_string()),
        }
        self.i += n + k;
        true
    }

    /// O `\maketitle` da classe `article`: título em `\LARGE`, autor e data em `\large`, centrados
    /// (o `\thanks` vira nota de rodapé; sem `\date`, a data de hoje).
    fn titulo_do_documento(&mut self) {
        let data = self.ctx.data_fonte.clone().unwrap_or_else(|| "\\today".into());
        // Os `\vskip` do `\maketitle`: 1,5 em entre título e autor, 1 em entre autor e data.
        let em = self.ctx.classe.tamanhos[4];
        let capa = [
            (self.ctx.titulo_fonte.clone(), "LARGE", 0.0),
            (self.ctx.subtitulo_fonte.clone(), "large", 0.5 * em),
            (self.ctx.autor_fonte.clone(), "large", 1.5 * em),
            (self.ctx.instituicao_fonte.clone(), "normalsize", 0.5 * em),
            (data, "large", em),
        ];
        for (fonte, tamanho, antes) in capa {
            let mut ctx = self.ctx.clone();
            ctx.estado.tamanho = ctx.classe.tamanho_de(tamanho).unwrap_or(0.0);
            // Vários autores (`\and`) ficam lado a lado, separados.
            let fonte = fonte.replace("\\and", "\\quad\\quad ");
            let texto = inline_em(&fonte, &ctx, &mut ctx.estado.clone());
            if texto.is_empty() {
                continue;
            }
            self.push_bloco(Conteudo::Paragrafo { texto });
            if let Some(b) = self.saida.last_mut() {
                b.atrib.alinhamento = Alinhamento::Centro;
                b.atrib.antes = Some(antes);
            }
        }
        self.ctx.vspace += 1.5 * em;
    }

    /// `\part{…}`: um título do primeiro nível, no meio da linha e sem número; nos documentos com
    /// capítulos, numa página nova.
    fn parte(&mut self, n: usize) -> bool {
        let de = self.saida.len();
        // Também no começo de um ambiente (o `\\partapendices` dentro do `apendicesenv`): a quebra repetida sai no fim.
        if self.ctx.capitulo {
            self.push_bloco(Conteudo::QuebraDePagina);
        }
        if !self.divisao(n, 1) {
            self.saida.truncate(de);
            return false;
        }
        if let Some(b) = self.saida.last_mut() {
            b.atrib.alinhamento = Alinhamento::Centro;
        }
        // Com capítulos (`book`, `report`, `abntex2`), a parte fica sozinha na página dela.
        if self.ctx.capitulo {
            self.push_bloco(Conteudo::QuebraDePagina);
        }
        true
    }

    fn divisao(&mut self, n: usize, nivel: u8) -> bool {
        let mut p = n;
        let mut curto = String::new();
        if let Some((o, k)) = opcional(&self.resto()[p..]) {
            curto = self.texto_curto(o);
            p += k;
        }
        let Some((g, k)) = grupo(&self.resto()[p..]) else { return false };
        let mut ctx = self.ctx.clone();
        ctx.classe.corpo = 0.0;
        // O título fica no tamanho do estilo dele (a escala da letra não o troca pelo do corpo).
        ctx.classe.escala = 1.0;
        let texto = inline_em(g, &ctx, &mut Estado::default());
        self.push_bloco(Conteudo::Titulo { nivel, texto });
        if let Some(b) = self.saida.last_mut() {
            b.curto = curto;
        }
        self.i += p + k;
        true
    }

    /// O texto curto do `\section[curto]`/`\caption[curta]`, para o sumário e as listas (sem formato).
    fn texto_curto(&self, o: &str) -> String {
        texto_puro(&inline_em(o, &self.ctx, &mut self.ctx.estado.clone())).trim().to_string()
    }

    fn equacao_de(&mut self, abre: &str, fecha: &str) -> bool {
        let corpo = &self.resto()[abre.len()..];
        let Some(f) = corpo.find(fecha) else { return false };
        self.push_bloco(Conteudo::Equacao { latex: unidades::em_formula(&limpar_formula(&corpo[..f]), self.ctx.ponto_decimal) });
        self.i += abre.len() + f + fecha.len();
        true
    }

    fn imagem_solta(&mut self, n: usize) -> bool {
        let mut p = n;
        let (mut largura, mut altura) = (0.0, 0.0);
        if let Some((o, k)) = opcional(&self.resto()[p..]) {
            (largura, altura) = tamanho_da_imagem(o, &self.ctx);
            p += k;
        }
        let Some((g, k)) = grupo(&self.resto()[p..]) else { return false };
        self.push_bloco(Conteudo::Imagem { origem: g.trim().to_string(), legenda: Vec::new(), largura, altura });
        self.i += p + k;
        true
    }

    /// `\caption{…}` fora da figura (na tabela) ou `\captionof{figure|table}{…}`: a legenda numerada.
    fn legenda_solta(&mut self, n: usize) -> bool {
        let mut p = n;
        let mut tipo = if self.ctx.em_figura { 1 } else { 2 };
        if self.resto()[..n].trim_end_matches('*').ends_with("captionof") {
            let Some((t, k)) = grupo(&self.resto()[p..]) else { return false };
            tipo = if t.trim() == "figure" { 1 } else { 2 };
            p += k;
        }
        let mut curta = String::new();
        if let Some((o, k)) = opcional(&self.resto()[p..]) {
            curta = self.texto_curto(o);
            p += k;
        }
        let sem_numero = self.resto()[..n].ends_with('*');
        let Some((g, k)) = grupo(&self.resto()[p..]) else { return false };
        let mut texto = self.inline_aqui(g);
        self.i += p + k;
        // `\caption*{Fonte: …}`: o texto da legenda, centrado, sem número e fora da lista de figuras.
        if sem_numero {
            self.push_bloco(Conteudo::Paragrafo { texto });
            if let Some(b) = self.saida.last_mut() {
                b.atrib.alinhamento = Alinhamento::Centro;
            }
            return true;
        }
        // A legenda da subfigura: "(a) …", sem número próprio, embaixo da imagem dela.
        if let Some(letra) = self.ctx.subfigura {
            texto.insert(0, Trecho { texto: format!("({letra}) "), estilo: self.ctx.classe.familia, ..Trecho::default() });
            match self.saida.last_mut().map(|b| &mut b.conteudo) {
                Some(Conteudo::Imagem { legenda, .. }) if legenda.is_empty() => *legenda = texto,
                _ => self.push_bloco(Conteudo::Paragrafo { texto }),
            }
            return true;
        }
        if self.ctx.legenda_negrito {
            texto.iter_mut().for_each(|t| t.estilo |= NEGRITO);
        }
        // O quadro não é tabela para o FeatherDocs: o número vai escrito, e a legenda é um parágrafo no meio.
        if self.ctx.em_quadro {
            let n = self.ctx.quadros.get() + 1;
            self.ctx.quadros.set(n);
            texto.insert(0, Trecho { texto: format!("{} {n} – ", palavra(lingua(&self.ctx, self.ctx.estado.idioma), "Quadro")), estilo: texto.first().map_or(0, |t| t.estilo), ..Trecho::default() });
            self.push_bloco(Conteudo::Paragrafo { texto });
            if let Some(b) = self.saida.last_mut() {
                b.atrib.alinhamento = Alinhamento::Centro;
            }
            return true;
        }
        self.push_legenda(texto, tipo);
        if let Some(b) = self.saida.last_mut() {
            b.curto = curta;
        }
        true
    }

    /// O parágrafo de legenda (1 figura, 2 tabela), centrado: o número sai sozinho ("Tabela 1 – ").
    fn push_legenda(&mut self, texto: Vec<Trecho>, tipo: u8) {
        self.push_bloco(Conteudo::Paragrafo { texto });
        if let Some(b) = self.saida.last_mut() {
            b.atrib.legenda = tipo;
            b.atrib.alinhamento = Alinhamento::Centro;
            b.latex = self.ctx.separador_legenda.to_string();
        }
    }

    /// Texto corrido até uma linha em branco, o começo de outro bloco ou o fim de parágrafo
    /// (`\par`, `\\`, `\newline`) fora de grupo.
    fn paragrafo(&mut self) {
        let inicio = self.i;
        let (fim, proximo) = self.fim_do_paragrafo(inicio);
        let texto = self.inline_aqui(&self.s[inicio..fim]);
        // O `\\[1ex]` que fechou o parágrafo: espaço antes do próximo.
        let espaco_depois = self.s[fim..proximo].strip_prefix("\\\\").and_then(opcional).and_then(|(d, _)| dimensao(d, self.ctx.classe));
        self.i = proximo;
        // O `\hfill` sozinho entre duas `minipage`/`subfigure` não é um parágrafo.
        let so_espaco = texto.iter().all(|t| t.marca.is_none() && t.texto.chars().all(|c| c == '\t' || c == ' '));
        if !texto.is_empty() && !so_espaco {
            self.push_bloco(Conteudo::Paragrafo { texto });
            if let Some(d) = recuo_suspenso(&self.s[inicio..fim], self.ctx.classe) {
                if let Some(b) = self.saida.last_mut() {
                    (b.atrib.recuo_esq, b.atrib.primeira) = (d, -d);
                }
            }
            // O `\label` e o `\hypertarget` no meio do texto levam o `\ref`/`\hyperlink` a este parágrafo.
            for alvo in ["\\label", "\\hypertarget"] {
                let mut r = &self.s[inicio..fim];
                while let Some(p) = r.find(alvo) {
                    r = &r[p + alvo.len()..];
                    if let Some((g, _)) = grupo(r).filter(|_| !r.starts_with(char::is_alphabetic)) {
                        self.rotular(g.trim().to_string());
                    }
                }
            }
            // O LaTeX recua o parágrafo novo (depois de linha em branco), não o que segue um título ou
            // um ambiente na mesma linha, nem o que pede `\noindent`.
            let antes = &self.s[..inicio];
            let novo = antes.trim_end_matches([' ', '\t']).is_empty() || antes[antes.trim_end().len()..].matches('\n').count() >= 2;
            let depois_do_titulo = matches!(self.saida.iter().rev().nth(1).map(|b| &b.conteudo), Some(Conteudo::Titulo { .. }));
            let (recuo, primeiro) = self.recuo;
            if recuo > 0.0 && novo && (primeiro || !depois_do_titulo) && !self.s[inicio..].trim_start().starts_with("\\noindent") && self.ctx.alinhamento != Alinhamento::Centro {
                if let Some(b) = self.saida.last_mut() {
                    b.atrib.primeira = recuo;
                }
            }
        }
        self.ctx.vspace += espaco_depois.unwrap_or(0.0);
    }

    /// Onde o parágrafo que começa em `inicio` termina e onde a leitura continua.
    fn fim_do_paragrafo(&mut self, inicio: usize) -> (usize, usize) {
        let mut j = inicio;
        let mut prof = 0i32;
        while j < self.s.len() {
            let r = &self.s[j..];
            if prof == 0 && j > inicio && (r.starts_with("\n\n") || r.starts_with("\n\r\n") || ComecaBloco::sim(r)) {
                return (j, j);
            }
            // Fórmula em linha: o `\\`, o `&` e o `\begin{pmatrix}` de dentro dela são da fórmula, não do parágrafo.
            if let Some(n) = fim_da_formula_em_linha(r) {
                j += n;
                continue;
            }
            if r.starts_with('\\') {
                let (nome, n) = comando(r);
                // `\\` sem medida é quebra de linha dentro do parágrafo; com medida (`\\[2mm]`) vira espaço entre parágrafos.
                let quebra = matches!(nome, "\\" | "newline" | "linebreak") && !(nome == "\\" && r[n..].starts_with('['));
                if prof == 0 && !quebra && matches!(nome, "\\" | "par") {
                    // O `[2mm]` é lido em `paragrafo`, depois de gravar este: o espaço é do de baixo.
                    let k = n + opcional(&r[n..]).map_or(0, |(_, len)| len);
                    return (j, j + k);
                }
                j += n.max(1);
                continue;
            }
            match r.chars().next() {
                // A `{` que nunca fecha (`\par{\centering …` do autor) não prende o resto do documento.
                Some('{') if prof > 0 || grupo(r).is_some() => prof += 1,
                Some('}') => prof -= 1,
                _ => {}
            }
            j += r.chars().next().map_or(1, char::len_utf8);
        }
        if j == inicio {
            j = inicio + self.s[inicio..].chars().next().map_or(1, char::len_utf8);
        }
        (j, j)
    }
}

/// O recuo suspenso do parágrafo: `\\hangindent=1cm` (TeX) ou `\\hangpara{1cm}{1}` (pacote `hanging`).
/// O parágrafo inteiro vai para a direita e a primeira linha volta à margem.
/// shortcut: o `\\hangafter`/o segundo argumento (quantas linhas ficam de fora) é sempre 1.
fn recuo_suspenso(texto: &str, classe: Classe) -> Option<f32> {
    if let Some(p) = texto.find("\\hangpara") {
        return grupo(&texto[p + 9..]).and_then(|(g, _)| dimensao(g, classe)).filter(|d| *d > 0.0);
    }
    let p = texto.find("\\hangindent")?;
    let resto = texto[p + 11..].trim_start().trim_start_matches('=').trim_start();
    let fim = resto.find(|c: char| c.is_whitespace() || c == '\\').unwrap_or(resto.len());
    dimensao(&resto[..fim], classe).filter(|d| *d > 0.0)
}

/// Há bloco neste texto (no nível de cima ou dentro de um grupo)?
fn tem_bloco(s: &str) -> bool {
    let mut j = 0;
    while j < s.len() {
        let r = &s[j..];
        // Também o bloco dentro de um grupo (`{\rowcolors… {\centering \begin{tabular}…}}`), em
        // qualquer profundidade: numa passada só, sem descer grupo por grupo (o que estourava a pilha).
        if ComecaBloco::sim(r) {
            return true;
        }
        if r.starts_with('\\') {
            j += comando(r).1.max(1);
            continue;
        }
        j += r.chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// O que, no meio do texto, abre um bloco novo.
struct ComecaBloco;

impl ComecaBloco {
    fn sim(r: &str) -> bool {
        if r.starts_with("$$") {
            return true;
        }
        if r.starts_with("\\\\") {
            return false;
        }
        if !r.starts_with('\\') {
            return false;
        }
        let (nome, _) = comando(r);
        DIVISOES.iter().any(|d| d.0 == nome)
            || matches!(
                nome,
                "begin" | "[" | "part" | "newpage" | "clearpage" | "pagebreak" | "feathertextual" | "bigskip" | "medskip" | "smallskip" | "maketitle" | "tableofcontents" | "listoffigures" | "listoftables" | "includegraphics" | "caption" | "hrule" | "end" | "colorbox" | "printbibliography" | "printindex" | "nocite"
            )
    }
}

/// O `title=` do `\printbibliography[…]`, que vira um título sem número (no sumário). `None` = a
/// lista com o título dela, no idioma da interface.
fn titulo_da_bibliografia(opcoes: &str) -> Option<String> {
    opcoes_chave_valor(opcoes).into_iter().find(|(c, _)| c == "title").map(|(_, v)| v.trim().trim_matches(['{', '}']).to_string())
}

/// O corpo sem o `\vfill` (ou `\vfil`) do fim, e se ele estava lá.
fn sem_vfill_no_fim(corpo: &str) -> (&str, bool) {
    let t = corpo.trim_end();
    ["\\vfill", "\\vfil"].iter().find_map(|v| t.strip_suffix(v)).map_or((corpo, false), |c| (c, true))
}

/// Se `r` começa uma fórmula em linha (`$…$`, `$$…$$`, `\(…\)`), quantos bytes ela ocupa até o fechamento.
fn fim_da_formula_em_linha(r: &str) -> Option<usize> {
    let (abre, fecha) = if r.starts_with("$$") {
        ("$$", "$$")
    } else if r.starts_with('$') {
        ("$", "$")
    } else if r.starts_with("\\(") {
        ("\\(", "\\)")
    } else {
        return None;
    };
    r[abre.len()..].find(fecha).map(|f| abre.len() + f + fecha.len())
}

fn limpar_formula(f: &str) -> String {
    let mut s = f.to_string();
    while let Some(i) = s.find("\\label{") {
        let Some((_, k)) = grupo(&s[i + 6..]) else { break };
        s.replace_range(i..i + 6 + k, "");
    }
    s.trim().to_string()
}

// ---------------------------------------------------------------------------
// Ambientes (`\begin{…}` … `\end{…}`)
// ---------------------------------------------------------------------------

/// O interior do ambiente `nome` que abre em `s` (logo depois do `\begin{nome}`) e o total de bytes até depois do `\end`.
fn corpo_do_ambiente<'a>(s: &'a str, nome: &str) -> Option<(&'a str, usize)> {
    let abre = format!("\\begin{{{nome}}}");
    let fecha = format!("\\end{{{nome}}}");
    let mut prof = 1;
    let mut j = 0;
    while j < s.len() {
        let r = &s[j..];
        if r.starts_with(&abre) {
            prof += 1;
            j += abre.len();
        } else if r.starts_with(&fecha) {
            prof -= 1;
            if prof == 0 {
                return Some((&s[..j], j + fecha.len()));
            }
            j += fecha.len();
        } else {
            j += r.chars().next().map_or(1, char::len_utf8);
        }
    }
    None
}

impl Analisador<'_> {
    fn ambiente(&mut self, n: usize) -> bool {
        let Some((nome, k)) = grupo(&self.resto()[n..]) else { return false };
        // O ambiente começa parágrafo (depois de linha em branco, de `\par` ou no começo): a lista e o
        // `center` ganham o `\partopsep`.
        let antes = &self.s[..self.i];
        let texto = antes.trim_end();
        self.vertical = antes[texto.len()..].matches('\n').count() >= 2 || texto.ends_with("\\par") || texto.is_empty();
        self.ctx.fim_de_ambiente = 0.0;
        let mut apos = &self.resto()[n + k..];
        let mut extra_p = 0;
        let mut largura = "";
        if nome == "minipage" || nome == "subfigure" {
            while let Some((_, opt_len)) = opcional(&apos[extra_p..]) {
                extra_p += opt_len;
            }
            if let Some((g, grp_len)) = grupo(&apos[extra_p..]) {
                largura = g;
                extra_p += grp_len;
            }
        } else if matches!(nome, "figure" | "figure*" | "table" | "table*") {
            // `[h]`, `[!htpb]`: onde o LaTeX põe o flutuante; aqui ele fica onde está.
            while let Some((_, opt_len)) = opcional(&apos[extra_p..]) {
                extra_p += opt_len;
            }
        } else if nome == "minted" {
            // `\begin{minted}[linenos]{python}`: as opções não são código.
            while let Some((_, opt_len)) = opcional(&apos[extra_p..]) {
                extra_p += opt_len;
            }
        } else if nome == "tabularx" || nome == "tabular*" {
            if let Some((_, grp_len)) = grupo(&apos[extra_p..]) {
                extra_p += grp_len;
            }
        } else if matches!(nome, "wrapfigure" | "wraptable" | "tblr" | "longtblr" | "talltblr") {
            // `\begin{wrapfigure}[linhas]{r}[saliência]{largura}`: a figura fica no próprio parágrafo.
            // `\begin{tblr}[opções]{…}`: as opções de fora não são da tabela.
            for i in 0..4 {
                let k = if i % 2 == 0 { opcional(&apos[extra_p..]).filter(|_| apos[extra_p..].starts_with('[')).map(|o| o.1) } else { grupo(&apos[extra_p..]).map(|g| g.1) };
                extra_p += k.unwrap_or(0);
                if nome.contains("tblr") && i == 0 {
                    break;
                }
            }
        }
        apos = &apos[extra_p..];
        let Some((corpo, total)) = corpo_do_ambiente(apos, nome) else { return false };
        self.i += n + k + extra_p + total;
        // `tabularray`, `nicematrix`, `tabu`: a tabela comum (do `tblr`, só o `colspec`).
        let tblr;
        let corpo = match grupo(corpo).filter(|(g, _)| nome.contains("tblr") && g.contains('=')) {
            Some((g, k)) => {
                let spec = opcoes_chave_valor(g).into_iter().find(|(c, _)| c.trim() == "colspec").map_or(String::new(), |(_, v)| v.trim().trim_start_matches('{').trim_end_matches('}').to_string());
                tblr = format!("{{{spec}}}{}", &corpo[k..]);
                tblr.as_str()
            }
            None => corpo,
        };
        let base = match nome.trim_end_matches('*') {
            "wrapfigure" => "figure",
            "wraptable" => "table",
            "tblr" | "longtblr" | "talltblr" | "NiceTabular" | "tabu" | "longtabu" => "tabular",
            b => b,
        };
        let antes = self.saida.len();
        self.ambiente_por_nome(nome, base, largura, corpo);
        // O `\vspace` em espera foi junto para os blocos de dentro (na cópia do contexto) e já foi usado.
        if self.saida.len() > antes {
            self.ctx.vspace = 0.0;
        }
        true
    }

    fn ambiente_por_nome(&mut self, nome: &str, base: &str, largura: &str, corpo: &str) {
        match base {
            "itemize" | "enumerate" => self.lista_em_volta(base, corpo),
            "description" => self.descricao(corpo),
            "verbatim" | "Verbatim" | "lstlisting" | "minted" => self.codigo(corpo, base),
            // O ambiente fica inteiro no LaTeX da equação: o feather-math sabe numerar (`equation`, `align`
            // sem estrela), alinhar no `&` e ler `\label`, `\tag` e `\nonumber`.
            "displaymath" | "math" => self.push_bloco(Conteudo::Equacao { latex: unidades::em_formula(&limpar_formula(corpo), self.ctx.ponto_decimal) }),
            "split" => self.push_bloco(Conteudo::Equacao { latex: format!("\\begin{{aligned}}{}\\end{{aligned}}", unidades::em_formula(corpo.trim(), self.ctx.ponto_decimal)) }),
            "equation" | "align" | "eqnarray" | "multline" | "gather" | "flalign" | "alignat" | "xalignat" | "dmath" | "dgroup" | "dseries" | "empheq" => self.equacao(nome, base, corpo),
            // O resumo da classe `article`: "Resumo" em negrito, centrado, e o texto recuado.
            "abstract" => self.resumo(corpo),
            "quote" | "quotation" | "quoting" => {
                let de = self.saida.len();
                self.citacao(corpo);
                self.espaco_em_volta(de, self.topsep());
            }
            // A citação longa do abnTeX2 (NBR 10520): 4 cm da margem, letra reduzida, entrelinha simples.
            "citacao" => self.citacao_abnt(corpo),
            // `supertabular`/`xtab`: a tabela que quebra entre páginas (o FeatherDocs já quebra).
            // O `array` fora de fórmula (o LaTeX reclama de `$` faltando): as mesmas linhas e células do `tabular`.
            "tabular" | "tabularx" | "supertabular" | "xtabular" | "mpsupertabular" | "mpxtabular" | "array" => self.tabular(corpo),
            // A `longtable` fica no meio da linha, a não ser que o `[l]`/`[r]` diga outra coisa.
            "longtable" => {
                self.tabular(corpo);
                let lado = opcional(corpo).map(|(o, _)| o.trim()).filter(|_| corpo.trim_start().starts_with('['));
                if let Some(b) = self.saida.iter_mut().rev().find(|b| matches!(b.conteudo, Conteudo::Tabela { .. })) {
                    b.atrib.alinhamento = match lado {
                        Some("l") => Alinhamento::Esquerda,
                        Some("r") => Alinhamento::Direita,
                        _ => Alinhamento::Centro,
                    };
                }
            }
            "figure" => self.figura(corpo),
            // A tabela flutuante com imagem dentro é uma figura; com `tabular`, os blocos de dentro.
            "table" if corpo.contains("\\includegraphics") && !corpo.contains("\\begin{tabular") => self.figura(corpo),
            "table" => self.ambiente_simples(corpo),
            "quadro" => {
                let mut ctx = self.ctx.clone();
                ctx.em_quadro = true;
                let corpo = opcional(corpo).filter(|_| corpo.trim_start().starts_with('[')).map_or(corpo, |(_, k)| &corpo[k..]);
                self.saida.extend(Analisador::novo(corpo, ctx).executar());
            }
            // Os do `ragged2e` (`Center`, `FlushLeft`, `FlushRight`) e o `raggedleft` alinham igual.
            "center" | "flushleft" | "flushright" | "raggedright" | "raggedleft" | "justify" | "Center" | "FlushLeft" | "FlushRight" => {
                let mut ctx = self.ctx.clone();
                ctx.alinhamento = match base {
                    "center" | "Center" => Alinhamento::Centro,
                    "flushright" | "raggedleft" | "FlushRight" => Alinhamento::Direita,
                    "justify" => Alinhamento::Justificado,
                    _ => Alinhamento::Esquerda,
                };
                // O `\vfill` do fim do ambiente vale para o bloco de depois dele.
                let (corpo, encher) = sem_vfill_no_fim(corpo);
                let filhos = Analisador::novo(corpo, ctx).executar();
                let de = self.saida.len();
                self.saida.extend(filhos);
                self.ctx.encher |= encher;
                // `center`, `flushleft` e `flushright` são uma lista de um item só (`trivlist`): o `\topsep`
                // (+ `\partopsep`) em volta. O `raggedright` e o `justify` só alinham.
                if matches!(base, "center" | "flushleft" | "flushright") {
                    let volta = self.topsep() + if self.vertical { self.ctx.classe.partopsep() } else { 0.0 };
                    self.espaco_em_volta(de, volta);
                    self.ctx.fim_de_ambiente = volta;
                }
            }
            // A capa: o que vem dentro, numa página só dela.
            // `\begin{multicols}{2}`: as colunas do documento só valem quando o ambiente é o corpo todo
            // (as colunas do FeatherDocs são do documento inteiro); no meio do texto, empilha e avisa.
            "multicols" | "multicols*" => self.multicols(corpo),
            "frame" => self.quadro_do_beamer(corpo),
            "titlepage" => {
                self.saida.extend(Analisador::novo(corpo, self.ctx.clone()).executar());
                self.push_bloco(Conteudo::QuebraDePagina);
            }
            "subfigure" => self.subfigura(largura, corpo),
            "tikzpicture" => self.tikz(corpo),
            "picture" => {
                // O `\\unitlength` que vale aqui: o último `\\setlength` antes do desenho (1 pt sem ele).
                let antes = &self.s[..self.i];
                const UNIDADE: &str = "\\setlength{\\unitlength}";
                let unidade = antes.rfind(UNIDADE).and_then(|p| grupo(&antes[p + UNIDADE.len()..])).and_then(|(g, _)| dimensao(g, self.ctx.classe)).unwrap_or(1.0);
                self.picture(corpo, unidade);
            }
            "proof" => self.prova(corpo),
            "tcolorbox" => self.tcolorbox(None, corpo),
            "mdframed" | "framed" => self.tcolorbox(Some(&pacotes::Caixa { args: 0, padrao: String::new(), opcoes: pacotes::MDFRAMED.to_string() }), corpo),
            t if self.ctx.teoremas.contains_key(t) => {
                let t = self.ctx.teoremas[t].clone();
                self.teorema(&t, corpo);
            }
            // Uma lista do `\newlist`: as opções do nível dela vão na frente do corpo, como se escritas ali.
            t if self.ctx.listas_novas.contains_key(t) => {
                let (numerada, niveis) = self.ctx.listas_novas[t].clone();
                let nivel = self.ctx.listas_abertas.iter().filter(|n| *n == t).count();
                let opcoes = niveis.get(nivel).or(niveis.last()).cloned().unwrap_or_default();
                let corpo = if corpo.trim_start().starts_with('[') || opcoes.is_empty() { corpo.to_string() } else { format!("[{opcoes}]{corpo}") };
                self.ctx.listas_abertas.push(t.to_string());
                self.lista(&corpo, numerada);
                self.ctx.listas_abertas.pop();
            }
            t if self.ctx.caixas.contains_key(t) => {
                let c = self.ctx.caixas[t].clone();
                self.tcolorbox(Some(&c), corpo);
            }
            // `\begin{small}`…`\end{small}`: a declaração de tamanho vale até o fim do ambiente.
            t if self.ctx.classe.tamanho_de(t).is_some() => {
                let mut ctx = self.ctx.clone();
                ctx.estado.tamanho = ctx.classe.tamanho_de(t).unwrap_or(0.0);
                let filhos = Analisador::novo(corpo, ctx).executar();
                self.saida.extend(filhos);
            }
            "minipage" => self.minipage(largura, corpo),
            // `\begin{otherlanguage}{english}` (`babel`): o `{english}` não é texto.
            "otherlanguage" => self.outro_idioma(corpo),
            // Os capítulos de dentro ganham o "APÊNDICE A –" depois (`apendices_do_abntex2`).
            "apendicesenv" | "anexosenv" | "featherbloco" | "sloppypar" | "landscape" | "trivlist" => self.ambiente_simples(corpo),
            // `comment` (pacote `comment`): texto escondido de propósito.
            "comment" => {}
            _ => self.ambiente_extra(base, corpo),
        }
    }

    /// `itemize`/`enumerate` com o espaço em volta.
    #[inline(never)]
    fn lista_em_volta(&mut self, base: &str, corpo: &str) {
        let (de, nivel, vertical) = (self.saida.len(), self.ctx.nivel_lista, self.vertical);
        let topsep = opcional(corpo).and_then(|(o, _)| opcoes_chave_valor(o).into_iter().find(|(k, _)| k == "topsep")).and_then(|(_, v)| dimensao(&v, self.ctx.classe));
        let em_linha = self.ctx.vspace_em_linha;
        self.lista(corpo, base == "enumerate");
        // Em volta: o `\topsep` (+ `\partopsep` se começa parágrafo); a de dentro de um item, o
        // `\topsep` dela mais o `\parsep` do item, que dá o vão entre os itens de fora. O
        // `topsep=` do `enumitem` troca o `\topsep` (o `\parsep` de fora é metade do vão).
        let volta = match (nivel, topsep) {
            (0, Some(t)) => t,
            (0, None) => self.topsep() + if vertical { self.ctx.classe.partopsep() } else { 0.0 },
            (n, Some(t)) => t + self.vao_entre_itens(base == "enumerate", n - 1) / 2.0,
            (n, None) => self.vao_entre_itens(base == "enumerate", n - 1),
        };
        self.espaco_em_volta(de, volta);
        if em_linha > 0.0 {
            if let Some(b) = self.saida.get_mut(de) {
                b.atrib.antes = Some(em_linha + volta);
            }
        }
        self.ctx.fim_de_ambiente = volta;
    }

    /// A equação numerada, com os `\label` de dentro ligados a ela.
    #[inline(never)]
    fn equacao(&mut self, nome: &str, base: &str, corpo: &str) {
        self.push_bloco(Conteudo::Equacao { latex: format!("\\begin{{{nome}}}{}\\end{{{nome}}}", unidades::em_formula(corpo.trim(), self.ctx.ponto_decimal)) });
        // O `\label` de dentro fica na fórmula (o feather-math o lê) e também liga o `\ref` a ela.
        if matches!(base, "equation" | "multline") && corpo.matches("\\label").count() > 1 {
            let segundo = corpo.match_indices("\\label").nth(1).map_or("", |(p, _)| corpo[p..].split('}').next().unwrap_or(""));
            self.ctx.avisos.anotar(TipoDeAviso::Erro, &format!("Package amsmath Error: Multiple \\label's: {segundo}}}"));
        }
        let mut r = corpo;
        while let Some(p) = r.find("\\label") {
            r = &r[p + 6..];
            if let Some((g, _)) = grupo(r) {
                self.rotular(g.trim().to_string());
            }
        }
    }

    /// O resumo da classe `article`.
    #[inline(never)]
    fn resumo(&mut self, corpo: &str) {
        let mut ctx = self.ctx.clone();
        ctx.estado.tamanho = ctx.classe.tamanho_de("small").unwrap_or(0.0);
        let ctx_pequeno = ctx.clone();
        ctx.estado.estilo |= NEGRITO;
        let titulo = inline_em(&palavra(lingua(&ctx, ctx.estado.idioma), "Resumo"), &ctx, &mut ctx.estado.clone());
        self.push_bloco(Conteudo::Paragrafo { texto: titulo });
        if let Some(b) = self.saida.last_mut() {
            b.atrib.alinhamento = Alinhamento::Centro;
        }
        // O texto é uma `quotation` em `\small`: recuado 2,5 em dos dois lados, sem barra nem itálico.
        let em = self.ctx.classe.tamanhos[4];
        for mut b in Analisador::novo(corpo, ctx_pequeno).executar() {
            b.atrib.recuo_esq = 2.5 * em;
            b.atrib.recuo_dir = 2.5 * em;
            self.saida.push(b);
        }
    }

    // Fora do `match` dos ambientes, como a `minipage`: o contexto copiado pesaria na pilha de cada nível.
    #[inline(never)]
    fn citacao_abnt(&mut self, corpo: &str) {
        let corpo = opcional(corpo).filter(|_| corpo.trim_start().starts_with('[')).map_or(corpo, |(_, k)| &corpo[k..]);
        let mut ctx = self.ctx.clone();
        ctx.estado.tamanho = ctx.classe.tamanho_de("footnotesize").unwrap_or(0.0);
        ctx.espaco = 1.0;
        for mut c in Analisador::novo(corpo, ctx).executar() {
            if let Conteudo::Paragrafo { texto } = c.conteudo {
                c.conteudo = Conteudo::Citacao { texto };
                c.latex = format!("{}", 4.0 * 72.0 / 2.54);
            }
            self.saida.push(c);
        }
    }

    /// `\begin{otherlanguage}{english}`: o texto de dentro fica marcado no idioma (a ortografia usa o dele).
    #[inline(never)]
    fn outro_idioma(&mut self, corpo: &str) {
        let (idioma, corpo) = grupo(corpo).map_or(("", corpo), |(g, k)| (g, &corpo[k..]));
        let mut ctx = self.ctx.clone();
        if let Some(tag) = idioma_do_babel(idioma) {
            ctx.estado.idioma = featherdocs_core::modelo::Familia::de(tag);
        }
        let filhos = Analisador::novo(corpo, ctx).executar();
        self.saida.extend(filhos);
    }

    #[inline(never)]
    fn ambiente_simples(&mut self, corpo: &str) {
        let filhos = Analisador::novo(corpo, self.ctx.clone()).executar();
        self.saida.extend(filhos);
    }

    /// `minipage`: a caixa sozinha fica na largura dela; colada na de antes, as duas vão lado a lado.
    // Fora do `match` dos ambientes: cada nível de aninhamento passa por ele, e a pilha conta (ver `executar`).
    #[inline(never)]
    fn minipage(&mut self, largura: &str, corpo: &str) {
        let mut ctx_mini = self.ctx.clone();
        // A caixa mais estreita que a linha fica onde o ambiente de fora a põe (o `flushright`
        // a encosta à direita); dentro dela o texto volta a ser justificado.
        let sobra = comprimento(largura, &self.ctx).map_or(0.0, |w| (self.ctx.largura_util - w).max(0.0));
        let (esq, dir) = match self.ctx.alinhamento {
            Alinhamento::Direita => (sobra, 0.0),
            Alinhamento::Centro => (sobra / 2.0, sobra / 2.0),
            _ => (0.0, sobra),
        };
        ctx_mini.largura_util -= sobra;
        let largura = ctx_mini.largura_util;
        if corpo.contains("\\centering") {
            ctx_mini.alinhamento = Alinhamento::Centro;
        } else if sobra > 0.0 {
            ctx_mini.alinhamento = Alinhamento::Justificado;
        }
        let filhos = Analisador::novo(corpo, ctx_mini).executar();
        // Colada na de antes (nada entre elas além de `\hfill`, espaço ou `%`): mesma linha.
        // shortcut: com legenda as caixas ficam uma embaixo da outra (o número da legenda só sai fora de
        // tabela: dentro da célula ela perderia o "Figura N –" e a lista de figuras); lado a lado pede o
        // motor numerar legendas dentro de células.
        let legenda = |c: &[Bloco]| c.iter().any(|b| b.atrib.legenda != 0);
        if let Some(mut m) = self.minipages.take().filter(|m| !self.vertical && m.fim == self.saida.len() && !legenda(&filhos) && !m.caixas.iter().any(|c| legenda(c))) {
            self.saida.truncate(m.inicio);
            m.larguras.push(largura);
            m.caixas.push(filhos);
            self.lado_a_lado(&m);
            m.fim = self.saida.len();
            self.minipages = Some(m);
            return;
        }
        let inicio = self.saida.len();
        for mut b in filhos.iter().cloned() {
            b.atrib.recuo_esq += esq;
            b.atrib.recuo_dir += dir;
            self.saida.push(b);
        }
        self.minipages = Some(Minipages { inicio, fim: self.saida.len(), larguras: vec![largura], caixas: vec![filhos] });
    }

    /// `\begin{multicols}{n}`: as colunas do documento só valem quando o ambiente é o corpo todo
    /// (as colunas do FeatherDocs são do documento inteiro); no meio do texto, empilha e avisa.
    #[inline(never)]
    fn multicols(&mut self, corpo: &str) {
        let (n, resto) = grupo(corpo).map_or((None, corpo), |(g, k)| (g.trim().parse::<usize>().ok(), &corpo[k..]));
        if self.ctx.multicols_no_corpo {
            let filhos = Analisador::novo(resto, self.ctx.clone()).executar();
            self.saida.extend(filhos);
            return;
        }
        // `\begin{multicols}{2}[\section{…}]`: o texto entre colchetes vai antes, na largura toda.
        let resto = match opcional(resto) {
            Some((cabeca, k)) => {
                let filhos = Analisador::novo(cabeca, self.ctx.clone()).executar();
                self.saida.extend(filhos);
                &resto[k..]
            }
            None => resto,
        };
        let n = n.unwrap_or(2).clamp(1, 4);
        // O `\columnsep` padrão do LaTeX: 10 pt entre as colunas.
        let largura = (self.ctx.largura_util - 10.0 * (n - 1) as f32) / n as f32;
        let mut ctx = self.ctx.clone();
        ctx.largura_util = largura;
        // `\columnbreak` diz onde cada coluna acaba; sem ele, as colunas se equilibram.
        let caixas = if resto.contains("\\columnbreak") {
            Some(resto.split("\\columnbreak").take(n).map(|parte| Analisador::novo(parte, ctx.clone()).executar()).collect())
        } else {
            None
        };
        let filhos = Analisador::novo(resto, ctx).executar();
        match caixas.or_else(|| colunas_equilibradas(&filhos, n, largura)) {
            Some(mut caixas) => {
                // Pouco texto para todas as colunas: as que sobram ficam vazias, na largura delas.
                caixas.resize(n, Vec::new());
                self.lado_a_lado(&Minipages { inicio: 0, fim: 0, larguras: vec![largura; n], caixas });
            }
            // Mais de uma página: a tabela não se parte entre páginas, então o texto fica empilhado.
            None => {
                self.ctx.avisos.anotar(TipoDeAviso::SemEfeito, "multicols");
                self.saida.extend(filhos);
            }
        }
    }

    /// A tabela sem fios das `minipage` lado a lado: uma linha, uma célula com os blocos de cada caixa.
    fn lado_a_lado(&mut self, m: &Minipages) {
        use featherdocs_core::modelo::{BordasDeTabela, FioDeBorda};
        let celulas: Vec<Celula> = m.caixas.iter().map(|b| featherdocs_core::modelo::texto_dos_blocos(b)).collect();
        self.push_bloco(Conteudo::Tabela { cabecalho: false, linhas: vec![celulas] });
        let Some(b) = self.saida.last_mut() else { return };
        let nada = || Some(FioDeBorda { estilo: "nil".into(), espessura: 0, cor: 0 });
        b.tabela.bordas = BordasDeTabela { cima: nada(), esquerda: nada(), baixo: nada(), direita: nada(), dentro_h: nada(), dentro_v: nada() };
        // O que sobra da linha fica entre as caixas (o `\hfill` do meio).
        let soma: f32 = m.larguras.iter().sum();
        let vao = if m.larguras.len() > 1 { ((self.ctx.largura_util - soma) / (m.larguras.len() - 1) as f32).max(0.0) } else { 0.0 };
        b.tabela.colunas = m.larguras.iter().enumerate().map(|(k, w)| w + if k + 1 < m.larguras.len() { vao } else { 0.0 }).collect();
        b.tabela.fixa = true;
        for (k, caixa) in m.caixas.iter().enumerate() {
            let c = b.tabela.celula_mut(0, k);
            // O `\centering` da caixa: a célula centraliza o que tem (imagem e legenda).
            if !caixa.is_empty() && caixa.iter().all(|x| x.atrib.alinhamento == Alinhamento::Centro) {
                c.alinhamento = Alinhamento::Centro;
            }
            c.blocos = caixa.clone();
            c.margens = Some([0.0, 0.0, 0.0, if k + 1 < m.larguras.len() { vao } else { 0.0 }]);
        }
    }

    fn citacao(&mut self, corpo: &str) {
        for mut c in Analisador::novo(corpo, self.ctx.clone()).executar() {
            if let Conteudo::Paragrafo { texto } = c.conteudo {
                c.conteudo = Conteudo::Citacao { texto };
                // A largura do recuo (2,5 em): a citação do LaTeX não tem itálico nem barra.
                c.latex = format!("{}", 2.5 * self.ctx.classe.tamanhos[4]);
            }
            self.saida.push(c);
        }
    }

    fn codigo(&mut self, corpo: &str, base: &str) {
        let mut corpo = corpo;
        let mut linguagem = String::new();
        let mut estilo = String::new();
        if base == "minted" {
            if let Some((l, k)) = grupo(corpo) {
                linguagem = l.to_string();
                corpo = &corpo[k..];
            }
        } else if base == "lstlisting" {
            let (locais, k) = opcional(corpo).unwrap_or(("", 0));
            corpo = &corpo[k..];
            let opcoes = opcoes_lst(&self.ctx.estilos_lst, locais);
            let valor = |chave: &str| opcoes.iter().rev().find(|(k, _)| k == chave).map(|(_, v)| v.strip_prefix('{').and_then(|v| v.strip_suffix('}')).unwrap_or(v).trim().to_string());
            linguagem = valor("language").unwrap_or_default();
            if !opcoes.is_empty() {
                estilo = self.estilo_da_listagem(&valor);
            }
            // A legenda da listagem vai em cima do código: "Listagem 1: …" (o separador das legendas).
            if let Some(legenda) = valor("caption") {
                let n = self.ctx.listagens.get() + 1;
                self.ctx.listagens.set(n);
                let separador = if self.ctx.separador_legenda.is_empty() { " –" } else { self.ctx.separador_legenda };
                let mut texto = vec![Trecho { texto: format!("{} {n}{separador} ", palavra(lingua(&self.ctx, self.ctx.estado.idioma), "Listagem")), estilo: self.ctx.classe.familia | if self.ctx.legenda_negrito { NEGRITO } else { 0 }, ..Trecho::default() }];
                texto.extend(self.inline_aqui(&legenda));
                self.push_bloco(Conteudo::Paragrafo { texto });
                if let Some(b) = self.saida.last_mut() {
                    b.atrib.alinhamento = Alinhamento::Centro;
                }
            }
            if let Some(r) = valor("label") {
                self.rotular(r);
            }
        }
        if base == "lstlisting" && !self.ctx.listings_utf8 {
            if let Some(l) = corpo.lines().find(|l| !l.is_ascii()) {
                self.ctx.avisos.anotar(TipoDeAviso::Erro, &format!("Invalid UTF-8 byte sequence (listings sem literate): {}", l.trim()));
            }
        }
        let codigo = sem_tabulacao(corpo.trim_matches('\n').trim_end(), self.ctx.tabulacao);
        self.push_bloco(Conteudo::Codigo { linguagem, codigo });
        if let Some(b) = self.saida.last_mut() {
            b.latex = estilo;
        }
    }

    /// O `Bloco.latex` da listagem (formato de `layout::codigo_latex`) a partir das opções do `listings`.
    fn estilo_da_listagem(&self, valor: &dyn Fn(&str) -> Option<String>) -> String {
        let (classe, cores) = (self.ctx.classe, &self.ctx.cores);
        let cor = |chave: &str| valor(chave).and_then(|v| letra(&v, classe, cores).3);
        let basico = letra(&valor("basicstyle").unwrap_or_default(), classe, cores);
        let mut saida = format!("tam={}", basico.0.unwrap_or(classe.tamanhos[4]));
        for (nome, c) in [("texto", basico.3), ("chave", cor("keywordstyle")), ("comentario", cor("commentstyle")), ("aspas", cor("stringstyle")), ("fundo", cor("backgroundcolor"))] {
            if let Some(c) = c {
                saida.push_str(&format!(" {nome}={c:08x}"));
            }
        }
        // Os padrões do `listings`: palavra-chave em negrito e comentário em itálico.
        if valor("keywordstyle").is_some_and(|v| !v.contains("\\bfseries")) {
            saida.push_str(" sem_negrito");
        }
        if valor("commentstyle").map_or(true, |v| v.contains("\\itshape")) {
            saida.push_str(" italico");
        }
        if valor("frame").is_some_and(|f| !matches!(f.as_str(), "none" | "")) {
            saida.push_str(&format!(" moldura={:08x}", cor("rulecolor").unwrap_or(0x000000FF)));
        }
        saida
    }

    fn figura(&mut self, corpo: &str) {
        // Mais de uma imagem, subfiguras ou um desenho: os blocos de dentro, com o `\caption` de figura.
        // O `\caption*` (sem número) também: a legenda dele é o `legenda_solta`.
        if corpo.matches("\\includegraphics").count() != 1 || corpo.contains("\\begin{subfigure}") || corpo.contains("\\caption*") {
            let mut ctx = self.ctx.clone();
            ctx.em_figura = true;
            ctx.proxima_subfigura = std::rc::Rc::default();
            if corpo.contains("\\centering") {
                ctx.alinhamento = Alinhamento::Centro;
            }
            self.saida.extend(Analisador::novo(corpo, ctx).executar());
            return;
        }
        let (mut largura, mut altura) = (0.0, 0.0);
        let origem = corpo.find("\\includegraphics").and_then(|p| {
            let r = &corpo[p + "\\includegraphics".len()..];
            let r = match opcional(r) {
                Some((o, k)) => {
                    (largura, altura) = tamanho_da_imagem(o, &self.ctx);
                    &r[k..]
                }
                None => r,
            };
            grupo(r).map(|(g, _)| g.trim().to_string())
        });
        // `\caption[curta]{longa}`: a curta vai para a lista de figuras; aqui vale a longa.
        let depois_do_caption = corpo.find("\\caption").map(|p| &corpo[p + "\\caption".len()..]);
        let curta = depois_do_caption.and_then(opcional).map_or(String::new(), |(o, _)| self.texto_curto(o));
        let mut legenda = depois_do_caption.and_then(|r| grupo(opcional(r).map_or(r, |(_, k)| &r[k..]))).map(|(g, _)| inline_em(g, &self.ctx, &mut self.ctx.estado.clone())).unwrap_or_default();
        let Some(origem) = origem else { return };
        if self.ctx.legenda_negrito {
            legenda.iter_mut().for_each(|t| t.estilo |= NEGRITO);
        }
        // `\caption` antes da imagem (o jeito da ABNT): a legenda numerada ("Figura 1 – …") em cima.
        let em_cima = matches!((corpo.find("\\caption"), corpo.find("\\includegraphics")), (Some(c), Some(i)) if c < i);
        if em_cima && !legenda.is_empty() {
            self.push_legenda(std::mem::take(&mut legenda), 1);
            if let Some(b) = self.saida.last_mut() {
                b.curto.clone_from(&curta);
            }
        }
        let numerada = !legenda.is_empty();
        self.push_bloco(Conteudo::Imagem { origem, legenda, largura, altura });
        // A legenda embaixo (o padrão do LaTeX) também é numerada: "Figura 1: …", com o separador da classe.
        if let Some(b) = self.saida.last_mut().filter(|_| numerada) {
            b.latex = self.ctx.separador_legenda.to_string();
            b.curto = curta;
        }
        let mut r = corpo;
        while let Some(p) = r.find("\\label") {
            r = &r[p + "\\label".len()..];
            if let Some((g, _)) = grupo(r) {
                self.rotular(g.trim().to_string());
            }
        }
        // O resto da figura (a linha "Fonte: …" embaixo da imagem) continua como texto, centrado como ela.
        let mut resto = corpo.to_string();
        for cmd in ["\\includegraphics", "\\caption", "\\label"] {
            while let Some(i) = resto.find(cmd) {
                let mut j = i + cmd.len();
                while let Some((_, k)) = opcional(&resto[j..]) {
                    j += k;
                }
                j += grupo(&resto[j..]).map_or(0, |(_, k)| k);
                resto.replace_range(i..j, "");
            }
        }
        let resto = resto.replace("\\newline", "");
        let mut ctx = self.ctx.clone();
        if resto.contains("\\centering") {
            ctx.alinhamento = Alinhamento::Centro;
        }
        self.saida.extend(Analisador::novo(&resto, ctx).executar());
    }

    /// O slide do `beamer` (`\begin{frame}<1->[t]{Título}{Subtítulo}`): uma página, com o título
    /// sem número em cima. shortcut: as sobreposições (`\pause`, `<2->`) saem todas de uma vez.
    fn quadro_do_beamer(&mut self, corpo: &str) {
        let mut c = corpo;
        if c.trim_start().starts_with('<') {
            c = c.find('>').map_or(c, |f| &c[f + 1..]);
        }
        if let Some((_, k)) = opcional(c).filter(|_| c.trim_start().starts_with('[')) {
            c = &c[k..];
        }
        // O `{título}` só conta na mesma linha do `\begin{frame}` (na seguinte já é o conteúdo).
        let mut cabeca = String::new();
        for formato in ["\\subsection*{@}", "\\textit{@}\\par "] {
            let na_linha = c.trim_start_matches([' ', '\t']).starts_with('{');
            let Some((t, k)) = grupo(c).filter(|_| na_linha) else { break };
            cabeca.push_str(&formato.replace('@', t));
            c = &c[k..];
        }
        if !self.saida.is_empty() {
            self.push_bloco(Conteudo::QuebraDePagina);
        }
        self.saida.extend(Analisador::novo(&format!("{cabeca}{c}"), self.ctx.clone()).executar());
    }

    fn tabular(&mut self, corpo: &str) {
        // `\tabularnewline` é o `\\` da tabela (o que fica certo dentro de `p{…}` com `\raggedright`).
        let corpo = &expandir_tipos_de_coluna(&corpo.replace("\\tabularnewline", "\\\\"), &self.ctx.tipos_de_coluna);
        let sem_repetir = tabelas::sem_cabecalho_repetido(corpo);
        let mut corpo: &str = &sem_repetir;
        while let Some((_, k)) = opcional(corpo) {
            corpo = &corpo[k..];
        }
        // `{largura}{colunas}` (tabular*, tabularx) ou só `{colunas}`: um `{` depois das colunas já é a
        // primeira célula (`{\Huge 4} & …`), não outro argumento.
        let mut colunas = "";
        if let Some((g, k)) = grupo(corpo) {
            colunas = g;
            corpo = &corpo[k..];
            let largura = g.trim_start().starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '\\');
            if let Some((c, k)) = grupo(corpo).filter(|_| largura) {
                colunas = c;
                corpo = &corpo[k..];
            }
        }
        // A legenda da `longtable` é a primeira "linha": `\caption{…}\label{…}\\`.
        let mut sem_legenda = String::new();
        if let Some(c) = corpo.find("\\caption").filter(|c| corpo[..*c].trim().is_empty()) {
            let fim = corpo[c..].find("\\\\").map_or(corpo.len(), |f| c + f + 2);
            let linha = corpo[c..fim].trim_end_matches("\\\\");
            self.saida.extend(Analisador::novo(linha, self.ctx.clone()).executar());
            sem_legenda = corpo[fim..].to_string();
        }
        if !sem_legenda.is_empty() {
            corpo = &sem_legenda;
        }
        let tem_regua = ["\\hline", "\\toprule", "\\midrule", "\\bottomrule", "\\cline"].iter().any(|r| corpo.contains(r)) || colunas.contains('|');
        let cabecalho = corpo.contains("\\midrule") || corpo.matches("\\hline").count() >= 2 && corpo.find("\\hline").is_some_and(|p| p < 3);
        let (linhas, mesclagens, fios, verticais) = tabelas::linhas_de_tabela(corpo, colunas, &self.ctx);
        if linhas.len() == 1 && !tem_regua && linhas[0].len() > 1 && mesclagens.is_empty() {
            // Uma linha só, sem réguas: é arrumação de texto (nome à esquerda, data à direita), não tabela.
            let texto = linha_como_texto(&linhas[0], colunas.trim_end_matches(['@', '{', '}']).ends_with('r'));
            self.push_bloco(Conteudo::Paragrafo { texto });
        } else if !linhas.is_empty() {
            self.push_bloco(Conteudo::Tabela { cabecalho, linhas });
            if let Some(b) = self.saida.last_mut() {
                b.mesclagens = mesclagens;
                for (l, c, n) in verticais {
                    b.tabela.celula_mut(l, c).linhas = n;
                }
                b.latex = format!("{}\n{}", tabelas::regua_sem_em_volta(colunas.trim()), fios.join(";"));
            }
        }
    }

    fn lista(&mut self, corpo: &str, ordenado: bool) {
        let nivel = self.ctx.nivel_lista;
        // `enumitem`: `[label=\alph*)]` dá a), b), c); `\roman*`, i., ii.; `\arabic*`, 1., 2.
        let mut marcador = featherdocs_core::modelo::Lista::Padrao;
        let mut modelo = None;
        let mut corpo = corpo;
        let mut inicio = None;
        if let Some((o, k)) = opcional(corpo) {
            let opcoes = opcoes_chave_valor(o);
            inicio = opcoes.iter().find(|(k, _)| k == "start").and_then(|(_, v)| v.trim().parse::<u32>().ok());
            let rotulo = opcoes.iter().find(|(k, _)| k == "label").map_or_else(|| rotulo_do_pacote_enumerate(o, ordenado), |(_, v)| v.clone());
            let alinhado = opcoes.iter().any(|(k, v)| k == "align" && v.trim() == "left");
            (marcador, modelo) = modelo_de_rotulo(&rotulo, opcoes.iter().any(|(k, _)| k == "resume"), alinhado);
            // `label={}`: o item sem marcador (o pseudocódigo).
            if opcoes.iter().any(|(k, v)| k == "label" && v.trim_matches(['{', '}', ' ']).is_empty()) {
                modelo = Some("d|".into());
            }
            corpo = &corpo[k..];
        }
        // Sem rótulo dado, o do LaTeX pela profundidade do `itemize`/`enumerate` (•, –, ∗, ·; 1., (a), i., A.)
        // quando difere do que o FeatherDocs põe pelo nível da lista.
        let tipo = usize::from(ordenado);
        let prof = usize::from(self.ctx.profundidade[tipo].min(3));
        if modelo.is_none() && marcador == featherdocs_core::modelo::Lista::Padrao && !self.ctx.rotulos_do_preambulo {
            if ordenado && prof > 0 {
                (marcador, modelo) = modelo_de_rotulo(["", "(\\alph*)", "\\roman*.", "\\Alph*."][prof], false, false);
            } else if !ordenado && ["•", "–", "∗", "·"][prof] != ["•", "◦", "▪"][usize::from(nivel % 3)] {
                modelo = Some(format!("{}d|{}", if prof == 1 { "b" } else { "" }, ["•", "–", "∗", "·"][prof]));
            }
        }
        let (antes, itens) = itens_de(corpo);
        // `\begin{itemize}\small`: o que vem antes do primeiro `\item` vale para a lista toda.
        let mut e = self.ctx.estado;
        inline_em(antes, &self.ctx, &mut e);
        let mut ctx = Ctx { nivel_lista: nivel + 1, estado: e, vspace: 0.0, ..self.ctx.clone() };
        ctx.profundidade[tipo] += 1;
        // Uma lista antes do primeiro `\item` (o LaTeX reclama, mas o texto não pode sumir): entra como está.
        if antes.contains("\\begin{") {
            self.saida.extend(Analisador::novo(antes, ctx.clone()).executar());
        }
        // O texto do item fica onde o LaTeX o põe (`\leftmargin`); o FeatherDocs recua 18 pt por nível
        // e o resto vai no recuo do bloco. O que continua um item (o parágrafo depois de uma sublista)
        // fica alinhado ao texto dele.
        let recuo_do_texto = self.ctx.classe.recuo_da_lista(nivel);
        let a_mais = recuo_do_texto - 18.0 * f32::from(nivel.min(5) + 1);
        let recuo_de_fora = if nivel == 0 { 0.0 } else { self.ctx.classe.recuo_da_lista(nivel - 1) };
        for (k, item) in itens.into_iter().enumerate() {
            // `\item[Nota:]`: o rótulo dado vai no lugar do marcador (como o rótulo de texto do `enumitem`).
            let rotulo = rotulo_do_item(corpo, item).map(|r| (r.contains("\\textbf") || r.contains("\\bfseries"), featherdocs_core::texto::plano(&self.inline_aqui(r))));
            let rotulo = rotulo.filter(|(_, t)| !t.trim().is_empty() && !t.contains(['#', '|']));
            let mut filhos = Analisador::novo(item, ctx.clone()).executar().into_iter();
            let (texto, outro) = match filhos.next() {
                Some(Bloco { conteudo: Conteudo::Paragrafo { texto }, .. }) => (texto, None),
                Some(outro) => (Vec::new(), Some(outro)),
                None => (Vec::new(), None),
            };
            self.push_bloco(Conteudo::Item { ordenado, nivel: nivel.min(5), texto });
            if let Some(b) = self.saida.last_mut() {
                b.atrib.lista = marcador;
                b.latex = modelo.clone().unwrap_or_default();
                // Cada `enumerate` conta do 1 (o `resume` segue pelo modelo do rótulo).
                b.atrib.reiniciar = k == 0;
                if k == 0 && ordenado {
                    b.atrib.mais.inicio = inicio;
                }
                b.atrib.recuo_esq += a_mais;
                // O rótulo de texto (`item_com_rotulo`) fica onde começa o texto de fora e empurra só a
                // primeira linha.
                if let Some((negrito, t)) = &rotulo {
                    b.latex = format!("{}d|{}", if *negrito { "b" } else { "" }, t.trim());
                }
                if modelo.is_some() || rotulo.is_some() {
                    b.atrib.primeira = -(recuo_do_texto - recuo_de_fora);
                }
                // O vão vem antes também: depois do parágrafo que continua o item anterior ele não some.
                if k > 0 && b.atrib.antes.is_none() {
                    b.atrib.antes = b.atrib.depois;
                }
            }
            let item = self.saida.len() - 1;
            for (j, mut b) in outro.into_iter().chain(filhos).enumerate() {
                if !matches!(b.conteudo, Conteudo::Item { .. }) {
                    b.atrib.recuo_esq = b.atrib.recuo_esq.max(recuo_do_texto);
                } else if j == 0 {
                    // A sublista logo depois do texto do item: o vão é o dela, não o entre itens.
                    self.saida[item].atrib.depois = Some(0.0);
                }
                self.saida.push(b);
            }
        }
    }
}

/// O `[rótulo]` de `\item[rótulo]` que abre `item` (um pedaço de `corpo` vindo de [`itens_de`]).
fn rotulo_do_item<'a>(corpo: &'a str, item: &str) -> Option<&'a str> {
    let ini = item.as_ptr() as usize - corpo.as_ptr() as usize;
    corpo[..ini].rfind("\\item").and_then(|p| opcional(&corpo[p + 5..ini])).map(|(t, _)| t)
}

/// Separa o corpo de uma lista nos `\item` do nível dele (ignora os de listas aninhadas); devolve
/// também o que vem antes do primeiro item.
fn itens_de(corpo: &str) -> (&str, Vec<&str>) {
    let mut itens = Vec::new();
    // Onde está o primeiro `\item` desta lista (não o de uma lista de dentro).
    let mut primeiro = corpo.len();
    let mut prof = 0;
    let mut inicio: Option<usize> = None;
    let mut j = 0;
    while j < corpo.len() {
        let r = &corpo[j..];
        if r.starts_with("\\begin{") {
            prof += 1;
        } else if r.starts_with("\\end{") {
            prof -= 1;
        } else if prof == 0 && r.starts_with("\\item") && !r[5..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            match inicio {
                Some(a) => itens.push(&corpo[a..j]),
                None => primeiro = j,
            }
            let mut ini = j + 5;
            // `\item<3->` (`beamer`): a sobreposição não é texto.
            if corpo[ini..].starts_with('<') {
                ini += corpo[ini..].find('>').map_or(0, |f| f + 1);
            }
            if let Some((_, k)) = opcional(&corpo[ini..]) {
                ini += k;
            }
            inicio = Some(ini);
            j = ini;
            continue;
        }
        j += r.chars().next().map_or(1, char::len_utf8);
    }
    if let Some(a) = inicio {
        itens.push(&corpo[a..]);
    }
    (&corpo[..primeiro], itens)
}

/// As células de uma linha como texto corrido: a última vai para a direita (`\t`) se a coluna é `r`.
fn linha_como_texto(celulas: &[Celula], ultima_a_direita: bool) -> Vec<Trecho> {
    let mut saida: Vec<Trecho> = Vec::new();
    for (k, c) in celulas.iter().enumerate() {
        if k > 0 {
            let sep = if ultima_a_direita && k + 1 == celulas.len() { "\t" } else { " " };
            saida.push(Trecho { texto: sep.into(), ..c.first().cloned().unwrap_or_default() });
            if let Some(t) = saida.last_mut() {
                t.link = None;
            }
        }
        saida.extend(c.iter().cloned());
    }
    saida
}

fn dividir_celulas(linha: &str) -> Vec<String> {
    let mut celulas = vec![String::new()];
    let mut anterior = ' ';
    for c in linha.chars() {
        if c == '&' && anterior != '\\' {
            celulas.push(String::new());
        } else if let Some(u) = celulas.last_mut() {
            u.push(c);
        }
        anterior = c;
    }
    celulas
}

#[cfg(test)]
mod testes {
    use super::*;
    use featherdocs_core::edicao::nome_do_tipo;

    fn tipos(d: &Documento) -> Vec<String> {
        d.blocos.iter().map(|b| nome_do_tipo(&b.conteudo)).collect()
    }

    #[test]
    fn idiomas_fontfamily_e_referencia_de_pagina() {
        let idioma = |t: &Trecho| t.fmt.mais.idioma.nome().to_string();
        let d = ler("\\documentclass{article}\\usepackage[english,brazil]{babel}\\begin{document}\\selectlanguage{english}\nHello.\n\n\\selectlanguage{brazil}\nOlá \\foreignlanguage{spanish}{hola}.\\end{document}");
        assert_eq!(d.extras.documento.idioma, "", "o principal do babel é o português");
        let (a, b) = (d.blocos[0].conteudo.textos()[0], d.blocos[1].conteudo.textos()[0]);
        assert_eq!((texto_puro(a), idioma(&a[0])), ("Hello.".to_string(), "en-US".to_string()), "o nome do idioma não vira texto");
        assert_eq!(texto_puro(b), "Olá hola.");
        assert_eq!(b.iter().map(idioma).collect::<Vec<_>>(), ["", "es-ES", ""]);
        // O texto todo num idioma só: ele é o do documento, e os trechos não repetem a marca.
        let d = ler("\\documentclass{article}\\begin{document}\\selectlanguage{english}\nHello.\\end{document}");
        assert_eq!(d.extras.documento.idioma, "en-US");
        assert_eq!(idioma(&d.blocos[0].conteudo.textos()[0][0]), "");
        assert_eq!(tipos(&ler("\\begin{table}\\fontfamily{ppl}\\selectfont\\begin{tabular}{l}a\\\\\\end{tabular}\\end{table}")), ["tabela"], "o ppl não vira parágrafo");
        let d = ler("\\documentclass{article}\\begin{document}\\section{Cap}\\label{c}\nVer \\autopageref{c} e \\pageref{c}.\\end{document}");
        let t = d.blocos[1].conteudo.textos()[0];
        assert_eq!(texto_puro(t), "Ver página ? e ?.", "a sessão escreve o número ao abrir");
        let id = d.blocos[0].id;
        assert!(t.iter().filter_map(|x| x.link.as_deref()).all(|l| l == format!("#ref:{id}:pagina")));
        let s = featherdocs_core::sessao::Sessao::com_documento(d);
        assert_eq!(texto_puro(s.documento().blocos[1].conteudo.textos()[0]), "Ver página 1 e 1.");
        // Dentro da nota de rodapé também.
        let d = ler("\\documentclass{article}\\begin{document}\\section{Cap}\\label{c}\nTexto\\footnote{Ver \\pageref{c}.}\\end{document}");
        let s = featherdocs_core::sessao::Sessao::com_documento(d);
        let nota = s.documento().blocos[1].conteudo.textos()[0].iter().find_map(|t| match t.marca.as_deref() {
            Some(featherdocs_core::modelo::Marca::Nota { texto, .. }) => Some(texto_puro(texto)),
            _ => None,
        });
        assert_eq!(nota.as_deref(), Some("Ver 1."));
    }

    #[test]
    fn chave_que_nunca_fecha_nao_engole_o_documento() {
        let d = ler("\\documentclass{article}\\begin{document}\n\\par{\\centering{\\Huge Nome}\\\\\n{\\Huge CV\\par}\n\n\\section{Trabalho}\nUm texto.\n\nOutro.\n\\end{document}");
        assert_eq!(tipos(&d), ["paragrafo", "titulo1", "paragrafo", "paragrafo"]);
    }

    #[test]
    fn notas_de_margem_do_tufte_e_verb_do_fancyvrb() {
        let l = ler_na_pasta("\\documentclass{article}\\begin{document}\nUm\\sidenote{lado} dois\\marginnote[-1cm]{margem} \\newthought{Assim} \\Verb|\\x%y| fim.\n\n{\\ABNTEXchapterfont\\large Autor}\n\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let t = l.documento.blocos[0].conteudo.textos()[0];
        // O `\newthought` é versalete: as minúsculas saem em maiúsculas menores.
        assert_eq!(texto_puro(t), "Um dois ASSIM \\x%y fim.");
        assert_eq!(t.iter().filter(|x| matches!(x.marca.as_deref(), Some(Marca::Nota { .. }))).count(), 2, "as duas notas de margem");
    }

    #[test]
    fn curriculo_e_carta_do_moderncv() {
        let l = ler_na_pasta("\\documentclass{moderncv}\\name{Ana}{Lima}\\title{Currículo}\\email{a@b.c}\\begin{document}\\makecvtitle\n\\section{Formação}\n\\cventry{2020}{Curso}{Escola}{Cidade}{}{Texto}\n\\cvitem{Idioma}{Inglês}\n\\cvlistitem{Um}\n\\clearpage\\recipient{Empresa}{Rua 1}\\opening{Prezados,}\\closing{Abraço,}\\enclosure{curr\\'iculo vit\\ae{}}\\makelettertitle\nCorpo.\n\n\\makeletterclosing\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let textos: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().first().map_or(String::new(), |t| texto_puro(t)).trim().to_string()).collect();
        assert_eq!(&textos[..4], ["Ana Lima", "Currículo", "a@b.c", "Formação"]);
        assert!(textos.iter().any(|t| t == "2020 Curso Escola Cidade") && textos.iter().any(|t| t == "Idioma Inglês"), "{textos:?}");
        // A carta: o fechamento depois do corpo, não onde o \closing aparece.
        let pos = |t: &str| textos.iter().position(|x| x == t).unwrap();
        assert!(pos("Prezados,") < pos("Corpo.") && pos("Corpo.") < pos("Abraço,"));
        assert!(textos.contains(&"Enclosure: currículo vitæ".to_string()), "{textos:?}");
    }

    #[test]
    fn tabela_dentro_de_textcolor_e_raisebox() {
        let l = ler_na_pasta("\\documentclass{article}\\begin{document}\\colorbox{yellow}{\\textcolor{red}{\n\\begin{tabular}{c|l}\n\\raisebox{-4pt}{A} & Rua 1 \\\\\n\\end{tabular}}}\n\n\\fontspec{Zapfino}Fim.\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        assert_eq!(tipos(&l.documento).last().map(String::as_str), Some("paragrafo"));
        assert!(tipos(&l.documento).iter().any(|t| t == "tabela"), "{:?}", tipos(&l.documento));
        assert_eq!(texto_puro(l.documento.blocos.last().unwrap().conteudo.textos()[0]), "Fim.");
    }

    #[test]
    fn curriculo_do_altacv() {
        let l = ler_na_pasta("\\documentclass{altacv}\\name{Ana}\\tagline{Dev}\\personalinfo{\\email{a@b.c}\\NewInfoField{gitlab}{G}[https://gitlab.com/]\\gitlab{ana}}\\begin{document}\\makecvheader\n\\cvsection{Experiência}\n\\cvevent{Cargo}{Empresa}{2020}{Cidade}\n\\divider\n\\cvtag{Rust}\\cvtag{C}\n\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let textos: Vec<String> = l.documento.blocos.iter().map(|b| texto_puro(b.conteudo.textos()[0]).trim().to_string()).collect();
        assert_eq!(textos, ["Ana", "Dev", "a@b.c ana", "Experiência", "Cargo", "Empresa 2020 Cidade", "Rust C"]);
        assert_eq!(tipos(&l.documento)[3], "titulo1");
    }

    #[test]
    fn contadores_ifnum_e_titulo_com_macros() {
        let f = "\\documentclass{article}\\newcommand{\\hT}{Lista\\ \\#2}\\newcommand{\\duas}[1]{a\\\\#1}\\title{\\hT}\\newcounter{pc}\\setcounter{pc}{1}\\newenvironment{hp}[1][-1]{\\ifnum#1>0\\setcounter{pc}{#1}\\fi\\section{P \\arabic{pc}}\\setcounter{sub}{1}}{\\stepcounter{pc}}\\begin{document}\\maketitle\n\\begin{hp}x\\end{hp}\n\\begin{hp}[7]y\\end{hp}\n\\duas{b}\\end{document}";
        let l = ler_na_pasta(f, None);
        let textos: Vec<String> = l.documento.blocos.iter().map(|b| texto_puro(b.conteudo.textos()[0])).collect();
        assert_eq!(textos[0], "Lista #2", "o \\# não é argumento");
        assert!(textos.contains(&"P 1".to_string()) && textos.contains(&"P 7".to_string()), "{textos:?}");
        assert!(textos.iter().any(|t| t.ends_with("a\u{2028}b")), "o \\\\#1 continua quebra e argumento: {textos:?}");
        assert!(!textos.iter().any(|t| t.contains("pc") || t.contains("-1>0")), "{textos:?}");
    }

    #[test]
    fn pseudocodigo_do_algpseudocode() {
        let l = ler_na_pasta("\\documentclass{article}\\usepackage{algorithm,algpseudocode}\\begin{document}\\begin{algorithm}[h]\\begin{algorithmic}[1]\n\\Function{F}{x}\n\\If{$x>0$}\n\\State \\Return{} 1\n\\Else\n\\State \\Call{G}{x}\n\\EndIf\n\\EndFunction\n\\end{algorithmic}\\end{algorithm}\\end{document}", None);
        let linhas: Vec<(String, u8, &str)> = l.documento.blocos.iter().map(|b| match &b.conteudo {
            Conteudo::Item { nivel, texto, .. } => (texto_puro(texto), *nivel, b.latex.as_str()),
            _ => (String::new(), 9, ""),
        }).collect();
        let esperado = [("function F(x)", 0), ("if x>0 then", 1), ("return 1", 2), ("else", 1), ("G(x)", 2), ("end if", 1), ("end function", 0)];
        assert_eq!(linhas.iter().map(|(t, n, _)| (t.as_str(), *n)).collect::<Vec<_>>(), esperado);
        assert!(linhas.iter().all(|(_, _, m)| *m == "d|"), "sem marcador: {linhas:?}");
        assert!(!l.avisos.iter().any(|a| a.tipo != TipoDeAviso::Pacote), "{:?}", l.avisos);
    }

    #[test]
    fn macro_e_ambiente_que_chamam_a_si_mesmos_com_contador_nao_travam() {
        let _ = ler("\\newcounter{x}\\newenvironment{a}{\\stepcounter{x}\\begin{a}}{}\\begin{document}\\begin{a}oi\\end{a}\\end{document}");
        let _ = ler("\\newcounter{x}\\newcommand{\\b}{\\stepcounter{x}\\b}\\begin{document}\\b\\end{document}");
    }

    #[test]
    fn moldura_do_framed_com_titulo_e_numero() {
        let f = "\\documentclass{article}\\usepackage{framed}\\makeatletter\\newenvironment{caixa}[1]{\\def\\Frame@Lab{#1}\\MakeFramed{\\FrameRestore}}{\\endMakeFramed}\\makeatother\\newcounter{def}\\newenvironment{definicao}[1]{\\refstepcounter{def}\\begin{caixa}{Definição \\thedef: #1}}{\\end{caixa}}\\begin{document}\\begin{definicao}{A}x\\end{definicao}\\begin{definicao}{B}y\\end{definicao}\\end{document}";
        let l = ler_na_pasta(f, None);
        assert!(!l.avisos.iter().any(|a| a.tipo == TipoDeAviso::Comando), "{:?}", l.avisos);
        let textos: Vec<String> = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos().into_iter().map(|t| texto_puro(t))).collect();
        assert!(textos.contains(&"Definição 1: A".to_string()) && textos.contains(&"Definição 2: B".to_string()), "{textos:?}");
    }

    #[test]
    fn bibliografia_escrita_a_mao() {
        let l = ler_na_pasta("\\documentclass{article}\\usepackage[brazilian]{babel}\\begin{document}Ver \\cite{b,a}.\n\\begin{thebibliography}{9}\n\\bibitem{a} A. Autor, \\emph{Livro}.\n\\newblock Editora, 1999.\n\\bibitem[Kn84]{b} D. Knuth.\n\\end{thebibliography}\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let d = &l.documento;
        let textos: Vec<String> = d.blocos.iter().map(|b| texto_puro(b.conteudo.textos()[0])).collect();
        assert_eq!(textos, ["Ver [Kn84, 1].", "Referências", "A. Autor, Livro. Editora, 1999.", "D. Knuth."]);
        assert_eq!((d.blocos[2].latex.as_str(), d.blocos[3].latex.as_str()), ("d|[#1]", "d|[Kn84]"));
    }

    #[test]
    fn quadro_resumo_de_uma_coluna_e_verbatim_do_abntex2() {
        let f = "\\documentclass[article]{abntex2}\\begin{document}Ver o Quadro~\\ref{q}.\n\\begin{quadro}[htb]\n\\caption{\\label{q}Exemplo}\n\\begin{tabular}{|c|c|}\\hline a & b \\\\ \\hline\\end{tabular}\n\\end{quadro}\n\\begin{resumoumacoluna}Texto.\\end{resumoumacoluna}\n\\begin{verbatim}\n\\renewcommand{\\resumoname}{Exemplo}\n\\end{verbatim}\n\\renewcommand{\\resumoname}{Abstract}\n\\begin{resumoumacoluna}Text.\\end{resumoumacoluna}\\end{document}";
        let l = ler_na_pasta(f, None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let textos: Vec<String> = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos().into_iter().map(|t| texto_puro(t))).collect();
        let pos = |t: &str| textos.iter().position(|x| x == t).unwrap_or_else(|| panic!("{t}: {textos:?}"));
        assert_eq!(textos[0], "Ver o Quadro\u{a0}1.");
        assert!(pos("Quadro 1 – Exemplo") < pos("a"));
        // Cada resumo com o nome daquele ponto; o \renewcommand do exemplo em verbatim não vale e continua no código.
        assert!(pos("Resumo") < pos("Texto.") && pos("Abstract") < pos("Text."));
        assert!(l.documento.blocos.iter().any(|b| matches!(&b.conteudo, Conteudo::Codigo { codigo, .. } if codigo.contains("\\renewcommand{\\resumoname}{Exemplo}"))));
    }

    #[test]
    fn referencia_a_secao_leva_o_capitulo_e_a_parte_tem_pagina_propria() {
        let d = ler("\\documentclass{report}\\begin{document}\\chapter{A}\\chapter{B}\\section{S}\\label{s}\n\nVer \\ref{s}.\n\\part{P}\\chapter{C}\\end{document}");
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().first().map_or(String::new(), |t| texto_puro(t))).collect();
        assert!(textos.contains(&"Ver 2.1.".to_string()), "{textos:?}");
        let p = textos.iter().position(|t| t == "P").unwrap();
        assert!(matches!(d.blocos[p + 1].conteudo, Conteudo::QuebraDePagina), "{:?}", tipos(&d));
        // O código de exemplo não conta: o `\\section` dentro de `verbatim` não desloca a numeração.
        let d = ler("\\documentclass{article}\\begin{document}\\section{A}\n\\begin{verbatim}\n\\section{X}\n\\end{verbatim}\n\\section*{B}\\section{C}\\end{document}");
        let sem_numero: Vec<bool> = d.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::Titulo { .. })).map(|b| b.atrib.sem_numero).collect();
        assert_eq!(sem_numero, [false, true, false]);
        // O `\\chapter*` não conta; a tabela sem legenda também não (o número anda no `\\caption`).
        let d = ler("\\documentclass{report}\\begin{document}\\chapter*{Resumo}\\chapter{A}\\section{S}\\label{s}\n\\begin{table}\\begin{tabular}{l}x\\\\\\end{tabular}\\end{table}\n\\begin{table}\\caption{T}\\label{t}\\begin{tabular}{l}y\\\\\\end{tabular}\\end{table}\n\nVer \\ref{s} e \\ref{t}.\\end{document}");
        let ultimo = d.blocos.iter().rev().find_map(|b| b.conteudo.textos().first().map(|t| texto_puro(t))).unwrap();
        assert_eq!(ultimo, "Ver 1.1 e 1.");
        // Duas legendas na mesma figura (uma em cada `minipage`) são duas figuras, empilhadas com o número;
        // a figura sem legenda não conta.
        let d = ler("\\documentclass{article}\\begin{document}\\begin{figure}\\includegraphics{z.png}\\end{figure}\n\\begin{figure}\n\\begin{minipage}{0.4\\textwidth}\n\\caption{Um}\\label{a}\n\\end{minipage}\n\\hfill\n\\begin{minipage}{0.4\\textwidth}\n\\caption{Dois}\\label{b}\n\\end{minipage}\n\\end{figure}\n\nVer \\ref{a} e \\ref{b}.\\end{document}");
        assert_eq!(d.blocos.iter().filter(|b| b.atrib.legenda == 1).count(), 2, "{:?}", tipos(&d));
        let ultimo = d.blocos.iter().rev().find_map(|b| b.conteudo.textos().first().map(|t| texto_puro(t))).unwrap();
        assert_eq!(ultimo, "Ver 1 e 2.");
        // Com capítulos, as referências e a parte dentro de um ambiente abrem página; quebra repetida não faz página em branco.
        let d = ler("\\documentclass{abntex2}\\begin{document}\\chapter{A}Texto.\\clearpage\\newpage\n\\bibliography{x}\n\\begin{apendicesenv}\\partapendices\\chapter{B}Mais.\\end{apendicesenv}\\end{document}");
        let t = tipos(&d);
        let pos = |n: &str| t.iter().position(|x| x == n).unwrap();
        assert_eq!(t[pos("bibliografia") - 1], "quebra_de_pagina", "{t:?}");
        let apendices = d.blocos.iter().position(|b| b.conteudo.textos().first().is_some_and(|x| texto_puro(x) == "Apêndices")).unwrap();
        assert_eq!(t[apendices - 1], "quebra_de_pagina", "{t:?}");
        assert!(!t.windows(2).any(|w| w[0] == "quebra_de_pagina" && w[1] == "quebra_de_pagina") && t[0] != "quebra_de_pagina", "{t:?}");
        // O `\\textual` do abntex2 fecha a seção pré-textual, sem rodapé (as páginas contam, sem número).
        let d = ler("\\documentclass{abntex2}\\begin{document}\\pretextual Capa.\\cleardoublepage\\textual\\chapter{A}Texto.\\end{document}");
        let q = d.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::QuebraDeSecao { .. })).expect("quebra de seção");
        assert!(q.secao.as_ref().is_some_and(|s| s.rodape.vazia() && s.pagina == d.pagina));
        assert!(!d.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::QuebraDePagina)), "{:?}", tipos(&d));
    }

    #[test]
    fn include_de_exemplo_em_verbatim_ou_comentado_fica_como_esta() {
        let arquivos = |n: &str| (n == "cap.tex").then(|| b"\\section{Cap}".to_vec());
        let l = ler_projeto("\\documentclass{article}\\begin{document}\n% \\include{velho}\n\\begin{verbatim}\n\\include{cap}\n\\end{verbatim}\n\\include{cap}\n\\end{document}", &arquivos);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let d = &l.documento;
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Codigo { codigo, .. } if codigo.contains("\\include{cap}")), "{:?}", tipos(d));
        assert_eq!(tipos(d)[1], "titulo1");
    }

    #[test]
    fn picture_vira_desenho() {
        let l = ler_na_pasta("\\documentclass{article}\\begin{document}\\setlength{\\unitlength}{1cm}\n\\begin{picture}(4,3)\n\\put(0,0){\\line(1,1){2}}\n\\put(0,0){\\vector(0,1){3}}\n\\multiput(1,0)(1,0){3}{\\circle*{0.2}}\n\\put(2,2){Pico}\n\\end{picture}\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let Conteudo::Imagem { origem, largura, altura, .. } = &l.documento.blocos[0].conteudo else { panic!("{:?}", tipos(&l.documento)) };
        let svg = String::from_utf8(crate::base64::de_data_url(origem).unwrap().1).unwrap();
        // 1 cm de unidade: a linha (0,0)–(2,2) e o vetor de 3 de altura dão uns 3 cm de altura.
        assert!((*altura - 3.0 * 72.0 / 2.54).abs() < 12.0 && *largura > 2.0 * 72.0 / 2.54, "{largura} × {altura}");
        assert_eq!(svg.matches("<circle").count(), 3, "o multiput faz três");
        assert!(svg.contains("Pico") && svg.contains("<desc id=\"tikz\">"), "o texto e o código original");
    }

    #[test]
    fn carta_da_classe_letter() {
        let l = ler_na_pasta("\\documentclass{scrlttr2}\\usepackage{isodate}\\signature{Ana}\\begin{document}\\begin{letter}{Banco\\\\Rua 1}\\subject{Aviso}\\opening{Prezados,}\nTexto.\n\\closing{Atenciosamente,}\\end{letter}\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let d = &l.documento;
        let textos: Vec<String> = d.blocos.iter().map(|b| texto_puro(b.conteudo.textos()[0])).collect();
        assert_eq!(textos, ["Banco\u{2028}Rua 1", "Aviso", "", "Prezados,", "Texto.", "Atenciosamente,", "Ana"]);
        assert_eq!(d.blocos[2].atrib.alinhamento, Alinhamento::Direita, "a data à direita");
    }

    #[test]
    fn rotulo_curto_do_pacote_enumerate() {
        let lista = |o: &str| {
            let l = ler_na_pasta(&format!("\\documentclass{{article}}\\usepackage{{enumerate}}\\begin{{document}}\\begin{{enumerate}}{o}\n\\item x\n\\end{{enumerate}}\\end{{document}}"), None);
            assert!(l.avisos.is_empty(), "{:?}", l.avisos);
            (format!("{:?}", l.documento.blocos[0].atrib.lista), l.documento.blocos[0].latex.clone())
        };
        assert_eq!(lista("[(a)]"), ("Alfabetica".to_string(), "d|(#a)".to_string()));
        assert_eq!(lista("[i.]").0, "RomanaMinuscula");
        assert_eq!(lista("[{Passo} 1:]"), ("Numerica".to_string(), "d|Passo #1:".to_string()));
        assert_eq!(lista("[noitemsep]"), ("Padrao".to_string(), String::new()), "opção do enumitem não é rótulo");
    }

    #[test]
    fn elementos_pre_textuais_do_abntex2() {
        let l = ler_na_pasta("\\documentclass{abntex2}\\begin{document}\\begin{dedicatoria}\n\\centering\n\\textit{Para meus pais.}\n\\end{dedicatoria}\n\\begin{agradecimentos}\nObrigado.\n\\end{agradecimentos}\n\\begin{resumo}[Abstract]\nText.\n\\end{resumo}\n\\begin{folhadeaprovacao}\n\\assinatura{Prof. A}\n\\end{folhadeaprovacao}\n\\chapter{Intro}\nTexto.\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let d = &l.documento;
        let titulos: Vec<String> = d.blocos.iter().filter(|b| b.atrib.sem_numero).map(|b| texto_puro(b.conteudo.textos()[0])).collect();
        assert_eq!(titulos, ["Agradecimentos", "Abstract"], "o [Abstract] é o título, não texto");
        assert_eq!(d.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::QuebraDePagina)).count(), 4, "cada elemento na sua página");
        assert_eq!(d.blocos.last().unwrap().atrib.alinhamento, Alinhamento::Justificado, "o \\centering da dedicatória não vaza");
        assert!(d.blocos.iter().any(|b| texto_puro(b.conteudo.textos().first().map_or(&[][..], |t| t)) == "Prof. A" && b.atrib.alinhamento == Alinhamento::Centro));
    }

    #[test]
    fn capa_folha_de_rosto_e_siglas_do_abntex2() {
        let l = ler_na_pasta("\\documentclass{abntex2}\n\\titulo{Modelo de\\\\ Trabalho}\n\\autor{Ana Lima}\n\\local{Brasil}\n\\data{2024}\n\\orientador{Prof. Beto}\n\\instituicao{Univ X}\n\\preambulo{Trabalho apresentado.}\n\\begin{document}\n\\imprimircapa\n\\imprimirfolhaderosto*\n\\begin{siglas}\n\\item[ABNT] Associação Brasileira\n\\end{siglas}\n\\pdfbookmark[0]{\\contentsname}{toc}\n\\tableofcontents*\n\\chapter{Intro}\n\\chapterprecis{Sinopse.}\nTexto.\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let d = &l.documento;
        assert_eq!((d.meta.titulo.as_str(), d.meta.autor.as_str()), ("Modelo de Trabalho", "Ana Lima"));
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().first().map_or(String::new(), |t| texto_puro(t))).collect();
        // A capa: autor, título, local e data, numa página só.
        assert_eq!(&textos[..5], ["Ana Lima", "Modelo de\u{2028}Trabalho", "Brasil", "2024", ""]);
        assert!(matches!(d.blocos[4].conteudo, Conteudo::QuebraDePagina));
        assert!(textos.contains(&"Orientador: Prof. Beto".to_string()));
        let preambulo = d.blocos.iter().find(|b| b.conteudo.textos().first().is_some_and(|t| texto_puro(t) == "Trabalho apresentado.")).unwrap();
        assert!(preambulo.atrib.recuo_esq > 200.0, "o preâmbulo fica na metade da direita");
        let i = textos.iter().position(|t| t == "Lista de abreviaturas e siglas").unwrap();
        assert!(matches!(d.blocos[i].conteudo, Conteudo::Titulo { .. }) && d.blocos[i].atrib.sem_numero);
        assert_eq!(textos[i + 1], "ABNT Associação Brasileira", "a sigla não se perde");
        assert!(!textos.contains(&"toc".to_string()), "o marcador do PDF não vira texto");
        assert!(textos.contains(&"Sinopse.".to_string()));
    }

    #[test]
    fn apendices_fonte_e_parte_do_abntex2() {
        let l = ler_na_pasta("\\documentclass{abntex2}\\begin{document}\\textual\n\\chapter{Intro}\nTexto.\n\\postextual\n\\begin{apendicesenv}\n\\partapendices\n\\chapter{Questionário}\nA.\n\\chapter{Roteiro}\n\\end{apendicesenv}\n\\begin{anexosenv}\n\\partanexos\n\\chapter{Lei}\nB.\n\\end{anexosenv}\n\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let titulos: Vec<(String, bool)> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo {
            Conteudo::Titulo { texto, .. } => Some((texto_puro(texto), b.atrib.sem_numero)),
            _ => None,
        }).collect();
        let esperado = [("Intro", false), ("Apêndices", true), ("APÊNDICE A – Questionário", true), ("APÊNDICE B – Roteiro", true), ("Anexos", true), ("ANEXO A – Lei", true)];
        assert_eq!(titulos, esperado.map(|(t, s)| (t.to_string(), s)));
        let d = ler("\\begin{table}\\caption{T}\\begin{tabular}{l}a\\\\\\end{tabular}\\fonte{Autor}\\nota[Obs.]{Dados}\\end{table}");
        let textos: Vec<String> = d.blocos.iter().skip(2).map(|b| texto_puro(b.conteudo.textos()[0])).collect();
        assert_eq!(textos, ["Fonte: Autor", "Obs.: Dados"], "uma linha cada, não grudadas");
        // A tabela no padrão do IBGE: legenda, tabela e fonte, cada uma no seu bloco.
        let l = ler_na_pasta("\\documentclass{abntex2}\\begin{document}\\begin{table}\\IBGEtab{\\caption{Ex}}{\\begin{tabular}{cc}\\toprule A & B \\\\ \\midrule \\midrule 1 & 2 \\\\ \\bottomrule\\end{tabular}}{\\fonte{Autores.}}\\end{table}\\end{document}", None);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        assert_eq!(tipos(&l.documento), ["paragrafo", "tabela", "paragrafo"]);
        assert_eq!(l.documento.blocos[0].atrib.legenda, 2);
        let d = ler("\\documentclass{abntex2}\\begin{document}\\chapter{A}\\subsubsubsection{E}\nUm.\\cleardoublepage\\part{Parte}\nDois.\\end{document}");
        assert_eq!(tipos(&d), ["titulo1", "titulo5", "paragrafo", "quebra_de_pagina", "titulo1", "quebra_de_pagina", "paragrafo"]);
        assert_eq!(d.blocos[4].atrib.alinhamento, Alinhamento::Centro);
    }

    #[test]
    fn verb_abntex2_e_otherlanguage() {
        let texto = |d: &Documento, i: usize| texto_puro(d.blocos[i].conteudo.textos()[0]);
        let d = ler("Use \\verb|a{b}| e \\verb+x%y+ aqui.");
        assert_eq!(texto(&d, 0), "Use a{b} e x%y aqui.", "o % do \\verb não corta a linha");
        assert_eq!(texto(&ler("O \\abnTeX\\ é bom."), 0), "O abnTeX2 é bom.");
        let d = ler("\\begin{citacao}\nLonga.\n\\end{citacao}");
        assert!(matches!(d.blocos[0].conteudo, Conteudo::Citacao { .. }));
        assert!((d.blocos[0].latex.parse::<f32>().unwrap() - 4.0 * 72.0 / 2.54).abs() < 0.01, "4 cm da NBR 10520");
        let d = ler("\\begin{alineas}\n\\item um;\n\\item dois.\n\\end{alineas}");
        assert_eq!(tipos(&d), ["item_ordenado", "item_ordenado"]);
        let d = ler("Olá.\n\n\\begin{otherlanguage*}{english}\nHello.\n\\end{otherlanguage*}");
        assert_eq!(texto(&d, 1), "Hello.");
        assert_eq!(d.blocos[1].conteudo.textos()[0][0].fmt.mais.idioma.nome(), "en-US", "a ortografia confere em inglês");
        let d = ler("\\section{Método}\\label{s:m}\nVeja \\nameref{s:m} e \\nameref{x}.");
        assert_eq!(texto(&d, 1), "Veja Método e ??.");
    }

    #[test]
    fn rotulo_no_comeco_do_ambiente_vai_para_o_primeiro_bloco_dele() {
        // `\\label` logo depois do `\\begin` (o jeito comum no teorema e na figura) era perdido: o `\\ref` virava texto solto.
        let d = ler("\\documentclass{article}\\newtheorem{teo}{Teorema}\\begin{document}Antes.\n\n\\begin{teo}\\label{t}Todo x.\\end{teo}\n\nVer \\ref{t}.\\end{document}");
        let alvo = d.blocos.iter().find(|b| b.conteudo.textos().first().is_some_and(|t| texto_puro(t).contains("Todo x"))).expect("o teorema").id;
        let ultimo = d.blocos.last().unwrap().conteudo.textos()[0].clone();
        let link = ultimo.iter().find_map(|t| t.link.clone());
        assert_eq!(link, Some(format!("#bloco:{alvo}")), "{:?}", ultimo);
    }

    #[test]
    fn ref_de_listagem_mostra_o_numero_e_leva_a_legenda() {
        // O código do `lstlisting` saía da contagem junto com as opções: o `\ref{lst:b}` virava "??".
        let d = ler("\\documentclass{article}\\usepackage{listings}\\begin{document}\\begin{lstlisting}[caption=Um, label=lst:a]\nx = 1\n\\end{lstlisting}\n\\begin{lstlisting}[language=C, captionpos=b]\nz\n\\end{lstlisting}\n\\begin{lstlisting}[caption={Dois, com vírgula},label={lst:b}]\ny = [2]\n\\end{lstlisting}\nVer \\ref{lst:b} e \\ref{lst:a}.\\end{document}");
        let legenda = d.blocos.iter().find(|b| b.conteudo.textos().first().is_some_and(|t| texto_puro(t).contains("Dois"))).expect("a legenda").id;
        let ultimo = d.blocos.last().unwrap().conteudo.textos()[0].clone();
        assert_eq!(texto_puro(&ultimo), "Ver 2 e 1.");
        assert_eq!(ultimo.iter().find_map(|t| t.link.clone()), Some(format!("#bloco:{legenda}")));
    }

    #[test]
    fn citacoes_do_natbib_e_do_abntex2cite_nao_vazam_a_chave() {
        let bib = "\\begin{filecontents*}{x.bib}\n@article{ab, author={Oliveira, Ana and Ferreira, Bia}, title={T}, year={2022}}\n\\end{filecontents*}\n";
        let l = ler_com_avisos(&format!("\\documentclass{{abntex2}}\\usepackage[alf]{{abntex2cite}}\n{bib}\\begin{{document}}Segundo \\citeauthoronline{{ab}} (\\citeyear{{ab}}), \\citeauthor{{ab}}.\\end{{document}}"));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        assert_eq!(texto_puro(l.documento.blocos[0].conteudo.textos()[0]), "Segundo Oliveira e Ferreira (2022), OLIVEIRA; FERREIRA.");
        let l = ler_com_avisos(&format!("\\documentclass{{article}}\\usepackage{{natbib}}\n{bib}\\begin{{document}}Como em \\citealp{{ab}}, \\citealt[p.~3]{{ab}} e \\citeyearpar{{ab}}.\\end{{document}}"));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let t = l.documento.blocos[0].conteudo.textos()[0];
        let paginas: Vec<String> = t.iter().filter_map(|x| match x.marca.as_deref() {
            Some(Marca::Citacao { chaves, pagina }) if chaves == &["ab"] => Some(pagina.clone()),
            _ => None,
        }).collect();
        assert_eq!(paginas, ["", "3"], "o \\citealp e o \\citealt viram citação");
        assert!(texto_puro(t).ends_with(" e (2022)."), "{}", texto_puro(t));
    }

    #[test]
    fn tabela_com_tabularnewline_ou_arrayrulecolor_continua_tabela() {
        let d = ler("\\documentclass{article}\\usepackage{colortbl}\\begin{document}\\begin{tabular}{ll}a&b\\tabularnewline c&d\\tabularnewline\\end{tabular}\n\n\\arrayrulecolor{red}\\begin{tabular}{|l|l|}\\hline e&f\\\\ g&h\\\\\\hline\\end{tabular}\\end{document}");
        assert_eq!(tipos(&d), ["tabela", "tabela"]);
        let celulas = |i: usize| d.blocos[i].conteudo.textos().into_iter().map(|t| texto_puro(t)).collect::<Vec<_>>();
        assert_eq!(celulas(0), ["a", "b", "c", "d"]);
        assert_eq!(celulas(1), ["e", "f", "g", "h"]);
    }

    #[test]
    fn caption_com_estrela_fica_sem_numero_e_nao_conta() {
        let d = ler("\\documentclass{article}\\begin{document}\\begin{figure}\\centering\\includegraphics{a.png}\\caption*{Fonte: o autor.}\\end{figure}\n\\begin{table}\\caption*{Sem número}\\begin{tabular}{l}x\\\\y\\\\\\end{tabular}\\end{table}\n\\begin{figure}\\includegraphics{b.png}\\caption{Mapa}\\label{f}\\end{figure}\nVer \\ref{f}.\\end{document}");
        let paragrafos: Vec<(String, u8, Alinhamento)> = d.blocos.iter().filter_map(|b| match &b.conteudo {
            Conteudo::Paragrafo { texto } => Some((texto_puro(texto), b.atrib.legenda, b.atrib.alinhamento)),
            _ => None,
        }).collect();
        assert_eq!(paragrafos[0], ("Fonte: o autor.".to_string(), 0, Alinhamento::Centro), "sem o `*` e sem número");
        assert_eq!(paragrafos[1], ("Sem número".to_string(), 0, Alinhamento::Centro));
        assert_eq!(paragrafos.last().unwrap().0, "Ver 1.", "a figura do `\\caption*` não conta");
    }

    #[test]
    fn multirow_mescla_na_vertical() {
        let d = ler("\\documentclass{article}\\usepackage{multirow}\\begin{document}\\begin{tabular}{lll}\\hline\\multirow{2}{*}{A} & 1 & \\multirow{9}{*}{C}\\\\ & & \\\\ & \\multirow{-2}{*}{Z} & \\\\\\hline\\end{tabular}\\end{document}");
        let b = &d.blocos[0];
        let Conteudo::Tabela { linhas, .. } = &b.conteudo else { panic!("{:?}", tipos(&d)) };
        let altura = |l: usize, c: usize| b.tabela.celula(l, c).map_or(1, |p| p.linhas);
        assert_eq!(altura(0, 0), 2);
        // Cortado no fim da tabela.
        assert_eq!(altura(0, 2), 3);
        // `{-2}` sobe: a mescla começa na linha de cima e o texto vai para ela.
        assert_eq!(altura(1, 1), 2);
        assert_eq!(texto_puro(&linhas[1][1]), "Z");
        assert!(linhas[2][1].is_empty());
        // A célula de texto embaixo não fica encoberta: a mescla para antes dela.
        let d = ler("\\documentclass{article}\\begin{document}\\begin{tabular}{ll}\\hline\\multirow{3}{*}{A} & 1\\\\ & 2\\\\ B & 3\\\\ \\multirow{-2}{*}{C} & 4\\\\\\hline\\end{tabular}\\end{document}");
        let b = &d.blocos[0];
        let Conteudo::Tabela { linhas, .. } = &b.conteudo else { panic!() };
        assert_eq!(b.tabela.celula(0, 0).map(|p| p.linhas), Some(2));
        assert_eq!(texto_puro(&linhas[2][0]), "B");
        assert_eq!(texto_puro(&linhas[3][0]), "C", "a de cima tem texto: sem mescla, o C fica");
        assert!(!b.tabela.celula(2, 0).is_some_and(|p| p.linhas >= 2));
    }

    #[test]
    fn height_da_imagem_da_a_altura_e_a_largura_sai_da_proporcao() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(200u32.to_be_bytes());
        png.extend(100u32.to_be_bytes());
        let arquivos = |n: &str| (n == "a.png").then(|| png.clone());
        let l = ler_projeto("\\documentclass{article}\\usepackage{graphicx}\\begin{document}\\includegraphics[height=2cm]{a.png}\\end{document}", &arquivos);
        let Conteudo::Imagem { largura, altura, .. } = &l.documento.blocos[0].conteudo else { panic!() };
        assert!((altura - 56.69).abs() < 0.1 && (largura - 113.39).abs() < 0.1, "{largura} × {altura}");
        // Sem o arquivo não há proporção: tamanho natural.
        let Conteudo::Imagem { altura, .. } = &ler("\\documentclass{article}\\begin{document}\\includegraphics[height=2cm]{a.png}\\end{document}").blocos[0].conteudo else { panic!() };
        assert_eq!(*altura, 0.0);
        // `keepaspectratio`: cabe na caixa sem deformar (a imagem é 2:1).
        for (opcoes, esperado) in [("width=4cm,height=1cm,keepaspectratio", (56.69, 28.35)), ("width=2cm, height=5cm, keepaspectratio", (56.69, 28.35)), ("width=2cm,height=5cm", (56.69, 141.73))] {
            let l = ler_projeto(&format!("\\documentclass{{article}}\\begin{{document}}\\includegraphics[{opcoes}]{{a.png}}\\end{{document}}"), &arquivos);
            let Conteudo::Imagem { largura, altura, .. } = &l.documento.blocos[0].conteudo else { panic!() };
            assert!((largura - esperado.0).abs() < 0.1 && (altura - esperado.1).abs() < 0.1, "{opcoes}: {largura} × {altura}");
        }
        // Sem o arquivo, a caixa fica só com a largura (a altura sai da proporção ao abrir).
        let Conteudo::Imagem { largura, altura, .. } = &ler("\\documentclass{article}\\begin{document}\\includegraphics[width=4cm,height=1cm,keepaspectratio]{a.png}\\end{document}").blocos[0].conteudo else { panic!() };
        assert!((largura - 113.39).abs() < 0.1 && *altura == 0.0, "{largura} × {altura}");
    }

    #[test]
    fn array_fora_de_formula_vira_tabela() {
        let l = ler_com_avisos("\\documentclass{article}\\begin{document}\\begin{array}{ll}a&b\\\\c&d\\\\\\end{array}\n\n$\\begin{array}{cc}1&2\\end{array}$\\end{document}");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        assert_eq!(tipos(&l.documento), ["tabela", "paragrafo"]);
        assert_eq!(l.documento.blocos[0].conteudo.textos().into_iter().map(|t| texto_puro(t)).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
        // Dentro da fórmula continua da fórmula.
        assert!(l.documento.blocos[1].conteudo.textos()[0].iter().all(|t| t.estilo & MATEMATICA != 0));
    }

    #[test]
    fn titleformat_alinha_o_titulo() {
        let d = ler("\\documentclass{article}\\usepackage{titlesec}\\titleformat{\\section}{\\bfseries\\large\\centering}{\\thesection}{1em}{}\\titleformat*{\\subsection}{\\raggedleft\\itshape}\\begin{document}\\section{A}\\subsection{B}\\subsubsection{C}\\end{document}");
        let alinhamentos: Vec<Alinhamento> = d.blocos.iter().map(|b| b.atrib.alinhamento).collect();
        assert_eq!(alinhamentos, [Alinhamento::Centro, Alinhamento::Direita, Alinhamento::Justificado]);
        // O estilo do `\titleformat*` também vale (itálico, não o negrito padrão).
        let e = featherdocs_core::modelo::Estilo::do_latex(2, &d.blocos[1].latex).expect("estilo");
        assert!(e.bits & ITALICO != 0 && e.bits & NEGRITO == 0, "{:?}", d.blocos[1].latex);
    }

    #[test]
    fn sisetup_com_ponto_decimal() {
        let corpo = "\\begin{document}\\SI{1,5}{\\metre} e $\\num{2.5}$\\end{document}";
        let texto = |pre: &str| {
            let d = ler(&format!("\\documentclass{{article}}\\usepackage{{siunitx}}{pre}{corpo}"));
            d.blocos[0].conteudo.textos()[0].iter().map(|t| t.texto.clone()).collect::<String>()
        };
        assert_eq!(texto(""), "1,5\u{a0}m e \\text{2,5}");
        assert_eq!(texto("\\sisetup{group-digits=false, output-decimal-marker = {.}}"), "1.5\u{a0}m e \\text{2.5}");
    }

    #[test]
    fn rotulos_na_lingua_do_babel() {
        let corpo = "\\begin{document}\\section{Intro}\\label{s}\\begin{figure}\\caption{Vista}\\label{f}\\end{figure}\\begin{lstlisting}[caption={Codigo}]\nx\n\\end{lstlisting}Ver \\autoref{f}, \\cref{s,f} e \\autoref{s}.\\begin{proof}Ok.\\end{proof}\\end{document}";
        let ler_em = |lingua: &str| {
            let d = ler(&format!("\\documentclass{{article}}\\usepackage[{lingua}]{{babel}}\\usepackage{{hyperref,cleveref,listings,amsthm}}{corpo}"));
            let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().iter().flat_map(|t| t.iter().map(|x| x.texto.clone())).collect()).collect();
            (d.extras.documento.idioma.clone(), textos)
        };
        let (idioma, textos) = ler_em("english");
        assert_eq!(idioma, "en-US");
        assert!(textos.iter().any(|t| t == "Ver Figure 1, section 1 and figure 1 e Section 1."), "{textos:?}");
        assert!(textos.iter().any(|t| t.starts_with("Listing 1:")), "{textos:?}");
        assert!(textos.iter().any(|t| t.starts_with("Proof.")), "{textos:?}");
        let (idioma, textos) = ler_em("spanish");
        assert_eq!(idioma, "es-ES");
        assert!(textos.iter().any(|t| t == "Ver Figura 1, sección 1 y figura 1 e Sección 1."), "{textos:?}");
        assert!(textos.iter().any(|t| t.starts_with("Listado 1:")), "{textos:?}");
        let (_, textos) = ler_em("brazil");
        assert!(textos.iter().any(|t| t == "Ver Figura 1, seção 1 e figura 1 e Seção 1."), "{textos:?}");
        // Sem `babel`: a língua do `\selectlanguage`/`\foreignlanguage` que vale no trecho.
        let d = ler("\\documentclass{article}\\usepackage{hyperref}\\begin{document}\\section{A}\\label{s}\\selectlanguage{english}\nSee \\autoref{s}.\n\n\\selectlanguage{spanish}\nVer \\autoref{s}.\n\n\\selectlanguage{brazil}\nVer \\autoref{s} e \\foreignlanguage{english}{\\autoref{s}}.\\end{document}");
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().iter().flat_map(|t| t.iter().map(|x| x.texto.clone())).collect()).collect();
        assert_eq!(&textos[1..], ["See Section 1.", "Ver Sección 1.", "Ver Seção 1 e Section 1."]);
    }

    #[test]
    fn documento_completo() {
        let d = ler(
            "\\documentclass{article}\n\\title{Meu \\textbf{artigo}}\\author{Ana}\n\\begin{document}\n\\maketitle\n\\section{Introdu\\c{c}\\~ao}\nTexto com \\emph{\\'enfase} e $x^2$.\n\n\\subsection*{Sub}\nOutro.\n\\end{document}",
        );
        assert_eq!(d.meta.titulo, "Meu artigo");
        // O `\maketitle`: título, autor e data (a de hoje, sem `\date`) centrados.
        assert_eq!(tipos(&d), vec!["paragrafo", "paragrafo", "paragrafo", "titulo1", "paragrafo", "titulo2", "paragrafo"]);
        assert_eq!(texto_puro(d.blocos[0].conteudo.textos()[0]), "Meu artigo");
        assert_eq!(d.blocos[1].atrib.alinhamento, Alinhamento::Centro);
        assert!(matches!(d.blocos[2].conteudo.textos()[0][0].marca.as_deref(), Some(Marca::Campo { campo }) if campo == "data"));
        let Conteudo::Titulo { texto, .. } = &d.blocos[3].conteudo else { panic!() };
        assert_eq!(texto_puro(texto), "Introdução");
    }

    #[test]
    fn minipages_coladas_ficam_lado_a_lado_e_a_sozinha_nao_muda() {
        let d = ler("\\begin{minipage}{0.45\\textwidth}\nPrimeira caixa.\n\n Outro parágrafo.\n\\end{minipage}\\hfill\n\\begin{minipage}{0.45\\textwidth}\nSegunda caixa.\n\\end{minipage}\n\nDepois.\n\n\\begin{minipage}{0.5\\textwidth}\nSozinha.\n\\end{minipage}");
        assert_eq!(tipos(&d), ["tabela", "paragrafo", "paragrafo"], "{:?}", tipos(&d));
        let b = &d.blocos[0];
        let Conteudo::Tabela { linhas, .. } = &b.conteudo else { panic!() };
        assert_eq!(linhas.len(), 1);
        assert_eq!(linhas[0].len(), 2);
        assert_eq!(b.tabela.celula(0, 0).unwrap().blocos.len(), 2, "os dois parágrafos da primeira caixa");
        assert!(texto_puro(&linhas[0][1]).contains("Segunda"));
        assert_eq!(b.tabela.bordas.cima.as_ref().unwrap().estilo, "nil");
        let (c, soma) = (&b.tabela.colunas, b.tabela.colunas.iter().sum::<f32>());
        assert!((c[1] - 0.45 * soma).abs() < 1.0 && c[0] > c[1], "a linha inteira, com o vão do \\hfill na primeira: {c:?}");
        assert_eq!(texto_puro(d.blocos[2].conteudo.textos()[0]), "Sozinha.");
    }

    #[test]
    fn colunas_do_twocolumn_e_do_multicols_do_corpo_todo() {
        let colunas = |tex: &str| {
            let l = ler_na_pasta(tex, None);
            (l.documento.extras.documento.colunas, l.avisos.iter().any(|a| a.nome == "multicols"))
        };
        assert_eq!(colunas("\\documentclass[a4paper,twocolumn]{article}\\begin{document}Texto.\\end{document}"), (2, false));
        assert_eq!(colunas("\\documentclass{article}\\usepackage{multicol}\\begin{document}\\maketitle\n\\begin{multicols}{3}\nTexto.\n\\end{multicols}\n\\end{document}"), (3, false));
        assert_eq!(colunas("\\documentclass{article}\\usepackage{multicol}\\begin{document}Antes.\n\\begin{multicols}{2}\nTexto.\n\\end{multicols}\n\\end{document}"), (0, false), "no meio do texto: lado a lado, sem aviso");
        let corpo = ("Um parágrafo bem comprido de teste. ".repeat(40) + "\n\n").repeat(8);
        let longo = format!("\\documentclass{{article}}\\usepackage{{multicol}}\\begin{{document}}Antes.\n\\begin{{multicols}}{{2}}\n{corpo}\\end{{multicols}}\n\\end{{document}}");
        assert_eq!(colunas(&longo), (0, true), "mais de uma página: empilha e avisa");
        assert!(texto_puro(ler("\\begin{multicols}{2}\nDentro.\n\\end{multicols}").blocos[0].conteudo.textos()[0]).contains("Dentro"), "o {{2}} não vira texto");
    }

    #[test]
    fn multicols_no_meio_do_texto_vira_colunas_equilibradas() {
        let itens: String = (1..=6).map(|k| format!("\\item Item {k}\n")).collect();
        let d = ler(&format!("Antes.\n\n\\begin{{multicols}}{{2}}[\\section{{Lista}}]\n\\begin{{itemize}}\n{itens}\\end{{itemize}}\n\\end{{multicols}}\n\nDepois."));
        assert_eq!(tipos(&d), ["paragrafo", "titulo1", "tabela", "paragrafo"], "{:?}", tipos(&d));
        let b = &d.blocos[2];
        let (a, z) = (b.tabela.celula(0, 0).unwrap().blocos.len(), b.tabela.celula(0, 1).unwrap().blocos.len());
        assert_eq!((a, z), (3, 3), "três itens em cada coluna");
        let d = ler("Antes.\n\n\\begin{multicols}{3}\nUm.\n\n\\columnbreak\nDois.\n\\columnbreak\nTrês.\n\\end{multicols}");
        let Conteudo::Tabela { linhas, .. } = &d.blocos[1].conteudo else { panic!("{:?}", tipos(&d)) };
        assert_eq!(linhas[0].len(), 3);
        assert!(texto_puro(&linhas[0][1]).contains("Dois"), "o \\columnbreak decide a coluna");
    }

    #[test]
    fn rotulo_do_item_vai_no_lugar_do_marcador() {
        let d = ler("\\begin{itemize}\\item[Nota:] texto\\item[\\textbf{B)}] outro\\item comum\\end{itemize}");
        assert_eq!(d.blocos.iter().map(|b| b.latex.as_str()).collect::<Vec<_>>(), ["d|Nota:", "bd|B)", ""]);
        assert_eq!(texto_puro(d.blocos[0].conteudo.textos()[0]), "texto", "o rótulo não se repete no texto");
    }

    #[test]
    fn cores_de_base_do_xcolor_e_aviso_da_cor_desconhecida() {
        let l = ler_na_pasta("\\documentclass{article}\\usepackage{xcolor}\\begin{document}\n\\textcolor{orange}{a} \\textcolor{inventada}{b} {\\color{nada} c}\n\\end{document}", None);
        let t = &l.documento.blocos[0].conteudo.textos()[0];
        assert_eq!(t[0].fmt.cor, 0xFF8000FF);
        let avisos: Vec<String> = l.avisos.iter().map(Aviso::descricao).collect();
        assert_eq!(avisos, ["Sem efeito \\textcolor{inventada} — linha 2", "Sem efeito \\color{nada} — linha 2"]);
    }

    #[test]
    fn listas_aninhadas() {
        let d = ler("\\begin{itemize}\\item a \\item b\n\\begin{enumerate}\\item c\\end{enumerate}\n\\item d\\end{itemize}");
        let v: Vec<(bool, u8)> = d.blocos.iter().map(|b| if let Conteudo::Item { ordenado, nivel, .. } = b.conteudo { (ordenado, nivel) } else { (false, 99) }).collect();
        assert_eq!(v, vec![(false, 0), (false, 0), (true, 1), (false, 0)]);
    }

    #[test]
    fn paragrafo_depois_da_sublista_continua_o_item() {
        let d = ler("\\begin{enumerate}\\item Um:\n\\begin{itemize}\\item a\\end{itemize}\n\nSegue o um.\n\\item Dois.\\end{enumerate}\n\nFora.\n\n\\begin{enumerate}\\item Outra.\\end{enumerate}");
        let marcas: Vec<String> = featherdocs_core::paginacao::marcadores(&d.blocos, &[]).into_iter().flatten().collect();
        assert_eq!([&marcas[0], &marcas[2], &marcas[3]], ["1.", "2.", "1."]);
        let segue = d.blocos.iter().find(|b| texto_puro(b.conteudo.textos()[0]).starts_with("Segue")).unwrap();
        // Alinhado ao texto do item: o `\leftmargin` de fora (2,5em no corpo 10).
        assert_eq!(segue.atrib.recuo_esq, 25.0);
    }

    #[test]
    fn formulas_codigo_e_tabela() {
        let d = ler("\\[ E = mc^2 \\]\n\\begin{equation}\\label{a} x \\end{equation}\n\\begin{verbatim}\nint a;\n\\end{verbatim}\n\\begin{tabular}{|l|l|}\\hline A & B \\\\ \\hline 1 & 2 \\\\ \\hline\\end{tabular}");
        assert_eq!(tipos(&d), vec!["equacao", "equacao", "codigo", "tabela"]);
        assert!(matches!(&d.blocos[1].conteudo, Conteudo::Equacao { latex } if latex == "\\begin{equation}\\label{a} x\\end{equation}"));
        let Conteudo::Tabela { cabecalho, linhas } = &d.blocos[3].conteudo else { panic!() };
        assert!(*cabecalho);
        assert_eq!(linhas.len(), 2);
    }

    #[test]
    fn tabular_com_grupo_na_primeira_celula_nao_perde_a_celula() {
        let d = ler("\\begin{tabular}{cc}{\\Huge 4} & {\\Huge 41} \\\\ a & b \\\\\\end{tabular}");
        let Conteudo::Tabela { linhas, .. } = &d.blocos[0].conteudo else { panic!("{:?}", d.blocos[0].conteudo) };
        assert_eq!(texto_puro(&linhas[0][0]), "4");
        assert_eq!(d.blocos[0].latex.lines().next(), Some("cc"));
    }

    #[test]
    fn figura_com_legenda() {
        let d = ler("\\begin{figure}\\includegraphics[width=3cm]{img/a.png}\\caption{Uma figura}\\end{figure}");
        let Conteudo::Imagem { origem, legenda, .. } = &d.blocos[0].conteudo else { panic!() };
        assert_eq!(origem, "img/a.png");
        assert_eq!(texto_puro(legenda), "Uma figura");
    }

    #[test]
    fn comentarios_e_pontuacao() {
        let d = ler("Antes % some\ndepois -- e --- ``aspas'' 50\\% \\& mais.\n");
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!() };
        assert_eq!(texto_puro(texto), "Antes depois – e — “aspas” 50% & mais.");
    }

    #[test]
    fn link_e_codigo_em_linha() {
        let d = ler("Veja \\href{http://x.org}{o site} e \\texttt{ls -l}.");
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!() };
        assert_eq!(texto[1].link.as_deref(), Some("http://x.org"));
        assert!(texto.iter().any(|t| t.estilo & CODIGO != 0 && t.texto == "ls -l"));
    }

    #[test]
    fn capitulos_empurram_as_secoes() {
        let d = ler("\\chapter{A}\\section{B}");
        assert!(matches!(d.blocos[0].conteudo, Conteudo::Titulo { nivel: 1, .. }));
        assert!(matches!(d.blocos[1].conteudo, Conteudo::Titulo { nivel: 2, .. }));
    }

    #[test]
    fn lixo_nao_trava() {
        let hw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus_latex/homework-jdavis.tex")).unwrap();
        for f in [hw.as_str(),"\\begin{itemize}", "\\section{", "$$ sem fim", "\\href{a", "{{{", "\\", "%"] {
            let _ = ler(f);
        }
    }

    #[test]
    fn exportar_e_reler() {
        let md = featherdocs_core::inline::analisar("Texto **forte** e *ênfase*.");
        let mut d = Documento::vazio();
        d.acrescentar(Conteudo::Titulo { nivel: 1, texto: featherdocs_core::inline::analisar("Intro") });
        d.acrescentar(Conteudo::Paragrafo { texto: md });
        let volta = ler(&crate::exportar::latex(&d));
        assert_eq!(crate::exportar::texto_simples(&d), crate::exportar::texto_simples(&volta));
    }

    #[test]
    fn notas_e_indice_viram_objetos_e_voltam() {
        let d = ler("\\documentclass{article}\\begin{document}\nGato\\index{gato!felino}\\footnote{Um \\textbf{bicho}.} e cão\\endnote{Do fim.}.\n\\end{document}");
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!("{:?}", d.blocos) };
        let marcas: Vec<&Marca> = texto.iter().filter_map(|t| t.marca.as_deref()).collect();
        assert!(matches!(marcas[0], Marca::Indice { termo, sub } if termo == "gato" && sub == "felino"));
        assert!(matches!(marcas[1], Marca::Nota { fim: false, texto } if featherdocs_core::inline::serializar(texto) == "Um **bicho**."), "{marcas:?}");
        assert!(matches!(marcas[2], Marca::Nota { fim: true, .. }));
        assert_eq!(featherdocs_core::inline::texto_puro(texto), "Gato e cão.");
        let tex = crate::exportar::latex(&d);
        let volta = ler(&tex);
        let Conteudo::Paragrafo { texto: t2 } = &volta.blocos[0].conteudo else { panic!() };
        assert_eq!(t2.iter().filter(|t| t.marca.is_some()).count(), 3, "{tex}");
    }

    #[test]
    fn citacoes_fontes_e_listas_geradas_vao_e_voltam_pelo_latex() {
        let tex = r"\begin{filecontents*}{\jobname.bib}
@book{silva2023, author={Silva, Ana}, title={Livro}, year={2023}}
\end{filecontents*}
\documentclass{article}
\usepackage[style=apa]{biblatex}
\begin{document}
Como diz \cite[p.~4]{silva2023} e \parencite{a, b}.

\nocite{*}
\printbibliography[heading=bibintoc]

\printindex
\end{document}";
        let d = ler(tex);
        assert_eq!(d.bibliografia.estilo, EstiloDeCitacao::Apa);
        assert_eq!(d.bibliografia.fontes.len(), 1);
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!("{:?}", d.blocos) };
        let m: Vec<&Marca> = texto.iter().filter_map(|t| t.marca.as_deref()).collect();
        assert!(matches!(m[0], Marca::Citacao { chaves, pagina } if chaves == &["silva2023"] && pagina == "4"), "{m:?}");
        assert!(matches!(m[1], Marca::Citacao { chaves, .. } if chaves == &["a", "b"]));
        let tipos: Vec<String> = d.blocos.iter().map(|b| featherdocs_core::edicao::nome_do_tipo(&b.conteudo)).collect();
        assert_eq!(tipos, ["paragrafo", "bibliografia", "indice_remissivo"]);
        assert!(matches!(d.blocos[1].conteudo, Conteudo::Bibliografia { todas: true }));
        let c = chaves_no_codigo(r"\nocite{d} \citeauthor{a, b} e \cite[p. 4]{c} \citeyear{e}");
        assert_eq!(c.len(), 5, "{c:?}");
        let volta = ler(&crate::exportar::latex(&d));
        assert_eq!(volta.bibliografia, d.bibliografia);
        assert_eq!(volta.blocos.len(), 3);
    }

    #[test]
    fn icone_do_fontawesome_vira_imagem_na_cor_do_texto() {
        let d = ler("\\begin{document}Texto {\\color{red}\\faCircleInfo} e \\faLightbulb[regular] fim.\\end{document}");
        let t = &d.blocos[0].conteudo.textos()[0];
        let imagens: Vec<&String> = t.iter().filter_map(|x| match x.marca.as_deref() { Some(Marca::Imagem { origem, largura, .. }) if *largura > 5.0 => Some(origem), _ => None }).collect();
        assert_eq!(imagens.len(), 2);
        let svg = String::from_utf8(crate::base64::de_data_url(imagens[0]).unwrap().1).unwrap();
        assert!(svg.contains("#e03030"), "{svg}");
        assert_eq!(texto_puro(t), "Texto  e  fim.");
        // Os do cabeçalho de currículo, também pelo `\faIcon{nome}` (o nome vazava no texto).
        let l = ler_com_avisos("\\begin{document}\\faPhone{} 1 \\faEnvelope{} a \\faIcon{map-marker-alt} b \\faIcon[regular]{star}\\end{document}");
        let t = &l.documento.blocos[0].conteudo.textos()[0];
        assert_eq!(t.iter().filter(|x| matches!(x.marca.as_deref(), Some(Marca::Imagem { .. }))).count(), 4);
        assert_eq!(texto_puro(t).trim(), "1  a  b");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn estilo_do_listings_vai_para_o_bloco_de_codigo() {
        let d = ler("\\usepackage{listings,xcolor}\\lstdefinestyle{base}{basicstyle=\\ttfamily\\footnotesize,keywordstyle=\\color{blue}\\bfseries,frame=single,rulecolor=\\color{gray}}\\lstdefinestyle{bash}{language=bash,style=base}\\lstset{backgroundcolor=\\color{white}}\\begin{document}\\begin{lstlisting}[style=bash]\necho oi\n\\end{lstlisting}\\end{document}");
        let b = d.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Codigo { .. })).unwrap();
        assert!(matches!(&b.conteudo, Conteudo::Codigo { linguagem, .. } if linguagem == "bash"));
        assert!(b.latex.starts_with("tam=8 ") && b.latex.contains(" fundo=ffffffff") && b.latex.contains(" moldura=") && b.latex.contains(" italico"), "{}", b.latex);
        assert!(!b.latex.contains("sem_negrito"), "{}", b.latex);
    }

    #[test]
    fn rotulo_padrao_vai_pela_profundidade_do_itemize_e_do_enumerate() {
        let d = ler("\\begin{document}\\begin{enumerate}\\item a\\begin{itemize}\\item b\\begin{itemize}\\item c\\end{itemize}\\end{itemize}\\begin{enumerate}\\item d\\end{enumerate}\\end{enumerate}\\end{document}");
        let rotulos: Vec<&str> = d.blocos.iter().map(|b| b.latex.as_str()).collect();
        assert_eq!(rotulos, ["", "d|•", "bd|–", "d|(#a)"]);
    }

    #[test]
    fn hidelinks_deixa_o_link_preto_e_o_url_monoespacado() {
        let d = ler("\\PassOptionsToPackage{hidelinks}{hyperref}\\usepackage{hyperref}\\begin{document}Escreva para \\url{a@b.br}.\\end{document}");
        let t = d.blocos[0].conteudo.textos()[0].iter().find(|t| t.link.is_some()).unwrap();
        assert_eq!((t.texto.as_str(), t.fmt.cor, t.estilo & CODIGO), ("a@b.br", 0x000000FF, CODIGO));
    }

    #[test]
    fn titulos_no_tamanho_da_classe_e_do_titleformat() {
        let d = ler("\\documentclass[11pt]{article}\\usepackage{titlesec}\\definecolor{az}{HTML}{1F4E79}\\titleformat{\\subsection}{\\large\\bfseries\\color{az}}{\\thesubsection}{1em}{}\\begin{document}\\section{A}\\subsection{B}\\end{document}");
        let e = |i: usize| featherdocs_core::modelo::Estilo::do_latex(i as u8 + 1, &d.blocos[i].latex).unwrap();
        assert_eq!((e(0).tamanho, e(0).bits, e(0).cor), (14.4, NEGRITO | SERIFA, 0));
        assert_eq!((e(1).tamanho, e(1).bits, e(1).cor), (12.0, NEGRITO | SERIFA, 0x1F4E79FF));
        assert!(e(0).antes.unwrap() > e(1).antes.unwrap());
    }

    #[test]
    fn secao_sem_estrela_liga_a_numeracao_e_a_com_estrela_fica_fora() {
        let d = ler("\\begin{document}\\section*{Prefácio}\\section{Um}\\subsection{Dois}\\end{document}");
        assert_eq!(d.estilos.numeracao, Numeracao::Decimal);
        let fora: Vec<bool> = d.blocos.iter().map(|b| b.atrib.sem_numero).collect();
        assert_eq!(fora, [true, false, false]);
        assert_eq!(ler("\\section*{A}").estilos.numeracao, Numeracao::Nenhuma);
        assert_eq!(ler("\\chapter{A}\\section{B}").estilos.numeracao, Numeracao::Capitulo);
    }

    #[test]
    fn numeracao_vai_e_volta_pelo_latex() {
        let d = ler("\\begin{document}\\section*{Prefácio}\\section{Um}\\subsection{Dois}\\end{document}");
        let tex = crate::exportar::latex(&d);
        assert!(tex.contains("\\section*{Pref") && tex.contains("\\section{Um}") && tex.contains("\\subsection{Dois}"), "{tex}");
        let volta = ler(&tex);
        assert_eq!(volta.estilos.numeracao, d.estilos.numeracao);
        assert_eq!(volta.blocos.iter().map(|b| b.atrib.sem_numero).collect::<Vec<_>>(), [true, false, false]);
        let mut sem = d.clone();
        sem.estilos.numeracao = Numeracao::Nenhuma;
        assert!(crate::exportar::latex(&sem).contains("\\section*{Um}"));
    }

    #[test]
    fn cores_macros_e_colorbox() {
        let tex = r#"
\definecolor{darkblue}{HTML}{1A3A5C}
\definecolor{midblue}{HTML}{2E6DA4}
\newcommand{\destaque}[1]{\textbf{\color{midblue}#1}}
\begin{document}
\colorbox{darkblue}{
  \begin{minipage}{10cm}
    \centering
    \color{white}Meu Nome
  \end{minipage}
}
\destaque{Importante}
\end{document}
"#;
        let d = ler(tex);
        assert!(!d.blocos.is_empty());
        // O primeiro bloco tem fundo darkblue (0x1A3A5CFF)
        assert_eq!(d.blocos[0].atrib.fundo, 0x1A3A5CFF);
        assert_eq!(d.blocos[0].atrib.alinhamento, Alinhamento::Centro);
        // O texto "Meu Nome" é branco (0xFFFFFFFF)
        if let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo {
            assert!(texto.iter().any(|t| t.fmt.cor == 0xFFFFFFFF && t.texto.contains("Meu Nome")));
        } else {
            panic!("esperado parágrafo");
        }
        // O macro \destaque virou negrito com midblue (0x2E6DA4FF)
        if let Conteudo::Paragrafo { texto } = &d.blocos[1].conteudo {
            assert!(texto.iter().any(|t| t.fmt.cor == 0x2E6DA4FF && (t.estilo & NEGRITO != 0)));
        } else {
            panic!("esperado parágrafo");
        }
    }

    /// Um resumo do `curriculo_marcelo.tex` da raiz (o que o leitor tem que acertar).
    const CURRICULO: &str = r#"
\documentclass[10pt, a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[portuguese]{babel}
\usepackage[a4paper, top=13mm, bottom=13mm, left=17mm, right=17mm]{geometry}
\setlength{\parindent}{0pt}
\setlength{\parskip}{0pt}
\pagestyle{empty}
\usepackage{helvet}
\renewcommand{\familydefault}{\sfdefault}
\usepackage[dvipsnames, table]{xcolor}
\definecolor{darkblue}{HTML}{1A3A5C}
\definecolor{midblue}{HTML}{2E6DA4}
\definecolor{lightblue}{HTML}{D6E8F7}
\definecolor{lightgray}{HTML}{F4F6F9}
\definecolor{graytext}{HTML}{555555}
\definecolor{darktext}{HTML}{1C1C1C}
\usepackage{tabularx}
\usepackage{colortbl}
\usepackage{array}
\usepackage{enumitem}
\newcommand{\secline}{
  \vspace{1pt}
  {\color{midblue}\hrule height 0.8pt}
  \vspace{4pt}
}
\newcommand{\seccao}[1]{
  \vspace{6pt}
  {\large\bfseries\color{darkblue}\MakeUppercase{#1}}
  \par\secline
}
\newcommand{\expheader}[3]{
  \vspace{4pt}
  \noindent
  \colorbox{lightgray}{
    \begin{tabularx}{\dimexpr\textwidth-2\fboxsep\relax}{@{}X r@{}}
      \textbf{\color{midblue}#1}\;{\color{graytext}|\ #2} &
      {\small\itshape\color{graytext}#3}
    \end{tabularx}
  }
  \par\vspace{2pt}
}
\newcommand{\edu}[3]{
  \noindent\textbf{#1} --- {\color{midblue}#2} \hfill {\small\itshape\color{graytext}#3}\par
  \vspace{2pt}
}
\newcommand{\skill}[2]{
  \item \textbf{\color{midblue}#1:} {\color{darktext}#2}
}
\begin{document}
\noindent
\colorbox{darkblue}{
  \begin{minipage}{\dimexpr\textwidth-2\fboxsep\relax}
    \vspace{8pt}
    \centering
    \textbf{\LARGE\color{white}Marcelo A. Gonçalves}\\[3pt]
    {\color{lightblue}Engenheiro Eletricista · Cientista de Dados \& Automação}
    \vspace{8pt}
  \end{minipage}
}\par

\seccao{Perfil Profissional}
Engenheiro Eletricista com \textbf{CREA ativo}.

\seccao{Experiência Profissional}
\expheader{SANDECH}{Engenheiro}{Jan 2026 -- Atualmente}
\begin{itemize}
  \item \textbf{Automação com Python e VBA:} redução do lead time.
\end{itemize}

\seccao{Habilidades Técnicas}
\begin{itemize}
  \skill{Linguagens}{Python (Pandas, SQLAlchemy, Flask), SQL, VBA, JavaScript}
\end{itemize}
\end{document}
"#;

    #[test]
    fn curriculo_marcelo_completo() {
        let tex = CURRICULO;
        let d = ler(tex);
        let par = |b: &Bloco| match &b.conteudo {
            Conteudo::Paragrafo { texto } | Conteudo::Item { texto, .. } => texto.clone(),
            _ => Vec::new(),
        };
        // Papel e margens do geometry; sem número de página (\pagestyle{empty}).
        assert!((d.pagina.margem_esq - 17.0 * 72.0 / 25.4).abs() < 0.01);
        assert!((d.pagina.margem_sup - 13.0 * 72.0 / 25.4).abs() < 0.01);
        assert!(d.extras.rodape.vazia());
        // A faixa do cabeçalho: o \\ parte em dois parágrafos, os dois com o fundo e centralizados.
        let (nome, sub) = (&d.blocos[0], &d.blocos[1]);
        for b in [nome, sub] {
            assert_eq!(b.atrib.fundo, 0x1A3A5CFF);
            assert_eq!(b.atrib.alinhamento, Alinhamento::Centro);
        }
        let t = par(nome);
        assert_eq!(texto_puro(&t), "Marcelo A. Gonçalves");
        assert!(t.iter().all(|t| t.fmt.cor == 0xFFFFFFFF && t.fmt.tamanho == 17.28 && t.estilo & NEGRITO != 0), "{t:?}");
        assert!(par(sub).iter().any(|t| t.fmt.cor == 0xD6E8F7FF && t.texto.contains("Engenheiro Eletricista") && t.fmt.tamanho == 10.0));
        assert_eq!(sub.atrib.antes, Some(0.0));
        // Seção: \large (12 pt na classe 10pt), negrito, darkblue e em maiúsculas sem estragar comandos.
        let secao = d.blocos.iter().find(|b| texto_puro(&par(b)) == "PERFIL PROFISSIONAL").expect("seção");
        assert!(par(secao).iter().all(|t| t.fmt.tamanho == 12.0 && t.estilo & NEGRITO != 0 && t.fmt.cor == 0x1A3A5CFF));
        // A régua da seção na cor midblue.
        assert!(d.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Regua) && b.atrib.cor_borda == 0x2E6DA4FF));
        // A tarja da experiência: um parágrafo com fundo, o período encostado à direita (tabulação).
        let tarja = d.blocos.iter().find(|b| b.atrib.fundo == 0xF4F6F9FF).expect("tarja");
        let t = texto_puro(&par(tarja));
        assert!(t.starts_with("SANDECH | Engenheiro\tJan 2026"), "{t:?}");
        // O texto corrido sai justificado, como no LaTeX; o cabeçalho continua centralizado.
        let perfil = d.blocos.iter().find(|b| texto_puro(&par(b)).starts_with("Engenheiro Eletricista com")).expect("perfil");
        assert_eq!(perfil.atrib.alinhamento, Alinhamento::Justificado);
                // O item da habilidade: texto em darktext.
        assert!(d.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Item { .. }) && par(b).iter().any(|t| t.fmt.cor == 0x1C1C1CFF)));
    }

    /// O que um TCC na abnTeX2 usa (do artigo de exemplo do usuário): margens da ABNT, número da
    /// página no canto pelo `fancyhdr`, `\fontsize`, `\citeauthor`/`\citeyear`, `\ref`, a linha
    /// "Fonte:" da figura, `table` com `[h]`, seção em maiúsculas e `\\` dentro do parágrafo.
    #[test]
    fn legenda_em_negrito_e_hspace() {
        let tex = "\\documentclass{article}\n\\usepackage{caption}\n\\captionsetup{font=bf}\n\\begin{document}\n\\hspace{1cm}Recuado\n\n\\begin{table}\n\\caption{Dados}\n\\begin{tabular}{c}\na \\\\\n\\end{tabular}\n\\end{table}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let d = &l.documento;
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!("{:?}", d.blocos) };
        assert!(texto_puro(texto).starts_with('\u{a0}') && texto_puro(texto).ends_with("Recuado"), "{texto:?}");
        let Conteudo::Paragrafo { texto } = &d.blocos[1].conteudo else { panic!() };
        assert!(d.blocos[1].atrib.legenda == 2 && texto[0].estilo & NEGRITO != 0);
    }

    #[test]
    fn erros_que_o_pdflatex_tambem_daria() {
        let tex = "\\documentclass{article}\n\\usepackage{listings}\n\\begin{document}\n\\begin{equation}\nx=1\\label{a}\\label{b}\n\\end{equation}\n\\begin{lstlisting}\n# mês\n\\end{lstlisting}\n\\end{document}";
        let erros: Vec<_> = ler_com_avisos(tex).avisos.into_iter().filter(|a| a.tipo == TipoDeAviso::Erro).map(|a| (a.nome, a.linha)).collect();
        assert_eq!(erros.len(), 2, "{erros:?}");
        assert!(erros.iter().any(|(n, l)| n.contains("Multiple") && *l == 5), "{erros:?}");
        assert!(erros.iter().any(|(n, l)| n.contains("UTF-8") && *l == 8), "{erros:?}");
        // Com o `literate` no preâmbulo, o acento no código passa.
        let ok = tex.replace("\\begin{document}", "\\lstset{literate={ê}{{\\^e}}1}\n\\begin{document}");
        assert!(ler_com_avisos(&ok).avisos.iter().all(|a| !a.nome.contains("UTF-8")));
        // Os avisos do log: babel 'brazil' e biblatex sem csquotes.
        let tex = "\\documentclass{article}\n\\usepackage[brazil]{babel}\n\\usepackage{biblatex}\n\\begin{document}\nx\n\\end{document}";
        let avisos: Vec<_> = ler_com_avisos(tex).avisos.into_iter().filter(|a| a.tipo == TipoDeAviso::AvisoDoLatex).map(|a| a.linha).collect();
        assert_eq!(avisos, vec![2, 3]);
    }

    #[test]
    fn pacotes_de_relatorio() {
        let d = ler(r"\documentclass{article}
\usepackage{amsthm,tcolorbox,siunitx,cleveref}
\definecolor{fundo}{HTML}{F2F4F7}
\newtheorem{definicao}{Definição}[section]
\newtcolorbox{nota}[1][]{colback=fundo,colframe=black,title=#1}
\begin{document}
\section{Um}\label{sec:um}
\begin{definicao}\emph{HSP} vale \SI{1000}{\watt\per\square\meter}.\end{definicao}
\begin{nota}[Título]Texto.\end{nota}
\begin{enumerate}[label=\alph*)]\item a\item b\end{enumerate}
\rowcolors{2}{fundo}{white}
\begin{tabular}{|l|c|c|}\hline
\multirow{2}{*}{X} & \multicolumn{2}{c|}{Y} \\ \cline{2-3}
 & 1 & 2 \\[2pt] \hline
\end{tabular}
\begin{longtable}{ll}\caption{Cronograma.}\label{tab:c}\\
A & B \\ \endfirsthead A & B \\ \endhead 1 & 2 \\
\end{longtable}
\begin{figure}\begin{subfigure}[b]{0.5\textwidth}\includegraphics[width=\linewidth]{a.png}\caption{Primeira.}\end{subfigure}\hfill
\begin{subfigure}[b]{0.5\textwidth}\includegraphics[width=\linewidth]{b.png}\caption{Segunda.}\end{subfigure}
\caption{As duas.}\label{fig:duas}\end{figure}
Veja a \cref{sec:um}, a \Cref{fig:duas}, a \cref{tab:c} e \enquote{isto}.
\end{document}");
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().map(|t| texto_puro(t)).collect::<Vec<_>>().join("|")).collect();
        assert!(textos[1].starts_with("Definição 1.1. HSP vale 1000\u{a0}W/m²."), "{textos:?}");
        // A caixa: o título na faixa da moldura e o texto no fundo, com a moldura em volta.
        assert_eq!((textos[2].as_str(), d.blocos[2].atrib.fundo, d.blocos[3].atrib.fundo), ("Título", 0x000000FF, 0xF2F4F7FF));
        assert_eq!((d.blocos[2].atrib.borda, d.blocos[3].atrib.borda), (1 | 2 | 4 | 16, 1 | 2 | 8 | 16));
        assert!(d.blocos[3].atrib.recuo_esq > 12.0 && d.blocos[3].atrib.recuo_dir > 12.0);
        assert_eq!(d.blocos[4].atrib.lista, featherdocs_core::modelo::Lista::Alfabetica);
        let Conteudo::Tabela { linhas, .. } = &d.blocos[6].conteudo else { panic!("{textos:?}") };
        assert_eq!((linhas.len(), linhas[0].len(), linhas[1].len()), (2, 3, 3));
        assert_eq!(d.blocos[6].mesclagens, vec![featherdocs_core::modelo::MesclagemTabela { linha: 0, coluna: 1, colunas: 2 }]);
        assert_eq!((d.blocos[6].atrib.fundo, d.blocos[6].atrib.marcado), (0xF2F4F7FF, false));
        // A `longtable`: a legenda numerada em cima e o cabeçalho uma vez só.
        assert_eq!((textos[7].as_str(), d.blocos[7].atrib.legenda), ("Cronograma.", 2));
        let Conteudo::Tabela { linhas, .. } = &d.blocos[8].conteudo else { panic!() };
        assert_eq!(linhas.len(), 2);
        assert_eq!((textos[9].as_str(), textos[10].as_str(), textos[11].as_str()), ("(a) Primeira.", "(b) Segunda.", "As duas."));
        assert_eq!(d.blocos[11].atrib.legenda, 1);
        assert_eq!(textos[12], "Veja a seção 1, a Figura 1, a tabela 1 e “isto”.");
        // E volta pela exportação: a mesclagem, as linhas alternadas, a lista com letras, a moldura e os links.
        let tex = crate::exportar::latex(&d);
        for trecho in ["\\multicolumn{2}", "\\rowcolors{2}{linhaF2F4F7}{white}", "\\begin{enumerate}[label=\\alph*)]", "\\fcolorbox[HTML]{000000}{F2F4F7}", "\\hyperref[bloco:"] {
            assert!(tex.contains(trecho), "falta {trecho} em:\n{tex}");
        }
        let r = ler(&tex);
        let tabela = r.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Tabela { .. })).unwrap();
        assert_eq!((tabela.mesclagens.len(), tabela.atrib.fundo), (1, 0xF2F4F7FF));
        assert!(r.blocos.iter().any(|b| b.atrib.lista == featherdocs_core::modelo::Lista::Alfabetica));
        let ultimo = r.blocos.iter().rev().find(|b| matches!(b.conteudo, Conteudo::Paragrafo { .. })).unwrap();
        let alvo = ultimo.conteudo.textos()[0].iter().find_map(|t| t.link.clone()).unwrap();
        assert!(alvo.starts_with("#bloco:"), "{alvo}");
    }

    #[test]
    fn hyperlink_leva_ao_hypertarget_e_label_no_paragrafo() {
        let tex = "\\documentclass{article}\n\\usepackage{hyperref}\n\\begin{document}\nVeja \\hyperlink{alvo}{o resumo} na página \\pageref{par}.\n\nSegundo.\n\n\\hypertarget{alvo}{Resumo:} texto final \\label{par}.\n\\end{document}\n";
        let d = ler(tex);
        let texto = |b: &Bloco| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect::<String>();
        let alvo = d.blocos.iter().find(|b| texto(b).starts_with("Resumo:")).unwrap().id;
        assert!(texto(&d.blocos[0]).starts_with("Veja o resumo na página "), "{}", texto(&d.blocos[0]));
        let links: Vec<_> = d.blocos[0].conteudo.textos()[0].iter().filter_map(|t| t.link.clone()).collect();
        // O `\hyperlink` e o `\pageref` levam ao parágrafo do `\hypertarget` e do `\label`.
        assert_eq!(links, vec![format!("#bloco:{alvo}"), format!("#ref:{alvo}:pagina")]);
    }

    #[test]
    fn footnotemark_e_footnotetext_viram_uma_nota() {
        let tex = "\\documentclass{article}\n\\begin{document}\nA\\footnotemark{} e B\\footnotemark.\n\\footnotetext{Primeira.}\n\\footnotetext[9]{Segunda.}\nFim.\n\\end{document}\n";
        let d = ler(tex);
        let notas: Vec<_> = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().filter_map(|t| match t.marca.as_deref() {
            Some(Marca::Nota { texto, .. }) => Some(texto.iter().map(|t| t.texto.as_str()).collect::<String>()),
            _ => None,
        }).collect();
        assert_eq!(notas, ["Primeira.", "Segunda."]);
        assert!(!d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().any(|t| t.texto.contains("footnote")));
    }

    #[test]
    fn simbolos_de_texto_viram_caracteres() {
        let tex = "\\documentclass{article}\n\\begin{document}\n\\texteuro{} 10, 25\\textdegree C, \\textpm 2\\textperthousand, \\glqq oi\\grqq{} \\checkmark\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "€ 10, 25°C, ±2‰, „oi“ ✓");
    }

    #[test]
    fn xout_uwave_texorpdfstring_e_textcircled() {
        let tex = "\\documentclass{article}\n\\usepackage{ulem}\n\\begin{document}\n\\section{Sobre \\texorpdfstring{$\\alpha$}{alfa}}\n\\xout{fora} \\uwave{onda} \\textcircled{a}\\textcircled{3}\\textcircled{xy}\n\\end{document}\n";
        let d = ler(tex);
        let titulo: String = d.blocos[0].conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect();
        assert!(!titulo.contains("alfa"), "{titulo}");
        let trechos: Vec<_> = d.blocos[1].conteudo.textos().into_iter().flatten().collect();
        assert!(trechos.iter().any(|t| t.texto == "fora" && t.estilo & TACHADO != 0));
        assert!(trechos.iter().any(|t| t.texto == "onda" && t.estilo & SUBLINHADO != 0));
        assert!(trechos.iter().map(|t| t.texto.as_str()).collect::<String>().ends_with("ⓐ③(xy)"));
    }

    #[test]
    fn ding_do_pifont() {
        let l = ler_com_avisos("\\documentclass{article}\n\\usepackage{pifont}\n\\begin{document}\n\\ding{172}\\ding{182}\\ding{51}\\ding{55}\\ding{216}\\ding{999}\n\\end{document}\n");
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "①❶✓✗➘");
        assert!(l.avisos.iter().any(|a| a.nome.contains("999")), "{:?}", l.avisos);
    }

    #[test]
    fn siglas_por_extenso_na_primeira_vez() {
        let tex = "\\documentclass{article}\n\\usepackage{glossaries}\n\\newacronym{abnt}{ABNT}{Associação Brasileira de Normas Técnicas}\n\\DeclareAcronym{ia}{short = IA, long = inteligência artificial}\n\\begin{document}\nA \\gls{abnt} e a \\gls{abnt}; \\acs{ia}, \\ac{ia}, \\ac{ia}, \\acp{ia}. \\Gls{ia}? \\glsresetall \\gls{abnt}.\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "A Associação Brasileira de Normas Técnicas (ABNT) e a ABNT; IA, inteligência artificial (IA), IA, IAs. IA? Associação Brasileira de Normas Técnicas (ABNT).");
    }

    #[test]
    fn ambiente_acronym_e_printacronyms_viram_a_lista() {
        let tex = "\\documentclass{article}\n\\usepackage{acronym}\n\\begin{document}\n\\begin{acronym}[ABNT]\n\\acro{ONU}{Organização das Nações Unidas}\n\\acro{abnt}[ABNT]{Associação Brasileira de Normas Técnicas}\n\\end{acronym}\nA \\ac{ONU}.\n\\printacronyms\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        let onu = textos.iter().position(|t| t.contains("ONU") && t.contains("Nações")).unwrap();
        assert!(textos[onu + 1].contains("ABNT"), "{textos:?}");
        assert!(textos.iter().any(|t| t == "A Organização das Nações Unidas (ONU)."), "{textos:?}");
        // O `\\printacronyms`: o título e as duas em ordem alfabética.
        let titulo = textos.iter().position(|t| t == "Siglas").unwrap();
        assert!(textos[titulo + 1].starts_with("ABNT") && textos[titulo + 2].starts_with("ONU"), "{textos:?}");
    }

    #[test]
    fn nomenclature_vira_a_lista_do_printnomenclature() {
        let tex = "\\documentclass{article}\n\\usepackage{nomencl}\n\\makenomenclature\n\\begin{document}\n\\printnomenclature\nA massa $m$\\nomenclature[b]{$m$}{Massa} e a velocidade $v$\\nomenclature[a]{$v$}{Velocidade}.\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        let titulo = textos.iter().position(|t| t == "Nomenclatura").unwrap();
        // Os prefixos ordenam: `[a]` (velocidade) antes de `[b]` (massa), fora da ordem do texto.
        assert!(textos[titulo + 1].contains("Velocidade") && textos[titulo + 2].contains("Massa"), "{textos:?}");
        assert!(textos.iter().any(|t| t.starts_with("A massa") && !t.contains("Massa")), "{textos:?}");
    }

    #[test]
    fn listas_do_paralist() {
        let tex = "\\documentclass{article}\n\\usepackage{paralist}\n\\begin{document}\nAs opções \\begin{inparaenum}[(a)]\\item azul, \\item verde e \\item roxo\\end{inparaenum}.\n\n\\begin{compactenum}[i)]\n\\item Um\n\\item Dois\n\\end{compactenum}\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos[0], "As opções (a) azul, (b) verde e (c) roxo.");
        assert_eq!(textos[1..], ["Um", "Dois"]);
        assert!(d.blocos[1].atrib.lista == featherdocs_core::modelo::Lista::RomanaMinuscula, "{:?}", d.blocos[1].atrib.lista);
    }

    #[test]
    fn epigraph_dedication_e_quoting() {
        let tex = "\\documentclass{article}\n\\usepackage{epigraph,quoting}\n\\begin{document}\n\\epigraph{Só sei que nada sei.}{Sócrates}\n\\dedication{Aos meus pais.}\n\\begin{quoting}\nCitado.\n\\end{quoting}\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos, ["Só sei que nada sei.", "Sócrates", "Aos meus pais.", "Citado."]);
        assert!(d.blocos[..3].iter().all(|b| b.atrib.alinhamento == Alinhamento::Direita));
        assert!(matches!(d.blocos[3].conteudo, Conteudo::Citacao { .. }), "{:?}", d.blocos[3].conteudo);
    }

    #[test]
    fn rotatebox_e_resizebox_mostram_o_conteudo() {
        let tex = "\\documentclass{article}\n\\usepackage{graphicx}\n\\begin{document}\nAntes \\rotatebox{90}{girado} e \\resizebox{2cm}{!}{grande}.\n\n\\begin{table}[h]\n\\centering\n\\resizebox{\\textwidth}{!}{%\n\\begin{tabular}{cc}\na & b \\\\\nc & d \\\\\n\\end{tabular}}\n\\caption{T}\n\\end{table}\n\n\\resizebox*{0.5\\linewidth}{!}{\\includegraphics{x.png}}\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos[0], "Antes girado e grande.");
        assert!(d.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Tabela { .. })), "{textos:?}");
        assert!(d.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Imagem { .. })), "{textos:?}");
        assert!(!textos.iter().any(|t| t.contains("textwidth") || t.contains('!')), "{textos:?}");
    }

    #[test]
    fn sidewaystable_e_subfloat() {
        let tex = "\\documentclass{article}\n\\usepackage{rotating,subfig,graphicx}\n\\begin{document}\n\\begin{sidewaystable}\n\\centering\n\\begin{tabular}{cc}\na & b \\\\\nc & d \\\\\n\\end{tabular}\n\\caption{Larga}\n\\end{sidewaystable}\n\\begin{figure}\n\\subfloat[Antes]{\\includegraphics{a.png}}\n\\subfloat[Depois]{\\includegraphics{b.png}}\n\\caption{Duas}\n\\end{figure}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let d = &l.documento;
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert!(d.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Tabela { .. })), "{textos:?}");
        assert_eq!(d.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::Imagem { .. })).count(), 2, "{textos:?}");
        assert!(textos.iter().any(|t| t.contains("(a) Antes")) && textos.iter().any(|t| t.contains("(b) Depois")), "{textos:?}");
        assert!(!textos.iter().any(|t| t.contains("sideways")), "{textos:?} {:?}", l.avisos);
    }

    #[test]
    fn newdocumentcommand_do_xparse() {
        let tex = "\\documentclass{article}\n\\usepackage{xparse}\n\\NewDocumentCommand{\\saude}{m O{!}}{Olá, #1#2}\n\\NewDocumentCommand\\nota{o m}{[#1]#2}\n\\NewDocumentEnvironment{caixa}{m}{\\textbf{#1:}}{fim}\n\\begin{document}\n\\saude{Ana} \\saude{Bia}[?] \\nota{x} \\nota[a]{y}\n\\begin{caixa}{Dica} meio \\end{caixa}\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert!(t.starts_with("Olá, Ana! Olá, Bia? []x [a]y"), "{t}");
        assert!(t.contains("Dica:") && t.contains("meio") && t.contains("fim"), "{t}");
    }

    #[test]
    fn ifvaluetf_do_xparse() {
        let tex = "\\documentclass{article}\n\\NewDocumentCommand{\\fig}{o m}{#2\\IfValueTF{#1}{ (#1)}{ sem}\\IfNoValueT{#1}{!}\\IfBlankF{#2}{.}}\n\\begin{document}\n\\fig{A} \\fig[x]{B}\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "A sem!. B (x).");
    }

    #[test]
    fn estrela_do_xparse_e_iftbooleantf() {
        let tex = "\\documentclass{article}\n\\NewExpandableDocumentCommand{\\nome}{s m}{\\IfBooleanTF{#1}{#2*}{#2}}\n\\begin{document}\n\\nome{Ana} e \\nome*{Bia}\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "Ana e Bia*");
    }

    #[test]
    fn newif_escolhe_o_ramo() {
        let tex = "\\documentclass{article}\n\\newif\\ifrascunho\n\\rascunhotrue\n\\begin{document}\n\\ifrascunho A\\else B\\fi{} \\rascunhofalse\\ifrascunho C\\else D\\fi{} \\iffalse oculto\\fi E\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<Vec<_>>(), ["A", "D", "E"], "{t}");
    }

    #[test]
    fn tabbing_vira_linhas_com_tabulacao() {
        let tex = "\\documentclass{article}\n\\begin{document}\n\\begin{tabbing}\nNome \\= Idade \\kill\nAna \\> 30 \\\\\nBia \\> 25\n\\end{tabbing}\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos, ["Ana\t30", "Bia\t25"]);
    }

    #[test]
    fn lettrine_letra_grande_e_versalete() {
        let tex = "\\documentclass{article}\n\\usepackage{lettrine}\n\\begin{document}\n\\lettrine[lines=3]{E}{ra uma vez} um rei.\n\\end{document}\n";
        let d = ler(tex);
        let trechos: Vec<_> = d.blocos[0].conteudo.textos().into_iter().flatten().collect();
        let t: String = trechos.iter().map(|t| t.texto.as_str()).collect();
        assert!(t.starts_with('E') && t.to_lowercase().starts_with("era uma vez um rei"), "{t}");
        assert!(trechos[0].fmt.tamanho > trechos.last().unwrap().fmt.tamanho, "{trechos:?}");
    }

    #[test]
    fn scshape_no_grupo_vira_versalete() {
        let tex = "\\documentclass{article}\n\\begin{document}\nVer {\\scshape Silva} e \\textsc{Souza}.\n\\end{document}\n";
        let d = ler(tex);
        let trechos: Vec<_> = d.blocos[0].conteudo.textos().into_iter().flatten().collect();
        let tamanho = |texto: &str| trechos.iter().find(|t| t.texto == texto).map(|t| t.fmt.tamanho);
        // As duas formas dão o mesmo desenho: as minúsculas em maiúsculas menores.
        assert!(tamanho("ILVA").is_some() && tamanho("ILVA") == tamanho("OUZA"), "{trechos:?}");
        assert!(!trechos.iter().any(|t| t.texto.contains("scshape")));
    }

    #[test]
    fn marginpar_vira_nota_e_fnsymbol() {
        let tex = "\\documentclass{article}\n\\newcounter{c}\n\\begin{document}\n\\reversemarginpar Texto\\marginpar{Ver depois.} fim. \\setcounter{c}{2}\\fnsymbol{c}\n\\end{document}\n";
        let d = ler(tex);
        let trechos: Vec<_> = d.blocos[0].conteudo.textos().into_iter().flatten().collect();
        assert_eq!(trechos.iter().filter(|t| matches!(t.marca.as_deref(), Some(Marca::Nota { .. }))).count(), 1);
        assert_eq!(texto_puro(&trechos.into_iter().cloned().collect::<Vec<_>>()).trim(), "Texto fim. †");
    }

    #[test]
    fn alltt_mantem_linhas_e_espacos_com_comandos() {
        let tex = "\\documentclass{article}\n\\usepackage{alltt}\n\\begin{document}\n\\begin{alltt}\nse x:\n  \\textbf{faz} y\n\\end{alltt}\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos, ["se\u{a0}x:", "\u{a0}\u{a0}faz\u{a0}y"]);
        let trechos: Vec<_> = d.blocos[1].conteudo.textos().into_iter().flatten().collect();
        assert!(trechos.iter().all(|t| t.estilo & CODIGO != 0) && trechos.iter().any(|t| t.texto == "faz" && t.estilo & NEGRITO != 0), "{trechos:?}");
    }

    #[test]
    fn entradas_de_glossario_e_glsunset() {
        let tex = "\\documentclass{article}\n\\usepackage{glossaries}\n\\newglossaryentry{latex}{name={LaTeX}, description={sistema de composição}, symbol={\\ensuremath{\\lambda}}}\n\\newacronym{ufpe}{UFPE}{Universidade Federal de Pernambuco}\n\\begin{document}\n\\gls{latex}, \\gls{latex}: \\glsdesc{latex}. \\glsunset{ufpe}\\gls{ufpe}.\n\\printacronyms\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos[0], "LaTeX, LaTeX: sistema de composição. UFPE.");
        // A lista de siglas não leva a entrada de glossário.
        assert!(textos.iter().any(|t| t.starts_with("UFPE")) && !textos[1..].iter().any(|t| t.contains("LaTeX")), "{textos:?}");
    }

    #[test]
    fn printglossary_lista_as_entradas() {
        let tex = "\\documentclass{article}\n\\usepackage{glossaries}\n\\makeglossaries\n\\newglossaryentry{rust}{name={Rust}, description={linguagem de programação}}\n\\newglossaryentry{api}{name={API}, description={interface de programação}}\n\\newacronym{ia}{IA}{inteligência artificial}\n\\begin{document}\n\\gls{rust}.\n\\printglossary\n\\printglossary[type=\\acronymtype]\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        let g = textos.iter().position(|t| t == "Glossário").unwrap();
        assert!(textos[g + 1].starts_with("API") && textos[g + 2].starts_with("Rust") && textos[g + 2].contains("linguagem"), "{textos:?}");
        let s = textos.iter().position(|t| t == "Siglas").unwrap();
        assert!(textos[s + 1].starts_with("IA") && textos.len() == s + 2, "{textos:?}");
    }

    #[test]
    fn recuo_suspenso_do_hangindent_e_do_hangpara() {
        let tex = "\\documentclass{article}\n\\begin{document}\n\\hangindent=1cm SILVA, A. Livro.\n\n\\hangpara{2cm}{1}SOUZA, B. Outro.\n\n\\noindent Normal.\n\\end{document}\n";
        let d = ler(tex);
        let textos: Vec<String> = d.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).collect();
        assert_eq!(textos, ["SILVA, A. Livro.", "SOUZA, B. Outro.", "Normal."]);
        let cm = 72.0 / 2.54;
        assert!((d.blocos[0].atrib.recuo_esq - cm).abs() < 0.5 && (d.blocos[0].atrib.primeira + cm).abs() < 0.5, "{:?}", d.blocos[0].atrib);
        assert!((d.blocos[1].atrib.recuo_esq - 2.0 * cm).abs() < 0.5);
        assert_eq!(d.blocos[2].atrib.recuo_esq, 0.0);
        let d = ler("\\documentclass{article}\n\\begin{document}\n\\begin{hangparas}{1cm}{1}\nUm.\n\nDois.\n\\end{hangparas}\nFora.\n\\end{document}\n");
        let recuos: Vec<f32> = d.blocos.iter().map(|b| b.atrib.recuo_esq).collect();
        assert!(recuos[0] > 20.0 && recuos[1] > 20.0 && recuos[2] == 0.0, "{recuos:?}");
    }

    #[test]
    fn testes_do_xstring() {
        let tex = "\\documentclass{article}\n\\usepackage{xstring}\n\\newcommand{\\tipo}[1]{\\IfSubStr{#1}{.pdf}{documento}{outro}}\n\\begin{document}\n\\tipo{a.pdf} \\tipo{b.png} \\IfStrEq{x}{x}{igual}{diferente} \\IfBeginWith{abc}{ab}{sim}{nao} \\StrBefore{nome@site}{@} \\StrBehind{nome@site}{@}\n\\end{document}\n";
        let d = ler(tex);
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "documento outro igual sim nome site");
    }

    #[test]
    fn datas_e_alfabetos_do_babel() {
        let l = ler_com_avisos("\\documentclass{article}\n\\usepackage[greek,brazil]{babel}\n\\begin{document}\n\\datebrazil\\captionsbrazil Palavra \\textgreek{λόγος}.\n\\end{document}\n");
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.trim(), "Palavra λόγος.");
        assert!(!l.avisos.iter().any(|a| a.nome.contains("date") || a.nome.contains("textgreek")), "{:?}", l.avisos);
    }

    #[test]
    fn tabulary_vira_tabularx() {
        let d = ler("\\documentclass{article}\n\\usepackage{tabulary}\n\\begin{document}\n\\begin{tabulary}{\\linewidth}{|L|C|R|}\n\\hline\nTexto longo & meio & 10 \\\\\n\\hline\n\\end{tabulary}\n\\end{document}\n");
        let b = d.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Tabela { .. })).expect("tabela");
        assert!(b.latex.starts_with("|X|c|r|"), "{}", b.latex);
    }

    #[test]
    fn caixas_guardadas() {
        let d = ler("\\documentclass{article}\n\\newsavebox{\\logo}\n\\sbox{\\logo}{\\textbf{ACME}}\n\\begin{document}\n\\begin{lrbox}{\\outra}\nX\n\\end{lrbox}\n\\usebox{\\logo} e \\usebox{\\logo}, \\usebox{\\outra}.\n\\end{document}\n");
        let t: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.trim(), "ACME e ACME, X.");
    }

    #[test]
    fn molduras_do_fancybox_e_cores_do_soul() {
        let l = ler_com_avisos("\\documentclass{article}\n\\usepackage{fancybox,soul}\n\\setulcolor{red}\n\\begin{document}\nVer \\shadowbox{A} e \\ovalbox{B}.\n\\end{document}\n");
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "Ver A e B.");
        assert!(!l.avisos.iter().any(|a| a.nome.contains("box") || a.nome.contains("color")), "{:?}", l.avisos);
    }

    #[test]
    fn includepdf_vira_pagina_com_o_pdf() {
        let d = ler("\\documentclass{article}\n\\usepackage{pdfpages}\n\\begin{document}\nTexto.\n\\includepdf[pages=-]{anexo.pdf}\n\\end{document}\n");
        let img = d.blocos.iter().find_map(|b| match &b.conteudo {
            Conteudo::Imagem { origem, .. } => Some(origem.clone()),
            _ => None,
        });
        assert_eq!(img.as_deref(), Some("anexo.pdf"), "{:?}", d.blocos.iter().map(|b| &b.conteudo).collect::<Vec<_>>());
    }

    #[test]
    fn newgeometry_aceito_sem_efeito() {
        let l = ler_com_avisos("\\documentclass{article}\n\\usepackage{geometry}\n\\begin{document}\n\\newgeometry{margin=1cm}\nLargo \\textborn{} 1900.\n\\restoregeometry\nFim.\n\\end{document}\n");
        // Os vazios são as quebras de página do `\\newgeometry` e do `\\restoregeometry`.
        let textos: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect()).filter(|t: &String| !t.is_empty()).collect();
        assert_eq!(textos, ["Largo * 1900.", "Fim."]);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn acentos_letras_e_codigos_de_caractere() {
        let corpo = r#"A\u{a}\v{c}\H{o}\r{a}\k{e}\={o}\.z\d{o}\b{o}\t{oo}\v z B\i\j\SS\dh\th\ng\DJ C\slash D\char"41 \char65\char'101 E\symbol{66}\unichar{"263A}F"#;
        let l = ler_com_avisos(&format!("\\documentclass{{article}}\n\\begin{{document}}\n{corpo}\n\\end{{document}}\n"));
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.trim(), "Aăčőåęōżo\u{323}o\u{331}o\u{361}ož BıȷSSðþŋĐC/DAAAEB☺F");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn reguas_e_deslocamentos_nao_vazam() {
        let corpo = r"A\rule[2pt]{0pt}{1pt}B\raisebox{0pt}[\height][\depth]{c}D\lower2pt\hbox{e}F\leftskip=1cm G\rightskip 0pt H\vrule I\moveright 3pt\hbox{j}K";
        let l = ler_com_avisos(&format!("\\documentclass{{article}}\n\\begin{{document}}\n{corpo}\n\n\\hrule height 1pt L\n\\end{{document}}\n"));
        let t: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect::<String>().split_whitespace().collect()).collect();
        assert_eq!(t, ["ABcDeFGHIjK", "", "L"]);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn soul_csquotes_relsize_e_comment() {
        let corpo = r"A\ul{b}C\so{d}E\caps{f}G\fcolorbox{red}{yellow}{h}I\colorbox{yellow}{j}K\mkbibquote{l}M\foreignquote{english}{n}O\relsize{2}P{\larger q}R\textsmaller{s}T";
        let tex = format!("\\documentclass{{article}}\n\\usepackage{{soul,csquotes,relsize,comment,xcolor}}\n\\begin{{document}}\n{corpo}\n\\begin{{comment}}\nsegredo\n\\end{{comment}}\n\\begin{{sloppypar}}U\\end{{sloppypar}}\n\\end{{document}}\n");
        let l = ler_com_avisos(&tex);
        let trechos: Vec<&Trecho> = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().collect();
        let t: String = trechos.iter().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<String>(), "AbCdEFGhIjK“l”M“n”OPqRsTU");
        assert!(trechos.iter().any(|t| t.texto == "h" && t.fmt.realce != 0), "{trechos:?}");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn ganchos_do_documento() {
        let tex = "\\documentclass{article}\n\\AtBeginDocument{\\newcommand{\\x}{X}}\n\\AtEndDocument{fim}\n\\begin{document}\nA\\x B\\AtBeginDocument{c}D\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<String>(), "AXBcD");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn porcento_no_url_e_supertabular() {
        let tex = "\\documentclass{article}\n\\usepackage{hyperref,supertabular}\n\\begin{document}\nA\\url{http://x.com/a%20b}B\\href{http://y.org/%7Ec}{d}E % comentário\n\n\\begin{supertabular}{ll}\na & b \\\\\nc & d \\\\\n\\end{supertabular}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos[0].conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.trim(), "Ahttp://x.com/a%20bBdE");
        assert!(l.documento.blocos.iter().any(|b| matches!(&b.conteudo, Conteudo::Tabela { linhas, .. } if linhas.len() == 2)));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn scalebox_verse_e_colunas_sem_sobras() {
        let tex = "\\documentclass{article}\n\\usepackage{graphicx,multicol,lscape}\n\\begin{document}\nA\\scalebox{1}[2]{k}L\\detokenize{e_f}G\\columnbreak H\n\\begin{verse}\num\\\\\ndois\\\\!\n\\end{verse}\n\\begin{landscape}\nP\n\\end{landscape}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect::<String>()).filter(|t| !t.is_empty()).collect();
        assert_eq!(t, ["AkLe_fG H", "um\u{2028}dois", "P"]);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn list_trivlist_e_paracol() {
        let tex = "\\documentclass{article}\n\\usepackage{paracol}\n\\begin{document}\n\\begin{list}{--}{\\setlength{\\leftmargin}{1cm}}\n\\item x\n\\item y\n\\end{list}\n\\begin{trivlist}\\item z\\end{trivlist}\n\\begin{paracol}{2}\nP\\switchcolumn Q\n\\end{paracol}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect::<String>().trim().to_string()).filter(|t| !t.is_empty()).collect();
        assert_eq!(t, ["x", "y", "z", "P", "Q"]);
        assert_eq!(l.documento.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::Item { ordenado: false, .. })).count(), 2);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn condicionais_do_tex_e_do_ifthen() {
        let tex = "\\documentclass{article}\n\\usepackage{ifthen}\n\\newcommand{\\foo}{}\n\\begin{document}\nA\\ifdefined\\foo S\\else N\\fi B\\ifdefined\\nada S\\else N\\fi C\\ifcsname foo\\endcsname S\\else N\\fi D\\ifmmode M\\else T\\fi E\\ifthenelse{\\isodd{3}}{I}{P}F\\ifthenelse{1>2 \\and 2>1}{X}{Y}G\\ifthenelse{\\not 1=2 \\or 3<2}{V}{W}H\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<String>(), "ASBNCSDTEIFYGVH");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn xstring_corta_e_troca() {
        let tex = "\\documentclass{article}\n\\usepackage{xstring}\n\\begin{document}\nA\\StrLen{abc}B\\StrLeft{abcd}{2}C\\StrRight{abcd}{1}D\\StrMid{abcde}{2}{3}E\\StrSubstitute{aXa}{X}{Y}F\\StrDel{a-b-c}{-}G\\StrChar{xyz}{2}H\\StrCount{banana}{a}I\\StrGobbleLeft{abc}{1}J\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.trim(), "A3BabCdDbcEaYaFabcGyH3IbcJ");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn excludecomment_e_caixas_com_opcoes() {
        let tex = "\\documentclass{article}\n\\usepackage{comment,graphicx}\n\\excludecomment{oculto}\n\\includecomment{visivel}\n\\begin{document}\nA\\framebox[3cm][c]{f}G\\makebox[2cm]{h}I\\reflectbox{j}K\n\\begin{oculto}\nsegredo\n\\end{oculto}\n\\begin{visivel}\ny\n\\end{visivel}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().flatten().map(|t| t.texto.as_str()).collect::<String>().trim().to_string()).filter(|t| !t.is_empty()).collect();
        assert_eq!(t, ["AfGhIjK", "y"]);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn foreach_e_forcsvlist_repetem_o_corpo() {
        let tex = "\\documentclass{article}\n\\usepackage{pgffor,etoolbox}\n\\begin{document}\nA\\foreach \\x in {1,2,3}{[\\x]}B\\foreach \\n in {2,4,...,8}{\\n.}C\\forcsvlist{\\textbf}{x,y}D\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.trim(), "A[1][2][3]B2.4.6.8.CxyD");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn languagename_e_iflanguage() {
        let tex = "\\documentclass{article}\n\\usepackage[english,brazilian]{babel}\n\\begin{document}\nA\\languagename{} B\\iflanguage{brazilian}{S}{N}C\\selectlanguage{english}D\\iflanguage{brazilian}{S}{N}E\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<String>(), "AbrazilianBSCDNE");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn subfigure_antigo_e_newlistof() {
        let tex = "\\documentclass{article}\n\\usepackage{subfigure,graphicx,tocloft}\n\\newlistof{quadros}{loq}{Lista de Quadros}\n\\begin{document}\nA\\newlistof{x}{y}{Z}B\n\\begin{figure}\n\\subfigure[Um]{\\includegraphics{a.png}}\n\\subfigure[Dois]{\\includegraphics{b.png}}\n\\caption{Duas}\n\\end{figure}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert!(t.starts_with("AB"), "{t}");
        assert_eq!(l.documento.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::Imagem { .. })).count(), 2);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn testes_com_argumentos_dentro_de_if_e_lacos_grandes() {
        let tex = "\\documentclass{article}\n\\usepackage[brazilian]{babel}\n\\usepackage{etoolbox,xstring,pgffor}\n\\begin{document}\nA\\iftrue B\\iflanguage{brazilian}{C}{D}\\ifdefempty{\\x}{E}{F}\\else G\\fi H\\StrSubstitute{ab}{}{X}I\\foreach \\n in {-9223372036854775808,...,9223372036854775807}{}J\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<String>(), "ABCEHabIJ");
    }

    #[test]
    fn medidas_da_pagina_no_texto_nao_vazam() {
        let corpo = "A\\topmargin=0pt B\\setlength{\\columnsep}{1cm}C\\pdfpagewidth=210mm D\\hoffset=0pt E\\raggedcolumns F\\evensidemargin 0pt G\\columnseprule=0.4pt H\\setlength\\tabcolsep{4pt}I";
        let l = ler_com_avisos(&format!("\\documentclass{{article}}\n\\begin{{document}}\n{corpo}\n\\end{{document}}\n"));
        let t: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(t.split_whitespace().collect::<String>(), "ABCDEFGHI");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn tcc_na_abntex2() {
        let tex = "\\documentclass[12pt,a4paper,section=TITLE,brazil]{abntex2}\n\\usepackage{fancyhdr}\n\\usepackage[alf]{abntex2cite}\n\\fancyhf{}\n\\fancyhead[R]{\\fontsize{10}{12}\\selectfont\\thepage}\n\\begin{filecontents*}{x.bib}\n@misc{edp2024, author={EDP}, title={Mapa}, year={2024}}\n@article{ab, author={Oliveira, Ana and Ferreira, Bia}, title={T}, year={2022}}\n\\end{filecontents*}\n\\begin{document}\n\\pagenumbering{arabic}\n\\pagestyle{fancy}\n{\\fontsize{12}{14}\\selectfont \\textbf{TÍTULO}}\n\n\\section{Introdução}\nVer a Figura \\ref{fig:a} e \\citeauthor{ab} (\\citeyear{ab}).\\\\\nOutra linha.\n\\begin{figure}[h]\n\\centering\n\\caption{Mapa}\n\\includegraphics[width=1\\linewidth]{mapa.png}\n\\small{Fonte: \\citeauthor{edp2024}, \\citeyear{edp2024}.}\n\\label{fig:a}\n\\end{figure}\n\\begin{table}[!htpb]\n\\renewcommand{\\arraystretch}{1.5}\n\\begin{tabular}{cc}\n\\hline\na & b \\\\ \\hline\n\\end{tabular}\n\\end{table}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let d = &l.documento;
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        // O `\ref` leva à figura do `\label`.
        let figura = d.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Imagem { .. })).unwrap().id;
        let links: Vec<_> = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().filter_map(|t| t.link.clone()).collect();
        assert!(links.contains(&format!("#bloco:{figura}")), "{links:?}");
        assert!((d.pagina.margem_esq - 85.04).abs() < 0.1 && (d.pagina.margem_dir - 56.69).abs() < 0.1);
        assert_eq!(d.extras.cabecalho.direita, "{pagina}");
        assert!(d.extras.rodape.vazia());
        let textos: Vec<String> = d.blocos.iter().map(|b| match &b.conteudo {
            Conteudo::Paragrafo { texto } | Conteudo::Titulo { texto, .. } => texto_puro(texto),
            Conteudo::Imagem { origem, .. } => format!("[{origem}]"),
            Conteudo::Tabela { linhas, .. } => format!("tabela {}", linhas.len()),
            _ => String::new(),
        }).collect();
        assert_eq!(textos, ["TÍTULO", "INTRODUÇÃO", "Ver a Figura 1 e OLIVEIRA; FERREIRA (2022).\u{2028}Outra linha.", "Mapa", "[mapa.png]", "Fonte: EDP, 2024.", "tabela 1"]);
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!() };
        assert_eq!(texto[0].fmt.tamanho, 12.0);
        // O `\caption` antes da imagem é a legenda numerada em cima ("Figura 1 – Mapa").
        assert_eq!((d.blocos[3].atrib.legenda, d.blocos[3].atrib.alinhamento), (1, Alinhamento::Centro));
        let Conteudo::Imagem { largura, ref legenda, .. } = d.blocos[4].conteudo else { panic!() };
        assert!((largura - d.pagina.largura_util()).abs() < 0.1 && legenda.is_empty());
        // `\arraystretch` 1.5 estica as linhas da tabela.
        assert!((d.blocos[6].atrib.entrelinha - 1.725).abs() < 0.001);
    }

    #[test]
    fn classe_local_com_ambientes_setters_e_listas_com_rotulo() {
        let cls = "\\NeedsTeXFormat{LaTeX2e}\n\\ProvidesClass{minha}\n\\LoadClass{article}\n\\RequirePackage{util}\n\\ifPDFTeX\\def\\motor{pdf}\\else\\def\\motor{lua}\\fi\n\\global\\let\\@nota\\@empty\n\\newcommand{\\nota}[1]{\\def\\@nota{#1}}\n\\newenvironment{norma}[1]{\\textbf{#1}\\par\\ifx\\@nota\\@empty\\else Nota: \\@nota\\fi}{Fim.}\n\\newlist{artigo}{enumerate}{2}\n\\setlist[artigo,1]{resume,label=\\textbf{Art. \\arabic*º}}\n";
        let sty = "\\newenvironmentx{aviso}[2][1=Atenção,2=x]{\\textbf{#1} }{}";
        let tex = "\\documentclass{minha}\n\\begin{document}\n\\nota{lida}\n\\begin{norma}{Título}\nCorpo.\n\\end{norma}\n\\begin{aviso}Cuidado.\\end{aviso}\n\\begin{artigo}\\item Um.\\end{artigo}\nMeio.\n\\begin{artigo}\\item Dois.\\end{artigo}\n\\end{document}\n";
        let arquivos = |n: &str| match n {
            "minha.cls" => Some(cls.as_bytes().to_vec()),
            "util.sty" => Some(sty.as_bytes().to_vec()),
            _ => None,
        };
        let l = ler_projeto(tex, &arquivos);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos.iter().map(|a| a.descricao()).collect::<Vec<_>>());
        let textos: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().map(|t| texto_puro(t)).collect::<Vec<_>>().join("|")).collect();
        assert_eq!(textos[..2], ["Título", "Nota: lida Corpo. Fim. Atenção Cuidado."]);
        let marcas = featherdocs_core::paginacao::marcadores(&l.documento.blocos, &[]).into_iter().flatten().collect::<Vec<_>>();
        assert_eq!(marcas, ["Art. 1º", "Art. 2º"]);
    }

    #[test]
    fn scale_da_letra_sem_serifa_diminui_a_letra_e_nao_a_entrelinha() {
        let c = Classe::do_preambulo("\\documentclass[11pt]{article}\\usepackage[scale=0.88]{tgheros}\\renewcommand*\\familydefault{\\sfdefault}");
        assert_eq!(c.escala, 0.88);
        assert!((c.entrelinha() * 0.88 - Classe::do_preambulo("\\documentclass[11pt]{article}").entrelinha()).abs() < 1e-4);
        // Com a letra romana de padrão o `scale` não mexe no texto.
        assert_eq!(Classe::do_preambulo("\\usepackage[scale=0.88]{tgheros}").escala, 1.0);
        assert_eq!(Classe::do_preambulo("\\setmainfont[Scale = .9,]{TeX Gyre Heros}").escala, 0.9);
    }

    #[test]
    fn lipsum_tem_o_tamanho_do_pacote() {
        // Os parágrafos 1 e 2 do pacote têm 867 e 550 letras; o nosso fica a menos de uma palavra disso.
        for (n, t) in [(1, 867), (2, 550), (151, 867)] {
            let p = lipsum(n);
            assert!(p.len() <= t + 1 && p.len() + 16 > t && p.ends_with('.'), "{n}: {} {p}", p.len());
        }
    }

    #[test]
    fn etoolbox_ifthen_lipsum_e_atribuicoes_do_tex() {
        let cls = "\\LoadClass{article}\n\\RequirePackage{etoolbox}\n\\newcommand{\\lista}{}\n\\newcommandx*\\membro[2][2=sim,usedefault]{\\ifthenelse{\\equal{#2}{sim}}{\\ifdefempty{\\lista}{\\eappto\\lista{#1}}{\\eappto\\lista{, #1}}\\csdef{todos}{\\lista}}{}}\n\\newcommand{\\fim}{\\ifthenelse{\\equal{\\lista}{}}{Ninguém.}{Presentes: \\csuse{todos}.}}\n\\parskip=0.3\\baselineskip \\advance\\parskip by 0pt plus 2pt\n\\hbadness=10000\n";
        let tex = "\\documentclass{ata}\n\\title{Ata}\n\\begin{document}\n\\membro{Ana}\\membro{Bia}[nao]\\membro{Caio}\n\\fim\n\n\\textsc{Ata} e \\censor{X}.\n\n\\lipsum[2]\n\\end{document}\n";
        let arquivos = |n: &str| (n == "ata.cls").then(|| cls.as_bytes().to_vec());
        let l = ler_projeto(tex, &arquivos);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos.iter().map(|a| a.descricao()).collect::<Vec<_>>());
        let textos: Vec<String> = l.documento.blocos.iter().map(|b| b.conteudo.textos().into_iter().map(|t| texto_puro(t)).collect::<Vec<_>>().join("|")).collect();
        assert_eq!(textos[0], "Presentes: Ana, Caio.");
        assert_eq!(textos[1], "ATA e X.");
        assert!(textos[2].starts_with("Nulla facilisi."), "{}", textos[2]);
        let versalete: Vec<f32> = l.documento.blocos[1].conteudo.textos()[0].iter().take(2).map(|t| t.fmt.tamanho).collect();
        assert!(versalete[0] == 0.0 || versalete[0] > versalete[1], "{versalete:?}");
        // Como na ata do IFSC: os membros entram no preâmbulo e a lista sai no fim do texto.
        let tex = "\\documentclass{ata}\n\\membro{Ana}\n\\membro{Caio}\n\\begin{document}\n\\fim\n\\end{document}\n";
        let l = ler_projeto(tex, &arquivos);
        let texto: String = l.documento.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert_eq!(texto.trim(), "Presentes: Ana, Caio.");
    }

    #[test]
    fn parindent_recua_o_paragrafo_novo_e_nao_o_do_titulo() {
        let d = ler("\\documentclass[11pt]{article}\n\\begin{document}\n\\section{A}\nPrimeiro.\n\nSegundo.\n\\[x\\]\nem que x.\n\n\\noindent Sem.\n\\end{document}\n");
        let recuos: Vec<f32> = d.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::Paragrafo { .. })).map(|b| b.atrib.primeira).collect();
        assert_eq!(recuos, [0.0, 17.0, 0.0, 0.0]);
        let d = ler("\\documentclass{article}\\usepackage{parskip}\\begin{document}\nUm.\n\nDois.\n\\end{document}");
        assert!(d.blocos.iter().all(|b| b.atrib.primeira == 0.0));
    }

    #[test]
    fn appendix_numera_em_letras_e_o_ref_acompanha() {
        let d = ler(r"\documentclass{article}
\begin{document}
\section{Um}
\section{Dois}
Veja o \ref{ap}.
\appendix
\section{Memória}\label{ap}
\subsection{Parte}
\end{document}");
        let n: Vec<String> = featherdocs_core::paginacao::numeros_dos_titulos(&d.blocos, d.estilos.numeracao, "").into_iter().flatten().collect();
        assert_eq!(n, ["1", "2", "A", "A.1"]);
        let texto: String = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().map(|t| t.texto.as_str()).collect();
        assert!(texto.contains("Veja o A."), "{texto}");
    }

    #[test]
    fn hyperref_pinta_os_links_e_fancyhdr_poe_o_fio() {
        let d = ler(r"\documentclass{article}
\usepackage{hyperref}
\hypersetup{colorlinks=true,linkcolor=NavyBlue,urlcolor=Maroon}
\usepackage{fancyhdr}
\pagestyle{fancy}
\fancyhead[L]{Topo}
\begin{document}
\section{A}\label{a}
Ver \ref{a} e \href{https://x.y}{site}.
\end{document}");
        let cores: Vec<u32> = d.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().filter(|t| t.link.is_some()).map(|t| t.fmt.cor).collect();
        assert_eq!(cores, [0x0F75FFFF, 0xAD0000FF]);
        let x = &d.extras;
        assert_eq!((x.cabecalho.esquerda.as_str(), x.cabecalho.fio, x.rodape.fio, x.cabecalho.cor), ("Topo", 0.4, 0.0, 0x000000FF));
    }

    #[test]
    fn fancypagestyle_com_logo_tamanho_e_primeira_pagina() {
        // Um PNG de 200 × 20 pixels (só o cabeçalho: o leitor mede por ele).
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
        png.extend(b"IHDR");
        png.extend([0, 0, 0, 200, 0, 0, 0, 20, 8, 2, 0, 0, 0, 0, 0, 0, 0]);
        let fonte = r"\documentclass[11pt]{article}
\usepackage{fancyhdr}
\newcommand{\setor}[1]{\def\nomesetor{#1}}
\newcommand{\mostrasetor}{\nomesetor}
\pgfdeclareimage[width=1.27\linewidth]{logo}{logo}
\fancypagestyle{primeira}{\fancyhf{}\renewcommand{\headrulewidth}{0pt}\fancyhead[C]{\pgfuseimage{logo}}\fancyfoot[R]{\begin{footnotesize}página \thepage~de \pageref{LastPage}\end{footnotesize}}}
\fancypagestyle{seguintes}{\fancyhf{}\fancyhead[R]{\begin{tiny}\mostrasetor\end{tiny}}}
\fancypagestyle{seguintes}{\fancyfoot[L]{IFSC}}
\pagestyle{seguintes}
\AtBeginDocument{\thispagestyle{primeira}}
\setor{Colegiado}
\begin{document}
Texto.
\end{document}";
        let x = ler_projeto(fonte, &|n| (n == "logo.png").then(|| png.clone())).documento.extras;
        assert_eq!((x.cabecalho.direita.as_str(), x.cabecalho.tamanho, x.rodape.esquerda.as_str()), ("Colegiado", 6.0, "IFSC"));
        let p = &x.cabecalho_primeira;
        assert!(x.primeira_diferente && p.imagem.starts_with("data:image/png"));
        // 1,27 × 360 pt: o `\linewidth` da classe de 11 pt no preâmbulo.
        assert!((p.imagem_largura - 457.2).abs() < 0.01 && (p.imagem_altura - 45.72).abs() < 0.01, "{p:?}");
        assert_eq!((x.rodape_primeira.direita.as_str(), x.rodape_primeira.tamanho), ("página {pagina}\u{a0}de {total}", 9.0));
    }

    #[test]
    fn vfill_e_clearpage_da_capa() {
        let d = ler(r"\documentclass{article}
\begin{document}
\begin{titlepage}
\begin{center}{\Huge Título\par}\vfill\end{center}
\begin{flushright}{Autor\par}\vfill\end{flushright}
\begin{center}{Data\par}\end{center}
\end{titlepage}
\clearpage
\tableofcontents
\clearpage
Texto.
\end{document}");
        let resumo: Vec<(bool, &str)> = d
            .blocos
            .iter()
            .map(|b| match &b.conteudo {
                Conteudo::QuebraDePagina => (b.atrib.encher, "quebra"),
                Conteudo::Sumario { .. } => (b.atrib.encher, "sumário"),
                c => (b.atrib.encher, c.textos().into_iter().flatten().map(|t| t.texto.as_str()).next().unwrap_or("")),
            })
            .collect();
        // Uma quebra só depois da capa (o `\clearpage` numa página nova não faz nada).
        assert_eq!(resumo, [(false, "Título"), (true, "Autor"), (true, "Data"), (false, "quebra"), (false, "sumário"), (false, "quebra"), (false, "Texto.")]);
        let x = &d.extras;
        assert!(x.primeira_diferente && x.rodape_primeira.vazia(), "a capa sai sem rodapé");
    }

    #[test]
    fn printbibliography_com_titulo_e_palavra_chave() {
        let bib = b"@book{a, author={Silva, Ana}, title={A}, year={2020}, keywords={basica}}\n@book{b, author={Lima, Rui}, title={B}, year={2021}, keywords={complementar}}";
        let fonte = r"\documentclass{article}
\usepackage{biblatex}
\addbibresource{r.bib}
\begin{document}
\section{Ementa}
Texto.
\nocite{*}
\printbibliography[heading=bibintoc,keyword={basica},title={Bibliografia básica}]
\printbibliography[keyword=complementar,title={Bibliografia complementar}]
\section{Depois}
\end{document}";
        let d = ler_projeto(fonte, &|n| (n == "r.bib").then(|| bib.to_vec())).documento;
        let resumo: Vec<(String, bool, &str)> = d
            .blocos
            .iter()
            .map(|b| match &b.conteudo {
                Conteudo::Titulo { texto, .. } => (texto_puro(texto), b.atrib.sem_numero, ""),
                Conteudo::Bibliografia { todas: true } => ("lista".to_string(), false, b.latex.as_str()),
                _ => (String::new(), false, ""),
            })
            .filter(|r| !r.0.is_empty())
            .collect();
        let esperado = [("Ementa", false, ""), ("Bibliografia básica", true, ""), ("lista", false, "keyword=basica"), ("Bibliografia complementar", true, ""), ("lista", false, "keyword=complementar"), ("Depois", false, "")];
        assert_eq!(resumo, esperado.map(|(t, e, l)| (t.to_string(), e, l)));
        assert_eq!(d.bibliografia.fontes.iter().map(|f| f.palavras.as_str()).collect::<Vec<_>>(), ["basica", "complementar"]);
    }

    #[test]
    fn espacos_de_listas_e_center_como_no_latex() {
        let d = ler(r"\documentclass[11pt]{article}
\begin{document}
\begin{center}
{\Large\textbf{Título}}\\[1ex]
Data
\end{center}
\vspace{2ex}\par\noindent\textbf{Informes}\par
\begin{enumerate}
\item Um.
\begin{itemize}\item A.\item B.\end{itemize}
Continua.
\item Dois.
\end{enumerate}
\vspace{2ex}\par Depois.
\end{document}");
        let classe = Classe::do_preambulo("\\documentclass[11pt]{article}");
        let ex2 = dimensao("2ex", classe).unwrap();
        let b = |texto: &str| d.blocos.iter().find(|b| b.conteudo.textos().into_iter().flatten().any(|t| t.texto.contains(texto))).unwrap_or_else(|| panic!("{texto}: {:?}", d.blocos)).atrib;
        let perto = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 0.01);
        // O `center` (topsep 9 + partopsep 3) soma ao `\vspace` de depois; o `\\[1ex]` vale para a linha seguinte.
        assert!(perto(b("Informes").antes, 12.0 + ex2), "{:?}", b("Informes"));
        assert!(b("Data").antes.is_some_and(|a| a > 3.0));
        // A lista depois de `\par`: topsep + partopsep. Entre itens de fora 9, de dentro 4; o item depois do
        // parágrafo que continua o anterior também tem o vão.
        assert!(perto(b("Um.").antes, 12.0) && perto(b("A.").depois, 4.0) && perto(b("Dois.").antes, 9.0));
        assert!(perto(b("Depois.").antes, 12.0 + ex2), "{:?}", b("Depois."));
        // Recuo do texto: 2,5em e mais 2,2em (o FeatherDocs já põe 18 pt por nível).
        let em = 10.95;
        assert!((b("Um.").recuo_esq - (2.5 * em - 18.0)).abs() < 0.01 && (b("A.").recuo_esq - (4.7 * em - 36.0)).abs() < 0.01);
        assert!((b("Continua.").recuo_esq - 2.5 * em).abs() < 0.01);
        assert_eq!(b("Depois.").alinhamento, Alinhamento::Justificado);
    }

    #[test]
    fn date_troca_a_data_da_classe_e_chave_escapada_nao_abre_grupo() {
        let cls = br"\def\@date{\today}\newcommand{\mostradata}{\@date}";
        let fonte = r"\documentclass{local}
\date{03 de dezembro de 2019}
\begin{document}
\mostradata
\end{document}";
        let d = ler_projeto(fonte, &|n| (n == "local.cls").then(|| cls.to_vec())).documento;
        assert_eq!(texto_puro(d.blocos[0].conteudo.textos()[0]), "03 de dezembro de 2019");
        // O `literate={\}}{…}` do listings e o `\RaggedRight` de uma coluna: dentro de grupo.
        assert!(!fora_de_grupo(r"\lstset{literate={\}}{x}1}\newcolumntype{L}{>{\RaggedRight}p{1cm}}", "\\RaggedRight"));
        assert!(fora_de_grupo(r"\lstset{literate={\}}{x}1}\RaggedRight", "\\RaggedRight"));
    }

    #[test]
    fn estilos_do_memoir_viram_cabecalho_e_rodape() {
        let x = ler(r"\documentclass{memoir}
\makepagestyle{plain}
\makeoddfoot{plain}{}{\thepage}{}
\makeoddhead{headings}{}{Topo}{}
\makeoddfoot{headings}{}{\thepage}{}
\begin{document}
Texto.
\end{document}")
        .extras;
        assert_eq!((x.cabecalho.centro.as_str(), x.cabecalho.fio, x.rodape.centro.as_str()), ("Topo", 0.0, "{pagina}"));
    }

    #[test]
    fn legenda_curta_valor_do_contador_e_specialcomment() {
        let tex = "\\documentclass{article}\n\\usepackage{xcolor,comment}\n\\specialcomment{nota}{\\begin{center}}{\\end{center}}\n\\newcounter{c}\\setcounter{c}{4}\n\\begin{document}\n\\begin{figure}\\includegraphics{a.png}\\caption[Curta]{Longa legenda}\\end{figure}\n\nV=\\the\\value{c}.\\pagecolor{yellow}\\nopagecolor\n\n\\begin{nota}Oi\\end{nota}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let texto = |c: &Conteudo| match c {
            Conteudo::Paragrafo { texto } => texto.iter().map(|t| t.texto.as_str()).collect::<String>(),
            Conteudo::Imagem { legenda, .. } => legenda.iter().map(|t| t.texto.as_str()).collect(),
            _ => String::new(),
        };
        let todos: Vec<String> = l.documento.blocos.iter().map(|b| texto(&b.conteudo)).collect();
        assert!(todos.contains(&"Longa legenda".to_string()), "{todos:?}");
        assert!(todos.contains(&"V=4.".to_string()), "{todos:?}");
        let oi = l.documento.blocos.iter().find(|b| texto(&b.conteudo) == "Oi").expect("nota");
        assert_eq!(oi.atrib.alinhamento, Alinhamento::Centro);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn titulo_e_legenda_curtos_vao_para_o_sumario_e_as_listas() {
        let d = ler("\\documentclass{article}\\begin{document}\\section[Curto]{Um t\\'itulo bem longo}\\begin{figure}\\includegraphics{a.png}\\caption[Fig. \\emph{curta}]{Longa}\\end{figure}\\begin{figure}\\caption[Em cima]{Longa}\\includegraphics{b.png}\\end{figure}\\begin{table}\\caption[Tab]{Tabela longa}\\begin{tabular}{l}a\\\\\\end{tabular}\\end{table}\\subsection{Sem curto}\\end{document}");
        let curtos: Vec<&str> = d.blocos.iter().map(|b| b.curto.as_str()).filter(|c| !c.is_empty()).collect();
        assert_eq!(curtos, ["Curto", "Fig. curta", "Em cima", "Tab"]);
        assert_eq!(texto_puro(d.blocos[0].conteudo.textos()[0]), "Um título bem longo", "no texto vale o longo");
        // E volta pela exportação para LaTeX, com a língua do documento.
        let mut d = d;
        d.extras.documento.idioma = "en-US".into();
        let tex = crate::exportar::latex(&d);
        assert!(tex.contains("\\usepackage[english]{babel}"), "{tex}");
        let volta = ler(&tex);
        let curtos: Vec<&str> = volta.blocos.iter().map(|b| b.curto.as_str()).filter(|c| !c.is_empty()).collect();
        assert_eq!(curtos, ["Curto", "Fig. curta", "Em cima", "Tab"], "{tex}");
    }

    #[test]
    fn declaretheorem_do_thmtools() {
        let tex = "\\documentclass{article}\n\\usepackage{amsthm,thmtools}\n\\declaretheorem[name=Teorema]{teo}\n\\declaretheorem[sibling=teo]{lema}\n\\declaretheorem[style=remark,numbered=no]{obs}\n\\begin{document}\n\\begin{teo}A\\end{teo}\n\\begin{lema}B\\end{lema}\n\\begin{obs}C\\end{obs}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let textos: Vec<String> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo {
            Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect()),
            _ => None,
        }).collect();
        assert_eq!(textos, ["Teorema 1. A", "Lema 2. B", "Obs. C"], "{:?}", l.avisos);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn booleanos_do_ifthen_e_quebras_com_opcao() {
        let tex = "\\documentclass{article}\n\\usepackage{ifthen}\n\\newboolean{b}\\newboolean{n}\n\\setboolean{b}{true}\n\\begin{document}\n\\ifthenelse{\\boolean{b}}{S}{N}\\ifthenelse{\\boolean{n}}{S}{N}\\ifthenelse{\\lengthtest{1cm < 20pt}}{S}{N}\\ifthenelse{\\lengthtest{1in > 2cm}}{S}{N}\\nolinebreak[2]!\\nopagebreak\n\n\\pagebreak[3]\nE\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let c: Vec<&Conteudo> = l.documento.blocos.iter().map(|b| &b.conteudo).collect();
        assert!(matches!(c.as_slice(), [Conteudo::Paragrafo { texto: a }, Conteudo::QuebraDePagina, Conteudo::Paragrafo { texto: e }]
            if a.iter().map(|t| t.texto.as_str()).collect::<String>() == "SNNS!" && e[0].texto == "E"), "{c:?}");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn forloop_docsvlist_e_alinhamentos_do_ragged2e() {
        let tex = "\\documentclass{article}\n\\usepackage{forloop,etoolbox,ragged2e}\n\\newcounter{i}\n\\begin{document}\n\\forloop{i}{1}{\\value{i} < 4}{x\\arabic{i} }fim \\arabic{i}\n\n\\renewcommand*{\\do}[1]{[#1]}\\docsvlist{a,b}\n\n\\begin{raggedleft}d\\end{raggedleft}\n\\begin{Center}c\\end{Center}\n\\end{document}\n";
        let l = ler_com_avisos(tex);
        let p: Vec<(String, Alinhamento)> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo {
            Conteudo::Paragrafo { texto } => Some((texto.iter().map(|t| t.texto.as_str()).collect(), b.atrib.alinhamento)),
            _ => None,
        }).collect();
        assert_eq!(p[0].0, "x1 x2 x3 fim 4");
        assert_eq!(p[1].0, "[a][b]");
        assert_eq!((p[2].0.as_str(), p[2].1), ("d", Alinhamento::Direita));
        assert_eq!((p[3].0.as_str(), p[3].1), ("c", Alinhamento::Centro));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn paragrafo_longo_le_em_tempo_linear() {
        // Antes, cada palavra buscava o próximo comando no resto do parágrafo: 120 KB levavam segundos.
        let x = "xy ".repeat(60_000);
        let t0 = std::time::Instant::now();
        let d = ler(&format!("\\begin{{document}}{x}\\end{{document}}"));
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "{:?}", t0.elapsed());
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.len()).sum::<usize>() == x.len() - 1));
        // E cada `\includegraphics` buscava de novo os `\input`/`\lstinputlisting` no resto do texto.
        let f = "\\includegraphics{a.png}\n\n".repeat(20_000);
        let t0 = std::time::Instant::now();
        let d = ler(&format!("\\begin{{document}}{f}\\end{{document}}"));
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "{:?}", t0.elapsed());
        assert_eq!(d.blocos.iter().filter(|b| matches!(b.conteudo, Conteudo::Imagem { .. })).count(), 20_000);
        // E a exportação contava as linhas do texto inteiro a cada bloco (o mapa do modo dividido).
        let t0 = std::time::Instant::now();
        let (tex, md) = (crate::exportar::latex_com_mapa(&d), crate::exportar::markdown_com_mapa(&d));
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "{:?}", t0.elapsed());
        assert_eq!((tex.blocos.len(), md.blocos.len()), (20_000, 20_000));
        let linhas: Vec<&str> = md.texto.lines().collect();
        assert!([0, 1, 19_999].iter().all(|&k| linhas[md.blocos[k].de].contains("a.png")), "{:?}", &md.blocos[..2]);
    }

    #[test]
    fn foreach_com_varias_variaveis_e_count() {
        let d = ler("\\begin{document}\\foreach \\a/\\b in {1/x, 2/y}{(\\a-\\b)}\\foreach \\c [count=\\i] in {p,q}{ \\i:\\c}\\foreach \\a in {1,2}{\\foreach \\b in {x,y}{\\a\\b}}\\end{document}");
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>() == "(1-x)(2-y) 1:p 2:q1x1y2x2y"), "{:?}", d.blocos[0].conteudo);
    }

    #[test]
    fn makecell_quebra_dentro_da_celula() {
        let l = ler_com_avisos("\\usepackage{makecell}\\begin{document}\\begin{tabular}{cc}\\thead{A\\\\B} & \\makecell[l]{b\\\\c}\\\\ d & \\parbox{2cm}{e\\\\f}\\\\\\end{tabular}\\end{document}");
        let Conteudo::Tabela { linhas, .. } = &l.documento.blocos[0].conteudo else { panic!("{:?}", l.documento.blocos) };
        let celulas: Vec<Vec<String>> = linhas.iter().map(|r| r.iter().map(|c| c.iter().map(|t| t.texto.as_str()).collect()).collect()).collect();
        assert_eq!(celulas, [["A\u{2028}B", "b\u{2028}c"], ["d", "e\u{2028}f"]]);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn colunas_com_antes_e_depois_do_array() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{array}\\begin{document}\\begin{tabular}{>{\\bfseries}l<{ kg}>{\\centering\\arraybackslash}p{3cm}}a & b\\\\ c & \\multicolumn{1}{r}{d}\\\\\\end{tabular}\\end{document}");
        let Conteudo::Tabela { linhas, .. } = &l.documento.blocos[0].conteudo else { panic!("{:?}", l.documento.blocos) };
        let celulas: Vec<Vec<(String, bool)>> = linhas.iter().map(|r| r.iter().map(|c| (c.iter().map(|t| t.texto.as_str()).collect(), c.iter().all(|t| t.estilo & NEGRITO != 0))).collect()).collect();
        assert_eq!(celulas, [[("a kg".to_string(), true), ("b".into(), false)], [("c kg".into(), true), ("d".into(), false)]]);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn ambientes_do_setspace() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{setspace}\\begin{document}\\begin{spacing}{1.5}a\\end{spacing}\n\n\\begin{doublespace}b\\end{doublespace}\n\nc\\end{document}");
        let p: Vec<(String, f32)> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo {
            Conteudo::Paragrafo { texto } => Some((texto.iter().map(|t| t.texto.as_str()).collect(), b.atrib.entrelinha)),
            _ => None,
        }).collect();
        assert_eq!(p.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert!(p[0].1 > p[2].1 && p[1].1 > p[0].1, "{p:?}");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn testes_do_kernel_com_makeatletter() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{xcolor}\\makeatletter\\newcommand{\\f}{\\@ifstar{E}{N}}\\newcommand{\\g}{\\@ifnextchar[{O}{S}}\\newcommand{\\h}{\\@ifundefined{zz}{U}{D}\\@ifundefined{f}{U}{D}}\\newcommand{\\p}{\\@ifpackageloaded{xcolor}{P}{Q}\\@ifpackageloaded{tikz}{P}{Q}\\@ifclassloaded{article}{C}{K}}\\makeatother\\begin{document}\\f* \\f{} \\g[x] \\g{} \\h \\p \\IfFileExists{a.tex}{F}{G}\\end{document}");
        assert!(matches!(&l.documento.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>() == "E N O[x] S UD PQC F"), "{:?}", l.documento.blocos[0].conteudo);
        // Os ramos sem chaves (`\@ifstar\a\b`, o jeito mais comum), com o `*` depois deles.
        let d = ler("\\documentclass{article}\\makeatletter\\newcommand{\\f}{\\@ifstar\\fa\\fb}\\newcommand{\\fa}{E}\\newcommand{\\fb}{N}\\makeatother\\begin{document}\\f* \\f{}\\end{document}");
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>() == "E N"), "{:?}", d.blocos[0].conteudo);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn hspace_sem_corpo_tocdepth_e_nolinkurl() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{url}\\setcounter{tocdepth}{1}\\begin{document}\\tableofcontents\na\\hspace{1cm}b \\nolinkurl{x%20y} \\path{/usr/bin}\\end{document}");
        assert!(matches!(l.documento.blocos[0].conteudo, Conteudo::Sumario { niveis: 1, .. }), "{:?}", l.documento.blocos[0].conteudo);
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[1].conteudo else { panic!() };
        let t: String = texto.iter().map(|t| t.texto.as_str()).collect();
        // 1 cm no corpo de 10 pt são uns 10 espaços (sem o `10pt` na classe saíam 200).
        assert!((8..=12).contains(&t.matches('\u{a0}').count()), "{t:?}");
        assert!(t.ends_with("b x%20y /usr/bin"), "{t:?}");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn footref_repete_o_numero_da_nota() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{footmisc}\\begin{document}A\\footnote{x}. B\\footnote{y\\label{n2}}. C\\footref{n2}.\\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        let fim = texto.last().expect("texto");
        assert!(texto.iter().any(|t| t.texto == "2" && t.fmt.posicao > 0), "{texto:?}");
        assert_eq!(fim.texto, ".");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn providecommand_nao_troca_a_macro_que_existe() {
        let d = ler("\\documentclass{article}\\newcommand{\\nome}{A}\\providecommand{\\nome}{B}\\providecommand{\\outro}{C}\\begin{document}\\nome\\outro\\end{document}");
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>() == "AC"), "{:?}", d.blocos[0].conteudo);
    }

    #[test]
    fn ce_do_mhchem_vira_formula() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{mhchem}\\begin{document}A \\ce{H2O} e $\\ce{Fe^{3+}}$.\\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        let formulas: Vec<&str> = texto.iter().filter(|t| t.estilo & MATEMATICA != 0).map(|t| t.texto.as_str()).collect();
        assert_eq!(formulas, ["\\ce{H2O}", "\\ce{Fe^{3+}}"]);
        assert!(formulas.iter().all(|f| feather_math::desconhecidos(f).is_empty()));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn ifmmode_escolhe_pelo_lugar() {
        let l = ler_com_avisos("\\documentclass{article}\\newcommand{\\vet}[1]{\\ifmmode \\mathbf{#1}\\else \\textbf{#1}\\fi}\\begin{document}Texto \\vet{v} e $\\vet{u}+\\mathchoice{D}{T}{S}{s}$.\\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        assert!(texto.iter().any(|t| t.texto == "v" && t.estilo & NEGRITO != 0), "{texto:?}");
        let formula = texto.iter().find(|t| t.estilo & MATEMATICA != 0).expect("fórmula");
        assert!(feather_math::desconhecidos(&formula.texto).is_empty(), "{formula:?}");
        assert!(formula.texto.trim_start().starts_with("\\mathbf{u}"), "{formula:?}");
        let f = feather_math::compor(&formula.texto, feather_math::Modo::Linha, 10.0);
        assert_eq!(f.glifos.len(), 3, "u + T, sem os outros ramos");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn ida_e_volta_com_os_pacotes_novos() {
        // O .tex que o FeatherDocs grava de um .tex lido: compila (conferido com o pdflatex em 04/12),
        // sem comando interno do leitor, e é lido de volta sem aviso.
        let t = r"\documentclass{article}
\usepackage{amsmath,mhchem,makecell,array,setspace,forloop,etoolbox,ifthen,siunitx,thmtools,comment,url}
\newcommand{\vet}[1]{\ifmmode\mathbf{#1}\else\textbf{#1}\fi}
\declaretheorem[name=Lema]{lema}
\newboolean{b}\setboolean{b}{true}
\newcounter{i}
\specialcomment{nota}{\begin{center}}{\end{center}}
\makeatletter\newcommand{\f}{\@ifstar{E}{N}}\makeatother
\begin{document}
Texto \vet{v} e $\vet{u} + \ce{H2O}$ e \ce{Na+}. \qty{2}{\km} \numlist{1;2;3}.
\begin{tabular}{>{\bfseries}l<{ kg}c}\thead{A\\B} & \makecell{c\\d}\\ e & f\\\end{tabular}

\begin{spacing}{1.5}Esp\end{spacing}
\forloop{i}{1}{\value{i} < 3}{x\arabic{i} }\ifthenelse{\boolean{b}}{S}{N} \f* \f{}
\begin{lema}L\end{lema}
\begin{nota}Nota\end{nota}
\foreach \a/\b in {1/x,2/y}{(\a\b)} \nolinkurl{a/b} A\footnote{n\label{fn}} B\footref{fn}
\end{document}";
        let l = ler_com_avisos(t);
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        let tex = crate::exportar::latex(&l.documento);
        assert!(!tex.contains("feather") && !tex.contains("Arroba"), "{tex}");
        assert!(tex.contains("\\usepackage[version=4]{mhchem}"));
        assert!(tex.contains("\\begin{tabular}{lc}"), "a régua sem o >{{…}} que já está nas células");
        assert!(tex.contains("\\textbf{A}\\\\"), "a quebra fora do \\textbf");
        let volta = ler_com_avisos(&tex);
        assert!(volta.avisos.is_empty(), "{:?}", volta.avisos);
    }

    #[test]
    fn exportar_lista_aninhada_sem_pai_e_aspas_com_babel() {
        // Os 37 do corpus exportados e compilados com o pdflatex em 04/12: só o mt-handout falha (a imagem .tikz do original).
        let d = ler("\\documentclass{article}\\begin{document}Ele disse \\textquotedbl{}oi\\textquotedbl{}.\\begin{itemize}\\begin{itemize}\\item a \\end{itemize}\\end{itemize}\\end{document}");
        let tex = crate::exportar::latex(&d);
        assert!(tex.contains("\\item[]\n\\begin{itemize}"), "{tex}");
        assert!(tex.contains("disse \\textquotedbl{}oi\\textquotedbl{}"), "{tex}");
        let volta = ler(&tex);
        assert!(matches!(&volta.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>().contains("disse \"oi\"")));
    }

    #[test]
    fn titulo_e_autor_no_corpo() {
        // IEEE e beamer põem o `\\title`/`\\author` depois do `\\begin{document}`: o `\\maketitle` os mostra.
        let d = ler("\\documentclass{article}\\begin{document}\\title{Meu título}\\author{\\IEEEauthorblockN{Ana}\\IEEEauthorblockA{Uni}}\\date{Hoje}\\maketitle X \\end{document}");
        assert_eq!(d.meta.titulo, "Meu título");
        let textos: Vec<String> = d.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect()), _ => None }).collect();
        assert_eq!(textos[..3], ["Meu título".to_string(), "Ana\u{2028}Uni".into(), "Hoje".into()], "{textos:?}");
    }

    #[test]
    fn blindtext_vira_texto_de_enchimento() {
        let l = ler_com_avisos("\\documentclass{article}\\usepackage{blindtext}\\begin{document}\\blindtext[2]\\goodbreak

\\Blindtext[1][3]

\\blinddocument\\end{document}");
        let paragrafos = l.documento.blocos.iter().filter(|b| matches!(&b.conteudo, Conteudo::Paragrafo { texto } if texto.iter().any(|t| t.texto.starts_with("Lorem") || t.texto.len() > 100))).count();
        assert!(paragrafos >= 6, "{:?}", l.documento.blocos.len());
        assert!(l.documento.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Titulo { .. })));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn rotulo_do_item_volta_no_tex() {
        let d = ler("\\begin{document}\\begin{itemize}\\item[{\\textbf{Ex 1:}}] T \\item[a)] u \\item v \\end{itemize}\\end{document}");
        let tex = crate::exportar::latex(&d);
        assert!(tex.contains("\\item[{\\textbf{Ex 1:}}] T"), "{tex}");
        assert!(tex.contains("\\item[{a)}] u") && tex.contains("\\item v"), "{tex}");
    }

    #[test]
    fn titulo_com_opcional_e_titlepage() {
        // `\\title[curto]{longo}`: perdia o título inteiro (nas propriedades e no `\\maketitle`).
        let d = ler("\\documentclass{beamer}\\title[Curto]
{Longo}\\author[A]{Ana}\\date[d]{Hoje}\\begin{document}\\begin{frame}\\titlepage\\end{frame}\\end{document}");
        assert_eq!(d.meta.titulo, "Longo");
        let textos: Vec<String> = d.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect()), _ => None }).collect();
        assert_eq!(textos[..3], ["Longo".to_string(), "Ana".into(), "Hoje".into()], "{textos:?}");
        let d = ler("\\documentclass{beamer}\\title{T}\\subtitle{S}\\author{A}\\institute[U]{Uni}\\date{D}\\begin{document}\\begin{frame}\\titlepage\\end{frame}\\end{document}");
        let textos: Vec<String> = d.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect()), _ => None }).collect();
        assert_eq!(textos[..5], ["T", "S", "A", "Uni", "D"].map(String::from), "{textos:?}");
    }

    #[test]
    fn slides_do_beamer() {
        let l = ler_com_avisos("\\documentclass{beamer}\\usetheme{Warsaw}\\title{T}\\author{Ana \\inst{1}}\\begin{document}\\begin{frame}\\titlepage\\end{frame}
\\begin{frame}<1->[t]{Slide}{Sub}
\\begin{itemize}\\item<2-> a \\pause \\uncover<3->{\\item b}\\end{itemize}\\vskip0pt plus.5fill \\alert<2>{c}
\\end{frame}
\\begin{frame}\\frametitle{Dois}x \\onslide<2> y\\end{frame}\\end{document}");
        let c: Vec<String> = l.documento.blocos.iter().map(|b| match &b.conteudo {
            Conteudo::Paragrafo { texto } | Conteudo::Item { texto, .. } | Conteudo::Titulo { texto, .. } => texto.iter().map(|t| t.texto.as_str()).collect(),
            Conteudo::QuebraDePagina => "---".into(),
            _ => String::new(),
        }).collect();
        assert_eq!(c, ["T", "Ana 1", "\u{fffc}", "---", "Slide", "Sub", "a", "b", "c", "---", "Dois", "x y"], "{c:?}");
        assert_eq!(l.avisos.iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(), ["beamer"]);
        let d = ler("\\documentclass{article}\\renewcommand{\\titlepage}{Capa minha}\\title{T}\\begin{document}\\titlepage\\end{document}");
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto[0].texto == "Capa minha"), "{:?}", d.blocos[0].conteudo);
    }

    #[test]
    fn moderncv_com_varios_contatos_e_habilidades() {
        let l = ler_com_avisos("\\documentclass{moderncv}\\moderncvstyle{classic}\\name{Ana}{Silva}\\phone[mobile]{111}\\phone[fixed]{222}\\email{a@b.c}\\social[github]{ana}\\social[orcid]{0000}\\begin{document}\\makecvtitle
\\cvskillentry*{Linguagem:}{3}{Rust}{2}{Muito bom}\\end{document}");
        let t: Vec<String> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect()), _ => None }).collect();
        let tudo = t.join(" | ");
        assert!(tudo.contains("111") && tudo.contains("222") && tudo.contains("ana") && tudo.contains("0000"), "{tudo}");
        assert!(tudo.contains("Rust") && tudo.contains("3/5"), "{tudo}");
        let d = ler("\\documentclass{moderncv}\\name{A}{B}\\extrainfo{Mais}\\quote{Frase}\\begin{document}\\makecvtitle\\end{document}");
        let tudo: String = d.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect::<String>()), _ => None }).collect::<Vec<_>>().join("|");
        assert!(tudo.contains("Mais") && tudo.contains("Frase"), "{tudo}");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn boxedminipage_tcbox_marca_dagua_e_babeltags() {
        let l = ler_com_avisos(r"\documentclass{article}\usepackage{boxedminipage,tcolorbox,draftwatermark}\usepackage[english,brazil]{babel}\babeltags{en=english}\SetWatermarkText{RASCUNHO}\begin{document}\begin{boxedminipage}{5cm}bm\end{boxedminipage}

\tcbox[colback=red]{tb} e \texten{hi}

\begin{en}in\end{en}\end{document}");
        let t: Vec<String> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect()), _ => None }).collect();
        assert_eq!(t, ["bm", "tb e hi", "in"], "{t:?}");
        assert!(l.avisos.iter().all(|a| !a.nome.starts_with('\\') && a.nome != "boxedminipage"), "{:?}", l.avisos);
    }

    #[test]
    fn wrapfigure_e_tabelas_do_tabularray_nicematrix_e_tabu() {
        let l = ler_com_avisos(r"\documentclass{article}\usepackage{wrapfig,tabularray,nicematrix,tabu}\begin{document}\begin{wrapfigure}{r}{0.3\textwidth}\centering\includegraphics{x}\caption{Leg}\end{wrapfigure}
Texto.

\begin{tblr}{colspec={lr},hlines}a & b\\ c & d\end{tblr}

\begin{tblr}{cc}a & b\\ c & d\end{tblr}

\begin{NiceTabular}{cc}a & b\\ c & d\end{NiceTabular}

\begin{tabu}{X[2c]X}a & b\\ c & d\end{tabu}
\end{document}");
        let tabelas = l.documento.blocos.iter().filter(|b| matches!(&b.conteudo, Conteudo::Tabela { linhas, .. } if linhas.len() == 2 && linhas[0].len() == 2)).count();
        assert_eq!(tabelas, 4, "{:?}", l.documento.blocos.iter().map(|b| format!("{:.40?}", b.conteudo)).collect::<Vec<_>>());
        let textos: String = l.documento.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect::<String>()), _ => None }).collect();
        assert!(!textos.contains("0.3") && !textos.contains("colspec"), "{textos}");
        assert!(l.documento.blocos.iter().any(|b| matches!(b.conteudo, Conteudo::Imagem { .. })));
        assert!(l.avisos.iter().all(|a| !matches!(a.nome.as_str(), "wrapfigure" | "tblr" | "NiceTabular" | "tabu")), "{:?}", l.avisos);
    }

    #[test]
    fn includesvg_todo_tcblower_e_tcblisting() {
        let l = ler_com_avisos(r"\documentclass{article}\usepackage{svg,todonotes,tcolorbox}\setmathfont{XITS Math}\newcites{sec}{Outras}\begin{document}\includesvg[width=3cm]{fig}

a\todo{fazer} b

\begin{tcolorbox}cima\tcblower baixo\end{tcolorbox}
\begin{tcblisting}{colback=red}x = 1\end{tcblisting}
\end{document}");
        let b = &l.documento.blocos;
        assert!(matches!(&b[0].conteudo, Conteudo::Imagem { origem, .. } if origem == "fig"), "{:?}", b[0].conteudo);
        assert!(b.iter().any(|b| matches!(&b.conteudo, Conteudo::Codigo { codigo, .. } if codigo == "x = 1")));
        let t: String = b.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } => Some(texto.iter().map(|t| t.texto.as_str()).collect::<String>()), _ => None }).collect();
        assert!(!t.contains("fazer") && !t.contains("XITS") && !t.contains("Outras") && t.contains("cima") && t.contains("baixo"), "{t}");
        assert!(l.avisos.iter().all(|a| !a.nome.starts_with('\\')), "{:?}", l.avisos);
    }

    #[test]
    fn ambientes_que_embrulham_e_os_de_nome_fixo() {
        let l = ler_com_avisos(r"\documentclass{article}\begin{document}\begin{adjustbox}{width=\textwidth}ab\end{adjustbox}

\adjustbox{max width=5cm}{ad}

\begin{subequations}\begin{equation}x=1\end{equation}\end{subequations}
\begin{IEEEkeywords}ik\end{IEEEkeywords}
\begin{tasks}\task a \task b\end{tasks}
\begin{shaded}sh\end{shaded}
\begin{appendices}\section{Ap}z\end{appendices}
\end{document}");
        let b = &l.documento.blocos;
        let t: Vec<String> = b.iter().filter_map(|b| match &b.conteudo { Conteudo::Paragrafo { texto } | Conteudo::Item { texto, .. } => Some(texto.iter().map(|t| t.texto.as_str()).collect()), _ => None }).collect();
        assert_eq!(t[..3], ["ab", "ad", "Index Terms—ik"].map(String::from), "{t:?}");
        assert!(t.contains(&"a".to_string()) && t.contains(&"b".to_string()) && t.contains(&"sh".to_string()), "{t:?}");
        assert!(b.iter().any(|b| matches!(&b.conteudo, Conteudo::Equacao { latex } if latex.contains("x=1"))));
        assert!(l.avisos.iter().all(|a| a.nome != "\\adjustbox" && !matches!(a.nome.as_str(), "adjustbox" | "subequations" | "IEEEkeywords" | "tasks" | "shaded" | "appendices")), "{:?}", l.avisos);
    }

    #[test]
    fn definicoes_do_documento_valem_e_glsentry() {
        // As macros que o FeatherDocs dá (`\task`, `\todo`, `keywords`, `shaded`) não passam por cima das do documento.
        let d = ler(r"\documentclass{article}\newenvironment{keywords}{\textbf{Palavras:} }{}\newcommand{\task}{TAREFA}\newcommand{\todo}[1]{FAZER #1}\newenvironment{shaded}{[}{]}\begin{document}\begin{keywords}k\end{keywords} \task\ \todo{x} \begin{shaded}s\end{shaded}\end{document}");
        assert!(matches!(&d.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>() == "Palavras: k TAREFA FAZER x [s]"), "{:?}", d.blocos[0].conteudo);
        // `\glsentrytext{chave}`: o nome da entrada (a chave vazava, com aviso), sem gastar a primeira vez do `\gls`.
        let l = ler_com_avisos(r"\documentclass{article}\usepackage{glossaries}\newacronym{uf}{UF}{Univ Fed}\begin{document}\glsentrytext{uf}, \glsentrylong{uf}, \gls{uf}\end{document}");
        assert!(matches!(&l.documento.blocos[0].conteudo, Conteudo::Paragrafo { texto } if texto.iter().map(|t| t.texto.as_str()).collect::<String>() == "UF, Univ Fed, Univ Fed (UF)"), "{:?}", l.documento.blocos[0].conteudo);
        assert!(l.avisos.iter().all(|a| !a.nome.starts_with('\\')), "{:?}", l.avisos);
    }

    #[test]
    fn simbolos_nota_com_numero_e_mintinline() {
        let l = ler_com_avisos(r"\documentclass{article}\begin{document}a\footnote[3]{nota} \texttrademark\textregistered\P\dag\ddag{} \LaTeXe{} \BibTeX{} \textls{ls}\lsstyle{} \mintinline{c}{x[0]} \mintinline{py}|y|\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        let t: String = texto.iter().map(|t| t.texto.as_str()).collect();
        assert_eq!(t, "a\u{fffc} ™®¶†‡ LaTeX2ε BibTeX ls x[0] y", "{texto:?}");
        assert!(texto.iter().any(|t| matches!(t.marca.as_deref(), Some(Marca::Nota { .. }))));
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn dirtree_e_forest_viram_listas_aninhadas() {
        let l = ler_com_avisos(r"\documentclass{article}\usepackage{dirtree,forest}\begin{document}\dirtree{%
.1 raiz.
.2 src/main.rs.
.2 docs.
.3 guia.md.
}

\begin{forest} for tree={draw}
[A [B, fill=red] [C [D]]]
\end{forest}
\end{document}");
        let itens: Vec<(u8, String)> = l.documento.blocos.iter().filter_map(|b| match &b.conteudo { Conteudo::Item { nivel, texto, .. } => Some((*nivel, texto.iter().map(|t| t.texto.as_str()).collect::<String>().trim().to_string())), _ => None }).collect();
        let esperado = [(0, "raiz"), (1, "src/main.rs"), (1, "docs"), (2, "guia.md"), (0, "A"), (1, "B"), (1, "C"), (2, "D")];
        assert_eq!(itens, esperado.map(|(n, t)| (n, t.to_string())), "{itens:?}");
        assert!(l.avisos.iter().all(|a| !matches!(a.nome.as_str(), "forest" | "\\dirtree")), "{:?}", l.avisos);
    }

    #[test]
    fn nomes_de_macro_montados_com_csname() {
        let l = ler_com_avisos(r"\documentclass{article}\expandafter\def\csname autorA\endcsname{Ana}\makeatletter\@namedef{cidade}{Recife}\makeatother\begin{document}\autorA, \csname autorA\endcsname, \makeatletter\@nameuse{cidade}\makeatother. \gdef\g{G}\xdef\h{\g}\h\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        assert_eq!(texto.iter().map(|t| t.texto.as_str()).collect::<String>(), "Ana, Ana, Recife. G");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn primitivas_ifcase_ifdim_numexpr_romannumeral() {
        let l = ler_com_avisos(r"\documentclass{article}\begin{document}\ifcase 2 zero\or um\or dois\else outro\fi, \ifcase 7 a\or b\else c\fi, \ifdim 3pt>2pt sim\else nao\fi, \number\numexpr (3+4)*2\relax, \romannumeral 14 , \begingroup g\endgroup\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        assert_eq!(texto.iter().map(|t| t.texto.as_str()).collect::<String>(), "dois, c, sim, 14, xiv, g");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
        assert_eq!(conta_inteira("7/2"), Some(4));
        assert_eq!(conta_inteira("1/0"), None);
    }

    #[test]
    fn argumento_sem_chaves_e_um_token() {
        let l = ler_com_avisos(r"\documentclass{article}\def\p#1#2{[#1|#2]}\newcommand\dobro[1]{#1#1}\begin{document}\p ab, \p{xy}z, \dobro x, \dobro\S\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        assert_eq!(texto.iter().map(|t| t.texto.as_str()).collect::<String>(), "[a|b], [xy|z], xx, §§");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }

    #[test]
    fn registradores_de_numero_do_tex() {
        let l = ler_com_avisos(r"\documentclass{article}\newcount\n\begin{document}\n=5 \advance\n by 2 \the\n, \multiply\n 3 \number\n, \divide\n by 7 \the\n\end{document}");
        let Conteudo::Paragrafo { texto } = &l.documento.blocos[0].conteudo else { panic!() };
        assert_eq!(texto.iter().map(|t| t.texto.as_str()).collect::<String>().trim(), "7, 21, 3");
        assert!(l.avisos.is_empty(), "{:?}", l.avisos);
    }
}
