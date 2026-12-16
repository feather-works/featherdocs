//! Os comentários no `.docx`: `word/comments.xml` (um `w:comment` por comentário e por resposta)
//! e `word/commentsExtended.xml` (quem responde a quem, e se está resolvido), do jeito do Word 2013+.
//! As datas vão em ISO 8601, como o Word quer; o FeatherDocs guarda "dd/mm/aaaa".

use std::collections::HashMap;
use std::fmt::Write as _;

use featherdocs_core::modelo::{Comentario, Resposta, Trecho, ITALICO, NEGRITO, SUBLINHADO};
use quick_xml::events::Event;
use quick_xml::Reader;

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\"";

use crate::docx_gravar::esc;

/// "06/10/2026" → "2026-10-06T00:00:00Z" (vazio se não é uma data assim).
pub(crate) fn data_iso(d: &str) -> String {
    let p: Vec<&str> = d.trim().split('/').collect();
    match p.as_slice() {
        [dia, mes, ano] if p.iter().all(|x| x.chars().all(|c| c.is_ascii_digit())) && ano.len() == 4 => format!("{ano}-{mes:0>2}-{dia:0>2}T00:00:00Z"),
        _ => String::new(),
    }
}

/// "2026-10-06T…" → "06/10/2026".
pub(crate) fn data_de_iso(d: &str) -> String {
    let dia = d.get(..10).unwrap_or("");
    let p: Vec<&str> = dia.split('-').collect();
    match p.as_slice() {
        [ano, mes, dia] => format!("{dia}/{mes}/{ano}"),
        _ => String::new(),
    }
}

/// O `w:id` de cada resposta: o do comentário vezes mil mais a ordem (o Word só quer que sejam únicos).
pub(crate) fn id_da_resposta(comentario: u64, k: usize) -> u64 {
    comentario * 1000 + k as u64 + 1
}

/// Os `w:id` do comentário e das respostas (as marcas no texto levam todos).
pub(crate) fn ids(c: &Comentario) -> Vec<u64> {
    std::iter::once(c.id).chain((0..c.respostas.len()).map(|k| id_da_resposta(c.id, k))).collect()
}

fn iniciais_do_nome(autor: &str) -> String {
    autor.split_whitespace().filter_map(|p| p.chars().next()).collect()
}

/// `iniciais` vazias = as do nome.
/// `trechos` = o texto com negrito, itálico, sublinhado e links (o `\n` abre outro parágrafo); o
/// endereço de cada link vai para `links` (as relações de `comments.xml`).
#[allow(clippy::too_many_arguments)]
fn um(s: &mut String, id: u64, autor: &str, iniciais: &str, quando: &str, texto: &str, trechos: Option<&[Trecho]>, para: u64, links: &mut Vec<(String, String)>) {
    let data = data_iso(quando);
    let data = if data.is_empty() { String::new() } else { format!(" w:date=\"{data}\"") };
    let iniciais = if iniciais.is_empty() { iniciais_do_nome(autor) } else { iniciais.to_string() };
    let corpo = match trechos {
        // O `\n` abre outro parágrafo também aqui (no `w:t` o Word o mostraria como espaço).
        None => format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(texto).replace('\n', "</w:t></w:r></w:p><w:p><w:r><w:t xml:space=\"preserve\">")),
        Some(trechos) => {
            let mut c = String::new();
            for t in trechos {
                let mut rpr = String::new();
                for (bit, x) in [(NEGRITO, "<w:b/>"), (ITALICO, "<w:i/>"), (SUBLINHADO, "<w:u w:val=\"single\"/>")] {
                    if t.estilo & bit != 0 {
                        rpr.push_str(x);
                    }
                }
                let rpr = if rpr.is_empty() { rpr } else { format!("<w:rPr>{rpr}</w:rPr>") };
                for (k, pedaco) in t.texto.split('\n').enumerate() {
                    if k > 0 {
                        c.push_str("</w:p><w:p>");
                    }
                    if pedaco.is_empty() {
                        continue;
                    }
                    let r = format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(pedaco));
                    match &t.link {
                        Some(u) if u.starts_with('#') => {
                            let _ = write!(c, "<w:hyperlink w:anchor=\"{}\">{r}</w:hyperlink>", esc(&u[1..]));
                        }
                        Some(u) => {
                            let rid = format!("rIdC{}", links.len() + 1);
                            let _ = write!(c, "<w:hyperlink r:id=\"{rid}\">{r}</w:hyperlink>");
                            links.push((rid, u.clone()));
                        }
                        None => c.push_str(&r),
                    }
                }
            }
            c
        }
    };
    // O `paraId` vai no último parágrafo: é por ele que o `commentsExtended` do Word acha o comentário.
    let mut ps = format!("<w:p>{corpo}</w:p>");
    let ultimo = ps.rfind("<w:p>").unwrap_or(0);
    ps.replace_range(ultimo..ultimo + 5, &format!("<w:p w14:paraId=\"{para:08X}\">"));
    let _ = write!(s, "<w:comment w:id=\"{id}\" w:author=\"{}\"{data} w:initials=\"{}\">{ps}</w:comment>", esc(autor), esc(&iniciais));
}

/// `comments.xml`, `commentsExtended.xml` e os links de `comments.xml` (`r:id` → endereço).
pub(crate) fn gravar(comentarios: &[Comentario]) -> (String, String, Vec<(String, String)>) {
    let mut links = Vec::new();
    let mut c = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:comments {NS}>");
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w15:commentsEx {NS}>");
    for com in comentarios {
        um(&mut c, com.id, &com.autor, &com.iniciais, &com.quando, &com.texto, com.trechos_validos(), com.id, &mut links);
        let feito = if com.resolvido { "1" } else { "0" };
        let _ = write!(x, "<w15:commentEx w15:paraId=\"{:08X}\" w15:done=\"{feito}\"/>", com.id);
        for (k, r) in com.respostas.iter().enumerate() {
            let id = id_da_resposta(com.id, k);
            um(&mut c, id, &r.autor, "", &r.quando, &r.texto, r.trechos_validos(), id, &mut links);
            let _ = write!(x, "<w15:commentEx w15:paraId=\"{id:08X}\" w15:paraIdParent=\"{:08X}\" w15:done=\"{feito}\"/>", com.id);
        }
    }
    c.push_str("</w:comments>");
    x.push_str("</w15:commentsEx>");
    (c, x, links)
}

/// Um comentário lido de `comments.xml`, antes de ligar as respostas.
#[derive(Default)]
struct Lido {
    id: u64,
    autor: String,
    iniciais: String,
    quando: String,
    texto: String,
    trechos: Vec<Trecho>,
    para: String,
}

impl Lido {
    fn empurrar(&mut self, v: &str, estilo: u8, link: &Option<String>) {
        self.texto.push_str(v);
        match self.trechos.last_mut() {
            Some(t) if t.estilo == estilo && t.link == *link => t.texto.push_str(v),
            _ => self.trechos.push(Trecho { estilo, link: link.clone(), ..Trecho::simples(v) }),
        }
    }
}

fn atributo(e: &quick_xml::events::BytesStart, nome: &str) -> String {
    crate::docx::atributo(e, nome).unwrap_or_default()
}

/// `w:b`, `w:i`: ligado sem `w:val` ou com um valor verdadeiro.
fn ligado(e: &quick_xml::events::BytesStart) -> bool {
    !matches!(atributo(e, "w:val").as_str(), "0" | "false" | "off")
}

fn ler_comments(xml: &[u8], rels: &HashMap<String, String>) -> Vec<Lido> {
    let mut r = Reader::from_reader(xml);
    // O link aberto (`w:hyperlink`): o endereço pelas relações de `comments.xml`, ou `#marcador`.
    let mut link: Option<String> = None;
    let (mut v, mut atual, mut em_t) = (Vec::new(), None::<Lido>, false);
    // Os parágrafos do comentário aberto; o `paraId` que vale é o do último (o que o Word aponta).
    let mut paragrafos = 0;
    // A letra da corrida aberta: negrito, itálico, sublinhado.
    let mut estilo = 0u8;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => match e.name().as_ref() {
                "w:comment" => {
                    paragrafos = 0;
                    atual = Some(Lido { id: atributo(&e, "w:id").parse().unwrap_or(0), autor: atributo(&e, "w:author"), iniciais: atributo(&e, "w:initials"), quando: data_de_iso(&atributo(&e, "w:date")), ..Lido::default() });
                }
                "w:p" => {
                    if let Some(c) = &mut atual {
                        if paragrafos > 0 {
                            c.empurrar("\n", 0, &None);
                        }
                        paragrafos += 1;
                        let para = atributo(&e, "w14:paraId");
                        if !para.is_empty() {
                            c.para = para;
                        }
                    }
                }
                "w:t" => em_t = true,
                "w:r" => estilo = 0,
                "w:hyperlink" => link = rels.get(&atributo(&e, "r:id")).cloned().or_else(|| Some(atributo(&e, "w:anchor")).filter(|a| !a.is_empty()).map(|a| format!("#{a}"))),
                "w:b" if ligado(&e) => estilo |= NEGRITO,
                "w:i" if ligado(&e) => estilo |= ITALICO,
                "w:u" if !matches!(atributo(&e, "w:val").as_str(), "none" | "0") => estilo |= SUBLINHADO,
                _ => {}
            },
            Ok(Event::Text(t)) if em_t => {
                if let Some(c) = &mut atual {
                    c.empurrar(&t.xml10_content(), estilo, &link);
                }
            }
            Ok(Event::GeneralRef(g)) if em_t => {
                if let Some(c) = &mut atual {
                    c.empurrar(&crate::docx::referencia(&g), estilo, &link);
                }
            }
            Ok(Event::End(e)) => match e.name().as_ref() {
                "w:t" => em_t = false,
                "w:hyperlink" => link = None,
                "w:comment" => v.extend(atual.take().map(|mut c| {
                    // Sem formatação nem link, o texto basta.
                    if c.trechos.iter().all(|t| t.estilo == 0 && t.link.is_none()) {
                        c.trechos.clear();
                    }
                    c
                })),
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    v
}

/// `paraId` → (resolvido, `paraId` do pai).
fn ler_extended(xml: &[u8]) -> HashMap<String, (bool, String)> {
    let mut r = Reader::from_reader(xml);
    let mut m = HashMap::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == "w15:commentEx" => {
                let feito = matches!(atributo(&e, "w15:done").as_str(), "1" | "true");
                m.insert(atributo(&e, "w15:paraId"), (feito, atributo(&e, "w15:paraIdParent")));
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    m
}

/// Os comentários (com as respostas e o "resolvido") e o conjunto dos `w:id` que são respostas
/// (as marcas deles no texto não viram comentário à parte).
pub(crate) fn ler(comments: &[u8], extended: Option<&[u8]>, rels: &HashMap<String, String>) -> (Vec<Comentario>, Vec<u64>) {
    let lidos = ler_comments(comments, rels);
    let ext = extended.map(ler_extended).unwrap_or_default();
    let mut principais: Vec<Comentario> = Vec::new();
    let mut pai_de: Vec<(String, Resposta, u64)> = Vec::new();
    let mut para_de: HashMap<String, u64> = HashMap::new();
    for l in lidos {
        let (feito, pai) = ext.get(&l.para).cloned().unwrap_or_default();
        if pai.is_empty() {
            para_de.insert(l.para.clone(), l.id);
            // As iniciais que são as do nome ficam vazias (o gravador as refaz).
            let iniciais = if l.iniciais == iniciais_do_nome(&l.autor) { String::new() } else { l.iniciais };
            principais.push(Comentario { trechos: l.trechos, iniciais, id: l.id, autor: l.autor, quando: l.quando, texto: l.texto, resolvido: feito, respostas: Vec::new(), ..Default::default() });
        } else {
            pai_de.push((pai, Resposta { autor: l.autor, quando: l.quando, texto: l.texto, trechos: l.trechos }, l.id));
        }
    }
    let mut respostas = Vec::new();
    for (pai, r, id) in pai_de {
        if let Some(c) = para_de.get(&pai).and_then(|pid| principais.iter_mut().find(|c| c.id == *pid)) {
            c.respostas.push(r);
            respostas.push(id);
        }
    }
    (principais, respostas)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn comentarios_com_respostas_e_resolvido_vao_e_voltam() {
        let c = vec![
            Comentario { trechos: Vec::new(), iniciais: String::new(), id: 1, autor: "Ana Lima".into(), quando: "06/10/2026".into(), texto: "Veja <isto> & aquilo\nsegundo parágrafo\u{c}".into(), resolvido: true, respostas: vec![Resposta { autor: "Bia".into(), quando: "07/10/2026".into(), texto: "Visto".into(), trechos: Vec::new() }], ..Default::default() },
            Comentario { trechos: Vec::new(), iniciais: String::new(), id: 2, autor: "Bia".into(), quando: String::new(), texto: "Outro".into(), resolvido: false, respostas: Vec::new(), ..Default::default() },
        ];
        let (xml, ext, _) = gravar(&c);
        let (lidos, respostas) = ler(xml.as_bytes(), Some(ext.as_bytes()), &HashMap::new());
        assert!(xml.contains("aquilo</w:t></w:r></w:p><w:p w14:paraId=\"00000001\">"), "o paraId fica no último parágrafo: {xml}");
        assert!(!xml.contains('\u{c}'), "caractere de controle não entra no XML");
        let mut c = c;
        c[0].texto = "Veja <isto> & aquilo\nsegundo parágrafo".into();
        assert_eq!(lidos, c, "a resposta e o resolvido do comentário de dois parágrafos voltam");
        assert_eq!(respostas, vec![id_da_resposta(1, 0)]);
        assert_eq!(data_iso("6/10/2026"), "2026-10-06T00:00:00Z");
        assert_eq!(data_de_iso("2026-10-06T12:00:00Z"), "06/10/2026");
    }
}
