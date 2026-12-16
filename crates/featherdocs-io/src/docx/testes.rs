use super::*;
use featherdocs_core::edicao::nome_do_tipo;
use featherdocs_core::inline::{analisar, texto_puro};
use featherdocs_core::modelo::{Alinhamento, Bloco, Extras, ITALICO, NEGRITO, SUBLINHADO, TACHADO};
use std::io::Write;

/// Monta um `.docx` mínimo com as partes dadas.
fn docx(partes: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (nome, xml) in partes {
        zip.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"";

fn corpo(xml: &str) -> Vec<u8> {
    docx(&[
        ("word/document.xml", &format!("<w:document {W}><w:body>{xml}</w:body></w:document>")),
        ("word/styles.xml", &format!("<w:styles {W}><w:style w:styleId=\"Ttulo1\"><w:name w:val=\"heading 1\"/></w:style><w:style w:styleId=\"Citao\"><w:name w:val=\"Quote\"/></w:style><w:style w:styleId=\"Meu\"><w:name w:val=\"Meu título\"/><w:basedOn w:val=\"Ttulo1\"/></w:style></w:styles>")),
        ("word/numbering.xml", &format!("<w:numbering {W}><w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"decimal\"/></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId=\"1\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"bullet\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num></w:numbering>")),
        ("word/_rels/document.xml.rels", "<Relationships><Relationship Id=\"rId9\" Target=\"http://x.org\"/><Relationship Id=\"rId8\" Target=\"media/a.png\"/></Relationships>"),
        ("word/media/a.png", "PNG"),
        ("docProps/core.xml", "<cp:coreProperties xmlns:cp=\"c\" xmlns:dc=\"d\"><dc:title>Relatório</dc:title><dc:creator>Ana</dc:creator></cp:coreProperties>"),
    ])
}

#[test]
fn titulo_paragrafo_e_formatacao() {
    let d = ler(&corpo(
        "<w:p><w:pPr><w:pStyle w:val=\"Ttulo1\"/></w:pPr><w:r><w:t>Intro</w:t></w:r></w:p>\
         <w:p><w:r><w:t xml:space=\"preserve\">Um </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>forte</w:t></w:r><w:r><w:t> &amp; fim</w:t></w:r></w:p>\
         <w:p/>\
         <w:p><w:pPr><w:pStyle w:val=\"Meu\"/></w:pPr><w:r><w:t>Herdado</w:t></w:r></w:p>",
    ))
    .unwrap();
    assert_eq!(d.meta.titulo, "Relatório");
    assert_eq!(d.meta.autor, "Ana");
    assert_eq!(d.blocos.len(), 4, "o parágrafo vazio fica (é espaço que o autor pôs)");
    assert!(matches!(d.blocos[0].conteudo, Conteudo::Titulo { nivel: 1, .. }));
    let Conteudo::Paragrafo { texto } = &d.blocos[1].conteudo else { panic!() };
    assert_eq!(texto_puro(texto), "Um forte & fim");
    assert_eq!(texto[1].estilo, NEGRITO);
    assert!(matches!(d.blocos[3].conteudo, Conteudo::Titulo { nivel: 1, .. }), "estilo baseado em título é título");
}

#[test]
fn listas_com_marcador_e_numeradas() {
    let item = |num: &str, t: &str| format!("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{num}\"/></w:numPr></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>");
    let d = ler(&corpo(&format!("{}{}", item("1", "um"), item("2", "ponto")))).unwrap();
    assert_eq!(d.blocos.iter().map(|b| nome_do_tipo(&b.conteudo)).collect::<Vec<_>>(), vec!["item_ordenado", "item"]);
}

#[test]
fn tabela_link_formula_e_quebra() {
    let d = ler(&corpo(
        "<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr>\
         <w:tr><w:tc><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>\
         <w:p><w:hyperlink r:id=\"rId9\"><w:r><w:t>site</w:t></w:r></w:hyperlink></w:p>\
         <w:p><m:oMath><m:r><m:t>x^2</m:t></m:r></m:oMath></w:p>\
         <w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>\
         <w:p><w:r><w:t>depois</w:t></w:r></w:p>",
    ))
    .unwrap();
    let Conteudo::Tabela { cabecalho, linhas } = &d.blocos[0].conteudo else { panic!() };
    assert!(*cabecalho);
    assert_eq!(linhas.len(), 2);
    let Conteudo::Paragrafo { texto } = &d.blocos[1].conteudo else { panic!() };
    assert_eq!(texto[0].link.as_deref(), Some("http://x.org"));
    let Conteudo::Paragrafo { texto } = &d.blocos[2].conteudo else { panic!() };
    assert_eq!(texto[0].estilo, MATEMATICA);
    assert!(matches!(d.blocos[3].conteudo, Conteudo::QuebraDePagina));
}

#[test]
fn imagem_vira_bloco_com_o_arquivo_embutido() {
    let d = ler(&corpo("<w:p><w:r><w:drawing><wp:extent cx=\"2540000\" cy=\"1270000\"/><a:blip r:embed=\"rId8\"/></w:drawing></w:r></w:p>")).unwrap();
    let Conteudo::Imagem { origem, largura, .. } = &d.blocos[0].conteudo else { panic!("{:?}", d.blocos) };
    assert_eq!(origem, &crate::base64::para_data_url("image/png", b"PNG"));
    assert!((*largura - 200.0).abs() < 0.1);
}

#[test]
fn arquivo_errado_da_erro_em_portugues() {
    assert!(ler(b"nao e zip").unwrap_err().contains(".docx"));
    assert!(ler(&docx(&[("x.txt", "oi")])).unwrap_err().contains("document.xml"));
    assert!(ler(&docx(&[("word/document.xml", "<w:p><w:r></w:p>")])).is_err());
}

// ---------------------------------------------------------------------------
// Ida e volta: o que o FeatherDocs grava, ele lê igual
// ---------------------------------------------------------------------------

fn ida_e_volta(d: &Documento) -> Documento {
    ler(&gravar(d).unwrap()).unwrap()
}

/// Os blocos sem o `id` (o leitor numera de novo).
fn sem_ids(d: &Documento) -> Vec<(Conteudo, Atrib)> {
    d.blocos.iter().map(|b: &Bloco| (b.conteudo.clone(), b.atrib)).collect()
}

/// O `word/document.xml` do .docx gravado.
fn xml_do_documento(d: &Documento) -> String {
    let bytes = gravar(d).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap().by_name("word/document.xml").unwrap(), &mut xml).unwrap();
    xml
}

fn listas(d: &Documento) -> Vec<u8> {
    d.blocos.iter().filter_map(|b| match b.conteudo { Conteudo::Sumario { lista, .. } => Some(lista), _ => None }).collect()
}

#[test]
fn rotulos_da_legenda_e_das_listas_na_lingua_do_documento() {
    for (idioma, figura, tabela, titulo) in [("en-US", "Figure", "Table", "List of Figures"), ("es-ES", "Figura", "Tabla", "Índice de figuras")] {
        let mut d = Documento::vazio();
        d.extras.documento.idioma = idioma.into();
        d.acrescentar(Conteudo::Sumario { niveis: 3, sem_numeros: false, sem_pontilhado: false, lista: 1, latex: false });
        d.acrescentar(Conteudo::Sumario { niveis: 3, sem_numeros: false, sem_pontilhado: false, lista: 2, latex: false });
        d.acrescentar(Conteudo::Paragrafo { texto: analisar("Vista") });
        d.blocos[2].atrib.legenda = 1;
        d.acrescentar(Conteudo::Paragrafo { texto: analisar("Dados") });
        d.blocos[3].atrib.legenda = 2;
        let xml = xml_do_documento(&d);
        for esperado in [format!("SEQ {figura} "), format!("SEQ {tabela} "), format!("\\c &quot;{figura}&quot;"), format!("\\c &quot;{tabela}&quot;"), titulo.to_string()] {
            assert!(xml.contains(&esperado), "{idioma}: falta {esperado}");
        }
        let v = ida_e_volta(&d);
        assert_eq!(v.extras.documento.idioma, idioma);
        assert_eq!(listas(&v), [1, 2], "{idioma}");
        let legendas: Vec<(u8, String)> = v.blocos.iter().filter(|b| b.atrib.legenda > 0).map(|b| (b.atrib.legenda, texto_puro(b.conteudo.textos()[0]))).collect();
        assert_eq!(legendas, [(1, "Vista".to_string()), (2, "Dados".to_string())], "{idioma}");
    }
}

#[test]
fn sumario_e_lista_com_texto_curto_saem_dos_campos_tc() {
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::sumario(3));
    d.acrescentar(Conteudo::Sumario { niveis: 3, sem_numeros: false, sem_pontilhado: false, lista: 1, latex: false });
    d.acrescentar(Conteudo::Sumario { niveis: 3, sem_numeros: false, sem_pontilhado: false, lista: 2, latex: false });
    d.acrescentar(Conteudo::Titulo { nivel: 1, texto: analisar("Introdução longa") });
    d.blocos[3].curto = "Introdução".into();
    d.acrescentar(Conteudo::Titulo { nivel: 2, texto: analisar("Sem curto") });
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Legenda longa") });
    d.blocos[5].atrib.legenda = 1;
    d.blocos[5].curto = "Curta".into();
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Outra figura") });
    d.blocos[6].atrib.legenda = 1;
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Tabela sem curto") });
    d.blocos[7].atrib.legenda = 2;
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Tópico") });
    d.blocos[8].atrib.mais.nivel_topico = 3;
    let xml = xml_do_documento(&d);
    // O sumário e a lista de figuras saem dos `TC` (o F9 do Word mantém o texto curto); a de tabelas, do `SEQ`.
    for esperado in ["TOC \\f C \\l &quot;1-3&quot; \\h \\z", "TOC \\h \\z \\f F", "TOC \\h \\z \\c &quot;Tabela&quot;", "TC \"Introdução\" \\f C \\l 1", "TC \"Sem curto\" \\f C \\l 2", "TC \"Figura 1 – Curta\" \\f F", "TC \"Figura 2 – Outra figura\" \\f F", "TC \"Tópico\" \\f C \\l 3"] {
        assert!(xml.contains(esperado), "falta {esperado}");
    }
    assert!(!xml.contains("\\f T"), "nenhuma tabela tem texto curto");
    let v = ida_e_volta(&d);
    assert_eq!(listas(&v), [0, 1, 2]);
    let curtos: Vec<&str> = v.blocos.iter().map(|b| b.curto.as_str()).collect();
    assert_eq!(curtos, ["", "", "", "Introdução", "", "Curta", "", "", ""]);
}

#[test]
fn tc_de_outra_lista_do_word_volta_com_o_identificador() {
    let tc = |instr: &str| format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>");
    let d = ler(&corpo(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Ttulo1\"/></w:pPr><w:r><w:t>Título longo</w:t></w:r>{}</w:p><w:p><w:pPr><w:pStyle w:val=\"Ttulo1\"/></w:pPr><w:r><w:t>Outro título</w:t></w:r>{}</w:p>",
        tc("TC \"Lista A\" \\f A \\l 2"),
        tc("TC \"Curto\" \\f C \\l 1")
    ))).unwrap();
    let curtos: Vec<&str> = d.blocos.iter().map(|b| b.curto.as_str()).collect();
    assert_eq!(curtos, ["", "Curto"], "o `\\f A` não vira texto curto");
    let xml = xml_do_documento(&d);
    assert!(xml.contains("TC \"Lista A\" \\f A \\l 2") || xml.contains("TC &quot;Lista A&quot; \\f A \\l 2"), "o identificador A volta");
    let v = ida_e_volta(&d);
    assert_eq!(v.blocos.iter().map(|b| b.curto.as_str()).collect::<Vec<_>>(), ["", "Curto"]);
    assert_eq!(texto_puro(v.blocos[0].conteudo.textos()[0]), texto_puro(d.blocos[0].conteudo.textos()[0]), "o campo continua igual depois da volta");
}

#[test]
fn tc_sem_identificador_volta_sem_identificador() {
    let campo = |instr: &str, resultado: bool| format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r>{}<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>", if resultado { "<w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>" } else { "" });
    let titulo = format!("<w:p><w:pPr><w:pStyle w:val=\"Ttulo1\"/></w:pPr><w:r><w:t>Título longo</w:t></w:r>{}</w:p>", campo("TC \"Entrada\" \\l 2", false));
    // Sem sumário montado por `TC`: o campo fica como veio, sem ganhar `\f`.
    let d = ler(&corpo(&titulo)).unwrap();
    assert_eq!(d.blocos[0].curto, "");
    let xml = xml_do_documento(&d);
    assert!(xml.contains("TC \"Entrada\" \\l 2") || xml.contains("TC &quot;Entrada&quot; \\l 2"), "volta igual");
    assert!(!xml.contains("\\f C"), "não ganha identificador");
    assert_eq!(ida_e_volta(&d).blocos[0].curto, "");
    // Com o sumário montado por `TC` (`TOC \f`), o mesmo campo é a entrada curta do título.
    let sumario = format!("<w:p>{}</w:p>", campo("TOC \\f \\l \"1-3\" \\h", true));
    let d = ler(&corpo(&format!("{sumario}{titulo}"))).unwrap();
    assert_eq!(d.blocos.iter().map(|b| b.curto.as_str()).collect::<Vec<_>>(), ["", "Entrada"]);
}

#[test]
fn texto_curto_volta_no_campo_tc() {
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Titulo { nivel: 2, texto: analisar("Um título longo") });
    d.blocos[0].curto = "Curto \"entre aspas\"".into();
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Legenda longa") });
    d.blocos[1].atrib.legenda = 1;
    d.blocos[1].curto = "Curta".into();
    let png = crate::base64::para_data_url("image/png", &[0x89, b'P', b'N', b'G']);
    d.acrescentar(Conteudo::Imagem { origem: png, legenda: analisar("Da imagem"), largura: 10.0, altura: 10.0 });
    d.blocos[2].curto = "Img".into();
    let v = ida_e_volta(&d);
    let curtos: Vec<&str> = v.blocos.iter().map(|b| b.curto.as_str()).collect();
    assert_eq!(curtos, ["Curto \"entre aspas\"", "Curta", "Img"]);
    assert_eq!(sem_ids(&v)[0].0, d.blocos[0].conteudo, "o campo não entra no texto");
}

#[test]
fn volta_igual_texto_e_formatacao() {
    use featherdocs_core::modelo::Fmt;
    let mut d = Documento::vazio();
    d.meta.titulo = "Título & cia".into();
    d.meta.autor = "Ana".into();
    d.acrescentar(Conteudo::Titulo { nivel: 2, texto: analisar("Oi **você**") });
    let rico = vec![
        Trecho::simples("normal "),
        Trecho { texto: "serifa grande".into(), estilo: SERIFA | ITALICO, fmt: Fmt { tamanho: 20.0, cor: 0xFF00_00FF, realce: 0xFFFF_00FF, posicao: 0, ..Fmt::default() }, ..Trecho::default() },
        Trecho { texto: "2".into(), fmt: Fmt { posicao: 1, ..Fmt::default() }, ..Trecho::default() },
        Trecho { texto: " sub".into(), estilo: SUBLINHADO | TACHADO, ..Trecho::default() },
        Trecho { texto: "site".into(), link: Some("https://x.org/?a=1&b=2".into()), ..Trecho::default() },
        Trecho { texto: "E=mc^2".into(), estilo: MATEMATICA, ..Trecho::default() },
    ];
    d.acrescentar(Conteudo::Paragrafo { texto: rico });
    d.acrescentar(Conteudo::Paragrafo { texto: Vec::new() });
    d.acrescentar(Conteudo::Citacao { texto: analisar("citado") });
    d.acrescentar(Conteudo::Codigo { linguagem: String::new(), codigo: "fn main() {\n\n    x < 1\n}".into() });
    let p = &mut d.blocos[1].atrib;
    p.alinhamento = Alinhamento::Justificado;
    p.entrelinha = 1.5;
    p.antes = Some(12.0);
    p.depois = Some(6.0);
    p.recuo_esq = 36.0;
    p.recuo_dir = 18.0;
    p.primeira = -18.0;
    p.fundo = 0xDDEE_FFFF;
    p.borda = 1 | 8;
    p.cor_borda = 0x3366_99FF;
    let volta = ida_e_volta(&d);
    assert_eq!(volta.meta, d.meta);
    assert_eq!(sem_ids(&volta), sem_ids(&d));
}

#[test]
fn volta_igual_listas_tabela_equacao_e_especiais() {
    let mut d = Documento::vazio();
    let item = |d: &mut Documento, ordenado, nivel, t: &str, lista: Lista| {
        d.acrescentar(Conteudo::Item { ordenado, nivel, texto: analisar(t) });
        d.blocos.last_mut().unwrap().atrib.lista = lista;
    };
    item(&mut d, true, 0, "um", Lista::Padrao);
    item(&mut d, true, 1, "um.um", Lista::Alfabetica);
    item(&mut d, false, 0, "ponto", Lista::Padrao);
    item(&mut d, false, 1, "círculo", Lista::Circulo);
    item(&mut d, false, 0, "seta", Lista::Seta);
    item(&mut d, false, 0, "tarefa", Lista::Tarefa);
    d.blocos.last_mut().unwrap().atrib.marcado = true;
    item(&mut d, true, 0, "romano", Lista::Romana);
    item(&mut d, true, 0, "romano minúsculo", Lista::RomanaMinuscula);
    d.acrescentar(Conteudo::Tabela { cabecalho: true, linhas: vec![vec![analisar("a"), analisar("**b**")], vec![analisar("1"), analisar("2")]] });
    d.acrescentar(Conteudo::Equacao { latex: "\\frac{a}{b}".into() });
    d.acrescentar(Conteudo::Regua);
    d.acrescentar(Conteudo::QuebraDePagina);
    d.acrescentar(Conteudo::sumario(2));
    d.acrescentar(Conteudo::Sumario { niveis: 3, sem_numeros: true, sem_pontilhado: false, lista: 1, latex: false });
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Gráfico de vendas") });
    d.blocos.last_mut().unwrap().atrib.legenda = 1;
    assert_eq!(sem_ids(&ida_e_volta(&d)), sem_ids(&d));
}

#[test]
fn volta_igual_imagens() {
    let mut d = Documento::vazio();
    let png = crate::base64::para_data_url("image/png", &[0x89, b'P', b'N', b'G', 1, 2, 3]);
    d.acrescentar(Conteudo::Imagem { origem: png, legenda: analisar("A *legenda*"), largura: 120.0, altura: 80.0 });
    d.acrescentar(Conteudo::Imagem { origem: "https://x.org/a.jpg".into(), legenda: Vec::new(), largura: 50.0, altura: 50.0 });
    assert_eq!(sem_ids(&ida_e_volta(&d)), sem_ids(&d));
}

#[test]
fn volta_igual_pagina_estilos_e_cabecalho() {
    use featherdocs_core::modelo::{Faixas, NEGRITO};
    let mut d = Documento::vazio();
    d.pagina = ConfigPagina { largura: 841.89, altura: 595.28, margem_sup: 50.0, margem_dir: 40.0, margem_inf: 60.0, margem_esq: 70.0 };
    d.extras = Extras {
        cabecalho: Faixas { esquerda: "{titulo}".into(), centro: String::new(), direita: "{autor} & cia".into(), ..Faixas::default() },
        rodape: Faixas { esquerda: String::new(), centro: "Página {pagina} de {total}".into(), direita: "{pagina_romano}".into(), ..Faixas::default() },
        primeira_diferente: true,
        cor_pagina: 0xFFF8_E7FF,
        borda_cor: 0x0000_80FF,
        borda_espessura: 1.5,
        borda_distancia: 24.0,
        vertical: Vertical::Centro,
        numerar_linhas: NumeracaoDeLinhas::PorPagina,
        ..Extras::default()
    };
    d.estilos.numeracao = Numeracao::Capitulo;
    d.estilos.lista.push(Estilo { id: 3, nome: "Capa Grande".into(), base: 1, bits: NEGRITO | SERIFA, tamanho: 30.0, cor: 0x3366_99FF, alinhamento: Alinhamento::Centro, antes: Some(0.0), depois: Some(24.0), entrelinha: 1.0, ..Estilo::default() });
    d.acrescentar(Conteudo::Titulo { nivel: 1, texto: analisar("Relatório") });
    d.blocos[0].atrib.estilo = 3;
    d.acrescentar(Conteudo::Titulo { nivel: 2, texto: analisar("Sem número") });
    d.blocos[1].atrib.sem_numero = true;
    let volta = ida_e_volta(&d);
    assert_eq!(volta.pagina, d.pagina);
    assert_eq!(volta.extras, d.extras);
    assert_eq!(volta.estilos, d.estilos);
    assert_eq!(sem_ids(&volta), sem_ids(&d));
}

#[test]
fn rodape_vazio_continua_vazio_e_documento_vazio_grava() {
    let mut d = Documento::default();
    d.extras.rodape = Faixas::default();
    let volta = ida_e_volta(&d);
    assert!(volta.extras.rodape.vazia());
    assert_eq!(sem_ids(&volta), sem_ids(&d));
}

#[test]
fn gravado_tem_as_partes_que_o_word_exige() {
    let bytes = gravar(&Documento::default()).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
    for p in ["[Content_Types].xml", "_rels/.rels", "word/document.xml", "word/_rels/document.xml.rels", "word/styles.xml", "word/numbering.xml", "docProps/core.xml"] {
        assert!(zip.by_name(p).is_ok(), "falta {p}");
    }
}

#[test]
fn notas_indice_e_campos_vao_e_voltam_pelo_word() {
    use featherdocs_core::modelo::Marca;
    let mut d = Documento::vazio();
    let mut texto = featherdocs_core::inline::analisar("Gato");
    texto.push(Trecho::objeto(Marca::Indice { termo: "gato".into(), sub: "felino".into() }));
    texto.push(Trecho::objeto(Marca::Nota { fim: false, texto: featherdocs_core::inline::analisar("Um **bicho**.") }));
    texto.push(Trecho::simples(" por "));
    texto.push(Trecho::objeto(Marca::Campo { campo: "autor".into() }));
    texto.push(Trecho::objeto(Marca::Nota { fim: true, texto: featherdocs_core::inline::analisar("Do fim.") }));
    texto.push(Trecho::objeto(Marca::Citacao { chaves: vec!["silva2023".into()], pagina: "4".into() }));
    d.acrescentar(Conteudo::Paragrafo { texto: texto.clone() });
    let bytes = gravar(&d).unwrap();
    let volta = ler(&bytes).unwrap();
    let Conteudo::Paragrafo { texto: t2 } = &volta.blocos[0].conteudo else { panic!("{:?}", volta.blocos) };
    let marcas = |t: &[Trecho]| t.iter().filter_map(|x| x.marca.as_deref().cloned()).collect::<Vec<_>>();
    assert_eq!(marcas(t2), marcas(&texto));
    assert_eq!(featherdocs_core::inline::texto_puro(t2), "Gato por ");
}

#[test]
fn bibliografia_indice_e_fontes_voltam_pelo_word() {
    use featherdocs_core::modelo::{Autor, EstiloDeCitacao, Fonte, Marca};
    let mut d = Documento::vazio();
    d.bibliografia.estilo = EstiloDeCitacao::Apa;
    d.bibliografia.fontes.push(Fonte { chave: "silva2023".into(), autores: vec![Autor { sobrenome: "Silva".into(), nome: "Ana".into() }], titulo: "Livro".into(), ano: "2023".into(), editora: "Blucher".into(), ..Fonte::default() });
    let mut texto = analisar("Como diz ");
    texto.push(Trecho::objeto(Marca::Citacao { chaves: vec!["silva2023".into()], pagina: String::new() }));
    d.acrescentar(Conteudo::Paragrafo { texto });
    d.acrescentar(Conteudo::Bibliografia { todas: false });
    d.acrescentar(Conteudo::IndiceRemissivo);
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("fim") });
    let volta = ler(&gravar(&d).unwrap()).unwrap();
    assert_eq!(volta.bibliografia, d.bibliografia);
    let tipos: Vec<String> = volta.blocos.iter().map(|b| nome_do_tipo(&b.conteudo)).collect();
    assert_eq!(tipos, ["paragrafo", "bibliografia", "indice_remissivo", "paragrafo"]);
}

#[test]
fn sugestoes_comentarios_e_protecao_voltam_pelo_word() {
    use featherdocs_core::modelo::{Comentario, Marca, Resposta, Revisao, TipoDeRevisao};
    let mut d = Documento::vazio();
    d.extras.controlar_alteracoes = true;
    d.extras.protegido = true;
    let rev = |tipo| Some(Box::new(Revisao { tipo, autor: "Ana".into(), quando: "06/10/2026".into(), movido: false, antes: None }));
    let texto = vec![
        Trecho::simples("O "),
        Trecho::objeto(Marca::Comentario { id: 3, fim: false }),
        Trecho { texto: "gato".into(), rev: rev(TipoDeRevisao::Insercao), ..Trecho::default() },
        Trecho { texto: "cão".into(), rev: rev(TipoDeRevisao::Remocao), ..Trecho::default() },
        Trecho::objeto(Marca::Comentario { id: 3, fim: true }),
        Trecho::simples(" dorme."),
    ];
    d.acrescentar(Conteudo::Paragrafo { texto: texto.clone() });
    d.comentarios.push(Comentario { trechos: Vec::new(), iniciais: String::new(), id: 3, autor: "Ana".into(), quando: "06/10/2026".into(), texto: "Gato ou cão?".into(), resolvido: false, respostas: vec![Resposta { autor: "Bia".into(), quando: "07/10/2026".into(), texto: "Gato.".into(), trechos: Vec::new() }], ..Default::default() });
    let volta = ler(&gravar(&d).unwrap()).unwrap();
    assert_eq!(volta.comentarios, d.comentarios);
    assert!(volta.extras.controlar_alteracoes && volta.extras.protegido);
    let Conteudo::Paragrafo { texto: t2 } = &volta.blocos[0].conteudo else { panic!() };
    assert_eq!(t2, &texto);
}

#[test]
fn volta_igual_quebras_de_secao_coluna_e_linha() {
    use featherdocs_core::modelo::{InicioDeSecao, QUEBRA_DE_LINHA};
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples(&format!("linha 1{QUEBRA_DE_LINHA}linha 2"))] });
    d.acrescentar(Conteudo::QuebraDeColuna);
    for inicio in [InicioDeSecao::ProximaPagina, InicioDeSecao::Continua, InicioDeSecao::PaginaPar, InicioDeSecao::PaginaImpar] {
        d.acrescentar(Conteudo::QuebraDeSecao { inicio });
    }
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("fim") });
    assert_eq!(sem_ids(&ida_e_volta(&d)), sem_ids(&d));
}

/// A lista do FeatherDocs volta como lista do FeatherDocs (sem lista do Word): o reinício no meio, o
/// número inicial, o parágrafo recuado que não a interrompe e a lista nova depois de um parágrafo.
#[test]
fn reinicio_e_inicio_da_lista_do_featherdocs_voltam() {
    let mut d = Documento::vazio();
    for t in ["um", "dois", "de novo", "cinco"] {
        d.acrescentar(Conteudo::Item { ordenado: true, nivel: 0, texto: analisar(t) });
    }
    d.blocos[2].atrib.reiniciar = true;
    d.blocos[3].atrib.mais.inicio = Some(5);
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("continua o item") });
    d.blocos[4].atrib.recuo_esq = 36.0;
    d.acrescentar(Conteudo::Item { ordenado: true, nivel: 0, texto: analisar("seis") });
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("fim") });
    d.acrescentar(Conteudo::Item { ordenado: true, nivel: 0, texto: analisar("outra") });
    let volta = ida_e_volta(&d);
    assert!(volta.estilos.listas.is_empty());
    assert_eq!(sem_ids(&volta), sem_ids(&d));
    let m = |d: &Documento| featherdocs_core::paginacao::marcadores(&d.blocos, &d.estilos.listas).into_iter().map(Option::unwrap_or_default).collect::<Vec<_>>();
    assert_eq!(m(&volta), ["1.", "2.", "1.", "5.", "", "6.", "", "1."]);
}

#[test]
fn recuo_do_item_soma_ao_do_nivel_e_volta() {
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Item { ordenado: true, nivel: 0, texto: analisar("Um") });
    d.acrescentar(Conteudo::Item { ordenado: false, nivel: 1, texto: analisar("Dois") });
    d.blocos[0].atrib.recuo_esq = 9.5;
    let volta = ida_e_volta(&d);
    // O Word recua 36 pt por nível; o que passa disso é o recuo do item.
    assert_eq!(volta.blocos.iter().map(|b| b.atrib.recuo_esq).collect::<Vec<_>>(), [9.5, 0.0]);
    // Só o pendurado (item do LibreOffice): o `w:ind` sai com o recuo do nível, não `w:left="0"`.
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Item { ordenado: true, nivel: 0, texto: analisar("Um") });
    d.blocos[0].atrib.primeira = -14.0;
    let bytes = gravar(&d).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap().by_name("word/document.xml").unwrap(), &mut xml).unwrap();
    assert!(xml.contains("w:left=\"720\"") && !xml.contains("w:left=\"0\""), "{xml}");
}

/// O gráfico e o controle de conteúdo vão para a sacola e voltam iguais ao `.docx`, passando pelo `.fdoz`:
/// o XML, a parte do gráfico com as relações dela e o `.xlsx` que ela aponta.
#[test]
fn sacola_vai_e_volta_pelo_fdoz() {
    let c = "xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"";
    let corpo = format!(
        "<w:document {W} {c}><w:body><w:p><w:r><w:t>antes</w:t></w:r><w:r><w:drawing><wp:inline><wp:extent cx=\"1\" cy=\"1\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart r:id=\"rId5\"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>\
         <w:sdt><w:sdtPr><w:alias w:val=\"Nome\"/><w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Ana &amp; Bia</w:t></w:r></w:p></w:sdtContent></w:sdt></w:body></w:document>"
    );
    let grafico = "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:externalData r:id=\"rId1\"/></c:chartSpace>";
    let entrada = docx(&[
        ("[Content_Types].xml", "<Types><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/charts/chart1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/></Types>"),
        ("word/document.xml", &corpo),
        ("word/_rels/document.xml.rels", "<Relationships><Relationship Id=\"rId5\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart\" Target=\"charts/chart1.xml\"/></Relationships>"),
        ("word/charts/chart1.xml", grafico),
        ("word/charts/_rels/chart1.xml.rels", "<Relationships><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/package\" Target=\"../embeddings/dados.xlsx\"/></Relationships>"),
        ("word/embeddings/dados.xlsx", "PK planilha"),
    ]);
    let lido = ler(&entrada).unwrap();
    let doc = crate::fdoz::ler(&crate::fdoz::gravar(&lido).unwrap()).unwrap();
    assert_eq!(doc, lido);
    let marcas: Vec<&Marca> = doc.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().filter_map(|t| t.marca.as_deref()).collect();
    let Some(Marca::ObjetoWord { resumo, partes, xml, .. }) = marcas.first() else { panic!("{marcas:?}") };
    assert_eq!(resumo, "gráfico");
    assert!(xml.starts_with("<w:drawing xmlns:") && xml.contains("xmlns:c=") && xml.contains("<c:chart r:id=\"rId5\"/>"), "{xml}");
    assert_eq!(partes.iter().map(|p| p.caminho.as_str()).collect::<Vec<_>>(), ["word/charts/chart1.xml", "word/charts/_rels/chart1.xml.rels", "word/embeddings/dados.xlsx"]);
    assert!(matches!(marcas[1], Marca::Controle { fim: false, bloco: true, xml } if xml.contains("<w:alias w:val=\"Nome\"/>")));
    assert!(matches!(marcas[2], Marca::Controle { fim: true, bloco: true, .. }));
    assert!(doc.blocos.iter().any(|b| texto_puro(b.conteudo.textos()[0]).contains("Ana & Bia")));

    let saida = gravar(&doc).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(saida.as_slice())).unwrap();
    let mut ler_parte = |n: &str| String::from_utf8(parte(&mut z, n).unwrap_or_default()).unwrap();
    let documento = ler_parte("word/document.xml");
    let rels = ler_parte("word/_rels/document.xml.rels");
    let id = rels.split("Id=\"").find(|r| r.contains("charts/chart1.xml")).and_then(|r| r.split('"').next()).unwrap().to_string();
    assert!(documento.contains(&format!("<c:chart r:id=\"{id}\"/>")), "{documento}");
    assert!(documento.contains("<w:sdt><w:sdtPr") && documento.contains("</w:sdtContent></w:sdt>"), "{documento}");
    assert_eq!(ler_parte("word/charts/chart1.xml"), grafico);
    assert_eq!(ler_parte("word/embeddings/dados.xlsx"), "PK planilha");
    assert!(ler_parte("[Content_Types].xml").contains("PartName=\"/word/charts/chart1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\""));
    // Lido e gravado de novo, o `.docx` sai igual (os `r:id` já são os do FeatherDocs).
    let de_novo = gravar(&ler(&saida).unwrap()).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(de_novo.as_slice())).unwrap();
    assert_eq!(String::from_utf8(parte(&mut z, "word/document.xml").unwrap()).unwrap(), documento);
}

/// O LaTeX e o Markdown não têm onde pôr o objeto do Word: fica um comentário no lugar, e o texto segue.
#[test]
fn objeto_do_word_vira_comentario_no_latex_e_no_markdown() {
    let mut doc = Documento::vazio();
    let objeto = Trecho::objeto(Marca::ObjetoWord { blocos: Vec::new(), xml: "<w:drawing/>".into(), partes: Vec::new(), resumo: "gráfico".into() });
    doc.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("antes "), objeto, Trecho::simples(" depois")] });
    let tex = crate::exportar::latex(&doc);
    assert!(tex.contains("antes %\n% gráfico do Word: não exportado\n depois"), "{tex}");
    let md = crate::exportar::markdown(&doc);
    assert!(md.contains("antes <!-- gráfico do Word: não exportado --> depois"), "{md}");
}

/// Estilos do Word: o padrão (`docDefaults`), o Normal modificado, o título com cor e a fonte do
/// tema, a herança, o estilo de caractere e o nome da fonte voltam iguais pelo `.docx` e pelo `.fdoz`.
#[test]
fn estilos_do_word_vao_e_voltam() {
    let tema = "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:themeElements><a:fontScheme name=\"x\"><a:majorFont><a:latin typeface=\"Cambria\"/></a:majorFont><a:minorFont><a:latin typeface=\"Calibri\"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>";
    let estilos = format!(
        "<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme=\"minorHAnsi\" w:hAnsiTheme=\"minorHAnsi\"/><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"259\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:pPr><w:jc w:val=\"both\"/></w:pPr></w:style>\
<w:style w:type=\"character\" w:default=\"1\" w:styleId=\"Fontepargpadro\"><w:name w:val=\"Default Paragraph Font\"/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Ttulo1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:rFonts w:asciiTheme=\"majorHAnsi\" w:hAnsiTheme=\"majorHAnsi\"/><w:color w:val=\"2F5496\"/><w:sz w:val=\"32\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Pai\"><w:name w:val=\"Pai\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:b/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Filho\"><w:name w:val=\"Filho\"/><w:basedOn w:val=\"Pai\"/><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:color w:val=\"00B050\"/></w:rPr></w:style>\
<w:style w:type=\"character\" w:styleId=\"Enfase\"><w:name w:val=\"Ênfase\"/><w:basedOn w:val=\"Fontepargpadro\"/><w:rPr><w:i/></w:rPr></w:style></w:styles>"
    );
    let corpo = "<w:p><w:pPr><w:pStyle w:val=\"Ttulo1\"/></w:pPr><w:r><w:t>Título</w:t></w:r></w:p>\
<w:p><w:r><w:t xml:space=\"preserve\">Normal </w:t></w:r><w:r><w:rPr><w:rStyle w:val=\"Enfase\"/><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/></w:rPr><w:t>ênfase</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Filho\"/><w:jc w:val=\"left\"/></w:pPr><w:r><w:t>filho à esquerda</w:t></w:r></w:p>";
    let d = ler(&docx(&[("word/document.xml", &format!("<w:document {W}><w:body>{corpo}</w:body></w:document>")), ("word/styles.xml", &estilos), ("word/theme/theme1.xml", tema)])).unwrap();
    let nomes: Vec<&str> = d.estilos.lista.iter().map(|e| e.codigo.as_str()).collect();
    assert_eq!(nomes, ["Normal", "Heading1", "Pai", "Filho", "Enfase"], "o Default Paragraph Font não entra; o Ttulo1 vira Heading1");
    assert_eq!((d.estilos.padrao.familia.nome(), d.estilos.padrao.tamanho, d.estilos.padrao.depois), ("+minorHAnsi", 11.0, Some(8.0)));
    let titulo = d.estilos.resolvido_do_bloco(&d.blocos[0]).unwrap();
    assert_eq!((titulo.cor, titulo.tamanho, titulo.bits & SERIFA, titulo.alinhamento), (0x2F54_96FF, 16.0, SERIFA, Alinhamento::Justificado), "Cambria do tema; o justificado vem do Normal");
    assert_eq!(d.blocos[1].atrib.alinhamento, Alinhamento::Justificado, "o Normal carimba o parágrafo sem estilo");
    let t = &d.blocos[1].conteudo.textos()[0][1];
    assert_eq!((t.estilo, t.fmt.familia.nome()), (ITALICO | SERIFA, "Georgia"));
    assert_eq!(d.estilos.pegar(t.fmt.estilo_de_caractere).map(|e| e.nome.as_str()), Some("Ênfase"));
    let filho = d.estilos.do_bloco(&d.blocos[2]).unwrap();
    assert_eq!(d.estilos.pegar(filho.herda).map(|e| e.nome.as_str()), Some("Pai"));
    assert_eq!(d.blocos[2].atrib.alinhamento, Alinhamento::Esquerda, "o w:jc direto ganha do estilo");
    let volta = ida_e_volta(&d);
    assert_eq!(volta.estilos, d.estilos);
    assert_eq!(sem_ids(&volta), sem_ids(&d));
    let pelo_fdoz = crate::fdoz::ler(&crate::fdoz::gravar(&d).unwrap()).unwrap();
    assert_eq!(pelo_fdoz.estilos, d.estilos);
    assert_eq!(sem_ids(&pelo_fdoz), sem_ids(&d));
}

/// O estilo filho que desliga o que o pai liga (`<w:b w:val="0"/>`, o `w:jc` à esquerda, o
/// `w:keepNext` desligado) vence o pai e o padrão, e volta igual pelo `.docx` e pelo `.fdoz`.
#[test]
fn estilo_filho_desliga_o_do_pai_e_volta() {
    use featherdocs_core::modelo::{MANTER_COM_PROXIMO, VERSALETE};
    let estilos = format!(
        "<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:b/></w:rPr></w:rPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:styleId=\"Pai\"><w:name w:val=\"Pai\"/><w:pPr><w:keepNext/><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:i/><w:smallCaps/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Filho\"><w:name w:val=\"Filho\"/><w:basedOn w:val=\"Pai\"/><w:pPr><w:keepNext w:val=\"0\"/><w:jc w:val=\"left\"/></w:pPr><w:rPr><w:b w:val=\"0\"/><w:smallCaps w:val=\"0\"/></w:rPr></w:style></w:styles>"
    );
    let corpo = "<w:p><w:pPr><w:pStyle w:val=\"Filho\"/></w:pPr><w:r><w:t>filho</w:t></w:r></w:p>";
    let d = ler(&docx(&[("word/document.xml", &format!("<w:document {W}><w:body>{corpo}</w:body></w:document>")), ("word/styles.xml", &estilos)])).unwrap();
    let confere = |d: &Documento| {
        let f = d.estilos.resolvido_do_bloco(&d.blocos[0]).unwrap();
        assert_eq!(f.bits & (NEGRITO | ITALICO), ITALICO, "o negrito do padrão desliga; o itálico do pai fica");
        assert_eq!(f.alinhamento, Alinhamento::Esquerda);
        assert_eq!((f.mais_letra.efeitos & VERSALETE, f.mais_paragrafo.fluxo & MANTER_COM_PROXIMO), (0, 0));
        assert_eq!(d.blocos[0].atrib.alinhamento, Alinhamento::Esquerda, "o parágrafo carimbado pelo filho fica à esquerda");
    };
    confere(&d);
    let xml = crate::docx_gravar::estilos_xml(&d);
    let filho = &xml[xml.find("w:styleId=\"Filho\"").unwrap()..];
    let filho = &filho[..filho.find("</w:style>").unwrap()];
    for tem in ["<w:b w:val=\"0\"/>", "<w:smallCaps w:val=\"0\"/>", "<w:keepNext w:val=\"0\"/>", "<w:jc w:val=\"left\"/>"] {
        assert!(filho.contains(tem), "{tem} em {filho}");
    }
    let volta = ida_e_volta(&d);
    confere(&volta);
    assert_eq!(volta.estilos, d.estilos);
    let pelo_fdoz = crate::fdoz::ler(&crate::fdoz::gravar(&d).unwrap()).unwrap();
    assert_eq!(pelo_fdoz.estilos, d.estilos);
}

/// O parágrafo com `w:outlineLvl` (sem estilo de título) entra na estrutura; o `w:pageBreakBefore` sai
/// como quebra no LaTeX e no Markdown exportados.
#[test]
fn nivel_de_topico_na_estrutura_e_quebra_antes_nos_exportadores() {
    use featherdocs_core::modelo::QUEBRA_ANTES;
    let d = ler(&corpo("<w:p><w:pPr><w:outlineLvl w:val=\"1\"/></w:pPr><w:r><w:t>Tópico</w:t></w:r></w:p><w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>Nova página</w:t></w:r></w:p>")).unwrap();
    assert!(matches!(d.blocos[0].conteudo, Conteudo::Paragrafo { .. }) && d.blocos[0].atrib.mais.nivel_topico == 2);
    assert!(d.blocos[1].atrib.mais.fluxo & QUEBRA_ANTES != 0 && d.blocos.len() == 2, "a quebra fica no parágrafo, sem bloco a mais");
    let s = featherdocs_core::sessao::Sessao::com_documento(d.clone());
    assert_eq!(s.estrutura().iter().map(|t| (t.nivel, t.texto.as_str())).collect::<Vec<_>>(), [(2, "Tópico")]);
    let tex = crate::exportar::latex(&d);
    assert!(tex.contains("\\newpage\n\nNova página"), "{tex}");
    let md = crate::exportar::markdown(&d);
    assert!(md.contains("<div style=\"page-break-after: always\"></div>\n\nNova página"), "{md}");
}

#[test]
fn propriedades_da_tabela_vao_e_voltam_pelo_fdoz_e_pelo_docx() {
    let tc = |pr: &str, t: &str| format!("<w:tc><w:tcPr>{pr}</w:tcPr><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>");
    let d = ler(&corpo(&format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"2500\" w:type=\"pct\"/><w:jc w:val=\"center\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr>\
         <w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"4000\"/></w:tblGrid>\
         <w:tr><w:trPr><w:trHeight w:val=\"600\"/></w:trPr>{}{}</w:tr>\
         <w:tr>{}{}{}</w:tr></w:tbl>",
        tc("<w:gridSpan w:val=\"2\"/><w:shd w:val=\"clear\" w:fill=\"FFC000\"/>", "largo"),
        tc("<w:vMerge w:val=\"restart\"/><w:vAlign w:val=\"center\"/>", "alto"),
        tc("", "1"),
        tc("", "2"),
        tc("<w:vMerge/>", ""),
    )))
    .unwrap();
    let b = &d.blocos[0];
    let Conteudo::Tabela { linhas, .. } = &b.conteudo else { panic!() };
    assert_eq!(linhas.iter().map(Vec::len).collect::<Vec<_>>(), vec![3, 3], "a célula encoberta pelo gridSpan fica, vazia");
    assert_eq!(b.mesclagens, vec![MesclagemTabela { linha: 0, coluna: 0, colunas: 2 }]);
    assert_eq!(b.tabela.colunas, vec![100.0, 100.0, 200.0]);
    assert_eq!((b.tabela.largura_pct, b.tabela.fixa, b.atrib.alinhamento), (50.0, true, Alinhamento::Centro));
    assert_eq!(b.tabela.celula(0, 0).map(|c| c.fundo), Some(0xFFC000FF));
    assert_eq!(b.tabela.celula(0, 2).map(|c| (c.linhas, c.vertical)), Some((2, 1)));
    assert_eq!(b.tabela.altura(0).map(|a| a.altura), Some(30.0));

    let pelo_fdoz = crate::fdoz::ler(&crate::fdoz::gravar(&d).unwrap()).unwrap();
    assert_eq!(pelo_fdoz.blocos[0].tabela, b.tabela);
    let de_volta = ler(&gravar(&pelo_fdoz).unwrap()).unwrap();
    assert_eq!(de_volta.blocos[0].tabela, b.tabela);
    assert_eq!(de_volta.blocos[0].mesclagens, b.mesclagens);
}

/// A célula com dois parágrafos e uma tabela dentro guarda os blocos, mostra o texto deles e volta
/// igual pelo `.docx` e pelo `.fdoz`; editado o texto da célula, sai o texto (sem os blocos velhos).
#[test]
fn celula_com_blocos_volta_e_a_edicao_vence() {
    let cel = |x: &str| format!("<w:tc><w:p><w:r><w:t>{x}</w:t></w:r></w:p></w:tc>");
    let dentro = format!("<w:tbl><w:tr>{}{}</w:tr></w:tbl>", cel("a"), cel("b"));
    let xml = format!("<w:tbl><w:tr><w:tc><w:p><w:r><w:t>um</w:t></w:r></w:p><w:p><w:r><w:t>dois</w:t></w:r></w:p>{dentro}<w:p/></w:tc>{}</w:tr></w:tbl>", cel("só"));
    let d = ler(&corpo(&xml)).unwrap();
    let confere = |d: &Documento| {
        assert_eq!(d.blocos.len(), 1, "a tabela de dentro não sai da célula");
        let b = &d.blocos[0];
        let Conteudo::Tabela { linhas, .. } = &b.conteudo else { panic!() };
        let c = b.tabela.celula(0, 0).unwrap();
        assert_eq!(c.blocos.len(), 4);
        assert!(matches!(&c.blocos[2].conteudo, Conteudo::Tabela { linhas, .. } if texto_puro(&linhas[0][1]) == "b"));
        assert_eq!(texto_puro(&linhas[0][0]), format!("um{q}dois{q}a b{q}", q = QUEBRA_DE_LINHA));
        assert!(c.blocos_valem(&linhas[0][0]));
        assert!(b.tabela.celula(0, 1).is_none(), "a célula de um parágrafo só fica só texto");
    };
    confere(&d);
    confere(&ida_e_volta(&d));
    confere(&crate::fdoz::ler(&crate::fdoz::gravar(&d).unwrap()).unwrap());
    let mut editado = d.clone();
    if let Conteudo::Tabela { linhas, .. } = &mut editado.blocos[0].conteudo {
        linhas[0][0] = vec![Trecho::simples("novo")];
    }
    let volta = ida_e_volta(&editado);
    let Conteudo::Tabela { linhas, .. } = &volta.blocos[0].conteudo else { panic!() };
    assert_eq!(texto_puro(&linhas[0][0]), "novo");
    assert!(volta.blocos[0].tabela.celula(0, 0).is_none_or(|c| c.blocos.is_empty()));
}

/// Fase 5: duas seções (retrato com cabeçalho próprio, depois paisagem), cabeçalho de páginas pares,
/// tabela no rodapé, marca d'água e o resto do `w:sectPr` vão e voltam pelo `.docx` e pelo `.fdoz`.
#[test]
fn secoes_faixas_e_pagina_do_word_voltam() {
    use featherdocs_core::modelo::{Faixas, InicioDeSecao, MaisDocumento, Secao};
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("um")] });
    d.acrescentar(Conteudo::QuebraDeSecao { inicio: InicioDeSecao::ProximaPagina });
    d.blocos[1].secao = Some(Box::new(Secao { pagina: ConfigPagina::a4(), cabecalho: Faixas { esquerda: "primeira seção".into(), ..Faixas::default() }, rodape: Faixas::default(), ..Default::default() }));
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("dois")] });
    let a4 = ConfigPagina::a4();
    d.pagina = ConfigPagina { largura: a4.altura, altura: a4.largura, ..a4 };
    d.extras.cabecalho = Faixas { esquerda: "ímpar".into(), estilo: NEGRITO, tamanho: 14.0, cor: 0xC00000FF, ..Faixas::default() };
    d.extras.rodape = Faixas { esquerda: "a b".into(), blocos: vec![Bloco::novo(90, Conteudo::Tabela { cabecalho: false, linhas: vec![vec![vec![Trecho::simples("a")], vec![Trecho::simples("b")]]] })], ..Faixas::default() };
    d.extras.rodape.lida = d.extras.rodape.assinatura();
    (d.extras.marca, d.extras.marca_cor, d.extras.pagina_inicial) = ("RASCUNHO".into(), 0xC0C0C066, 3);
    d.extras.documento = MaisDocumento { medianiz: 28.35, distancia_cabecalho: 50.0, colunas: 2, espaco_colunas: 18.0, formato_pagina: "upperRoman".into(), borda_estilo: String::new(), pares_diferentes: true, cabecalho_par: Faixas { direita: "par".into(), ..Faixas::default() }, ..MaisDocumento::default() };
    let confere = |v: &Documento| {
        assert_eq!(v.pagina, d.pagina);
        assert_eq!(v.blocos[1].secao, d.blocos[1].secao, "a seção do meio");
        let (x, y) = (&v.extras, &d.extras);
        assert_eq!((&x.cabecalho, &x.documento), (&y.cabecalho, &y.documento));
        // O Word pede um parágrafo depois da tabela: ele entra na primeira volta e fica.
        assert!(matches!(&x.rodape.blocos[..], [b, ..] if matches!(&b.conteudo, Conteudo::Tabela { linhas, .. } if texto_puro(&linhas[0][1]) == "b")), "{:?}", x.rodape);
        assert_eq!((&x.marca, x.marca_cor, x.pagina_inicial), (&y.marca, y.marca_cor, y.pagina_inicial));
    };
    let volta = ida_e_volta(&d);
    confere(&volta);
    confere(&crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap());
    // Editado o rodapé na tela, os blocos velhos não entram mais.
    let mut editado = volta.clone();
    editado.extras.rodape.esquerda = "novo".into();
    let de_novo = ida_e_volta(&editado);
    assert_eq!(de_novo.extras.rodape.esquerda, "novo");
    assert!(de_novo.extras.rodape.blocos.is_empty());
}

/// Fase 6: a imagem com texto alternativo, recorte, rotação e âncora, a imagem no meio do texto e a
/// caixa de texto (com o texto dela em blocos, lido uma vez só) voltam pelo `.docx` e pelo `.fdoz`.
#[test]
fn imagens_e_caixa_de_texto_do_word_voltam() {
    use featherdocs_core::modelo::{Flutuante, PosicaoFlutuante, PropsImagem, TEXTO_DA_CAIXA};
    let png = crate::base64::para_data_url("image/png", b"\x89PNG\r\n\x1a\nfalso");
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Imagem { origem: png.clone(), legenda: Vec::new(), largura: 120.0, altura: 60.0 });
    d.blocos[0].imagem = PropsImagem {
        descricao: "Logo".into(),
        recorte: [10.0, 5.0, 0.0, 2.5],
        rotacao: 90.0,
        espelhar_h: true,
        flutuante: Some(Flutuante { horizontal: PosicaoFlutuante { relativo: "margin".into(), alinhar: "right".into(), deslocamento: 0.0 }, vertical: PosicaoFlutuante { relativo: "paragraph".into(), alinhar: String::new(), deslocamento: 12.0 }, quebra: "tight".into(), lado: "left".into(), atras: false, distancias: [0.0, 0.0, 9.0, 9.0] }),
        ..PropsImagem::default()
    };
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("antes "), Trecho::objeto(Marca::Imagem { origem: png, largura: 12.0, altura: 12.0 }), Trecho::simples(" depois")] });
    let confere = |v: &Documento| {
        assert_eq!(v.blocos[0].imagem, d.blocos[0].imagem);
        let Conteudo::Paragrafo { texto } = &v.blocos[1].conteudo else { panic!("{:?}", v.blocos[1].conteudo) };
        assert!(matches!(texto.get(1).and_then(|t| t.marca.as_deref()), Some(Marca::Imagem { largura, .. }) if *largura == 12.0), "{texto:?}");
    };
    let volta = ida_e_volta(&d);
    confere(&volta);
    confere(&crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap());

    // A caixa de texto do Word, com a VML antiga no `mc:Fallback`.
    let txbx = "<w:txbxContent><w:p><w:r><w:t>dentro um</w:t></w:r></w:p><w:p><w:r><w:t>dentro dois</w:t></w:r></w:p></w:txbxContent>";
    let xml = format!("<w:p><w:r><mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice Requires=\"wps\"><w:drawing><wp:inline xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><wp:extent cx=\"1828800\" cy=\"457200\"/><wp:docPr id=\"5\" name=\"Caixa 5\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\"><wps:wsp xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\"><wps:spPr/><wps:txbx>{txbx}</wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback><w:pict><v:rect xmlns:v=\"urn:schemas-microsoft-com:vml\"><v:textbox>{txbx}</v:textbox></v:rect></w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><w:t>fora</w:t></w:r></w:p>");
    let d = ler(&corpo(&xml)).unwrap();
    let caixa = |d: &Documento| -> (String, Vec<String>, String) {
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!("{:?}", d.blocos) };
        let Some(Marca::ObjetoWord { xml, blocos, resumo, .. }) = texto[0].marca.as_deref() else { panic!("{texto:?}") };
        assert!(xml.contains(TEXTO_DA_CAIXA) && !xml.contains("dentro"), "o texto sai do XML guardado: {xml}");
        (resumo.clone(), blocos.iter().flat_map(|b| b.conteudo.textos()).map(|t| texto_puro(t)).collect(), texto_puro(texto))
    };
    let esperado = ("caixa de texto".to_string(), vec!["dentro um".to_string(), "dentro dois".to_string()], "fora".to_string());
    assert_eq!(d.blocos.len(), 1, "o texto da caixa não vira parágrafo solto: {:?}", d.blocos);
    assert_eq!(caixa(&d), esperado);
    let volta = ida_e_volta(&d);
    assert_eq!(caixa(&volta), esperado);
    assert_eq!(caixa(&crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap()), esperado);
}

/// Fase 7: campos guardados (MERGEFIELD, REF) e a data com formato, o indicador, a nota com dois
/// parágrafos e o formato das notas, e o texto movido voltam pelo `.docx` e pelo `.fdoz`.
#[test]
fn campos_indicadores_notas_e_movidos_voltam() {
    use featherdocs_core::campo;
    use featherdocs_core::modelo::{Marcador, QUEBRA_DE_PARAGRAFO};
    let mut d = Documento::vazio();
    let rev = |tipo| Some(Box::new(Revisao { tipo, autor: "Ana".into(), quando: "06/10/2026".into(), movido: true, antes: None }));
    let id = d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("Alvo"), Trecho { rev: rev(TipoDeRevisao::Remocao), ..Trecho::simples(" saiu") }] });
    d.marcadores.push(Marcador { nome: "sec1".into(), bloco: id });
    d.acrescentar(Conteudo::Paragrafo { texto: vec![
        Trecho::objeto(campo::do_word("MERGEFIELD Nome", "«Nome»")),
        Trecho::simples(" "),
        Trecho::objeto(campo::do_word("REF sec1 \\h", "Alvo")),
        Trecho::objeto(Marca::Campo { campo: campo::data_com_formato("d 'de' MMMM") }),
        Trecho::objeto(Marca::Nota { fim: false, texto: vec![Trecho::simples(&format!("um{QUEBRA_DE_PARAGRAFO}dois"))] }),
        Trecho { rev: rev(TipoDeRevisao::Insercao), ..Trecho::simples(" saiu") },
    ] });
    (d.extras.formato_notas, d.extras.documento.notas_por_pagina) = (2, true);
    let confere = |v: &Documento| {
        assert_eq!(v.marcadores.iter().map(|m| (m.nome.as_str(), v.blocos.iter().position(|b| b.id == m.bloco))).collect::<Vec<_>>(), [("sec1", Some(0))]);
        let Conteudo::Paragrafo { texto } = &v.blocos[1].conteudo else { panic!() };
        let marcas: Vec<&Marca> = texto.iter().filter_map(|t| t.marca.as_deref()).collect();
        let campos: Vec<&str> = marcas.iter().filter_map(|m| if let Marca::Campo { campo } = m { Some(campo.as_str()) } else { None }).collect();
        assert_eq!(campos.len(), 3, "{campos:?}");
        assert_eq!(campo::partes_do_word(campos[0]), Some(("MERGEFIELD Nome", "«Nome»")));
        assert_eq!(campo::partes_do_word(campos[1]), Some(("REF sec1 \\h", "Alvo")));
        assert_eq!(campo::formato_da_data(campos[2]), Some("d 'de' MMMM"));
        assert!(marcas.iter().any(|m| matches!(m, Marca::Nota { texto, .. } if texto_puro(texto) == format!("um{QUEBRA_DE_PARAGRAFO}dois"))), "{marcas:?}");
        let movidos: Vec<TipoDeRevisao> = v.blocos.iter().flat_map(|b| b.conteudo.textos()).flatten().filter_map(|t| t.rev.as_deref()).filter(|r| r.movido).map(|r| r.tipo).collect();
        assert_eq!(movidos, [TipoDeRevisao::Remocao, TipoDeRevisao::Insercao]);
        assert_eq!((v.extras.formato_notas, v.extras.documento.notas_por_pagina), (2, true));
    };
    let volta = ida_e_volta(&d);
    confere(&volta);
    confere(&crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap());
}

/// Fase 8: as propriedades do arquivo (core, app, custom), o idioma do trecho e o do documento, a
/// direção do texto, a hifenização e a tabulação padrão voltam pelo `.docx` e pelo `.fdoz`; o
/// português que o gravador põe sozinho não vira idioma do documento na volta.
#[test]
fn propriedades_idioma_e_direcao_voltam() {
    use featherdocs_core::modelo::{Familia, MaisDocumento, Meta, DIREITA_PARA_ESQUERDA, SEM_HIFENIZAR};
    let mut d = Documento::vazio();
    d.meta = Meta { titulo: "T".into(), autor: "Ana".into() };
    d.extras.documento = MaisDocumento { assunto: "Vendas".into(), palavras_chave: "anual".into(), descricao: "d".into(), criado: "2026-10-28T10:00:00Z".into(), modificado: "2026-10-29T10:00:00Z".into(), empresa: "Feather".into(), gerente: "Bia".into(), personalizadas: vec![("Projeto".into(), "Pena & cia".into())], hifenizar: true, tabulacao: 56.7, idioma: "es-ES".into(), ..Default::default() };
    let mut t = Trecho::simples("olá");
    (t.fmt.mais.outros, t.fmt.mais.idioma) = (DIREITA_PARA_ESQUERDA, Familia::de("he-IL"));
    d.acrescentar(Conteudo::Paragrafo { texto: vec![t] });
    d.blocos[0].atrib.mais.mais_fluxo = DIREITA_PARA_ESQUERDA | SEM_HIFENIZAR;
    let confere = |v: &Documento| {
        assert_eq!(v.meta, d.meta);
        assert_eq!(v.blocos[0].atrib.mais.mais_fluxo, d.blocos[0].atrib.mais.mais_fluxo);
        assert_eq!(v.blocos[0].conteudo, d.blocos[0].conteudo);
        assert_eq!(v.extras.documento, d.extras.documento);
        assert!(v.estilos.padrao.mais_letra.idioma.vazia(), "o idioma padrão fica no documento, não no estilo");
    };
    let volta = ida_e_volta(&d);
    confere(&volta);
    confere(&crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap());
}

#[test]
fn decoracao_presa_a_pagina_vai_e_volta_pelo_docx_e_pelo_fdoz() {
    use featherdocs_core::modelo::Decoracao;
    let mut d = Documento::vazio();
    let id = d.acrescentar(Conteudo::Paragrafo { texto: analisar("Capa") });
    d.acrescentar(Conteudo::Paragrafo { texto: analisar("Resto") });
    let svg = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHdpZHRoPSc0JyBoZWlnaHQ9JzQnLz4=";
    d.extras.decoracoes.push(Decoracao { origem: svg.into(), x: 400.0, y: 0.0, largura: 195.25, altura: 120.0, atras: true, bloco: Some(id) });
    let lido = ler(&gravar(&d).unwrap()).unwrap();
    let [dec] = lido.extras.decoracoes.as_slice() else { panic!("{:?}", lido.extras.decoracoes) };
    assert_eq!((dec.x, dec.y, dec.largura, dec.altura, dec.atras), (400.0, 0.0, 195.25, 120.0, true));
    let capa = lido.blocos.iter().find(|b| matches!(&b.conteudo, Conteudo::Paragrafo { texto } if texto_puro(texto) == "Capa")).unwrap();
    assert_eq!(dec.bloco, Some(capa.id), "a âncora fica no bloco da capa");
    assert!(lido.blocos.iter().all(|b| !matches!(b.conteudo, Conteudo::Imagem { .. })), "não vira imagem em linha");
    let pelo_fdoz = crate::fdoz::ler(&crate::fdoz::gravar(&lido).unwrap()).unwrap();
    assert_eq!(pelo_fdoz.extras.decoracoes, lido.extras.decoracoes);
    // No Word, a figura presa à página costuma ficar num parágrafo vazio comum: ele é uma linha em
    // branco do documento e não pode sumir (só o de 1 pt que o FeatherDocs grava some).
    let bytes = gravar(&d).unwrap();
    let mut arq = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut partes: Vec<(String, String)> = Vec::new();
    for i in 0..arq.len() {
        let mut f = arq.by_index(i).unwrap();
        let mut t = String::new();
        if std::io::Read::read_to_string(&mut f, &mut t).is_ok() {
            partes.push((f.name().to_string(), t));
        }
    }
    let marca = "<w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr>";
    for (nome, t) in &mut partes {
        if nome == "word/document.xml" {
            assert!(t.contains(marca), "o FeatherDocs grava a marca de 1 pt");
            *t = t.replacen(marca, "", 1);
        }
    }
    let partes: Vec<(&str, &str)> = partes.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let do_word = ler(&docx(&partes)).unwrap();
    let textos: Vec<String> = do_word.blocos.iter().map(|b| b.conteudo.textos().first().map(|t| texto_puro(t)).unwrap_or_default()).collect();
    assert_eq!(textos, ["", "Capa", "Resto"], "a linha em branco que segura a figura fica");
    assert_eq!(do_word.extras.decoracoes[0].bloco, Some(do_word.blocos[0].id), "a figura fica presa a ela");
}

#[test]
fn papel_timbrado_vai_e_volta_pelo_docx() {
    for id in ["timbrado", "timbrado-elegante", "comunicado"] {
        let mut d = featherdocs_core::modelos::criar(id).unwrap();
        d.extras.marca = "RASCUNHO".into();
        d.extras.primeira_diferente = true;
        d.extras.cabecalho_primeira = featherdocs_core::modelo::Faixas { centro: "Só na capa".into(), ..Default::default() };
        let volta = ler(&crate::docx_gravar::gravar(&d).unwrap()).unwrap();
        let (a, b) = (&d.extras, &volta.extras);
        assert_eq!((b.cabecalho.estilo, b.cabecalho.tamanho, b.cabecalho.cor), (a.cabecalho.estilo, a.cabecalho.tamanho, a.cabecalho.cor), "{id}: a letra do timbre");
        assert_eq!((&b.cabecalho.esquerda, &b.rodape.esquerda, &b.rodape.centro), (&a.cabecalho.esquerda, &a.rodape.esquerda, &a.rodape.centro), "{id}");
        assert_eq!(b.marca, "RASCUNHO", "{id}: a marca d'água");
        assert_eq!(b.cabecalho_primeira.centro, "Só na capa", "{id}: a faixa da primeira página");
        let toda_pagina = |x: &featherdocs_core::modelo::Extras| x.decoracoes.iter().filter(|d| d.bloco.is_none()).map(|d| (d.x.round(), d.y.round(), d.largura.round(), d.atras)).collect::<Vec<_>>();
        assert_eq!(toda_pagina(b), toda_pagina(a), "{id}: o timbre fica em toda página, na mesma posição e ordem");
    }
}

/// Fase 9: a formatação e o parágrafo sugeridos, a marca de parágrafo e a linha inseridas, a dica do
/// link, o negrito no comentário, as entradas do sumário e a fonte embutida voltam pelo `.docx` e
/// pelo `.fdoz`; rejeitar a formatação sugerida volta à de antes.
#[test]
fn sugestoes_do_bloco_dica_comentario_sumario_e_fonte_voltam() {
    use featherdocs_core::modelo::{Comentario, Familia, FonteEmbutida, Fmt, Marca, Revisao, RevisoesDoBloco, TipoDeRevisao};
    let rev = |tipo| Revisao { tipo, autor: "Ana".into(), quando: "28/10/2026".into(), movido: false, antes: None };
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::sumario(3));
    d.extras.documento.entradas_sumario = vec![(1, "Introdução".into(), "1".into()), (2, "Método".into(), "2".into())];
    let mut link = Trecho { link: Some("https://example.com".into()), ..Trecho::simples("site") };
    link.fmt.mais.dica = Familia::de("Abrir o site");
    let negrito = Trecho { estilo: NEGRITO, rev: Some(Box::new(Revisao { antes: Some(Box::new((0, Fmt::default()))), ..rev(TipoDeRevisao::Formatacao) })), ..Trecho::simples("forte") };
    let id = d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::objeto(Marca::Comentario { id: 1, fim: false }), negrito, Trecho::simples(" e "), link, Trecho::objeto(Marca::Comentario { id: 1, fim: true })] });
    let b = d.blocos.iter_mut().find(|b| b.id == id).unwrap();
    b.atrib.alinhamento = Alinhamento::Centro;
    b.revisao = Some(Box::new(RevisoesDoBloco { paragrafo: Some((rev(TipoDeRevisao::Formatacao), featherdocs_core::modelo::Atrib::default())), marca: Some(rev(TipoDeRevisao::Insercao)), linhas: Vec::new() }));
    let t = d.acrescentar(Conteudo::Tabela { cabecalho: false, linhas: vec![vec![vec![Trecho::simples("a")]], vec![vec![Trecho::simples("b")]]] });
    d.blocos.iter_mut().find(|b| b.id == t).unwrap().revisao = Some(Box::new(RevisoesDoBloco { linhas: vec![(1, rev(TipoDeRevisao::Insercao))], ..Default::default() }));
    d.comentarios.push(Comentario { id: 1, autor: "Bia".into(), texto: "muito bom".into(), trechos: vec![Trecho { estilo: NEGRITO, ..Trecho::simples("muito") }, Trecho::simples(" bom")], ..Default::default() });
    d.extras.documento.fontes_embutidas = vec![FonteEmbutida { nome: "Minha Fonte".into(), variante: "embedRegular".into(), chave: "{00000000-0000-0000-0000-000000000001}".into(), subconjunto: false, bytes: vec![1, 2, 3] }];
    let confere = |v: &Documento| {
        let x = &v.extras.documento;
        assert_eq!((&x.entradas_sumario, &x.fontes_embutidas), (&d.extras.documento.entradas_sumario, &d.extras.documento.fontes_embutidas));
        let p = v.blocos.iter().find(|b| matches!(&b.conteudo, Conteudo::Paragrafo { texto } if texto_puro(texto).contains("forte"))).expect("o parágrafo");
        assert_eq!(p.revisao, d.blocos[1].revisao, "a sugestão do parágrafo e a marca");
        let Conteudo::Paragrafo { texto } = &p.conteudo else { unreachable!() };
        let forte = texto.iter().find(|t| t.texto == "forte").unwrap();
        assert_eq!(forte.rev.as_deref().map(|r| (r.tipo, r.antes.as_deref().map(|a| a.0))), Some((TipoDeRevisao::Formatacao, Some(0))));
        assert_eq!(texto.iter().find(|t| t.link.is_some()).map(|t| t.fmt.mais.dica.nome()), Some("Abrir o site"));
        let tabela = v.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Tabela { .. })).unwrap();
        assert_eq!(tabela.revisao.as_deref().map(|r| r.linhas.iter().map(|(i, r)| (*i, r.tipo)).collect::<Vec<_>>()), Some(vec![(1, TipoDeRevisao::Insercao)]));
        assert_eq!(v.comentarios[0].trechos_validos(), Some(d.comentarios[0].trechos.as_slice()));
    };
    let volta = ida_e_volta(&d);
    confere(&volta);
    confere(&crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap());

    // Rejeitar tudo: o negrito sai, o parágrafo volta ao de antes e a linha inserida some.
    let mut s = featherdocs_core::sessao::Sessao::com_documento(volta);
    s.revisoes_resolver(false, true);
    let v = s.documento();
    let p = v.blocos.iter().find(|b| matches!(&b.conteudo, Conteudo::Paragrafo { texto } if texto_puro(&texto[..]).contains("forte"))).unwrap();
    let Conteudo::Paragrafo { texto } = &p.conteudo else { unreachable!() };
    assert!(texto.iter().all(|t| t.estilo & NEGRITO == 0 && t.rev.is_none()), "{texto:?}");
    assert!(p.revisao.is_none() && p.atrib.alinhamento != Alinhamento::Centro);
    assert!(matches!(&v.blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Tabela { .. })).unwrap().conteudo, Conteudo::Tabela { linhas, .. } if linhas.len() == 1));
}

#[test]
fn avisos_ao_abrir_dizem_o_que_nao_aparece_igual() {
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("Oi")] });
    let comum = gravar(&d).unwrap();
    assert!(avisos(&comum, &ler(&comum).unwrap()).is_empty(), "documento comum não tem aviso");
    // Um pacote com macro e um documento com uma imagem girada.
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("word/vbaProject.bin", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut zip, b"x").unwrap();
    let pacote = zip.finish().unwrap().into_inner();
    d.acrescentar(Conteudo::Imagem { origem: "data:image/png;base64,AA==".into(), legenda: Vec::new(), largura: 10.0, altura: 10.0 });
    d.blocos.last_mut().unwrap().imagem.rotacao = 90.0;
    let v = avisos(&pacote, &d);
    assert_eq!(v.len(), 2);
    assert!(v[0].contains("macros") && v[1].contains("giradas"));
}

#[test]
fn secao_em_paisagem_e_numeracao_que_recomeca_vao_e_voltam() {
    use featherdocs_core::modelo::{InicioDeSecao, Secao};
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("capa")] });
    d.acrescentar(Conteudo::QuebraDeSecao { inicio: InicioDeSecao::ProximaPagina });
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("texto")] });
    let mut deitada = d.pagina;
    (deitada.largura, deitada.altura) = (d.pagina.altura, d.pagina.largura);
    d.blocos[1].secao = Some(Box::new(Secao { pagina: deitada, cabecalho: d.extras.cabecalho.clone(), rodape: d.extras.rodape.clone(), numero_da_seguinte: 5, ..Secao::default() }));
    d.extras.pagina_inicial = 3;
    let lido = ler(&gravar(&d).unwrap()).unwrap();
    assert_eq!(lido.extras.pagina_inicial, 3);
    let s = lido.blocos[1].secao.as_deref().expect("a seção guarda o papel e o recomeço");
    assert_eq!((s.numero_da_seguinte, s.pagina.largura > s.pagina.altura), (5, true));
    assert!(lido.pagina.largura < lido.pagina.altura, "a última seção segue em pé");
}

#[test]
fn primeira_pagina_e_pares_da_secao_vao_e_voltam() {
    use featherdocs_core::modelo::{Faixas, InicioDeSecao, Secao};
    let faixa = |t: &str| Faixas { centro: t.into(), ..Faixas::default() };
    let mut d = Documento::vazio();
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("capa")] });
    d.acrescentar(Conteudo::QuebraDeSecao { inicio: InicioDeSecao::ProximaPagina });
    d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("texto")] });
    d.extras.documento.pares_diferentes = true;
    d.extras.cabecalho = faixa("corpo");
    d.extras.documento.cabecalho_par = faixa("corpo par");
    d.blocos[1].secao = Some(Box::new(Secao {
        pagina: d.pagina,
        cabecalho: faixa("capa"),
        primeira_diferente: true,
        cabecalho_primeira: faixa("capa 1"),
        cabecalho_par: faixa("capa par"),
        ..Secao::default()
    }));
    let lido = ler(&gravar(&d).unwrap()).unwrap();
    let s = lido.blocos[1].secao.as_deref().expect("a seção guarda as faixas dela");
    assert!(s.primeira_diferente);
    assert_eq!((s.cabecalho_primeira.centro.as_str(), s.cabecalho_par.centro.as_str()), ("capa 1", "capa par"));
    assert!(!lido.extras.primeira_diferente, "o titlePg da seção não vaza para o documento");
    assert_eq!(lido.extras.documento.cabecalho_par.centro, "corpo par");
}

#[test]
fn formulario_preenchido_volta_ao_word() {
    // Uma caixa desmarcada e uma lista com o texto de exemplo, como o Word grava.
    let corpo = format!(
        "<w:document {W} xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\"><w:body><w:p>\
         <w:r><w:t xml:space=\"preserve\">Aceito: </w:t></w:r>\
         <w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val=\"0\"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>☐</w:t></w:r></w:sdtContent></w:sdt>\
         <w:r><w:t xml:space=\"preserve\"> Turno: </w:t></w:r>\
         <w:sdt><w:sdtPr><w:showingPlcHdr/><w:dropDownList><w:listItem w:displayText=\"Manhã\" w:value=\"1\"/><w:listItem w:displayText=\"Tarde\" w:value=\"2\"/></w:dropDownList></w:sdtPr><w:sdtContent><w:r><w:t>Escolha um item.</w:t></w:r></w:sdtContent></w:sdt>\
         </w:p></w:body></w:document>"
    );
    let lido = ler(&docx(&[("[Content_Types].xml", "<Types/>"), ("word/document.xml", &corpo)])).unwrap();
    let mut s = featherdocs_core::sessao::Sessao::com_documento(lido);
    let id = s.documento().blocos[0].id;
    let posicao = |s: &featherdocs_core::sessao::Sessao, texto: &str| {
        let t = featherdocs_core::alvo::caracteres_alvo(&s.documento().blocos[0].conteudo, None);
        let alvo: Vec<char> = texto.chars().collect();
        t.windows(alvo.len()).position(|w| w == alvo.as_slice()).unwrap()
    };
    let caixa = posicao(&s, "☐");
    s.ir_para(featherdocs_core::cursor::Pos { bloco: id, celula: None, desl: caixa });
    s.controle_alternar().expect("o cursor está na caixa");
    let lista = posicao(&s, "Escolha");
    s.ir_para(featherdocs_core::cursor::Pos { bloco: id, celula: None, desl: lista });
    s.controle_escolher("Tarde").unwrap();
    let saida = gravar(s.documento()).unwrap();
    let xml = String::from_utf8(parte(&mut zip::ZipArchive::new(std::io::Cursor::new(saida.as_slice())).unwrap(), "word/document.xml").unwrap()).unwrap();
    assert!(xml.contains("<w14:checked w14:val=\"1\"/>") && xml.contains("☒"), "{xml}");
    assert!(xml.contains(">Tarde<") && !xml.contains("showingPlcHdr"), "{xml}");
}

#[test]
fn campo_criado_no_featherdocs_vai_e_volta_do_word() {
    use featherdocs_core::controle::TipoDeControle as T;
    let mut s = featherdocs_core::sessao::Sessao::default();
    s.inserir_texto("Aceito: ");
    s.controle_inserir(T::Caixa, "Aceito", &[], "").unwrap();
    s.controle_inserir(T::Lista, "Turno", &["Manhã".into(), "Tarde".into()], "Escolha um item.").unwrap();
    let saida = gravar(s.documento()).unwrap();
    let xml = String::from_utf8(parte(&mut zip::ZipArchive::new(std::io::Cursor::new(saida.as_slice())).unwrap(), "word/document.xml").unwrap()).unwrap();
    assert!(xml.contains("<w:sdt><w:sdtPr><w:alias w:val=\"Aceito\"/>") && xml.contains("xmlns:w14="), "{xml}");
    let lido = featherdocs_core::sessao::Sessao::com_documento(ler(&saida).unwrap());
    let campos = lido.campos();
    assert_eq!(campos.iter().map(|c| (c.info.tipo, c.info.titulo.as_str())).collect::<Vec<_>>(), [(T::Caixa, "Aceito"), (T::Lista, "Turno")]);
}

#[test]
fn colunas_de_uma_secao_do_meio_nao_valem_para_o_documento() {
    // Seção 1: uma coluna; seção 2 (contínua): duas; a principal (a do corpo), sem w:cols: uma.
    let d = ler(&corpo(r#"<w:p><w:r><w:t>antes</w:t></w:r></w:p>
<w:p><w:pPr><w:sectPr><w:type w:val="nextPage"/></w:sectPr></w:pPr></w:p>
<w:p><w:r><w:t>em colunas</w:t></w:r></w:p>
<w:p><w:pPr><w:sectPr><w:type w:val="continuous"/><w:cols w:num="2" w:space="566"/></w:sectPr></w:pPr></w:p>
<w:p><w:r><w:t>depois</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#)).unwrap();
    assert_eq!(d.extras.documento.colunas, 0, "a seção principal é de uma coluna");
    let toda = ler(&corpo(r#"<w:p><w:r><w:t>jornal</w:t></w:r></w:p><w:sectPr><w:cols w:num="3" w:space="360"/></w:sectPr>"#)).unwrap();
    assert_eq!(toda.extras.documento.colunas, 3);
}

/// Tabela dentro de tabela, seção em colunas, nota com tabela e imagem ancorada: os textos, as tabelas,
/// as âncoras e as colunas do .docx continuam lá depois de abrir e salvar (duas vezes).
#[test]
fn variacoes_do_word_e_do_libreoffice_nao_perdem_nada_ao_salvar() {
    fn textos(bytes: &[u8]) -> String {
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut todos = Vec::new();
        for parte in ["word/document.xml", "word/footnotes.xml"] {
            let mut xml = String::new();
            if let Ok(mut f) = z.by_name(parte) { std::io::Read::read_to_string(&mut f, &mut xml).unwrap(); }
            for p in xml.split("<w:t").skip(1) {
                let p = &p[p.find('>').unwrap() + 1..];
                let t = &p[..p.find("</w:t>").unwrap_or(0)];
                if !t.is_empty() { todos.push(t.to_string()); }
            }
            let n = |s: &str| xml.matches(s).count();
            todos.push(format!("[{parte}: tbl={} anchor={} inline={} cols={}]", n("<w:tbl>"), n("<wp:anchor"), n("<wp:inline"), xml.contains("w:num=\"2\"")));
        }
        todos.join("|")
    }
    let celula = |t: &str| format!("<w:tc><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>");
    let interna = format!("<w:tbl><w:tr>{}{}</w:tr></w:tbl>", celula("i1"), celula("i2"));
    let casos: Vec<(&str, Vec<u8>)> = vec![
        ("tabela_em_tabela", corpo(&format!("<w:tbl><w:tr><w:tc>{interna}<w:p><w:r><w:t>fora</w:t></w:r></w:p></w:tc>{}</w:tr></w:tbl>", celula("B")))),
        ("colunas", corpo("<w:p><w:r><w:t>antes</w:t></w:r></w:p><w:p><w:pPr><w:sectPr><w:cols w:num=\"2\" w:space=\"708\"/></w:sectPr></w:pPr><w:r><w:t>em duas</w:t></w:r></w:p><w:p><w:r><w:t>depois</w:t></w:r></w:p><w:sectPr><w:cols w:num=\"2\"/></w:sectPr>")),
        ("nota_com_tabela", docx(&[
            ("word/document.xml", &format!("<w:document {W}><w:body><w:p><w:r><w:t>Texto</w:t></w:r><w:r><w:footnoteReference w:id=\"1\"/></w:r></w:p></w:body></w:document>")),
            ("word/footnotes.xml", &format!("<w:footnotes {W}><w:footnote w:id=\"1\"><w:p><w:r><w:t>nota</w:t></w:r></w:p><w:tbl><w:tr>{}{}</w:tr></w:tbl></w:footnote></w:footnotes>", celula("n1"), celula("n2"))),
        ])),
        ("imagem_ancorada", corpo("<w:p><w:r><w:t>com figura</w:t></w:r><w:r><w:drawing><wp:anchor xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" behindDoc=\"0\" distT=\"0\" distB=\"0\" distL=\"114300\" distR=\"114300\" simplePos=\"0\" relativeHeight=\"1\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\"><wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"column\"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx=\"914400\" cy=\"914400\"/><wp:wrapSquare wrapText=\"bothSides\"/><wp:docPr id=\"1\" name=\"Imagem 1\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:blipFill><a:blip r:embed=\"rId8\"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p>")),
    ];
    for (nome, bytes) in casos {
        let d = ler(&bytes).unwrap();
        let volta = gravar(&d).unwrap();
        let d2 = ler(&volta).unwrap();
        let volta2 = gravar(&d2).unwrap();
        // A nota gravada começa com um espaço depois do número; o resto tem de ser igual.
        let sem_espaco = |b: &[u8]| textos(b).replace("| |", "|");
        assert_eq!(sem_espaco(&volta), textos(&bytes), "{nome}: perdeu algo ao salvar");
        assert_eq!(sem_espaco(&volta2), textos(&bytes), "{nome}: perdeu algo na segunda volta");
    }
}

/// O link e a imagem da nota apontam para `footnotes.xml.rels`: voltam iguais ao abrir e salvar.
#[test]
fn nota_com_link_e_imagem_volta_igual() {
    let wp = "xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";
    let imagem = "<w:p><w:r><w:drawing><wp:inline><wp:extent cx=\"914400\" cy=\"457200\"/><wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:blipFill><a:blip r:embed=\"rId2\"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>";
    let bytes = docx(&[
        ("word/document.xml", &format!("<w:document {W}><w:body><w:p><w:r><w:t>Texto</w:t></w:r><w:r><w:footnoteReference w:id=\"1\"/></w:r></w:p></w:body></w:document>")),
        ("word/footnotes.xml", &format!("<w:footnotes {W} {wp}><w:footnote w:id=\"1\"><w:p><w:r><w:t xml:space=\"preserve\">veja </w:t></w:r><w:hyperlink r:id=\"rId1\"><w:r><w:t>o site</w:t></w:r></w:hyperlink></w:p>{imagem}</w:footnote></w:footnotes>")),
        ("word/_rels/footnotes.xml.rels", "<Relationships><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"http://exemplo.org/\" TargetMode=\"External\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/n.png\"/></Relationships>"),
        ("word/media/n.png", "PNG"),
    ]);
    // O link do texto e a origem de cada imagem da nota.
    let da_nota = |d: &Documento| {
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!() };
        let Some(Marca::Nota { texto, .. }) = texto.iter().find_map(|t| t.marca.as_deref()).cloned() else { panic!("{texto:?}") };
        let links: Vec<_> = texto.iter().filter_map(|t| t.link.clone().map(|l| (t.texto.clone(), l))).collect();
        let imagens: Vec<_> = texto.iter().filter_map(|t| match t.marca.as_deref() {
            Some(Marca::ObjetoWord { blocos, .. }) => blocos.iter().find_map(|b| match &b.conteudo { Conteudo::Imagem { origem, .. } => Some(origem.clone()), _ => None }),
            _ => None,
        }).collect();
        (texto_puro(&texto), links, imagens)
    };
    let d = ler(&bytes).unwrap();
    let primeira = da_nota(&d);
    assert_eq!(primeira.1, vec![("o site".to_string(), "http://exemplo.org/".to_string())]);
    assert_eq!(primeira.2.len(), 1, "a imagem da nota não pode sumir: {primeira:?}");
    assert!(primeira.2[0].starts_with("data:image/png"), "{:?}", primeira.2);
    let volta = ler(&gravar(&d).unwrap()).unwrap();
    assert_eq!(da_nota(&volta), primeira);
    assert_eq!(da_nota(&ida_e_volta(&volta)), primeira);
}

/// O link do comentário aponta para `comments.xml.rels`: o endereço volta igual ao abrir e salvar.
#[test]
fn comentario_com_link_volta_com_o_endereco() {
    let bytes = docx(&[
        ("word/document.xml", &format!("<w:document {W}><w:body><w:p><w:commentRangeStart w:id=\"0\"/><w:r><w:t>Texto</w:t></w:r><w:commentRangeEnd w:id=\"0\"/><w:r><w:commentReference w:id=\"0\"/></w:r></w:p></w:body></w:document>")),
        ("word/comments.xml", &format!("<w:comments {W}><w:comment w:id=\"0\" w:author=\"Ana\"><w:p><w:r><w:t xml:space=\"preserve\">veja </w:t></w:r><w:hyperlink r:id=\"rId1\"><w:r><w:t>o site</w:t></w:r></w:hyperlink></w:p><w:p><w:r><w:t>e mais</w:t></w:r></w:p></w:comment></w:comments>")),
        ("word/_rels/comments.xml.rels", "<Relationships><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"http://exemplo.org/\" TargetMode=\"External\"/></Relationships>"),
    ]);
    let links = |d: &Documento| d.comentarios[0].trechos.iter().filter_map(|t| t.link.clone().map(|l| (t.texto.clone(), l))).collect::<Vec<_>>();
    let d = ler(&bytes).unwrap();
    assert_eq!(d.comentarios[0].texto, "veja o site\ne mais");
    assert_eq!(links(&d), vec![("o site".to_string(), "http://exemplo.org/".to_string())]);
    let volta = ida_e_volta(&d);
    assert_eq!(volta.comentarios[0].texto, d.comentarios[0].texto);
    assert_eq!(links(&volta), links(&d));
}

/// A resposta do comentário (`w15:paraIdParent`) guarda o link dela, no .docx e no .fdoz.
#[test]
fn resposta_de_comentario_volta_com_o_link() {
    let p = |id: &str, corpo: &str| format!("<w:p w14:paraId=\"{id}\">{corpo}</w:p>");
    let w14 = "xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\"";
    let bytes = docx(&[
        ("word/document.xml", &format!("<w:document {W}><w:body><w:p><w:commentRangeStart w:id=\"0\"/><w:r><w:t>Texto</w:t></w:r><w:commentRangeEnd w:id=\"0\"/><w:r><w:commentReference w:id=\"0\"/></w:r></w:p></w:body></w:document>")),
        ("word/comments.xml", &format!("<w:comments {W} {w14}><w:comment w:id=\"0\" w:author=\"Ana\">{}</w:comment><w:comment w:id=\"1\" w:author=\"Bia\">{}</w:comment></w:comments>",
            p("00000001", "<w:r><w:t>Fonte?</w:t></w:r>"),
            p("00000002", "<w:r><w:t xml:space=\"preserve\">está </w:t></w:r><w:hyperlink r:id=\"rId1\"><w:r><w:t>aqui</w:t></w:r></w:hyperlink>"))),
        ("word/commentsExtended.xml", &format!("<w15:commentsEx {w14}><w15:commentEx w15:paraId=\"00000001\" w15:done=\"0\"/><w15:commentEx w15:paraId=\"00000002\" w15:paraIdParent=\"00000001\" w15:done=\"0\"/></w15:commentsEx>")),
        ("word/_rels/comments.xml.rels", "<Relationships><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"http://exemplo.org/\" TargetMode=\"External\"/></Relationships>"),
    ]);
    let links = |d: &Documento| d.comentarios[0].respostas[0].trechos.iter().filter_map(|t| t.link.clone().map(|l| (t.texto.clone(), l))).collect::<Vec<_>>();
    let d = ler(&bytes).unwrap();
    assert_eq!(d.comentarios.len(), 1);
    assert_eq!(d.comentarios[0].respostas[0].texto, "está aqui");
    assert_eq!(links(&d), vec![("aqui".to_string(), "http://exemplo.org/".to_string())]);
    let volta = ida_e_volta(&d);
    assert_eq!(links(&volta), links(&d));
    let fdoz = crate::fdoz::ler(&crate::fdoz::gravar(&volta).unwrap()).unwrap();
    assert_eq!(links(&fdoz), links(&d));
}

/// A imagem solta do texto (`wp:anchor`) dentro da nota também volta, com a posição flutuante.
#[test]
fn imagem_ancorada_na_nota_volta() {
    let wp = "xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";
    let ancora = "<w:p><w:r><w:t>com figura</w:t></w:r><w:r><w:drawing><wp:anchor behindDoc=\"0\" distT=\"0\" distB=\"0\" distL=\"114300\" distR=\"114300\" simplePos=\"0\" relativeHeight=\"1\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\"><wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"column\"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx=\"914400\" cy=\"914400\"/><wp:wrapSquare wrapText=\"bothSides\"/><wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:blipFill><a:blip r:embed=\"rId2\"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p>";
    let bytes = docx(&[
        ("word/document.xml", &format!("<w:document {W}><w:body><w:p><w:r><w:t>Texto</w:t></w:r><w:r><w:footnoteReference w:id=\"1\"/></w:r></w:p></w:body></w:document>")),
        ("word/footnotes.xml", &format!("<w:footnotes {W} {wp}><w:footnote w:id=\"1\">{ancora}</w:footnote></w:footnotes>")),
        ("word/_rels/footnotes.xml.rels", "<Relationships><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/n.png\"/></Relationships>"),
        ("word/media/n.png", "PNG"),
    ]);
    let da_nota = |d: &Documento| {
        let Conteudo::Paragrafo { texto } = &d.blocos[0].conteudo else { panic!() };
        let Some(Marca::Nota { texto, .. }) = texto.iter().find_map(|t| t.marca.as_deref()).cloned() else { panic!() };
        let imagens: Vec<_> = texto.iter().filter_map(|t| match t.marca.as_deref() {
            Some(Marca::ObjetoWord { blocos, .. }) => blocos.iter().find_map(|b| match &b.conteudo { Conteudo::Imagem { origem, .. } => Some((origem.clone(), b.imagem.flutuante.is_some())), _ => None }),
            Some(Marca::Imagem { origem, .. }) => Some((origem.clone(), false)),
            _ => None,
        }).collect();
        (texto_puro(&texto), imagens)
    };
    let d = ler(&bytes).unwrap();
    let primeira = da_nota(&d);
    eprintln!("ANCORA {primeira:?}");
    assert_eq!(primeira.1.len(), 1, "a imagem ancorada da nota sumiu: {primeira:?}");
    assert!(primeira.1[0].0.starts_with("data:image/png"));
    assert_eq!(da_nota(&ida_e_volta(&d)), primeira);
}
