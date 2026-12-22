//! Diálogos internos de formulário curto (link, nota, comentário, cabeçalho, margens…).
//! Cada tipo diz os campos, de onde vem o valor inicial e qual chamada do motor aplica.
use crate::app::Msg;
use crate::localidade::{tr, trf};
use featherdocs_core::sessao::Sessao;
use feather_ui::dialogo::{self as dlg, Dialogo};
use feather_ui::tema::{estilo_botao_pequeno, COR_TEXTO_MUTED};
use crate::compat::button;
use pelicano::{column, row, text, text_input, Element, Length};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Link,
    NotaRodape,
    NotaFim,
    Comentario,
    Cabecalho,
    Rodape,
    MarcaDagua,
    Marcador,
    IndiceEntrada,
    Referencia,
    Margens,
    Papel,
    BordaPagina,
    Propriedades,
    Tabela,
    NovaFonte,
    /// Citação: campo 0 = chaves marcadas (separadas por vírgula), campo 1 = página.
    Citacao,
    /// Editar a nota que está em `Pos` (o `bool` diz se é nota de fim).
    EditarNota(featherdocs_core::cursor::Pos, bool),
    /// Novo estilo com nome, com a formatação do parágrafo do cursor.
    NovoEstilo,
    /// Resposta ao comentário `id`.
    Resposta(u64),
    /// Corrigir o texto de um comentário.
    EditarComentario(u64),
    /// O cabeçalho e o rodapé só da seção do cursor.
    SecaoFaixas,
    /// O cabeçalho e o rodapé da primeira página da seção do cursor.
    SecaoFaixasPrimeira,
    /// Onde a numeração da seção do cursor começa.
    SecaoNumeracao,
    /// Aplicar estilos: campo 0 = o nome do estilo (a lista embaixo filtra por ele).
    AplicarEstilo,
    /// O texto alternativo da imagem do bloco `id`.
    TextoAlternativo(u64),
    /// Inserir → Formulário: um campo do Word (0 caixa de seleção, 1 lista, 2 data, 3 texto).
    CampoFormulario(u8),
    /// "Salvar versão com nome…": o app salva com este nome no histórico (não passa pelo motor).
    NomeDaVersao,
    /// A meta de palavras da barra de status (o app guarda, não o motor).
    MetaDePalavras,
    /// Arquivos → Salvar como modelo: o nome que aparece na tela inicial.
    NomeDoModelo,
    /// Um campo `{{nome}}` da mala direta no cursor.
    CampoMalaDireta,
    /// Editar → Ir para a página (Ctrl+G): o app rola até ela e põe o cursor no começo.
    IrParaPagina,
    /// Inserir → Autotexto: campo 0 = o nome (a lista de `opcoes` filtra por ele); o app insere.
    Autotexto,
    /// Inserir → Salvar seleção como autotexto: o nome; o app guarda na configuração.
    NovoAutotexto,
}

pub struct Formulario {
    pub tipo: Tipo,
    pub campos: Vec<String>,
    /// Escolhas que vêm do app, não do documento (os nomes dos autotextos).
    pub opcoes: Vec<String>,
}

const CM: f32 = 72.0 / 2.54;

const ROTULOS_FONTE: [&str; 14] = [
    "Chave (como silva2023)", "Tipo", "Autores", "Título", "Ano", "Edição", "Local", "Editora",
    "Periódico, livro ou programa", "Volume", "Número", "Páginas", "Endereço (URL)", "Acesso em",
];

/// Um estilo rápido do Word que o motor representa como estilo com nome de parágrafo; ele só entra
/// no documento (com o nome no idioma da interface) na primeira vez que é usado.
pub struct Rapido {
    pub nome: &'static str,
    /// O corpo da amostra na galeria.
    pub amostra: f32,
    pub italico: bool,
    tamanho: f32,
    pub cor: u32,
    centro: bool,
    antes: Option<f32>,
    depois: Option<f32>,
    entrelinha: f32,
}

// shortcut: os estilos de caractere do Word (Ênfase, Forte, Referência…) não entram: o motor só tem estilo de parágrafo.
pub const RAPIDOS: [Rapido; 4] = [
    Rapido { nome: "Sem espaçamento", amostra: 13., italico: false, tamanho: 0., cor: 0, centro: false, antes: Some(0.), depois: Some(0.), entrelinha: 1.0 },
    Rapido { nome: "Título", amostra: 18., italico: false, tamanho: 28., cor: 0, centro: false, antes: Some(0.), depois: Some(6.), entrelinha: 0. },
    Rapido { nome: "Subtítulo", amostra: 14., italico: false, tamanho: 15., cor: 0x595959FF, centro: false, antes: None, depois: Some(8.), entrelinha: 0. },
    Rapido { nome: "Citação intensa", amostra: 13., italico: true, tamanho: 0., cor: 0x2F5496FF, centro: true, antes: Some(18.), depois: Some(18.), entrelinha: 0. },
];

/// O rápido cujo nome (em qualquer um dos três idiomas) é `nome`.
pub fn rapido_de_nome(nome: &str) -> Option<usize> {
    let n = nome.trim().to_lowercase();
    RAPIDOS.iter().position(|r| crate::localidade::IDIOMAS.iter().any(|(codigo, _)| crate::localidade::tr_em(codigo, r.nome).to_lowercase() == n))
}

/// Aplica o rápido `k` à seleção: cria o estilo com nome na primeira vez, depois só aplica.
pub fn aplicar_rapido(s: &mut Sessao, k: usize) -> Result<(), String> {
    use featherdocs_core::modelo::{Alinhamento, Estilo, ITALICO};
    let r = RAPIDOS.get(k).ok_or(tr("Estilo desconhecido."))?;
    if let Some(e) = s.documento().estilos.lista.iter().find(|e| rapido_de_nome(&e.nome) == Some(k)) {
        let id = e.id;
        return s.estilo_aplicar(id).map(|_| ());
    }
    let e = Estilo {
        id: 0,
        nome: tr(r.nome).to_string(),
        base: 0,
        bits: if r.italico { ITALICO } else { 0 },
        tamanho: r.tamanho,
        cor: r.cor,
        alinhamento: if r.centro { Alinhamento::Centro } else { Alinhamento::Esquerda },
        antes: r.antes,
        depois: r.depois,
        entrelinha: r.entrelinha,
        ..Estilo::default()
    };
    s.estilo_criar(e).map(|_| ())
}

/// Todos os estilos que Aplicar estilos oferece: (nome mostrado, o que aplicar).
pub enum Aplicavel {
    Fabrica(&'static str),
    Rapido(usize),
    Nomeado(u32),
}
pub fn estilos_aplicaveis(s: &Sessao) -> Vec<(String, Aplicavel)> {
    let mut v: Vec<(String, Aplicavel)> = crate::faixa::DE_FABRICA.iter().map(|(id, nome, ..)| (crate::localidade::tr(nome).to_string(), Aplicavel::Fabrica(id))).collect();
    v.extend(RAPIDOS.iter().enumerate().map(|(k, r)| (crate::localidade::tr(r.nome).to_string(), Aplicavel::Rapido(k))));
    v.extend(s.documento().estilos.lista.iter().filter(|e| !e.caractere && rapido_de_nome(&e.nome).is_none()).map(|e| (e.nome.clone(), Aplicavel::Nomeado(e.id))));
    v
}

/// Um estilo com nome que guarda a formatação do parágrafo onde está o cursor.
pub fn estilo_do_cursor(s: &Sessao, nome: &str) -> featherdocs_core::modelo::Estilo {
    use featherdocs_core::modelo::{Alinhamento, Estilo, CODIGO, ITALICO, NEGRITO, SERIFA, SUBLINHADO};
    let f = s.formato_do_cursor();
    let base = f.estilo.strip_prefix("titulo").and_then(|n| n.parse().ok()).unwrap_or(0);
    let bits = [(f.negrito, NEGRITO), (f.italico, ITALICO), (f.sublinhado, SUBLINHADO), (f.codigo, CODIGO), (f.fonte == "serifa", SERIFA)]
        .iter()
        .filter(|(sim, _)| *sim)
        .fold(0, |b, (_, bit)| b | bit);
    Estilo {
        id: 0,
        nome: nome.trim().to_string(),
        base,
        bits,
        tamanho: f.tamanho,
        cor: featherdocs_core::fonte::ler_cor(&f.cor).unwrap_or(0),
        alinhamento: match f.alinhamento.as_str() {
            "centro" => Alinhamento::Centro,
            "direita" => Alinhamento::Direita,
            "justificado" => Alinhamento::Justificado,
            _ => Alinhamento::Esquerda,
        },
        antes: Some(f.antes),
        depois: Some(f.depois),
        entrelinha: f.entrelinha,
        ..Estilo::default()
    }
}

/// Monta a fonte a partir dos campos do diálogo (a ordem de `ROTULOS_FONTE`).
fn fonte_dos_campos(c: &[String]) -> Result<featherdocs_core::modelo::Fonte, String> {
    use featherdocs_core::modelo::{Autor, Fonte, TipoDeFonte};
    // O tipo vale escrito em português ou no idioma da interface.
    let escrito = c[1].trim().to_lowercase();
    let tipos = [("livro", TipoDeFonte::Livro), ("capítulo", TipoDeFonte::Capitulo), ("capitulo", TipoDeFonte::Capitulo), ("artigo", TipoDeFonte::Artigo),
        ("site", TipoDeFonte::Site), ("tese", TipoDeFonte::Tese), ("relatório", TipoDeFonte::Relatorio), ("relatorio", TipoDeFonte::Relatorio), ("outro", TipoDeFonte::Outro)];
    let tipo = if escrito.is_empty() {
        TipoDeFonte::Livro
    } else {
        tipos.iter().find(|(pt, _)| *pt == escrito || tr(pt).to_lowercase() == escrito).map(|(_, t)| *t)
            .ok_or_else(|| trf("Tipo de fonte desconhecido: \"{}\".", &[&escrito]))?
    };
    let autores = c[2].split(';').map(str::trim).filter(|a| !a.is_empty()).map(|a| {
        let (sobrenome, nome) = a.split_once(',').unwrap_or((a, ""));
        Autor { sobrenome: sobrenome.trim().into(), nome: nome.trim().into() }
    }).collect();
    let t = |i: usize| c[i].trim().to_string();
    Ok(Fonte {
        chave: t(0), tipo, autores, titulo: t(3), ano: t(4), edicao: t(5), local: t(6), editora: t(7),
        veiculo: t(8), volume: t(9), numero: t(10), paginas: t(11), url: t(12), acesso: t(13),
        ..Fonte::default()
    })
}

/// O número digitado em "Ir para a página" (1 a `total`), como índice da página (a partir de 0).
pub fn pagina_escolhida(texto: &str, total: usize) -> Result<usize, String> {
    match texto.trim().parse::<usize>() {
        Ok(n) if (1..=total).contains(&n) => Ok(n - 1),
        _ => Err(trf("Escolha uma página de 1 a {}.", &[&total])),
    }
}

fn cm(pt: f32) -> String {
    format!("{:.2}", pt / CM).replace('.', ",")
}
fn numero(s: &str, rotulo: &str) -> Result<f32, String> {
    s.trim().replace(',', ".").parse::<f32>().map_err(|_| trf("{}: número inválido.", &[&tr(rotulo)]))
}

impl Tipo {
    fn titulo(self) -> &'static str {
        match self {
            Self::Link => "Link",
            Self::NotaRodape => "Nota de rodapé",
            Self::NotaFim => "Nota de fim",
            Self::Comentario => "Novo comentário",
            Self::Cabecalho => "Cabeçalho",
            Self::Rodape => "Rodapé",
            Self::MarcaDagua => "Marca d'água",
            Self::Marcador => "Marcador",
            Self::IndiceEntrada => "Marcar entrada do índice",
            Self::Referencia => "Referência cruzada",
            Self::Margens => "Margens personalizadas",
            Self::Papel => "Tamanho do papel",
            Self::BordaPagina => "Borda da página",
            Self::Propriedades => "Propriedades do documento",
            Self::Tabela => "Inserir tabela",
            Self::NovaFonte => "Nova fonte bibliográfica",
            Self::Citacao => "Inserir citação",
            Self::NovoEstilo => "Novo estilo",
            Self::EditarNota(_, fim) => if fim { "Editar nota de fim" } else { "Editar nota de rodapé" },
            Self::Resposta(_) => "Responder comentário",
            Self::EditarComentario(_) => "Editar comentário",
            Self::SecaoFaixas => "Cabeçalho e rodapé desta seção",
            Self::SecaoFaixasPrimeira => "Cabeçalho e rodapé da primeira página da seção",
            Self::SecaoNumeracao => "Numeração das páginas desta seção",
            Self::AplicarEstilo => "Aplicar estilos",
            Self::TextoAlternativo(_) => "Texto alternativo",
            Self::CampoFormulario(0) => "Inserir caixa de seleção",
            Self::CampoFormulario(1) => "Inserir lista de opções",
            Self::CampoFormulario(2) => "Inserir campo de data",
            Self::CampoFormulario(_) => "Inserir campo de texto",
            Self::NomeDaVersao => "Salvar versão com nome",
            Self::MetaDePalavras => "Meta de palavras",
            Self::NomeDoModelo => "Salvar como modelo",
            Self::CampoMalaDireta => "Inserir campo da mala direta",
            Self::IrParaPagina => "Ir para a página",
            Self::Autotexto => "Autotexto",
            Self::NovoAutotexto => "Salvar seleção como autotexto",
        }
    }
    fn icone(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Comentario | Self::Resposta(_) | Self::EditarComentario(_) => "comentario",
            Self::Cabecalho | Self::Rodape => "header-footer",
            Self::Referencia | Self::Marcador | Self::IndiceEntrada => "tag",
            Self::Margens | Self::Papel | Self::BordaPagina => "square",
            Self::Propriedades => "info-circle",
            _ => "text-box",
        }
    }
    fn rotulos(self) -> &'static [&'static str] {
        match self {
            Self::Link => &["Endereço (https://… ou e-mail)", "Texto a mostrar"],
            Self::NotaRodape | Self::NotaFim | Self::EditarNota(..) => &["Texto da nota"],
            Self::Comentario => &["Comentário"],
            Self::Resposta(_) => &["Resposta"],
            Self::EditarComentario(_) => &["Comentário"],
            Self::SecaoFaixas | Self::SecaoFaixasPrimeira => &["Cabeçalho: esquerda", "Cabeçalho: centro", "Cabeçalho: direita", "Rodapé: esquerda", "Rodapé: centro", "Rodapé: direita"],
            Self::SecaoNumeracao => &["Começar em (vazio = continuar da seção de antes)"],
            Self::Cabecalho | Self::Rodape => &["Esquerda", "Centro", "Direita"],
            Self::MarcaDagua => &["Texto (vazio tira a marca)", "Cor (#rrggbb; vazio = cinza claro)"],
            Self::Marcador => &["Nome (letras, números e _)"],
            Self::IndiceEntrada => &["Termo", "Subtermo (opcional)"],
            Self::Referencia => &[],
            Self::Margens => &["Esquerda (cm)", "Direita (cm)", "Superior (cm)", "Inferior (cm)"],
            Self::Papel => &["Largura (cm)", "Altura (cm)"],
            Self::BordaPagina => &["Cor (#rrggbb; vazio tira a borda)", "Espessura (pt)", "Distância do papel (pt)"],
            Self::Propriedades => &["Título", "Autor", "Assunto", "Palavras-chave", "Descrição", "Empresa"],
            Self::TextoAlternativo(_) => &["Descrição da imagem"],
            Self::CampoFormulario(1) => &["Nome do campo (opcional)", "Opções, separadas por ponto e vírgula"],
            Self::CampoFormulario(_) => &["Nome do campo (opcional)"],
            Self::NomeDaVersao => &["Nome da versão (ex.: Enviada à banca)"],
            Self::MetaDePalavras => &["Palavras (vazio tira a meta)", "Caracteres com espaços (vazio tira a meta)"],
            Self::IrParaPagina => &["Número da página"],
            Self::Autotexto | Self::NovoAutotexto => &["Nome do autotexto"],
            Self::NomeDoModelo => &["Nome do modelo"],
            Self::CampoMalaDireta => &["Nome da coluna na planilha"],
            Self::Tabela => &["Linhas", "Colunas"],
            Self::NovaFonte => &ROTULOS_FONTE,
            Self::Citacao => &[],
            Self::NovoEstilo | Self::AplicarEstilo => &["Nome do estilo"],
        }
    }
    fn explicacao(self) -> Option<&'static str> {
        match self {
            Self::Cabecalho | Self::Rodape | Self::SecaoFaixas | Self::SecaoFaixasPrimeira => Some("Campos: {pagina}, {total}, {pagina_romano}, {titulo}, {autor}"),
            Self::SecaoNumeracao => Some("Ex.: capa e sumário em romanos e o texto recomeçando em 1."),
            Self::Link => Some("Sem seleção, o texto entra no cursor já com o link."),
            Self::Referencia => Some("Escolha o que mostrar e clique no alvo."),
            Self::NovaFonte => Some("Autores: \"Sobrenome, Nome; Sobrenome, Nome\". Tipo: livro, capítulo, artigo, site, tese, relatório ou outro."),
            Self::Citacao => Some("Marque uma ou mais fontes; a página é opcional."),
            Self::NovoEstilo => Some("Guarda a formatação do parágrafo do cursor e a aplica à seleção."),
            Self::AplicarEstilo => Some("Digite o nome ou escolha na lista; OK aplica aos parágrafos da seleção."),
            Self::TextoAlternativo(_) => Some("Uma ou duas frases sobre o que a imagem mostra, para quem usa leitor de tela."),
            Self::CampoFormulario(_) => Some("Quem preencher clica no campo. O nome aparece na janela de escolher e para o assistente de IA; o .docx leva o campo para o Word."),
            Self::NomeDaVersao => Some("Salva o documento agora; o nome aparece em Arquivo → Versões."),
            Self::MetaDePalavras => Some("A barra de baixo mostra quantas faltam e fica vermelha ao passar."),
            Self::Autotexto => Some("Escolha na lista; OK põe o texto no cursor, com a formatação. Para guardar um, selecione o texto e use Salvar seleção como autotexto."),
            Self::NovoAutotexto => Some("Guarda o texto selecionado, com a formatação, para usar em qualquer documento. O mesmo nome substitui o anterior."),
            Self::NomeDoModelo => Some("Aparece na tela inicial, em Novo. Abrir o modelo sempre cria um documento novo; o mesmo nome substitui o anterior."),
            Self::CampoMalaDireta => Some("Entra como {{nome}}. Em Gerar cartas, cada linha da planilha (.csv) vira uma cópia com o valor no lugar."),
            _ => None,
        }
    }
}

impl Formulario {
    pub fn novo(tipo: Tipo, s: &Sessao) -> Self {
        let d = s.documento();
        let p = &d.pagina;
        let x = &d.extras;
        let campos = match tipo {
            Tipo::Link => vec![s.link_no_cursor().unwrap_or_default(), s.texto_selecionado()],
            Tipo::Cabecalho => vec![x.cabecalho.esquerda.clone(), x.cabecalho.centro.clone(), x.cabecalho.direita.clone()],
            Tipo::Rodape => vec![x.rodape.esquerda.clone(), x.rodape.centro.clone(), x.rodape.direita.clone()],
            Tipo::MarcaDagua => vec![x.marca.clone(), String::new()],
            Tipo::Referencia => vec!["texto".into()],
            Tipo::Margens => vec![cm(p.margem_esq), cm(p.margem_dir), cm(p.margem_sup), cm(p.margem_inf)],
            Tipo::Papel => vec![cm(p.largura), cm(p.altura)],
            Tipo::BordaPagina => vec![String::new(), "1".into(), "24".into()],
            Tipo::Propriedades => {
                let m = &x.documento;
                vec![d.meta.titulo.clone(), d.meta.autor.clone(), m.assunto.clone(), m.palavras_chave.clone(), m.descricao.clone(), m.empresa.clone()]
            }
            Tipo::SecaoFaixas => s.secao_faixas().to_vec(),
            Tipo::SecaoFaixasPrimeira => s.secao_faixas_primeira().to_vec(),
            Tipo::SecaoNumeracao => vec![match s.secao_do_cursor() { i if i.numero == 0 => d.extras.pagina_inicial.to_string(), i if i.reinicia_em > 0 => i.reinicia_em.to_string(), _ => String::new() }],
            Tipo::EditarComentario(id) => vec![d.comentarios.iter().find(|c| c.id == id).map(|c| c.texto.clone()).unwrap_or_default()],
            Tipo::TextoAlternativo(id) => vec![d.blocos.iter().find(|b| b.id == id).map(|b| b.imagem.descricao.clone()).unwrap_or_default()],
            Tipo::Tabela => vec!["3".into(), "3".into()],
            Tipo::NomeDoModelo => vec![d.meta.titulo.clone()],
            Tipo::IrParaPagina => vec![s.geometria(&s.cursor().foco).map_or(1, |g| g.pagina + 1).to_string()],
            Tipo::NovaFonte => {
                let mut v = vec![String::new(); ROTULOS_FONTE.len()];
                v[1] = "livro".into();
                v
            }
            Tipo::Citacao => vec![String::new(), String::new()],
            Tipo::EditarNota(p, _) => vec![s.nota_fonte(&p, crate::localidade::atual()).unwrap_or_default()],
            _ => vec![String::new(); tipo.rotulos().len()],
        };
        Self { tipo, campos, opcoes: Vec::new() }
    }

    /// Aplica no motor; `Ok` com o recado para a barra de status.
    pub fn aplicar(&self, s: &mut Sessao) -> Result<String, String> {
        let c = &self.campos;
        match self.tipo {
            Tipo::Link => s.link_definir(&c[0], &c[1]).map(|_| ()),
            Tipo::NotaRodape => s.nota_inserir(false, &c[0]).map(|_| ()),
            Tipo::NotaFim => s.nota_inserir(true, &c[0]).map(|_| ()),
            Tipo::Comentario => s.comentario_novo(&c[0]).map(|_| ()),
            Tipo::Cabecalho => { s.cabecalho_definir(&c[0], &c[1], &c[2]); Ok(()) }
            Tipo::Rodape => { s.rodape_definir(&c[0], &c[1], &c[2]); Ok(()) }
            Tipo::MarcaDagua => s.marca_dagua_definir(&c[0], &c[1]).map(|_| ()),
            Tipo::Marcador => s.marcador_adicionar(c[0].trim()).map(|_| ()),
            Tipo::IndiceEntrada => {
                let (_, n) = s.indice_marcar(c[0].trim(), c[1].trim(), false)?;
                return Ok(trf("{} entrada(s) do índice marcada(s)", &[&n]));
            }
            Tipo::Referencia => Ok(()),
            Tipo::Margens => {
                let r = self.tipo.rotulos();
                let v: Result<Vec<f32>, String> = c.iter().zip(r).map(|(x, r)| numero(x, r).map(|n| n * CM)).collect();
                let v = v?;
                s.margens_definir(v[0], v[1], v[2], v[3]).map(|_| ())
            }
            Tipo::Papel => s.papel_personalizado(numero(&c[0], "Largura")? * CM, numero(&c[1], "Altura")? * CM).map(|_| ()),
            Tipo::BordaPagina => s.borda_pagina_definir(&c[0], numero(&c[1], "Espessura")?, numero(&c[2], "Distância")?).map(|_| ()),
            Tipo::Propriedades => {
                s.meta_definir(c[0].trim(), c[1].trim());
                s.propriedades_definir(&c[2], &c[3], &c[4], &c[5]);
                Ok(())
            }
            Tipo::TextoAlternativo(id) => s.imagem_descricao_definir(id, &c[0]).map(|_| ()),
            Tipo::CampoFormulario(qual) => {
                use featherdocs_core::controle::TipoDeControle as T;
                let (tipo, exemplo) = match qual {
                    0 => (T::Caixa, ""),
                    1 => (T::Lista, "Escolha um item."),
                    2 => (T::Data, "Clique para escolher a data."),
                    _ => (T::Texto, "Clique aqui para digitar."),
                };
                let itens: Vec<String> = c.get(1).map(|o| o.split(';').map(str::to_string).collect()).unwrap_or_default();
                s.controle_inserir(tipo, &c[0], &itens, tr(exemplo)).map(|_| ()).map_err(|e| tr(&e).to_string())
            }
            // O app trata antes (`Msg::FormOk`): é salvar, não mexer no documento.
            Tipo::NomeDaVersao | Tipo::MetaDePalavras | Tipo::NomeDoModelo | Tipo::IrParaPagina | Tipo::Autotexto | Tipo::NovoAutotexto => Ok(()),
            Tipo::CampoMalaDireta => {
                let nome = c[0].trim();
                if nome.is_empty() || nome.contains(['{', '}']) {
                    return Err(tr("Escreva o nome da coluna, sem chaves (ex.: nome).").into());
                }
                s.inserir_texto(&format!("{{{{{nome}}}}}"));
                Ok(())
            }
            Tipo::NovoEstilo => s.estilo_criar(estilo_do_cursor(s, &c[0])).map(|_| ()),
            Tipo::EditarNota(p, fim) => s.nota_editar(&p, &c[0], fim).map(|_| ()),
            Tipo::NovaFonte => s.fonte_salvar(fonte_dos_campos(c)?, "").map(|_| ()),
            Tipo::Citacao => {
                let chaves: Vec<String> = c[0].split(',').filter(|k| !k.is_empty()).map(String::from).collect();
                s.citacao_inserir(&chaves, c[1].trim()).map(|_| ())
            }
            Tipo::Tabela => {
                let n = |x: &str, r: &str| x.trim().parse::<usize>().map_err(|_| trf("{}: use um número inteiro.", &[&tr(r)]));
                s.inserir_tabela(n(&c[0], "Linhas")?, n(&c[1], "Colunas")?).map(|_| ())
            }
            Tipo::Resposta(id) => s.comentario_mudar(id, None, Some(c[0].trim()), None).map(|_| ()),
            Tipo::SecaoFaixas => {
                s.secao_faixas_definir([&c[0], &c[1], &c[2]], [&c[3], &c[4], &c[5]]);
                Ok(())
            }
            Tipo::SecaoFaixasPrimeira => {
                s.secao_faixas_primeira_definir([&c[0], &c[1], &c[2]], [&c[3], &c[4], &c[5]]);
                Ok(())
            }
            Tipo::SecaoNumeracao => {
                let n = if c[0].trim().is_empty() { 0 } else { c[0].trim().parse::<u32>().map_err(|_| "Escreva um número, ou deixe vazio para continuar.".to_string())? };
                s.secao_numeracao_definir(n);
                Ok(())
            }
            Tipo::EditarComentario(id) => s.comentario_mudar(id, Some(c[0].trim()), None, None).map(|_| ()),
            Tipo::AplicarEstilo => {
                let alvo = c[0].trim().to_lowercase();
                let achado = estilos_aplicaveis(s).into_iter().find(|(nome, _)| nome.to_lowercase() == alvo).map(|(_, a)| a);
                match achado {
                    Some(Aplicavel::Fabrica(id)) => { s.paragrafo_estilo(id); Ok(()) }
                    Some(Aplicavel::Rapido(k)) => aplicar_rapido(s, k),
                    Some(Aplicavel::Nomeado(id)) => s.estilo_aplicar(id).map(|_| ()),
                    None => Err(trf("Não há estilo chamado \"{}\".", &[&c[0].trim()])),
                }
            }
        }?;
        Ok(trf("{} aplicado", &[&tr(self.tipo.titulo())]))
    }

    pub fn view<'a>(&'a self, s: &'a Sessao, altura_janela: f32, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let mut corpo = column![].spacing(10);
        if let Some(e) = self.tipo.explicacao() {
            corpo = corpo.push(text(tr(e)).size(12).color(COR_TEXTO_MUTED()));
        }
        for (i, rotulo) in self.tipo.rotulos().iter().enumerate() {
            let mut campo = text_input("", &self.campos[i])
                .on_input(move |v| Msg::FormCampo(i, v))
                .on_submit(Msg::FormOk)
                .padding([6, 8])
                .size(13);
            if i == 0 {
                campo = campo.id("form0");
            }
            corpo = corpo.push(column![text(tr(rotulo)).size(12), campo].spacing(4));
        }
        if self.tipo == Tipo::Referencia {
            corpo = corpo.push(self.view_referencia(s));
        }
        if self.tipo == Tipo::Citacao {
            corpo = corpo.push(self.view_citacao(s));
        }
        if self.tipo == Tipo::AplicarEstilo {
            let filtro = feather_ui::ajuda::normalizar(self.campos[0].trim());
            let lista = column(estilos_aplicaveis(s).into_iter().filter(|(nome, _)| feather_ui::ajuda::normalizar(nome).contains(&filtro)).map(|(nome, _)| {
                button(text(nome.clone()).size(12)).width(Length::FILL).padding([5, 8])
                    .style(estilo_botao_pequeno(feather_ui::ajuda::normalizar(&nome) == filtro))
                    .on_press(Msg::FormCampo(0, nome)).into()
            })).spacing(2);
            corpo = corpo.push(dlg::rolagem(lista));
        }
        if self.tipo == Tipo::Autotexto {
            let filtro = feather_ui::ajuda::normalizar(self.campos[0].trim());
            if self.opcoes.is_empty() {
                corpo = corpo.push(dlg::aviso_vazio(tr("Nenhum autotexto guardado ainda.")));
            }
            let lista = column(self.opcoes.iter().filter(|n| feather_ui::ajuda::normalizar(n).contains(&filtro)).map(|nome| {
                button(text(nome.clone()).size(12)).width(Length::FILL).padding([5, 8])
                    .style(estilo_botao_pequeno(feather_ui::ajuda::normalizar(nome) == filtro))
                    .on_press(Msg::FormCampo(0, nome.clone())).into()
            })).spacing(2);
            corpo = corpo.push(dlg::rolagem(lista));
        }
        let mut d = Dialogo::new(tr(self.tipo.titulo()), corpo)
            .icone(self.tipo.icone())
            .ao_fechar(Msg::FormFechar)
            .topo(170.0)
            .altura_janela(altura_janela)
            .secundario(tr("Cancelar"), Some(Msg::FormFechar));
        if self.tipo != Tipo::Referencia {
            d = d.primario("OK", Some(Msg::FormOk));
        }
        if self.tipo == Tipo::Autotexto && self.opcoes.iter().any(|n| *n == self.campos[0].trim()) {
            d = d.rodape_esquerda(dlg::botao_secundario(tr("Excluir"), Some(Msg::FormExcluirAutotexto)));
        }
        if self.tipo == Tipo::Link && s.link_no_cursor().is_some() {
            d = d.rodape_esquerda(dlg::botao_secundario(tr("Remover link"), Some(Msg::FormRemoverLink)));
        }
        d.sobre(base)
    }

    fn view_citacao<'a>(&'a self, s: &'a Sessao) -> Element<'a, Msg> {
        let fontes = &s.documento().bibliografia.fontes;
        if fontes.is_empty() {
            return dlg::aviso_vazio(tr("Nenhuma fonte no documento: use Nova fonte ou Importar .bib."));
        }
        let marcadas: Vec<&str> = self.campos[0].split(',').filter(|k| !k.is_empty()).collect();
        let lista = column(fontes.iter().map(|f| {
            let marcada = marcadas.contains(&f.chave.as_str());
            let novo: Vec<&str> = if marcada {
                marcadas.iter().copied().filter(|k| *k != f.chave).collect()
            } else {
                marcadas.iter().copied().chain([f.chave.as_str()]).collect()
            };
            let autor = f.autores.first().map_or(String::new(), |a| a.sobrenome.clone());
            button(text(format!("{}  ·  {} {}  ·  {}", f.chave, autor, f.ano, f.titulo)).size(12))
                .width(Length::FILL).padding([5, 8])
                .style(estilo_botao_pequeno(marcada))
                .on_press(Msg::FormCampo(0, novo.join(",")))
                .into()
        })).spacing(2);
        column![
            dlg::rolagem(lista),
            column![text(tr("Página citada (opcional)")).size(12),
                text_input("", &self.campos[1]).on_input(|v| Msg::FormCampo(1, v)).on_submit(Msg::FormOk).padding([6, 8]).size(13)]
                .spacing(4),
        ]
        .spacing(10)
        .into()
    }

    fn view_referencia<'a>(&'a self, s: &'a Sessao) -> Element<'a, Msg> {
        let modo = self.campos[0].as_str();
        let modos = row(["texto", "numero", "pagina"].into_iter().zip(["Texto", "Número", "Página"]).map(|(m, r)| {
            button(text(tr(r)).size(12)).padding([4, 10]).style(estilo_botao_pequeno(modo == m))
                .on_press(Msg::FormCampo(0, m.into())).into()
        })).spacing(4);
        let alvos = s.alvos_de_referencia();
        if alvos.is_empty() {
            return column![modos, dlg::aviso_vazio(tr("Nenhum título, legenda ou marcador no documento."))].spacing(10).into();
        }
        let lista = column(alvos.into_iter().map(|a| {
            let rotulo = format!("{}  {} {}  · p. {}", a.tipo, a.numero, a.texto, a.pagina);
            button(text(rotulo).size(12)).width(Length::FILL).padding([5, 8])
                .style(estilo_botao_pequeno(false)).on_press(Msg::FormEscolher(a.id)).into()
        })).spacing(2);
        column![modos, dlg::rolagem(lista)].spacing(10).into()
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn ir_para_a_pagina_aceita_so_numero_do_documento() {
        use super::pagina_escolhida;
        assert_eq!(pagina_escolhida(" 3 ", 5), Ok(2));
        assert_eq!(pagina_escolhida("1", 1), Ok(0));
        for ruim in ["0", "6", "", "dois", "-1", "2,5"] {
            assert!(pagina_escolhida(ruim, 5).is_err(), "{ruim}");
        }
    }
}
