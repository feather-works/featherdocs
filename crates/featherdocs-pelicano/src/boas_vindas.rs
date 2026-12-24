//! "Primeiros passos" (abre sozinho na primeira vez) e "O que há de novo" (na primeira abertura
//! depois de atualizar), como no FeatherSheet: lateral, cabeçalho com a marca, cartões, e
//! Anterior/Próximo no pé. Tudo embutido no app; nada é buscado na internet.
use crate::app::{App, Comando, JanelaAux, Msg};
use crate::localidade::tr;
use feather_ui::consulta::{self, Ilustracao};
use feather_ui::tema::*;
use pelicano::{button, column, row, text, Element, Length, Task};

/// Os passos, na ordem: título e ícone da lateral.
pub const PASSOS: [(&str, &str); 4] = [
    ("Boas-vindas", "rocket"),
    ("Aparência", "palette"),
    ("Formatos", "file-export"),
    ("Pronto", "circle-check"),
];

pub use feather_ui::novidades::Versao;

/// Da mais nova para a mais antiga. A primeira é a desta compilação.
pub const VERSOES: &[Versao] = &[
    Versao {
        numero: "0.3.1",
        data: "24/12/2026",
        resumo: "Documento longo sem travar e janelas que cabem em tela pequena",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("clock", "Documento longo sem travar", "Em 300 páginas com o corretor ligado, cada tecla responde na hora."),
            ("rocket", "Abre mais rápido", "A janela aparece mais de um segundo antes; as miniaturas dos modelos vêm depois."),
            ("device-desktop", "Diálogos em tela de notebook", "OK e Cancelar ficam sempre à vista; o conteúdo rola quando não cabe."),
            ("search", "Busca sem acento", "Procurar relatorio acha Relatório nos recentes, nos estilos e no AutoTexto."),
        ],
        tambem: &[
            "A barra de baixo mostra as palavras e os caracteres da seleção.",
            "Arquivos → Enviar opinião… abre um rascunho no e-mail ou no GitHub; nada sai sozinho.",
            "Uma configuração que não dá para ler fica guardada, em vez de ser apagada.",
        ],
    },
    Versao {
        numero: "0.3.0",
        data: "16/12/2026",
        resumo: "Tabelas mais práticas, .docx mais fiel e LaTeX ainda mais completo",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("table", "Tabelas mais práticas", "Mesclar junta o texto das células; Copiar tabela como planilha leva ao FeatherSheet."),
            ("file-export", "Notas e comentários do Word inteiros", "Tabela, imagem e link em nota, e links em comentários, voltam iguais no .docx."),
            ("code", "LaTeX ainda mais completo", "Glossários, siglas, xparse, siunitx, mhchem, beamer e centenas de comandos novos."),
            ("world", "Rótulos na língua do documento", "Figura, Tabela e Sumário saem em inglês ou espanhol, conforme o documento."),
        ],
        tambem: &[
            "Editar um comentário mantém o negrito, o itálico e os links do que não mudou.",
            "Colar do Excel ou do LibreOffice uma célula com várias linhas vira uma célula só.",
            "Os avisos de erro das tabelas aparecem na língua escolhida.",
            "No menu clássico, Formatar ganhou Aumentar/Diminuir fonte e Espaço antes/depois, e Referências ganhou o Estilo de citação.",
            "Marcadores e links internos acompanham o parágrafo quando dois parágrafos se juntam.",
            "Texto curto de título e legenda (\\section[curto], \\caption[curta]) vai para o sumário e as listas, e volta pelo .docx.",
            "Documentos LaTeX grandes, com milhares de figuras ou parágrafos longos, abrem e exportam bem mais rápido.",
            "A IA (MCP) confere os argumentos antes de mexer no documento e diz o que aceita.",
        ],
    },
    Versao {
        numero: "0.2.0",
        data: "30/11/2026",
        resumo: "Trabalhos em LaTeX e documentos do LibreOffice como no original",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("code", "Trabalhos em LaTeX abrem prontos", "Modelos abnTeX2, currículos (moderncv, altacv), cartas e pseudocódigo abrem como no PDF."),
            ("table", "Documentos do LibreOffice iguais", "Fontes, tabelas mescladas, listas, cabeçalho, rodapé e notas saem como no LibreOffice."),
            ("wand", "AutoTexto", "Inserir → AutoTexto guarda um trecho formatado e o põe em qualquer documento."),
            ("world", "Inglês e espanhol completos", "Primeiros passos, menu Arquivos, recuperação, atalhos e gráficos agora mudam de língua."),
        ],
        tambem: &[
            "As dicas dos botões do painel de comentários e os avisos dos diálogos também seguem a língua escolhida.",
            "Ir para a página (Ctrl+G) leva o cursor ao começo da página escolhida.",
            "Fotos do celular entram em pé e mantêm o perfil de cor.",
            "Meta de caracteres ao lado da meta de palavras, contada na barra de status.",
            "Botão direito numa tabela → Abrir no FeatherSheet.",
            "No PDF, o texto depois de aspas em itálico não fica mais encavalado.",
            "Referência de página dentro de nota de rodapé mostra o número da página.",
            "Markdown: alinhamento das colunas, tarefas, subitens e quebras de linha vão e voltam.",
            "Um .docx corrompido abre com aviso de erro em vez de fechar o aplicativo.",
        ],
    },
    Versao {
        numero: "0.1.10",
        data: "12/11/2026",
        resumo: "Abre em placa de vídeo antiga e ordena de A a Z",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("device-desktop", "Abre em placa de vídeo antiga", "Sem Vulkan nem OpenGL que sirva (Intel HD 4000), a janela é desenhada pelo processador."),
            ("sort-ascending", "Ordenar de A a Z", "Página inicial → Parágrafo põe parágrafos ou itens de lista em ordem alfabética."),
            ("clock", "Tempo de leitura e de fala", "O painel Revisão mostra quanto tempo o texto leva para ler e para apresentar."),
            ("circle-check", "Frases longas", "Revisão → Conferir aponta as frases com mais de 45 palavras."),
        ],
        tambem: &[
            "Se a placa de vídeo falha com o aplicativo aberto, as janelas passam a ser desenhadas pelo processador em vez de o aplicativo fechar.",
            "A ordenação ignora maiúsculas e acentos e põe “item 2” antes de “item 10”; Formatar → Ordenar parágrafos também faz de Z a A.",
            "A IA espera o arquivo terminar de salvar antes de editar o documento.",
            "Salvar por um atalho (link simbólico) grava no arquivo de verdade.",
            "Paisagem em documento de uma seção só passa a valer e conta como alteração não salva.",
            "Linhas coladas numa célula de tabela mantêm o espaço entre elas.",
            "Arquivos estranhos ou corrompidos (datas enormes, chaves abertas no .bib, tabelas tortas) não fecham mais o aplicativo.",
            "Blocos de código Markdown com ``` dentro, links LaTeX com % e # e células CSV com ; sobrevivem à exportação.",
            "Comparar funciona em documentos longos.",
        ],
    },
    Versao {
        numero: "0.1.9",
        data: "05/11/2026",
        resumo: "Idioma do documento e formulários pela IA",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("world", "Idioma do documento", "Revisão → Idioma → Documento inteiro: a ortografia segue essa língua."),
            ("sparkles", "IA preenche formulários", "O assistente lista os campos do Word e preenche caixa, lista, data e texto."),
            ("checkbox", "Criar formulários", "Inserir → Formulário: caixa de seleção, lista, data e campo de texto, que vão para o Word."),
        ],
        tambem: &[
            "O documento novo nasce na língua da interface (o .docx leva o idioma certo).",
            "Data por extenso no campo de data (“5 de novembro de 2026”), como o Word mostra.",
            "A ortografia pega erros comuns de uso: “fazem dois anos”, “houveram”, “para mim fazer”.",
        ],
    },
    Versao {
        numero: "0.1.8",
        data: "05/11/2026",
        resumo: "Imprimir com prévia e conferir antes de entregar",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("printer", "Imprimir com prévia", "Ctrl+P mostra cada folha como vai sair e manda direto para a impressora."),
            ("circle-check", "Conferir antes de entregar", "Revisão → Conferir lista referências quebradas, citações sem fonte e comentários."),
            ("wand", "Corrigir ao digitar", "Aspas curvas, travessão e maiúscula no começo da frase; Ctrl+Z desfaz a correção."),
            ("grip-vertical", "Mover seções", "Arraste um título na Estrutura para levar a seção; Alt+Shift+↑/↓ move parágrafos."),
        ],
        tambem: &[
            "Colar um pedaço de planilha (FeatherSheet, Excel) vira tabela.",
            "Revisão → Idioma: o Abstract em inglês é verificado no dicionário de inglês.",
            "Ortografia também em inglês e espanhol, para o texto e para a interface nessas línguas.",
            "A ortografia pega “de de”, espaço duplo e espaço antes da vírgula.",
            "Seus documentos repetidos viram modelo: Arquivos → Salvar como modelo.",
            "Formulários do Word: clique para marcar a caixa, escolher da lista ou pôr a data.",
            "Conferir com as regras da ABNT: margens, fonte 12, entrelinha 1,5 e citação longa.",
            "Sinônimos no botão direito, com o dicionário do LibreOffice, sem internet.",
            "No Windows, as configurações e os recentes passam a ser guardados.",
            "A Estrutura mostra quantas palavras tem cada seção.",
            "Ao reabrir um documento, o cursor volta ao parágrafo onde você parou.",
            "LaTeX: multicols e minipage lado a lado saem em colunas de verdade.",
            "O menu do botão direito não sai mais da janela.",
            "Salvar não apaga mais as versões quando outro programa está segurando o arquivo.",
            "A correção ao digitar não mexe em código nem em fórmulas.",
        ],
    },
    Versao {
        numero: "0.1.7",
        data: "03/11/2026",
        resumo: "Boas-vindas sempre à vista",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("sparkles", "Novidades na frente", "Depois de atualizar, esta janela aparece por cima do documento."),
        ],
        tambem: &[
            "Os Primeiros passos da primeira abertura também não ficam mais escondidos.",
        ],
    },
    Versao {
        numero: "0.1.6",
        data: "03/11/2026",
        resumo: "Mais leve no Windows sem placa de vídeo",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("bolt", "Rolagem mais leve", "Sem placa de vídeo, o quadro desenhado pela CPU vai direto para a janela."),
        ],
        tambem: &[
            "A interface antiga (Iced) saiu: o FeatherDocs roda só no pelicano.",
        ],
    },
    Versao {
        numero: "0.1.5",
        data: "02/11/2026",
        resumo: "Cabeçalho na própria página e janela mais leve",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("layout-sidebar", "Cabeçalho e rodapé na página", "Duplo clique na margem edita os três lugares, como no Word; Esc sai."),
            ("settings", "Atalhos configuráveis", "Troque os atalhos nas Configurações, junto do papel dos documentos novos."),
            ("bolt", "Janela mais leve", "Desenhada pelo processador, sem DX12 ou Vulkan; a rolagem ficou mais rápida."),
            ("history", "Histórico mais seguro", "O histórico de versões não cresce para sempre e recusa arquivos adulterados."),
        ],
        tambem: &[
            "Papel timbrado editável: mover, redimensionar, apagar e colar um print no cabeçalho.",
            "A janela muda de tamanho pelas bordas.",
            "F12 abre o monitor uma vez só, e o Esc fecha a Ajuda na hora.",
            "Instalador do Windows em Arquivos de Programas.",
        ],
    },
    Versao {
        numero: "0.1.2",
        data: "30/10/2026",
        resumo: "Paridade completa com o .docx e papel timbrado",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("file-export", ".docx completo", "Os 209 recursos do teste de paridade vão e voltam do Word."),
            ("file-plus", "Modelos novos", "17 modelos com formas e ilustrações, cinco deles de papel timbrado."),
            ("table", "Aba Tabela", "Aparece com o cursor na tabela: inserir, mesclar, bordas e fundo."),
            ("columns", "Colunas de texto", "Layout → Colunas divide a página em duas ou três colunas."),
        ],
        tambem: &[
            "Marca d'água predefinida (Rascunho, Confidencial…) na aba Design.",
            "Cabeçalho e rodapé diferentes na primeira página e nas páginas pares.",
            "Texto alternativo da imagem e mais propriedades do arquivo.",
            "Servidor MCP: assistentes de IA podem ler e editar documentos no seu computador.",
            "Arquivos malformados não derrubam mais o app; o tema Automático segue o GNOME.",
        ],
    },
    Versao {
        numero: "0.1.1",
        data: "28/10/2026",
        resumo: "Tabelas do Word e tela inicial",
        ilustracao: Ilustracao::Atualizacao,
        destaques: &[
            ("table", "Tabelas do Word completas", "Larguras, mescla horizontal e vertical, bordas, fundo e altura da linha."),
            ("layout-sidebar", "Tela inicial", "Modelos com a primeira página de verdade e os recentes com busca."),
            ("file-plus", "Seis modelos", "Carta, relatório, currículo, ata de reunião e trabalho acadêmico."),
            ("rocket", "Primeiros passos", "Este assistente abre na primeira vez; depois fica no menu Arquivos."),
        ],
        tambem: &[
            "A tabela do .docx volta ao Word igual: o LibreOffice desenha o arquivo regravado como o original.",
            "Inserir ou excluir linha e coluna leva junto o fundo, as larguras e a altura.",
            "Menu Arquivos no lugar da lista simples: Início, Recentes, Exportar e Informações.",
        ],
    },
    Versao {
        numero: "0.1.0",
        data: "28/10/2026",
        resumo: "Primeira versão pública",
        ilustracao: Ilustracao::Pronto,
        destaques: &[
            ("bolt", "Interface nativa no pelicano", "A mesma biblioteca do FeatherNotes e do FeatherSheet."),
            ("file-export", ".docx de ida e volta", "Parágrafos, estilos, listas, imagens, equações, notas e seções."),
            ("history", "Histórico dentro do .fdoz", "Cada vez que salva vira uma versão; nada é sobrescrito."),
            ("code", "LaTeX e Markdown", "Abre e exporta .tex (e projetos .zip) e .md."),
        ],
        tambem: &["Tudo roda no seu computador: sem conta, sem login e sem telemetria."],
    },
];

#[derive(Debug, Clone)]
pub enum Evento {
    AbrirPassos,
    AbrirNovidades,
    Passo(usize),
    Anterior,
    Proximo,
    /// Começar (último passo) ou Pular: fecha os Primeiros passos.
    Concluir,
    Versao(usize),
    VerNoGithub,
    FecharNovidades,
}

/// A versão desta compilação.
pub fn versao_atual() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

impl App {
    /// Na abertura: a primeira vez mostra os Primeiros passos; depois de uma atualização, as
    /// novidades. Nunca nos testes nem no modo de captura.
    pub(crate) fn janela_de_boas_vindas(&mut self) -> Option<JanelaAux> {
        if cfg!(test) || std::env::var_os("FEATHERDOCS_CAPTURAR").is_some() {
            return None;
        }
        self.boas_vindas_pendente()
    }

    /// A decisão de [`App::janela_de_boas_vindas`], sem as travas (testável).
    pub(crate) fn boas_vindas_pendente(&mut self) -> Option<JanelaAux> {
        let c = &mut self.config;
        let tela = feather_ui::novidades::ao_abrir(c.existia, &mut c.primeiros_passos_vistos, &mut c.versao_vista, versao_atual());
        let janela = tela.map(|t| match t {
            feather_ui::novidades::Tela::PrimeirosPassos => JanelaAux::PrimeirosPassos,
            feather_ui::novidades::Tela::Novidades => { self.novidades_versao = 0; JanelaAux::Novidades }
        });
        if janela.is_some() { self.config.gravar(); }
        janela
    }

    pub(crate) fn evento_boas_vindas(&mut self, e: Evento) -> Task<Msg> {
        let ultimo = PASSOS.len() - 1;
        match e {
            Evento::AbrirPassos => {
                self.menu_aberto = false;
                self.passo = 0;
                if !self.janelas.aberta(JanelaAux::PrimeirosPassos) {
                    return self.alternar_aux(JanelaAux::PrimeirosPassos);
                }
            }
            Evento::AbrirNovidades => {
                self.menu_aberto = false;
                self.novidades_versao = 0;
                if !self.janelas.aberta(JanelaAux::Novidades) {
                    return self.alternar_aux(JanelaAux::Novidades);
                }
            }
            Evento::Passo(i) => self.passo = i.min(ultimo),
            Evento::Anterior => self.passo = self.passo.saturating_sub(1),
            Evento::Proximo if self.passo >= ultimo => return self.evento_boas_vindas(Evento::Concluir),
            Evento::Proximo => self.passo += 1,
            Evento::Concluir => {
                self.passo = 0;
                if self.janelas.aberta(JanelaAux::PrimeirosPassos) {
                    return self.alternar_aux(JanelaAux::PrimeirosPassos);
                }
            }
            Evento::Versao(i) => self.novidades_versao = i.min(VERSOES.len() - 1),
            Evento::VerNoGithub => {
                let v = &VERSOES[self.novidades_versao.min(VERSOES.len() - 1)];
                if !cfg!(test) {
                    let _ = crate::app::abrir_no_sistema(std::ffi::OsStr::new(&format!("https://github.com/feather-works/featherdocs/releases/tag/v{}", v.numero)));
                }
            }
            Evento::FecharNovidades => {
                if self.janelas.aberta(JanelaAux::Novidades) {
                    return self.alternar_aux(JanelaAux::Novidades);
                }
            }
        }
        Task::none()
    }

    pub(crate) fn view_primeiros_passos(&self) -> Element<'_, Msg> {
        let passo = self.passo.min(PASSOS.len() - 1);
        let mut nav = column![consulta::rotulo_grupo(tr("Passos"))].spacing(2);
        for (i, (titulo, icone)) in PASSOS.iter().enumerate() {
            nav = nav.push(consulta::item_nav(format!("{}. {}", i + 1, tr(titulo)), icone, i == passo, Some(Msg::BoasVindas(Evento::Passo(i)))));
        }
        let pular = button(text(tr("Pular e configurar depois")).size(12))
            .padding([8, 12]).width(Length::FILL).style(consulta::estilo_cartao)
            .on_press(Msg::BoasVindas(Evento::Concluir));
        let ultimo = passo + 1 == PASSOS.len();
        let rodape = consulta::paginacao(
            (tr("Anterior"), (passo > 0).then_some(Msg::BoasVindas(Evento::Anterior))),
            (tr(if ultimo { "Começar" } else { "Próximo" }), Some(Msg::BoasVindas(Evento::Proximo))),
        );
        consulta::janela(consulta::lateral(nav, (!ultimo).then(|| pular.into())), self.conteudo_passo(passo), Some(rodape))
    }

    fn conteudo_passo(&self, passo: usize) -> Element<'_, Msg> {
        let opcao = |rotulo: &str, ativa: bool, m: Msg| {
            button(text(tr(rotulo).to_owned()).size(12.5)).padding([6, 13]).style(estilo_botao_pequeno(ativa)).on_press(m)
        };
        match passo {
            0 => column![
                consulta::cabecalho(tr("Boas-vindas ao FeatherDocs"),
                    tr("Documentos no seu computador, sem conta e sem telemetria. Em três passos curtos o app fica do seu jeito; tudo pode ser mudado depois em Configurações."),
                    Some(consulta::ilustracao(Ilustracao::Salvamento))),
                consulta::negrito(tr("O que você encontra aqui"), 18.),
                consulta::grade(vec![
                    consulta::cartao("file-export", tr(".docx de ida e volta"), tr("Abre e grava Word: estilos, listas, tabelas, imagens, notas e seções."), None),
                    consulta::cartao("lock", tr("Privado por padrão"), tr("Tudo roda no computador; nada dos seus documentos é enviado."), None),
                    consulta::cartao("history", tr("Histórico no arquivo"), tr("O .fdoz guarda cada versão salva; dá para voltar a qualquer uma."), None),
                    consulta::cartao("code", tr("LaTeX e Markdown"), tr("Abre e exporta .tex e .md, com o código ao lado da página."), None),
                    consulta::cartao("table", tr("Tabelas e gráficos"), tr("Tabelas do Word com mescla, bordas e fundo; gráficos da suíte."), None),
                    consulta::cartao("list", tr("Sumário e referências"), tr("Sumário, legendas, notas, bibliografia e índice gerados sozinhos."), None),
                ], 3),
            ].spacing(17).into(),
            1 => column![
                consulta::cabecalho(tr("Aparência"), tr("Idioma, tema e cor de destaque."), Some(consulta::ilustracao(Ilustracao::Aparencia))),
                feather_ui::configuracoes::linha(tr("Idioma"), tr("Idioma dos menus, da faixa e das janelas."),
                    crate::localidade::IDIOMAS.iter().fold(row![].spacing(4), |l, (codigo, nome)| {
                        l.push(opcao(nome, crate::localidade::atual() == *codigo, Msg::Idioma(codigo)))
                    })),
                feather_ui::configuracoes::linha(tr("Tema"), tr("Automático acompanha o sistema na abertura."), row![
                    opcao("Automático", self.config.tema_auto, Msg::TemaAuto),
                    opcao("Claro", !self.config.tema_auto && !self.config.escuro, Msg::Escuro(false)),
                    opcao("Escuro", !self.config.tema_auto && self.config.escuro, Msg::Escuro(true)),
                ].spacing(4)),
                feather_ui::configuracoes::linha(tr("Cor de destaque"), tr("Botões, seleção e a marca do app."),
                    ACENTOS.iter().enumerate().fold(row![].spacing(8), |l, (i, (nome, _, _))| l.push(opcao(nome, self.config.acento == i, Msg::Acento(i))))),
            ].spacing(17).into(),
            2 => column![
                consulta::cabecalho(tr("Formatos"), tr("O FeatherDocs trabalha em .fdoz e conversa com os outros formatos sem perder o seu arquivo."), Some(consulta::ilustracao(Ilustracao::Salvamento))),
                consulta::grade(vec![
                    consulta::cartao("device-floppy", tr(".fdoz — o arquivo do FeatherDocs"), tr("Guarda tudo, com o histórico de versões dentro."), None),
                    consulta::cartao("file-export", tr(".docx — Word"), tr("Abrir e salvar; o que não cabe no Word é avisado antes de gravar."), None),
                    consulta::cartao("code", tr(".tex e .zip — LaTeX"), tr("Abre o projeto (com as imagens) e exporta o código."), None),
                    consulta::cartao("file-code", tr(".md — Markdown"), tr("Para README, notas e sites."), None),
                    consulta::cartao("printer", tr("PDF"), tr("Exportar PDF (Ctrl+Shift+P) com as páginas como na tela; Ctrl+P imprime."), None),
                ], 2),
                consulta::apagado(tr("Abrir um .docx não o transforma: ao salvar, o FeatherDocs pergunta onde gravar o .fdoz e o original fica como estava."), 11.5),
            ].spacing(17).into(),
            _ => column![
                consulta::cabecalho(tr("Tudo pronto"), tr("Algumas portas de entrada para quando precisar. Esta janela continua no menu Arquivos, em Primeiros passos."), Some(consulta::ilustracao(Ilustracao::Pronto))),
                consulta::grade(vec![
                    consulta::cartao("help", tr("Ajuda (F1)"), tr("Guia de uso e todos os atalhos."), Some(Msg::Comando(Comando::Ajuda))),
                    consulta::cartao("sparkles", tr("O que há de novo"), tr("As novidades de cada versão do FeatherDocs."), Some(Msg::BoasVindas(Evento::AbrirNovidades))),
                    consulta::cartao("folder-open", tr("Abrir um documento"), tr(".fdoz, .docx, .tex, .zip ou .md."), Some(Msg::Comando(Comando::Abrir))),
                    consulta::cartao("settings", tr("Configurações"), tr("Todas as preferências do app."), Some(Msg::Comando(Comando::Configuracoes))),
                ], 2),
            ].spacing(17).into(),
        }
    }

    pub(crate) fn view_novidades(&self) -> Element<'_, Msg> {
        feather_ui::novidades::tela(VERSOES, self.novidades_versao, versao_atual(), 2, |k| tr(k).to_owned(),
            feather_ui::novidades::Acoes { escolher: |i| Msg::BoasVindas(Evento::Versao(i)),
                ver_no_github: Msg::BoasVindas(Evento::VerNoGithub), fechar: Msg::BoasVindas(Evento::FecharNovidades) })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_versao_desta_compilacao_e_a_primeira_e_os_icones_existem() {
        assert_eq!(VERSOES[0].numero, versao_atual(), "acrescente as novidades da versão nova em VERSOES");
        for v in VERSOES {
            for (icone, _, descricao) in v.destaques {
                assert!(feather_ui::icones::existe(icone), "{icone}");
                assert!(descricao.chars().count() <= 90, "{descricao}");
            }
        }
        for (_, icone) in PASSOS {
            assert!(feather_ui::icones::existe(icone), "{icone}");
        }
    }

    #[test]
    fn as_novidades_estao_traduzidas() {
        for dic in [include_str!("../dados/en-US.json"), include_str!("../dados/es-ES.json")] {
            let d: std::collections::HashMap<String, String> = serde_json::from_str(dic).unwrap();
            for v in VERSOES {
                let textos = std::iter::once(v.resumo).chain(v.destaques.iter().flat_map(|(_, t, d)| [*t, *d])).chain(v.tambem.iter().copied());
                for t in textos {
                    assert!(d.contains_key(t), "sem tradução: {t}");
                }
            }
        }
    }
}
