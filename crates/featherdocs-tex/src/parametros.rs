//! Os parâmetros internos do TeX (`\tolerance`, `\parindent`, `\baselineskip`, `\everypar`…) e as tabelas
//! de códigos por caractere (`\lccode`, `\uccode`, `\sfcode`, `\mathcode`, `\delcode`).
//!
//! Um parâmetro é um registrador com nome, num índice que os `\count n` do documento não alcançam:
//! `\the`, a atribuição, o `\advance` e o escopo dos grupos valem sem código à parte.

use std::collections::HashMap;
use std::rc::Rc;

use crate::motor::{Sig, Tipo};

/// Onde os parâmetros começam (os registradores do e-TeX vão até 32767).
pub const BASE: u32 = 1 << 20;

const INTEIROS: &[&str] = &[
    "pretolerance", "tolerance", "linepenalty", "hyphenpenalty", "exhyphenpenalty", "clubpenalty", "widowpenalty",
    "displaywidowpenalty", "brokenpenalty", "binoppenalty", "relpenalty", "predisplaypenalty", "postdisplaypenalty",
    "interlinepenalty", "doublehyphendemerits", "finalhyphendemerits", "adjdemerits", "mag", "delimiterfactor", "looseness",
    "time", "day", "month", "year", "showboxbreadth", "showboxdepth", "hbadness", "vbadness", "pausing", "tracingonline",
    "tracingmacros", "tracingstats", "tracingparagraphs", "tracingpages", "tracingoutput", "tracinglostchars",
    "tracingcommands", "tracingrestores", "uchyph", "outputpenalty", "maxdeadcycles", "hangafter", "floatingpenalty",
    "globaldefs", "fam", "escapechar", "defaulthyphenchar", "defaultskewchar", "endlinechar", "newlinechar", "language",
    "lefthyphenmin", "righthyphenmin", "holdinginserts", "errorcontextlines",
    // e-TeX
    "tracingassigns", "tracinggroups", "tracingifs", "tracingscantokens", "tracingnesting", "predisplaydirection",
    "lastlinefit", "savingvdiscards", "savinghyphcodes", "tracingstacklevels",
    // pdfTeX
    "pdfoutput", "pdfcompresslevel", "pdfobjcompresslevel", "pdfdecimaldigits", "pdfimageresolution", "pdfpkresolution",
    "pdfminorversion", "pdfmajorversion", "pdfuniqueresname", "pdfadjustspacing", "pdfprotrudechars", "pdftracingfonts",
    "pdfdraftmode", "pdfgentounicode", "pdfinclusionerrorlevel", "pdfprependkern", "pdfappendkern", "pdfinclusioncopyfonts",
    "pdfforcepagebox", "pdfoptionalwaysusepdfpagebox", "pdfsuppresswarningdupdest", "pdfsuppresswarningpagegroup",
    "pdfsuppressptexinfo", "pdfomitcharset", "pdfomitinfodict", "pdfomitprocset", "pdfimagehicolor", "pdfimageapplygamma",
    "pdfimagegamma", "pdfadjustinterwordglue", "pdfgamma", "pdfsuppresswarningdupmap", "pdfptexuseunderscore", "pdfinfoomitdate",
    "pdfnobuiltintounicode", "pdftrailerid", "pdfpagebox", "ignoreprimitiveerror", "interactionmode", "partokencontext", "showstream",
    "synctex", "TeXXeTstate",
    // As quantidades internas que o compositor mudaria; aqui ficam no valor que se atribui (ou no inicial).
    "deadcycles", "insertpenalties", "prevgraf", "spacefactor", "lastpenalty", "badness", "lastnodetype", "pdfshellescape",
    "currentiftype", "currentifbranch", "pdflastxpos", "pdflastypos", "pdfelapsedtime", "pdfrandomseed", "pdflastobj",
    "pdflastxform", "pdflastximage", "pdflastximagepages", "pdflastximagecolordepth", "pdflastannot", "pdflastlink", "pdfretval",
];

const MEDIDAS: &[&str] = &[
    "parindent", "mathsurround", "lineskiplimit", "hsize", "vsize", "maxdepth", "splitmaxdepth", "boxmaxdepth", "hfuzz",
    "vfuzz", "delimitershortfall", "nulldelimiterspace", "scriptspace", "predisplaysize", "displaywidth", "displayindent",
    "overfullrule", "hangindent", "hoffset", "voffset", "emergencystretch",
    // pdfTeX
    "pdfpagewidth", "pdfpageheight", "pdfhorigin", "pdfvorigin", "pdflinkmargin", "pdfdestmargin", "pdfthreadmargin", "pdfpxdimen",
    "pdfignoreddimen", "pdfeachlineheight", "pdfeachlinedepth", "pdffirstlineheight", "pdflastlinedepth",
    "prevdepth", "pagegoal", "pagetotal", "pagedepth", "pagestretch", "pagefilstretch", "pagefillstretch", "pagefilllstretch",
    "pageshrink", "lastkern",
];

const ESPACOS: &[&str] = &[
    "lineskip", "baselineskip", "parskip", "abovedisplayskip", "belowdisplayskip", "abovedisplayshortskip",
    "belowdisplayshortskip", "leftskip", "rightskip", "topskip", "splittopskip", "tabskip", "spaceskip", "xspaceskip",
    "parfillskip", "thinmuskip", "medmuskip", "thickmuskip", "lastskip",
];

const TOKENS: &[&str] = &["output", "everypar", "everymath", "everydisplay", "everyhbox", "everyvbox", "everyjob", "everycr", "errhelp", "everyeof", "pdfpkmode"];

/// Os nomes dos parâmetros, cada um como um registrador; e os valores iniciais do INITEX que não são zero.
pub fn registrar(sig: &mut HashMap<Rc<str>, Sig>, numeros: &mut HashMap<(Tipo, u32), i64>) {
    for (tipo, nomes) in [(Tipo::Contador, INTEIROS), (Tipo::Medida, MEDIDAS), (Tipo::Espaco, ESPACOS), (Tipo::Tokens, TOKENS)] {
        for (i, nome) in nomes.iter().enumerate() {
            sig.insert((*nome).into(), Sig::Registro(tipo, BASE + u32::try_from(i).unwrap_or(0)));
        }
    }
    let inteiros = [("escapechar", 92), ("endlinechar", 13), ("mag", 1000), ("tolerance", 10000), ("maxdeadcycles", 25), ("hangafter", 1)];
    // Os do pdfTeX, como no `pdftex -ini` (as medidas em sp: 72.27pt e 1.00375pt).
    let pdftex = [("pdfcompresslevel", 9), ("pdfdecimaldigits", 3), ("pdfimageresolution", 72), ("pdfminorversion", 4), ("pdfmajorversion", 1), ("pdfimagegamma", 2200), ("pdfgamma", 1000), ("showstream", -1),
        // A lista vertical vazia: `\lastnodetype` -1; o shell escape restrito do TeX Live: 2.
        ("lastnodetype", -1), ("pdfshellescape", 2)];
    let medidas = [("pdfhorigin", 4_736_286), ("pdfvorigin", 4_736_286), ("pdfpxdimen", 65_782), ("pdfignoreddimen", -65_536_000),
        ("pdfeachlineheight", -65_536_000), ("pdfeachlinedepth", -65_536_000), ("pdffirstlineheight", -65_536_000), ("pdflastlinedepth", -65_536_000),
        // `\prevdepth` -1000pt (o "ignore depth" da lista vazia), `\pagegoal` o `\maxdimen` (página vazia).
        ("prevdepth", -65_536_000), ("pagegoal", 1_073_741_823)];
    for (tipo, lista, valores) in [(Tipo::Contador, INTEIROS, &inteiros[..]), (Tipo::Contador, INTEIROS, &pdftex[..]), (Tipo::Medida, MEDIDAS, &medidas[..])] {
        for &(nome, v) in valores {
            if let Some(i) = lista.iter().position(|n| *n == nome) {
                numeros.insert((tipo, BASE + u32::try_from(i).unwrap_or(0)), v);
            }
        }
    }
}

/// O registrador do parâmetro inteiro `nome` (para o motor ler o `\escapechar`, por exemplo).
pub fn inteiro(nome: &str) -> (Tipo, u32) {
    let i = INTEIROS.iter().position(|n| *n == nome).unwrap_or(0);
    (Tipo::Contador, BASE + u32::try_from(i).unwrap_or(0))
}

/// O registrador do parâmetro de espaçamento `nome` (o `\tabskip`…).
pub fn espaco(nome: &str) -> u32 {
    BASE + u32::try_from(ESPACOS.iter().position(|n| *n == nome).unwrap_or(0)).unwrap_or(0)
}

/// O registrador do parâmetro de tokens `nome` (o `\everypar`…).
pub fn tokens(nome: &str) -> u32 {
    BASE + u32::try_from(TOKENS.iter().position(|n| *n == nome).unwrap_or(0)).unwrap_or(0)
}

/// O nome do parâmetro no registrador `(tipo, n)`, se é um parâmetro.
pub fn nome(tipo: Tipo, n: u32) -> Option<&'static str> {
    let lista = match tipo {
        Tipo::Contador => INTEIROS,
        Tipo::Medida => MEDIDAS,
        Tipo::Espaco => ESPACOS,
        Tipo::Tokens => TOKENS,
        _ => return None,
    };
    lista.get(usize::try_from(n.checked_sub(BASE)?).ok()?).copied()
}

/// O valor inicial de uma tabela de códigos (o do INITEX) para o caractere `n`.
pub fn codigo_inicial(tipo: Tipo, n: u32) -> i64 {
    let c = char::from_u32(n).unwrap_or('\0');
    let letra = c.is_alphabetic();
    match tipo {
        Tipo::Lccode if letra => c.to_lowercase().next().map_or(0, |l| i64::from(u32::from(l))),
        Tipo::Uccode if letra => c.to_uppercase().next().map_or(0, |u| i64::from(u32::from(u))),
        Tipo::Sfcode if c.is_uppercase() => 999,
        Tipo::Sfcode => 1000,
        Tipo::Mathcode if letra => 0x7100 + i64::from(n),
        Tipo::Mathcode if c.is_ascii_digit() => 0x7000 + i64::from(n),
        Tipo::Mathcode => i64::from(n),
        Tipo::Delcode if c == '.' => 0,
        Tipo::Delcode => -1,
        _ => 0,
    }
}
