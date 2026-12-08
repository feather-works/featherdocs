//! O estado do motor: a pilha de entrada, os significados, as categorias, os contadores e o escopo dos grupos.

use std::collections::HashMap;
use std::rc::Rc;

use crate::leitor::Leitor;
use crate::macros::Macro;
use crate::condicionais::Teste;
use crate::token::{Cat, Token};

/// As primitivas que o motor executa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prim {
    Def,
    Gdef,
    Edef,
    Xdef,
    Let,
    Global,
    Relax,
    Expandafter,
    Noexpand,
    Csname,
    Endcsname,
    String,
    Number,
    Romannumeral,
    The,
    Count,
    Countdef,
    Advance,
    Multiply,
    Divide,
    Catcode,
    Dimen,
    Dimendef,
    Skip,
    Skipdef,
    Muskip,
    Muskipdef,
    /// `\pdffilesize{arquivo}`: o tamanho em bytes, ou nada se ele não existe.
    Filesize,
    Toks,
    Toksdef,
    Uppercase,
    Lowercase,
    Input,
    Endinput,
    Begingroup,
    Endgroup,
    Chardef,
    Mathchardef,
    Futurelet,
    Afterassignment,
    Aftergroup,
    Numexpr,
    Dimexpr,
    Glueexpr,
    Muexpr,
    Detokenize,
    Unexpanded,
    Protected,
    Unless,
    Long,
    Outer,
    Immediate,
    Write,
    Message,
    /// `\patterns{…}`, `\hyphenation{…}`: a hifenização é do compositor.
    Hifenizacao(&'static str),
    Openin,
    Closein,
    Read,
    /// `\readline` (e-TeX): a linha como caracteres de categoria 12 (o espaço, 10).
    Readline,
    Meaning,
    Expanded,
    Strcmp,
    Openout,
    Closeout,
    Inputlineno,
    /// Uma primitiva do pdfTeX que o motor ainda não executa: existe (o `\ifx` e o `\ifdefined` a veem, o
    /// `\meaning` dá o nome) e vai para a saída como um comando do documento.
    Inerte(&'static str),
    /// `\jobname`: o nome do trabalho (`Motor::nome_do_trabalho`).
    Jobname,
    /// `\currentgrouplevel` (0), `\currentiflevel` (1), `\currentgrouptype` (2).
    Nivel(u8),
    /// `\eTeXversion`, `\pdftexversion`: um número só de leitura.
    Versao(i64),
    /// `\eTeXrevision`, `\pdftexrevision`: expande no texto.
    Revisao(&'static str),
    Lccode,
    Uccode,
    Sfcode,
    Mathcode,
    Delcode,
    Font,
    /// `\textfont`, `\scriptfont`, `\scriptscriptfont`: a fonte de uma família da matemática.
    FonteDaFamilia(&'static str),
    /// `\hyphenchar`, `\skewchar`: um número por fonte.
    /// `\hyphenchar` (-1) e `\skewchar` (-2) de uma fonte.
    NumeroDaFonte(i64),
    Fontdimen,
    /// `\hskip`, `\vskip`, `\mskip`, `\kern`, `\mkern`, `\penalty`: o comando vai para a saída, o valor não.
    Espacar(Tipo, &'static str),
    Se(crate::condicionais::Teste),
    Else,
    Fi,
    Or,
    Setbox,
    /// `\hbox` (0), `\vbox` (1), `\vtop` (2).
    FazerCaixa(u8),
    /// `\box`, `\copy`, `\unhbox`, `\unvbox`, `\unhcopy`, `\unvcopy` (0 a 5).
    UsarCaixa(u8),
    Lastbox,
    Vsplit,
    /// `\wd`, `\ht`, `\dp`: registradores de medida a partir da base (veja `caixas::WD`).
    DimensaoDaCaixa(u32),
    /// `\raise`, `\lower`, `\moveleft`, `\moveright`: a medida e a caixa.
    Mover(&'static str),
    /// `\hrule`, `\vrule`.
    Regra(&'static str),
    Ignorespaces,
    Char,
    /// `\unskip`, `\unkern`, `\unpenalty`: tiram o último item da lista, se for desse tipo.
    Desfazer(&'static str),
    /// `\special`, `\pdfliteral`: o texto expandido vai para a saída entre chaves.
    Special(&'static str),
    /// `\errmessage`: como o `\message` (o motor não para).
    Errmessage,
    Par,
    /// `\indent` (`true`), `\noindent`.
    Recuo(bool),
    /// `\insert`, `\vadjust`, `\vcenter`.
    Insercao(&'static str),
    /// `\end`, `\dump`: o trabalho acaba.
    Fim(&'static str),
    /// `\halign` (`false`), `\valign`.
    Alinhar(bool),
    /// `\cr` (`false`), `\crcr`.
    Cr(bool),
    Span,
    Omit,
    Noalign,
    /// O `\endtemplate` do TeX: o fim de uma célula do alinhamento (o motor o põe depois da parte `v`).
    FimDaCelula,
}

impl Prim {
    /// O tipo do registrador de `\count n`, `\dimen n`, `\lccode n`…
    pub fn tabela(self) -> Option<Tipo> {
        Some(match self {
            Prim::Count => Tipo::Contador,
            Prim::Dimen => Tipo::Medida,
            Prim::Skip => Tipo::Espaco,
            Prim::Muskip => Tipo::Mu,
            Prim::Toks => Tipo::Tokens,
            Prim::Lccode => Tipo::Lccode,
            Prim::Uccode => Tipo::Uccode,
            Prim::Sfcode => Tipo::Sfcode,
            Prim::Mathcode => Tipo::Mathcode,
            Prim::Delcode => Tipo::Delcode,
            Prim::DimensaoDaCaixa(_) => Tipo::Medida,
            _ => return None,
        })
    }

    /// Onde o registrador `n` da tabela fica (o `\wd n` é o `\dimen` em `caixas::WD + n`).
    pub fn base(self) -> u32 {
        if let Prim::DimensaoDaCaixa(b) = self { b } else { 0 }
    }

    /// As que se expandem (o resto é executado no laço principal).
    pub fn expansiva(self) -> bool {
        matches!(self, Prim::Expandafter | Prim::Noexpand | Prim::Csname | Prim::String | Prim::Number | Prim::Romannumeral | Prim::The | Prim::Se(_) | Prim::Else | Prim::Fi | Prim::Or | Prim::Input | Prim::Endinput | Prim::Detokenize | Prim::Unexpanded | Prim::Unless | Prim::Meaning | Prim::Expanded | Prim::Strcmp | Prim::Filesize | Prim::Jobname | Prim::Revisao(_))
    }
}

/// As primitivas pelo nome (o `\meaning` acha o nome pelo valor: vale o primeiro da lista).
const PRIMITIVAS: &[(&str, Prim)] = &[
    ("def", Prim::Def), ("gdef", Prim::Gdef), ("edef", Prim::Edef), ("xdef", Prim::Xdef), ("let", Prim::Let), ("global", Prim::Global),
    ("relax", Prim::Relax), ("expandafter", Prim::Expandafter), ("noexpand", Prim::Noexpand), ("csname", Prim::Csname),
    ("endcsname", Prim::Endcsname), ("string", Prim::String), ("number", Prim::Number), ("romannumeral", Prim::Romannumeral),
    ("the", Prim::The), ("count", Prim::Count), ("countdef", Prim::Countdef), ("advance", Prim::Advance), ("multiply", Prim::Multiply),
    ("divide", Prim::Divide), ("catcode", Prim::Catcode), ("dimen", Prim::Dimen), ("dimendef", Prim::Dimendef), ("skip", Prim::Skip),
    ("skipdef", Prim::Skipdef), ("muskip", Prim::Muskip), ("muskipdef", Prim::Muskipdef), ("toks", Prim::Toks), ("toksdef", Prim::Toksdef), ("uppercase", Prim::Uppercase), ("lowercase", Prim::Lowercase),
    ("input", Prim::Input), ("endinput", Prim::Endinput), ("begingroup", Prim::Begingroup), ("endgroup", Prim::Endgroup),
    ("chardef", Prim::Chardef), ("mathchardef", Prim::Mathchardef), ("futurelet", Prim::Futurelet),
    ("afterassignment", Prim::Afterassignment), ("aftergroup", Prim::Aftergroup),
    ("numexpr", Prim::Numexpr), ("dimexpr", Prim::Dimexpr), ("glueexpr", Prim::Glueexpr), ("muexpr", Prim::Muexpr), ("detokenize", Prim::Detokenize), ("unexpanded", Prim::Unexpanded),
    ("protected", Prim::Protected), ("unless", Prim::Unless),
    ("long", Prim::Long), ("outer", Prim::Outer), ("immediate", Prim::Immediate), ("write", Prim::Write), ("message", Prim::Message),
    ("errmessage", Prim::Errmessage), ("patterns", Prim::Hifenizacao("patterns")), ("hyphenation", Prim::Hifenizacao("hyphenation")), ("lccode", Prim::Lccode), ("uccode", Prim::Uccode), ("sfcode", Prim::Sfcode),
    ("mathcode", Prim::Mathcode), ("delcode", Prim::Delcode), ("font", Prim::Font), ("textfont", Prim::FonteDaFamilia("textfont")),
    ("scriptfont", Prim::FonteDaFamilia("scriptfont")), ("scriptscriptfont", Prim::FonteDaFamilia("scriptscriptfont")), ("hyphenchar", Prim::NumeroDaFonte(-1)),
    ("skewchar", Prim::NumeroDaFonte(-2)), ("fontdimen", Prim::Fontdimen), ("hskip", Prim::Espacar(Tipo::Espaco, "hskip")),
    ("vskip", Prim::Espacar(Tipo::Espaco, "vskip")), ("mskip", Prim::Espacar(Tipo::Espaco, "mskip")), ("kern", Prim::Espacar(Tipo::Medida, "kern")),
    ("mkern", Prim::Espacar(Tipo::Medida, "mkern")), ("penalty", Prim::Espacar(Tipo::Contador, "penalty")),
    ("if", Prim::Se(Teste::Car)), ("ifcat", Prim::Se(Teste::Cat)), ("ifx", Prim::Se(Teste::X)), ("ifnum", Prim::Se(Teste::Num)), ("ifdim", Prim::Se(Teste::Dim)),
    ("ifodd", Prim::Se(Teste::Impar)), ("iftrue", Prim::Se(Teste::Verdade)), ("iffalse", Prim::Se(Teste::Falso)),
    ("ifcase", Prim::Se(Teste::Caso)), ("ifdefined", Prim::Se(Teste::Definido)), ("ifcsname", Prim::Se(Teste::Csname)),
    ("ifvmode", Prim::Se(Teste::Modo("ifvmode"))), ("ifhmode", Prim::Se(Teste::Modo("ifhmode"))), ("ifmmode", Prim::Se(Teste::Modo("ifmmode"))),
    ("ifinner", Prim::Se(Teste::Modo("ifinner"))), ("ifvoid", Prim::Se(Teste::Vazia)), ("ifhbox", Prim::Se(Teste::CaixaH)),
    ("ifvbox", Prim::Se(Teste::CaixaV)), ("ifeof", Prim::Se(Teste::FimDoArquivo)), ("ifincsname", Prim::Se(Teste::EmCsname)),
    ("iffontchar", Prim::Se(Teste::CaractereDaFonte)), ("openin", Prim::Openin), ("closein", Prim::Closein), ("read", Prim::Read), ("readline", Prim::Readline),
    // Do pdfTeX, que o expl3 exige (o motor faz o papel do pdfTeX: sem o \lastnamedcs e o \strcmp do XeTeX/LuaTeX).
    ("meaning", Prim::Meaning), ("expanded", Prim::Expanded),
    ("pdfstrcmp", Prim::Strcmp), ("ifabsnum", Prim::Se(Teste::NumAbs)), ("pdffilesize", Prim::Filesize), ("ifabsdim", Prim::Se(Teste::DimAbs)), ("openout", Prim::Openout), ("closeout", Prim::Closeout), ("inputlineno", Prim::Inputlineno), ("eTeXversion", Prim::Versao(2)), ("eTeXrevision", Prim::Revisao(".6")),
    ("pdftexversion", Prim::Versao(140)), ("pdftexrevision", Prim::Revisao("28")), ("jobname", Prim::Jobname),
    ("currentgrouplevel", Prim::Nivel(0)), ("currentiflevel", Prim::Nivel(1)), ("currentgrouptype", Prim::Nivel(2)),
    ("else", Prim::Else), ("fi", Prim::Fi), ("or", Prim::Or),
    ("setbox", Prim::Setbox), ("hbox", Prim::FazerCaixa(0)), ("vbox", Prim::FazerCaixa(1)), ("vtop", Prim::FazerCaixa(2)),
    ("box", Prim::UsarCaixa(0)), ("copy", Prim::UsarCaixa(1)), ("unhbox", Prim::UsarCaixa(2)), ("unvbox", Prim::UsarCaixa(3)),
    ("unhcopy", Prim::UsarCaixa(4)), ("unvcopy", Prim::UsarCaixa(5)), ("lastbox", Prim::Lastbox), ("vsplit", Prim::Vsplit),
    ("wd", Prim::DimensaoDaCaixa(crate::caixas::WD)), ("ht", Prim::DimensaoDaCaixa(crate::caixas::HT)), ("dp", Prim::DimensaoDaCaixa(crate::caixas::DP)),
    ("raise", Prim::Mover("raise")), ("lower", Prim::Mover("lower")), ("moveleft", Prim::Mover("moveleft")), ("moveright", Prim::Mover("moveright")),
    ("hrule", Prim::Regra("hrule")), ("vrule", Prim::Regra("vrule")), ("ignorespaces", Prim::Ignorespaces), ("char", Prim::Char),
    ("unskip", Prim::Desfazer("skip")), ("unkern", Prim::Desfazer("kern")), ("unpenalty", Prim::Desfazer("penalty")),
    ("special", Prim::Special("special")), ("pdfliteral", Prim::Special("pdfliteral")), ("par", Prim::Par),
    ("indent", Prim::Recuo(true)), ("noindent", Prim::Recuo(false)), ("insert", Prim::Insercao("insert")),
    ("halign", Prim::Alinhar(false)), ("valign", Prim::Alinhar(true)), ("cr", Prim::Cr(false)), ("crcr", Prim::Cr(true)),
    ("span", Prim::Span), ("omit", Prim::Omit), ("noalign", Prim::Noalign), ("vadjust", Prim::Insercao("vadjust")), ("vcenter", Prim::Insercao("vcenter")), ("end", Prim::Fim("end")), ("dump", Prim::Fim("dump")),
];

/// As primitivas do pdfTeX que o motor ainda não executa (veja `Prim::Inerte`).
const INERTES: &[&str] = &[
    "/", " ", "-", "above", "botmark", "firstmark", "splitbotmark", "splitfirstmark", "topmark",
    "abovewithdelims", "accent", "atop", "atopwithdelims", "batchmode", "beginL", "beginR", "botmarks",
    "cleaders", "clubpenalties", 
    "delimiter", "discretionary", "displaylimits", "displaystyle",
    "displaywidowpenalties", "efcode", "endL", "endR", "eqno", "errorstopmode", "firstmarks",
    "fontchardp", "fontcharht", "fontcharic", "fontcharwd", "fontname", "glueshrink", "glueshrinkorder",
    "gluestretch", "gluestretchorder", "gluetomu", "hfil", "hfill", "hfilneg", "hss",
    "ifpdfabsdim", "ifpdfabsnum", "ifpdfprimitive", 
    "interlinepenalties", "knaccode", "knbccode", "knbscode", 
    "leaders", "left", "leftmarginkern", "leqno", "letterspacefont", "limits", "lpcode", "mark",
    "marks", "mathaccent", "mathbin", "mathchar", "mathchoice", "mathclose", "mathinner", "mathop", "mathopen",
    "mathord", "mathpunct", "mathrel", "middle", "mutoglue", 
    "noboundary", "nolimits", "nonscript", "nonstopmode", "over", "overline", "overwithdelims",
    "pagediscards", 
    "parshape", "parshapedimen", "parshapeindent", "parshapelength",
    "partokenname", "pdfannot", "pdfcatalog", "pdfcolorstack", "pdfcolorstackinit", "pdfcopyfont", "pdfcreationdate",
    "pdfdest", "pdfendlink", "pdfendthread", "pdfescapehex", "pdfescapename", "pdfescapestring",
    "pdffakespace", "pdffiledump", "pdffilemoddate", "pdffontattr", "pdffontexpand", "pdffontname", "pdffontobjnum",
    "pdffontsize", "pdfglyphtounicode", "pdfincludechars", "pdfinfo", "pdfinsertht", "pdfinterwordspaceoff",
    "pdfinterwordspaceon", "pdflastmatch", 
    
    "pdfmapfile", "pdfmapline", "pdfmatch", "pdfmdfivesum", "pdfnames", "pdfnoligatures", "pdfnormaldeviate",
    "pdfobj", "pdfoutline", "pdfpageattr", "pdfpageref", "pdfpageresources", "pdfpagesattr", "pdfprimitive",
    "pdfrefobj", "pdfrefxform", "pdfrefximage", "pdfresettimer", "pdfrestore", 
    "pdfrunninglinkoff", "pdfrunninglinkon", "pdfsave", "pdfsavepos", "pdfsetmatrix", "pdfsetrandomseed",
    "pdfstartlink", "pdfstartthread", "pdftexbanner", "pdfthread", "pdftrailer", "pdfunescapehex",
    "pdfuniformdeviate", "pdfxform", "pdfxformname", "pdfximage", "pdfximagebbox", 
    "quitvmode", "radical", "right", "rightmarginkern", "rpcode", "scantokens", "scriptscriptstyle",
    "scriptstyle", "scrollmode", "setlanguage", "shbscode", "shipout", "show", "showbox", "showgroups",
    "showifs", "showlists", "showthe", "showtokens", "splitbotmarks",
    "splitdiscards", "splitfirstmarks", "stbscode", "tagcode", "textstyle", "topmarks", "underline", 
    "vfil",
    "vfill", "vfilneg", "vss", "widowpenalties", "xleaders",
];

/// O nome de uma primitiva (o primeiro, se ela tem dois).
pub(crate) fn nome_da_primitiva(p: Prim) -> &'static str {
    match p {
        Prim::Inerte(n) => return n,
        Prim::FimDaCelula => return "endtemplate",
        _ => {}
    }
    PRIMITIVAS.iter().find(|(_, q)| *q == p).map_or("relax", |(n, _)| n)
}

/// O significado de uma sequência de controle.
#[derive(Clone, Debug, PartialEq)]
pub enum Sig {
    Macro(Rc<Macro>),
    Prim(Prim),
    /// `\let\x=a`: o caractere.
    Car(char, Cat),
    /// `\countdef\x=5`: o contador 5 (e `\dimendef`, `\skipdef`, `\toksdef`).
    Registro(Tipo, u32),
    /// `\chardef\x=65` (`Prim::Chardef`) ou `\mathchardef`: um número que vale onde se pede um número.
    Constante(Prim, i64),
    /// `\font\x=cmr10`: a fonte (o nome do arquivo); na saída, o `\x` é a troca de fonte.
    Fonte(Rc<str>),
}

/// Os tipos de registrador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tipo {
    Contador,
    /// Medida, em pontos escalados (`sp`, 65536 por `pt`).
    Medida,
    /// Espaçamento (`\skip`): só a medida natural (o `plus`/`minus` é lido e não guardado).
    Espaco,
    /// `\muskip`: como o `\skip`, em `mu`.
    Mu,
    Tokens,
    /// As tabelas por caractere (o índice é o código do caractere).
    Lccode,
    Uccode,
    Sfcode,
    Mathcode,
    Delcode,
}

pub(crate) enum Fonte {
    Arquivo(Leitor),
    Lista(Vec<Token>, usize),
    /// O token depois do `\noexpand`: sai sem expandir.
    Cru(Token),
    /// A parte `u` do gabarito de uma célula: quando acaba, o `align_state` vai a zero.
    Gabarito(Vec<Token>, usize),
}

/// O que um grupo guarda para desfazer no fim.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Chave {
    Sig(Rc<str>),
    Cat(char),
    Reg(Tipo, u32),
    Caixa(u32),
}

#[derive(Clone)]
pub(crate) enum Valor {
    Sig(Option<Sig>),
    Cat(Option<Cat>),
    Num(i64),
    Toks(Vec<Token>),
    Caixa(Option<Rc<crate::caixas::Caixa>>),
}

/// O `\relax` que ninguém redefine (o `frozen_relax` do TeX), que o motor insere: um nome que não se digita.
pub(crate) const RELAX_CONGELADO: &str = "\u{1}relax";
/// O fim de célula que o motor põe depois da parte `v` do gabarito.
pub(crate) const FIM_DA_CELULA: &str = "\u{1}endtemplate";

/// O texto como caracteres de categoria 12 (os espaços, 10), como o `\string` e o `\meaning` dão.
fn caracteres(texto: &str) -> Vec<Token> {
    texto.chars().map(|c| Token::Car(c, if c == ' ' { Cat::Espaco } else { Cat::Outro })).collect()
}

/// Abre um arquivo pelo nome; `None` se ele não existe.
pub type AbrirArquivo = Box<dyn Fn(&str) -> Option<String>>;

pub struct Motor {
    pub(crate) entrada: Vec<Fonte>,
    sig: HashMap<Rc<str>, Sig>,
    cats: HashMap<char, Cat>,
    pub(crate) numeros: HashMap<(Tipo, u32), i64>,
    pub(crate) listas: HashMap<u32, Vec<Token>>,
    /// Abre o arquivo do `\input` (o nome como foi escrito); sem isto, o `\input` não lê nada.
    pub arquivos: Option<AbrirArquivo>,
    /// Por grupo aberto: o que desfazer no fim e os tokens do `\aftergroup`.
    pub(crate) salvos: Vec<crate::modos::Grupo>,
    /// Os modos abertos (o de fora, sem nenhum, é o vertical) e se cada um é interno.
    pub(crate) modos: Vec<(crate::modos::Modo, bool)>,
    /// Onde o parágrafo aberto começou na saída (o `\par` de um parágrafo vazio não sai).
    pub(crate) inicio_do_paragrafo: usize,
    /// Os `\halign` abertos, o de dentro por último.
    pub(crate) alinhamentos: Vec<crate::alinhamento::Alinhamento>,
    /// O `align_state` do TeX: as chaves lidas; o `&` em zero encerra a célula.
    pub(crate) estado_alinhamento: i64,
    /// A célula começou com `\omit` (sem as partes do gabarito).
    pub(crate) celula_omitida: bool,
    /// O token do `\afterassignment`, lido depois da próxima atribuição.
    pub(crate) depois_da_atribuicao: Option<Token>,
    pub(crate) global: bool,
    /// O `\protected` antes do próximo `\def`.
    pub(crate) protegida: bool,
    /// O `\long` antes do próximo `\def`.
    pub(crate) longa: bool,
    /// O `\immediate` antes do próximo `\write`/`\openout`/`\closeout`.
    pub(crate) imediato: bool,
    /// Os `\openout n` abertos: o nome e o que já foi escrito.
    pub(crate) abertos: HashMap<i64, (String, String)>,
    /// Os `\write`/`\openout`/`\closeout` sem `\immediate`, à espera da página (veja `fazer_as_escritas_adiadas`).
    pub(crate) escritas_adiadas: Vec<crate::escrita::Escrita>,
    /// Os arquivos que o motor escreveu e fechou (o `\input` e o `\openin` os acham primeiro).
    pub escritos: HashMap<String, String>,
    /// O que foi para o terminal: `\message` e os `\write` sem arquivo (os avisos do LaTeX).
    pub mensagens: Vec<String>,
    /// O `\endlinechar` como caractere, e o registrador dele (o leitor pergunta a cada token).
    fim_de_linha: Option<char>,
    chave_do_fim: (Tipo, u32),
    /// O último token veio do `\noexpand`.
    pub(crate) cru: bool,
    chamadas: usize,
    /// Quantos `\csname` estão abertos (o `\ifincsname`).
    /// Os condicionais abertos, como a pilha do TeX.
    pub(crate) condicionais: Vec<crate::condicionais::Estado>,
    /// O `\jobname` (o do TeX sem arquivo é `texput`).
    pub nome_do_trabalho: String,
    /// O `\hyphenchar` (-1), o `\skewchar` (-2) e os `\fontdimen n` de cada fonte (pelo nome e tamanho).
    pub(crate) dados_das_fontes: HashMap<(Rc<str>, i64), i64>,
    pub(crate) em_csname: usize,
    /// As caixas guardadas (`\setbox`); sem a chave, a caixa está vazia.
    pub(crate) caixas: HashMap<u32, Rc<crate::caixas::Caixa>>,
    /// As `\setbox n=\hbox{` ainda abertas, a de dentro por último.
    pub(crate) caixas_abertas: Vec<crate::caixas::CaixaAberta>,
    /// As linhas que faltam ler de cada `\openin n` (a última da lista é a próxima).
    pub(crate) leituras: HashMap<u32, Vec<String>>,
    /// Quantas macros o motor abre antes de desistir (uma macro que chama a si mesma para sempre).
    pub limite_de_chamadas: usize,
    /// O motor parou no `limite_de_chamadas`: o que vinha depois não foi lido.
    pub parou_no_limite: bool,
    /// O que sobra depois do motor, na ordem.
    pub saida: Vec<Token>,
    /// Os erros que o TeX daria, com a recuperação que ele faz (o motor segue).
    pub avisos: Vec<String>,
}

impl Default for Motor {
    fn default() -> Self {
        Self::novo()
    }
}

impl Motor {
    pub fn novo() -> Motor {
        let mut sig = HashMap::new();
        for &(n, p) in PRIMITIVAS {
            sig.insert(n.into(), Sig::Prim(p));
        }
        for &n in INERTES {
            sig.insert(n.into(), Sig::Prim(Prim::Inerte(n)));
        }
        let mut numeros = HashMap::new();
        crate::parametros::registrar(&mut sig, &mut numeros);
        sig.insert("nullfont".into(), Sig::Fonte("nullfont".into()));
        sig.insert(RELAX_CONGELADO.into(), Sig::Prim(Prim::Relax));
        sig.insert(FIM_DA_CELULA.into(), Sig::Prim(Prim::FimDaCelula));
        Motor { entrada: Vec::new(), sig, cats: HashMap::new(), numeros, listas: HashMap::new(), arquivos: None, salvos: Vec::new(), modos: Vec::new(), inicio_do_paragrafo: 0, alinhamentos: Vec::new(), estado_alinhamento: crate::alinhamento::FORA, celula_omitida: false, depois_da_atribuicao: None, global: false, protegida: false, longa: false, imediato: false, abertos: HashMap::new(), escritas_adiadas: Vec::new(), escritos: HashMap::new(), mensagens: Vec::new(), fim_de_linha: Some('\r'), chave_do_fim: crate::parametros::inteiro("endlinechar"), cru: false, chamadas: 0, em_csname: 0, caixas: HashMap::new(), caixas_abertas: Vec::new(), condicionais: Vec::new(), dados_das_fontes: HashMap::new(), leituras: HashMap::new(), limite_de_chamadas: 20_000_000, parou_no_limite: false, saida: Vec::new(), avisos: Vec::new(), nome_do_trabalho: "texput".into() }
    }

    /// Põe um texto na entrada (o arquivo principal, ou um `\input`).
    pub fn ler(&mut self, texto: &str) {
        self.entrada.push(Fonte::Arquivo(Leitor::novo(texto)));
    }

    /// Lê toda a entrada; o que não é do motor vai para a `saida`.
    pub fn executar(&mut self) {
        while let Some(t) = self.token_x() {
            self.comando(t);
        }
    }

    pub fn categoria(&self, c: char) -> Cat {
        self.cats.get(&c).copied().unwrap_or_else(|| Cat::inicial(c))
    }

    /// O próximo token, sem expandir. Conta as chaves (o `align_state`); o `&`/`\cr` com ele em zero encerra a
    /// célula do alinhamento (o `get_next` do TeX).
    pub(crate) fn token(&mut self) -> Option<Token> {
        loop {
            let t = self.token_bruto()?;
            match t {
                Token::Car(_, Cat::Abre) => self.estado_alinhamento += 1,
                Token::Car(_, Cat::Fecha) => self.estado_alinhamento -= 1,
                _ => {}
            }
            if self.estado_alinhamento == 0 && !self.alinhamentos.is_empty() {
                if let Some(fim) = self.tab_ou_cr(&t) {
                    self.inserir_v(fim);
                    continue;
                }
            }
            return Some(t);
        }
    }

    fn token_bruto(&mut self) -> Option<Token> {
        self.cru = false;
        let fim = self.fim_de_linha;
        loop {
            let cats = &self.cats;
            let cat = |c: char| cats.get(&c).copied().unwrap_or_else(|| Cat::inicial(c));
            match self.entrada.last_mut()? {
                Fonte::Arquivo(l) => {
                    l.fim = fim;
                    if let Some(t) = l.proximo(&cat) {
                        return Some(t);
                    }
                }
                Fonte::Lista(v, i) | Fonte::Gabarito(v, i) => {
                    if let Some(t) = v.get(*i) {
                        *i += 1;
                        return Some(t.clone());
                    }
                }
                Fonte::Cru(t) => {
                    let t = t.clone();
                    self.entrada.pop();
                    self.cru = true;
                    return Some(t);
                }
            }
            self.fim_da_fonte();
        }
    }

    /// Tira a fonte do topo, lida até o fim; a parte `u` do gabarito, ao acabar, abre a célula para o `&`.
    fn fim_da_fonte(&mut self) {
        if let Some(Fonte::Gabarito(..)) = self.entrada.pop() {
            if self.estado_alinhamento > 500_000 {
                self.estado_alinhamento = 0;
            }
        }
    }

    /// O próximo token depois de expandir o que se expande.
    pub(crate) fn token_x(&mut self) -> Option<Token> {
        loop {
            let t = self.token()?;
            if self.cru || !self.expandir(&t) {
                return Some(t);
            }
        }
    }

    /// Devolve tokens já lidos para a entrada (o `back_input` do TeX: as chaves deles saem da conta do
    /// `align_state`, porque serão lidas de novo).
    pub(crate) fn devolver(&mut self, tokens: Vec<Token>) {
        self.descontar(&tokens);
        self.tirar_listas_lidas(true);
        if !tokens.is_empty() {
            self.entrada.push(Fonte::Lista(tokens, 0));
        }
    }

    /// Põe na entrada uma lista nova (o corpo de uma macro, o resultado do `\the`), que ainda não foi lida.
    pub(crate) fn inserir(&mut self, tokens: Vec<Token>) {
        self.tirar_listas_lidas(false);
        if !tokens.is_empty() {
            self.entrada.push(Fonte::Lista(tokens, 0));
        }
    }

    /// A parte `u` do gabarito de uma célula.
    pub(crate) fn inserir_gabarito(&mut self, u: Vec<Token>) {
        self.tirar_listas_lidas(false);
        self.entrada.push(Fonte::Gabarito(u, 0));
    }

    fn descontar(&mut self, tokens: &[Token]) {
        for t in tokens {
            match t {
                Token::Car(_, Cat::Abre) => self.estado_alinhamento -= 1,
                Token::Car(_, Cat::Fecha) => self.estado_alinhamento += 1,
                _ => {}
            }
        }
    }

    /// As listas já lidas até o fim saem da pilha antes de outra entrar: num laço de macros a pilha não cresce a
    /// cada volta. No `back_input` (`devolver`), também a parte `u` do gabarito que acabou, como no TeX.
    fn tirar_listas_lidas(&mut self, gabarito: bool) {
        loop {
            match self.entrada.last() {
                Some(Fonte::Lista(v, i)) if *i >= v.len() => {}
                Some(Fonte::Gabarito(v, i)) if gabarito && *i >= v.len() => {}
                _ => return,
            }
            self.fim_da_fonte();
        }
    }

    pub(crate) fn devolver_cru(&mut self, t: Token) {
        self.descontar(std::slice::from_ref(&t));
        self.tirar_listas_lidas(true);
        self.entrada.push(Fonte::Cru(t));
    }

    pub fn significado(&self, t: &Token) -> Option<Sig> {
        match t {
            Token::Cs(n) => self.sig.get(n).cloned(),
            Token::Car(..) => None,
        }
    }

    /// Expande `t` uma vez, se ele se expande.
    pub(crate) fn expandir(&mut self, t: &Token) -> bool {
        match self.significado(t) {
            Some(Sig::Macro(m)) => {
                self.chamadas += 1;
                if self.chamadas > self.limite_de_chamadas {
                    self.parou_no_limite = true;
                    self.entrada.clear();
                    return true;
                }
                self.chamar(&m);
                true
            }
            Some(Sig::Prim(p)) if p.expansiva() => {
                self.primitiva_expansiva(p, t);
                true
            }
            _ => false,
        }
    }

    fn primitiva_expansiva(&mut self, p: Prim, t: &Token) {
        match p {
            Prim::Expandafter => {
                let (Some(a), Some(b)) = (self.token(), self.token()) else { return };
                if !self.expandir(&b) {
                    self.devolver(vec![b]);
                }
                self.devolver(vec![a]);
            }
            Prim::Noexpand => {
                if let Some(t) = self.token() {
                    self.devolver_cru(t);
                }
            }
            Prim::Csname => self.csname(),
            Prim::String => {
                if let Some(t) = self.token() {
                    let v = self.como_caracteres(std::slice::from_ref(&t), false);
                    self.inserir(v);
                }
            }
            Prim::Number | Prim::Romannumeral | Prim::The => self.valor(p),
            Prim::Se(teste) => self.se(teste),
            Prim::Else => self.fim_do_ramo("else", t),
            Prim::Or => self.fim_do_ramo("or", t),
            Prim::Fi => self.fi(t),
            Prim::Input => self.input(),
            Prim::Meaning => {
                if let Some(t) = self.token() {
                    let texto = self.texto_do_significado(&t);
                    self.inserir(caracteres(&texto));
                }
            }
            Prim::Revisao(r) => self.inserir(caracteres(r)),
            Prim::Expanded => {
                let v = self.expandido();
                self.inserir(v);
            }
            Prim::Jobname => {
                let v = caracteres(&self.nome_do_trabalho);
                self.inserir(v);
            }
            Prim::Filesize => {
                let nome = crate::token::como_texto(&self.expandido());
                if let Some(t) = self.abrir_arquivo(&nome.trim().replace('"', "")) {
                    self.inserir(caracteres(&t.len().to_string()));
                }
            }
            // `\strcmp{a}{b}`: -1, 0 ou 1, comparando os dois textos expandidos.
            Prim::Strcmp => {
                let a = self.expandido();
                let b = self.expandido();
                let (a, b) = (self.como_caracteres(&a, true), self.como_caracteres(&b, true));
                let v = match crate::token::como_texto(&a).cmp(&crate::token::como_texto(&b)) {
                    std::cmp::Ordering::Less => "-1",
                    std::cmp::Ordering::Equal => "0",
                    std::cmp::Ordering::Greater => "1",
                };
                self.inserir(caracteres(v));
            }
            Prim::Detokenize => {
                let v = self.texto_geral();
                let v = self.como_caracteres(&v, true);
                self.inserir(v);
            }
            // Fora do `\edef`, os tokens seguem como se o `\unexpanded` não estivesse lá.
            Prim::Unexpanded => {
                let v = self.texto_geral();
                self.inserir(v);
            }
            // `\unless\ifx…`: o ramo do contrário (o `\unless\ifcase` não existe no e-TeX).
            Prim::Unless => match self.token().and_then(|t| self.significado(&t)) {
                Some(Sig::Prim(Prim::Se(teste))) if teste != crate::condicionais::Teste::Caso => self.se_nao(teste),
                _ => {}
            },
            Prim::Endinput => {
                if let Some(Fonte::Arquivo(l)) = self.entrada.iter_mut().rev().find(|f| matches!(f, Fonte::Arquivo(_))) {
                    l.encerrar();
                }
            }
            _ => {}
        }
    }

    /// Os tokens escritos como caracteres (o `\string`, o `\detokenize`), com o `\escapechar` antes do nome
    /// (nenhum se ele está fora dos caracteres); `espaco`: o espaço depois de uma palavra de controle.
    pub(crate) fn como_caracteres(&self, tokens: &[Token], espaco: bool) -> Vec<Token> {
        let escape = self.escape();
        let mut texto = String::new();
        for t in tokens {
            match t {
                Token::Car(c, _) => texto.push(*c),
                Token::Cs(n) if Token::ativo_de(n).is_some() => texto.push_str(&n[1..]),
                Token::Cs(n) => {
                    texto.extend(escape);
                    texto.push_str(n);
                    // Como o `print_cs` do TeX: o espaço vem depois de um nome de mais de um caractere ou de uma letra.
                    if espaco && (n.chars().nth(1).is_some() || n.chars().next().is_some_and(|c| self.categoria(c) == Cat::Letra)) {
                        texto.push(' ');
                    }
                }
            }
        }
        caracteres(&texto)
    }

    /// O `{…}` expandido como no `\edef` (o `\expanded`, o `\strcmp`).
    pub(crate) fn expandido(&mut self) -> Vec<Token> {
        match self.token_x_sem_espaco() {
            Some(t) if t.e(Cat::Abre) => {}
            t => {
                self.devolver(t.into_iter().collect());
                return Vec::new();
            }
        }
        let mut v = Vec::new();
        let mut nivel = 0usize;
        while let Some(t) = self.token_x_no_edef() {
            if t.e(Cat::Fecha) && !self.cru {
                if nivel == 0 {
                    break;
                }
                nivel -= 1;
            } else if t.e(Cat::Abre) && !self.cru {
                nivel += 1;
            }
            v.push(t);
        }
        v
    }

    /// `\font\x=nome [at medida | scaled n]`, e o que se guarda numa fonte: `\hyphenchar\x=n`, `\skewchar`,
    /// `\fontdimen n\x=medida` (sempre globais, como no TeX; o expl3 guarda os `intarray` assim). O
    /// `\textfont n=\x` é lido e descartado.
    fn fonte(&mut self, p: Prim) {
        let global = std::mem::take(&mut self.global);
        match p {
            Prim::Font => {
                let Some(Token::Cs(nome)) = self.token() else { return };
                self.igual_opcional();
                let mut arquivo = String::new();
                while let Some(t) = self.token_x() {
                    match t {
                        Token::Car(c, k) if k != Cat::Espaco => arquivo.push(c),
                        Token::Car(..) => break,
                        t => {
                            self.devolver(vec![t]);
                            break;
                        }
                    }
                }
                // A mesma fonte no mesmo tamanho é a mesma (com os mesmos `\fontdimen`), como no TeX.
                if self.palavra_chave("at") {
                    let at = self.medida();
                    arquivo.push_str(&format!(" at {}pt", crate::numeros::pontos(at)));
                } else if self.palavra_chave("scaled") {
                    let n = self.inteiro();
                    arquivo.push_str(&format!(" scaled {n}"));
                }
                self.global = global;
                self.definir(nome, Sig::Fonte(arquivo.into()));
            }
            Prim::FonteDaFamilia(_) => {
                let _ = self.inteiro();
                self.igual_opcional();
                let _ = self.token_x();
            }
            _ => {
                let chave = self.chave_da_fonte(p);
                self.igual_opcional();
                let v = if p == Prim::Fontdimen { self.medida() } else { self.inteiro() };
                self.dados_das_fontes.insert(chave, v);
            }
        }
    }

    /// A fonte e o dado do `\hyphenchar\x`, `\skewchar\x` ou `\fontdimen n\x` (lidos da entrada).
    pub(crate) fn chave_da_fonte(&mut self, p: Prim) -> (Rc<str>, i64) {
        let dado = match p {
            Prim::NumeroDaFonte(k) => k,
            _ => self.inteiro(),
        };
        let fonte = match self.token_x().and_then(|t| self.significado(&t)) {
            Some(Sig::Fonte(f)) => f,
            _ => "nullfont".into(),
        };
        (fonte, dado)
    }

    /// O valor de `\hyphenchar\x`, `\skewchar\x` ou `\fontdimen n\x` (zero se nunca foi dado).
    pub(crate) fn valor_da_fonte(&mut self, p: Prim) -> i64 {
        let chave = self.chave_da_fonte(p);
        self.dados_das_fontes.get(&chave).copied().unwrap_or(0)
    }

    /// `\openin n = arquivo`, `\closein n`, `\read n to \x` (uma linha do arquivo vira o corpo de `\x`;
    /// sem arquivo, `\x` fica vazio).
    fn leitura(&mut self, p: Prim) {
        let global = std::mem::take(&mut self.global);
        let n = u32::try_from(self.inteiro()).unwrap_or(u32::MAX);
        match p {
            Prim::Openin => {
                self.igual_opcional();
                let nome = self.nome_de_arquivo();
                let texto = self.abrir_arquivo(&nome);
                match texto {
                    Some(t) => self.leituras.insert(n, t.lines().rev().map(String::from).collect()),
                    None => self.leituras.remove(&n),
                };
            }
            Prim::Closein => {
                self.leituras.remove(&n);
            }
            _ => {
                self.palavra_chave("to");
                // O nome é lido sem expandir (o `get_r_token` do TeX): na segunda leitura ele já é uma macro.
                let mut t = self.token();
                while t.as_ref().is_some_and(|t| t.e(Cat::Espaco)) {
                    t = self.token();
                }
                let Some(Token::Cs(nome)) = t else { return };
                // shortcut: uma linha por `\read` (o TeX junta linhas até as chaves fecharem).
                // A leitura que encontra o fim dá a linha vazia e fecha o arquivo (só então o `\ifeof` é verdade).
                let linha = self.leituras.get_mut(&n).and_then(Vec::pop);
                if linha.is_none() {
                    self.leituras.remove(&n);
                }
                let linha = linha.unwrap_or_default();
                let corpo = if p == Prim::Readline {
                    let cat = |c: char| if c == ' ' { Cat::Espaco } else { Cat::Outro };
                    linha.chars().chain(self.fim_de_linha).map(|c| crate::macros::Item::T(Token::Car(c, cat(c)))).collect()
                } else {
                    // Com o `\n`, a linha vazia também é uma linha (e o `\endlinechar` dela dá o `\par`).
                    let mut leitor = Leitor::novo(&format!("{linha}\n"));
                    leitor.fim = self.fim_de_linha;
                    let cats = &self.cats;
                    let cat = |c: char| cats.get(&c).copied().unwrap_or_else(|| Cat::inicial(c));
                    std::iter::from_fn(|| leitor.proximo(&cat)).map(crate::macros::Item::T).collect()
                };
                self.global = global;
                self.definir(nome, Sig::Macro(Rc::new(Macro { corpo, ..Macro::default() })));
            }
        }
    }

    /// O nome de um arquivo: `{nome}`, ou os caracteres até um espaço (expandidos). As aspas, como no
    /// TeX Live, saem do nome e deixam o espaço entrar (`\openin1"expl3.ltx" `).
    pub(crate) fn nome_de_arquivo(&mut self) -> String {
        let mut nome = String::new();
        let mut t = self.token_x_sem_espaco();
        if t.as_ref().is_some_and(|t| t.e(Cat::Abre)) {
            while let Some(t) = self.token_x() {
                match t {
                    t if t.e(Cat::Fecha) => break,
                    Token::Car('"', _) => {}
                    Token::Car(c, _) => nome.push(c),
                    Token::Cs(_) => {}
                }
            }
            return nome;
        }
        let mut aspas = false;
        while let Some(Token::Car(c, k)) = t {
            if k == Cat::Espaco && !aspas {
                return nome;
            }
            if c == '"' {
                aspas = !aspas;
            } else {
                nome.push(c);
            }
            t = self.token_x();
        }
        self.devolver(t.into_iter().collect());
        nome
    }

    /// A linha do arquivo que está sendo lido (o `\inputlineno`; zero fora de arquivo).
    pub(crate) fn linha_atual(&self) -> i64 {
        self.entrada.iter().rev().find_map(|f| if let Fonte::Arquivo(l) = f { Some(l.linha()) } else { None }).map_or(0, |n| i64::try_from(n).unwrap_or(0))
    }

    /// O `\meaning` da sequência de controle `nome`.
    pub fn significado_de(&self, nome: &str) -> String {
        self.texto_do_significado(&Token::Cs(nome.into()))
    }

    /// Os nomes das sequências de controle que são macros agora.
    pub fn nomes_de_macros(&self) -> Vec<String> {
        self.sig.iter().filter(|(_, s)| matches!(s, Sig::Macro(_))).map(|(n, _)| n.to_string()).collect()
    }

    /// O próximo token expandido que não é espaço.
    pub(crate) fn token_x_sem_espaco(&mut self) -> Option<Token> {
        let mut t = self.token_x();
        while t.as_ref().is_some_and(|t| self.espaco(t)) {
            t = self.token_x();
        }
        t
    }

    /// O `{…}` do `\detokenize`/`\unexpanded` (a chave de abrir pode vir de uma macro), sem expandir dentro.
    pub(crate) fn texto_geral(&mut self) -> Vec<Token> {
        match self.token_x_sem_espaco() {
            Some(t) if t.e(Cat::Abre) => self.grupo_ate_fechar(),
            Some(t) => {
                self.devolver(vec![t]);
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    /// `\csname … \endcsname`: o nome, com os tokens expandidos; o que não existia vira `\relax`.
    fn csname(&mut self) {
        let nome = self.nome_ate_endcsname();
        let nome: Rc<str> = nome.into();
        // O `\relax` do nome novo é local, como no TeX (o fim do grupo o desfaz). Sem passar pelo `atribuir`:
        // um `\global` pendente (`\global\expandafter\let\csname…`) é do comando, não deste nome.
        if !self.sig.contains_key(&nome) {
            let chave = Chave::Sig(nome.clone());
            if let Some(g) = self.salvos.last_mut() {
                g.valores.entry(chave).or_insert(Valor::Sig(None));
            }
            self.sig.insert(nome.clone(), Sig::Prim(Prim::Relax));
        }
        self.devolver(vec![Token::Cs(nome)]);
    }

    /// Um token que não se expande: as atribuições acontecem; o resto vai para a saída.
    fn comando(&mut self, t: Token) {
        let s = self.significado(&t);
        if self.mudar_de_modo(&t, s.as_ref()) {
            return;
        }
        if t.e(Cat::Matematica) || matches!(s, Some(Sig::Car(_, Cat::Matematica))) {
            return self.cifrao(Token::Car('$', Cat::Matematica));
        }
        match s {
            Some(Sig::Prim(p)) => self.primitiva(p, t),
            Some(Sig::Registro(tipo, n)) => self.atribuir_registro(tipo, n),
            Some(Sig::Car(c, k)) => self.saida_de(Token::Car(c, k)),
            Some(Sig::Fonte(_)) => self.saida_de(t),
            Some(Sig::Constante(Prim::Chardef, v)) => self.saida_de(Token::Car(char::from_u32(u32::try_from(v).unwrap_or(0)).unwrap_or('\0'), Cat::Outro)),
            _ => self.saida_de(t),
        }
    }

    pub(crate) fn saida_de(&mut self, t: Token) {
        self.global = false;
        self.protegida = false;
        self.longa = false;
        self.imediato = false;
        if t.e(Cat::Abre) {
            let tipo = if matches!(self.modo().0, crate::modos::Modo::Matematica | crate::modos::Modo::Destaque) { crate::modos::MATEMATICA } else { crate::modos::SIMPLES };
            self.abrir_grupo(tipo, None);
        } else if t.e(Cat::Fecha) {
            if self.salvos.last().is_some_and(|g| g.tipo == crate::modos::SEM_ALINHAMENTO) {
                return self.fim_do_noalign();
            }
            if self.fechar_caixa() {
                return;
            }
            self.fechar_grupo();
        }
        self.saida.push(t);
    }

    fn primitiva(&mut self, p: Prim, t: Token) {
        match p {
            Prim::Def | Prim::Gdef | Prim::Edef | Prim::Xdef => {
                self.global |= matches!(p, Prim::Gdef | Prim::Xdef);
                self.definir_macro(matches!(p, Prim::Edef | Prim::Xdef));
            }
            Prim::Let => self.let_(),
            Prim::Global => self.global = true,
            Prim::Protected => self.protegida = true,
            // Os prefixos que não mudam o que o motor faz.
            Prim::Long => self.longa = true,
            Prim::Immediate => self.imediato = true,
            Prim::Outer => {}
            // O texto vai para o terminal ou para um arquivo: aqui, fora.
            Prim::Write | Prim::Message | Prim::Errmessage | Prim::Openout | Prim::Closeout => self.escrita(p),
            Prim::Hifenizacao(_) => {
                let _ = self.texto_geral();
            }
            Prim::Relax | Prim::Endcsname => {}
            Prim::Countdef | Prim::Advance | Prim::Multiply | Prim::Divide | Prim::Catcode | Prim::Dimendef | Prim::Skipdef | Prim::Muskipdef | Prim::Toksdef => self.atribuicao_numerica(p),
            _ if p.tabela().is_some() => self.atribuicao_numerica(p),
            Prim::Openin | Prim::Closein | Prim::Read | Prim::Readline => self.leitura(p),
            Prim::Font | Prim::FonteDaFamilia(_) | Prim::NumeroDaFonte(_) | Prim::Fontdimen => self.fonte(p),
            Prim::Espacar(tipo, nome) => self.espacar(tipo, nome),
            Prim::Uppercase | Prim::Lowercase => self.caixa(p == Prim::Uppercase),
            Prim::Begingroup => self.abrir_grupo(crate::modos::SEMI_SIMPLES, None),
            Prim::Endgroup => self.fechar_grupo(),
            Prim::Chardef | Prim::Mathchardef => {
                let global = std::mem::take(&mut self.global);
                let Some(Token::Cs(nome)) = self.token() else { return };
                self.igual_opcional();
                let v = self.inteiro();
                self.global = global;
                self.definir(nome, Sig::Constante(p, v));
            }
            Prim::Futurelet => {
                let (Some(Token::Cs(nome)), Some(a), Some(b)) = (self.token(), self.token(), self.token()) else { return };
                let valor = self.significado_do_token(&b);
                self.devolver(vec![a, b]);
                self.atribuir(Chave::Sig(nome), Valor::Sig(valor));
            }
            Prim::Afterassignment => self.depois_da_atribuicao = self.token(),
            Prim::Setbox => self.setbox(),
            Prim::FazerCaixa(_) | Prim::UsarCaixa(0 | 1) | Prim::Vsplit | Prim::Lastbox => {
                self.devolver(vec![t]);
                self.ler_caixa(crate::caixas::Destino::Saida);
            }
            Prim::UsarCaixa(k) => self.usar_caixa(k),
            Prim::Mover(_) => {
                let _ = self.medida();
                self.ler_caixa(crate::caixas::Destino::Saida);
            }
            Prim::Regra(nome) => self.regra(Token::Cs(nome.into())),
            Prim::Ignorespaces => {
                if let Some(t) = self.token_x_sem_espaco() {
                    self.devolver(vec![t]);
                }
            }
            Prim::Char => {
                let c = char::from_u32(u32::try_from(self.inteiro()).unwrap_or(0)).unwrap_or('\0');
                self.saida_de(Token::Car(c, Cat::Outro));
            }
            Prim::Desfazer(tipo) => {
                let ultimo = self.saida.last().filter(|_| self.saida.len() > self.caixas_abertas.last().map_or(0, |a| a.inicio));
                let sai = match (tipo, ultimo) {
                    ("skip", Some(Token::Car(_, Cat::Espaco))) => true,
                    ("skip", Some(Token::Cs(n))) => matches!(&**n, "hskip" | "vskip" | "hfil" | "hfill" | "hss" | "hfilneg" | "vfil" | "vfill" | "vss" | "vfilneg"),
                    (_, Some(Token::Cs(n))) => &**n == tipo,
                    _ => false,
                };
                if sai {
                    self.saida.pop();
                }
            }
            Prim::Par => self.par(),
            Prim::Recuo(_) => self.recuo(),
            Prim::Insercao(nome) => self.insercao(nome),
            Prim::Fim(_) => self.encerrar(),
            Prim::Alinhar(vertical) => self.alinhar(vertical),
            Prim::FimDaCelula => self.fim_da_celula(),
            Prim::Special(_) => {
                let v = self.expandido();
                self.saida.push(Token::Cs(nome_da_primitiva(p).into()));
                self.saida.push(Token::Car('{', Cat::Abre));
                self.saida.extend(v);
                self.saida.push(Token::Car('}', Cat::Fecha));
            }
            Prim::Aftergroup => {
                if let (Some(t), Some(g)) = (self.token(), self.salvos.last_mut()) {
                    g.depois.push(t);
                }
            }
            // Pelo nome da primitiva (o `\tex_par:D` do expl3 sai como `\par`).
            _ => self.saida_de(Token::Cs(nome_da_primitiva(p).into())),
        }
    }

    /// `\hskip`, `\kern`, `\penalty`…: o valor é lido; o comando vai para a saída.
    fn espacar(&mut self, tipo: Tipo, nome: &'static str) {
        let v = match tipo {
            Tipo::Espaco | Tipo::Mu => self.espacamento(),
            Tipo::Medida => self.medida(),
            _ => self.inteiro(),
        };
        self.saida_de(Token::Cs(nome.into()));
        // A quebra de página forçada na lista de fora: no TeX a página sai ali (com os `\write` dela).
        if tipo == Tipo::Contador && v <= -10_000 && self.modo() == (crate::modos::Modo::Vertical, false) {
            self.fazer_as_escritas_adiadas();
        }
    }

    /// `\let\a=\b` (ou `\let\a=x`): `\a` passa a ser o que `\b` é agora.
    fn let_(&mut self) {
        let Some(Token::Cs(nome)) = self.token() else { return };
        // O `=` e um espaço depois dele, lidos sem expandir (o `\let\a\iffalse` copia o `\iffalse`, não o executa).
        let mut alvo = self.token();
        while alvo.as_ref().is_some_and(|t| t.e(Cat::Espaco)) {
            alvo = self.token();
        }
        if alvo == Some(Token::Car('=', Cat::Outro)) {
            alvo = self.token();
            if alvo.as_ref().is_some_and(|t| t.e(Cat::Espaco)) {
                alvo = self.token();
            }
        }
        let valor = alvo.and_then(|t| self.significado_do_token(&t));
        self.atribuir(Chave::Sig(nome), Valor::Sig(valor));
    }

    /// O que o `\let` copia de um token: o caractere, ou o significado da sequência.
    pub(crate) fn significado_do_token(&self, t: &Token) -> Option<Sig> {
        match t {
            Token::Car(c, k) => Some(Sig::Car(*c, *k)),
            t => self.significado(t),
        }
    }

    /// Muda um valor; local ao grupo, ou em todos os níveis com `\global`.
    pub(crate) fn atribuir(&mut self, chave: Chave, valor: Valor) {
        if std::mem::take(&mut self.global) {
            // Os valores guardados pelos grupos abertos passam a ser este (o fim deles não o desfaz).
            for g in &mut self.salvos {
                if let Some(v) = g.valores.get_mut(&chave) {
                    *v = valor.clone();
                }
            }
        } else if self.salvos.last().is_some_and(|g| !g.valores.contains_key(&chave)) {
            // Só o valor de antes da primeira mudança neste nível volta no fim dele (o `eq_level` do TeX):
            // um laço de atribuições locais num grupo não faz a pilha crescer.
            let antigo = self.ler_valor(&chave);
            if let Some(g) = self.salvos.last_mut() {
                g.valores.insert(chave.clone(), antigo);
            }
        }
        self.escrever(chave, valor);
        if let Some(t) = self.depois_da_atribuicao.take() {
            self.devolver(vec![t]);
        }
    }

    fn ler_valor(&self, chave: &Chave) -> Valor {
        match chave {
            Chave::Sig(n) => Valor::Sig(self.sig.get(n).cloned()),
            Chave::Cat(c) => Valor::Cat(self.cats.get(c).copied()),
            Chave::Reg(Tipo::Tokens, n) => Valor::Toks(self.listas.get(n).cloned().unwrap_or_default()),
            Chave::Reg(t, n) => Valor::Num(self.numero_de(*t, *n)),
            Chave::Caixa(n) => Valor::Caixa(self.caixas.get(n).cloned()),
        }
    }

    fn escrever(&mut self, chave: Chave, valor: Valor) {
        match (chave, valor) {
            (Chave::Sig(n), Valor::Sig(Some(s))) => {
                self.sig.insert(n, s);
            }
            (Chave::Sig(n), Valor::Sig(None)) => {
                self.sig.remove(&n);
            }
            (Chave::Cat(c), Valor::Cat(Some(k))) => {
                self.cats.insert(c, k);
            }
            (Chave::Cat(c), Valor::Cat(None)) => {
                self.cats.remove(&c);
            }
            (Chave::Reg(_, n), Valor::Toks(v)) => {
                self.listas.insert(n, v);
            }
            (Chave::Reg(t, n), Valor::Num(v)) => {
                if (t, n) == self.chave_do_fim {
                    self.fim_de_linha = u32::try_from(v).ok().and_then(char::from_u32);
                }
                self.numeros.insert((t, n), v);
            }
            (Chave::Caixa(n), Valor::Caixa(Some(c))) => {
                self.caixas.insert(n, c);
            }
            (Chave::Caixa(n), Valor::Caixa(None)) => {
                self.caixas.remove(&n);
            }
            _ => {}
        }
    }

    pub(crate) fn fechar_grupo(&mut self) {
        if let Some(g) = self.salvos.pop() {
            for (k, v) in g.valores {
                self.escrever(k, v);
            }
            if let Some(n) = g.modos {
                self.modos.truncate(n);
            }
            self.devolver(g.depois);
        }
    }

    /// `\input arquivo` ou `\input{arquivo}`: o texto dele entra aqui (com `.tex` se o nome não acha).
    fn input(&mut self) {
        let nome = self.nome_de_arquivo();
        let texto = self.abrir_arquivo(&nome);
        if let Some(texto) = texto {
            self.ler(&texto);
        }
    }

    /// `\uppercase{…}`/`\lowercase{…}`: as letras do grupo trocam de caixa (as sequências de controle não).
    fn caixa(&mut self, maiusculas: bool) {
        let mut t = self.token_x();
        while t.as_ref().is_some_and(|t| t.e(Cat::Espaco)) {
            t = self.token_x();
        }
        if !t.is_some_and(|t| t.e(Cat::Abre)) {
            return;
        }
        let grupo = self.grupo_ate_fechar();
        // O `\lccode`/`\uccode` do caractere; zero: fica como está. Os ativos também trocam (o `\lowercase{~}`).
        let tabela = if maiusculas { Tipo::Uccode } else { Tipo::Lccode };
        let trocar = |c: char| u32::try_from(self.numero_de(tabela, u32::from(c))).ok().filter(|&n| n != 0).and_then(char::from_u32).unwrap_or(c);
        let v = grupo.into_iter().map(|t| match t {
            Token::Car(c, k) => Token::Car(trocar(c), k),
            Token::Cs(n) if Token::ativo_de(&n).is_some() => Token::ativo(Token::ativo_de(&n).map_or('\0', trocar)),
            t => t,
        }).collect();
        self.inserir(v);
    }

    pub(crate) fn definir(&mut self, nome: Rc<str>, s: Sig) {
        self.atribuir(Chave::Sig(nome), Valor::Sig(Some(s)));
    }
}

#[cfg(test)]
mod testes {
    /// Cada primitiva tem o seu valor: o `\meaning` e o `\ifx` não confundem duas (o `\vskip` não é o `\hskip`).
    #[test]
    fn cada_primitiva_tem_o_seu_nome() {
        for &(n, p) in super::PRIMITIVAS {
            assert_eq!(super::nome_da_primitiva(p), n);
        }
    }
}
