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
fn macro_que_chama_a_si_mesma_termina() {
    let mut m = Motor::novo();
    m.ler(r"\def\a{\a}\a");
    m.executar();
    assert!(m.saida.is_empty());
}

#[test]
fn o_que_o_motor_nao_conhece_sai_na_ordem() {
    assert_eq!(rodar(r"\def\titulo{Introdução}\section{\titulo} Texto \textbf{forte}."), "\\section {Introdução} Texto \\textbf {forte}.");
}
