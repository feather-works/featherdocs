use featherdocs_tex::{como_texto, Motor};

fn rodar(tex: &str) -> String {
    let mut m = Motor::novo();
    m.ler(tex);
    m.executar();
    como_texto(&m.saida).trim_end().to_string()
}

#[test]
fn macros_com_parametros_simples_e_delimitados() {
    assert_eq!(rodar(r"\def\p#1#2{[#1|#2]}\p ab \p{xy}z"), "[a|b] [xy|z]");
    assert_eq!(rodar(r"\def\q#1.{<#1>}\q xyz. \q{ab}."), "<xyz> <ab>");
    assert_eq!(rodar(r"\def\r(#1,#2){#2-#1}\r(a,{b,c})"), "b,c-a");
    // `##` no corpo é o `#` da macro de dentro.
    assert_eq!(rodar(r"\def\fazer#1{\def\x##1{#1##1}}\fazer A\x B"), "AB");
}

#[test]
fn edef_expande_na_hora_e_noexpand_segura() {
    assert_eq!(rodar(r"\def\a{A}\edef\b{\a\a}\def\a{X}\b"), "AA");
    assert_eq!(rodar(r"\def\a{A}\edef\b{\a\noexpand\a}\def\a{X}\b"), "AX");
}

#[test]
fn expandafter_csname_e_string() {
    assert_eq!(rodar(r"\expandafter\def\csname nome 2\endcsname{N}\csname nome 2\endcsname"), "N");
    // O `\expandafter` abre o `\a` antes de o `\c` pegar o argumento.
    assert_eq!(rodar(r"\def\a{\b}\def\c#1{\string#1}\expandafter\c\a;\c\a"), "\\b;\\a");
    assert_eq!(rodar(r"\string\foo"), "\\foo");
}

#[test]
fn grupos_desfazem_e_global_fica() {
    assert_eq!(rodar(r"\def\x{F}{\def\x{D}\x}\x"), "{D}F");
    assert_eq!(rodar(r"\def\x{F}{\gdef\x{D}}\x"), "{}D");
    assert_eq!(rodar(r"\def\x{F}\begingroup\global\def\x{G}\def\x{L}\endgroup\x"), "G");
}

#[test]
fn condicionais() {
    assert_eq!(rodar(r"\ifnum 3>2 sim\else nao\fi"), "sim");
    assert_eq!(rodar(r"\ifnum 1>2 sim\else nao\fi"), "nao");
    // O `\if` de dentro do ramo pulado não fecha o de fora.
    assert_eq!(rodar(r"\iffalse \ifnum1=1 a\else b\fi c\else d\fi"), "d");
    assert_eq!(rodar(r"\ifcase 2 zero\or um\or dois\else outro\fi;\ifcase 9 a\or b\else c\fi"), "dois;c");
    assert_eq!(rodar(r"\def\a{x}\def\b{x}\ifx\a\b igual\else diferente\fi"), "igual");
    assert_eq!(rodar(r"\if aa\relax sim\fi\ifcat a1 x\else y\fi"), "simy");
    assert_eq!(rodar(r"\ifdefined\nada a\else b\fi\ifcsname relax\endcsname c\fi"), "bc");
    // O `\newif` do plain, montado com `\let`.
    assert_eq!(rodar(r"\let\ifteste\iffalse \ifteste a\else b\fi \let\ifteste\iftrue \ifteste c\else d\fi"), "bc");
}

#[test]
fn contadores_e_catcode() {
    assert_eq!(rodar(r"\countdef\n=10 \n=5 \advance\n by 2 \the\n,\multiply\n 3 \number\n,\divide\n by 7 \the\n"), "7,21,3");
    assert_eq!(rodar(r"\count3=-4 \the\count3,\romannumeral 14 "), "-4,xiv");
    assert_eq!(rodar("\\catcode`\\@=11 \\def\\a@b{Z}\\a@b"), "Z");
    // O `\catcode` dentro do grupo acaba com ele.
    assert_eq!(rodar("{\\catcode`\\@=11 }\\def\\a{A}\\a@"), "{}A@");
}

#[test]
fn macro_que_chama_a_si_mesma_termina_e_avisa() {
    let mut m = Motor::novo();
    m.limite_de_chamadas = 100_000;
    m.ler(r"\def\a{\a}\a depois");
    m.executar();
    assert!(m.saida.is_empty() && m.parou_no_limite);
}

#[test]
fn texto_longo_e_laco_longo_saem_inteiros() {
    // O freio conta macros abertas, não tokens: texto comum nunca é cortado.
    let mut m = Motor::novo();
    m.limite_de_chamadas = 10;
    m.ler(&"palavra ".repeat(200_000));
    m.executar();
    assert_eq!(m.saida.len(), 1_600_000);
    assert!(!m.parou_no_limite);
    assert_eq!(rodar(r"\count1=0 \def\laco{\advance\count1 by 1 \ifnum\count1<100000 \expandafter\laco\fi}\laco fim\the\count1"), "fim100000");
}

#[test]
fn delimitador_que_repete_o_comeco() {
    assert_eq!(rodar(r"\def\q#1aab{<#1>}\q aaab."), "<a>.");
}

#[test]
fn o_que_o_motor_nao_conhece_sai_na_ordem() {
    assert_eq!(rodar(r"\def\titulo{Introdução}\section{\titulo} Texto \textbf{forte}."), "\\section {Introdução} Texto \\textbf {forte}.");
}

#[test]
fn medidas_e_espacamentos_como_o_tex_escreve() {
    // As contas inteiras do TeX: `1in` sai `72.26999pt`, como no TeX de verdade.
    assert_eq!(rodar(r"\dimendef\d=1 \d=2.5cm \the\d;\d=-3pt \the\d;\d=1in \the\d"), "71.13188pt;-3.0pt;72.26999pt");
    assert_eq!(rodar(r"\dimen0=10pt \dimen1=.5\dimen0 \the\dimen1;\advance\dimen1 by 1pt \the\dimen1;\multiply\dimen1 2 \the\dimen1"), "5.0pt;6.0pt;12.0pt");
    assert_eq!(rodar(r"\skipdef\s=2 \s=12pt plus 2pt minus 1fil\relax \the\s"), "12.0pt");
    // A medida dentro de um teste de número vale em `sp`.
    assert_eq!(rodar(r"\dimen0=1pt \ifnum\dimen0=65536 sim\fi"), "sim");
}

#[test]
fn listas_de_tokens_caixa_e_input() {
    assert_eq!(rodar(r"\toksdef\t=0 \t={a \x b}\def\x{X}\edef\y{\the\t}\def\x{Z}\y"), "a Zb");
    assert_eq!(rodar(r"\uppercase{abc\relax d}\lowercase{XY}"), "ABCDxy");
    let mut m = Motor::novo();
    m.arquivos = Some(Box::new(|nome: &str| (nome == "cap1.tex").then(|| "\\def\\c{C}dentro\n\\endinput\nnão lido\n".to_string())));
    m.ler(r"antes \input cap1 \c depois \input{cap1}");
    m.executar();
    assert_eq!(como_texto(&m.saida).trim_end(), "antes dentro Cdepois dentro");
}

#[test]
fn chardef_futurelet_afterassignment_e_aftergroup() {
    assert_eq!(rodar(r"\chardef\a=65 \a\the\a\count1=\a\the\count1"), "A6565");
    // O `\futurelet` olha o token seguinte sem tirá-lo (o `\@ifnextchar` do LaTeX).
    assert_eq!(rodar(r"\def\olha{\ifx\prox[com\else sem\fi}\futurelet\prox\olha[x] \futurelet\prox\olha y"), "com[x] semy");
    assert_eq!(rodar(r"\def\b{B}\afterassignment\b\def\x{X}A\x"), "BAX");
    assert_eq!(rodar(r"\def\b{B}{\aftergroup\b\aftergroup\b A}C"), "{A}BBC");
    assert_eq!(rodar(r"\def\b{B}\begingroup\aftergroup\b A\endgroup C"), "ABC");
}

#[test]
fn primitivas_do_etex() {
    assert_eq!(rodar(r"\the\numexpr 2*(3+4)-1\relax|\number\numexpr 7/2\relax|\the\numexpr -7/2\relax"), "13|4|-4");
    assert_eq!(rodar(r"\count3=\numexpr 10/4\relax\the\count3"), "3");
    assert_eq!(rodar(r"\dimen0=10pt \the\dimexpr \dimen0*3/2+1pt\relax"), "16.0pt");
    assert_eq!(rodar(r"\ifdim\dimexpr 1pt+1pt\relax=2pt sim\else nao\fi"), "sim");
    assert_eq!(rodar(r"\detokenize{\a b#}"), r"\a b#");
    assert_eq!(rodar(r"\def\a{A}\edef\b{\a\unexpanded{\a}}\def\a{X}\b"), "AX");
    assert_eq!(rodar(r"\def\a{A}\protected\def\p{P\a}\edef\b{\a\p}\def\a{X}\b"), "APX");
    assert_eq!(rodar(r"\unless\ifx ab sim\else nao\fi"), " sim");
}

#[test]
fn parametros_tabelas_e_fontes() {
    assert_eq!(rodar(r"\tolerance=200 {\tolerance 9 }\the\tolerance,\the\escapechar,\the\parindent"), "{}200,92,0.0pt");
    assert_eq!(rodar(r"\baselineskip=12pt plus 1pt\advance\baselineskip by 2pt\relax\the\baselineskip"), "14.0pt");
    // As tabelas começam como no INITEX e mudam o \uppercase/\lowercase.
    assert_eq!(rodar(r"\the\lccode`A,\the\sfcode`A,\the\mathcode`1,\the\delcode`."), "97,999,28721,0");
    assert_eq!(rodar(r"\lccode`\~=`\x \lowercase{\def~}{X}\uccode`a=`b \uppercase{ab}\catcode`\x=13 x"), "bBX");
    // O \escapechar muda o \string (o truque do \newif).
    assert_eq!(rodar(r"{\escapechar=-1 \xdef\n{\string\iffoo}}\n|\string\x"), "{}iffoo|\\x");
    assert_eq!(rodar(r"\font\tenrm=cmr10 scaled 1200 \textfont0=\tenrm \hyphenchar\tenrm=-1 A\tenrm B"), "A\\tenrm B");
    assert_eq!(rodar(r"\hskip 3pt plus 1fil\penalty-100 \kern2pt x"), "\\hskip \\penalty \\kern x");
}

#[test]
fn arquivos_lidos_e_condicionais_de_modo() {
    let mut m = Motor::novo();
    m.arquivos = Some(Box::new(|n: &str| (n == "dados.tex").then(|| "um\ndois\n".to_string())));
    m.ler(r"\openin3=dados \ifeof3 sem\else com\fi\read3 to\a\read3 to\b\ifeof3 fim\fi\openin4={nada}\ifeof4 x\fi[\a|\b]");
    m.executar();
    assert_eq!(como_texto(&m.saida).trim_end(), "comfimx[um |dois ]");
    assert_eq!(rodar(r"\ifvmode v\fi\ifmmode m\fi\ifvoid0 vazia\fi\def\x{\ifincsname a\else b\fi}\x\expandafter\string\csname\x\endcsname"), r"vvaziab\a");
}

#[test]
fn meaning_lastnamedcs_expanded_e_strcmp() {
    assert_eq!(rodar(r"\def\a#1.#2{<#1|#2>}\meaning\a"), r"macro:#1.#2-><#1|#2>");
    assert_eq!(rodar(r"\meaning A\meaning\def\meaning\nada\meaning\tolerance\chardef\c=65 \meaning\c"), r#"the letter A\defundefined\tolerance\char"41"#);
    // O \strip@prefix do LaTeX: tudo até o `>`.
    assert_eq!(rodar(r"\def\strip#1>{}\def\b{x\y}\edef\c{\expandafter\strip\meaning\b}\meaning\c"), r"macro:->x\y");
    assert_eq!(rodar(r"\def\ab{Z}\ifcsname ab\endcsname\expandafter\lastnamedcs\fi"), "Z");
    assert_eq!(rodar(r"\def\a{A}\expandafter\string\expanded{\noexpand\a}|\strcmp{\a}{A}\strcmp{a}{b}"), r"\a|0-1");
}

#[test]
fn ifcat_com_ativo_protegido() {
    // O teste do \DeclareRobustCommand: um ativo não é da categoria de um comando.
    assert_eq!(rodar(r"\def~{T}\def\m{M}\ifcat\noexpand~\noexpand\m sim\else nao\fi\ifcat\noexpand~\noexpand~ sim\fi"), "nao sim");
}

#[test]
fn csname_sem_endcsname_para_no_comando() {
    let mut m = Motor::novo();
    m.ler(r"\expandafter\string\csname ab\par cd\endcsname");
    m.executar();
    assert_eq!(como_texto(&m.saida), r"\ab\par cd");
    assert_eq!(m.avisos.len(), 1);
}

#[test]
fn endlinechar_vale_na_linha_seguinte() {
    // Como no TeX: a linha do `\endlinechar=-1` já tem o fim dela; e a do `d` foi lida (sem fim) para achar o
    // fim do número 13.
    assert_eq!(rodar("\\endlinechar=-1 a\nb\nc\\endlinechar=13 \nd\ne\nf"), "a bcde f");
}

#[test]
fn escrita_na_memoria_e_mensagens() {
    let mut m = Motor::novo();
    m.ler(r"\def\a{A}\immediate\openout3=saida.aux \immediate\write3{\a\noexpand\a}\write3{depois}\immediate\closeout3 \message{oi \a}\immediate\write16{aviso}\openin1=saida.aux \read1 to\x\meaning\x");
    m.executar();
    assert_eq!(m.escritos.get("saida.aux").map(String::as_str), Some("A\\a \n"));
    assert_eq!(m.mensagens, ["oi A", "aviso"]);
    assert_eq!(como_texto(&m.saida).trim_end(), r"macro:->A\a");
}
