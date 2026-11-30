//! Arquivo malformado dá erro ou documento, nunca `panic` nem laço infinito.

use featherdocs_io::{abrir, Formato};

/// Gerador pseudoaleatório fixo (reproduzível), sem dependência.
struct Sorteio(u64);

impl Sorteio {
    fn proximo(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

const PEDACOS_TEX: [&str; 24] = [
    "\\section{", "}", "{", "\\begin{itemize}", "\\end{itemize}", "\\item ", "\\textbf{", "$", "$$", "\\[", "\\]", "\\\\", "&", "%", "\\", "texto ", "\n\n", "\\begin{tabular}{ll}", "\\end{tabular}", "\\'", "\\href{", "~", "--", "é",
];
const PEDACOS_MD: [&str; 22] = ["# ", "- ", "1. ", "> ", "```", "**", "*", "`", "[", "](", ")", "|", "---", "$", "$$", "![", "\n", "\n\n", "texto ", "  ", "~~", "é"];

fn sorteado(pedacos: &[&str], semente: u64, n: usize) -> String {
    let mut s = Sorteio(semente);
    (0..n).map(|_| pedacos[s.proximo(pedacos.len())]).collect()
}

#[test]
fn latex_aleatorio_nao_quebra() {
    for semente in 0..300 {
        let fonte = sorteado(&PEDACOS_TEX, semente, 60);
        let _ = abrir(Formato::Latex, fonte.as_bytes());
    }
}

/// As macros, os contadores e os ambientes do usuário (expansão em várias passadas, releitura na mesma
/// passada) e as listas do abnTeX2, misturados ao acaso: nem `panic` nem laço sem fim.
const PEDACOS_MACROS: [&str; 40] = [
    "\\newcommand{\\a}[1]{", "\\newcommand{\\b}{", "\\renewcommand{\\resumoname}{", "\\def\\c{", "\\def\\x@y{", "\\newenvironment{e}[1][-1]{", "}{", "}",
    "{", "#1", "#2", "\\#", "\\a{", "\\b", "\\c", "\\begin{e}", "\\end{e}", "\\begin{e}[3]", "\\newcounter{n}", "\\setcounter{n}{",
    "\\stepcounter{n}", "\\arabic{n}", "\\then", "\\ifnum", "1>0 ", "-1<2 ", "\\else", "\\fi", "\\makeatletter", "\\makeatother", "\\begin{verbatim}",
    "\\end{verbatim}", "\\begin{thebibliography}{9}", "\\bibitem{k}", "\\bibitem[L]{", "\\end{thebibliography}", "\\cite{k}", "\\begin{quadro}\\caption{", "\\end{quadro}", "texto ",
];

#[test]
fn latex_com_macros_aleatorias_nao_quebra() {
    for semente in 0..200 {
        let corpo = sorteado(&PEDACOS_MACROS, semente, 50);
        for fonte in [format!("\\documentclass{{abntex2}}{corpo}\\begin{{document}}{corpo}\\end{{document}}"), corpo] {
            com_pilha_pequena(move || {
                let _ = abrir(Formato::Latex, fonte.as_bytes());
            });
        }
    }
}

#[test]
fn markdown_aleatorio_nao_quebra() {
    for semente in 0..300 {
        let fonte = sorteado(&PEDACOS_MD, semente, 60);
        let _ = abrir(Formato::Markdown, fonte.as_bytes());
    }
}

#[test]
fn bytes_aleatorios_nao_quebram_nenhum_leitor() {
    for semente in 0..100 {
        let mut s = Sorteio(semente);
        let bytes: Vec<u8> = (0..200).map(|_| s.proximo(256) as u8).collect();
        for f in [Formato::Fdoz, Formato::Docx, Formato::Markdown, Formato::Latex] {
            let _ = abrir(f, &bytes);
        }
    }
}

#[test]
fn texto_que_nao_e_utf8_da_erro_claro() {
    let erro = abrir(Formato::Markdown, &[0xff, 0xfe, 0x41]).unwrap_err();
    assert!(erro.contains("UTF-8"));
}

/// Roda `f` numa thread de pilha pequena (como a do app, que abre arquivos fora da principal) e
/// com prazo: estourar a pilha ou demorar demais é falha.
fn com_pilha_pequena(f: impl FnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().stack_size(2 << 20).spawn(move || {
        f();
        let _ = tx.send(());
    }).unwrap();
    rx.recv_timeout(std::time::Duration::from_secs(20)).expect("estourou a pilha ou demorou demais");
}

#[test]
fn latex_com_macro_que_cresce_termina() {
    com_pilha_pequena(|| {
        let bomba = "\\documentclass{article}\\def\\a{\\a\\a\\a\\a\\a\\a\\a\\a\\a\\a}\\begin{document}\\a\\end{document}";
        let _ = abrir(Formato::Latex, bomba.as_bytes());
    });
}

#[test]
fn latex_com_listas_fundas_nao_estoura() {
    com_pilha_pequena(|| {
        let listas = format!("{}x{}", "\\begin{itemize}\\item ".repeat(400), "\\end{itemize}".repeat(400));
        let _ = abrir(Formato::Latex, listas.as_bytes());
    });
}

#[test]
fn latex_com_chaves_fundas_nao_estoura() {
    com_pilha_pequena(|| {
        let chaves = format!("{}x{}", "{".repeat(50_000), "}".repeat(50_000));
        let _ = abrir(Formato::Latex, chaves.as_bytes());
    });
}

/// Um ZIP válido com o XML do Word por dentro estragado ou fundo demais: erro ou documento, sem cair.
#[test]
fn docx_com_tabelas_fundas_e_lista_255_nao_quebra() {
    com_pilha_pequena(|| {
        let fundo = format!("{}<w:p/>{}", "<w:tbl><w:tr><w:tc>".repeat(1000), "</w:tc></w:tr></w:tbl>".repeat(1000));
        for corpo in [fundo, "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"255\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>".to_string(), "<w:p><w:r><w:t>sem fim".to_string()] {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut zip, format!("<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{corpo}</w:body></w:document>").as_bytes()).unwrap();
            let bytes = zip.finish().unwrap().into_inner();
            if let Ok(d) = abrir(Formato::Docx, &bytes) {
                let fdoz = featherdocs_io::fdoz::gravar(&d).unwrap();
                featherdocs_io::fdoz::ler(&fdoz).unwrap();
            }
        }
    });
}


/// Um `.docx` de verdade com o XML de dentro estragado (cortado, com pedaço apagado ou repetido, tag
/// trocada): o leitor dá erro ou documento, nunca `panic` nem laço sem fim.
#[test]
fn docx_com_xml_estragado_nao_quebra() {
    use std::io::{Read, Write};
    let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut bases = vec![std::fs::read(pasta.join("dados/libreoffice_bateria.docx")).unwrap()];
    for tex in ["abntex2-modelo-relatorio-tecnico.tex", "mt-cv.tex"] {
        let fonte = std::fs::read_to_string(pasta.join("corpus_latex").join(tex)).unwrap();
        bases.push(featherdocs_io::docx::gravar(&featherdocs_io::latex::ler_na_pasta(&fonte, Some(&pasta.join("corpus_latex"))).documento).unwrap());
    }
    for (b, base) in bases.iter().enumerate() {
        // As partes do zip, uma vez.
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(base)).unwrap();
        let partes: Vec<(String, Vec<u8>)> = (0..z.len()).map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut v = Vec::new();
            f.read_to_end(&mut v).unwrap();
            (f.name().to_string(), v)
        }).collect();
        let xmls: Vec<usize> = (0..partes.len()).filter(|&i| partes[i].0.ends_with(".xml") && partes[i].0.starts_with("word/")).collect();
        for semente in 0..40u64 {
            let mut s = Sorteio(semente * 7 + b as u64);
            let mut partes = partes.clone();
            let alvo = xmls[s.proximo(xmls.len())];
            let x = &mut partes[alvo].1;
            let (a, c) = (s.proximo(x.len().max(1)), s.proximo(x.len().max(1)));
            let (a, c) = (a.min(c), a.max(c).min(a + 400));
            match semente % 4 {
                0 => x.truncate(a),
                1 => drop(x.drain(a..c)),
                2 => {
                    let pedaco = x[a..c].to_vec();
                    x.splice(a..a, pedaco);
                }
                _ => {
                    // Troca o nome de uma tag por outro do mesmo arquivo: `<w:p>` vira `<w:tbl>`…
                    let t = String::from_utf8_lossy(x).replacen("<w:p>", "<w:tbl>", 1 + s.proximo(5)).replacen("</w:r>", "</w:tc>", 1 + s.proximo(5));
                    *x = t.into_bytes();
                }
            }
            let mut saida = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (nome, dados) in &partes {
                saida.start_file(nome.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
                saida.write_all(dados).unwrap();
            }
            let bytes = saida.finish().unwrap().into_inner();
            com_pilha_pequena(move || {
                let _ = abrir(Formato::Docx, &bytes);
            });
        }
    }
}
