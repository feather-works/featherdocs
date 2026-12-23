//! Estado e eventos da aplicação. Regras de edição ficam no featherdocs-core.
use crate::{
    arquivos,
    ajuda,
    configuracao::Configuracao,
    cor_ui::AlvoCor,
    faixa::{self, Aba},
    localidade::{tr, trf},
    pagina::Pagina,
    painel_codigo::{self, PainelCodigo},
    quadro::{Operacao, Quadro},
};
use featherdocs_io::dividido::Fonte;
use feather_ui::{icones::icone, tema::*, janelas::Janelas};
use featherdocs_core::{busca::Opcoes, geometria::Visao, modelo::Documento, sessao::Sessao};
use crate::compat::{button, canvas, keyboard::{self, Modificadores as _}, window, Vector};
use pelicano::{
    column, container, horizontal_space, row, scrollable, text, text_input, toggler, Align, Border, Color, Element, Event,
    Length, Padding, Point, Shadow, Size, Space, Status, Style, Subscription, Task, WindowCmd, WindowId,
};
use std::{collections::HashMap, path::PathBuf, time::Instant};

mod figuras;
mod ponte;
mod versoes;
pub(crate) use figuras::alcas as alcas_da_figura;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JanelaAux { Configuracoes, Ajuda, Monitor, PrimeirosPassos, Novidades, DadosGrafico }


#[derive(Clone, Debug)]
pub enum Comando {
    Novo,
    Abrir,
    Salvar,
    SalvarComo,
    Exportar,
    ExportarPdf,
    /// Arquivo → Imprimir (Ctrl+P): a janela do PDF, mandando para a impressora.
    Imprimir,
    Desfazer,
    Refazer,
    Copiar,
    SelecionarTudo,
    Recortar,
    Colar,
    Pincel,
    ColarSemFormatacao,
    Formato(u8),
    /// Sobrescrito (1) ou subscrito (-1); repetir desliga.
    Posicao(i8),
    TamanhoPasso(i32),
    LimparFormatacao,
    Maiusculas(&'static str),
    /// Ordena os parágrafos selecionados (`true` = de Z a A).
    Ordenar(bool),
    Recuar(i32),
    Lista(&'static str),
    ListaReiniciar,
    Entrelinha(f32),
    /// Espaço antes (`true`) ou depois do parágrafo, em pontos; o outro lado fica como está.
    Espaco(bool, f32),
    Borda(u8),
    /// Número de página: modelo e lugar (`base_centro`, `topo_direita`…).
    NumeroPagina(&'static str, &'static str),
    NumeroRemover,
    Legenda(&'static str),
    IndiceInserir,
    /// Lista de figuras (1) ou de tabelas (2).
    ListaDe(u8),
    SumarioRemover,
    SumarioNiveis(u8),
    ReferenciasAtualizar,
    /// Margens em cm: esquerda, direita, superior, inferior.
    Margens([f32; 4]),
    NumerarLinhas(&'static str),
    PrimeiraDiferente,
    Vertical(&'static str),
    /// Layout → Colunas: o texto em `n` colunas.
    Colunas(u8),
    /// Marca d'água com este texto, na cor padrão; vazio tira.
    MarcaDagua(&'static str),
    Proteger,
    Formulario(crate::dialogos::Tipo),
    ImportarBib,
    Bibliografia(bool),
    EstiloCitacao(&'static str),
    Estilo(&'static str),
    EstiloNome(u32),
    /// Atualiza o estilo com nome do cursor para a formatação atual dele.
    EstiloAtualizar,
    EstiloExcluir,
    Alinhar(&'static str),
    Tabela,
    TabelaTam(usize, usize),
    Grafico(featherdocs_io::grafico_docs::Tipo),
    AtualizarGrafico,
    TabelaEstrutura(&'static str),
    TabelaMesclar,
    TabelaDesmesclar,
    TabelaCabecalho,
    /// Retrato (`false`) ou paisagem só na seção do cursor.
    SecaoOrientacao(bool),
    /// A seção do cursor passa a ter o cabeçalho e o rodapé da anterior.
    SecaoIgualAnterior,
    /// Liga ou desliga a primeira página com cabeçalho e rodapé próprios na seção do cursor.
    SecaoPrimeiraDiferente,
    /// Um estilo pronto da galeria (`ESTILOS_DE_TABELA`).
    TabelaEstilo(usize),
    TabelaLimparFormatacao,
    /// A tabela do cursor inteira em TSV na área de transferência, para colar numa planilha.
    TabelaCopiarPlanilha,
    TabelaExcluir,
    /// Bordas da tabela inteira (`todas`, `externas`, `nenhuma`).
    TabelaBordas(&'static str),
    /// Alinhamento das células escolhidas: horizontal (0 esquerda, 1 centro, 2 direita) e vertical (0 em cima, 1 no meio, 2 embaixo).
    TabelaAlinhar(u8),
    TabelaVertical(u8),
    Imagem,
    Quebra,
    /// Quebra de linha dentro do parágrafo (Layout → Quebras → Disposição do texto; Shift+Enter).
    QuebraDeLinha,
    /// Um dos estilos rápidos (`dialogos::RAPIDOS`).
    EstiloRapido(usize),
    Sumario,
    Papel(&'static str),
    Orientacao(bool),
    Modo(&'static str),
    /// Aceitar (`true`) ou rejeitar; o segundo diz se é o documento todo ou só a seleção/cursor.
    Revisoes(bool, bool),
    PainelRevisao,
    Comparar,
    /// A janela "Versões…" do `.fdoz` aberto.
    Versoes,
    /// "Salvar versão com nome…": pede o nome e salva.
    SalvarVersao,
    /// Arquivos → Salvar como modelo: pede o nome e guarda o documento nos modelos da tela inicial.
    SalvarComoModelo,
    /// Mala direta: escolhe a planilha (.csv) e gera uma cópia do documento por linha.
    MalaDireta,
    /// Liga ou desliga o sublinhado da ortografia.
    Ortografia,
    Autocorrecao,
    /// O painel do Conferir: ligar ou desligar as regras da ABNT (e conferir de novo).
    ConferirAbnt,
    /// Revisão → Idioma: o texto selecionado passa a ser deste idioma (`en-US`), verificado no dicionário dele.
    Idioma(&'static str),
    /// Revisão → Idioma → Documento inteiro: a língua de todo texto que não diz a sua.
    IdiomaDocumento(&'static str),
    /// Revisão → Conferir antes de entregar: a lista do que falta, no painel de revisão.
    Conferir,
    /// Liga ou desliga a ponte com a IA (as ferramentas do `featherdocs-mcp` neste documento).
    AssistenteIa,
    Estrutura,
    Marcas,
    /// Liga o painel de código nesta língua; de novo na mesma, desliga.
    Codigo(Fonte),
    Zoom(f32),
    Configuracoes,
    Buscar,
    Menu,
    Ajuda,
    Monitor,
    /// Um campo de Layout → Parágrafo mudou (`faixa::aplicar_campo`): o campo e o texto digitado.
    CampoParagrafo(u8, String),
}
#[derive(Clone, Debug)]
pub enum Destino {
    Novo,
    Abrir,
    /// Um arquivo já escolhido: recentes ou arrastado para a janela.
    AbrirCaminho(PathBuf),
    /// Um documento novo a partir de um modelo da tela inicial (`featherdocs_core::modelos`).
    Modelo(&'static str),
    /// Um documento novo a partir de um modelo da pessoa (`meus_modelos`).
    MeuModelo(PathBuf),
    Fechar(window::Id),
}
/// O status de quando o `.fdoz` anterior estava danificado e as versões recomeçaram.
pub(crate) const HISTORICO_RECOMECOU: &str = "Salvo. O histórico de versões antigo estava danificado: começou um novo.";
#[derive(Clone, Debug)]
pub enum Msg {
    Inicio(crate::inicio::Evento),
    /// A borda do painel Estrutura: apertar, mover (x na janela) e soltar.
    EstruturaArrastar,
    EstruturaMover(f32),
    EstruturaSoltar,
    BoasVindas(crate::boas_vindas::Evento),
    OpiniaoAbrir,
    Opiniao(feather_ui::opiniao::Msg),
    /// Traz a janela para a frente (as boas-vindas, depois que a principal aparece).
    TrazerParaFrente(window::Id),
    Atalho(Comando),
    Comando(Comando),
    Aba(Aba),
    Fonte(String),
    Tamanho(u16),
    /// O seletor de cor nativo (ou um menu) escolheu a cor do alvo (`#rrggbb`; vazio = sem cor).
    CorEscolhida(AlvoCor, String),
    /// A cada poucos segundos: copia o documento não salvo para a recuperação, se mudou.
    RecuperacaoPulso,
    RecuperacaoGravada(Result<(), String>),
    Recuperar,
    DescartarRecuperacao,
    /// Tira a imagem do texto e a prende à página onde está (ela não pula mais com o texto).
    FixarImagem(u64),
    FecharAvisosDocx,
    /// A figura presa à página volta para o texto (o contrário de `FixarImagem`).
    FiguraNoTexto(usize),
    /// Abre a janela "Dados do gráfico" com o gráfico do cursor.
    EditarGrafico,
    /// A tabela do cursor vai para o FeatherSheet (CSV num arquivo temporário).
    TabelaNaPlanilha,
    TabelaNaPlanilhaAberta(Result<(), String>),
    DadosGrafico(crate::dados_grafico::Evento),
    /// O + ou − num canto da tabela `id`: a ação de `docs_editar_estrutura` na última coluna ou linha.
    TabelaCanto(u64, &'static str),
    /// Um evento do seletor de cor aberto (`MenuFaixa::Cor`).
    SeletorCor(feather_ui::seletor_cor::Evento),
    AjudaEvento(feather_ui::ajuda::Evento),
    Tecla(keyboard::Key, keyboard::Modifiers, Option<String>),
    Clicar(usize, f32, f32, bool, u8),
    /// A janela do campo de formulário: escolher um item da lista, digitar (data, combinação), OK e fechar.
    CampoEscolher(String),
    CampoTexto(String),
    CampoOk,
    CampoFechar,
    /// O botão do mouse foi solto: acabou o arrasto da seleção.
    Soltar,
    /// Evento da janela do Monitor (F12).
    MonitorEvento(feather_ui::monitor::Evento),
    /// Uma amostra de memória e CPU por segundo, enquanto o Monitor está aberto.
    MonitorPulso,
    /// Abre (ou fecha, com `None`) um menu que desce da faixa.
    MenuFaixa(Option<crate::faixa::MenuFaixa>),
    /// Onde o ponteiro está sobre a faixa: o menu aberto desce dali.
    PonteiroFaixa(Point),
    IrBloco(u64),
    /// Arrastar um título do painel Estrutura: pegar pela alça, passar sobre outro (`None` = o fim) e soltar.
    TituloPegar(u64),
    TituloSobre(Option<u64>),
    TituloFora(Option<u64>),
    TituloSoltar,
    /// Um item da lista "Antes de entregar": selecionar o trecho.
    PendenciaIr(usize),
    /// A folha da prévia de impressão (entre as que vão sair).
    PreviaFolha(usize),
    Colado(Option<String>),
    ColadoPuro(Option<String>),
    FormAbrir(crate::dialogos::Tipo),
    AbrirRecente(PathBuf),
    BibLido(Result<Option<String>, String>),
    /// Botão direito na página: página, x, y no papel e o ponto do mouse na janela.
    BotaoDireito(usize, f32, f32, Point),
    CtrlClique(usize, f32, f32),
    AbrirLink,
    /// Ação escolhida no menu do botão direito (fecha o menu e executa).
    DoMenu(Box<Msg>),
    FecharContexto,
    Rolou(Vector),
    Comparado(Result<Option<(PathBuf, Documento)>, String>),
    ComentarioIr(u64),
    ComentarioResolver(u64, bool),
    ComentarioExcluir(u64),
    FormCampo(usize, String),
    FormOk,
    FormFechar,
    FormRemoverLink,
    /// Exclui o autotexto com o nome do formulário.
    FormExcluirAutotexto,
    /// Referência cruzada: o alvo escolhido.
    FormEscolher(u64),
    Aberto(Result<Option<(PathBuf, Documento)>, String>),
    /// Onde gravou, a versão gravada, se foi exportação e se o histórico antigo estava danificado.
    Gravado(Result<Option<(PathBuf, u64, bool, bool)>, String>),
    /// A impressão foi aceita pelo sistema (o nome da impressora) ou falhou.
    Impresso(Result<String, String>),
    /// O formato escolhido para exportar não leva tudo: o caminho e o que se perde (pede confirmação).
    PerdasAoExportar(PathBuf, Vec<&'static str>),
    VersoesLidas(Result<Vec<featherdocs_historico::Versao>, String>),
    MalaDiretaGerada(Result<Option<Documento>, String>),
    /// O dicionário terminou de carregar (fora da tela, ao abrir o programa).
    CorretorPronto(Result<(), String>),
    MiniaturasProntas(crate::inicio::Miniaturas),
    OrtografiaTrocar(String),
    /// O pulso que atende os pedidos da IA (com a ponte ligada).
    PontePulso,
    OrtografiaAceitar(String),
    /// Trocar a palavra do botão direito por um sinônimo.
    SinonimoTrocar(String),
    VersaoComparar(String),
    VersaoRestaurar(String),
    VersaoAberta(Result<(Documento, String, bool), String>),
    FecharVersoes,
    ExportarMesmoAssim,
    FecharPerdas,
    /// A janela Exportar PDF com as opções mudadas.
    OpcoesPdf(crate::pdf::OpcoesPdf),
    ConfirmarPdf,
    Imagem(Result<Option<(String, f32, f32, Option<String>)>, String>),
    AbrirEfeitosImagem,
    AplicarEfeitoImagem(&'static str),
    FecharEfeitosImagem,
    Fechar(window::Id),
    FecharAuxiliar(JanelaAux),
    /// A janela principal mudou de tamanho (a foto do modo captura sai nesse tamanho).
    JanelaRedimensionada(Size),
    ArrastarJanela(window::Id),
    Minimizar(window::Id),
    /// A beirada da janela com barra própria: redimensionar (cromo::moldura_redimensionavel).
    Puxar(window::Id, pelicano::ResizeDirection),
    AlternarMaximizar(window::Id),
    AtalhoJanela(window::Id, keyboard::Key, keyboard::Modifiers),
    /// A tecla do documento depois da tradução dos atalhos trocados (`atalhos::traduzir`).
    TeclaPronta(keyboard::Key, keyboard::Modifiers, Option<String>),
    /// O print lido da área de transferência (`None` = não havia imagem: cola o texto).
    ColadoImagem(Option<Result<(String, f32, f32, Option<String>), String>>),
    /// Configurações → Atalhos: esperar a combinação nova de um comando; e voltar todos ao de fábrica.
    CapturarAtalho(&'static str),
    RestaurarAtalhos,
    PapelNovo(&'static str),
    Recuperacao(bool),
    IntervaloRecuperacao(u64),
    AvisosDocx(bool),
    BarraPropria(bool),
    /// (0 = LaTeX, 1 = Markdown, valor)
    NumerosDeLinha(usize, bool),
    TemaCodigo(usize, usize),
    /// O painel lateral: 0 estrutura, 1 arquivos do projeto, 2 o que não foi convertido.
    Lateral(u8),
    /// Leva o código LaTeX (e a página) à linha `n` (1…).
    IrLinhaCodigo(usize),
    /// Clique num arquivo da lista do projeto.
    AbrirArquivo(String),
    FecharArquivo,
    ZoomArquivo(f32),
    Descartar,
    SalvarEContinuar,
    Cancelar,
    Escuro(bool),
    TemaAuto,
    Acento(usize),
    /// Troca o idioma da interface (`pt-BR`, `en-US`, `es-ES`).
    Idioma(&'static str),
    LogoPadrao,
    ConfigSecao(u8),
    AlternarFaixa,
    Consulta(String),
    Substituicao(String),
    /// Liga/desliga uma opção do Localizar: 0 maiúsculas, 1 palavra inteira, 2 expressão regular.
    BuscaOpcao(u8),
    BuscaIr(i32),
    AlternarSubstituir,
    Substituir(bool),
    /// O texto do editor do painel de código mudou (o `on_change` do pelicano).
    CodigoMudou,
    /// Clique no editor do painel de código: o foco sai da página.
    CodigoFoco,
    /// Uma tecla ou um clique terminou: o cursor do código pode ter ido a outro bloco.
    CodigoCursor,
    /// Pulso enquanto há código digitado à espera da pausa.
    CodigoPulso,
    CodigoFechar,
    /// Modo de captura (`FEATHERDOCS_CAPTURAR=arquivo.png`): prepara e fotografa.
    /// Rola a galeria de estilos da faixa (± blocos).
    GaleriaEstilos(i32),
    CapturarTela,
    /// Um botão da aba Desenhar (`tinta_docs`).
    Desenhar(feather_ui::tinta::Evento),
    /// A camada de tinta da página capturou um traço, uma apagada ou um laço.
    Tinta(usize, feather_ui::tinta::EventoCamada),
}
pub struct App {
    pub sessao: Sessao,
    pub config: Configuracao,
    pub aba: Aba,
    pub visao: Visao,
    quadros: Vec<Quadro>,
    pub(crate) imagens: HashMap<String, pelicano::Image>,
    pub(crate) caminho: Option<PathBuf>,
    pub(crate) status: String,
    pub(crate) foco_documento: bool,
    ocupado: bool,
    pagina_ativa: usize,
    pub(crate) janelas: Janelas<JanelaAux>,
    ultimo_clique_barra: Option<Instant>,
    busca: bool,
    consulta: String,
    substituicao: String,
    pendente: Option<Destino>,
    /// Exportação à espera de confirmação: o arquivo escolhido e o que o formato não leva.
    /// O aviso do que fica de fora: ao exportar para o arquivo, ou (sem arquivo) ao ver o código em Markdown.
    perdas_exportar: Option<(Option<PathBuf>, Vec<&'static str>)>,
    /// O campo de formulário do Word aberto pelo clique (lista ou data) e o texto digitado na janela.
    campo_aberto: Option<(featherdocs_core::controle::InfoControle, String)>,
    /// A lista da janela "Versões…", aberta.
    versoes: Option<Vec<featherdocs_historico::Versao>>,
    /// O nome da versão do próximo salvamento ("Salvar versão com nome…").
    nome_versao: Option<String>,
    /// A meta de palavras do documento ainda sem arquivo (com arquivo, fica na configuração).
    meta_sem_arquivo: Option<u32>,
    meta_car_sem_arquivo: Option<u32>,
    /// O arquivo de onde o documento aberto veio (também .docx/.tex/.md), para lembrar onde parou.
    origem: Option<PathBuf>,
    /// O título que está sendo arrastado no painel Estrutura e onde ele cairia (antes de qual; `None` = no fim).
    arrasto_titulo: Option<u64>,
    alvo_titulo: Option<Option<u64>>,
    /// A palavra errada do botão direito e as sugestões (calculadas ao abrir o menu, não a cada quadro).
    contexto_ortografia: Option<(String, Vec<String>)>,
    /// A palavra sob o botão direito e os sinônimos dela.
    contexto_sinonimos: Option<(String, Vec<String>)>,
    /// O resultado do último "Conferir antes de entregar" (some ao fechar o painel ou trocar de documento).
    conferencia: Option<Vec<featherdocs_core::conferir::Pendencia>>,
    /// A prévia da janela Imprimir: as páginas como saem no papel (sem cursor nem marcas) e a folha à vista.
    previa: Vec<Quadro>,
    previa_folha: usize,
    /// A folha à vista com a marca d'água escolhida por cima (refeita só quando a folha ou a marca mudam).
    previa_marcada: Option<(usize, String, Quadro)>,
    /// A ponte com a IA, ligada (ver `app/ponte.rs`).
    ponte: Option<featherdocs_mcp::ponte::Servidor>,
    continuar_apos_salvar: bool,
    pub(crate) menu_aberto: bool,
    /// Bloco alvo, bytes originais e preset durante a edição de imagem.
    pub(crate) efeito_imagem: Option<(u64, String, &'static str)>,
    /// O gráfico aberto na janela "Dados do gráfico".
    pub(crate) grafico: Option<crate::dados_grafico::Edicao>,
    /// A cópia de recuperação desta sessão: o nome, a versão já copiada (0 = nenhuma) e quando.
    recuperacao_nome: String,
    recuperacao_versao: u64,
    recuperacao_quando: Option<Instant>,
    /// Cópias deixadas por um FeatherDocs que caiu, oferecidas ao abrir.
    pub(crate) recuperaveis: Vec<crate::recuperacao::Copia>,
    /// Quando um painel (F1, F12) abriu ou fechou pelo teclado: ver `painel_cedo`.
    painel_alternado: Option<std::time::Instant>,
    /// O que o .docx aberto tem e o FeatherDocs não mostra igual (aviso que some com "Entendi").
    pub(crate) avisos_docx: Vec<String>,
    config_secao: u8,
    /// Configurações → Atalhos: o comando esperando a combinação nova.
    atalho_captura: Option<&'static str>,
    ajuda_estado: feather_ui::ajuda::Estado,
    /// O painel de código LaTeX/Markdown (modo dividido), quando aberto.
    codigo: Option<PainelCodigo>,
    /// O texto que a pessoa escreveu (o `.tex`/`.md` aberto ou o último código aplicado): o
    /// painel o mostra na forma dela enquanto ele ainda descrever o documento.
    fonte_original: Option<(Fonte, String)>,
    /// Os arquivos do projeto LaTeX aberto (.zip ou a pasta do .tex), para o painel Estrutura.
    arquivos_projeto: Vec<String>,
    /// A lista do painel lateral (ver `Msg::Lateral`).
    lateral: u8,
    /// O que a leitura do LaTeX não converteu: na abertura e a cada código aplicado.
    avisos_latex: Vec<featherdocs_io::latex::Aviso>,
    /// O projeto LaTeX aberto (.zip ou .tex), de onde se leem os arquivos da lista.
    projeto_caminho: Option<PathBuf>,
    /// Um arquivo do projeto aberto no lugar do código: o nome e o que mostrar.
    arquivo_visto: Option<(String, Visto)>,
    zoom_arquivo: f32,
    passo_captura: u8,
    /// O diálogo de formulário aberto (link, nota, cabeçalho, margens…).
    formulario: Option<crate::dialogos::Formulario>,
    /// A janela Exportar PDF aberta, com o que a pessoa já escolheu.
    opcoes_pdf: Option<crate::pdf::OpcoesPdf>,
    /// Painel lateral de revisão (estatísticas, comentários, alterações).
    painel_revisao: bool,
    /// O primeiro bloco visível da galeria de estilos da faixa.
    pub galeria_estilos: usize,
    /// Arrastando a seleção com o mouse: a página onde o mouse entra continua a seleção.
    arrastando: bool,
    /// A imagem solta selecionada e, com o botão apertado, o arrasto dela.
    solta: Option<Solta>,
    /// O cabeçalho ou rodapé em edição na própria página (`Sessao::faixa_editar`) e onde está o cursor nele.
    faixa: Option<EdicaoFaixa>,
    /// A figura selecionada na página (alças à vista) e o arrasto dela (`figuras.rs`).
    figura: Option<figuras::Selecao>,
    /// O menu aberto por baixo da faixa e o ponto da faixa de onde ele desce.
    pub menu_faixa: Option<crate::faixa::MenuFaixa>,
    ponteiro_faixa: Point,
    ponto_menu_faixa: Point,
    /// O seletor de cor aberto: a cor em HSVA e o texto do campo hex.
    cor_hsva: [f32; 4],
    cor_hex: String,
    /// O texto que a pessoa está digitando num campo de Layout → Parágrafo (`faixa::campo`).
    pub(crate) campo_faixa: Option<(u8, String)>,
    /// A aba Desenhar: ferramentas e o que está sendo apagado/escolhido.
    pub(crate) tinta: crate::tinta_docs::EstadoTinta,
    monitor: feather_ui::monitor::Monitor,
    /// Menu do botão direito aberto, no ponto da janela.
    menu_contexto: Option<Point>,
    /// Quanto a página está rolada (para refazer só as páginas perto da vista).
    rolagem: Vector,
    /// A versão do documento de que cada quadro saiu: o que ficou longe da vista é refeito ao rolar até ele.
    versao_dos_quadros: Vec<u64>,
    busca_opcoes: Opcoes,
    /// "3 de 12" (ou o erro da expressão) da última busca, mostrado no painel.
    busca_contagem: String,
    /// A linha de Substituir aberta no painel de busca.
    substituir_visivel: bool,
    /// A nota sob o botão direito, para o item "Editar nota" do menu.
    nota_contexto: Option<crate::dialogos::Tipo>,
    /// A figura presa à página sob o botão direito (índice em `Extras::decoracoes`).
    figura_contexto: Option<usize>,
    /// O último título mandado a cada janela (o `title` do daemon do Iced vira `WindowCmd::Title`).
    titulos: HashMap<WindowId, String>,
    /// O tamanho da janela principal (a foto do modo captura, a largura da tela inicial).
    pub(crate) tamanho_principal: Size,
    /// Tela inicial (abertura sem arquivo) e o backstage do menu Arquivos.
    pub(crate) inicio: crate::inicio::Inicio,
    /// O passo aberto nos Primeiros passos e a versão aberta em O que há de novo.
    pub(crate) passo: usize,
    pub(crate) novidades_versao: usize,
    /// "Enviar opinião…" aberta por cima da janela, e o aviso no alto dela.
    pub(crate) opiniao: Option<feather_ui::opiniao::Opiniao>,
    pub(crate) opiniao_aviso: String,
    /// A borda do painel Estrutura está sendo arrastada.
    arrastando_estrutura: bool,
    /// O evento que chega ao `on_window_event` não foi usado por widget nenhum.
    evento_livre: std::cell::Cell<bool>,
    /// A contagem do painel Revisão e da seleção no rodapé, por versão do documento e cursor: o `view` roda a cada quadro.
    contagem: std::cell::RefCell<Option<(u64, featherdocs_core::cursor::Cursor, featherdocs_core::insercao::Contagem)>>,
    /// Palavras e caracteres do documento inteiro (o rodapé).
    total_guardado: std::cell::RefCell<Option<(u64, (usize, usize))>>,
    /// Estrutura, comentários e alterações dos painéis, pela versão do documento (ver [`App::pela_versao`]).
    estrutura_guardada: std::cell::RefCell<Option<(u64, Vec<featherdocs_core::sessao::Titulo>)>>,
    /// As páginas que `visao` cobre: rolar para fora delas a refaz.
    paginas_da_visao: std::ops::RangeInclusive<usize>,
    comentarios_guardados: std::cell::RefCell<Option<(u64, Vec<featherdocs_core::revisao::InfoComentario>)>>,
    revisoes_guardadas: std::cell::RefCell<Option<(u64, Vec<featherdocs_core::revisao::InfoRevisao>)>>,
}
impl Default for App {
    fn default() -> Self {
        let sessao = Sessao::default();
        let visao = sessao.visao(0, 0);
        let mut app = Self {
            sessao,
            visao,
            config: Configuracao::default(),
            aba: Aba::Inicio,
            quadros: vec![],
            imagens: HashMap::new(),
            caminho: None,
            status: String::new(),
            foco_documento: true,
            ocupado: false,
            pagina_ativa: 0,
            janelas: Janelas::default(),
            ultimo_clique_barra: None,
            busca: false,
            consulta: String::new(),
            substituicao: String::new(),
            pendente: None,
            perdas_exportar: None,
            campo_aberto: None,
            versoes: None,
            nome_versao: None,
            meta_sem_arquivo: None,
            meta_car_sem_arquivo: None,
            origem: None,
            arrasto_titulo: None,
            alvo_titulo: None,
            contexto_ortografia: None,
            contexto_sinonimos: None,
            conferencia: None,
            previa: Vec::new(),
            previa_folha: 0,
            previa_marcada: None,
            ponte: None,
            continuar_apos_salvar: false,
            menu_aberto: false,
            efeito_imagem: None,
            grafico: None,
            recuperacao_nome: crate::recuperacao::nome_da_sessao(),
            recuperacao_versao: 0,
            recuperacao_quando: None,
            recuperaveis: Vec::new(),
            painel_alternado: None,
            avisos_docx: Vec::new(),
            config_secao: 0,
            atalho_captura: None,
            ajuda_estado: Default::default(),
            codigo: None,
            fonte_original: None,
            arquivos_projeto: Vec::new(),
            lateral: 0,
            avisos_latex: Vec::new(),
            projeto_caminho: None,
            arquivo_visto: None,
            zoom_arquivo: 1.,
            passo_captura: 0,
            formulario: None,
            opcoes_pdf: None,
            painel_revisao: false,
            galeria_estilos: 0,
            arrastando: false,
            solta: None,
            faixa: None,
            figura: None,
            menu_faixa: None,
            ponteiro_faixa: Point::ORIGIN,
            ponto_menu_faixa: Point::ORIGIN,
            cor_hsva: [0., 0., 0., 1.],
            cor_hex: String::new(),
            campo_faixa: None,
            tinta: Default::default(),
            monitor: feather_ui::monitor::Monitor::novo("FeatherDocs"),
            menu_contexto: None,
            rolagem: Vector::default(),
            versao_dos_quadros: Vec::new(),
            busca_opcoes: Opcoes::default(),
            busca_contagem: String::new(),
            substituir_visivel: false,
            nota_contexto: None,
            figura_contexto: None,
            titulos: HashMap::new(),
            tamanho_principal: Size::new(1200.0, 800.0),
            evento_livre: std::cell::Cell::new(false),
            contagem: std::cell::RefCell::new(None),
            total_guardado: std::cell::RefCell::new(None),
            estrutura_guardada: std::cell::RefCell::new(None),
            paginas_da_visao: 0..=0,
            comentarios_guardados: std::cell::RefCell::new(None),
            revisoes_guardadas: std::cell::RefCell::new(None),
            inicio: crate::inicio::Inicio::default(),
            passo: 0,
            novidades_versao: 0,
            opiniao: None,
            opiniao_aviso: String::new(),
            arrastando_estrutura: false,
        };
        app.atualizar();
        app
    }
}
impl App {
    pub fn novo() -> (Self, Task<Msg>) {
        let mut app = Self {
            config: Configuracao::carregar(),
            ..Self::default()
        };
        crate::localidade::definir(&app.config.idioma);
        featherdocs_core::ortografia::ligar(app.config.ortografia);
        app.config.palavras_aceitas.iter().for_each(|p| featherdocs_core::ortografia::aceitar(p));
        app.ponte_aplicar();
        definir_tema(tema_escuro(app.config.tema_auto, app.config.escuro), app.config.acento);
        feather_ui::marca::definir_marca(feather_ui::marca::Produto::FeatherDocs,
            app.config.logo_usa_acento());
        // Nunca fazer parse DOCX/FDOZ antes de criar a janela.
        let inicial = std::env::args_os().nth(1).map(PathBuf::from);
        if inicial.is_some() {
            app.ocupado = true;
            app.status = tr("Abrindo documento em segundo plano…").into();
        }
        // A principal nasce escondida (`start_hidden` no main) e abre aqui, com a moldura da configuração.
        let id = WindowId::MAIN;
        let janela = Task::open_window(id, feather_ui::marca::preparar_janela(pelicano::Settings {
            title: app.titulo(id),
            size: Size::new(1200.0, 800.0),
            decorations: !app.config.barra_propria,
            close_on_request: false,
            ..Default::default()
        }));
        app.janelas.principal = Some(id);
        app.recuperaveis = crate::recuperacao::pasta().map_or_else(Vec::new, |p| crate::recuperacao::listar(&p, &app.recuperacao_nome));
        // Sem arquivo na linha de comando, abre na tela inicial (modelos e recentes), como o FeatherSheet;
        // com cópia para recuperar, abre no editor, onde está o aviso.
        app.inicio.tela_cheia = inicial.is_none() && app.recuperaveis.is_empty() && std::env::var_os("FEATHERDOCS_CAPTURAR").is_none();
        let boas_vindas = app.janela_de_boas_vindas();
        if boas_vindas.is_none() { app.talvez_perguntar_opiniao(); }
        let janela = match boas_vindas {
            Some(aux) => {
                let abrir = app.alternar_aux(aux);
                // A principal aparece depois e ficava por cima, escondendo as boas-vindas.
                let frente = app.janelas.id(aux).map_or_else(Task::none, |id| feather_ui::novidades::trazer_para_frente(id, Msg::TrazerParaFrente));
                Task::batch([janela, abrir, frente])
            }
            None => janela,
        };
        // O dicionário (um segundo ou dois) carrega fora da tela; o sublinhado aparece quando ele chega.
        let dicionario = Task::perform(
            async {
                tokio::task::spawn_blocking(|| {
                    // Sem os sinônimos o menu só não os mostra: a falha deles não impede a ortografia.
                    let _ = crate::sinonimos::carregar();
                    crate::ortografia::carregar_todos()
                })
                    .await
                    .map_err(|e| e.to_string())?
            },
            Msg::CorretorPronto,
        );
        // Montar a primeira página de todos os modelos leva mais de um segundo: a janela não espera.
        let miniaturas = Task::perform(async { tokio::task::spawn_blocking(crate::inicio::montar_miniaturas).await.unwrap_or_default() }, Msg::MiniaturasProntas);
        let janela = Task::batch([janela, miniaturas, dicionario]);
        let tarefas = if let Some(p) = inicial {
            Task::batch([
                janela,
                Task::perform(
                    async move { Self::carregar_em_background(p).await.map(Some) },
                    Msg::Aberto,
                ),
            ])
        } else {
            janela
        };
        (app, tarefas)
    }

    /// Carregamento fora da thread da interface, inclusive abertura via CLI.
    async fn carregar_em_background(p: PathBuf) -> Result<(PathBuf, Documento), String> {
        tokio::task::spawn_blocking(move || arquivos::ler(&p).map(|doc| (p, doc)))
            .await
            .map_err(|e| trf("Falha ao processar documento: {}", &[&e]))?
    }
    /// Grava a cópia de recuperação fora da tela, se o documento mudou desde a última e já passou
    /// o intervalo; sem mudanças pendentes, apaga a que houver.
    fn copiar_para_recuperacao(&mut self) -> Task<Msg> {
        if !self.sessao.sujo() || !self.config.recuperacao {
            self.apagar_recuperacao();
            return Task::none();
        }
        let versao = self.sessao.versao();
        let intervalo = std::time::Duration::from_secs(self.config.intervalo_recuperacao.clamp(5, 600));
        if versao == self.recuperacao_versao || self.recuperacao_quando.is_some_and(|t| t.elapsed() < intervalo) {
            return Task::none();
        }
        let Some(pasta) = crate::recuperacao::pasta() else { return Task::none() };
        (self.recuperacao_versao, self.recuperacao_quando) = (versao, Some(Instant::now()));
        let (doc, nome, original) = (self.sessao.documento().clone(), self.recuperacao_nome.clone(), self.caminho.clone());
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let bytes = featherdocs_io::fdoz::gravar(&doc)?;
                    crate::recuperacao::gravar(&pasta, &nome, &bytes, original.as_deref()).map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())?
            },
            Msg::RecuperacaoGravada,
        )
    }
    fn apagar_recuperacao(&mut self) {
        if self.recuperacao_versao != 0 {
            if let Some(pasta) = crate::recuperacao::pasta() {
                crate::recuperacao::apagar(&pasta, &self.recuperacao_nome);
            }
        }
        (self.recuperacao_versao, self.recuperacao_quando) = (0, None);
    }
    /// Escolhe a planilha e gera as cartas fora da tela. O documento de agora precisa estar salvo:
    /// as cartas ficam no lugar dele, sem arquivo, e o modelo continua no disco.
    fn mala_direta(&mut self) -> Task<Msg> {
        if self.sessao.sujo() {
            self.status = tr("Salve o documento modelo antes de gerar as cartas.").into();
            return Task::none();
        }
        self.ocupado = true;
        let modelo = self.sessao.documento().clone();
        Task::perform(
            async move {
                let Some(f) = dialogo_de_arquivo().add_filter(tr("Planilha (.csv)"), &["csv"]).pick_file().await else { return Ok(None) };
                let p = f.path().to_path_buf();
                tokio::task::spawn_blocking(move || {
                    let bytes = featherdocs_io::arquivo::ler(&p).map_err(|e| e.to_string())?;
                    let texto = String::from_utf8(bytes).map_err(|_| tr("A planilha não está em UTF-8. Salve o .csv como UTF-8 e tente de novo.").to_string())?;
                    featherdocs_core::mala_direta::gerar(&modelo, &featherdocs_io::csv::ler(&texto)).map(Some)
                })
                .await
                .map_err(|e| e.to_string())?
            },
            Msg::MalaDiretaGerada,
        )
    }
    fn mala_direta_pronta(&mut self, doc: Documento) {
        let cartas = doc.blocos.iter().filter(|b| matches!(b.conteudo, featherdocs_core::modelo::Conteudo::QuebraDePagina)).count() + 1;
        self.sessao = Sessao::com_documento(doc);
        self.quadros.clear();
        self.caminho = None;
        self.origem = None;
        self.sessao.marcar_nao_gravado();
        self.status = trf("{} cartas geradas: salve com outro nome ou exporte em PDF.", &[&cartas]);
    }
    /// A meta de palavras do documento aberto, se tem uma.
    fn meta_palavras(&self) -> Option<u32> {
        match &self.caminho {
            Some(p) => self.config.metas_de_palavras.get(p.to_string_lossy().as_ref()).copied(),
            None => self.meta_sem_arquivo,
        }
    }
    /// Guarda a seleção como autotexto `nome` (o mesmo nome substitui).
    fn autotexto_guardar(&mut self, nome: &str) -> Result<(), String> {
        if nome.is_empty() {
            return Err(tr("Dê um nome ao autotexto.").into());
        }
        let trecho = self.sessao.trecho_da_selecao();
        if trecho.is_empty() {
            return Err(tr("Selecione o texto que vai virar autotexto.").into());
        }
        // As preferências são um JSON lido a cada abertura: uma foto grande o deixaria pesado.
        if serde_json::to_vec(&trecho).map_or(usize::MAX, |b| b.len()) > 1 << 20 {
            return Err(tr("O trecho é grande demais para autotexto (passa de 1 MB, quase sempre por causa de imagens).").into());
        }
        self.config.mudar_autotextos(|a| a.insert(nome.to_string(), trecho));
        Ok(())
    }
    /// A meta de caracteres (com espaços) do documento aberto, se tem uma.
    fn meta_caracteres(&self) -> Option<u32> {
        match &self.caminho {
            Some(p) => self.config.metas_de_caracteres.get(p.to_string_lossy().as_ref()).copied(),
            None => self.meta_car_sem_arquivo,
        }
    }
    /// Define as metas pelo texto do formulário; vazio ou 0 tira.
    fn meta_definir(&mut self, palavras: &str, caracteres: &str) -> Result<(), String> {
        let ler = |campo: &str| -> Result<Option<u32>, String> {
            let limpo: String = campo.chars().filter(|c| !matches!(c, '.' | ' ')).collect();
            Ok(if limpo.is_empty() { None } else { Some(limpo.parse::<u32>().map_err(|_| tr("Use um número inteiro de palavras (ex.: 3000).").to_string())?) }.filter(|&m| m > 0))
        };
        let (meta, meta_car) = (ler(palavras)?, ler(caracteres)?);
        match self.caminho.clone() {
            Some(p) => {
                let chave = p.to_string_lossy().into_owned();
                for (mapa, valor) in [(&mut self.config.metas_de_palavras, meta), (&mut self.config.metas_de_caracteres, meta_car)] {
                    match valor {
                        Some(m) => mapa.insert(chave.clone(), m),
                        None => mapa.remove(&chave),
                    };
                }
                self.config.gravar();
            }
            None => (self.meta_sem_arquivo, self.meta_car_sem_arquivo) = (meta, meta_car),
        }
        Ok(())
    }
    /// O aviso de documento recuperável, no alto do editor.
    fn view_recuperacao(&self) -> Option<Element<'_, Msg>> {
        let c = self.recuperaveis.first()?;
        let nome = c.original.as_ref().and_then(|p| p.file_name()).map_or_else(|| tr("Documento sem título").to_string(), |n| n.to_string_lossy().into_owned());
        let texto = if self.recuperaveis.len() > 1 {
            trf("O FeatherDocs não fechou direito. Há {} cópias não salvas; a mais nova é «{}».", &[&self.recuperaveis.len().to_string(), &nome])
        } else {
            trf("O FeatherDocs não fechou direito. Há uma cópia não salva de «{}».", &[&nome])
        };
        Some(container(row![
            icone("alert-triangle", 16.),
            text(texto).size(13),
            horizontal_space(),
            button(text(tr("Recuperar"))).on_press(Msg::Recuperar).style(estilo_botao_primario),
            button(text(tr("Descartar"))).on_press(Msg::DescartarRecuperacao).style(estilo_botao_secundario),
        ].spacing(10).align(Align::Center)).padding([8, 12]).width(Length::FILL).style(|_| Style::default().background(COR_AZUL_FUNDO())).into())
    }
    /// A imagem do gráfico aberto na janela de dados, do cache das páginas.
    fn previa_grafico(&self) -> Option<&pelicano::Image> {
        let id = self.grafico.as_ref()?.bloco;
        match &self.sessao.documento().blocos.iter().find(|b| b.id == id)?.conteudo {
            featherdocs_core::modelo::Conteudo::Imagem { origem, .. } => self.imagens.get(origem),
            _ => None,
        }
    }
    /// Põe o gráfico `id` na janela "Dados do gráfico" e a abre (se já está aberta, só troca).
    fn abrir_dados_grafico(&mut self, id: u64, dados: featherdocs_io::grafico_docs::DadosGrafico) -> Task<Msg> {
        self.grafico = Some(crate::dados_grafico::Edicao::nova(id, dados));
        if self.janelas.aberta(JanelaAux::DadosGrafico) { Task::none() } else { self.alternar_aux(JanelaAux::DadosGrafico) }
    }
    pub(crate) fn alternar_aux(&mut self, tipo: JanelaAux) -> Task<Msg> {
        let tamanho = match tipo {
            JanelaAux::Configuracoes => Size::new(900.0, 640.0),
            JanelaAux::Ajuda => Size::new(980.0, 700.0),
            JanelaAux::Monitor => Size::new(980.0, 640.0),
            JanelaAux::PrimeirosPassos | JanelaAux::Novidades => Size::new(1000.0, 680.0),
            JanelaAux::DadosGrafico => Size::new(1100.0, 660.0),
        };
        self.janelas.alternar(tipo, tamanho, self.config.barra_propria)
    }
    fn acoes_janela(id: window::Id) -> feather_ui::cromo::AcoesJanela<Msg> {
        feather_ui::cromo::AcoesJanela {
            arrastar: Msg::ArrastarJanela(id),
            minimizar: Msg::Minimizar(id),
            maximizar: Msg::AlternarMaximizar(id),
            fechar: Msg::Fechar(id),
        }
    }
    pub fn painel_revisao(&self) -> bool {
        self.painel_revisao
    }
    pub fn titulo(&self, janela: window::Id) -> String {
        match self.janelas.tipo(janela) {
            Some(JanelaAux::Configuracoes) => return tr("Configurações do FeatherDocs").into(),
            Some(JanelaAux::Ajuda) => return tr("Ajuda do FeatherDocs").into(),
            Some(JanelaAux::Monitor) => return tr("Monitor do FeatherDocs").into(),
            Some(JanelaAux::PrimeirosPassos) => return tr("Primeiros passos").into(),
            Some(JanelaAux::Novidades) => return tr("O que há de novo no FeatherDocs").into(),
            Some(JanelaAux::DadosGrafico) => return tr("Dados do gráfico").into(),
            None => {}
        }
        if self.inicio.tela_cheia {
            return "FeatherDocs".into();
        }
        let nome = self
            .caminho
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("sem_titulo").into());
        format!(
            "{}{} — FeatherDocs",
            if self.sessao.sujo() { "* " } else { "" },
            nome
        )
    }
    pub fn tema(&self, _janela: window::Id) -> pelicano::Theme {
        tema()
    }
    /// Só o cursor e a seleção mudaram: refaz a visão, sem redesenhar as páginas (o arrasto do mouse
    /// manda um evento por pixel; refazer todas as páginas a cada um travava a seleção).
    fn atualizar_cursor(&mut self) {
        self.refazer_visao();
        self.sincronizar_codigo();
    }
    /// As páginas como saem no papel (sem grade nem marcas de quebra), para o PDF.
    fn quadros_impressos(&self) -> Vec<Quadro> {
        // Uma página que falhe fica como na tela, para os links não apontarem para a página errada.
        (0..self.quadros.len()).map(|p| self.sessao.quadro_impresso(p).and_then(|b| Quadro::ler(&b)).unwrap_or_else(|_| self.quadros[p].clone())).collect()
    }

    fn atualizar(&mut self) {
        // A sessão é trocada a cada arquivo aberto: a preferência volta para a nova aqui.
        self.sessao.definir_autocorrecao(self.config.autocorrecao);
        // O que vem de fora do documento: a data de hoje (campo `data`, o `\today`) e o nome do arquivo.
        // Os rótulos que o motor escreve no documento: na língua dele quando é inglês ou espanhol (o
        // `babel` do LaTeX), senão na da interface (só repagina se mudarem).
        let idioma = self.sessao.documento().extras.documento.idioma.clone();
        let capitulos = self.sessao.documento().estilos.numeracao == featherdocs_core::modelo::Numeracao::Capitulo;
        let r = |pt: &'static str| rotulo_do_documento(&idioma, pt);
        let so_do_documento = |pt: &str| featherdocs_core::paginacao::rotulo_no_idioma(&idioma, pt).unwrap_or_default().to_string();
        let contexto = featherdocs_core::objetos::ContextoExterno {
            hoje: hoje_por_extenso(),
            arquivo: self.caminho.as_ref().and_then(|c| c.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            // Estes ficam em português fora do inglês e do espanhol do documento, como antes.
            notas: so_do_documento("Notas"),
            referencias: featherdocs_core::paginacao::rotulo_das_referencias(&idioma, capitulos).unwrap_or_default().to_string(),
            indice: so_do_documento("Índice"),
            ..Default::default()
        };
        self.sessao.contexto_definir(&contexto);
        self.sessao.rotulo_do_sumario_definir(&r("Sumário"));
        self.sessao.rotulo_do_capitulo_definir(&r("Capítulo"));
        self.sessao.rotulos_de_legenda_definir([r("Figura"), r("Tabela"), r("Equação")], [r("Lista de figuras"), r("Lista de tabelas")]);
        let total = self.sessao.total_de_paginas();
        // Só a página nova ou de tamanho trocado (o tamanho posiciona a rolagem) é feita aqui; das
        // outras, as perto da vista. Refazer todas a cada página a mais travava documento longo.
        // Cada página tem o papel da seção dela.
        self.quadros.truncate(total);
        self.versao_dos_quadros.truncate(self.quadros.len());
        for p in 0..total {
            let cfg = self.sessao.cfg_da_pagina(p);
            if self.quadros.get(p).is_some_and(|q| q.largura == cfg.largura && q.altura == cfg.altura) {
                continue;
            }
            // Pular esta e pôr a próxima no lugar dela trocaria as páginas: para aqui e a próxima atualização tenta de novo.
            let Some(q) = self.montar_quadro(p) else { break };
            let versao = self.sessao.versao();
            if p < self.quadros.len() {
                (self.quadros[p], self.versao_dos_quadros[p]) = (q, versao);
            } else {
                self.quadros.push(q);
                self.versao_dos_quadros.push(versao);
            }
        }
        self.refazer_visao();
        self.refazer_visiveis();
        self.sincronizar_codigo();
    }

    /// As páginas perto da vista (sempre ao menos uma).
    fn paginas_perto(&self) -> std::ops::RangeInclusive<usize> {
        // shortcut: a altura da vista é estimada (2000 px); com tela maior que isso, a página de baixo pode aparecer velha até a rolagem. Guardar o tamanho da janela se acontecer.
        const VISTA: f32 = 2000.;
        let (topo, fim) = (self.rolagem.y - VISTA, self.rolagem.y + 2. * VISTA);
        let (mut de, mut ate, mut y) = (None, 0, 24.);
        for (p, q) in self.quadros.iter().enumerate() {
            let altura = q.altura * self.config.zoom;
            if y + altura >= topo && y <= fim {
                de = de.or(Some(p));
                ate = p;
            }
            y += altura + 24.;
        }
        let ultima = self.sessao.total_de_paginas().saturating_sub(1);
        de.map_or(ultima..=ultima, |de| de.min(ultima)..=ate.min(ultima))
    }

    /// O cursor, a seleção, os achados e os erros de ortografia só das páginas perto da vista e da do
    /// cursor: conferir a ortografia do documento inteiro custava 190 ms por tecla em 300 páginas.
    fn refazer_visao(&mut self) {
        let perto = self.paginas_perto();
        let ultima = self.sessao.total_de_paginas().saturating_sub(1);
        self.visao = self.sessao.visao(*perto.start(), *perto.end());
        self.pagina_ativa = self.visao.cursor.map_or(self.pagina_ativa, |c| c.pagina).min(ultima);
        let p = self.pagina_ativa;
        if !perto.contains(&p) {
            self.visao.retangulos.extend(self.sessao.retangulos_da_selecao(p, p));
            self.visao.achados.extend(self.sessao.retangulos_dos_achados(p, p));
            self.visao.ortografia.extend(self.sessao.retangulos_da_ortografia(p, p));
        }
        self.paginas_da_visao = perto;
    }

    /// Refaz os quadros velhos das páginas que estão perto da vista (e o da página do cursor).
    fn refazer_visiveis(&mut self) {
        let versao = self.sessao.versao();
        let perto = self.paginas_perto();
        for p in 0..self.quadros.len() {
            if (perto.contains(&p) || p == self.pagina_ativa) && self.versao_dos_quadros[p] != versao {
                if let Some(q) = self.montar_quadro(p) {
                    self.quadros[p] = q;
                    self.versao_dos_quadros[p] = versao;
                }
            }
        }
    }

    /// Carrega as imagens que o quadro desenha e ainda não estão na memória.
    fn carregar_imagens(&mut self, q: &Quadro) {
        for o in &q.operacoes {
            if let Operacao::Imagem { origem, ajuste, .. } = o {
                let chave = crate::imagem_compartilhada::chave_da_imagem(origem, *ajuste);
                if !self.imagens.contains_key(&chave) {
                    if let Some(h) = crate::pagina::carregar_imagem_ajustada(origem, *ajuste) {
                        self.imagens.insert(chave, h);
                    }
                }
            }
        }
    }
    /// O quadro da página `p` lido do motor, com as imagens dele já carregadas.
    fn montar_quadro(&mut self, p: usize) -> Option<Quadro> {
        match self.sessao.quadro(p, u64::MAX).and_then(|b| Quadro::ler(&b)) {
            Ok(q) => {
                self.carregar_imagens(&q);
                Some(q)
            }
            Err(e) => {
                self.status = e;
                None
            }
        }
    }
    /// Os atalhos do aplicativo (arquivo, área de transferência, busca), já com a combinação de fábrica.
    fn atalho_do_app(&mut self, combo: &str) -> Option<Task<Msg>> {
        Some(match combo {
            "Escape" => self.update(Msg::Cancelar),
            "Ctrl+N" => self.comando(Comando::Novo),
            "Ctrl+O" => self.comando(Comando::Abrir),
            "Ctrl+Shift+S" => self.comando(Comando::SalvarComo),
            "Ctrl+S" => self.comando(Comando::Salvar),
            "Ctrl+P" => self.comando(Comando::Imprimir),
            "Ctrl+Shift+P" => self.comando(Comando::ExportarPdf),
            "Ctrl+C" => self.update(Msg::Atalho(Comando::Copiar)),
            "Ctrl+X" => self.update(Msg::Atalho(Comando::Recortar)),
            "Ctrl+V" => self.update(Msg::Atalho(Comando::Colar)),
            "Ctrl+Shift+V" => self.update(Msg::Atalho(Comando::ColarSemFormatacao)),
            "Ctrl+F" => self.comando(Comando::Buscar),
            "Ctrl+K" => self.update(Msg::FormAbrir(crate::dialogos::Tipo::Link)),
            "Ctrl+G" => self.update(Msg::FormAbrir(crate::dialogos::Tipo::IrParaPagina)),
            "Ctrl+," => self.comando(Comando::Menu),
            _ => return None,
        })
    }
    /// Guarda em que parágrafo o cursor está, para o arquivo reabrir ali.
    fn guardar_posicao(&mut self) {
        let Some(p) = self.caminho.as_ref().or(self.origem.as_ref()) else { return };
        let foco = self.sessao.cursor().foco.bloco;
        let Some(i) = self.sessao.documento().blocos.iter().position(|b| b.id == foco) else { return };
        let chave = p.to_string_lossy().into_owned();
        if self.config.posicoes.get(&chave) == Some(&i) {
            return;
        }
        self.config.posicoes.insert(chave, i);
        // Só os recentes guardam posição: a lista não cresce sem fim.
        let recentes: Vec<String> = self.config.recentes.iter().map(|r| r.to_string_lossy().into_owned()).collect();
        self.config.posicoes.retain(|k, _| recentes.contains(k));
        self.config.gravar();
    }
    fn carregar(&mut self, p: PathBuf, d: Documento) {
        self.avisos_docx = if self.config.avisos_docx && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx")) {
            featherdocs_io::docx::avisos(&std::fs::read(&p).unwrap_or_default(), &d)
        } else {
            Vec::new()
        };
        self.config.lembrar(&p);
        self.sessao = Sessao::com_documento(d);
        // A sessão nova recomeça a contagem de versões: os quadros da anterior não valem mais.
        self.quadros.clear();
        self.sessao.marcar_gravado();
        // O texto de um .tex/.md aberto aparece no painel de código como a pessoa o escreveu.
        let ext = p.extension().and_then(|s| s.to_str()).map(str::to_ascii_lowercase);
        let fonte = match ext.as_deref() {
            Some("tex") => Some(Fonte::Latex),
            Some("md") => Some(Fonte::Markdown),
            Some("zip") => Some(Fonte::Latex),
            _ => None,
        };
        // Do .zip, o texto é o do .tex principal de dentro. O LaTeX diz também o que não converteu.
        let lido = match ext.as_deref() {
            Some("zip") => std::fs::read(&p).ok().and_then(|b| featherdocs_io::latex::projeto::ler_zip(&b).ok()).map(|(l, t)| (t, l.avisos)),
            Some("tex") => std::fs::read_to_string(&p).ok().map(|t| {
                let avisos = featherdocs_io::latex::ler_na_pasta(&t, p.parent()).avisos;
                (t, avisos)
            }),
            _ => std::fs::read_to_string(&p).ok().map(|t| (t, Vec::new())),
        };
        let (texto, avisos) = lido.map_or((None, Vec::new()), |(t, a)| (Some(t), a));
        self.avisos_latex = avisos;
        self.fonte_original = fonte.zip(texto);
        self.arquivos_projeto = if fonte == Some(Fonte::Latex) { featherdocs_io::latex::projeto::arquivos_do_projeto(&p) } else { Vec::new() };
        self.projeto_caminho = (fonte == Some(Fonte::Latex)).then(|| p.clone());
        self.arquivo_visto = None;
        if let (Some(f), Some(painel)) = (fonte, self.codigo.as_mut()) {
            painel.fonte = f;
        }
        if let Some(painel) = self.codigo.as_mut() {
            painel.ultima_edicao = None;
            painel.versao = u64::MAX;
        }
        // Um documento importado é salvo como .fdoz, preservando o arquivo de origem.
        let volta = self.config.posicoes.get(p.to_string_lossy().as_ref()).copied();
        self.origem = Some(p.clone());
        self.caminho = (ext.as_deref() == Some("fdoz")).then_some(p);
        if let Some(id) = volta.and_then(|i| self.sessao.documento().blocos.get(i)).map(|b| b.id) {
            self.sessao.ir_para_bloco(id);
        }
        self.imagens.clear();
        self.efeito_imagem = None;
        self.foco_documento = true;
        self.busca = false;
        self.sessao.busca_limpar();
        self.status.clear();
        self.atualizar();
    }
    pub(crate) fn solicitar(&mut self, d: Destino) -> Task<Msg> {
        if self.ocupado {
            return Task::none();
        }
        if self.sessao.sujo() {
            self.pendente = Some(d);
            self.foco_documento = false;
            Task::none()
        } else {
            self.executar_destino(d)
        }
    }
    fn executar_destino(&mut self, d: Destino) -> Task<Msg> {
        self.guardar_posicao();
        self.conferencia = None;
        // Daqui o documento atual foi salvo ou descartado: a cópia de recuperação não serve mais.
        self.apagar_recuperacao();
        self.avisos_docx.clear();
        self.meta_sem_arquivo = None;
        self.meta_car_sem_arquivo = None;
        self.pendente = None;
        self.continuar_apos_salvar = false;
        match d {
            Destino::Novo => {
                self.inicio.tela_cheia = false;
                self.menu_aberto = false;
                let mut d = Documento::default();
                // O documento novo nasce na língua da interface: a ortografia e o `w:lang` do .docx seguem ela.
                if !crate::localidade::atual().starts_with("pt") {
                    d.extras.documento.idioma = crate::localidade::atual().to_string();
                }
                if self.config.papel_novo == "carta" {
                    d.pagina = featherdocs_core::modelo::ConfigPagina::carta();
                }
                self.sessao = Sessao::com_documento(d);
                self.quadros.clear();
                self.caminho = None;
                self.origem = None;
                self.fonte_original = None;
                if let Some(painel) = self.codigo.as_mut() {
                    painel.ultima_edicao = None;
                    painel.versao = u64::MAX;
                }
                self.imagens.clear();
                self.busca = false;
                self.foco_documento = true;
                self.status.clear();
                self.atualizar();
                Task::none()
            }
            Destino::Modelo(id) => {
                let Some(doc) = featherdocs_core::modelos::criar(id) else { return Task::none() };
                let t = self.executar_destino(Destino::Novo);
                self.sessao = Sessao::com_documento(doc);
                // A sessão nova começa na mesma versão da vazia: sem limpar, a página não é refeita.
                self.quadros.clear();
                self.atualizar();
                t
            }
            Destino::MeuModelo(p) => {
                let doc = match arquivos::ler(&p) {
                    Ok(d) => d,
                    Err(e) => {
                        self.status = e;
                        return Task::none();
                    }
                };
                let t = self.executar_destino(Destino::Novo);
                self.sessao = Sessao::com_documento(doc);
                self.quadros.clear();
                self.atualizar();
                t
            }
            Destino::Fechar(_id) => Task::window(WindowCmd::Exit),
            Destino::AbrirCaminho(p) => {
                self.ocupado = true;
                Task::perform(async move { Self::carregar_em_background(p).await.map(Some) }, Msg::Aberto)
            }
            Destino::Abrir => {
                self.ocupado = true;
                Task::perform(
                    async {
                        let p = dialogo_de_abrir()
                            .pick_file()
                            .await;
                        match p {
                            Some(p) => Self::carregar_em_background(p.path().to_path_buf())
                                .await
                                .map(Some),
                            None => Ok(None),
                        }
                    },
                    Msg::Aberto,
                )
            }
        }
    }
    fn salvar(&mut self, como: bool, exportar: bool) -> Task<Msg> {
        let p = if como || exportar { None } else { self.caminho.clone() };
        self.salvar_em(p, exportar, false)
    }
    /// Salva (ou exporta) em `p`, ou no arquivo que a pessoa escolher; `confirmado` = ela já viu
    /// o aviso do que o formato não leva.
    fn salvar_em(&mut self, p: Option<PathBuf>, exportar: bool, confirmado: bool) -> Task<Msg> {
        if self.ocupado {
            self.status = tr("Espere terminar o salvamento em andamento.").into();
            return Task::none();
        }
        self.ocupado = true;
        // A vertente do documento: o .tex/.md aberto é código; o resto é o documento da página.
        let vertente = self.vertente();
        let doc = self.sessao.documento().clone();
        let versao = self.sessao.versao();
        // O PDF sai das páginas já compostas (as mesmas da tela), não do documento.
        let quadros = if exportar { self.quadros_impressos() } else { Vec::new() };
        let (links, marcadores) = if exportar { (self.sessao.links_do_pdf(), self.sessao.marcadores_do_pdf()) } else { Default::default() };
        let opcoes_pdf = crate::pdf::OpcoesPdf::do_documento(&doc.meta.titulo, &doc.meta.autor);
        let origem = self.caminho.clone();
        let nome_versao = self.nome_versao.take();
        Task::perform(
            async move {
                let mut exportar = exportar;
                let p = if let Some(p) = p {
                    Some(p)
                } else {
                    let dialogo = dialogo_de_arquivo().set_file_name(if exportar {
                        "documento.docx"
                    } else {
                        "documento.fdoz"
                    });
                    // "Salvar como" lista todo formato gravável; o .fdoz vem primeiro.
                    let dialogo = if exportar {
                        dialogo
                            .add_filter("Word", &["docx"])
                            .add_filter("PDF", &["pdf"])
                    } else {
                        dialogo.add_filter("FeatherDocs", &["fdoz"]).add_filter("Word", &["docx"])
                    };
                    let dialogo = dialogo
                        .add_filter("Markdown", &["md"])
                        .add_filter("LaTeX", &["tex"])
                        .add_filter(tr("Projeto LaTeX (.zip)"), &["zip"]);
                    dialogo.save_file().await.map(|f| f.path().to_path_buf())
                };
                let Some(mut p) = p else {
                    return Ok(Ok(None));
                };
                if p.extension().is_none() {
                    p.set_extension(if exportar { "docx" } else { "fdoz" });
                    if p.exists() {
                        return Err(tr("O arquivo já existe. Selecione seu nome completo no diálogo para confirmar a substituição.").into());
                    }
                }
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                // Outro formato no "Salvar como" vira exportação: avisa o que se perde e o documento
                // continua sem .fdoz. O PDF sai das páginas compostas, só pelo Exportar.
                if !exportar && ext != "fdoz" && ext != "pdf" {
                    exportar = true;
                } else if !exportar && ext != "fdoz" {
                    return Err(tr("Para salvar o documento, escolha um arquivo .fdoz. Use Exportar para outros formatos.").into());
                }
                if exportar && !confirmado {
                    let perdas = featherdocs_io::conversao::perdas(&doc, vertente, &ext);
                    if !perdas.is_empty() {
                        return Ok(Err((p, perdas)));
                    }
                }
                // Serialização e escrita podem durar segundos; executar em worker.
                tokio::task::spawn_blocking(move || {
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("docx");
                    let (b, recomecou) = if ext.eq_ignore_ascii_case("pdf") {
                        (crate::pdf::gerar_com(&quadros, &opcoes_pdf, &links, &marcadores)?, false)
                    } else if ext.eq_ignore_ascii_case("fdoz") {
                        arquivos::com_historico_nomeado(arquivos::bytes(&doc, ext)?, origem.as_deref(), nome_versao.as_deref())?
                    } else {
                        (arquivos::bytes(&doc, ext)?, false)
                    };
                    arquivos::gravar(&p, &b)?;
                    Ok::<_, String>(Some((p, versao, exportar, recomecou)))
                })
                .await
                .map_err(|e| trf("Falha ao salvar documento: {}", &[&e]))?
                .map(Ok)
            },
            |r: Result<Result<Option<(PathBuf, u64, bool, bool)>, (PathBuf, Vec<&'static str>)>, String>| match r {
                Ok(Err((p, perdas))) => Msg::PerdasAoExportar(p, perdas),
                Ok(Ok(x)) => Msg::Gravado(Ok(x)),
                Err(e) => Msg::Gravado(Err(e)),
            },
        )
    }
    /// O aviso antes de exportar para um formato que não leva tudo, com a lista do que fica de fora.
    fn view_perdas<'a>(&'a self, p: Option<&'a std::path::Path>, perdas: &'a [&'static str]) -> Element<'a, Msg> {
        let nome = p.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        let mut lista = column![].spacing(6);
        for chave in perdas {
            lista = lista.push(row![icone("alert-triangle", 14.), text(tr(featherdocs_io::conversao::descricao(chave))).size(13)].spacing(8).align(Align::Center));
        }
        container(
            column![
                text(tr("Este formato não leva tudo do documento")).size(19),
                text(match &nome {
                    Some(nome) => trf("Ao exportar {}, isto fica de fora:", &[nome]),
                    None => tr("O código em Markdown não tem isto; o que for editado nele perde:").into(),
                })
                .size(13),
                lista,
                row![
                    button(text(tr(if nome.is_some() { "Exportar mesmo assim" } else { "Ver em Markdown mesmo assim" })))
                        .on_press(Msg::ExportarMesmoAssim)
                        .style(estilo_botao_primario),
                    button(text(tr("cancelar"))).on_press(Msg::FecharPerdas).style(estilo_botao_secundario),
                ]
                .spacing(10)
            ]
            .spacing(15),
        )
        .max_width(640. + 60.)
        .padding(30u16)
        .width(Length::FILL)
        .height(Length::FILL)
        .into()
    }
    /// Cada mensagem; o que mudou na barra de status vai também para o Console do F12.
    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        let antes = self.status.clone();
        // O editor do pelicano rola sozinho até o cursor (o do Iced ficava numa barra de rolagem de fora).
        let tarefa = self.update_interno(msg);
        if self.status != antes && !self.status.is_empty() {
            let nivel = feather_ui::monitor::Nivel::da_mensagem(&self.status);
            self.monitor.registrar(nivel, "FeatherDocs", &self.status.clone());
            return Task::batch([tarefa, self.monitor.acompanhar()]);
        }
        tarefa
    }
    /// O mesmo atalho de painel logo depois de abrir ou fechar um: ignora. No Windows a janela que
    /// ganha o foco com a tecla ainda apertada recebe de novo o aperto (sintético), e segurar
    /// repete; o F12 abria o monitor, o monitor recebia o F12 e fechava, e assim seguia piscando.
    fn painel_cedo(&mut self) -> bool {
        let agora = std::time::Instant::now();
        if self.painel_alternado.is_some_and(|t| agora.duration_since(t) < std::time::Duration::from_millis(500)) {
            return true;
        }
        self.painel_alternado = Some(agora);
        false
    }

    fn update_interno(&mut self, msg: Msg) -> Task<Msg> {
        if (self.ocupado || self.pendente.is_some())
            && matches!(
                msg,
                Msg::Clicar(..)
                    | Msg::Tecla(..)
                    | Msg::Colado(..)
                    | Msg::ColadoPuro(..)
                    | Msg::BotaoDireito(..)
                    | Msg::CtrlClique(..)
                    | Msg::Fonte(..)
                    | Msg::Tamanho(..)
                    | Msg::CorEscolhida(..)
                    | Msg::AbrirEfeitosImagem
                    | Msg::AplicarEfeitoImagem(..)
                    | Msg::IrBloco(..)
                    | Msg::Consulta(..)
                    | Msg::Substituicao(..)
                    | Msg::BuscaIr(..)
                    | Msg::Substituir(..)
            )
        {
            return Task::none();
        }
        match msg {
            Msg::Inicio(e) => return self.evento_inicio(e),
            Msg::EstruturaArrastar => self.arrastando_estrutura = true,
            Msg::EstruturaMover(x) if self.arrastando_estrutura => {
                // Encostar no canto fecha o painel; voltar (sem soltar) abre de novo.
                self.config.estrutura = x >= LARGURA_ESTRUTURA_SOME;
                if self.config.estrutura {
                    self.config.largura_estrutura = x.clamp(LARGURA_ESTRUTURA_MIN, (self.tamanho_principal.width * 0.5).max(LARGURA_ESTRUTURA_MIN));
                }
            }
            Msg::EstruturaMover(_) => {}
            Msg::EstruturaSoltar => {
                self.arrastando_estrutura = false;
                self.config.gravar();
            }
            Msg::BoasVindas(e) => return self.evento_boas_vindas(e),
            // Pela Configuração (Sobre): ela sai da frente, porque a opinião abre na janela principal.
            Msg::OpiniaoAbrir if self.janelas.aberta(JanelaAux::Configuracoes) => {
                self.abrir_opiniao();
                return self.janelas.fechar_tipo(JanelaAux::Configuracoes);
            }
            Msg::OpiniaoAbrir => self.abrir_opiniao(),
            Msg::Opiniao(m) => return self.evento_opiniao(m),
            Msg::TrazerParaFrente(id) => return feather_ui::novidades::focar(id),
            // O editor do pelicano já mudou o texto: marca o código como pendente (aplicado depois da pausa).
            // shortcut: o pelicano edita o `Content` direto; com o app ocupado a edição não é barrada (o
            // Iced descartava a ação), ela só espera e é aplicada depois. Barrar pede editor só leitura no pelicano.
            Msg::CodigoMudou => {
                self.foco_documento = false;
                if let Some(painel) = self.codigo.as_mut() {
                    painel.ultima_edicao = Some(Instant::now());
                }
                return Task::none();
            }
            Msg::CodigoFoco => {
                self.foco_documento = false;
                return Task::none();
            }
            Msg::CodigoCursor => return self.codigo_cursor(),
            Msg::JanelaRedimensionada(t) => {
                self.tamanho_principal = t;
                return Task::none();
            }
            Msg::CodigoPulso => {
                if !self.codigo.as_ref().is_some_and(|p| p.maduro(Instant::now())) {
                    return Task::none();
                }
                self.aplicar_codigo();
            }
            Msg::CapturarTela => return self.capturar_tela(),
            // Qualquer outra ação aplica antes o código que ainda esperava a pausa: a página
            // nunca é editada por cima de um código que vai substituí-la depois.
            _ => self.aplicar_codigo(),
        }
        let mut tarefa = Task::none();
        match msg {
            Msg::Comando(c) => {
                self.menu_faixa = None;
                return self.comando(c);
            }
            Msg::MenuFaixa(m) => {
                // O mesmo botão fecha o seletor de cor aberto.
                let m = m.filter(|m| !(matches!(m, faixa::MenuFaixa::Cor(_)) && self.menu_faixa == Some(*m)));
                if let Some(faixa::MenuFaixa::Cor(alvo)) = m {
                    use feather_ui::seletor_cor as sc;
                    let atual = crate::cor_ui::cor_de(self, alvo);
                    let rgba = if atual.is_empty() { [0, 0, 0, 255] } else { sc::rgba_de(&atual) };
                    self.cor_hsva = sc::rgba_para_hsva(rgba, self.cor_hsva[0]);
                    self.cor_hex = sc::hex_de(rgba);
                }
                self.menu_faixa = m;
                self.ponto_menu_faixa = self.ponteiro_faixa;
                return Task::none();
            }
            Msg::FecharAvisosDocx => self.avisos_docx.clear(),
            Msg::FiguraNoTexto(k) => {
                if let Err(e) = self.sessao.figura_colocar_no_texto(k) {
                    self.status = e;
                }
            }
            Msg::FixarImagem(id) => match self.sessao.imagem_fixar_na_pagina(id) {
                Ok(_) => self.status = tr("Imagem fixada na página: o texto em volta muda e ela fica no lugar.").into(),
                Err(e) => self.status = e,
            },
            Msg::RecuperacaoPulso => return self.copiar_para_recuperacao(),
            Msg::RecuperacaoGravada(r) => {
                match r {
                    Err(e) => self.status = trf("Não consegui gravar a cópia de recuperação: {}", &[&e]),
                    // Salvo enquanto a cópia era gravada: ela não serve mais.
                    // O `apagar_recuperacao` do salvamento já zerou a versão (e pularia o disco).
                    Ok(()) if !self.sessao.sujo() => {
                        if let Some(pasta) = crate::recuperacao::pasta() {
                            crate::recuperacao::apagar(&pasta, &self.recuperacao_nome);
                        }
                        (self.recuperacao_versao, self.recuperacao_quando) = (0, None);
                    }
                    Ok(()) => {}
                }
                return Task::none();
            }
            Msg::DescartarRecuperacao => {
                self.recuperaveis.drain(..).for_each(|c| crate::recuperacao::descartar(&c));
                return Task::none();
            }
            Msg::Recuperar => {
                if self.sessao.sujo() {
                    self.status = tr("Salve ou feche o documento atual antes de recuperar.").into();
                    return Task::none();
                }
                let Some(c) = self.recuperaveis.first().cloned() else { return Task::none() };
                match std::fs::read(&c.arquivo).map_err(|e| e.to_string()).and_then(|b| featherdocs_io::fdoz::ler(&b)) {
                    Ok(doc) => {
                        self.inicio.tela_cheia = false;
                        match c.original.clone() {
                            Some(p) => self.carregar(p, doc),
                            None => {
                                self.sessao = Sessao::com_documento(doc);
                                self.quadros.clear();
                                self.caminho = None;
                            }
                        }
                        self.sessao.marcar_nao_gravado();
                        self.recuperaveis.remove(0);
                        crate::recuperacao::descartar(&c);
                        self.status = tr("Documento recuperado: salve para guardá-lo.").into();
                    }
                    Err(e) => self.status = trf("Não consegui ler a cópia de recuperação: {}", &[&e]),
                }
            }
            Msg::TabelaNaPlanilha => {
                use featherdocs_core::modelo::Conteudo;
                let bloco = self.sessao.cursor().foco.bloco;
                let linhas: Option<Vec<Vec<String>>> = self.sessao.documento().blocos.iter().find(|b| b.id == bloco).and_then(|b| match &b.conteudo {
                    Conteudo::Tabela { linhas, .. } => Some(linhas.iter().map(|l| l.iter().map(|c| featherdocs_core::texto::plano(c)).collect()).collect()),
                    _ => None,
                });
                let Some(linhas) = linhas else { return Task::none() };
                let csv = featherdocs_io::csv::gravar(&linhas);
                self.status = tr("Abrindo no FeatherSheet…").to_owned();
                return Task::perform(
                    async move { tokio::task::spawn_blocking(move || crate::planilha_externa::abrir(&csv)).await.map_err(|e| e.to_string())? },
                    Msg::TabelaNaPlanilhaAberta,
                );
            }
            Msg::TabelaNaPlanilhaAberta(r) => {
                self.status = match r {
                    Ok(()) => tr("Tabela aberta no FeatherSheet (uma cópia: o documento não muda).").to_owned(),
                    Err(e) => e,
                };
            }
            Msg::EditarGrafico => {
                let id = self.sessao.cursor().foco.bloco;
                let dados = self.sessao.documento().blocos.iter().find(|b| b.id == id).and_then(|b| match &b.conteudo {
                    featherdocs_core::modelo::Conteudo::Imagem { origem, .. } => featherdocs_io::grafico_docs::dados_do_grafico(origem),
                    _ => None,
                });
                let Some(dados) = dados else {
                    self.status = tr("Este gráfico usa uma tabela do documento: mude a tabela e use Atualizar gráfico.").into();
                    return Task::none();
                };
                return self.abrir_dados_grafico(id, dados);
            }
            Msg::DadosGrafico(e) => {
                use crate::dados_grafico::Acao;
                let Some(ed) = self.grafico.as_mut() else { return Task::none() };
                match crate::dados_grafico::aplicar(ed, e) {
                    Acao::Redesenhar => ed.erro = featherdocs_io::grafico_docs::definir_dados(&mut self.sessao, ed.bloco, &ed.dados).err(),
                    Acao::Copiar(t) => return Task::write_clipboard(t),
                    Acao::LerClipboard => return Task::read_clipboard(|t| Msg::DadosGrafico(crate::dados_grafico::Evento::Colar(t))),
                    Acao::FocarBarra => return Task::focus(crate::dados_grafico::ID_BARRA),
                    Acao::Nada => return Task::none(),
                }
            }
            Msg::TabelaCanto(id, acao) => {
                let dim = self.sessao.documento().blocos.iter().find(|b| b.id == id)
                    .and_then(|b| featherdocs_core::alvo::dimensoes(&b.conteudo));
                if let Some((linhas, colunas)) = dim {
                    let (l, c) = if acao.starts_with("coluna") { (0, colunas - 1) } else { (linhas - 1, 0) };
                    self.sessao.ir_para_celula(id, l as u32, c as u32);
                    if let Err(e) = featherdocs_tabelas::docs_editar_estrutura(&mut self.sessao, acao) {
                        self.status = crate::localidade::tr_erro(&e);
                    }
                }
                self.foco_documento = true;
            }
            Msg::SeletorCor(evento) => {
                let Some(faixa::MenuFaixa::Cor(alvo)) = self.menu_faixa else { return Task::none() };
                if matches!(evento, feather_ui::seletor_cor::Evento::Fechar) {
                    self.menu_faixa = None;
                    return Task::none();
                }
                return match feather_ui::seletor_cor::aplicar(evento, &mut self.cor_hsva, &mut self.cor_hex) {
                    // O motor guarda `#rrggbb`: a transparência volta a opaca no seletor.
                    Some(cor) => {
                        let cor: String = cor.chars().take(7).collect();
                        self.cor_hsva[3] = 1.;
                        if !cor.is_empty() {
                            self.cor_hex = cor.clone();
                        }
                        self.update_interno(Msg::CorEscolhida(alvo, cor))
                    }
                    None => Task::none(),
                };
            }
            Msg::PonteiroFaixa(p) => {
                self.ponteiro_faixa = p;
                return Task::none();
            }
            Msg::Desenhar(e) => {
                self.evento_desenhar(e);
                return Task::none();
            }
            Msg::Tinta(pagina, e) => {
                self.evento_tinta(pagina, e);
            }
            Msg::GaleriaEstilos(passo) => {
                self.galeria_estilos = self.galeria_estilos.saturating_add_signed(passo as isize);
            }
            Msg::CodigoFechar => {
                self.codigo = None;
                self.foco_documento = true;
            }
            Msg::Atalho(c) => {
                if matches!(c, Comando::Copiar | Comando::Recortar | Comando::Colar | Comando::ColarSemFormatacao)
                    && !self.foco_documento
                {
                    return Task::none();
                }
                return self.comando(c);
            }
            Msg::Fechar(id) => {
                if Some(id) == self.janelas.principal {
                    return self.solicitar(Destino::Fechar(id));
                }
                self.janelas.retirar(id);
                return Task::window_of(id, WindowCmd::Close);
            }
            Msg::FecharAuxiliar(tipo) => return self.janelas.fechar_tipo(tipo),
            Msg::ArrastarJanela(id) => return feather_ui::janelas::arrastar_ou_maximizar(id, &mut self.ultimo_clique_barra),
            Msg::Minimizar(id) => return Task::window_of(id, WindowCmd::Minimize),
            Msg::Puxar(id, d) => return Task::window_of(id, WindowCmd::DragResize(d)),
            Msg::AlternarMaximizar(id) => return Task::window_of(id, WindowCmd::ToggleMaximize),
            Msg::AtalhoJanela(id, key, mods) => {
                // A planilha dos dados do gráfico fica com as teclas que nenhum campo pegou.
                if self.janelas.tipo(id) == Some(JanelaAux::DadosGrafico) && key != keyboard::Key::Named(keyboard::key::Named::Escape) {
                    return self.update(Msg::DadosGrafico(crate::dados_grafico::Evento::Tecla(key, mods)));
                }
                if let Some(tipo) = self.janelas.tipo(id) {
                    if let (JanelaAux::Configuracoes, Some(acao)) = (tipo, self.atalho_captura) {
                        if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                            self.atalho_captura = None;
                        } else if let Some(combo) = feather_ui::atalhos::combo_de(&key, mods) {
                            match crate::atalhos::valido(&self.config.atalhos, acao, &combo) {
                                Ok(()) => {
                                    self.config.atalhos.insert(acao.to_owned(), combo);
                                    self.config.gravar();
                                    self.atalho_captura = None;
                                    self.status = tr("Atalho atualizado").into();
                                }
                                Err(e) => self.status = tr(e).into(),
                            }
                        }
                        return Task::none();
                    }
                    // A Ajuda TS usava Ctrl+F para focalizar a pesquisa.
                    if tipo == JanelaAux::Ajuda && mods == keyboard::Modifiers::CONTROL
                        && matches!(&key, keyboard::Key::Character(c)
                            if c.as_str().eq_ignore_ascii_case("f")) {
                        return feather_ui::ajuda::focar_busca::<Msg>();
                    }
                    use feather_ui::atalhos::PainelGlobal;
                    let painel = match tipo {
                        JanelaAux::Ajuda => PainelGlobal::Ajuda,
                        JanelaAux::Monitor => PainelGlobal::Monitor,
                        JanelaAux::Configuracoes | JanelaAux::PrimeirosPassos | JanelaAux::Novidades | JanelaAux::DadosGrafico => PainelGlobal::Configuracoes,
                    };
                    if feather_ui::atalhos::fechar_painel(painel, &key, mods) {
                        // O Esc não é o atalho que repete ao trocar de janela: fecha sempre.
                        if key != keyboard::Key::Named(keyboard::key::Named::Escape) && self.painel_cedo() { return Task::none(); }
                        return self.janelas.fechar_tipo(tipo);
                    }
                    return Task::none();
                }
                // Com a opinião aberta, nenhum atalho age no documento por trás dela.
                if self.opiniao.is_some() {
                    if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                        return self.update(Msg::Opiniao(feather_ui::opiniao::Msg::Fechar));
                    }
                    return Task::none();
                }
                if let Some(acao) = feather_ui::atalhos::acao_global(&key, mods) {
                    use feather_ui::atalhos::AcaoGlobal;
                    if acao != AcaoGlobal::AlternarFaixa && self.painel_cedo() { return Task::none(); }
                    return match acao {
                        AcaoGlobal::Ajuda => self.comando(Comando::Ajuda),
                        AcaoGlobal::Monitor => self.comando(Comando::Monitor),
                        AcaoGlobal::AlternarFaixa => self.update(Msg::AlternarFaixa),
                    };
                }
                let (key, mods) = match crate::atalhos::traduzir(&self.config.atalhos, &key, mods) {
                    crate::atalhos::Traducao::Igual => (key, mods),
                    crate::atalhos::Traducao::Trocar(k, m) => (k, m),
                    crate::atalhos::Traducao::Engolir => return Task::none(),
                };
                let combo = feather_ui::atalhos::combo_de(&key, mods).unwrap_or_default();
                return match self.atalho_do_app(&combo) {
                    Some(t) => t,
                    // As do motor (negrito, títulos…) que chegaram aqui por um atalho trocado.
                    None if self.foco_documento && (mods.control() || mods.alt()) => self.update(Msg::TeclaPronta(key, mods, None)),
                    None => Task::none(),
                };
            }
            Msg::BarraPropria(valor) => {
                self.config.barra_propria = valor;
                self.config.gravar();
            }
            Msg::NumerosDeLinha(f, valor) => {
                self.config.numeros_de_linha[f] = valor;
                self.config.gravar();
            }
            Msg::TemaCodigo(f, i) => {
                self.config.tema_codigo[f] = i;
                self.config.gravar();
            }
            Msg::Lateral(v) => self.lateral = v,
            Msg::IrLinhaCodigo(n) => {
                self.arquivo_visto = None;
                if self.fonte_do_codigo() != Some(Fonte::Latex) {
                    self.alternar_codigo(Fonte::Latex);
                }
                if let Some(painel) = self.codigo.as_mut() {
                    painel.ir_a_linha(n.saturating_sub(1));
                    // A página vai junto, ao bloco daquela linha.
                    if let Some(id) = painel.bloco_da_linha(n.saturating_sub(1)) {
                        painel.bloco_marcado = Some(id);
                        self.sessao.ir_para_bloco(id);
                        tarefa = self.rolar_ao_cursor();
                    }
                }
            }
            Msg::AbrirArquivo(nome) => {
                if nome.to_ascii_lowercase().ends_with(".tex") {
                    self.arquivo_visto = None;
                    if self.fonte_do_codigo() != Some(Fonte::Latex) {
                        self.alternar_codigo(Fonte::Latex);
                    }
                } else {
                    let bytes = self.projeto_caminho.as_deref().and_then(|p| featherdocs_io::latex::projeto::ler_arquivo(p, &nome));
                    let imagem = ["png", "jpg", "jpeg", "gif", "webp", "svg"].iter().any(|x| nome.to_ascii_lowercase().ends_with(&format!(".{x}")));
                    let visto = match bytes {
                        None => Visto::Aviso(tr("Não consegui ler este arquivo do projeto.").into()),
                        Some(b) if imagem => crate::imagem_compartilhada::original_para_zoom(&b)
                            // shortcut: SVG/GIF vão pela prévia com tamanho suposto de 800×600; medir o SVG se precisar.
                            .or_else(|| crate::pagina::carregar_imagem(&featherdocs_io::latex::projeto::data_url_da_imagem(&nome, &b)).map(|h| (h, 800, 600)))
                            .map_or_else(|| Visto::Aviso(tr("Esta imagem não pode ser mostrada.").into()), |(h, w, a)| Visto::Imagem(h, w, a)),
                        Some(b) => match String::from_utf8(b) {
                            Ok(t) => Visto::Texto(t),
                            Err(_) => Visto::Aviso(tr("Arquivo binário: não há texto para mostrar.").into()),
                        },
                    };
                    self.arquivo_visto = Some((nome, visto));
                    self.zoom_arquivo = 1.;
                }
            }
            Msg::FecharArquivo => self.arquivo_visto = None,
            // 0 = ajustar ao painel; senão multiplica (1 = a imagem inteira cabendo no painel).
            Msg::ZoomArquivo(f) => self.zoom_arquivo = if f == 0. { 1. } else { (self.zoom_arquivo * f).clamp(0.1, 20.) },
            Msg::SalvarEContinuar => {
                self.continuar_apos_salvar = true;
                return self.salvar(false, false);
            }
            Msg::Descartar => {
                if let Some(d) = self.pendente.take() {
                    return self.executar_destino(d);
                }
            }
            Msg::Cancelar => {
                if self.sessao.pincel_cheio() {
                    self.sessao.pincel_cancelar();
                    self.status = tr("Pincel cancelado").into();
                }
                self.pendente = None;
                self.opcoes_pdf = None;
                self.menu_faixa = None;
                self.continuar_apos_salvar = false;
                self.menu_aberto = false;
                self.efeito_imagem = None;
                self.formulario = None;
                self.menu_contexto = None;
                self.busca = false;
                self.sessao.busca_limpar();
                self.foco_documento = true;
            }
            Msg::Aba(a) => self.aba = a,
            Msg::Escuro(b) => {
                self.config.tema_auto = false;
                self.config.escuro = b;
                definir_tema(b, self.config.acento);
                self.config.gravar();
            }
            Msg::TemaAuto => {
                self.config.tema_auto = true;
                definir_tema(tema_escuro(true, self.config.escuro), self.config.acento);
                self.config.gravar();
            }
            Msg::Acento(i) => {
                self.config.acento = i.min(ACENTOS.len() - 1);
                self.config.marca_personalizada = Some(true);
                definir_tema(tema_escuro(self.config.tema_auto, self.config.escuro), self.config.acento);
                feather_ui::marca::definir_marca(feather_ui::marca::Produto::FeatherDocs,true);
                self.config.gravar();
            }
            Msg::Idioma(codigo) => {
                self.config.idioma = codigo.to_string();
                crate::localidade::definir(codigo);
                self.config.gravar();
                return Task::none();
            }
            Msg::LogoPadrao => {
                self.config.marca_personalizada = Some(false);
                feather_ui::marca::definir_marca(feather_ui::marca::Produto::FeatherDocs,false);
                self.config.gravar();
            }
            Msg::ConfigSecao(s) => {
                self.config_secao = s.min(7);
                self.atalho_captura = None;
            }
            Msg::CapturarAtalho(id) => self.atalho_captura = Some(id),
            Msg::RestaurarAtalhos => {
                self.config.atalhos.clear();
                self.atalho_captura = None;
                self.config.gravar();
            }
            Msg::PapelNovo(p) => {
                self.config.papel_novo = p.into();
                self.config.gravar();
            }
            Msg::Recuperacao(v) => {
                self.config.recuperacao = v;
                self.config.gravar();
            }
            Msg::IntervaloRecuperacao(v) => {
                self.config.intervalo_recuperacao = v;
                self.config.gravar();
            }
            Msg::AvisosDocx(v) => {
                self.config.avisos_docx = v;
                self.config.gravar();
            }
            Msg::AjudaEvento(e) => self.ajuda_estado.atualizar(e, ajuda::modelo()),
            Msg::AlternarFaixa => {
                self.menu_faixa = None;
                self.config.faixa_recolhida = !self.config.faixa_recolhida;
                self.config.gravar();
            },
            Msg::Aberto(r) => {
                self.ocupado = false;
                match r {
                    Ok(Some((p, d))) => {
                        self.inicio.tela_cheia = false;
                        self.carregar(p, d);
                        tarefa = self.rolar_ao_cursor();
                    }
                    Ok(None) => {
                        self.status = tr("Abertura cancelada; documento preservado").into();
                    }
                    Err(e) => self.status = e,
                }
            }
            Msg::PerdasAoExportar(p, perdas) => {
                self.ocupado = false;
                self.perdas_exportar = Some((Some(p), perdas));
            }
            Msg::ExportarMesmoAssim => {
                match self.perdas_exportar.take() {
                    Some((Some(p), _)) => return self.salvar_em(Some(p), true, true),
                    Some((None, _)) => self.mostrar_codigo(Fonte::Markdown),
                    None => {}
                }
            }
            Msg::FecharPerdas => self.perdas_exportar = None,
            Msg::VersoesLidas(r) => self.versoes_lidas(r),
            Msg::CorretorPronto(r) => match r {
                Ok(()) => self.atualizar(),
                Err(e) => self.status = trf("Não consegui carregar o dicionário de ortografia: {}", &[&e]),
            },
            Msg::MiniaturasProntas(m) => {
                self.inicio.receber_miniaturas(m);
                return Task::none();
            }
            Msg::PontePulso => return self.ponte_atender(),
            Msg::OrtografiaTrocar(nova) => {
                self.sessao.ortografia_trocar(&nova);
                self.atualizar();
            }
            Msg::SinonimoTrocar(nova) => {
                self.sessao.trocar_palavra_no_cursor(&nova);
                self.atualizar();
            }
            Msg::OrtografiaAceitar(palavra) => {
                featherdocs_core::ortografia::aceitar(&palavra);
                self.config.palavras_aceitas.push(palavra.to_lowercase());
                self.config.gravar();
                self.atualizar();
            }
            Msg::MalaDiretaGerada(r) => {
                self.ocupado = false;
                match r {
                    Ok(Some(doc)) => self.mala_direta_pronta(doc),
                    Ok(None) => {}
                    Err(e) => self.status = tr(&e).to_string(),
                }
            }
            Msg::VersaoComparar(id) => return self.versao_pedir(id, false),
            Msg::VersaoRestaurar(id) => return self.versao_pedir(id, true),
            Msg::VersaoAberta(r) => self.versao_aberta(r),
            Msg::FecharVersoes => self.versoes = None,
            Msg::OpcoesPdf(o) => {
                self.opcoes_pdf = Some(o);
                self.marcar_previa();
            }
            Msg::ConfirmarPdf => {
                if let Some(o) = self.opcoes_pdf.take() {
                    return if o.imprimir { self.imprimir(o) } else { self.exportar_pdf(o) };
                }
            }
            Msg::Impresso(r) => {
                self.ocupado = false;
                self.status = match r {
                    Ok(nome) => trf("Enviado para a impressora {}.", &[&nome]),
                    Err(e) => trf("Não consegui imprimir: {}", &[&e]),
                };
            }
            Msg::Gravado(r) => {
                self.ocupado = false;
                match r {
                    Ok(Some((p, v, exportar, recomecou))) => {
                        let pdf = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
                        if !exportar {
                            self.apagar_recuperacao();
                            self.config.lembrar(&p);
                            // A meta do documento novo passa a ser a do arquivo.
                            if let Some(m) = self.meta_sem_arquivo.take() {
                                self.config.metas_de_palavras.insert(p.to_string_lossy().into_owned(), m);
                                self.config.gravar();
                            }
                            if let Some(m) = self.meta_car_sem_arquivo.take() {
                                self.config.metas_de_caracteres.insert(p.to_string_lossy().into_owned(), m);
                                self.config.gravar();
                            }
                            self.caminho = Some(p);
                            if self.sessao.versao() == v {
                                self.sessao.marcar_gravado();
                            }
                        }
                        self.status = tr(if recomecou { HISTORICO_RECOMECOU } else if exportar { "exportado" } else { "salvo" }).into();
                        if exportar && pdf {
                            if let Some(a) = crate::pdf::aviso(&self.quadros) {
                                self.status = a;
                            }
                        }
                        if self.continuar_apos_salvar && !self.sessao.sujo() {
                            if let Some(d) = self.pendente.take() {
                                return self.executar_destino(d);
                            }
                        }
                    }
                    Ok(None) => self.continuar_apos_salvar = false,
                    Err(e) => {
                        self.status = e;
                        self.continuar_apos_salvar = false;
                    }
                }
            }
            Msg::AbrirEfeitosImagem => {
                if self.efeito_imagem.is_some() {
                    self.efeito_imagem = None;
                } else {
                    let id = self.sessao.cursor().foco.bloco;
                    let origem = self.sessao.documento().blocos.iter()
                        .find(|b| b.id == id)
                        .and_then(|b| match &b.conteudo {
                            featherdocs_core::modelo::Conteudo::Imagem { origem, .. }
                                if origem.starts_with("data:image/png;base64,")
                                || origem.starts_with("data:image/jpeg;base64,") => Some(origem.clone()),
                            _ => None,
                        });
                    match origem {
                        Some(origem) => self.efeito_imagem = Some((id, origem, "original")),
                        None => self.status = tr("Selecione uma imagem PNG/JPEG embutida para editar.").into(),
                    }
                }
            }
            Msg::AplicarEfeitoImagem(chave) => {
                if let Some((id, origem, _)) = self.efeito_imagem.clone() {
                    let result = feather_image::EfeitoRapido::da_chave(chave)
                        .ok_or_else(|| tr("Efeito de imagem desconhecido.").to_string())
                        .and_then(|preset|
                            crate::imagem_compartilhada::aplicar_efeito_embutido(&origem, preset)
                        )
                        .and_then(|nova| self.sessao.imagem_origem_atualizar(id, &nova).map(|_| ()));
                    match result {
                        Ok(()) => {
                            self.imagens.clear();
                            self.efeito_imagem = Some((id, origem, chave));
                            self.status = trf("Efeito de imagem aplicado: {}", &[&chave]);
                        }
                        Err(erro) => self.status = erro,
                    }
                }
            }
            Msg::FecharEfeitosImagem => self.efeito_imagem = None,
            Msg::Imagem(r) => {
                self.ocupado = false;
                match r {
                    Ok(Some((origem, w, h, aviso))) => {
                        match self.sessao.inserir_imagem(&origem, w, h) {
                            Err(e) => self.status = e,
                            Ok(_) => self.status = aviso.unwrap_or_default(),
                        }
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Msg::ColadoImagem(r) => return self.colado_imagem(r),
            Msg::Clicar(p, x, y, true, 1) if self.figura.as_ref().is_some_and(|s| s.arrasto.is_some()) => {
                if let Some(a) = self.figura.as_mut().and_then(|s| s.arrasto.as_mut()) {
                    a.agora = (p, x, y);
                }
            }
            Msg::Clicar(p, x, y, true, 1) if self.solta.as_ref().is_some_and(|s| s.arrasto.is_some()) => {
                if let Some(a) = self.solta.as_mut().and_then(|s| s.arrasto.as_mut()) {
                    a.agora = (p, x, y);
                }
            }
            Msg::Clicar(p, x, y, shift, n) if !self.ocupado && self.pendente.is_none() => {
                self.foco_documento = true;
                self.arrastando = true;
                // Alças, figuras presas à página (as do timbre editando o cabeçalho) e imagens do texto.
                if !shift && n == 1 && self.clicar_figura(p, x, y) {
                    self.pagina_ativa = p;
                    return Task::none();
                }
                // Editando a faixa: clique nela move o cursor; fora dela, sai (e o clique segue normal).
                if let Some(f) = self.faixa_ativa() {
                    if f.pagina == p && self.sessao.faixa_no_ponto(p, y) == Some(f.rodape) {
                        self.arrastando = false;
                        let (campo, desl) = self.sessao.faixa_campo_no_ponto(p, f.rodape, x);
                        self.faixa = Some(EdicaoFaixa { campo, desl, ..f });
                        return Task::none();
                    }
                    if shift {
                        return Task::none();
                    }
                    self.faixa_sair();
                }
                // Clique numa imagem solta: seleciona (com a âncora à vista) e começa o arrasto.
                self.solta = None;
                let protegido = self.sessao.documento().extras.protegido;
                if let Some((id, r, _)) = self.sessao.imagens_soltas_na_pagina(p).into_iter().find(|(_, r, _)| !shift && n == 1 && !protegido && (r.x..=r.x + r.w).contains(&x) && (r.y..=r.y + r.h).contains(&y)) {
                    self.solta = Some(Solta { id, arrasto: Some(Arrasto { pega: (x - r.x, y - r.y), de: (p, x, y), agora: (p, x, y) }) });
                    self.pagina_ativa = p;
                    return Task::none();
                }
                let versao = self.sessao.versao();
                // A página manda: o cursor do código vai ao bloco clicado (em `atualizar`).
                if let Some(painel) = self.codigo.as_mut() {
                    painel.bloco_marcado = None;
                }
                // Duplo clique numa nota abre o texto dela para editar.
                if !shift && n == 2 {
                    if let Some(tipo) = self.nota_em(p, x, y) {
                        return self.update(Msg::FormAbrir(tipo));
                    }
                    // Duplo clique na margem de cima ou de baixo: edita o cabeçalho ou o rodapé ali mesmo, como
                    // no Word. O do Word em tabela ou vários parágrafos segue na janela.
                    if let Some(rodape) = self.sessao.faixa_no_ponto(p, y) {
                        self.sessao.clicar(p, x, y, false, 1);
                        self.arrastando = false;
                        if !self.sessao.faixa_editavel(p, rodape) {
                            let s = self.sessao.secao_do_cursor();
                            let tipo = if s.primeira_diferente && s.paginas.0 == p { crate::dialogos::Tipo::SecaoFaixasPrimeira } else { crate::dialogos::Tipo::SecaoFaixas };
                            return self.update(Msg::FormAbrir(tipo));
                        }
                        let (campo, desl) = self.sessao.faixa_campo_no_ponto(p, rodape, x);
                        self.sessao.faixa_editar(Some((p, rodape)));
                        self.faixa = Some(EdicaoFaixa { pagina: p, rodape, campo, desl });
                        self.status = tr(if rodape { "Editando o rodapé · Tab passa entre esquerda, centro e direita · Esc sai" } else { "Editando o cabeçalho · Tab passa entre esquerda, centro e direita · Esc sai" }).into();
                        self.pagina_ativa = p;
                        self.atualizar();
                        return Task::none();
                    }
                }
                // Clique simples na caixa de um item de tarefa marca/desmarca, sem mover o cursor.
                if shift || n != 1 || self.sessao.clicar_tarefa(p, x, y).is_none() {
                    self.sessao.clicar(p, x, y, shift, n);
                    if !shift && n == 1 {
                        self.clicar_campo();
                    }
                }
                // Duplo clique num gráfico abre os dados dele.
                if !shift && n == 2 && faixa::em_grafico(self) {
                    self.arrastando = false;
                    return self.update(Msg::EditarGrafico);
                }
                self.pagina_ativa = p;
                if shift && self.sessao.pincel_cheio() && !self.sessao.cursor().vazio() {
                    self.sessao.pincel_aplicar();
                    self.sessao.pincel_cancelar();
                    self.status = tr("Pincel aplicado à seleção").into();
                }
                if self.sessao.versao() == versao && self.quadros.len() == self.sessao.total_de_paginas() {
                    self.atualizar_cursor();
                    return Task::none();
                }
            }
            Msg::CampoEscolher(v) => {
                match self.sessao.controle_escolher(&v) {
                    Ok(_) => self.campo_aberto = None,
                    Err(e) => self.status = tr(&e).to_string(),
                }
                self.atualizar();
            }
            Msg::CampoTexto(v) => {
                if let Some((_, t)) = self.campo_aberto.as_mut() {
                    *t = v;
                }
            }
            Msg::CampoOk => {
                if let Some((c, t)) = self.campo_aberto.clone() {
                    let r = if c.tipo == featherdocs_core::controle::TipoDeControle::Data { self.sessao.controle_data(&t) } else { self.sessao.controle_escolher(&t) };
                    match r {
                        Ok(_) => self.campo_aberto = None,
                        Err(e) => self.status = e,
                    }
                    self.atualizar();
                }
            }
            Msg::CampoFechar => self.campo_aberto = None,
            Msg::MonitorEvento(e) => return self.monitor.atualizar(e),
            Msg::MonitorPulso => {
                self.monitor.amostrar();
                return Task::none();
            }
            Msg::Soltar => {
                self.arrastando = false;
                self.soltar_figura();
                if let Some((id, Some(a))) = self.solta.as_mut().map(|s| (s.id, s.arrasto.take())) {
                    let ((p0, x0, y0), (p, x, y)) = (a.de, a.agora);
                    if p != p0 || (x - x0).hypot(y - y0) > 3. {
                        if let Err(e) = self.sessao.imagem_solta_mover(id, p, x, y, y - a.pega.1) {
                            self.status = e;
                        }
                        self.atualizar();
                    }
                }
                return Task::none();
            }
            // Atalho trocado nas Configurações: vira o de fábrica, uma vez só.
            Msg::Tecla(k, m, t) => {
                if self.tecla_na_figura(&k) {
                    return Task::none();
                }
                return match crate::atalhos::traduzir(&self.config.atalhos, &k, m) {
                    crate::atalhos::Traducao::Igual => self.update(Msg::TeclaPronta(k, m, t)),
                    crate::atalhos::Traducao::Engolir => Task::none(),
                    crate::atalhos::Traducao::Trocar(k, m) => {
                        let combo = feather_ui::atalhos::combo_de(&k, m).unwrap_or_default();
                        self.atalho_do_app(&combo).unwrap_or_else(|| self.update(Msg::TeclaPronta(k, m, None)))
                    }
                };
            }
            Msg::TeclaPronta(k, m, t) if self.faixa_ativa().is_some() => {
                self.tecla_na_faixa(&k, m, t.as_deref());
            }
            Msg::TeclaPronta(k, m, t)
                if self.foco_documento && !self.ocupado && self.pendente.is_none() =>
            {
                // Modo desenho: Esc para de desenhar; Delete apaga os traços do laço.
                if self.tinta.ui.ativo && k == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    self.evento_desenhar(feather_ui::tinta::Evento::Parar);
                    return Task::none();
                }
                if matches!(k, keyboard::Key::Named(keyboard::key::Named::Delete | keyboard::key::Named::Backspace))
                    && self.apagar_selecao_tinta()
                {
                    return Task::none();
                }
                if m.control() && !m.shift() && matches!(&k, keyboard::Key::Character(c) if c.as_str().eq_ignore_ascii_case("z"))
                    && self.desfazer_tinta()
                {
                    return Task::none();
                }
                if self.sessao.pincel_cheio()
                    && k == keyboard::Key::Named(keyboard::key::Named::Escape)
                {
                    self.sessao.pincel_cancelar();
                    self.status = tr("Pincel cancelado").into();
                    return Task::none();
                }
                let nome = nome_tecla(&k);
                let antes = (self.sessao.versao(), *self.sessao.cursor());
                let r = self.sessao.tecla(&nome, m.control(), m.shift(), m.alt());
                if !r.tratada && (!m.control() || m.alt()) {
                    if let Some(t) = t.filter(|t| !t.chars().any(char::is_control)) {
                        self.sessao.inserir_texto(&t);
                    }
                }
                // Só segue o cursor se a tecla mexeu nele ou no texto: o Ctrl sozinho (do zoom com a
                // roda) levava a tela de volta ao cursor, que depois de abrir fica na primeira página.
                if antes != (self.sessao.versao(), *self.sessao.cursor()) {
                    tarefa = self.rolar_ao_cursor();
                }
            }
            Msg::Colado(Some(t)) if self.faixa_ativa().is_some() => {
                // A faixa tem uma linha: entra só a primeira do que veio.
                self.faixa_inserir(t.lines().next().unwrap_or(""));
            }
            Msg::Colado(Some(t)) if !self.ocupado && self.pendente.is_none() => {
                self.sessao.colar(&t);
            }
            Msg::Comparado(r) => {
                self.ocupado = false;
                match r {
                    Ok(Some((p, antigo))) => {
                        let rotulo = p.file_name().and_then(|n| n.to_str()).unwrap_or(tr("outro arquivo")).to_string();
                        self.sessao.comparar_com(&antigo, &rotulo);
                        self.painel_revisao = true;
                        self.status = trf("Diferenças em relação a {} marcadas como alterações", &[&rotulo]);
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Msg::ComentarioIr(id) => {
                self.sessao.comentario_ir(id);
                self.foco_documento = true;
                tarefa = self.rolar_ao_cursor();
            }
            Msg::ComentarioResolver(id, sim) => {
                if let Err(e) = self.sessao.comentario_mudar(id, None, None, Some(sim)) {
                    self.status = e;
                }
            }
            Msg::ComentarioExcluir(id) => {
                self.sessao.comentario_excluir(id);
            }
            // Rolar não muda o documento: nada de redesenhar as páginas a cada passo da roda.
            Msg::Rolou(v) => {
                self.rolagem = v;
                if self.paginas_perto() != self.paginas_da_visao {
                    self.refazer_visao();
                }
                self.refazer_visiveis();
                return Task::none();
            }
            Msg::BotaoDireito(p, x, y, abs) => {
                self.foco_documento = true;
                self.pagina_ativa = p;
                self.nota_contexto = self.nota_em(p, x, y);
                self.figura_contexto = self.sessao.figura_em(p, x, y);
                self.sessao.clicar_direito(p, x, y);
                self.contexto_ortografia = self.sessao.ortografia_no_cursor();
                self.contexto_sinonimos = if self.contexto_ortografia.is_some() {
                    None
                } else {
                    self.sessao.palavra_no_cursor().map(|p| (crate::sinonimos::de(&p), p)).filter(|(s, _)| !s.is_empty()).map(|(s, p)| (p, s))
                };
                // O pelicano já dá o ponto na janela (o Iced dava no conteúdo rolado e descontava a rolagem).
                self.menu_contexto = Some(abs);
            }
            Msg::FecharContexto => self.menu_contexto = None,
            Msg::AbrirLink => {
                if let Some(link) = self.sessao.link_no_cursor() {
                    self.seguir_link(&link);
                    tarefa = self.rolar_ao_cursor();
                }
            }
            Msg::DoMenu(m) => {
                self.menu_contexto = None;
                self.menu_faixa = None;
                return self.update(*m);
            }
            Msg::CtrlClique(p, x, y) => {
                self.foco_documento = true;
                self.pagina_ativa = p;
                // A linha do sumário leva ao título dela (como o link do `\ref`).
                if let Some(id) = self.sessao.alvo_do_sumario(p, y) {
                    self.sessao.ir_para_bloco(id);
                    return self.rolar_ao_cursor();
                }
                self.sessao.clicar(p, x, y, false, 1);
                if let Some(link) = self.sessao.link_no_cursor() {
                    self.seguir_link(&link);
                    // O link interno leva o cursor ao destino; a tela vai junto.
                    tarefa = self.rolar_ao_cursor();
                }
            }
            Msg::BibLido(r) => {
                self.ocupado = false;
                match r {
                    Ok(Some(t)) => {
                        let fontes = featherdocs_io::bib::ler(&t);
                        if fontes.is_empty() {
                            self.status = tr("Nenhuma referência reconhecida no .bib").into();
                        } else {
                            let (_, n) = self.sessao.fontes_importar(fontes);
                            self.status = trf("{} fonte(s) importada(s) do .bib", &[&n]);
                        }
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Msg::AbrirRecente(p) => {
                self.menu_aberto = false;
                return self.solicitar(Destino::AbrirCaminho(p));
            }
            Msg::FormAbrir(tipo) => {
                let mut f = crate::dialogos::Formulario::novo(tipo, &self.sessao);
                // As metas moram no app, não no documento: o formulário abre com as de agora.
                if tipo == crate::dialogos::Tipo::NovoAutotexto && self.sessao.trecho_da_selecao().is_empty() {
                    self.status = tr("Selecione o texto que vai virar autotexto.").into();
                    return Task::none();
                }
                let autotexto = matches!(tipo, crate::dialogos::Tipo::Autotexto | crate::dialogos::Tipo::NovoAutotexto);
                // shortcut: autotexto só no corpo; no cabeçalho/rodapé ele iria para o cursor do corpo.
                if autotexto && self.faixa_ativa().is_some() {
                    self.status = tr("O autotexto vale no corpo do documento: saia do cabeçalho ou do rodapé.").into();
                    return Task::none();
                }
                self.config.recarregar_autotextos();
                f.opcoes = self.config.autotextos.keys().cloned().collect();
                if tipo == crate::dialogos::Tipo::MetaDePalavras {
                    f.campos = vec![self.meta_palavras().map_or_else(String::new, |m| m.to_string()), self.meta_caracteres().map_or_else(String::new, |m| m.to_string())];
                }
                self.formulario = Some(f);
                self.foco_documento = false;
                return Task::focus("form0");
            }
            Msg::FormCampo(i, v) => {
                if let Some(c) = self.formulario.as_mut().and_then(|f| f.campos.get_mut(i)) {
                    *c = v;
                }
            }
            Msg::FormOk => {
                if let Some(campo) = self.formulario.as_ref().filter(|f| f.tipo == crate::dialogos::Tipo::IrParaPagina).map(|f| f.campos[0].clone()) {
                    match crate::dialogos::pagina_escolhida(&campo, self.quadros.len()) {
                        Ok(p) => {
                            self.formulario = None;
                            self.foco_documento = true;
                            // (0, 0) cai antes da margem: o motor acha a primeira linha da página.
                            self.sessao.clicar(p, 0., 0., false, 1);
                            self.pagina_ativa = p;
                            self.atualizar_cursor();
                            let y: f32 = self.quadros.iter().take(p).map(|q| q.altura * self.config.zoom + 24.).sum();
                            return Task::scroll_to("documento", Point::new(0., y));
                        }
                        Err(e) => self.status = e,
                    }
                    return Task::none();
                }
                if let Some(c) = self.formulario.as_ref().filter(|f| f.tipo == crate::dialogos::Tipo::MetaDePalavras).map(|f| f.campos.clone()) {
                    match self.meta_definir(&c[0], c.get(1).map_or("", String::as_str)) {
                        Ok(()) => {
                            self.formulario = None;
                            self.foco_documento = true;
                        }
                        Err(e) => self.status = e,
                    }
                    return Task::none();
                }
                if let Some(nome) = self.formulario.as_ref().filter(|f| f.tipo == crate::dialogos::Tipo::NovoAutotexto).map(|f| f.campos[0].trim().to_string()) {
                    match self.autotexto_guardar(&nome) {
                        Ok(()) => {
                            self.formulario = None;
                            self.foco_documento = true;
                            self.status = trf("Autotexto “{}” guardado: Inserir → Autotexto o põe em qualquer documento.", &[&nome]);
                        }
                        Err(e) => self.status = e,
                    }
                    return Task::none();
                }
                if let Some(nome) = self.formulario.as_ref().filter(|f| f.tipo == crate::dialogos::Tipo::Autotexto).map(|f| f.campos[0].trim().to_string()) {
                    // O nome exato antes: "Assinatura" e "assinatura" podem ser dois.
                    let achado = self.config.autotextos.get(&nome).cloned()
                        .or_else(|| self.config.autotextos.iter().find(|(n, _)| n.to_lowercase() == nome.to_lowercase()).map(|(_, t)| t.clone()));
                    match achado {
                        Some(trecho) => {
                            self.sessao.inserir_trecho(trecho);
                            self.formulario = None;
                            self.foco_documento = true;
                        }
                        None => self.status = trf("Não há autotexto chamado \"{}\".", &[&nome]),
                    }
                    return Task::none();
                }
                if let Some(f) = self.formulario.as_ref().filter(|f| f.tipo == crate::dialogos::Tipo::NomeDoModelo) {
                    let nome = f.campos[0].clone();
                    let r = crate::meus_modelos::pasta().ok_or_else(|| tr("Não achei a pasta de dados do usuário.").to_string())
                        .and_then(|pasta| crate::meus_modelos::gravar_em(&pasta, &nome, self.sessao.documento()));
                    match r {
                        Ok(p) => {
                            self.formulario = None;
                            self.foco_documento = true;
                            self.inicio.recarregar_meus();
                            self.status = trf("Modelo “{}” salvo: aparece na tela inicial, em Novo.", &[&crate::meus_modelos::nome(&p)]);
                        }
                        Err(e) => self.status = e,
                    }
                    return Task::none();
                }
                if let Some(f) = self.formulario.as_ref().filter(|f| f.tipo == crate::dialogos::Tipo::NomeDaVersao) {
                    self.nome_versao = Some(f.campos[0].trim().to_string()).filter(|n| !n.is_empty());
                    self.formulario = None;
                    self.foco_documento = true;
                    return self.salvar(false, false);
                }
                if let Some(f) = &self.formulario {
                    match f.aplicar(&mut self.sessao) {
                        Ok(recado) => {
                            self.status = recado;
                            self.formulario = None;
                            self.foco_documento = true;
                        }
                        // O diálogo fica aberto para a pessoa corrigir o campo.
                        Err(e) => self.status = tr(&e).to_string(),
                    }
                }
            }
            Msg::FormFechar => {
                self.formulario = None;
                self.foco_documento = true;
            }
            Msg::FormRemoverLink => {
                self.sessao.link_remover();
                self.formulario = None;
                self.foco_documento = true;
            }
            Msg::FormExcluirAutotexto => {
                if let Some(f) = self.formulario.as_mut() {
                    let nome = f.campos[0].trim().to_string();
                    if self.config.mudar_autotextos(|a| a.remove(&nome)).is_some() {
                        f.opcoes.retain(|n| *n != nome);
                        f.campos[0].clear();
                        self.status = trf("Autotexto “{}” excluído.", &[&nome]);
                    }
                }
            }
            Msg::FormEscolher(id) => {
                let modo = self.formulario.as_ref().map_or("texto".to_string(), |f| f.campos[0].clone());
                match self.sessao.referencia_inserir(id, &modo) {
                    Ok(_) => {
                        self.formulario = None;
                        self.foco_documento = true;
                    }
                    Err(e) => self.status = e,
                }
            }
            Msg::ColadoPuro(Some(t)) if !self.ocupado && self.pendente.is_none() => {
                self.sessao.colar_sem_formatacao(&t);
            }
            Msg::CorEscolhida(alvo, cor) => {
                let resultado = match alvo {
                    AlvoCor::Texto => self.sessao.cor_definir(&cor),
                    AlvoCor::Realce => self.sessao.realce_definir(&cor),
                    AlvoCor::Fundo => self.sessao.fundo_definir(&cor),
                    AlvoCor::Pagina => self.sessao.cor_pagina_definir(&cor),
                    AlvoCor::Celula => {
                        // `#rrggbb` → RGBA; vazio tira o sombreamento.
                        let fundo = u32::from_str_radix(cor.trim_start_matches('#'), 16).map_or(0, |c| (c << 8) | 0xff);
                        Ok(self.sessao.tabela_celulas_definir(|c| c.fundo = fundo))
                    }
                };
                if let Err(erro) = resultado {
                    self.status = erro;
                }
            }
            Msg::Fonte(f) if !self.ocupado => {
                if let Err(e) = self.sessao.fonte_definir(&f) {
                    self.status = e;
                }
            }
            Msg::Tamanho(t) if !self.ocupado => {
                if let Err(e) = self.sessao.tamanho_definir(t as f32) {
                    self.status = e;
                }
            }
            Msg::IrBloco(id) => {
                self.sessao.ir_para_bloco(id);
                self.foco_documento = true;
                tarefa = self.rolar_ao_cursor();
            }
            Msg::PreviaFolha(k) => {
                self.previa_folha = k;
                self.marcar_previa();
            }
            Msg::PendenciaIr(i) => {
                let Some(p) = self.conferencia.as_ref().and_then(|v| v.get(i)).cloned() else { return Task::none() };
                if self.sessao.pendencia_ir(&p) {
                    self.foco_documento = true;
                    tarefa = self.rolar_ao_cursor();
                } else if p.lugar.is_some() {
                    self.status = tr("Esse trecho mudou: clique em Conferir de novo.").into();
                }
            }
            Msg::TituloPegar(id) => {
                self.arrasto_titulo = Some(id);
                self.alvo_titulo = Some(Some(id));
            }
            Msg::TituloSobre(alvo) if self.arrasto_titulo.is_some() => self.alvo_titulo = Some(alvo),
            Msg::TituloFora(alvo) if self.alvo_titulo == Some(alvo) => self.alvo_titulo = None,
            Msg::TituloSoltar => {
                let (Some(id), Some(antes_de)) = (self.arrasto_titulo.take(), self.alvo_titulo.take()) else { return Task::none() };
                if antes_de != Some(id) {
                    self.sessao.mover_secao(id, antes_de);
                    self.atualizar();
                    self.sessao.ir_para_bloco(id);
                    tarefa = self.rolar_ao_cursor();
                }
            }
            Msg::BuscaOpcao(i) => {
                let o = &mut self.busca_opcoes;
                match i {
                    0 => o.maiusculas = !o.maiusculas,
                    1 => o.palavra = !o.palavra,
                    _ => o.regex = !o.regex,
                }
                return self.update(Msg::Consulta(self.consulta.clone()));
            }
            Msg::Consulta(s) => {
                self.consulta = s;
                self.foco_documento = false;
                let r = self.sessao.busca_definir(&self.consulta, self.busca_opcoes);
                self.busca_contagem = match (r.erro, r.total) {
                    (Some(e), _) => e,
                    (None, 0) if !self.consulta.is_empty() => tr("Nenhum resultado").into(),
                    (None, 0) => String::new(),
                    (None, t) => trf("{} de {}", &[&r.atual.to_string(), &t.to_string()]),
                };
                tarefa = self.rolar_ao_cursor();
            }
            Msg::AlternarSubstituir => self.substituir_visivel = !self.substituir_visivel,
            Msg::Substituicao(s) => {
                self.substituicao = s;
                self.foco_documento = false;
            }
            Msg::BuscaIr(d) => {
                let r = self.sessao.busca_ir(d);
                if r.total > 0 {
                    self.busca_contagem = trf("{} de {}", &[&r.atual.to_string(), &r.total.to_string()]);
                }
                tarefa = self.rolar_ao_cursor();
            }
            Msg::Substituir(tudo) => {
                if tudo {
                    self.sessao.substituir_tudo(&self.substituicao);
                } else {
                    self.sessao.substituir(&self.substituicao);
                }
            }
            _ => {}
        }
        self.atualizar();
        tarefa
    }
    fn comando(&mut self, c: Comando) -> Task<Msg> {
        if self.ocupado || self.pendente.is_some() {
            return Task::none();
        }
        let mut tarefa = Task::none();
        match c {
            Comando::Novo => return self.solicitar(Destino::Novo),
            Comando::Abrir => return self.solicitar(Destino::Abrir),
            Comando::Salvar => return self.salvar(false, false),
            Comando::SalvarComo => return self.salvar(true, false),
            Comando::Exportar => return self.salvar(true, true),
            Comando::ExportarPdf => {
                let meta = &self.sessao.documento().meta;
                self.menu_aberto = false;
                self.opcoes_pdf = Some(crate::pdf::OpcoesPdf::do_documento(&meta.titulo, &meta.autor));
            }
            Comando::Imprimir => {
                self.menu_aberto = false;
                let impressoras = crate::pdf::impressoras();
                let impressora = impressoras.first().cloned().unwrap_or_default();
                self.previa = self.quadros_impressos();
                self.previa_folha = 0;
                self.previa_marcada = None;
                for q in self.previa.clone() {
                    self.carregar_imagens(&q);
                }
                let meta = &self.sessao.documento().meta;
                self.opcoes_pdf = Some(crate::pdf::OpcoesPdf { imprimir: true, impressora, impressoras, ..crate::pdf::OpcoesPdf::do_documento(&meta.titulo, &meta.autor) });
            }
            Comando::Desfazer => {
                if !self.desfazer_tinta() {
                    self.sessao.desfazer();
                }
            }
            Comando::Refazer => {
                self.sessao.refazer();
            }
            Comando::Copiar => tarefa = Task::write_clipboard(self.sessao.copiar()),
            Comando::SelecionarTudo => self.sessao.selecionar_tudo(),
            Comando::Recortar => {
                let (t, _) = self.sessao.recortar();
                tarefa = Task::write_clipboard(t);
            }
            Comando::Colar => return self.colar(),
            Comando::ColarSemFormatacao => return Task::read_clipboard(Msg::ColadoPuro),
            Comando::NumeroPagina(modelo, onde) => {
                if let Err(e) = self.sessao.numero_de_pagina(modelo, onde) {
                    self.status = e;
                }
            }
            Comando::Formulario(tipo) => return self.update(Msg::FormAbrir(tipo)),
            Comando::ImportarBib => {
                self.ocupado = true;
                return Task::perform(
                    async {
                        let Some(p) = dialogo_de_arquivo().add_filter("BibTeX", &["bib"]).pick_file().await else {
                            return Ok(None);
                        };
                        std::fs::read_to_string(p.path()).map(Some).map_err(|e| trf("Não consegui ler o .bib: {}", &[&e]))
                    },
                    Msg::BibLido,
                );
            }
            Comando::Bibliografia(todas) => {
                self.sessao.bibliografia_inserir(todas);
            }
            Comando::EstiloCitacao(nome) => {
                if let Err(e) = self.sessao.estilo_citacao_definir(nome) {
                    self.status = e;
                }
            }
            Comando::NumeroRemover => {
                self.sessao.numero_remover();
            }
            Comando::Legenda(tipo) => {
                if let Err(e) = self.sessao.legenda_inserir(tipo) {
                    self.status = e;
                }
            }
            Comando::IndiceInserir => {
                self.sessao.indice_inserir();
            }
            Comando::ListaDe(n) => {
                self.sessao.lista_inserir(n);
            }
            Comando::SumarioRemover => {
                self.sessao.remover_sumario();
            }
            Comando::SumarioNiveis(n) => {
                self.sessao.sumario_configurar(n, true, true);
            }
            Comando::ReferenciasAtualizar => {
                self.sessao.referencias_atualizar();
            }
            Comando::Margens(cm) => {
                let [e, d, s, i] = cm.map(|v| v * 72.0 / 2.54);
                if let Err(erro) = self.sessao.margens_definir(e, d, s, i) {
                    self.status = erro;
                }
            }
            Comando::NumerarLinhas(nome) => {
                if let Err(e) = self.sessao.numerar_linhas_definir(nome) {
                    self.status = e;
                }
            }
            Comando::PrimeiraDiferente => {
                let sim = !self.sessao.documento().extras.primeira_diferente;
                self.sessao.primeira_diferente_definir(sim);
            }
            Comando::MarcaDagua(t) => {
                if let Err(e) = self.sessao.marca_dagua_definir(t, "") {
                    self.status = e;
                }
            }
            Comando::Colunas(n) => {
                self.sessao.colunas_definir(n);
            }
            Comando::Vertical(nome) => {
                if let Err(e) = self.sessao.vertical_definir(nome) {
                    self.status = e;
                }
            }
            Comando::Proteger => {
                let sim = !self.sessao.documento().extras.protegido;
                self.sessao.proteger(sim);
                self.status = tr(if sim { "Documento protegido: só leitura e comentários" } else { "Proteção retirada" }).into();
            }
            Comando::Posicao(p) => {
                self.sessao.posicao_alternar(p);
            }
            Comando::TamanhoPasso(d) => {
                self.sessao.tamanho_passo(d);
            }
            Comando::LimparFormatacao => {
                self.sessao.limpar_formatacao();
            }
            Comando::Recuar(d) => {
                self.sessao.recuar(d);
            }
            Comando::ListaReiniciar => {
                self.sessao.lista_reiniciar();
            }
            Comando::Borda(lados) => {
                self.sessao.borda_definir(lados);
            }
            Comando::Maiusculas(modo) => {
                if let Err(e) = self.sessao.maiusculas(modo) {
                    self.status = e;
                }
            }
            Comando::Ordenar(decrescente) => {
                if let Err(e) = self.sessao.ordenar_paragrafos(decrescente) {
                    self.status = tr(&e).to_string();
                }
            }
            Comando::Lista(nome) => {
                if let Err(e) = self.sessao.lista_estilo(nome) {
                    self.status = e;
                }
            }
            Comando::Entrelinha(fator) => {
                if let Err(e) = self.sessao.entrelinha_definir(fator) {
                    self.status = e;
                }
            }
            Comando::Espaco(antes, pt) => {
                let f = &self.visao.formato;
                let (a, d) = if antes { (pt, f.depois) } else { (f.antes, pt) };
                if let Err(e) = self.sessao.espaco_definir(Some(a), Some(d)) {
                    self.status = e;
                }
            }
            Comando::Pincel => {
                if self.sessao.pincel_cheio() {
                    if !self.sessao.cursor().vazio() {
                        self.sessao.pincel_aplicar();
                        self.status = tr("Pincel aplicado à seleção").into();
                    } else {
                        self.status = tr("Pincel cancelado").into();
                    }
                    self.sessao.pincel_cancelar();
                } else {
                    self.sessao.pincel_copiar();
                    self.status = tr("Pincel ativo: selecione o destino com Shift+clique; Esc cancela.").into();
                }
            }
            Comando::Formato(bit) => {
                self.sessao.formatar(bit);
            }
            Comando::EstiloAtualizar | Comando::EstiloExcluir => {
                let id = self.sessao.estilo_com_nome_no_cursor();
                let nome = self.sessao.documento().estilos.pegar(id).map(|e| e.nome.clone());
                let r = match (nome, &c) {
                    (None, _) => Err(tr("O cursor não está num parágrafo com estilo com nome.").to_string()),
                    (Some(nome), Comando::EstiloAtualizar) => self.sessao
                        .estilo_modificar(id, crate::dialogos::estilo_do_cursor(&self.sessao, &nome)).map(|_| ()),
                    _ => self.sessao.estilo_excluir(id).map(|_| ()),
                };
                if let Err(e) = r {
                    self.status = e;
                }
            }
            Comando::EstiloNome(id) => {
                if let Err(e) = self.sessao.estilo_aplicar(id) {
                    self.status = e;
                }
            }
            Comando::Estilo(s) => {
                self.sessao.paragrafo_estilo(s);
            }
            Comando::Alinhar(s) => {
                if let Err(e) = self.sessao.alinhar(s) {
                    self.status = e;
                }
            }
            Comando::TabelaTam(l, c) => {
                if let Err(e) = self.sessao.inserir_tabela(l, c) {
                    self.status = e;
                }
            }
            Comando::Tabela => {
                if let Err(e) = self.sessao.inserir_tabela(3, 3) {
                    self.status = e;
                }
            }
            Comando::Grafico(tipo) => {
                // Na tabela, o gráfico lê os dados dela; fora, nasce com os de exemplo e a janela
                // de dados abre para trocá-los (como no Word).
                if self.visao.formato.tabela.is_some() {
                    if let Err(e) = featherdocs_io::grafico_docs::inserir_da_tabela(&mut self.sessao, tipo) {
                        self.status = e;
                    }
                } else {
                    let dados = featherdocs_io::grafico_docs::DadosGrafico::exemplo(tipo);
                    match featherdocs_io::grafico_docs::inserir_com_dados(&mut self.sessao, &dados) {
                        Ok(id) => tarefa = self.abrir_dados_grafico(id, dados),
                        Err(e) => self.status = e,
                    }
                }
            }
            Comando::AtualizarGrafico => {
                if let Err(e) = featherdocs_io::grafico_docs::atualizar_no_cursor(
                    &mut self.sessao,
                ) {
                    self.status = e;
                }
            }
            Comando::TabelaEstrutura(acao) => {
                if let Err(erro) = featherdocs_tabelas::docs_editar_estrutura(
                    &mut self.sessao, acao,
                ) {
                    self.status = crate::localidade::tr_erro(&erro);
                }
            }
            Comando::TabelaMesclar => {
                if let Err(erro) = featherdocs_tabelas::docs_mesclar_celulas(&mut self.sessao) {
                    self.status = crate::localidade::tr_erro(&erro);
                }
            }
            Comando::TabelaDesmesclar => {
                if let Err(erro) = featherdocs_tabelas::docs_desmesclar_celulas(&mut self.sessao) {
                    self.status = crate::localidade::tr_erro(&erro);
                }
            }
            // Cabeçalho e exclusão continuam no Docs: são atributos do documento
            // e não dimensões/estilos genéricos do motor Tables.
            Comando::SecaoOrientacao(paisagem) => {
                self.sessao.secao_orientacao_definir(paisagem);
            }
            Comando::SecaoIgualAnterior => {
                self.sessao.secao_igual_a_anterior();
            }
            Comando::SecaoPrimeiraDiferente => {
                self.sessao.secao_primeira_diferente_alternar();
            }
            Comando::TabelaEstilo(n) => {
                self.sessao.tabela_estilo_aplicar(n);
            }
            Comando::TabelaLimparFormatacao => {
                self.sessao.tabela_formatacao_limpar();
            }
            Comando::TabelaCopiarPlanilha => {
                if let Some(t) = self.sessao.tabela_como_planilha() {
                    self.status = tr("Tabela copiada: cole no FeatherSheet ou no Excel.").to_string();
                    tarefa = Task::write_clipboard(t);
                }
            }
            Comando::TabelaCabecalho => {
                if self.visao.formato.tabela.is_some() {
                    self.sessao.tabela_cabecalho();
                }
            }
            Comando::TabelaExcluir => {
                if let Err(erro) = self.sessao.tabela_excluir("tabela") {
                    self.status = crate::localidade::tr_erro(&erro);
                }
            }
            Comando::TabelaBordas(qual) => {
                if let Err(erro) = self.sessao.tabela_bordas_definir(qual) {
                    self.status = crate::localidade::tr_erro(&erro);
                }
            }
            Comando::TabelaAlinhar(i) => {
                use featherdocs_core::modelo::Alinhamento;
                let a = [Alinhamento::Esquerda, Alinhamento::Centro, Alinhamento::Direita][usize::from(i.min(2))];
                self.sessao.tabela_celulas_definir(|c| c.alinhamento = a);
            }
            Comando::TabelaVertical(i) => {
                self.sessao.tabela_celulas_definir(|c| c.vertical = i.min(2));
            }
            Comando::Imagem => {
                self.ocupado = true;
                return Task::perform(
                    async {
                        let Some(p) = dialogo_de_arquivo()
                            .add_filter("Imagens", &["png", "jpg", "jpeg"])
                            .pick_file()
                            .await
                        else {
                            return Ok(None);
                        };
                        let bytes = std::fs::read(p.path())
                            .map_err(|e| trf("Não consegui ler a imagem: {}", &[&e]))?;
                        let imagem = crate::imagem_compartilhada::preparar_insercao(&bytes)?;
                        Ok(Some(imagem))
                    },
                    Msg::Imagem,
                );
            }
            Comando::QuebraDeLinha => {
                self.sessao.inserir_texto(&featherdocs_core::modelo::QUEBRA_DE_LINHA.to_string());
            }
            Comando::EstiloRapido(k) => {
                if let Err(e) = crate::dialogos::aplicar_rapido(&mut self.sessao, k) {
                    self.status = e;
                }
            }
            Comando::Quebra => {
                self.sessao.inserir_bloco("quebra_de_pagina");
            }
            Comando::Sumario => {
                self.sessao.inserir_sumario(3);
            }
            Comando::Papel(p) => {
                if let Err(e) = self.sessao.papel_definir(p) {
                    self.status = e;
                }
            }
            Comando::Orientacao(b) => {
                if let Err(e) = self.sessao.orientacao_definir(b) {
                    self.status = e;
                }
            }
            Comando::Modo(m) => {
                if let Err(e) = self.sessao.modo_edicao_definir(m) {
                    self.status = e;
                }
            }
            Comando::PainelRevisao => {
                self.painel_revisao = !self.painel_revisao;
                self.conferencia = None;
            }
            Comando::Conferir => {
                let mut lista = self.sessao.conferir();
                if self.config.conferir_abnt {
                    lista.extend(self.sessao.conferir_abnt());
                }
                self.conferencia = Some(lista);
                self.painel_revisao = true;
            }
            Comando::ConferirAbnt => {
                self.config.conferir_abnt = !self.config.conferir_abnt;
                self.config.gravar();
                return self.update(Msg::Comando(Comando::Conferir));
            }
            Comando::Versoes => {
                self.menu_aberto = false;
                self.inicio.tela_cheia = false;
                return self.versoes_abrir();
            }
            Comando::SalvarVersao => return self.update(Msg::FormAbrir(crate::dialogos::Tipo::NomeDaVersao)),
            Comando::SalvarComoModelo => return self.update(Msg::FormAbrir(crate::dialogos::Tipo::NomeDoModelo)),
            Comando::MalaDireta => return self.mala_direta(),
            Comando::AssistenteIa => self.ponte_alternar(),
            Comando::Ortografia => {
                self.config.ortografia = !self.config.ortografia;
                self.config.gravar();
                featherdocs_core::ortografia::ligar(self.config.ortografia);
                self.atualizar();
            }
            Comando::Idioma(nome) => {
                self.sessao.idioma_definir(nome);
            }
            Comando::IdiomaDocumento(nome) => {
                self.sessao.idioma_do_documento_definir(nome);
                self.atualizar();
            }
            Comando::Autocorrecao => {
                self.config.autocorrecao = !self.config.autocorrecao;
                self.config.gravar();
                self.atualizar();
            }
            Comando::Comparar => {
                self.ocupado = true;
                return Task::perform(
                    async {
                        let Some(p) = dialogo_de_abrir()
                            .pick_file()
                            .await
                        else {
                            return Ok(None);
                        };
                        Self::carregar_em_background(p.path().to_path_buf()).await.map(Some)
                    },
                    Msg::Comparado,
                );
            }
            Comando::Revisoes(b, tudo) => {
                self.sessao.revisoes_resolver(b, tudo);
            }
            Comando::Estrutura => {
                self.config.estrutura = !self.config.estrutura;
                self.config.gravar();
            }
            Comando::Marcas => {
                self.sessao.marcas_definir(!self.sessao.marcas());
            }
            Comando::Codigo(fonte) => self.alternar_codigo(fonte),
            Comando::Zoom(d) => {
                self.config.zoom = ((self.config.zoom + d) * 100.).round().clamp(50., 200.) / 100.;
                self.config.gravar();
            }
            Comando::Configuracoes => {
                self.menu_aberto = false;
                return self.alternar_aux(JanelaAux::Configuracoes);
            }
            Comando::Menu => {
                self.menu_aberto = !self.menu_aberto;
                self.inicio.pagina = crate::inicio::PaginaMenu::Inicio;
            }
            Comando::CampoParagrafo(qual, texto) => {
                if let Err(e) = faixa::aplicar_campo(self, qual, texto) {
                    self.status = e;
                }
            }
            Comando::Ajuda => {
                self.menu_aberto = false;
                return self.alternar_aux(JanelaAux::Ajuda);
            }
            Comando::Monitor => {
                self.monitor.amostrar();
                self.menu_aberto = false;
                return self.alternar_aux(JanelaAux::Monitor);
            }
            Comando::Buscar => {
                self.busca = !self.busca;
                self.foco_documento = !self.busca;
                if self.busca {
                    tarefa = Task::focus("busca");
                } else {
                    self.sessao.busca_limpar();
                }
            }
        }
        self.atualizar();
        tarefa
    }
    /// A língua do painel de código aberto (para a faixa marcar o botão).
    pub fn fonte_do_codigo(&self) -> Option<Fonte> {
        self.codigo.as_ref().map(|p| p.fonte)
    }

    /// Liga o painel nesta língua, troca de língua ou, na mesma, desliga.
    /// A vertente do documento: o .tex/.md aberto é código; o resto é o documento da página.
    fn vertente(&self) -> featherdocs_io::conversao::Vertente {
        match self.fonte_original.as_ref().map(|(f, _)| *f) {
            Some(Fonte::Latex) => featherdocs_io::conversao::Vertente::Latex,
            Some(Fonte::Markdown) => featherdocs_io::conversao::Vertente::Markdown,
            None => featherdocs_io::conversao::Vertente::Convencional,
        }
    }

    fn alternar_codigo(&mut self, fonte: Fonte) {
        self.aplicar_codigo();
        if self.fonte_do_codigo() == Some(fonte) {
            self.codigo = None;
            self.foco_documento = true;
            return;
        }
        // O Markdown não guarda layout, tabelas mescladas etc.: editar nele apagaria isso do documento.
        if fonte == Fonte::Markdown {
            let perdas = featherdocs_io::conversao::perdas(self.sessao.documento(), self.vertente(), "md");
            if !perdas.is_empty() {
                self.perdas_exportar = Some((None, perdas));
                return;
            }
        }
        self.mostrar_codigo(fonte);
    }

    fn mostrar_codigo(&mut self, fonte: Fonte) {
        let inicio = Instant::now();
        let mapa = painel_codigo::gerar(self.sessao.documento(), fonte, self.fonte_original.as_ref());
        let mut painel = PainelCodigo::novo(fonte, mapa, self.sessao.versao());
        painel.ir_ao_bloco(self.sessao.cursor().foco.bloco);
        self.codigo = Some(painel);
        self.status = trf("Código {} gerado em {} ms", &[&painel_codigo::nome_da_fonte(fonte), &inicio.elapsed().as_millis()]);
    }

    /// Manda ao motor o código digitado (se houver): relê, troca só os blocos que mudaram e
    /// guarda o texto como o original da pessoa. Cada aplicação é um passo de Desfazer.
    fn aplicar_codigo(&mut self) {
        let Some(painel) = self.codigo.as_mut() else { return };
        if painel.ultima_edicao.take().is_none() {
            return;
        }
        let fonte = painel.fonte;
        let texto = painel.conteudo.text();
        if self.sessao.modo_edicao() == "leitura" {
            self.status = tr("O documento está só para leitura: o código não foi aplicado.").into();
            painel.versao = u64::MAX;
            return;
        }
        let inicio = Instant::now();
        let versao_antes = self.sessao.versao();
        let r = featherdocs_io::dividido::reconciliar(self.sessao.documento(), fonte, &texto);
        if fonte == Fonte::Latex {
            self.avisos_latex = r.avisos.clone();
        }
        let mudanca = self.sessao.trocar_blocos(r.blocos, r.meta, r.numeracao);
        // O papel e as margens que o código escreve valem para a página (Layout mostra o mesmo).
        if let Some(p) = r.pagina.filter(|p| !featherdocs_io::dividido::mesma_pagina(p, &self.sessao.documento().pagina)) {
            let margens = |s: &mut Sessao| s.margens_definir(p.margem_esq, p.margem_dir, p.margem_sup, p.margem_inf);
            // A ordem importa: papel menor só cabe depois de margens menores, e o contrário.
            let ok = self.sessao.papel_personalizado(p.largura, p.altura).and_then(|_| margens(&mut self.sessao))
                .or_else(|_| margens(&mut self.sessao).and_then(|_| self.sessao.papel_personalizado(p.largura, p.altura)));
            if let Err(e) = ok {
                self.status = e;
            }
        }
        if let Some(e) = r.extras {
            self.sessao.mudar_extras(|x| *x = e);
        }
        painel.blocos = featherdocs_io::exportar::mapa_de_texto(&texto, self.sessao.documento(), fonte).blocos;
        painel.versao = self.sessao.versao();
        painel.bloco_marcado = painel.bloco_da_linha(painel.linha_do_cursor());
        self.status = if self.sessao.versao() == versao_antes {
            String::new()
        } else {
            trf("Código {} aplicado: {} bloco(s) em {} ms",
                &[&painel_codigo::nome_da_fonte(fonte), &mudanca.afetados.len(), &inicio.elapsed().as_millis()])
        };
        self.fonte_original = Some((fonte, texto));
    }

    /// Depois de mudar a sessão: se o documento mudou por fora do código (página, faixa,
    /// desfazer), o código é gerado de novo; se a pessoa está na página, o código acompanha
    /// o bloco do cursor. Nada disso enquanto há código digitado à espera da pausa.
    fn sincronizar_codigo(&mut self) {
        let versao = self.sessao.versao();
        let bloco = self.sessao.cursor().foco.bloco;
        let Some(painel) = self.codigo.as_mut() else { return };
        if painel.pendente() {
            return;
        }
        if painel.versao != versao {
            let mapa = painel_codigo::gerar(self.sessao.documento(), painel.fonte, self.fonte_original.as_ref());
            painel.recarregar(mapa, versao);
        }
        if self.foco_documento {
            painel.ir_ao_bloco(bloco);
        }
    }

    /// Uma tecla ou um clique terminou com o código em foco: se o cursor do código foi a outra
    /// linha, a página vai ao bloco dela (o Iced mandava cada movimento como `Action`).
    fn codigo_cursor(&mut self) -> Task<Msg> {
        if self.foco_documento || self.ocupado || self.pendente.is_some() {
            return Task::none();
        }
        let Some(painel) = self.codigo.as_mut() else { return Task::none() };
        if painel.pendente() {
            return Task::none();
        }
        let Some(id) = painel.bloco_da_linha(painel.linha_do_cursor()) else { return Task::none() };
        if painel.bloco_marcado == Some(id) {
            return Task::none();
        }
        painel.bloco_marcado = Some(id);
        if self.sessao.cursor().foco.bloco != id {
            self.sessao.ir_para_bloco(id);
            self.atualizar();
            return self.rolar_ao_cursor();
        }
        Task::none()
    }

    /// `FEATHERDOCS_CAPTURAR=arquivo.png`: espera o arquivo da linha de comando abrir, liga o
    /// painel de código (`FEATHERDOCS_CAPTURAR_CODIGO=tex|md`), fotografa a janela e fecha.
    /// `FEATHERDOCS_CAPTURAR_TEMA=escuro|claro` escolhe o tema só para a foto.
    fn capturar_tela(&mut self) -> Task<Msg> {
        if self.ocupado {
            return Task::none();
        }
        match self.passo_captura {
            0 => {
                if let Ok(tema) = std::env::var("FEATHERDOCS_CAPTURAR_TEMA") {
                    definir_tema(tema == "escuro", self.config.acento);
                }
                // `FEATHERDOCS_CAPTURAR_IDIOMA=en-US|es-ES`: a foto em outra língua, para achar texto sem tradução.
                if let Ok(idioma) = std::env::var("FEATHERDOCS_CAPTURAR_IDIOMA") {
                    crate::localidade::definir(&idioma);
                }
                // `FEATHERDOCS_CAPTURAR_INICIO=1`: a tela inicial; `FEATHERDOCS_CAPTURAR_MENU=inicio|recentes|exportar|informacoes`: o menu Arquivos.
                self.inicio.tela_cheia = std::env::var_os("FEATHERDOCS_CAPTURAR_INICIO").is_some();
                // A foto não espera a tarefa de fundo.
                self.inicio.receber_miniaturas(crate::inicio::montar_miniaturas());
                if let Ok(m) = std::env::var("FEATHERDOCS_CAPTURAR_MENU") {
                    use crate::inicio::PaginaMenu;
                    self.menu_aberto = true;
                    self.inicio.pagina = match m.as_str() {
                        "recentes" => PaginaMenu::Recentes,
                        "exportar" => PaginaMenu::Exportar,
                        "informacoes" => PaginaMenu::Informacoes,
                        _ => PaginaMenu::Inicio,
                    };
                }
                match std::env::var("FEATHERDOCS_CAPTURAR_CODIGO").as_deref() {
                    Ok("tex") => self.alternar_codigo(Fonte::Latex),
                    Ok("md") => self.alternar_codigo(Fonte::Markdown),
                    _ => {}
                }
                // `FEATHERDOCS_CAPTURAR_ZOOM=1.5`: o zoom só para a foto (não grava na configuração).
                if let Some(z) = std::env::var("FEATHERDOCS_CAPTURAR_ZOOM").ok().and_then(|z| z.parse::<f32>().ok()) {
                    self.config.zoom = z.clamp(0.5, 2.);
                }
                if let Ok(n) = std::env::var("FEATHERDOCS_CAPTURAR_BLOCO") {
                    // Leva a página (e o código) ao n-ésimo bloco do documento.
                    if let Some(id) = n.parse::<usize>().ok()
                        .and_then(|i| self.sessao.documento().blocos.get(i)).map(|b| b.id) {
                        self.sessao.ir_para_bloco(id);
                    }
                }
                self.aba = match std::env::var("FEATHERDOCS_CAPTURAR_ABA").as_deref() {
                    Ok("inicio") => Aba::Inicio,
                    Ok("inserir") => Aba::Inserir,
                    Ok("layout") => Aba::Layout,
                    Ok("revisao") => Aba::Revisao,
                    Ok("desenhar") => Aba::Desenhar,
                    Ok("design") => Aba::Design,
                    Ok("referencias") => Aba::Referencias,
                    Ok("correspondencias") => Aba::Correspondencias,
                    Ok("tabela") => Aba::Tabela,
                    _ => Aba::Exibir,
                };
                self.painel_revisao |= self.aba == Aba::Revisao;
                // `FEATHERDOCS_CAPTURAR_PENDENTE=1`: a pergunta de salvar antes de um documento novo.
                if std::env::var_os("FEATHERDOCS_CAPTURAR_PENDENTE").is_some() {
                    self.pendente = Some(Destino::Novo);
                }
                // `FEATHERDOCS_CAPTURAR_BUSCA=texto`: o painel de busca aberto, com Substituir.
                if let Ok(t) = std::env::var("FEATHERDOCS_CAPTURAR_BUSCA") {
                    self.busca = true;
                    self.substituir_visivel = true;
                    self.busca_opcoes.palavra = true;
                    let _ = self.update(Msg::Consulta(t));
                }
                // `FEATHERDOCS_CAPTURAR_ESTILOS=x`: a galeria de estilos aberta, como se o botão estivesse em x.
                if let Some(x) = std::env::var("FEATHERDOCS_CAPTURAR_ESTILOS").ok().and_then(|x| x.parse().ok()) {
                    self.ponto_menu_faixa = Point::new(x, 0.);
                    self.menu_faixa = Some(faixa::MenuFaixa::Estilos);
                }
                // `FEATHERDOCS_CAPTURAR_RECOLHIDA=3` (ou `3,0`): faixa recolhida com esse menu clássico
                // (e o submenu) aberto; `-` só recolhe.
                if let Ok(v) = std::env::var("FEATHERDOCS_CAPTURAR_RECOLHIDA") {
                    self.config.faixa_recolhida = true;
                    let mut n = v.split(',').filter_map(|x| x.parse::<u8>().ok());
                    self.menu_faixa = n.next().map(|m| faixa::MenuFaixa::Classico(m, n.next()));
                }
                // `FEATHERDOCS_CAPTURAR_MENU_FAIXA=margens@300`: um menu da faixa aberto, descendo do x 300
                // (`grupo1` abre o grupo recolhido 1).
                if let Ok(v) = std::env::var("FEATHERDOCS_CAPTURAR_MENU_FAIXA") {
                    use faixa::MenuFaixa as M;
                    let (nome, x) = v.split_once('@').unwrap_or((&v, "200"));
                    self.ponto_menu_faixa = Point::new(x.parse().unwrap_or(200.), 0.);
                    self.menu_faixa = match nome {
                        "margens" => Some(M::Margens),
                        "orientacao" => Some(M::Orientacao),
                        "tamanho" => Some(M::Tamanho),
                        "numeros" => Some(M::NumerosLinha),
                        "vertical" => Some(M::Vertical),
                        "colunas" => Some(M::Colunas),
                        "graficos" => Some(M::Graficos),
                        "quebras" => Some(M::Quebras),
                        "marca" => Some(M::MarcaDagua),
                        g => g.strip_prefix("grupo").and_then(|i| i.parse().ok()).map(M::Grupo),
                    };
                }
                // `FEATHERDOCS_CAPTURAR_TINTA=1`: traços de exemplo na página 1 e a Caneta 2 escolhida;
                // `menu` deixa aberto o menu de cor e espessura dela.
                if let Ok(v) = std::env::var("FEATHERDOCS_CAPTURAR_TINTA") {
                    self.preparar_captura_tinta(v == "menu");
                }
                // `FEATHERDOCS_CAPTURAR_EXPORTAR_PDF=1`: a janela Exportar PDF.
                if std::env::var_os("FEATHERDOCS_CAPTURAR_EXPORTAR_PDF").is_some() {
                    let _ = self.comando(Comando::ExportarPdf);
                }
                // `FEATHERDOCS_CAPTURAR_IMPRIMIR=1`: a janela Imprimir; `FEATHERDOCS_CAPTURAR_CONFERIR=1`: a lista "Antes de entregar".
                // Com nomes (`HP,Epson`), eles fazem o papel das impressoras do sistema.
                if let Ok(v) = std::env::var("FEATHERDOCS_CAPTURAR_IMPRIMIR") {
                    let _ = self.comando(Comando::Imprimir);
                    if let Some(o) = self.opcoes_pdf.as_mut().filter(|_| v != "1") {
                        o.impressoras = v.split(',').map(String::from).collect();
                        o.impressora = o.impressoras[0].clone();
                    }
                    if let (Some(o), Ok(m)) = (self.opcoes_pdf.as_mut(), std::env::var("FEATHERDOCS_CAPTURAR_MARCA")) {
                        o.marca = m;
                    }
                    self.marcar_previa();
                }
                if std::env::var_os("FEATHERDOCS_CAPTURAR_CONFERIR").is_some() {
                    let _ = self.comando(Comando::Conferir);
                }
                // `FEATHERDOCS_CAPTURAR_LINHA=26`: a aba Avisos e o código LaTeX naquela linha.
                if let Some(n) = std::env::var("FEATHERDOCS_CAPTURAR_LINHA").ok().and_then(|n| n.parse().ok()) {
                    self.lateral = 2;
                    let _ = self.update(Msg::IrLinhaCodigo(n));
                }
                // `FEATHERDOCS_CAPTURAR_ARQUIVO=Referencias.bib`: abre um arquivo do projeto LaTeX.
                if let Ok(nome) = std::env::var("FEATHERDOCS_CAPTURAR_ARQUIVO") {
                    self.lateral = 1;
                    let _ = self.update(Msg::AbrirArquivo(nome));
                }
                self.atualizar();
                // `FEATHERDOCS_CAPTURAR_IR_PARA=caixa`: a caixa Ir para a página (Ctrl+G); com um número, vai até ela.
                if let Ok(v) = std::env::var("FEATHERDOCS_CAPTURAR_IR_PARA") {
                    let _ = self.update(Msg::FormAbrir(crate::dialogos::Tipo::IrParaPagina));
                    if v != "caixa" {
                        let _ = self.update(Msg::FormCampo(0, v));
                        let _ = self.update(Msg::FormOk);
                    }
                }
                // `FEATHERDOCS_CAPTURAR_PDF=saida.pdf`: grava também o PDF das páginas.
                if let Some(saida) = std::env::var_os("FEATHERDOCS_CAPTURAR_PDF") {
                    let meta = &self.sessao.documento().meta;
                    let opcoes = crate::pdf::OpcoesPdf::do_documento(&meta.titulo, &meta.autor);
                    match crate::pdf::gerar_com(&self.quadros_impressos(), &opcoes, &self.sessao.links_do_pdf(), &self.sessao.marcadores_do_pdf()) {
                        Ok(b) => { let _ = std::fs::write(&saida, b); }
                        Err(e) => eprintln!("PDF não gerado: {e}"),
                    }
                }
                self.passo_captura = 1;
                // Maximizada, a faixa aparece inteira na foto (a janela nasce com 1200 px).
                let maximizar = match self.janelas.principal {
                    Some(id) => Task::window_of(id, WindowCmd::Maximize(true)),
                    None => Task::none(),
                };
                Task::batch([maximizar, self.rolar_ao_cursor()])
            }
            1 => {
                self.passo_captura = 2;
                // A foto sai no pulso seguinte (1,5 s depois), com a janela já maximizada: o pelicano
                // desenha a mesma árvore direto num PNG, no tamanho da janela.
                // shortcut: a foto monta a árvore com estado novo, então sai sem a rolagem da página e do
                // código (o `rolar_ao_cursor` acima não vale nela); fotografar o quadro da janela pede API no pelicano.
                let Some(id) = self.janelas.principal else { return Task::none() };
                // `FEATHERDOCS_CAPTURAR_LARGURA=900`: a foto como numa janela estreita (a faixa encolhe).
                if let Some(l) = std::env::var("FEATHERDOCS_CAPTURAR_LARGURA").ok().and_then(|l| l.parse::<f32>().ok()) {
                    self.tamanho_principal.width = l.max(320.);
                }
                // `FEATHERDOCS_CAPTURAR_JANELA=primeiros:<passo 1–4>|novidades[:<versão>]`: a janela, no tamanho dela.
                let janela = std::env::var("FEATHERDOCS_CAPTURAR_JANELA").ok();
                let (nome, n) = janela.as_deref().map_or(("", 1), |j| j.split_once(':').map_or((j, 1), |(a, b)| (a, b.parse().unwrap_or(1))));
                let (arvore, tamanho) = match nome {
                    "primeiros" => {
                        self.passo = n.max(1) - 1;
                        (self.view_primeiros_passos(), Size::new(1000.0, 680.0))
                    }
                    "novidades" => {
                        self.novidades_versao = n.max(1) - 1;
                        (self.view_novidades(), Size::new(1000.0, 680.0))
                    }
                    _ => (self.view(id), self.tamanho_principal),
                };
                let png = pelicano::capture(&arvore, tamanho, 1.0, &self.tema(id), &mut pelicano::Renderer::new(), None);
                if let Some(caminho) = std::env::var_os("FEATHERDOCS_CAPTURAR") {
                    if let Err(e) = std::fs::write(&caminho, png) {
                        eprintln!("Captura não gravada: {e}");
                    }
                }
                Task::window(WindowCmd::Exit)
            }
            _ => Task::none(),
        }
    }

    /// Um arquivo do projeto LaTeX, só para ver: a imagem inteira ou o texto com os números de linha.
    fn view_arquivo<'a>(&'a self, nome: &'a str, visto: &'a Visto) -> Element<'a, Msg> {
        let zoom: Element<'a, Msg> = if matches!(visto, Visto::Imagem(..)) {
            let botao = |ic: &'static str, m: Msg| button(icone(ic, 14.)).padding(4).style(estilo_botao_pequeno(false)).on_press(m);
            row![
                botao("zoom-out", Msg::ZoomArquivo(1. / 1.25)),
                button(text(format!("{:.0}%", self.zoom_arquivo * 100.)).size(11)).padding([3u16, 6]).style(estilo_botao_pequeno(false)).on_press(Msg::ZoomArquivo(0.)),
                botao("zoom-in", Msg::ZoomArquivo(1.25)),
            ]
            .spacing(2)
            .align(Align::Center)
            .into()
        } else {
            text(tr("Somente leitura")).size(11).color(COR_TEXTO_MUTED()).into()
        };
        let topo = container(
            row![
                icone(if matches!(visto, Visto::Imagem(..)) { "photo" } else { "file-code" }, 16.),
                text(nome).size(13),
                horizontal_space(),
                zoom,
                button(icone("x", 14.)).padding(4u16).style(estilo_botao_pequeno(false)).on_press(Msg::FecharArquivo),
            ]
            .spacing(8)
            .align(Align::Center),
        )
        .padding([6u16, 10])
        .width(Length::FILL)
        .style(estilo_container_topo);
        let corpo: Element<'a, Msg> = match visto {
            // 100% = a imagem inteira cabendo no painel (o `responsive` dá o espaço); maior, rola nas barras.
            Visto::Imagem(h, w, a) => {
                let (h, w, a, z) = (h.clone(), *w as f32, *a as f32, self.zoom_arquivo);
                pelicano::responsive(move |espaco| {
                    let ajuste = ((espaco.width - 24.) / w).min((espaco.height - 24.) / a).max(0.01);
                    let imagem = pelicano::image(h.clone()).width(w * ajuste * z).height(a * ajuste * z);
                    scrollable(container(imagem).padding(12u16))
                        .direction(pelicano::Direction::Both)
                        .width(Length::FILL)
                        .height(Length::FILL)
                        .into()
                })
                .into()
            }
            Visto::Texto(t) => {
                let numeros = (1..=t.lines().count().max(1)).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
                let mono = |s: String| text(s).font(painel_codigo::FONTE_MONO).size(painel_codigo::TAMANHO);
                scrollable(
                    row![
                        container(mono(numeros).color(COR_TEXTO_MUTED()).align_x(Align::End))
                            .padding(Padding { top: painel_codigo::PADDING, bottom: painel_codigo::PADDING, left: 8., right: 6. }),
                        container(mono(t.clone()).color(COR_TEXTO()).no_wrap()).padding(painel_codigo::PADDING),
                    ],
                )
                .direction(pelicano::Direction::Both)
                .height(Length::FILL)
                .into()
            }
            Visto::Aviso(a) => container(text(a.as_str()).size(13).color(COR_TEXTO_MUTED())).padding(20u16).into(),
        };
        container(column![topo, corpo])
            .width(Length::Fill(45))
            .height(Length::FILL)
            .style(|_t| Style::default().background(COR_PAINEL()))
            .into()
    }

    fn view_codigo<'a>(&'a self, painel: &'a PainelCodigo) -> Element<'a, Msg> {
        let (linha, coluna) = painel.conteudo.cursor();
        let (titulo, outra, rotulo_outra) = match painel.fonte {
            Fonte::Latex => (tr("codigo_titulo_latex"), Fonte::Markdown, tr("codigo_markdown")),
            Fonte::Markdown => (tr("codigo_titulo_markdown"), Fonte::Latex, tr("codigo_latex")),
        };
        let topo = container(
            row![
                icone("code", 16.),
                text(titulo).size(13),
                horizontal_space(),
                text(trf("Lin {}, Col {}", &[&linha, &coluna]))
                    .size(11)
                    .color(COR_TEXTO_MUTED()),
                button(text(rotulo_outra).size(12))
                    .padding([3u16, 9])
                    .style(estilo_botao_pequeno(false))
                    .on_press(Msg::Comando(Comando::Codigo(outra))),
                button(icone("x", 14.))
                    .padding(4u16)
                    .style(estilo_botao_pequeno(false))
                    .on_press(Msg::CodigoFechar),
            ]
            .spacing(8)
            .align(Align::Center),
        )
        .padding([6u16, 10])
        .width(Length::FILL)
        .style(estilo_container_topo);
        let f = usize::from(painel.fonte == Fonte::Markdown);
        // O realce lê o tema de uma variável global: vale o do painel aberto (só há um).
        painel_codigo::definir_tema(self.config.tema_codigo[f]);
        // A linha com algo que não foi convertido fica marcada (a lista está em Avisos).
        // shortcut: o pelicano pinta os números de linha ele mesmo, sem cor por linha: a linha com aviso
        // vai sublinhada em onda com a dica, em vez do número na cor de erro.
        let avisos = if painel.fonte == Fonte::Latex {
            self.avisos_latex.iter().flat_map(|a| a.linhas.iter().map(move |&l| (l, a))).filter_map(|(l, a)| {
                let texto = painel.conteudo.line(l)?;
                Some(pelicano::Warning { line: l - 1, range: 0..texto.len(), tip: tr(a.tipo.rotulo()).to_string() })
            }).collect()
        } else {
            Vec::new()
        };
        let editor = pelicano::text_editor(&painel.conteudo)
            .on_change(Msg::CodigoMudou)
            .font(painel_codigo::FONTE_MONO)
            .size(painel_codigo::TAMANHO)
            .line_height(painel_codigo::ALTURA_DA_LINHA)
            .padding(painel_codigo::PADDING)
            .wrap(false)
            // Só escreve depois de clicado: sem foco, as teclas vão para a página.
            .idle_focus(false)
            .line_numbers(self.config.numeros_de_linha[f])
            .warnings(avisos)
            .highlight(if painel.fonte == Fonte::Latex { "tex" } else { "md" }, painel_codigo::destaque(painel_codigo::tema()))
            .on_key(|tecla, mods| {
                // Ctrl+Z/Ctrl+Y no código desfazem o documento (cada aplicação do código é um passo).
                let keyboard::Key::Character(c) = tecla else { return None };
                match (c.to_lowercase().as_str(), mods.command(), mods.shift()) {
                    ("z", true, false) => Some(Msg::Comando(Comando::Desfazer)),
                    ("z", true, true) | ("y", true, _) => Some(Msg::Comando(Comando::Refazer)),
                    _ => None,
                }
            })
            .style(|_tema, status| Style::default()
                .background(COR_PAINEL())
                .text_color(COR_TEXTO())
                .border(Border::rounded(0.).color(if status == Status::Focused { COR_AZUL_ACENTO() } else { COR_BORDA() }, 0.)));
        let corpo = crate::compat::ao_clicar(editor, Msg::CodigoFoco);
        container(column![topo, corpo])
            .width(Length::Fill(45))
            .height(Length::FILL)
            .style(|_t| Style::default().background(COR_PAINEL()).border(Border::rounded(0.).color(COR_BORDA(), 1.)))
            .into()
    }
    fn rolar_ao_cursor(&self) -> Task<Msg> {
        let Some(c) = self.sessao.geometria(&self.sessao.cursor().foco) else {
            return Task::none();
        };
        let y = self
            .quadros
            .iter()
            .take(c.pagina)
            .map(|q| q.altura * self.config.zoom + 24.)
            .sum::<f32>()
            + c.y * self.config.zoom;
        Task::scroll_to("documento", Point::new(0., (y - 140.).max(0.)))
    }
    pub fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            Subscription::every(std::time::Duration::from_secs(5)).map(|_| Msg::RecuperacaoPulso),
            if self.ponte.is_some() {
                Subscription::every(std::time::Duration::from_millis(150)).map(|_| Msg::PontePulso)
            } else {
                Subscription::none()
            },
            if self.codigo.as_ref().is_some_and(PainelCodigo::pendente) {
                Subscription::every(std::time::Duration::from_millis(100)).map(|_| Msg::CodigoPulso)
            } else {
                Subscription::none()
            },
            if self.janelas.aberta(JanelaAux::Monitor) {
                Subscription::every(std::time::Duration::from_secs(1)).map(|_| Msg::MonitorPulso)
            } else {
                Subscription::none()
            },
            if self.passo_captura < 2 && std::env::var_os("FEATHERDOCS_CAPTURAR").is_some() {
                Subscription::every(std::time::Duration::from_millis(1500)).map(|_| Msg::CapturarTela)
            } else {
                Subscription::none()
            },
        ])
    }
    /// Os eventos de cada janela (o `listen_with`, `close_requests` e `close_events` do Iced).
    /// `livre`: nenhum widget usou o evento (o `event::Status::Ignored` do Iced).
    fn evento_janela(&self, id: WindowId, ev: &Event, livre: bool) -> Option<Msg> {
        match ev {
            Event::CursorMoved(p) if self.arrastando_estrutura => Some(Msg::EstruturaMover(p.x)),
            Event::MouseReleased(_) if self.arrastando_estrutura => Some(Msg::EstruturaSoltar),
            Event::MouseReleased(_) if self.arrasto_titulo.is_some() => Some(Msg::TituloSoltar),
            Event::Key { key, modifiers, pressed: true, .. } if livre => Some(Msg::AtalhoJanela(id, key.clone(), *modifiers)),
            // A tecla ou o clique já passou pelo editor de código: o cursor dele pode ter mudado de bloco.
            Event::Key { pressed: true, .. } | Event::MouseReleased(_) if self.codigo.is_some() && !self.foco_documento => Some(Msg::CodigoCursor),
            Event::FileDropped(p) => Some(Msg::AbrirRecente(p.clone())),
            Event::CloseRequested => Some(Msg::Fechar(id)),
            Event::Resized(t) if Some(id) == self.janelas.principal => Some(Msg::JanelaRedimensionada(*t)),
            _ => None,
        }
    }
    pub fn view(&self, janela: window::Id) -> Element<'_, Msg> {
        // Barra própria (sem a moldura do sistema): com as beiradas de redimensionar; sem elas a
        // janela só mudava de tamanho maximizando.
        if self.config.barra_propria {
            feather_ui::cromo::moldura_redimensionavel(self.view_conteudo(janela), move |d| Msg::Puxar(janela, d))
        } else {
            feather_ui::cromo::moldura_janela(self.view_conteudo(janela))
        }
    }

    fn view_conteudo(&self, janela: window::Id) -> Element<'_, Msg> {
        let auxiliar = self.janelas.tipo(janela);
        if let Some(tipo) = auxiliar {
            let corpo = match tipo {
                JanelaAux::Configuracoes => self.view_configuracoes(),
                JanelaAux::Ajuda => self.view_ajuda(),
                JanelaAux::Monitor => self.view_monitor(),
                JanelaAux::PrimeirosPassos => self.view_primeiros_passos(),
                JanelaAux::Novidades => self.view_novidades(),
                JanelaAux::DadosGrafico => crate::dados_grafico::view(self.grafico.as_ref(), self.previa_grafico()).map(Msg::DadosGrafico),
            };
            if self.config.barra_propria {
                return feather_ui::cromo::janela_com_barra(
                    &self.titulo(janela), corpo, Self::acoes_janela(janela)
                );
            }
            return corpo;
        }
        let tela = match self.inicio.tela_cheia {
            true if self.config.barra_propria => feather_ui::cromo::janela_com_barra(&self.titulo(janela), self.view_tela_inicio(), Self::acoes_janela(janela)),
            true => self.view_tela_inicio(),
            false => self.view_editor(janela),
        };
        match &self.opiniao {
            Some(o) => o.dialogo(Msg::Opiniao).subtitulo(self.opiniao_aviso.as_str()).sobre(tela),
            None => so(tela),
        }
    }
    fn view_editor(&self, janela: window::Id) -> Element<'_, Msg> {
        let titulo_documento = self.caminho.as_ref()
            .and_then(|p| p.file_name()).and_then(|n| n.to_str())
            .unwrap_or(tr("Documento sem título"));
        let topo = feather_ui::cromo::barra_editor(
            titulo_documento,
            self.sessao.sujo(),
            Some(Msg::Comando(Comando::Menu)),
            [
                feather_ui::cromo::Acao { icone: "file-plus", dica: tr("Novo (Ctrl+N)"), mensagem: Some(Msg::Comando(Comando::Novo)) },
                feather_ui::cromo::Acao { icone: "folder-open", dica: tr("Abrir (Ctrl+O)"), mensagem: Some(Msg::Comando(Comando::Abrir)) },
                feather_ui::cromo::Acao { icone: "device-floppy", dica: tr("Salvar (Ctrl+S)"), mensagem: Some(Msg::Comando(Comando::Salvar)) },
                feather_ui::cromo::Acao { icone: "file-export", dica: tr("Exportar"), mensagem: Some(Msg::Comando(Comando::Exportar)) },
                feather_ui::cromo::Acao { icone: "printer", dica: tr("Imprimir (Ctrl+P)"), mensagem: Some(Msg::Comando(Comando::Imprimir)) },
                feather_ui::cromo::Acao { icone: "arrow-back-up", dica: tr("Desfazer (Ctrl+Z)"), mensagem: Some(Msg::Comando(Comando::Desfazer)) },
                feather_ui::cromo::Acao { icone: "arrow-forward-up", dica: tr("Refazer"), mensagem: Some(Msg::Comando(Comando::Refazer)) },
                feather_ui::cromo::Acao { icone: "search", dica: tr("Pesquisar (Ctrl+F)"), mensagem: Some(Msg::Comando(Comando::Buscar)) },
                feather_ui::cromo::Acao { icone: "help", dica: tr("Ajuda (F1)"), mensagem: Some(Msg::Comando(Comando::Ajuda)) },
                feather_ui::cromo::Acao { icone: "device-desktop", dica: tr("Monitor (F12)"), mensagem: Some(Msg::Comando(Comando::Monitor)) },
            ],
            Msg::Comando(Comando::Configuracoes),
        );
        let topo = if self.config.barra_propria {
            feather_ui::cromo::barra_integrada(topo, Self::acoes_janela(janela))
        } else { topo };
        let folhas = move || {
            let mut folhas = column![].spacing(24).align(Align::Center);
            for (i, q) in self.quadros.iter().enumerate() {
                let pagina: Element<'_, Msg> = canvas(Pagina {
                        quadro: q,
                        visao: &self.visao,
                        numero: i,
                        escala: self.config.zoom,
                        ativa: self.foco_documento
                            && self.pagina_ativa == i
                            && !self.ocupado
                            && self.pendente.is_none(),
                        imagens: &self.imagens,
                        arrastando: self.arrastando,
                        tabelas: if self.sessao.documento().extras.protegido { Vec::new() } else { self.sessao.tabelas_na_pagina(i) },
                        soltas: self.sessao.imagens_soltas_na_pagina(i),
                        solta: self.solta.as_ref().map(|s| s.id),
                        fantasma: self.fantasma_na_pagina(i).or_else(|| self.fantasma_da_figura(i)),
                        alcas: self.alcas_na_pagina(i),
                        editando_faixa: self.faixa.is_some(),
                        cursor_faixa: self.faixa.filter(|f| f.pagina == i && self.figura.is_none()).map(|f| self.sessao.faixa_cursor(i, f.rodape, f.campo, f.desl)),
                    })
                    .width(q.largura * self.config.zoom)
                    .height(q.altura * self.config.zoom)
                    .into();
                // A tinta da aba Desenhar por cima da página.
                folhas = folhas.push(self.pagina_com_tinta(i, pagina));
            }
            folhas
        };
        // O Iced centrava as páginas na vista; aqui a largura da vista vem do `responsive` e a coluna
        // ocupa pelo menos ela (com a página mais larga que a vista, rola na horizontal).
        let largura = self.quadros.iter().map(|q| q.largura * self.config.zoom).fold(0., f32::max) + 48.;
        let paginas = container(pelicano::responsive(move |espaco| {
            scrollable(
                container(folhas())
                    .padding(24u16)
                    .width(espaco.width.max(largura))
                    .align_x(Align::Center),
            )
            .direction(pelicano::Direction::Both)
            .id("documento")
            .on_scroll(|v| {
                let o = v.offset;
                Msg::Rolou(Vector::new(o.x, o.y))
            })
            .height(Length::FILL)
            .into()
        }))
        .height(Length::FILL)
        .width(if self.codigo.is_some() || self.arquivo_visto.is_some() { Length::Fill(55) } else { Length::FILL });
        let mut centro = row![].height(Length::FILL);
        // A alça da borda direita do painel Estrutura (ou da beirada esquerda, com ele fechado no meio do arrasto).
        let alca = || -> Element<'_, Msg> {
            let ativa = self.arrastando_estrutura;
            pelicano::mouse_area(
                container(Space::new(Length::Fixed(5.0), Length::FILL)).style(move |_| Style {
                    background: ativa.then(|| pelicano::Background::Color(COR_AZUL_ACENTO().alpha(0.6))),
                    ..Default::default()
                }),
            )
            .on_press(Msg::EstruturaArrastar)
            .cursor_icon(pelicano::CursorIcon::EwResize)
            .into()
        };
        if !self.config.estrutura && self.arrastando_estrutura {
            centro = centro.push(alca());
        }
        if self.config.estrutura {
            let mut titulos = column![].spacing(7);
            // Num projeto LaTeX o topo escolhe a lista: 0 estrutura, 1 arquivos, 2 o que não foi convertido.
            let lateral = if self.arquivos_projeto.is_empty() { 0 } else { self.lateral };
            if !self.arquivos_projeto.is_empty() {
                let aba = |rotulo: String, v: u8| {
                    button(text(rotulo).size(11.5)).padding([5, 4]).width(Length::FILL)
                        .style(estilo_botao_pequeno(lateral == v)).on_press(Msg::Lateral(v))
                };
                titulos = titulos.push(row![
                    aba(tr("estrutura").into(), 0),
                    aba(tr("Arquivos").into(), 1),
                    aba(trf("Avisos ({})", &[&self.avisos_latex.len()]), 2),
                ].spacing(3));
            }
            let arquivos = lateral == 1;
            // Como a árvore do Overleaf: o .tex abre o código; o resto abre para ver (só leitura).
            if arquivos {
                for nome in &self.arquivos_projeto {
                    let tex = nome.to_ascii_lowercase().ends_with(".tex");
                    let imagem = ["png", "jpg", "jpeg", "gif", "svg", "eps", "pdf"].iter().any(|x| nome.to_ascii_lowercase().ends_with(&format!(".{x}")));
                    let linha = row![icone(if imagem { "photo" } else { "file-code" }, 14.), text(nome.as_str()).size(12)].spacing(6).align(Align::Center);
                    let ativo = match &self.arquivo_visto {
                        Some((visto, _)) => visto == nome,
                        None => tex && self.fonte_do_codigo() == Some(Fonte::Latex),
                    };
                    titulos = titulos.push(button(linha).padding([5, 10]).width(Length::FILL).style(estilo_botao_pequeno(ativo)).on_press(Msg::AbrirArquivo(nome.clone())));
                }
            }
            // O que o leitor não converteu; o clique leva à linha no código LaTeX.
            if lateral == 2 {
                if self.avisos_latex.is_empty() {
                    titulos = titulos.push(text(tr("Tudo do código LaTeX foi convertido.")).size(12).color(COR_TEXTO_MUTED()));
                }
                for a in &self.avisos_latex {
                    let mut detalhe = tr(a.tipo.rotulo()).to_string();
                    if a.linha > 0 {
                        detalhe = trf("{} · linha {}", &[&detalhe, &a.linha]);
                    }
                    if a.vezes > 1 {
                        detalhe = trf("{} · {} vezes", &[&detalhe, &a.vezes]);
                    }
                    let item = row![
                        icone("alert-triangle", 14.),
                        column![text(a.nome.as_str()).font(painel_codigo::FONTE_MONO).size(12), text(detalhe).size(11).color(COR_TEXTO_MUTED())].spacing(2),
                    ]
                    .spacing(6)
                    .align(Align::Center);
                    let mut b = button(item).padding([5, 8]).width(Length::FILL).style(estilo_botao_pequeno(false));
                    if a.linha > 0 {
                        b = b.on_press(Msg::IrLinhaCodigo(a.linha));
                    }
                    titulos = titulos.push(b);
                }
            }
            let estrutura = if lateral != 0 { Vec::new() } else { self.pela_versao(&self.estrutura_guardada, || self.sessao.estrutura()) };
            if self.arquivos_projeto.is_empty() {
                titulos = titulos.push(text(tr("estrutura")).size(16));
            }
            if estrutura.is_empty() && lateral == 0 {
                titulos = titulos.push(text(tr("sem_titulos")).size(12).color(COR_TEXTO_MUTED()));
            }
            let arrastando = self.arrasto_titulo.is_some();
            let tem_titulos = !estrutura.is_empty();
            for t in estrutura {
                // Ao lado de cada título, as palavras da seção; a alça leva a seção inteira para outro lugar.
                let rotulo = row![
                    text(t.texto).size(12).width(Length::FILL),
                    text(t.palavras.to_string()).size(11).color(COR_TEXTO_MUTED()),
                ]
                .spacing(6)
                .align(Align::Center);
                let alca = pelicano::tooltip(
                    pelicano::mouse_area(container(icone("grip-vertical", 14.)).padding([6, 2])).on_press(Msg::TituloPegar(t.id)),
                    tr("Arraste para mover a seção com o texto dela").to_string(),
                    pelicano::TooltipPosition::Right,
                )
                .style(estilo_popup_menu);
                let botao = button(rotulo)
                    .padding([6, 8])
                    .width(Length::FILL)
                    .style(estilo_botao_pequeno(arrastando && self.alvo_titulo == Some(Some(t.id))))
                    .on_press(Msg::IrBloco(t.id));
                let linha = row![Space::new(t.nivel.saturating_sub(1) as f32 * 10., 0.), alca, botao].align(Align::Center);
                titulos = titulos.push(pelicano::mouse_area(linha).on_enter(Msg::TituloSobre(Some(t.id))).on_exit(Msg::TituloFora(Some(t.id))));
            }
            if arrastando && tem_titulos {
                let fim = button(text(tr("Soltar aqui leva para o fim")).size(11).color(COR_TEXTO_MUTED()))
                    .padding([6, 10])
                    .width(Length::FILL)
                    .style(estilo_botao_pequeno(self.alvo_titulo == Some(None)));
                titulos = titulos.push(pelicano::mouse_area(fim).on_enter(Msg::TituloSobre(None)).on_exit(Msg::TituloFora(None)));
            }
            centro = centro.push(
                container(scrollable(titulos))
                    .padding(14)
                    .width(self.config.largura_estrutura)
                    .height(Length::FILL)
                    .style(estilo_painel_miniaturas),
            );
            centro = centro.push(alca());
        }
        if let Some((nome, visto)) = &self.arquivo_visto {
            centro = centro.push(self.view_arquivo(nome, visto));
        } else if let Some(painel) = &self.codigo {
            centro = centro.push(self.view_codigo(painel));
        }
        centro = centro.push(paginas);
        if self.painel_revisao {
            centro = centro.push(self.view_revisao());
        }
        let (n_palavras, n_caracteres) = self.pela_versao(&self.total_guardado, || {
            let e = self.sessao.estado();
            (e.palavras, e.caracteres)
        });
        let mut palavras = match self.meta_palavras() {
            Some(m) => format!("{n_palavras} / {m} {}", tr("palavras")),
            None => format!("{n_palavras} {}", tr("palavras")),
        };
        if let Some(m) = self.meta_caracteres() {
            palavras += &format!(" · {n_caracteres} / {m} {}", tr("caracteres"));
        }
        // Com texto selecionado, quanto há nele (como no Word), sem perder o total de vista.
        if !self.sessao.cursor().vazio() {
            let c = self.contagem_atual();
            palavras = format!("{} · {palavras}", trf("Seleção: {} palavras, {} caracteres", &[&c.palavras, &c.caracteres]));
        }
        let passou = self.meta_palavras().is_some_and(|m| n_palavras > m as usize) || self.meta_caracteres().is_some_and(|m| n_caracteres > m as usize);
        let rodape = container(
            row![
                text(format!("{} {} / {} · {palavras}", tr("pagina"), self.pagina_ativa + 1, self.sessao.total_de_paginas()))
                    .size(12)
                    .color(if passou { COR_ERRO() } else { COR_TEXTO() }),
                text(if self.ocupado {
                    tr("ocupado")
                } else {
                    &self.status
                })
                .size(12),
                horizontal_space(),
                text(format!("{:.0}%", self.config.zoom * 100.)).size(12),
                text(tr("local")).size(11)
            ]
            .spacing(16),
        )
        .padding([7, 12])
        .style(estilo_container_topo);
        let mut tela = column![].spacing(0);
        // Recolhida, a faixa vira a barra dos menus clássicos (`menu_classico`).
        tela = tela.push(
            crate::compat::ao_mover_relativo(container(faixa::view(self)).style(estilo_painel_faixa), Msg::PonteiroFaixa),
        );
        if let Some((_, _, chave)) = &self.efeito_imagem {
            tela = tela.push(
                container(row![
                    horizontal_space(),
                    feather_ui::efeitos_imagem::painel(
                        chave,
                        Msg::AplicarEfeitoImagem,
                        Msg::FecharEfeitosImagem,
                    ),
                ]).width(Length::FILL).padding(8)
            );
        }
        if self.busca {
            tela = tela.push(self.view_busca());
        }
        if let Some(aviso) = self.view_recuperacao() {
            tela = tela.push(aviso);
        }
        if !self.avisos_docx.is_empty() {
            let mut lista = column![text(tr("Este arquivo do Word tem coisas que o FeatherDocs não mostra igual:")).size(13)].spacing(4);
            for a in &self.avisos_docx {
                lista = lista.push(row![icone("alert-triangle", 14.), text(tr(a).to_string()).size(12)].spacing(8).align(Align::Center));
            }
            tela = tela.push(container(row![
                lista,
                horizontal_space(),
                button(text(tr("Entendi"))).on_press(Msg::FecharAvisosDocx).style(estilo_botao_secundario),
            ].spacing(10).align(Align::Center)).padding([8, 12]).width(Length::FILL).style(|_| Style::default().background(COR_AZUL_FUNDO())));
        }
        if let Some((p, perdas)) = &self.perdas_exportar {
            tela = tela.push(self.view_perdas(p.as_deref(), perdas));
        } else if let Some(v) = &self.versoes {
            tela = tela.push(self.view_versoes(v));
        } else {
            tela = tela.push(centro);
        }
        let corpo: Element<'_, Msg> = tela.push(rodape).height(Length::FILL).into();
        // Fechada, cada camada põe a tela numa pilha de um item só (`so`).
        let corpo = match self.menu_faixa {
            Some(m) => self.view_menu_faixa(corpo, m),
            None => so(corpo),
        };
        let corpo = self.sobrepor_menu_tinta(corpo);
        let tela: Element<'_, Msg> = column![topo, corpo].spacing(0).into();
        let tela = if self.menu_aberto { self.sobrepor_backstage(tela) } else { so(tela) };
        let tela = match self.menu_contexto {
            Some(ponto) => self.view_contexto(tela, ponto),
            None => so(tela),
        };
        let tela = match &self.formulario {
            Some(f) => f.view(&self.sessao, self.tamanho_principal.height, tela),
            None => so(tela),
        };
        let tela = match &self.campo_aberto {
            Some((c, t)) => self.view_campo(c, t, tela),
            None => so(tela),
        };
        let tela = match &self.opcoes_pdf {
            Some(o) => self.view_exportar_pdf(o, tela),
            None => so(tela),
        };
        match &self.pendente {
            Some(destino) => self.view_salvar_pendente(destino, tela),
            None => so(tela),
        }
    }

    /// Exportar PDF com as opções da janela: escolhe o arquivo, grava e (se pedido) abre no leitor do sistema.
    /// Imprimir: as páginas escolhidas viram um PDF temporário, que vai para a impressora.
    fn imprimir(&mut self, opcoes: crate::pdf::OpcoesPdf) -> Task<Msg> {
        let copias = opcoes.copias.trim().parse::<u32>().ok().filter(|c| (1..=999).contains(c));
        let erro = match crate::pdf::paginas_do_intervalo(&opcoes.paginas, self.quadros.len()) {
            Err(e) => Some(e),
            Ok(_) if copias.is_none() => Some(tr("Use um número de cópias entre 1 e 999.").to_string()),
            Ok(_) if opcoes.impressora.is_empty() => Some(tr("Nenhuma impressora encontrada no sistema.").to_string()),
            Ok(_) => None,
        };
        if let Some(e) = erro {
            self.status = e;
            self.opcoes_pdf = Some(opcoes);
            return Task::none();
        }
        if self.ocupado {
            self.status = tr("Espere terminar o salvamento em andamento.").into();
            return Task::none();
        }
        self.ocupado = true;
        let quadros = self.quadros_impressos();
        let copias = copias.unwrap_or(1);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let b = crate::pdf::gerar_com(&quadros, &opcoes, &[], &[])?;
                    // Um nome por impressão: no Windows o leitor de PDF ainda pode estar com o anterior aberto.
                    let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
                    let pasta = crate::planilha_externa::pasta_temporaria().map_err(|e| e.to_string())?;
                    // No Windows o PDF fica para o leitor abrir: os de impressões de mais de um dia saem.
                    crate::planilha_externa::apagar_antigos(&pasta, "featherdocs-impressao-", ".pdf", 24 * 3600);
                    let p = pasta.join(format!("featherdocs-impressao-{}-{quando}.pdf", std::process::id()));
                    arquivos::gravar(&p, &b)?;
                    let r = crate::pdf::imprimir(&p, &opcoes.impressora, copias);
                    // O lp copia o arquivo para a fila antes de voltar; no Windows o leitor ainda vai abri-lo.
                    #[cfg(not(windows))]
                    let _ = std::fs::remove_file(&p);
                    r.map(|()| opcoes.impressora)
                })
                .await
                .map_err(|e| e.to_string())?
            },
            Msg::Impresso,
        )
    }
    fn exportar_pdf(&mut self, opcoes: crate::pdf::OpcoesPdf) -> Task<Msg> {
        if let Err(e) = crate::pdf::paginas_do_intervalo(&opcoes.paginas, self.quadros.len()) {
            self.status = e;
            self.opcoes_pdf = Some(opcoes);
            return Task::none();
        }
        if self.ocupado {
            self.status = tr("Espere terminar o salvamento em andamento.").into();
            return Task::none();
        }
        self.ocupado = true;
        let quadros = self.quadros_impressos();
        let (links, marcadores) = (self.sessao.links_do_pdf(), self.sessao.marcadores_do_pdf());
        let nome = self.caminho.as_ref().and_then(|c| c.file_stem()).map_or_else(|| "documento".to_string(), |n| n.to_string_lossy().into_owned());
        let versao = self.sessao.versao();
        Task::perform(
            async move {
                let Some(f) = dialogo_de_arquivo().set_file_name(format!("{nome}.pdf")).add_filter("PDF", &["pdf"]).save_file().await else {
                    return Ok(None);
                };
                let mut p = f.path().to_path_buf();
                if p.extension().is_none() {
                    p.set_extension("pdf");
                    // O diálogo confirmou o nome sem extensão, não o .pdf que já existe.
                    if p.exists() {
                        return Err(tr("O arquivo já existe. Selecione seu nome completo no diálogo para confirmar a substituição.").into());
                    }
                }
                tokio::task::spawn_blocking(move || {
                    let b = crate::pdf::gerar_com(&quadros, &opcoes, &links, &marcadores)?;
                    arquivos::gravar(&p, &b)?;
                    if opcoes.abrir_depois {
                        let _ = abrir_no_sistema(p.as_os_str());
                    }
                    Ok::<_, String>(Some((p, versao, true, false)))
                })
                .await
                .map_err(|e| trf("Falha ao salvar documento: {}", &[&e]))?
            },
            Msg::Gravado,
        )
    }

    /// Exportar PDF por cima do documento: páginas, marca d'água, dados do documento e o que o
    /// PDF leva (links, marcadores, fontes da tela), tudo já preenchido com o comum.
    fn view_exportar_pdf<'a>(&'a self, o: &'a crate::pdf::OpcoesPdf, base: Element<'a, Msg>) -> Element<'a, Msg> {
        use crate::pdf::OpcoesPdf;
        use feather_ui::dialogo::{self as dlg, Dialogo};
        let muda = |f: &dyn Fn(&mut OpcoesPdf)| {
            let mut n = o.clone();
            f(&mut n);
            Msg::OpcoesPdf(n)
        };
        let campo = |dica: String, valor: &str, f: fn(&mut OpcoesPdf, String)| {
            let atual = o.clone();
            text_input(dica, valor.to_owned())
                .on_input(move |v| {
                    let mut n = atual.clone();
                    f(&mut n, v);
                    Msg::OpcoesPdf(n)
                })
                .on_submit(Msg::ConfirmarPdf)
                .padding([7, 10])
                .size(13)
                .placeholder_color(COR_TEXTO_MUTED())
                .selection_color(COR_HOVER_AZUL())
                .style(|_, status| {
                    let foco = status == Status::Focused;
                    Style::default()
                        .background(COR_PAINEL_FAIXA())
                        .text_color(COR_TEXTO())
                        .border(Border::rounded(6.).color(if foco { COR_AZUL_ACENTO() } else { COR_BORDA_SUAVE() }, 1.))
                })
        };
        // Escolha de uma entre várias: etiqueta que acende, como as opções da busca.
        let etiqueta = |rotulo: String, ligada: bool, msg: Msg| {
            button(text(rotulo).size(12.5))
                .padding([5, 14])
                .on_press(msg)
                .style(move |_, status| Style::default()
                    .background(if ligada { COR_AZUL_FUNDO() } else if status == Status::Hovered { COR_HOVER() } else { Color::TRANSPARENT })
                    .text_color(if ligada { COR_AZUL_ACENTO() } else { COR_TEXTO() })
                    .border(Border::rounded(14.).color(if ligada { COR_AZUL_ACENTO() } else { COR_BORDA() }, 1.)))
        };
        let opcao = |icone_: &'static str, titulo: &str, dica: &str, liga: bool, f: fn(&mut OpcoesPdf, bool)| {
            let atual = o.clone();
            row![
                container(icone(icone_, 17.)).padding(8u16).style(|_| Style::default().background(COR_AZUL_FUNDO()).border(Border::rounded(9.))),
                feather_ui::configuracoes::linha(
                    tr(titulo),
                    tr(dica),
                    toggler("", liga).size(18.).on_toggle(move |v| {
                        let mut n = atual.clone();
                        f(&mut n, v);
                        Msg::OpcoesPdf(n)
                    }),
                ),
            ]
            .spacing(12)
            .align(Align::Center)
        };
        let total = self.quadros.len();
        let atual = (self.pagina_ativa + 1).to_string();
        let (resumo, valido) = match crate::pdf::paginas_do_intervalo(&o.paginas, total) {
            Ok(p) => (trf(if total == 1 { "{} de {} página" } else { "{} de {} páginas" }, &[&p.len(), &total]), true),
            Err(e) => (e, false),
        };
        let mut paginas = column![row![
            etiqueta(tr("Todas").into(), o.escolha_paginas == 0, muda(&|n| {
                n.escolha_paginas = 0;
                n.paginas.clear();
            })),
            etiqueta(trf("Página atual ({})", &[&atual]), o.escolha_paginas == 1, muda(&|n| {
                n.escolha_paginas = 1;
                n.paginas = atual.clone();
            })),
            etiqueta(tr("Intervalo").into(), o.escolha_paginas == 2, muda(&|n| {
                n.escolha_paginas = 2;
                if n.paginas.is_empty() {
                    n.paginas = format!("1-{total}");
                }
            })),
            horizontal_space(),
            text(resumo).size(12).color(if valido { COR_TEXTO_MUTED() } else { COR_ERRO() }),
        ]
        .spacing(8)
        .align(Align::Center)]
        .spacing(8);
        if o.escolha_paginas == 2 {
            paginas = paginas.push(campo(tr("ex.: 1-3, 5, 8").into(), &o.paginas, |n, v| n.paginas = v));
        }
        let predefinidas = [tr("RASCUNHO").to_string(), tr("CONFIDENCIAL").to_string()];
        let mut marcas = row![etiqueta(tr("Nenhuma").into(), o.marca.is_empty() && !o.marca_propria, muda(&|n| {
            n.marca.clear();
            n.marca_propria = false;
        }))]
        .spacing(8)
        .align(Align::Center);
        for m in &predefinidas {
            let m = m.clone();
            marcas = marcas.push(etiqueta(m.clone(), !o.marca_propria && o.marca == m, muda(&|n| {
                n.marca = m.clone();
                n.marca_propria = false;
            })));
        }
        marcas = marcas.push(etiqueta(tr("Outro texto").into(), o.marca_propria, muda(&|n| {
            n.marca_propria = true;
            n.marca.clear();
        })));
        let mut marca_dagua = column![marcas].spacing(8);
        if o.marca_propria {
            marca_dagua = marca_dagua.push(campo(tr("Texto na diagonal de cada página").into(), &o.marca, |n, v| n.marca = v));
        }
        let rotulado = |r: &str, c: pelicano::TextInput<'a, Msg>| column![text(tr(r).to_string()).size(11.5).color(COR_TEXTO_MUTED()), c].spacing(4).width(Length::FILL);
        let dados = column![
            rotulado("Título", campo(String::new(), &o.titulo, |n, v| n.titulo = v)),
            row![
                rotulado("Autor", campo(String::new(), &o.autor, |n, v| n.autor = v)),
                rotulado("Assunto", campo(String::new(), &o.assunto, |n, v| n.assunto = v)),
            ]
            .spacing(12),
            rotulado("Palavras-chave", campo(tr("separadas por vírgula").into(), &o.palavras_chave, |n, v| n.palavras_chave = v)),
        ]
        .spacing(10);
        let leva = column![
            opcao("link", "Links clicáveis", "Sumário, referências e endereços levam ao destino.", o.links, |n, v| n.links = v),
            opcao("sitemap", "Marcadores", "Os títulos na lateral do leitor de PDF.", o.marcadores, |n, v| n.marcadores = v),
            opcao("text-size", "Fontes da tela", "Embutidas no arquivo: o PDF fica igual ao que você vê.", o.fontes_da_tela, |n, v| n.fontes_da_tela = v),
            opcao("eye", "Abrir depois de exportar", "No leitor de PDF do sistema.", o.abrir_depois, |n, v| n.abrir_depois = v),
        ];
        let nome = self.caminho.as_ref().and_then(|c| c.file_name()).map_or_else(|| tr("Documento sem nome").to_string(), |n| n.to_string_lossy().into_owned());
        if o.imprimir {
            use feather_ui::componentes::{botao_icone, lista_tipada};
            use feather_ui::configuracoes::linha;
            // As linhas da janela como as de "O PDF leva": ícone num quadradinho, título, dica e o controle à direita.
            let icone_caixa = |nome: &str| container(icone(nome, 17.)).padding(8u16).style(|_| Style::default().background(COR_AZUL_FUNDO()).border(Border::rounded(9.)));
            let impressora: Element<'a, Msg> = if o.impressoras.is_empty() {
                dlg::aviso("alert-triangle", tr("Nenhuma impressora encontrada no sistema. Exporte em PDF (Ctrl+Shift+P) e imprima por outro programa."))
            } else {
                let atual = o.clone();
                let escolha = lista_tipada("Impressora", &o.impressoras, Some(o.impressora.clone()), move |n: String| {
                    let mut x = atual.clone();
                    x.impressora = n;
                    Msg::OpcoesPdf(x)
                }, 220.);
                let dica = if o.impressoras.first() == Some(&o.impressora) { tr("A padrão do sistema") } else { tr("Escolhida para este documento") };
                row![icone_caixa("printer"), linha(tr("Impressora"), dica, escolha)].spacing(12).align(Align::Center).into()
            };
            let copias = o.copias.trim().parse::<u32>().ok().filter(|c| (1..=999).contains(c));
            let passo = |d: i32| {
                let mut x = o.clone();
                x.copias = (copias.unwrap_or(1) as i32 + d).clamp(1, 999).to_string();
                Msg::OpcoesPdf(x)
            };
            let contador = row![
                botao_icone(feather_ui::icones::icone_traco("minus", 14.), tr("Menos uma cópia"), (copias.unwrap_or(1) > 1).then(|| passo(-1)), false),
                campo(String::new(), &o.copias, |n, v| n.copias = v).width(46),
                botao_icone(feather_ui::icones::icone_traco("plus", 14.), tr("Mais uma cópia"), (copias.unwrap_or(1) < 999).then(|| passo(1)), false),
            ]
            .spacing(6)
            .align(Align::Center);
            let controles = column![
                impressora,
                row![icone_caixa("copy"), linha(tr("Cópias"), tr("Quantas vezes o documento sai inteiro."), contador)].spacing(12).align(Align::Center),
                column![dlg::secao(&tr("Páginas")), paginas].spacing(8),
                column![dlg::secao(&tr("Marca d'água")), marca_dagua].spacing(8),
            ]
            .spacing(14)
            .width(Length::FILL);
            let folhas = crate::pdf::paginas_do_intervalo(&o.paginas, total).unwrap_or_default();
            let corpo = row![self.view_previa_impressao(&folhas, &o.marca), controles].spacing(22);
            let n_paginas = folhas.len();
            let resumo = text(trf("Páginas: {} · Cópias: {}", &[&n_paginas, &copias.unwrap_or(0)])).size(12).color(COR_TEXTO_MUTED());
            let pode = valido && copias.is_some() && !o.impressora.is_empty();
            return Dialogo::new(tr("Imprimir"), corpo)
                .icone("printer")
                .subtitulo(nome)
                .ao_fechar(Msg::Cancelar)
                .largura(880.0)
                .altura_maxima(800.0)
                .topo(70.0)
                .altura_janela(self.tamanho_principal.height)
                .rodape_esquerda(resumo)
                .secundario(tr("cancelar"), Some(Msg::Cancelar))
                .primario(tr("Imprimir"), pode.then_some(Msg::ConfirmarPdf))
                .sobre(base);
        }
        let corpo = column![
            column![dlg::secao(&tr("Páginas")), paginas].spacing(8),
            column![dlg::secao(&tr("Marca d'água")), marca_dagua].spacing(8),
            column![dlg::secao(&tr("Dados do documento")), dados].spacing(8),
            column![dlg::secao(&tr("O PDF leva")), leva].spacing(0),
        ]
        .spacing(18);
        Dialogo::new(tr("Exportar PDF"), corpo)
            .icone("file-export")
            .subtitulo(nome)
            .ao_fechar(Msg::Cancelar)
            .largura(520.0)
            .altura_maxima(800.0)
            .topo(70.0)
            .altura_janela(self.tamanho_principal.height)
            .secundario(tr("cancelar"), Some(Msg::Cancelar))
            .primario(tr("Exportar"), valido.then_some(Msg::ConfirmarPdf))
            .sobre(base)
    }

    /// Refaz a cópia com marca d'água da folha à vista, se a folha ou o texto da marca mudaram.
    fn marcar_previa(&mut self) {
        let Some(o) = self.opcoes_pdf.as_ref().filter(|o| o.imprimir) else { return };
        let folhas = crate::pdf::paginas_do_intervalo(&o.paginas, self.previa.len()).unwrap_or_default();
        let marca = o.marca.trim().to_string();
        let Some(&p) = folhas.get(self.previa_folha.min(folhas.len().saturating_sub(1))) else { return };
        if marca.is_empty() || self.previa_marcada.as_ref().is_some_and(|(q, m, _)| *q == p && *m == marca) {
            return;
        }
        let q = crate::pdf::com_marca(&self.previa[p], &marca);
        self.previa_marcada = Some((p, marca, q));
    }
    /// A prévia da impressão: a folha como sai no papel (com a marca d'água escolhida) e as setas
    /// para passar entre as `folhas` (as páginas do documento que vão sair, contadas do 0).
    fn view_previa_impressao<'a>(&'a self, folhas: &[usize], marca: &str) -> Element<'a, Msg> {
        use feather_ui::componentes::botao_icone;
        const CAIXA: Size = Size { width: 330.0, height: 440.0 };
        let k = self.previa_folha.min(folhas.len().saturating_sub(1));
        let folha: Element<'a, Msg> = match folhas.get(k).and_then(|&p| self.previa.get(p)) {
            Some(q) => {
                let escala = (CAIXA.width / q.largura).min(CAIXA.height / q.altura);
                // A marca d'água vem da cópia feita em `marcar_previa`.
                let q = match &self.previa_marcada {
                    Some((pm, m, marcada)) if Some(pm) == folhas.get(k) && *m == marca.trim() && !m.is_empty() => marcada,
                    _ => q,
                };
                let pagina = crate::pagina::Pagina { quadro: q, visao: &self.inicio.visao, numero: 0, escala, ativa: false, imagens: &self.imagens, arrastando: false, tabelas: Vec::new(), soltas: Vec::new(), solta: None, fantasma: None, alcas: None, editando_faixa: false, cursor_faixa: None };
                container(crate::compat::canvas(crate::inicio::Miniatura(pagina)).width(q.largura * escala).height(q.altura * escala))
                    .style(|_| Style { shadow: Some(Shadow { color: Color::rgb8(0, 0, 0).alpha(0.35), offset: Point::new(0.0, 2.0), blur: 10.0 }), ..Default::default() })
                    .into()
            }
            None => text(tr("Nenhuma página escolhida.")).size(12).color(COR_TEXTO_MUTED()).into(),
        };
        let n = folhas.len();
        let legenda = match folhas.get(k) {
            Some(&p) if n > 0 => trf("Folha {} de {} · página {} do documento", &[&(k + 1), &n, &(p + 1)]),
            _ => String::new(),
        };
        let setas = row![
            botao_icone(feather_ui::icones::icone_traco("chevron-left", 14.), tr("Folha anterior"), (k > 0).then(|| Msg::PreviaFolha(k - 1)), false),
            text(legenda).size(11.5).color(COR_TEXTO_MUTED()).width(Length::FILL).align_x(Align::Center),
            botao_icone(feather_ui::icones::icone_traco("chevron-right", 14.), tr("Próxima folha"), (k + 1 < n).then(|| Msg::PreviaFolha(k + 1)), false),
        ]
        .align(Align::Center)
        .width(CAIXA.width + 24.0);
        column![
            container(folha).width(CAIXA.width + 24.0).height(CAIXA.height + 24.0).center().style(|_| Style::default().background(COR_MESA()).border(Border::rounded(10.))),
            setas,
        ]
        .spacing(8)
        .into()
    }

    /// "Salvar as alterações?" por cima do documento (que continua à vista), no diálogo da suíte:
    /// o que se perde, e as três saídas; descartar fica à esquerda, longe do Salvar.
    fn view_salvar_pendente<'a>(&'a self, destino: &Destino, base: Element<'a, Msg>) -> Element<'a, Msg> {
        use feather_ui::dialogo::{self as dlg, Dialogo};
        let nome = self.caminho.as_ref().and_then(|c| c.file_name()).map_or_else(|| tr("Documento sem nome").to_string(), |n| n.to_string_lossy().into_owned());
        let frase = match destino {
            Destino::Novo | Destino::Modelo(_) | Destino::MeuModelo(_) => tr("Antes de criar um documento novo, salve o que você mudou neste. Se descartar, as alterações se perdem."),
            Destino::Abrir | Destino::AbrirCaminho(_) => tr("Antes de abrir outro arquivo, salve o que você mudou neste. Se descartar, as alterações se perdem."),
            Destino::Fechar(_) => tr("Antes de fechar, salve o que você mudou neste documento. Se descartar, as alterações se perdem."),
        };
        Dialogo::new(tr("Salvar as alterações?"), text(frase).size(13).color(feather_ui::tema::COR_TEXTO()))
            .icone("device-floppy")
            .subtitulo(nome)
            .ao_fechar(Msg::Cancelar)
            .largura(460.0)
            .topo(170.0)
            .altura_janela(self.tamanho_principal.height)
            .rodape_esquerda(dlg::botao_secundario(tr("descartar"), Some(Msg::Descartar)))
            .secundario(tr("cancelar"), Some(Msg::Cancelar))
            .primario(tr("salvar"), Some(Msg::SalvarEContinuar))
            .sobre(base)
    }
    /// Depois de um clique simples: num campo de formulário do Word, a caixa marca ou desmarca, a
    /// lista e a data abrem a janela de escolher, e o texto de exemplo fica selecionado para digitar por cima.
    fn clicar_campo(&mut self) {
        use featherdocs_core::controle::TipoDeControle as T;
        if self.sessao.controle_alternar().is_some() {
            self.atualizar();
            return;
        }
        let Some((c, atual)) = self.sessao.controle_no_cursor() else { return };
        let vazio = self.sessao.controle_vazio();
        match c.tipo {
            T::Lista | T::Combinacao | T::Data => {
                let texto = if vazio { String::new() } else { atual };
                self.arrastando = false;
                self.campo_aberto = Some((c, texto));
            }
            T::Texto | T::TextoRico if vazio => {
                self.sessao.controle_selecionar();
            }
            _ => {}
        }
    }
    /// A janela do campo de formulário: os itens da lista, ou a data digitada (com "Hoje").
    fn view_campo<'a>(&'a self, c: &'a featherdocs_core::controle::InfoControle, texto: &'a str, base: Element<'a, Msg>) -> Element<'a, Msg> {
        use feather_ui::dialogo::Dialogo;
        use featherdocs_core::controle::TipoDeControle as T;
        let titulo = if c.titulo.is_empty() { tr("Campo do formulário").to_string() } else { c.titulo.clone() };
        let mut corpo = column![].spacing(6);
        if c.tipo == T::Data {
            let (a, m, d) = hoje();
            corpo = corpo.push(text(tr("Data (dia/mês/ano)")).size(12).color(COR_TEXTO_MUTED()));
            corpo = corpo.push(row![
                text_input("dd/mm/aaaa", texto.to_owned()).id("campo0").on_input(Msg::CampoTexto).on_submit(Msg::CampoOk).padding([6u16, 8]).size(13).width(Length::Fixed(160.)),
                button(text(tr("Hoje")).size(12)).on_press(Msg::CampoTexto(format!("{d:02}/{m:02}/{a}"))).style(estilo_botao_secundario),
            ].spacing(8).align(Align::Center));
        } else {
            for (mostrado, _) in &c.itens {
                let marcado = mostrado == texto;
                corpo = corpo.push(
                    button(row![icone(if marcado { "circle-check" } else { "circle" }, 15.), text(mostrado.clone()).size(13)].spacing(8).align(Align::Center))
                        .width(Length::FILL).padding([6, 10]).style(estilo_botao_pequeno(marcado))
                        .on_press(Msg::CampoEscolher(mostrado.clone())),
                );
            }
            if c.tipo == T::Combinacao {
                corpo = corpo.push(text(tr("Ou escreva outro valor")).size(12).color(COR_TEXTO_MUTED()));
                corpo = corpo.push(text_input("", texto.to_owned()).id("campo0").on_input(Msg::CampoTexto).on_submit(Msg::CampoOk).padding([6u16, 8]).size(13));
            }
        }
        let mut d = Dialogo::new(titulo, scrollable(corpo).height(Length::Shrink))
            .icone(if c.tipo == T::Data { "clock" } else { "list" })
            .subtitulo(tr("Campo do formulário").to_string())
            .ao_fechar(Msg::CampoFechar)
            .largura(380.0)
            .topo(170.0)
            .altura_janela(self.tamanho_principal.height)
            .secundario(tr("cancelar"), Some(Msg::CampoFechar));
        if c.tipo != T::Lista {
            d = d.primario(tr("OK"), Some(Msg::CampoOk));
        }
        d.sobre(base)
    }
    /// O diálogo de editar a nota desenhada em (x, y) da página, se houver uma ali.
    fn nota_em(&self, pagina: usize, x: f32, y: f32) -> Option<crate::dialogos::Tipo> {
        let pos = self.sessao.nota_no_ponto(pagina, x, y)?;
        let fim = self.sessao.nota_info(&pos).ok()?.fim;
        Some(crate::dialogos::Tipo::EditarNota(pos, fim))
    }
    /// Segue um link: interno vai ao bloco; web e e-mail abrem no programa do sistema
    /// (só por Ctrl+clique, pedido explícito da pessoa).
    fn seguir_link(&mut self, link: &str) {
        if let Some(id) = featherdocs_core::referencias::destino_do_link(link) {
            self.sessao.ir_para_bloco(id);
            return;
        }
        let externo = ["http://", "https://", "mailto:"].iter().any(|p| link.starts_with(p));
        if !externo {
            self.status = trf("Link sem destino que eu saiba abrir: {}", &[&link]);
            return;
        }
        let r = abrir_no_sistema(link.as_ref());
        self.status = match r {
            Ok(_) => trf("Abrindo {}", &[&link]),
            Err(e) => trf("Não consegui abrir o link: {}", &[&e]),
        };
    }
    /// A largura da janela principal (a faixa decide o que encolhe por ela).
    pub(crate) fn largura_janela(&self) -> f32 {
        self.tamanho_principal.width
    }
    pub(crate) fn tamanho_janela(&self) -> Size {
        self.tamanho_principal
    }
    /// O último ponto do mouse sobre a faixa (o menu da caneta abre abaixo dele).
    pub(crate) fn ponteiro_da_faixa(&self) -> Point {
        self.ponteiro_faixa
    }
    /// Um menu que desce da faixa, logo abaixo dela, alinhado onde o botão foi clicado.
    fn view_menu_faixa<'a>(&'a self, base: Element<'a, Msg>, menu: faixa::MenuFaixa) -> Element<'a, Msg> {
        use faixa::MenuFaixa as M;
        // Menus clássicos (faixa recolhida): a lista desce da barra; a barra fica livre para o mouse
        // passar de um título a outro.
        if let M::Classico(m, sub) = menu {
            let topo = crate::menu_classico::ALTURA_BARRA - 2.;
            let painel = crate::menu_classico::painel(self, m, sub, self.tamanho_principal.height - 160.);
            return pelicano::stack![
                base,
                column![Space::new(0., topo), pelicano::mouse_area(Space::new(Length::FILL, Length::FILL))
                    .on_press(Msg::MenuFaixa(None)).on_right_press(Msg::MenuFaixa(None))],
                container(painel).padding(Padding { top: topo, left: crate::menu_classico::esquerda(m, self.tamanho_principal.width), ..Padding::ZERO }),
            ]
            .into();
        }
        // Abaixo da faixa (as abas ≈ 31 px mais a faixa, 106 px), sem passar da borda direita.
        if let M::Cor(alvo) = menu {
            let painel = feather_ui::seletor_cor::painel(crate::cor_ui::titulo(alvo), &crate::cor_ui::cor_de(self, alvo), self.cor_hsva, &self.cor_hex)
                .map(Msg::SeletorCor);
            let esquerda = (self.ponto_menu_faixa.x - 24.).min(self.tamanho_principal.width - 270.).max(4.);
            return pelicano::stack![
                base,
                pelicano::mouse_area(Space::new(Length::FILL, Length::FILL))
                    .on_press(Msg::MenuFaixa(None))
                    .on_right_press(Msg::MenuFaixa(None)),
                container(pelicano::opaque(painel)).padding(Padding { top: 138., left: esquerda, ..Padding::ZERO }),
            ]
            .into();
        }
        let conteudo = match menu {
            M::Quebras => faixa::menu_quebras(),
            M::Estilos => faixa::menu_estilos(self),
            M::Grupo(i) => faixa::menu_grupo(self, i),
            M::Marcadores | M::Numeracao | M::Entrelinha | M::Bordas => faixa::menu_paragrafo(self, menu),
            _ => faixa::menu_pagina(self, menu),
        };
        // As abas (≈ 31 px) mais a faixa (106 px): o menu começa na borda de baixo da faixa.
        let topo = 138.;
        // A galeria aberta cobre a fechada (como no Word): a borda direita fica no botão que a abriu.
        let esquerda = match menu {
            M::Estilos => (self.ponto_menu_faixa.x + 24. - faixa::LARGURA_GALERIA_ABERTA).max(4.),
            // O grupo aberto não passa da borda direita da janela.
            M::Grupo(_) => (self.ponto_menu_faixa.x - 24.).min(self.tamanho_principal.width - 480.).max(4.),
            _ => (self.ponto_menu_faixa.x - 24.).max(4.),
        };
        pelicano::stack![
            base,
            pelicano::mouse_area(Space::new(Length::FILL, Length::FILL))
                .on_press(Msg::MenuFaixa(None))
                .on_right_press(Msg::MenuFaixa(None)),
            container(container(conteudo).padding(4u16).style(estilo_popup_menu))
                .padding(Padding { top: topo, left: esquerda, ..Padding::ZERO }),
        ]
        .into()
    }
    fn view_contexto<'a>(&'a self, base: Element<'a, Msg>, ponto: Point) -> Element<'a, Msg> {
        // Quantas linhas o menu tem, para ele caber na janela (as de `item` e as montadas à parte).
        let linhas = std::cell::Cell::new(0usize);
        let item = |ic: &str, rotulo: &str, m: Msg| -> Element<'a, Msg> {
            linhas.set(linhas.get() + 1);
            button(row![icone(ic, 15.), text(tr(rotulo).to_string()).size(12)].spacing(8).align(Align::Center))
                .width(Length::FILL).padding([5, 10])
                .style(estilo_botao_pequeno(false))
                .on_press(Msg::DoMenu(Box::new(m)))
                .into()
        };
        let mut col = column![].spacing(1);
        // A palavra errada sob o clique: as sugestões (sem tradução: são palavras do texto) e aceitar.
        if let Some((palavra, sugestoes)) = &self.contexto_ortografia {
            // O deslize ("de de", espaço duplo) não é palavra: "Ignorar" em vez de ir para o dicionário.
            let deslize = featherdocs_core::ortografia::correcao(palavra).is_some();
            for s in sugestoes {
                let rotulo = match s.as_str() {
                    " " if deslize => tr("Deixar um espaço só").to_string(),
                    _ if deslize => trf("Corrigir para “{}”", &[s]),
                    _ => s.clone(),
                };
                col = col.push(
                    button(row![icone("spellcheck", 15.), text(rotulo).size(12)].spacing(8).align(Align::Center))
                        .width(Length::FILL).padding([5, 10])
                        .style(estilo_botao_pequeno(false))
                        .on_press(Msg::DoMenu(Box::new(Msg::OrtografiaTrocar(s.clone())))),
                );
            }
            if sugestoes.is_empty() {
                col = col.push(container(text(tr("Sem sugestões")).size(12).color(COR_TEXTO_MUTED())).padding([5, 10]));
            }
            col = col.push(item("plus", tr(if deslize { "Ignorar" } else { "Adicionar ao dicionário" }), Msg::OrtografiaAceitar(palavra.clone())));
        }
        // Os sinônimos da palavra sob o clique (palavras do texto: sem tradução).
        if let Some((palavra, sinonimos)) = &self.contexto_sinonimos {
            col = col.push(container(text(trf("Sinônimos de “{}”", &[palavra])).size(11).color(COR_TEXTO_MUTED())).padding([4, 10]));
            for s in sinonimos {
                col = col.push(
                    button(row![icone("list", 15.), text(s.clone()).size(12)].spacing(8).align(Align::Center))
                        .width(Length::FILL).padding([5, 10])
                        .style(estilo_botao_pequeno(false))
                        .on_press(Msg::DoMenu(Box::new(Msg::SinonimoTrocar(s.clone())))),
                );
            }
        }
        col = col
            .push(item("cut", tr("Recortar"), Msg::Comando(Comando::Recortar)))
            .push(item("copy", tr("Copiar"), Msg::Comando(Comando::Copiar)))
            .push(item("clipboard", tr("Colar"), Msg::Comando(Comando::Colar)))
            .push(item("clipboard", tr("Colar sem formatação"), Msg::Comando(Comando::ColarSemFormatacao)));
        if self.visao.formato.tabela.is_some() {
            col = col.push(item("table", tr("Copiar tabela como planilha"), Msg::Comando(Comando::TabelaCopiarPlanilha)));
        }
        if self.sessao.link_no_cursor().is_some() {
            col = col
                .push(item("link-open", tr("Abrir link"), Msg::AbrirLink))
                .push(item("link", tr("Editar link"), Msg::FormAbrir(crate::dialogos::Tipo::Link)))
                .push(item("link-remove", tr("Remover link"), Msg::FormRemoverLink));
        } else {
            col = col.push(item("link", tr("Link…"), Msg::FormAbrir(crate::dialogos::Tipo::Link)));
        }
        if let Some(k) = self.figura_contexto {
            col = col.push(item("photo", tr("Colocar no texto"), Msg::FiguraNoTexto(k)));
        }
        if let Some(tipo) = self.nota_contexto {
            col = col.push(item("text-box", tr("Editar nota…"), Msg::FormAbrir(tipo)));
        }
        col = col
            .push(item("comentario", tr("Novo comentário…"), Msg::FormAbrir(crate::dialogos::Tipo::Comentario)));
        let bloco = self.sessao.cursor().foco.bloco;
        if self.sessao.documento().blocos.iter().any(|b| b.id == bloco && matches!(b.conteudo, featherdocs_core::modelo::Conteudo::Imagem { .. })) {
            col = col.push(item("photo", tr("Texto alternativo…"), Msg::FormAbrir(crate::dialogos::Tipo::TextoAlternativo(bloco))));
            col = col.push(item("lock", tr("Fixar na página"), Msg::FixarImagem(bloco)));
            if faixa::em_grafico(self) {
                col = col.push(item("chart-bar", tr("Editar dados do gráfico…"), Msg::EditarGrafico));
            }
        }
        col = col
            .push(item("clear", tr("Limpar formatação"), Msg::Comando(Comando::LimparFormatacao)));
        if self.visao.formato.tabela.is_some() {
            col = col
                .push(item("plus", tr("Inserir linha"), Msg::Comando(Comando::TabelaEstrutura("linha+"))))
                .push(item("plus", tr("Inserir coluna"), Msg::Comando(Comando::TabelaEstrutura("coluna+"))))
                .push(item("minus", tr("Excluir linha"), Msg::Comando(Comando::TabelaEstrutura("linha-"))))
                .push(item("minus", tr("Excluir coluna"), Msg::Comando(Comando::TabelaEstrutura("coluna-"))))
                .push(item("trash", tr("Excluir tabela"), Msg::Comando(Comando::TabelaExcluir)))
                .push(item("table", tr("Abrir no FeatherSheet"), Msg::TabelaNaPlanilha));
        }
        // O menu não passa da borda da janela: perto dela, abre para cima ou para a esquerda.
        // shortcut: altura estimada pelos itens (cerca de 27 px cada); medir o widget se o estilo mudar.
        let extras = self.contexto_ortografia.as_ref().map_or(0, |(_, s)| s.len().max(1)) + self.contexto_sinonimos.as_ref().map_or(0, |(_, s)| s.len() + 1);
        let itens = linhas.get() + extras;
        let menu = container(col).width(220).padding(4).style(estilo_popup_menu);
        let janela = self.tamanho_janela();
        let altura = itens as f32 * 27. + 10.;
        let topo = ponto.y.min(janela.height - altura - 8.).max(0.);
        let esquerda = ponto.x.min(janela.width - 228.).max(0.);
        pelicano::stack![
            base,
            pelicano::mouse_area(Space::new(Length::FILL, Length::FILL))
                .on_press(Msg::FecharContexto)
                .on_right_press(Msg::FecharContexto),
            // Opaco: o clique no vão entre os itens não chega à área de fechar, embaixo.
            container(pelicano::opaque(menu)).padding(Padding { top: topo, left: esquerda, ..Padding::ZERO }),
        ]
        .into()
    }
    /// O que o `view` refaria a cada quadro, guardado até a versão do documento mudar (as versões
    /// de dois documentos nunca coincidem, então abrir outro arquivo também refaz).
    fn pela_versao<T: Clone>(&self, guardado: &std::cell::RefCell<Option<(u64, T)>>, fazer: impl FnOnce() -> T) -> T {
        let v = self.sessao.versao();
        let mut g = guardado.borrow_mut();
        match g.as_ref() {
            Some((k, t)) if *k == v => t.clone(),
            _ => g.insert((v, fazer())).1.clone(),
        }
    }
    /// A contagem da seleção (ou do documento, sem seleção), guardada por versão e cursor.
    fn contagem_atual(&self) -> featherdocs_core::insercao::Contagem {
        let chave = (self.sessao.versao(), *self.sessao.cursor());
        let mut guardada = self.contagem.borrow_mut();
        match guardada.as_ref() {
            Some((v, k, c)) if (*v, *k) == chave => c.clone(),
            _ => guardada.insert((chave.0, chave.1, self.sessao.contagem())).2.clone(),
        }
    }
    fn view_revisao(&self) -> Element<'_, Msg> {
        use feather_ui::dialogo as dlg;
        let c = self.contagem_atual();
        let mut col = column![
            row![text(tr("Revisão")).size(16), horizontal_space(),
                feather_ui::componentes::botao_icone(icone("x", 14.), tr("Fechar painel"), Some(Msg::Comando(Comando::PainelRevisao)), false)],
            self.view_conferencia(&c),
            dlg::secao(tr(if c.selecao { "Estatísticas da seleção" } else { "Estatísticas" })),
            dlg::grade_rotulo_valor(vec![
                (tr("Páginas").into(), c.paginas.to_string()),
                (tr("Palavras").into(), c.palavras.to_string()),
                (tr("Caracteres").into(), c.caracteres.to_string()),
                (tr("Sem espaços").into(), c.caracteres_sem_espaco.to_string()),
                (tr("Parágrafos").into(), c.paragrafos.to_string()),
                (tr("Linhas").into(), c.linhas.to_string()),
                // Ritmos médios em português: lendo em silêncio uns 200 por minuto, falando uns 130.
                (tr("Tempo de leitura").into(), trf("{} min", &[&c.palavras.div_ceil(200)])),
                (tr("Tempo de fala").into(), trf("{} min", &[&c.palavras.div_ceil(130)])),
            ], 2),
            button(text(match (self.meta_palavras(), self.meta_caracteres()) {
                (Some(m), _) if !c.selecao => trf("Meta: {} palavras (faltam {})", &[&m, &(m as usize).saturating_sub(c.palavras)]),
                (None, Some(m)) if !c.selecao => trf("Meta: {} caracteres (faltam {})", &[&m, &(m as usize).saturating_sub(c.caracteres)]),
                _ => tr("Definir meta de palavras…").into(),
            }).size(12)).on_press(Msg::FormAbrir(crate::dialogos::Tipo::MetaDePalavras)).style(estilo_botao_secundario),
            dlg::secao(tr("Comentários")),
        ].spacing(8);
        let comentarios = self.pela_versao(&self.comentarios_guardados, || self.sessao.comentarios());
        if comentarios.is_empty() {
            col = col.push(text(tr("Nenhum comentário.")).size(12).color(COR_TEXTO_MUTED()));
        }
        for k in comentarios {
            let mut cartao = column![
                text(format!("{} · p. {}", if k.autor.is_empty() { tr("Comentário") } else { &k.autor }, k.pagina)).size(11).color(COR_TEXTO_MUTED()),
                text(format!("“{}”", k.trecho)).size(11).color(COR_TEXTO_MUTED()),
                text(k.texto.clone()).size(13),
            ].spacing(3);
            if k.resolvido && !k.resolvido_por.is_empty() {
                cartao = cartao.push(text(trf("Resolvido por {} em {}", &[&k.resolvido_por, &k.resolvido_quando])).size(11).color(COR_TEXTO_MUTED()));
            }
            for r in &k.respostas {
                cartao = cartao.push(container(text(r.texto.clone()).size(12)).padding(Padding { left: 14.0, ..Padding::ZERO }));
            }
            cartao = cartao.push(row![
                feather_ui::componentes::botao_icone(icone("search", 14.), tr("Ir ao trecho"), Some(Msg::ComentarioIr(k.id)), false),
                feather_ui::componentes::botao_icone(icone("pencil", 14.), tr("Editar comentário"), Some(Msg::FormAbrir(crate::dialogos::Tipo::EditarComentario(k.id))), false),
                feather_ui::componentes::botao_icone(icone("message-circle", 14.), tr("Responder"), Some(Msg::FormAbrir(crate::dialogos::Tipo::Resposta(k.id))), false),
                feather_ui::componentes::botao_icone(icone("check", 14.), tr(if k.resolvido { "Reabrir" } else { "Resolver" }), Some(Msg::ComentarioResolver(k.id, !k.resolvido)), k.resolvido),
                feather_ui::componentes::botao_icone(icone("trash", 14.), tr("Excluir comentário"), Some(Msg::ComentarioExcluir(k.id)), false),
            ].spacing(2));
            col = col.push(container(cartao).padding(8).width(Length::FILL).style(dlg::estilo_bloco));
        }
        col = col.push(dlg::secao(tr("Alterações sugeridas")));
        let revisoes = self.pela_versao(&self.revisoes_guardadas, || self.sessao.revisoes());
        if revisoes.is_empty() {
            col = col.push(text(tr("Nenhuma alteração sugerida.")).size(12).color(COR_TEXTO_MUTED()));
        }
        for r in revisoes {
            let tipo = match r.tipo {
                featherdocs_core::modelo::TipoDeRevisao::Insercao => "Inserido",
                featherdocs_core::modelo::TipoDeRevisao::Remocao => "Removido",
                featherdocs_core::modelo::TipoDeRevisao::Formatacao => "Formatado",
            };
            col = col.push(
                button(column![
                    text(format!("{tipo}{}", if r.autor.is_empty() { String::new() } else { format!(" · {}", r.autor) })).size(11).color(COR_TEXTO_MUTED()),
                    text(r.texto).size(12),
                ].spacing(2))
                .width(Length::FILL).padding([6, 8])
                .style(estilo_botao_pequeno(false))
                .on_press(Msg::IrBloco(r.bloco)),
            );
        }
        container(scrollable(col.padding(14)))
            .width(300)
            .height(Length::FILL)
            .style(estilo_painel_miniaturas)
            .into()
    }
    /// A seção "Antes de entregar" do painel de revisão, depois de Revisão → Conferir.
    fn view_conferencia(&self, c: &featherdocs_core::insercao::Contagem) -> Element<'_, Msg> {
        use feather_ui::dialogo as dlg;
        use featherdocs_core::conferir::TipoDePendencia as T;
        let Some(lista) = &self.conferencia else { return column![].into() };
        let mut col = column![dlg::secao(tr("Antes de entregar"))].spacing(4);
        let curto = |t: &str| if t.chars().count() > 50 { format!("{}…", t.chars().take(49).collect::<String>()) } else { t.to_string() };
        for (i, p) in lista.iter().enumerate() {
            let (nome, frase) = match p.tipo {
                T::Referencia => ("link-off", tr("Referência cruzada para algo que sumiu").to_string()),
                T::CitacaoSemFonte => ("alert-triangle", trf("Citação de “{}” sem fonte cadastrada", &[&p.detalhe])),
                T::FonteNaoCitada => ("info-circle", trf("Fonte “{}” cadastrada e nunca citada", &[&p.detalhe])),
                T::Comentario => ("message-circle", trf("Comentário aberto: {}", &[&curto(&p.detalhe)])),
                T::Alteracao => ("edit", trf("{} alterações sugeridas sem aceitar ou rejeitar", &[&p.vezes])),
                T::TituloVazio => ("alert-triangle", tr("Título sem texto").to_string()),
                T::FraseLonga => ("text-wrap", trf("Frase longa ({} palavras): {}…", &[&p.vezes, &p.detalhe])),
                T::Ortografia if p.vezes > 1 => ("pencil", trf("Palavra desconhecida: {} ({} vezes)", &[&p.detalhe, &p.vezes])),
                T::Ortografia => ("pencil", trf("Palavra desconhecida: {}", &[&p.detalhe])),
                T::AbntPapel => ("file-export", tr("ABNT: o papel não é A4").to_string()),
                T::AbntMargens => ("square", trf("ABNT: margens {} cm (superior / direita / inferior / esquerda); o pedido é 3 / 2 / 2 / 3", &[&p.detalhe])),
                T::AbntFonte => ("text-size", trf("ABNT: {} parágrafos do texto com fonte {} pt; o pedido é 12", &[&p.vezes, &p.detalhe])),
                T::AbntEntrelinha => ("line-height", trf("ABNT: {} parágrafos do texto com entrelinha {}; o pedido é 1,5", &[&p.vezes, &p.detalhe])),
                T::AbntCitacao => ("alert-triangle", trf("ABNT: {} citações longas sem o recuo de 4 cm", &[&p.vezes])),
                T::Gramatica => {
                    let certo = featherdocs_core::ortografia::correcao(&p.detalhe).unwrap_or_default();
                    let frase = trf("“{}”: o certo é “{}”", &[&p.detalhe, &certo]);
                    ("pencil", if p.vezes > 1 { trf("{} ({} vezes)", &[&frase, &p.vezes]) } else { frase })
                }
                T::Deslize => {
                    let o_que = if p.detalhe.trim().is_empty() {
                        tr("Espaço duplo entre palavras").to_string()
                    } else if p.detalhe.starts_with(' ') {
                        trf("Espaço antes de “{}”", &[&p.detalhe.trim()])
                    } else {
                        trf("Palavra repetida: {}", &[&p.detalhe])
                    };
                    ("pencil", if p.vezes > 1 { trf("{} ({} vezes)", &[&o_que, &p.vezes]) } else { o_que })
                }
            };
            let linha = row![icone(nome, 14.), text(frase).size(12).width(Length::FILL)].spacing(6).align(Align::Center);
            col = col.push(button(linha).width(Length::FILL).padding([5, 8]).style(estilo_botao_pequeno(false)).on_press_maybe(p.lugar.is_some().then_some(Msg::PendenciaIr(i))));
        }
        let falta_meta = self.meta_palavras().map(|m| m as usize).filter(|&m| c.palavras < m && !c.selecao);
        if let Some(m) = falta_meta {
            col = col.push(row![icone("sum", 14.), text(trf("Faltam {} palavras para a meta de {}", &[&(m - c.palavras), &m])).size(12)].spacing(6).padding([5, 8]));
        }
        let falta_car = self.meta_caracteres().map(|m| m as usize).filter(|&m| c.caracteres < m && !c.selecao);
        if let Some(m) = falta_car {
            col = col.push(row![icone("sum", 14.), text(trf("Faltam {} caracteres para a meta de {}", &[&(m - c.caracteres), &m])).size(12)].spacing(6).padding([5, 8]));
        }
        if lista.is_empty() && falta_meta.is_none() && falta_car.is_none() {
            col = col.push(text(tr("Nada pendente: o documento está pronto para entregar.")).size(12).color(COR_TEXTO_MUTED()));
        }
        let abnt = button(row![icone(if self.config.conferir_abnt { "checkbox" } else { "square" }, 14.), text(tr("Regras da ABNT")).size(12)].spacing(6).align(Align::Center))
            .padding([4, 8]).style(estilo_botao_pequeno(self.config.conferir_abnt)).on_press(Msg::Comando(Comando::ConferirAbnt));
        col.push(row![button(text(tr("Conferir de novo")).size(12)).on_press(Msg::Comando(Comando::Conferir)).style(estilo_botao_secundario), abnt].spacing(8).align(Align::Center)).into()
    }
    /// Configurações → LaTeX (`f` = 0) ou Markdown (1): o painel de código de cada um.
    fn view_config_codigo(&self, f: usize) -> Element<'_, Msg> {
        let temas = painel_codigo::TEMAS.iter().enumerate().fold(column![].spacing(4), |itens, (i, nome)| {
            // A amostra: um quadradinho de cada cor do tema, ao lado do nome.
            let amostra = painel_codigo::cores_do_tema(i).iter().fold(row![].spacing(2), |r, c| {
                let c = *c;
                r.push(container(Space::new(10u16, 10u16)).style(move |_t| Style::default().background(c)))
            });
            itens.push(button(row![amostra, text(*nome).size(12.5)].spacing(8).align(Align::Center)).padding([6, 12]).width(220)
                .style(estilo_botao_pequeno(self.config.tema_codigo[f] == i)).on_press(Msg::TemaCodigo(f, i)))
        });
        column![
            feather_ui::configuracoes::linha(tr("Números de linha"), tr("À esquerda do painel de código."),
                toggler("", self.config.numeros_de_linha[f]).on_toggle(move |v| Msg::NumerosDeLinha(f, v))),
            feather_ui::configuracoes::linha(tr("Tema do código"), tr("As cores do realce de sintaxe."), temas),
        ].spacing(10).into()
    }

    fn view_configuracoes(&self) -> Element<'_, Msg> {
        let secoes = ["Aparência", "Exibição", "Documento", "LaTeX", "Markdown", "Salvamento", "Atalhos", "Sobre"];
        let menu = feather_ui::configuracoes::menu(
            tr("Configurações"),
            secoes.iter().enumerate().map(|(i, nome)| (
                tr(nome).to_owned(),
                self.config_secao == i as u8,
                Msg::ConfigSecao(i as u8),
            )),
        );
        let opcao = |rotulo: &str, ativa: bool, mensagem: Msg| {
            button(text(rotulo.to_owned()).size(12.5)).padding([6, 13])
                .style(estilo_botao_pequeno(ativa)).on_press(mensagem)
        };
        let cores = ACENTOS.iter().enumerate().fold(row![].spacing(8), |itens, (i, (nome, _, _))| {
            itens.push(opcao(nome, self.config.acento == i, Msg::Acento(i)))
        });
        let corpo: Element<'_, Msg> = match self.config_secao {
            0 => column![
                feather_ui::configuracoes::linha(tr("Tema"), tr("Automático usa a aparência do sistema na abertura."),
                    row![
                        opcao(tr("Automático"), self.config.tema_auto, Msg::TemaAuto),
                        opcao(tr("Claro"), !self.config.tema_auto && !self.config.escuro, Msg::Escuro(false)),
                        opcao(tr("Escuro"), !self.config.tema_auto && self.config.escuro, Msg::Escuro(true))
                    ].spacing(4)),
                feather_ui::configuracoes::linha(tr("Idioma"), tr("Idioma dos menus, da faixa e das janelas."),
                    crate::localidade::IDIOMAS.iter().fold(row![].spacing(4), |itens, (codigo, nome)| {
                        itens.push(opcao(nome, crate::localidade::atual() == *codigo, Msg::Idioma(codigo)))
                    })),
                feather_ui::configuracoes::linha(tr("Cor de destaque"), tr("Acento para botões, abas e seleção."), cores),
                feather_ui::configuracoes::linha(tr("Logotipo"), tr("Azul de fábrica ou cor escolhida"),
                    opcao(tr("Restaurar azul padrão"), false, Msg::LogoPadrao)),
                feather_ui::configuracoes::linha(tr("Barra de título integrada"), tr("Minimizar, maximizar e fechar na barra própria. Aplica-se na próxima abertura."),
                    toggler("", self.config.barra_propria).on_toggle(Msg::BarraPropria)),
            ].spacing(10).into(),
            1 => column![
                feather_ui::configuracoes::linha(tr("Faixa de opções"), tr("Ctrl+F1 mostra ou recolhe a faixa."),
                    toggler("", !self.config.faixa_recolhida).on_toggle(|_| Msg::AlternarFaixa)),
                feather_ui::configuracoes::linha(tr("Estrutura"), tr("Painel com os títulos do documento."),
                    toggler("", self.config.estrutura).on_toggle(|_| Msg::Comando(Comando::Estrutura))),
                feather_ui::configuracoes::linha(tr("Marcas de formatação"), tr("Mostrar os símbolos invisíveis de edição."),
                    toggler("", self.sessao.marcas()).on_toggle(|_| Msg::Comando(Comando::Marcas))),
            ].spacing(10).into(),
            2 => column![
                feather_ui::configuracoes::linha(tr("Documento aberto"), tr("Papel e paginação calculados pelo motor Rust."),
                    text({
                        let papel = crate::faixa::PAPEIS.iter().find(|p| p.0 == self.sessao.papel()).map_or("Personalizado", |p| p.1);
                        let n = self.sessao.total_de_paginas();
                        trf(if n == 1 { "{} · {} página" } else { "{} · {} páginas" }, &[&tr(papel), &n])
                    }).size(12.5)),
                feather_ui::configuracoes::linha(tr("Papel dos documentos novos"), tr("Vale para Novo (Ctrl+N); o documento aberto não muda."),
                    row![
                        opcao("A4", self.config.papel_novo != "carta", Msg::PapelNovo("a4")),
                        opcao(tr("Carta"), self.config.papel_novo == "carta", Msg::PapelNovo("carta")),
                    ].spacing(4)),
                feather_ui::configuracoes::linha(tr("Avisos ao abrir .docx"), tr("Mostrar o que não aparece igual ao Word (macros, objetos, imagens giradas)."),
                    toggler("", self.config.avisos_docx).on_toggle(Msg::AvisosDocx)),
            ].spacing(10).into(),
            3 | 4 => self.view_config_codigo(usize::from(self.config_secao - 3)),
            5 => column![
                feather_ui::configuracoes::linha(tr("Arquivo nativo"), tr("O FeatherDocs salva localmente em .fdoz."),
                    text(tr(if self.sessao.sujo() { "Alterações pendentes" } else { "Salvo" })).size(12.5)),
                feather_ui::configuracoes::linha(tr("Salvar"), tr("Também é possível exportar para Word, Markdown e LaTeX."),
                    opcao(tr("Salvar agora"), false, Msg::Comando(Comando::Salvar))),
                feather_ui::configuracoes::linha(tr("Recuperação automática"), tr("Guarda uma cópia do documento não salvo, oferecida ao abrir depois de uma queda."),
                    toggler("", self.config.recuperacao).on_toggle(Msg::Recuperacao)),
                feather_ui::configuracoes::linha(tr("Intervalo da cópia"), tr("De quanto em quanto tempo, enquanto houver mudança."),
                    [(10, "10 s"), (20, "20 s"), (60, "1 min"), (300, "5 min")].into_iter().fold(row![].spacing(4), |itens, (seg, nome)| {
                        itens.push(opcao(nome, self.config.intervalo_recuperacao == seg, Msg::IntervaloRecuperacao(seg)))
                    })),
            ].spacing(10).into(),
            6 => {
                let mut col = column![
                    feather_ui::configuracoes::linha(tr("Personalizar atalhos"),
                        tr("Clique numa combinação e pressione a nova. Esc cancela. F1, F12 e Ctrl+F1 são da suíte."),
                        opcao(tr("Restaurar padrões"), false, Msg::RestaurarAtalhos)),
                ].spacing(0);
                for &(id, rotulo, padrao) in crate::atalhos::ATALHOS {
                    let capturando = self.atalho_captura == Some(id);
                    let atual = crate::atalhos::atual(&self.config.atalhos, id);
                    col = col.push(feather_ui::configuracoes::linha(tr(rotulo), &trf("Padrão: {}", &[&padrao]),
                        button(text(if capturando { tr("Pressione as teclas…") } else { atual }.to_owned()).size(12))
                            .padding([7, 12]).width(Length::Fixed(160.)).style(estilo_botao_pequeno(true)).on_press(Msg::CapturarAtalho(id))));
                }
                col.into()
            }
            _ => column![
                text(tr("FeatherDocs")).size(22),
                text(tr("Editor de documentos da suíte FeatherWorks, nativo em Rust.")),
                text(tr("Arquivos e operações são locais. Não há conta, telemetria ou envio automático de conteúdo.")),
                text(tr("Tema, botões, menus e configurações vêm da biblioteca feather-ui.")),
                button(text(tr("Enviar opinião…")).size(12.5)).padding([6, 13]).style(estilo_botao_pequeno(true)).on_press(Msg::OpiniaoAbrir),
            ].spacing(12).into(),
        };
        feather_ui::configuracoes::tela(
            menu,
            secoes[self.config_secao.min(7) as usize],
            corpo,
            None,
        )
    }

    fn view_ajuda(&self) -> Element<'_, Msg> {
        feather_ui::cromo::painel_utilitario(
            tr("Ajuda · FeatherDocs"),
            ajuda::modelo().view(&self.ajuda_estado).map(Msg::AjudaEvento),
            Msg::FecharAuxiliar(JanelaAux::Ajuda),
        )
    }

    /// Monitor F12: a janela inteira (memória, CPU, console) é do `feather_ui::monitor`, a mesma do
    /// FeatherSheet; aqui só entram as métricas do documento.
    fn view_monitor(&self) -> Element<'_, Msg> {
        let e = self.sessao.estado();
        let nome = self.caminho.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str())
            .map_or_else(|| tr("Documento sem título").to_string(), str::to_string);
        let metricas = feather_ui::monitor::Metricas {
            cartoes: vec![
                (tr("Páginas").into(), e.paginas.to_string(), tr("No documento atual").into()),
                (tr("Palavras").into(), e.palavras.to_string(), trf("{} caracteres", &[&e.caracteres])),
                (tr("Blocos").into(), e.blocos.to_string(), tr("Parágrafos, títulos, tabelas e imagens").into()),
            ],
            linhas: vec![
                (tr("Documento").into(), nome),
                (tr("Estado").into(), tr(if e.sujo { "Alterações não salvas" } else { "Salvo" }).into()),
                (tr("Modo").into(), tr(&e.modo_edicao).into()),
                (tr("Revisões").into(), tr(if e.tem_revisoes { "sim" } else { "não" }).into()),
                (tr("Versão do documento").into(), e.versao.to_string()),
            ],
            ocupado: self.ocupado.then(|| tr("Operação de arquivo em andamento").into()),
        };
        self.monitor.view(metricas, Msg::MonitorEvento)
    }

    /// Localizar e substituir num painel arredondado no topo da área do documento (o padrão de
    /// busca da suíte): ícone, campo sem borda, contagem, anterior/próximo e fechar; a seta da
    /// esquerda abre a linha de Substituir, e as opções são etiquetas que acendem.
    fn view_busca(&self) -> Element<'_, Msg> {
        use feather_ui::dialogo as dlg;
        let campo = |dica: String, valor: &str| {
            text_input(dica, valor.to_owned()).padding([6u16, 4]).size(13)
                .placeholder_color(COR_TEXTO_MUTED())
                .selection_color(COR_HOVER_AZUL())
                .style(|_, _| Style::default().background(Color::TRANSPARENT).text_color(COR_TEXTO()))
        };
        let botao = |nome: &str, dica: &str, msg: Option<Msg>| {
            pelicano::tooltip(
                button(icone(nome, 15.)).padding(5u16).style(estilo_botao_pequeno(false)).on_press_maybe(msg),
                tr(dica).to_string(),
                pelicano::TooltipPosition::Bottom,
            )
            .style(estilo_popup_menu)
        };
        let etiqueta = |rotulo: &str, ligada: bool, i: u8| {
            button(text(tr(rotulo).to_string()).size(11.5))
                .padding([3, 10])
                .on_press(Msg::BuscaOpcao(i))
                .style(move |_, status| Style::default()
                    .background(if ligada { COR_AZUL_FUNDO() } else if status == Status::Hovered { COR_HOVER() } else { Color::TRANSPARENT })
                    .text_color(if ligada { COR_AZUL_ACENTO() } else { COR_TEXTO_MUTED() })
                    .border(Border::rounded(10.).color(if ligada { COR_AZUL_ACENTO() } else { COR_BORDA() }, 1.)))
        };
        let tem = !self.consulta.is_empty();
        let localizar = row![
            botao(if self.substituir_visivel { "chevron-down" } else { "chevron-right" }, "Substituir", Some(Msg::AlternarSubstituir)),
            icone("search", 16.),
            campo(tr("Localizar no documento").into(), &self.consulta)
                .id("busca")
                .on_input(Msg::Consulta)
                .on_submit(Msg::BuscaIr(1))
                .width(Length::FILL),
            text(self.busca_contagem.as_str()).size(12).color(COR_TEXTO_MUTED()),
            botao("chevron-up", "Anterior", tem.then_some(Msg::BuscaIr(-1))),
            botao("chevron-down", "Próximo (Enter)", tem.then_some(Msg::BuscaIr(1))),
            botao("x", "Fechar (Esc)", Some(Msg::Cancelar)),
        ]
        .spacing(6)
        .align(Align::Center);
        let mut painel = column![localizar].spacing(6);
        if self.substituir_visivel {
            painel = painel.push(
                row![
                    Space::new(25u16, 0u16),
                    icone("edit", 16.),
                    campo(tr("Substituir por").into(), &self.substituicao).on_input(Msg::Substituicao).on_submit(Msg::Substituir(false)).width(Length::FILL),
                    dlg::botao_secundario(tr("Substituir"), tem.then_some(Msg::Substituir(false))),
                    dlg::botao_secundario(tr("Substituir tudo"), tem.then_some(Msg::Substituir(true))),
                ]
                .spacing(6)
                .align(Align::Center),
            );
        }
        painel = painel.push(
            row![
                Space::new(25u16, 0u16),
                etiqueta("Diferenciar maiúsculas", self.busca_opcoes.maiusculas, 0),
                etiqueta("Palavra inteira", self.busca_opcoes.palavra, 1),
                etiqueta("Expressão regular", self.busca_opcoes.regex, 2),
            ]
            .spacing(6),
        );
        let cartao = container(painel)
            .padding([8, 10])
            .max_width(620.)
            .style(|_| Style::default()
                .background(COR_PAINEL())
                .border(Border::rounded(12.).color(COR_BORDA_SUAVE(), 1.))
                .shadow(Shadow { color: COR_SOMBRA(), offset: Point::new(0., 2.), blur: 8. }));
        container(cartao).width(Length::FILL).align_x(Align::End).padding([6u16, 14]).into()
    }
}
impl pelicano::App for App {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let tarefa = App::update(self, msg);
        // O título de cada janela segue o estado (o `title` do daemon do Iced).
        let mut tarefas = vec![tarefa];
        let abertas: Vec<WindowId> = self.janelas.principal.into_iter()
            .chain([JanelaAux::Configuracoes, JanelaAux::Ajuda, JanelaAux::Monitor, JanelaAux::PrimeirosPassos, JanelaAux::Novidades, JanelaAux::DadosGrafico].into_iter().filter_map(|a| self.janelas.id(a)))
            .collect();
        for id in abertas {
            let titulo = self.titulo(id);
            if self.titulos.get(&id) != Some(&titulo) {
                self.titulos.insert(id, titulo.clone());
                tarefas.push(Task::window_of(id, WindowCmd::Title(titulo)));
            }
        }
        Task::batch(tarefas)
    }

    fn view(&self) -> Element<'_, Msg> {
        App::view(self, WindowId::MAIN)
    }

    fn view_window(&self, id: WindowId) -> Element<'_, Msg> {
        App::view(self, id)
    }

    fn theme(&self) -> pelicano::Theme {
        tema()
    }

    fn subscription(&self) -> Subscription<Msg> {
        App::subscription(self)
    }

    // Chamado antes do `on_window_event`, e só quando nenhum widget usou o evento.
    fn on_unhandled_event(&self, _id: WindowId, _ev: &Event) -> Option<Msg> {
        self.evento_livre.set(true);
        None
    }

    fn on_window_event(&self, id: WindowId, ev: &Event) -> Option<Msg> {
        self.evento_janela(id, ev, self.evento_livre.take())
    }
}

fn nome_tecla(k: &keyboard::Key) -> String {
    use keyboard::{key::Named, Key};
    match k {
        Key::Character(c) => c.to_string(),
        Key::Named(n) => match n {
            Named::ArrowLeft => "ArrowLeft",
            Named::ArrowRight => "ArrowRight",
            Named::ArrowUp => "ArrowUp",
            Named::ArrowDown => "ArrowDown",
            Named::Enter => "Enter",
            Named::Backspace => "Backspace",
            Named::Delete => "Delete",
            Named::Home => "Home",
            Named::End => "End",
            Named::PageUp => "PageUp",
            Named::PageDown => "PageDown",
            Named::Tab => "Tab",
            Named::Escape => "Escape",
            _ => "",
        }
        .into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn os_botoes_do_dialogo_alto_cabem_em_tela_de_notebook() {
        use crate::dialogos::{Formulario, Tipo::*};
        for tipo in [NovaFonte, AplicarEstilo, SecaoFaixas] {
            let mut app = App::default();
            app.inicio.tela_cheia = false;
            app.tamanho_principal = Size::new(1366., 640.);
            app.formulario = Some(Formulario::novo(tipo, &app.sessao));
            let (mut r, st, tema) = (pelicano::Renderer::new(), pelicano::States::default(), app.tema(WindowId::MAIN));
            r.begin(app.tamanho_principal, 1.0, tema.background);
            let el = app.view(WindowId::MAIN);
            let no = pelicano::layout(&el, app.tamanho_principal, &mut r, &st, &tema);
            let arvore = pelicano::access_tree(&el, &no, &mut r, &st, &tema, "");
            let ok = arvore.nodes.iter().find(|(_, n)| n.label() == Some("OK")).and_then(|(_, n)| n.bounds()).expect("botão OK");
            assert!(ok.y1 <= 640., "{tipo:?}: OK em {ok:?}");
        }
    }

    #[test]
    fn opiniao_pela_configuracao_fecha_a_configuracao() {
        let mut app = App::default();
        let _ = app.alternar_aux(JanelaAux::Configuracoes);
        let _ = app.update(Msg::OpiniaoAbrir);
        assert!(!app.janelas.aberta(JanelaAux::Configuracoes) && app.opiniao.is_some());
    }

    /// `CAPTURA_TELAS=pasta cargo test fotografar_telas -- --ignored`: abas da faixa (larga e estreita), diálogos, seções da
    /// Configuração e janelas, uma imagem de cada, para procurar vão, texto cortado e botão fora da borda.
    #[test]
    #[ignore]
    fn fotografar_telas() {
        use crate::dialogos::{Formulario, Tipo::*};
        let pasta = std::env::var("CAPTURA_TELAS").expect("CAPTURA_TELAS");
        let novo = || {
            let mut app = App::default();
            app.inicio.tela_cheia = false;
            let texto = "# Relatório\n\nTexto do parágrafo de abertura.\n\n## Medidas\n\n| Ano | Valor |\n|---|---|\n| 2025 | 10 |\n".to_string();
            app.sessao = Sessao::com_documento(featherdocs_io::markdown::ler(&texto));
            app.atualizar();
            app
        };
        let foto = |app: &App, id, tamanho, nome: String| {
            let png = pelicano::capture(&app.view(id), tamanho, 1., &app.tema(id), &mut pelicano::Renderer::new(), None);
            std::fs::write(format!("{pasta}/{nome}.png"), png).unwrap();
        };
        for largura in [1200., 820.] {
            let mut app = novo();
            let _ = app.update(Msg::JanelaRedimensionada(Size::new(largura, 560.)));
            for aba in faixa::Aba::TODAS {
                let _ = app.update(Msg::Aba(aba));
                foto(&app, WindowId::MAIN, Size::new(largura, 560.), format!("aba-{largura}-{}", aba.nome()));
            }
        }
        for tipo in [Link, NotaRodape, Comentario, Cabecalho, Rodape, MarcaDagua, Marcador, IndiceEntrada, Referencia, Margens, Papel, BordaPagina,
            Propriedades, Tabela, NovaFonte, Citacao, NovoEstilo, SecaoFaixas, SecaoNumeracao, AplicarEstilo, CampoFormulario(1), NomeDaVersao,
            MetaDePalavras, NomeDoModelo, CampoMalaDireta, IrParaPagina, Autotexto, NovoAutotexto] {
            let mut app = novo();
            let nome = format!("dialogo-{tipo:?}");
            app.formulario = Some(Formulario::novo(tipo, &app.sessao));
            app.tamanho_principal = Size::new(900., 700.);
            foto(&app, WindowId::MAIN, app.tamanho_principal, nome);
        }
        for (tipo, tamanho) in [(JanelaAux::Ajuda, Size::new(980., 700.)), (JanelaAux::Monitor, Size::new(980., 640.)),
            (JanelaAux::PrimeirosPassos, Size::new(1000., 680.)), (JanelaAux::Novidades, Size::new(1000., 680.))] {
            let mut app = novo();
            let _ = app.alternar_aux(tipo);
            foto(&app, app.janelas.id(tipo).unwrap(), tamanho, format!("janela-{tipo:?}"));
        }
        let mut app = novo();
        let _ = app.alternar_aux(JanelaAux::Configuracoes);
        for secao in 0..8 {
            let _ = app.update(Msg::ConfigSecao(secao));
            foto(&app, app.janelas.id(JanelaAux::Configuracoes).unwrap(), Size::new(900., 640.), format!("config-{secao}"));
        }
    }

    #[test]
    fn ui013_ajuda_nativa_pesquisa_e_navega_sem_editar_documento() {
        let mut app=App::default();
        let antes=app.sessao.documento().clone();
        let _=app.update(Msg::AjudaEvento(feather_ui::ajuda::Evento::IrSecao(1)));
        assert_eq!(app.ajuda_estado.secao,1);
        let _=app.update(Msg::AjudaEvento(
            feather_ui::ajuda::Evento::Buscar("Ctrl+Shift+V".into())
        ));
        assert_eq!(app.ajuda_estado.busca,"Ctrl+Shift+V");
        assert!(ajuda::modelo().quantidade_encontrada(&app.ajuda_estado.busca)>0);
        let _=app.update(Msg::AjudaEvento(feather_ui::ajuda::Evento::Anterior));
        assert!(app.ajuda_estado.busca.is_empty());
        assert_eq!(*app.sessao.documento(),antes);
    }
    #[test]
    fn ui010_foco_por_clique_impede_digitacao_fora_do_documento() {
        let mut app = App::default();
        let documento = app.sessao.documento().clone();
        app.foco_documento = false;
        let _ = app.update(Msg::Tecla(
            keyboard::Key::Character("z".into()),
            keyboard::Modifiers::default(), Some("z".into()),
        ));
        assert_eq!(app.sessao.documento(), &documento);

        // Mouse ativa foco do editor, mas não insere nem modifica texto sozinho.
        let _ = app.update(Msg::Clicar(0, 20.0, 20.0, false, 1));
        assert!(app.foco_documento);
        assert_eq!(app.sessao.documento(), &documento);
    }

    #[test]
    fn a_visao_cobre_so_as_paginas_perto_e_acompanha_a_rolagem_e_o_cursor() {
        let mut app = App::default();
        app.sessao = Sessao::com_documento(featherdocs_io::markdown::ler(&"Um parágrafo com a palavra achada no meio.\n\n".repeat(2_000)));
        app.atualizar();
        let ultima = app.sessao.total_de_paginas() - 1;
        assert!(ultima > 20, "{ultima} páginas");
        let _ = app.update(Msg::Consulta("achada".into()));
        let paginas = |app: &App| app.visao.achados.iter().map(|r| r.pagina).collect::<std::collections::BTreeSet<_>>();
        assert!(paginas(&app).contains(&0) && !paginas(&app).contains(&ultima));
        // Rolar até o fim mostra os de lá sem precisar de tecla.
        let _ = app.update(Msg::Rolou(Vector::new(0., 1e9)));
        assert!(paginas(&app).contains(&ultima));
        let altura: f32 = app.quadros.iter().take(ultima).map(|q| q.altura * app.config.zoom + 24.).sum();
        let _ = app.update(Msg::Rolou(Vector::new(0., altura)));
        assert!(paginas(&app).contains(&ultima) && paginas(&app).contains(&(ultima - 1)));
        // O cursor na primeira página, com a vista no fim: a página dele também vem.
        let primeiro = app.sessao.documento().blocos[0].id;
        app.sessao.ir_para_bloco(primeiro);
        app.atualizar();
        assert_eq!(app.pagina_ativa, 0);
        assert!(paginas(&app).contains(&0) && paginas(&app).contains(&ultima));
        assert!(paginas(&app).len() < 15, "o meio do documento fica de fora");
    }

    /// Tempos do dia a dia num documento de 5 e num de umas 300 páginas:
    /// `cargo test --release --bin featherdocs-pelicano medir_tempos -- --ignored --nocapture`.
    #[test]
    #[ignore = "medição: rode à mão"]
    fn medir_tempos() {
        use featherdocs_core::modelo::{Bloco, Conteudo};
        // Com o dicionário, como no uso: sem ele a verificação ortográfica não roda e a conta sai menor.
        crate::ortografia::carregar_todos().unwrap();
        featherdocs_core::ortografia::ligar(true);
        let frase = "O relatório mostra a posição das águas no trecho estudado, com medidas de campo e comparação entre os anos. ";
        for capitulos in [2, 120] {
            let mut texto = String::new();
            for c in 0..capitulos {
                texto += &format!("# Capítulo {c}\n\n");
                for k in 0..14 {
                    texto += &format!("{}Parágrafo {k}, **com destaque**.\n\n", frase.repeat(5));
                }
                texto += "- primeiro item\n- segundo item\n\n| Ano | Valor |\n|---|---|\n| 2025 | 10 |\n| 2026 | 12 |\n\n";
            }
            let mut doc = featherdocs_io::markdown::ler(&texto);
            doc.blocos.insert(0, Bloco::novo(9_000_001, Conteudo::sumario(3)));
            doc.proximo_id = doc.proximo_id.max(9_000_002);
            let t = Instant::now();
            let mut app = App::default();
            println!("montar o app: {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            app.sessao = Sessao::com_documento(doc);
            app.foco_documento = true;
            app.atualizar();
            let paginas = app.sessao.total_de_paginas();
            println!("{paginas} páginas: abrir: {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
            let mut desenho = pelicano::Renderer::new();
            // A mediana de 7: a primeira paga cache frio, e uma lenta sozinha não diz nada.
            let mut medir = |app: &mut App, nome: &str, f: &mut dyn FnMut(&mut App)| {
                let (mut so, mut com) = (Vec::new(), Vec::new());
                for _ in 0..7 {
                    let t = Instant::now();
                    f(app);
                    so.push(t.elapsed().as_secs_f64() * 1e3);
                    let _ = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1200., 800.), 1., &app.tema(WindowId::MAIN), &mut desenho, None);
                    com.push(t.elapsed().as_secs_f64() * 1e3);
                }
                so.sort_by(f64::total_cmp);
                com.sort_by(f64::total_cmp);
                println!("{paginas} páginas: {nome}: {:.1} ms (com o desenho {:.1} ms)", so[3], com[3]);
            };
            let tecla = |app: &mut App, t: &str| { let _ = app.update(Msg::Tecla(keyboard::Key::Character(t.into()), keyboard::Modifiers::default(), Some(t.into()))); };
            let nomeada = |app: &mut App, k| { let _ = app.update(Msg::Tecla(keyboard::Key::Named(k), keyboard::Modifiers::default(), None)); };
            medir(&mut app, "parado", &mut |_| {});
            let (n, primeiro) = (app.sessao.documento().blocos.len(), app.sessao.documento().blocos[2].id);
            app.sessao.ir_para_bloco(primeiro);
            medir(&mut app, "tecla no começo", &mut |a| tecla(a, "a"));
            medir(&mut app, "Enter no começo", &mut |a| nomeada(a, keyboard::key::Named::Enter));
            medir(&mut app, "seta", &mut |a| nomeada(a, keyboard::key::Named::ArrowRight));
            let ultimo = app.sessao.documento().blocos[n - 5].id;
            app.sessao.ir_para_bloco(ultimo);
            medir(&mut app, "tecla no fim", &mut |a| tecla(a, "a"));
            medir(&mut app, "desfazer", &mut |a| { let _ = a.update(Msg::Comando(Comando::Desfazer)); });
            medir(&mut app, "buscar", &mut |a| { let _ = a.update(Msg::Consulta("trecho".into())); });
            medir(&mut app, "próximo achado", &mut |a| { let _ = a.update(Msg::BuscaIr(1)); });
            app.foco_documento = true;
            medir(&mut app, "gravar .fdoz", &mut |a| { let _ = featherdocs_io::fdoz::gravar(a.sessao.documento()); });
        }
    }

    #[test]
    fn autotexto_guarda_insere_desfaz_e_exclui() {
        let mut app = App::default();
        let _ = app.update(Msg::FormAbrir(crate::dialogos::Tipo::NovoAutotexto));
        assert!(app.formulario.is_none(), "sem seleção não abre");
        app.sessao.inserir_texto("Atenciosamente, Maria");
        app.sessao.selecionar_tudo();
        let _ = app.update(Msg::FormAbrir(crate::dialogos::Tipo::NovoAutotexto));
        let _ = app.update(Msg::FormCampo(0, "assinatura".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none() && app.config.autotextos.contains_key("assinatura"));
        // Num documento novo, Inserir → Autotexto põe o trecho no cursor; um Ctrl+Z tira.
        app.sessao = Sessao::default();
        let _ = app.update(Msg::FormAbrir(crate::dialogos::Tipo::Autotexto));
        assert_eq!(app.formulario.as_ref().unwrap().opcoes, vec!["assinatura".to_string()]);
        let _ = app.update(Msg::FormCampo(0, "Assinatura".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none(), "o nome vale sem diferença de maiúsculas");
        assert_eq!(app.sessao.estado().palavras, 2);
        app.sessao.desfazer();
        assert_eq!(app.sessao.estado().palavras, 0);
        let _ = app.update(Msg::FormAbrir(crate::dialogos::Tipo::Autotexto));
        let _ = app.update(Msg::FormCampo(0, "assinatura".into()));
        let _ = app.update(Msg::FormExcluirAutotexto);
        assert!(app.config.autotextos.is_empty());
    }

    #[test]
    fn meta_de_palavras_vai_do_documento_novo_para_o_arquivo() {
        let mut app = App::default();
        assert!(app.meta_definir("abc", "").is_err());
        app.meta_definir("3.000", "18.000").unwrap();
        assert_eq!(app.meta_caracteres(), Some(18000));
        assert_eq!(app.meta_palavras(), Some(3000));
        // Salvo num arquivo, a meta passa a ser dele (na configuração).
        let p = std::env::temp_dir().join(format!("featherdocs-meta-{}.fdoz", std::process::id()));
        let v = app.sessao.versao();
        let _ = app.update(Msg::Gravado(Ok(Some((p.clone(), v, false, false)))));
        assert_eq!(app.meta_palavras(), Some(3000));
        assert_eq!(app.config.metas_de_palavras.get(p.to_string_lossy().as_ref()), Some(&3000));
        assert_eq!(app.meta_caracteres(), Some(18000), "a de caracteres vai junto");
        // O formulário abre com as metas de agora.
        let _ = app.update(Msg::FormAbrir(crate::dialogos::Tipo::MetaDePalavras));
        assert_eq!(app.formulario.as_ref().unwrap().campos, vec!["3000".to_string(), "18000".to_string()]);
        app.meta_definir("", "").unwrap();
        assert_eq!(app.meta_palavras(), None, "vazio tira a meta");
        assert_eq!(app.meta_caracteres(), None);
    }

    #[test]
    fn ui010_atalho_de_janela_auxiliar_nao_modifica_o_documento() {
        use keyboard::{key::Named, Key, Modifiers};
        let mut app = App::default();
        let principal = window::novo_id();
        app.janelas.principal = Some(principal);
        let original = app.sessao.documento().clone();
        let _ = app.update(Msg::AtalhoJanela(principal, Key::Named(Named::F1), Modifiers::default()));
        let ajuda = app.janelas.id(JanelaAux::Ajuda).expect("Ajuda deve abrir");
        let _ = app.update(Msg::AtalhoJanela(ajuda, Key::Named(Named::F12), Modifiers::default()));
        assert!(app.janelas.aberta(JanelaAux::Ajuda), "F12 não fecha a Ajuda");
        assert!(!app.janelas.aberta(JanelaAux::Monitor), "F12 não vaza da janela auxiliar");
        let _ = app.update(Msg::AtalhoJanela(ajuda, Key::Named(Named::Escape), Modifiers::default()));
        assert!(!app.janelas.aberta(JanelaAux::Ajuda));
        assert_eq!(app.sessao.documento(), &original);
    }
    #[test]
    fn pincel_na_ribbon_ativa_e_esc_cancela_sem_alterar_documento() {
        let mut app = App::default();
        let antes = app.sessao.documento().clone();
        let _ = app.update(Msg::Comando(Comando::Pincel));
        assert!(app.sessao.pincel_cheio());
        assert_eq!(app.sessao.documento(), &antes);
        let _ = app.update(Msg::Cancelar);
        assert!(!app.sessao.pincel_cheio());
        assert_eq!(app.sessao.documento(), &antes);
    }

    #[test]
    fn pincel_sem_selecao_cancela_no_segundo_clique() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Pincel));
        assert!(app.sessao.pincel_cheio());
        let _ = app.update(Msg::Comando(Comando::Pincel));
        assert!(!app.sessao.pincel_cheio());
        assert!(app.status.contains("cancelado"));
    }

    #[test]
    fn atalhos_globais_preservam_conteudo_e_auxiliares_independentes() {
        use keyboard::{key::Named, Key, Modifiers};
        let mut app = App::default();
        let principal = window::novo_id();
        app.janelas.principal = Some(principal);
        let original = app.sessao.documento().clone();
        let _ = app.update(Msg::AtalhoJanela(principal, Key::Named(Named::F1), Modifiers::default()));
        assert!(app.janelas.aberta(JanelaAux::Ajuda));
        let id = app.janelas.id(JanelaAux::Ajuda).unwrap();
        // O mesmo F1 logo em seguida é o aperto repetido do Windows e é ignorado (`painel_cedo`).
        let _ = app.update(Msg::AtalhoJanela(id, Key::Named(Named::F1), Modifiers::default()));
        assert!(app.janelas.aberta(JanelaAux::Ajuda), "F1 repetido não fecha a Ajuda");
        app.painel_alternado = None; // passou meio segundo
        let _ = app.update(Msg::AtalhoJanela(id, Key::Named(Named::F1), Modifiers::default()));
        assert!(!app.janelas.aberta(JanelaAux::Ajuda));
        app.painel_alternado = None;
        let _ = app.update(Msg::AtalhoJanela(principal, Key::Named(Named::F12), Modifiers::default()));
        assert!(app.janelas.aberta(JanelaAux::Monitor));
        let id = app.janelas.id(JanelaAux::Monitor).unwrap();
        let _ = app.update(Msg::AtalhoJanela(id, Key::Named(Named::Escape), Modifiers::default()));
        assert!(!app.janelas.aberta(JanelaAux::Monitor));
        let antes = app.config.faixa_recolhida;
        let _ = app.update(Msg::AtalhoJanela(principal, Key::Named(Named::F1), Modifiers::CONTROL));
        assert_ne!(app.config.faixa_recolhida, antes);
        assert_eq!(app.sessao.documento(), &original);
    }
    #[test]
    fn editor_e_janelas_auxiliares_rendem_independentes() {
        let mut app = App::default();
        let principal = window::novo_id();
        app.janelas.principal = Some(principal);
        for aba in Aba::TODAS {
            app.aba = aba;
            let _ = app.view(principal);
        }
        for tipo in [JanelaAux::Configuracoes, JanelaAux::Ajuda, JanelaAux::Monitor] {
            let id = window::novo_id();
            app.janelas.registrar(id, tipo);
            assert!(app.janelas.aberta(tipo));
            let _ = app.view(id);
            app.janelas.retirar(id);
        }
        app.busca = true;
        app.config.zoom = 2.;
        let _ = app.view(principal);
        app.pendente = Some(Destino::Novo);
        let _ = app.view(principal);
    }
    #[test]
    fn timbre_e_imagens_mexidos_pelas_alcas_e_print_colado() {
        use featherdocs_core::modelo::{Conteudo, Documento, Trecho};
        let png = |cor| {
            let mut b = Vec::new();
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(400, 80, image::Rgb(cor)))
                .write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).unwrap();
            crate::imagem_compartilhada::preparar_insercao(&b).unwrap()
        };
        let mut d = Documento::vazio();
        d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("Carta com papel timbrado.")] });
        let mut app = App::default();
        app.sessao = Sessao::com_documento(d);
        app.quadros.clear();
        app.atualizar();
        app.foco_documento = true;
        let (origem, w, h, _) = png([44, 117, 171]);
        let k = app.sessao.timbre_inserir(&origem, w, h).unwrap();
        app.atualizar();
        let r = app.sessao.figura_retangulo(k).unwrap();
        let meio = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        // Fora do cabeçalho, o clique no timbre não o pega.
        let _ = app.update(Msg::Clicar(0, meio.0, meio.1, false, 1));
        assert!(app.figura.is_none());
        // Duplo clique entra no cabeçalho; aí o clique seleciona e a alça de baixo à direita aumenta.
        let _ = app.update(Msg::Clicar(0, meio.0, meio.1, false, 2));
        assert!(app.sessao.faixa_em_edicao().is_some());
        let _ = app.update(Msg::Clicar(0, meio.0, meio.1, false, 1));
        assert_eq!(app.figura.map(|s| s.alvo), Some(figuras::Alvo::Decoracao(k)));
        let _ = app.update(Msg::Soltar);
        let (cx, cy) = (r[0] + r[2], r[1] + r[3]);
        let _ = app.update(Msg::Clicar(0, cx, cy, false, 1));
        let _ = app.update(Msg::Clicar(0, cx + 40., cy + 8., true, 1));
        assert!(app.fantasma_da_figura(0).is_some());
        let _ = app.update(Msg::Soltar);
        let novo = app.sessao.figura_retangulo(k).unwrap();
        assert!(novo[2] > r[2] + 30. && ((novo[2] / novo[3]) - (r[2] / r[3])).abs() < 0.01, "cresceu mantendo a proporção");
        // Arrastar o meio move.
        let _ = app.update(Msg::Clicar(0, novo[0] + 5., novo[1] + 5., false, 1));
        let _ = app.update(Msg::Clicar(0, novo[0] - 15., novo[1] + 5., true, 1));
        let _ = app.update(Msg::Soltar);
        assert_eq!(app.sessao.figura_retangulo(k).unwrap()[0], novo[0] - 20.);
        // Um print colado editando o cabeçalho vai para o timbre, já selecionado.
        let _ = app.update(Msg::ColadoImagem(Some(Ok(png([200, 60, 60])))));
        assert_eq!(app.sessao.documento().extras.decoracoes.len(), 2);
        assert!(matches!(app.figura.map(|s| s.alvo), Some(figuras::Alvo::Decoracao(1))));
        if let Ok(caminho) = std::env::var("CAPTURA_TIMBRE") {
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1200., 640.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
        // Delete apaga; Ctrl+Z volta.
        let _ = app.update(Msg::Tecla(keyboard::Key::Named(keyboard::key::Named::Delete), keyboard::Modifiers::default(), None));
        assert_eq!(app.sessao.documento().extras.decoracoes.len(), 1);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento().extras.decoracoes.len(), 2);
        let _ = app.update(Msg::Tecla(keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::default(), None));
        let _ = app.update(Msg::Tecla(keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::default(), None));
        assert!(app.sessao.faixa_em_edicao().is_none());
        // Fora do cabeçalho, o print entra no texto; a alça muda o tamanho dele.
        let _ = app.update(Msg::ColadoImagem(Some(Ok(png([60, 160, 60])))));
        app.atualizar();
        let (id, ri) = app.sessao.imagens_na_pagina(0)[0];
        let _ = app.update(Msg::Clicar(0, ri[0] + 5., ri[1] + 5., false, 1));
        let _ = app.update(Msg::Soltar);
        assert_eq!(app.figura.map(|s| s.alvo), Some(figuras::Alvo::Imagem(id)));
        let _ = app.update(Msg::Clicar(0, ri[0] + ri[2], ri[1] + ri[3], false, 1));
        let _ = app.update(Msg::Clicar(0, ri[0] + ri[2] / 2., ri[1] + ri[3], true, 1));
        let _ = app.update(Msg::Soltar);
        let depois = app.sessao.imagens_na_pagina(0)[0].1;
        assert!((depois[2] - ri[2] / 2.).abs() < 1.0, "metade da largura: {depois:?}");
    }

    #[test]
    fn atalho_trocado_nas_configuracoes_vale_e_o_antigo_para() {
        use featherdocs_core::modelo::NEGRITO;
        let mut app = App::default();
        app.janelas.principal = Some(window::novo_id());
        digitar(&mut app, "texto");
        let _ = app.update(Msg::Comando(Comando::Configuracoes));
        let config_id = app.janelas.id(JanelaAux::Configuracoes).unwrap();
        let _ = app.update(Msg::ConfigSecao(6));
        let _ = app.update(Msg::CapturarAtalho("negrito"));
        let ctrl_shift = keyboard::Modifiers::CONTROL | keyboard::Modifiers::SHIFT;
        let _ = app.update(Msg::AtalhoJanela(config_id, keyboard::Key::Character("n".into()), ctrl_shift));
        assert_eq!(app.config.atalhos.get("negrito").map(String::as_str), Some("Ctrl+Shift+N"));
        assert!(app.atalho_captura.is_none());
        // Ctrl+V é reservado: fica esperando outra.
        let _ = app.update(Msg::CapturarAtalho("italico"));
        let _ = app.update(Msg::AtalhoJanela(config_id, keyboard::Key::Character("v".into()), keyboard::Modifiers::CONTROL));
        assert!(app.config.atalhos.get("italico").is_none() && app.atalho_captura == Some("italico"));
        if let Ok(caminho) = std::env::var("CAPTURA_ATALHOS") {
            let png = pelicano::capture(&app.view(config_id), Size::new(900., 640.), 1., &app.tema(config_id), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
        let _ = app.update(Msg::AtalhoJanela(config_id, keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::default()));
        assert!(app.atalho_captura.is_none() && app.janelas.aberta(JanelaAux::Configuracoes), "Esc cancela sem fechar");
        app.foco_documento = true;
        let negrito = |app: &App| app.sessao.documento().blocos[0].conteudo.clone();
        app.sessao.selecionar_tudo();
        let antes = negrito(&app);
        let _ = app.update(Msg::Tecla(keyboard::Key::Character("b".into()), keyboard::Modifiers::CONTROL, None));
        assert_eq!(negrito(&app), antes, "Ctrl+B não faz mais nada");
        let _ = app.update(Msg::Tecla(keyboard::Key::Character("n".into()), ctrl_shift, None));
        let featherdocs_core::modelo::Conteudo::Paragrafo { texto } = negrito(&app) else { panic!() };
        assert!(texto.iter().all(|t| t.estilo & NEGRITO != 0), "Ctrl+Shift+N põe negrito");
        let _ = app.update(Msg::RestaurarAtalhos);
        assert!(app.config.atalhos.is_empty());
    }

    fn digitar(app: &mut App, s: &str) {
        let _ = app.update(Msg::Tecla(
            keyboard::Key::Character(s.into()),
            keyboard::Modifiers::default(),
            Some(s.into()),
        ));
    }
    #[test]
    fn cromo_global_conserva_documento_e_fecha_apenas_auxiliares() {
        let mut app = App::default();
        let principal = window::novo_id();
        app.janelas.principal = Some(principal);
        digitar(&mut app, "Preservar documento");
        let original = app.sessao.documento().clone();
        let _ = app.update(Msg::Comando(Comando::Menu));
        assert!(app.menu_aberto);
        let _ = app.update(Msg::Comando(Comando::Configuracoes));
        assert!(app.janelas.aberta(JanelaAux::Configuracoes));
        assert!(!app.menu_aberto);
        let config_id = app.janelas.id(JanelaAux::Configuracoes).unwrap();
        let _ = app.view(config_id);
        let _ = app.update(Msg::ConfigSecao(4));
        let _ = app.view(config_id);
        let _ = app.update(Msg::AlternarFaixa);
        assert!(app.config.faixa_recolhida);
        let _ = app.update(Msg::Comando(Comando::Ajuda));
        assert!(app.janelas.aberta(JanelaAux::Ajuda));
        assert!(app.janelas.aberta(JanelaAux::Configuracoes));
        let ajuda_id = app.janelas.id(JanelaAux::Ajuda).unwrap();
        let _ = app.view(ajuda_id);
        let _ = app.update(Msg::AtalhoJanela(ajuda_id,
            keyboard::Key::Named(keyboard::key::Named::Escape),
            keyboard::Modifiers::default()));
        assert!(!app.janelas.aberta(JanelaAux::Ajuda));
        let _ = app.update(Msg::Comando(Comando::Monitor));
        assert!(app.janelas.aberta(JanelaAux::Monitor));
        let monitor_id = app.janelas.id(JanelaAux::Monitor).unwrap();
        let _ = app.view(monitor_id);
        let _ = app.update(Msg::Fechar(monitor_id));
        assert!(!app.janelas.aberta(JanelaAux::Monitor));
        assert!(app.janelas.aberta(JanelaAux::Configuracoes));
        assert_eq!(app.janelas.principal, Some(principal));
        assert_eq!(app.sessao.documento(), &original);
    }
    #[test]
    fn edicao_nativa_preserva_unicode_formato_e_historico() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Formato(
            featherdocs_core::modelo::NEGRITO,
        )));
        digitar(&mut app, "Olá Rust");
        assert_eq!(
            featherdocs_io::exportar::texto_simples(app.sessao.documento()),
            "Olá Rust"
        );
        assert!(app.visao.formato.negrito);
        assert!(app.quadros[0].operacoes.iter().any(|o| matches!(o,Operacao::Texto {estilo,..} if estilo & featherdocs_core::modelo::NEGRITO != 0)));
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(
            featherdocs_io::exportar::texto_simples(app.sessao.documento()),
            ""
        );
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(
            featherdocs_io::exportar::texto_simples(app.sessao.documento()),
            "Olá Rust"
        );
    }
    #[test]
    fn novo_e_fechamento_pedem_salvamento_e_cancelar_preserva_edicoes() {
        let mut app = App::default();
        digitar(&mut app, "Não perder");
        let antes = app.sessao.documento().clone();
        let _ = app.update(Msg::Comando(Comando::Novo));
        assert!(matches!(app.pendente, Some(Destino::Novo)));
        let _ = app.update(Msg::Fonte("serifa".into()));
        let _ = app.update(Msg::Cancelar);
        assert_eq!(app.sessao.documento(), &antes);
        let principal = window::novo_id();
        app.janelas.principal = Some(principal);
        let _ = app.update(Msg::Fechar(principal));
        assert!(matches!(app.pendente, Some(Destino::Fechar(id)) if id == principal));
        let _ = app.update(Msg::Cancelar);
        assert_eq!(app.sessao.documento(), &antes);
    }
    #[test]
    fn qa009_cancelar_abertura_e_erro_preservam_documento_sujo() {
        let mut app = App::default();
        digitar(&mut app, "Texto inalterado no cancelamento");
        let antes = app.sessao.documento().clone();
        app.ocupado = true;
        let _ = app.update(Msg::Aberto(Ok(None)));
        assert!(!app.ocupado);
        assert_eq!(app.sessao.documento(), &antes);
        assert!(app.status.contains("cancelada"));
        app.ocupado = true;
        let _ = app.update(Msg::Aberto(Err("Documento corrompido".into())));
        assert!(!app.ocupado);
        assert_eq!(app.sessao.documento(), &antes);
        assert!(app.status.contains("corrompido"));
    }

    #[test]
    fn abrir_falha_e_exportar_nao_apagam_documento_sujo() {
        let mut app = App::default();
        digitar(&mut app, "Texto original");
        let antes = app.sessao.documento().clone();
        let _ = app.update(Msg::Aberto(Err("Arquivo inválido".into())));
        assert_eq!(app.sessao.documento(), &antes);
        let v = app.sessao.versao();
        let _ = app.update(Msg::Gravado(Ok(Some((
            PathBuf::from("copia.docx"),
            v,
            true,
            false,
        )))));
        assert!(app.sessao.sujo());
        assert!(app.caminho.is_none());
        let _ = app.update(Msg::Gravado(Ok(Some((
            PathBuf::from("documento.fdoz"),
            v,
            false,
            false,
        )))));
        assert!(!app.sessao.sujo());
    }
    #[test]
    fn busca_substituicao_e_tabela_usam_motor() {
        let mut app = App::default();
        digitar(&mut app, "ação ação");
        let _ = app.update(Msg::Consulta("ação".into()));
        let _ = app.update(Msg::Substituicao("edição".into()));
        let _ = app.update(Msg::Substituir(true));
        assert_eq!(
            featherdocs_io::exportar::texto_simples(app.sessao.documento()),
            "edição edição"
        );
        let _ = app.update(Msg::Cancelar);
        let _ = app.update(Msg::Comando(Comando::Tabela));
        assert!(app.sessao.documento().blocos.iter().any(|b| matches!(
            b.conteudo,
            featherdocs_core::modelo::Conteudo::Tabela { .. }
        )));
        let bytes = featherdocs_io::fdoz::gravar(app.sessao.documento()).unwrap();
        assert_eq!(
            featherdocs_io::fdoz::ler(&bytes).unwrap(),
            *app.sessao.documento()
        );
    }
    #[test]
    fn aba_tabela_so_existe_com_o_cursor_na_tabela() {
        use featherdocs_core::modelo::{Alinhamento, Conteudo};
        let mut app = App::default();
        let nomes = |app: &App| crate::menu_classico::menus(app).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        assert!(!nomes(&app).contains(&"Tabela"));
        app.aba = Aba::Tabela;
        assert_eq!(faixa::aba_atual(&app), Aba::Inicio, "fora da tabela a contextual não vale");
        let _ = app.update(Msg::Comando(Comando::Tabela));
        assert_eq!(faixa::aba_atual(&app), Aba::Tabela);
        assert!(nomes(&app).contains(&"Tabela"));
        let _ = app.update(Msg::Comando(Comando::TabelaAlinhar(2)));
        let _ = app.update(Msg::Comando(Comando::TabelaVertical(1)));
        let _ = app.update(Msg::CorEscolhida(AlvoCor::Celula, "#ff0000".into()));
        let c = app.sessao.tabela_celula_do_cursor().unwrap();
        assert_eq!((c.alinhamento, c.vertical, c.fundo), (Alinhamento::Direita, 1, 0xff0000ff));
        assert_eq!(crate::cor_ui::cor_de(&app, AlvoCor::Celula), "#ff0000");
        let _ = app.update(Msg::Comando(Comando::TabelaBordas("nenhuma")));
        let _ = app.update(Msg::Comando(Comando::TabelaEstrutura("linha^")));
        let _ = app.update(Msg::Comando(Comando::TabelaEstrutura("coluna<")));
        let b = app.sessao.documento().blocos.iter().find(|b| matches!(b.conteudo, Conteudo::Tabela { .. })).unwrap();
        let Conteudo::Tabela { linhas, .. } = &b.conteudo else { unreachable!() };
        assert_eq!((linhas.len(), linhas[0].len()), (4, 4));
        assert_eq!(b.tabela.bordas.cima.as_ref().map(|f| f.estilo.as_str()), Some("nil"));
        assert_eq!(b.tabela.celula(1, 1).map(|c| c.fundo), Some(0xff0000ff), "a célula andou com a linha e a coluna inseridas antes");
        // Fora da tabela a aba some e a faixa volta à Página inicial.
        let _ = app.update(Msg::Comando(Comando::TabelaExcluir));
        assert_eq!(faixa::aba_atual(&app), Aba::Inicio);
    }

    #[test]
    fn tabela_no_ribbon_usa_tables_e_preserva_undo_e_fdoz() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Tabela));
        let original = app.sessao.documento().clone();
        let paginas = app.sessao.total_de_paginas();
        let _ = app.update(Msg::Comando(Comando::TabelaEstrutura("linha+")));
        let apos_linha = app.sessao.documento().clone();
        assert_ne!(apos_linha, original);
        let _ = app.update(Msg::Comando(Comando::TabelaEstrutura("coluna+")));
        let atualizado = app.sessao.documento().clone();
        assert_ne!(atualizado, apos_linha);
        assert!(app.sessao.total_de_paginas() >= paginas);
        assert_eq!(
            featherdocs_io::fdoz::ler(&featherdocs_io::fdoz::gravar(&atualizado).unwrap()).unwrap(),
            atualizado
        );
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &apos_linha);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &original);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento(), &apos_linha);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento(), &atualizado);
    }

    #[test]
    fn mesclar_e_desmesclar_na_gui_preservam_undo_e_fdoz() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Tabela));
        let original = app.sessao.documento().clone();
        let _ = app.update(Msg::Comando(Comando::TabelaMesclar));
        let mesclado = app.sessao.documento().clone();
        assert_ne!(mesclado, original);
        assert_eq!(mesclado.blocos.iter()
            .find(|b| matches!(b.conteudo, featherdocs_core::modelo::Conteudo::Tabela { .. }))
            .unwrap().mesclagens.len(), 1);
        let bytes = featherdocs_io::fdoz::gravar(&mesclado).unwrap();
        assert_eq!(featherdocs_io::fdoz::ler(&bytes).unwrap(), mesclado);
        let _ = app.update(Msg::Comando(Comando::TabelaDesmesclar));
        assert_eq!(app.sessao.documento(), &original);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &mesclado);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento(), &original);
    }

    #[test]
    fn app006_cabecalho_exclusao_undo_e_round_trip_fdoz() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Tabela));
        let original = app.sessao.documento().clone();
        assert!(app.sessao.tabela_tem_cabecalho());
        assert!(app.visao.formato.tabela.is_some());

        let _ = app.update(Msg::Comando(Comando::TabelaCabecalho));
        assert!(!app.sessao.tabela_tem_cabecalho());
        let sem_cabecalho = app.sessao.documento().clone();
        assert_ne!(original, sem_cabecalho);
        let fdoz = featherdocs_io::fdoz::gravar(&sem_cabecalho).unwrap();
        assert_eq!(featherdocs_io::fdoz::ler(&fdoz).unwrap(), sem_cabecalho);

        let _ = app.update(Msg::Comando(Comando::TabelaExcluir));
        assert!(app.sessao.documento().blocos.iter().all(|b|
            !matches!(b.conteudo, featherdocs_core::modelo::Conteudo::Tabela { .. })
        ));
        // O contador de ids não volta no desfazer (evita reaproveitar id); o conteúdo volta exato.
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento().blocos, sem_cabecalho.blocos);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento().blocos, original.blocos);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento().blocos, sem_cabecalho.blocos);
    }

    #[test]
    fn app006_edicao_estrutural_preserva_trechos_ricos_e_paginacao() {
        use featherdocs_core::modelo::{Conteudo, Documento, Trecho, NEGRITO};
        let mut negrito = Trecho::simples("Cabeçalho");
        negrito.estilo = NEGRITO;
        negrito.link = Some("https://example.org".into());
        let mut documento = Documento::vazio();
        let id = documento.acrescentar(Conteudo::Tabela {
            cabecalho: true,
            linhas: vec![
                vec![vec![negrito.clone()], vec![Trecho::simples("Dado")]],
                vec![vec![Trecho::simples("Linha 2")], vec![]],
            ],
        });
        let mut app = App::default();
        app.sessao = Sessao::com_documento(documento);
        app.atualizar();
        let antes = app.sessao.documento().clone();
        let paginas_antes = app.sessao.total_de_paginas();
        assert_eq!(app.sessao.cursor().foco.bloco, id);
        assert_eq!(app.sessao.cursor().foco.celula, Some((0, 0)));

        let _ = app.update(Msg::Comando(Comando::TabelaEstrutura("coluna+")));
        let _ = app.update(Msg::Comando(Comando::TabelaEstrutura("linha+")));
        let depois = app.sessao.documento().clone();
        let bloco = depois.blocos.iter().find(|b| b.id == id).unwrap();
        let Conteudo::Tabela { linhas, cabecalho } = &bloco.conteudo else {
            panic!("O bloco deixou de ser tabela.");
        };
        assert!(*cabecalho);
        assert_eq!((linhas.len(), linhas[0].len()), (3, 3));
        assert_eq!(linhas[0][0], vec![negrito]);
        assert_eq!(linhas[0][2][0].texto, "Dado");
        assert_eq!(linhas[2][0][0].texto, "Linha 2");
        assert!(app.sessao.total_de_paginas() >= paginas_antes);
        assert!(app.visao.formato.tabela.is_some());

        let fdoz = featherdocs_io::fdoz::gravar(&depois).unwrap();
        assert_eq!(featherdocs_io::fdoz::ler(&fdoz).unwrap(), depois);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &antes);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento(), &depois);
    }

    #[test]
    fn app006_mescla_de_celula_ocupada_junta_o_texto_sem_apagar_dados() {
        use featherdocs_core::modelo::{Conteudo, Documento, Trecho};
        let mut documento = Documento::vazio();
        documento.acrescentar(Conteudo::Tabela {
            cabecalho: true,
            linhas: vec![vec![
                vec![Trecho::simples("A")],
                vec![Trecho::simples("B")],
            ]],
        });
        let mut app = App::default();
        app.sessao = Sessao::com_documento(documento);
        app.atualizar();
        let antes = app.sessao.documento().clone();
        let _ = app.update(Msg::Comando(Comando::TabelaMesclar));
        let Conteudo::Tabela { linhas, .. } = &app.sessao.documento().blocos[0].conteudo else { panic!() };
        assert_eq!(linhas[0][0].iter().map(|t| t.texto.as_str()).collect::<String>(), "A B", "como no Word");
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &antes);
        let _ = app.update(Msg::Comando(Comando::TabelaCabecalho));
        assert_ne!(app.sessao.documento(), &antes);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &antes);
    }

    #[test]
    fn img014_preserva_id_legenda_fdoz_e_undo_da_imagem() {
        use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
        use std::io::Cursor;
        let mut png = Vec::new();
        let pixels = RgbaImage::from_fn(2, 2, |x, y| Rgba([
            if x == 0 { 255 } else { 0 }, if y == 0 { 0 } else { 255 }, 0, 128
        ]));
        DynamicImage::ImageRgba8(pixels)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        let (origem, w, h, _) = crate::imagem_compartilhada::preparar_insercao(&png).unwrap();
        let mut app = App::default();
        app.sessao.inserir_imagem(&origem, w, h).unwrap();
        let id = app.sessao.documento().blocos.iter()
            .find(|b| matches!(b.conteudo, featherdocs_core::modelo::Conteudo::Imagem { .. }))
            .unwrap().id;
        app.sessao.ir_para_bloco(id);
        app.atualizar();
        let original = app.sessao.documento().clone();
        let _ = app.update(Msg::AbrirEfeitosImagem);
        assert!(app.efeito_imagem.is_some());
        let _ = app.update(Msg::AplicarEfeitoImagem("cinza"));
        let alterado = app.sessao.documento().clone();
        assert_ne!(alterado, original);
        assert!(alterado.blocos.iter().any(|b| b.id == id));
        let bytes = featherdocs_io::fdoz::gravar(&alterado).unwrap();
        assert_eq!(featherdocs_io::fdoz::ler(&bytes).unwrap(), alterado);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento(), &original);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento(), &alterado);
        let _ = app.update(Msg::AplicarEfeitoImagem("original"));
        assert_eq!(app.sessao.documento(), &original);
        let _ = app.update(Msg::FecharEfeitosImagem);
        assert!(app.efeito_imagem.is_none());
    }

    #[test]
    fn img014_sem_imagem_nao_modifica_documento() {
        let mut app = App::default();
        let original = app.sessao.documento().clone();
        let _ = app.update(Msg::AbrirEfeitosImagem);
        assert!(app.efeito_imagem.is_none());
        let _ = app.update(Msg::AplicarEfeitoImagem("cinza"));
        assert_eq!(app.sessao.documento(), &original);
    }

    #[test]
    fn app008_seletor_nativo_edita_texto_realce_e_preserva_fdoz_undo() {
        let mut app = App::default();
        digitar(&mut app, "Texto colorido");
        app.sessao.selecionar_tudo();
        app.atualizar();
        let antes = app.sessao.documento().clone();

        let _ = app.update(Msg::CorEscolhida(AlvoCor::Texto, "#112233".into()));
        assert_eq!(app.visao.formato.cor, "#112233");
        let _ = app.update(Msg::CorEscolhida(AlvoCor::Realce, "#ffee00".into()));
        assert_eq!(app.visao.formato.realce, "#ffee00");
        let colorido = app.sessao.documento().clone();
        assert_ne!(colorido, antes);
        let bytes = featherdocs_io::fdoz::gravar(&colorido).unwrap();
        assert_eq!(featherdocs_io::fdoz::ler(&bytes).unwrap(), colorido);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_ne!(app.sessao.documento(), &colorido);
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert_eq!(app.sessao.documento(), &colorido);
    }

    #[test]
    fn grafico_sem_tabela_abre_a_janela_de_dados_e_redesenha() {
        use crate::dados_grafico::Evento as E;
        use featherdocs_core::modelo::Conteudo;
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Grafico(featherdocs_io::grafico_docs::Tipo::Colunas)));
        let ed = app.grafico.as_ref().expect("a janela de dados abre com o gráfico novo");
        let id = ed.bloco;
        let origem = |app: &App| match &app.sessao.documento().blocos.iter().find(|b| b.id == id).unwrap().conteudo {
            Conteudo::Imagem { origem, .. } => origem.clone(),
            _ => panic!("o gráfico é uma imagem"),
        };
        let antes = origem(&app);
        let celula = |app: &mut App, v: &str| {
            let _ = app.update(Msg::DadosGrafico(E::Pressionar(1, 1)));
            let _ = app.update(Msg::DadosGrafico(E::Soltar));
            let _ = app.update(Msg::DadosGrafico(E::Barra(v.into())));
        };
        celula(&mut app, "10");
        assert_ne!(origem(&app), antes);
        assert_eq!(featherdocs_io::grafico_docs::dados_do_grafico(&origem(&app)).unwrap().grade[1][1], "10");
        // Valor que não é número: o gráfico fica como estava e a janela mostra o erro.
        let valido = origem(&app);
        celula(&mut app, "dez");
        assert_eq!(origem(&app), valido);
        assert!(app.grafico.as_ref().unwrap().erro.is_some());
        if let Ok(caminho) = std::env::var("CAPTURA_DADOS") {
            celula(&mut app, "10");
            app.atualizar();
            let tela = crate::dados_grafico::view(app.grafico.as_ref(), app.previa_grafico()).map(Msg::DadosGrafico);
            let png = pelicano::capture(&tela, Size::new(760., 520.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
        // Outra vez, pelo cursor no gráfico.
        app.grafico = None;
        app.sessao.ir_para_bloco(id);
        let _ = app.update(Msg::EditarGrafico);
        assert_eq!(app.grafico.as_ref().map(|e| e.bloco), Some(id));
    }

    #[test]
    fn recuperar_abre_a_copia_como_nao_salva_e_apaga_a_copia() {
        let pasta = std::env::temp_dir().join(format!("featherdocs-rec-app-{}", crate::recuperacao::nome_da_sessao()));
        let mut outro = App::default();
        digitar(&mut outro, "Texto que quase se perdeu");
        let bytes = featherdocs_io::fdoz::gravar(outro.sessao.documento()).unwrap();
        crate::recuperacao::gravar(&pasta, "caiu", &bytes, None).unwrap();
        let mut app = App::default();
        app.recuperaveis = crate::recuperacao::listar(&pasta, &app.recuperacao_nome);
        assert_eq!(app.recuperaveis.len(), 1);
        let _ = app.update(Msg::Recuperar);
        assert_eq!(app.sessao.documento().blocos, outro.sessao.documento().blocos);
        assert!(app.sessao.sujo(), "o recuperado ainda não está salvo");
        assert!(app.recuperaveis.is_empty());
        assert!(crate::recuperacao::listar(&pasta, "").is_empty(), "a cópia recuperada sai da pasta");
        let _ = std::fs::remove_dir(&pasta);
    }

    #[test]
    fn secao_em_paisagem_pela_aba_layout_com_paginas_de_papel_proprio() {
        use featherdocs_core::modelo::{Conteudo, Documento, InicioDeSecao, Trecho};
        let mut d = Documento::vazio();
        d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("Tabela larga")] });
        d.acrescentar(Conteudo::QuebraDeSecao { inicio: InicioDeSecao::ProximaPagina });
        d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples("Texto em pé")] });
        let mut app = App::default();
        app.sessao = Sessao::com_documento(d);
        app.sessao.ir_para_bloco(app.sessao.documento().blocos[0].id);
        let _ = app.update(Msg::Comando(Comando::SecaoOrientacao(true)));
        app.atualizar();
        assert_eq!(app.quadros.len(), 2);
        assert!(app.quadros[0].largura > app.quadros[0].altura && app.quadros[1].largura < app.quadros[1].altura);
        if let Ok(caminho) = std::env::var("CAPTURA_SECOES") {
            let _ = app.update(Msg::Aba(faixa::Aba::Layout));
            let _ = app.update(Msg::JanelaRedimensionada(Size::new(1700., 760.)));
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1700., 760.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
    }

    #[test]
    fn imagem_solta_do_word_com_texto_ao_lado_na_tela() {
        use featherdocs_core::modelo::{Conteudo, Documento, Flutuante, PosicaoFlutuante, Trecho};
        let png = {
            let mut b = Vec::new();
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(200, 160, image::Rgb([44, 117, 171])))
                .write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).unwrap();
            b
        };
        let (origem, ..) = crate::imagem_compartilhada::preparar_insercao(&png).unwrap();
        let mut d = Documento::vazio();
        d.acrescentar(Conteudo::Imagem { origem, legenda: Vec::new(), largura: 150.0, altura: 120.0 });
        d.blocos[0].imagem.flutuante = Some(Flutuante { quebra: "square".into(), horizontal: PosicaoFlutuante { relativo: "column".into(), alinhar: "right".into(), deslocamento: 0.0 }, ..Default::default() });
        d.acrescentar(Conteudo::Paragrafo { texto: vec![Trecho::simples(&"O texto contorna a imagem solta, como no Word. ".repeat(14))] });
        let mut app = App::default();
        app.sessao = Sessao::com_documento(d);
        app.quadros.clear();
        app.atualizar();
        assert!(app.quadros[0].operacoes.iter().any(|o| matches!(o, crate::quadro::Operacao::Imagem { .. })));
        // Clicar seleciona; arrastar para a esquerda e soltar muda o lado, num Ctrl+Z.
        let (id, r, _) = app.sessao.imagens_soltas_na_pagina(0)[0];
        let _ = app.update(Msg::Clicar(0, r.x + 10., r.y + 10., false, 1));
        assert_eq!(app.solta.as_ref().map(|s| s.id), Some(id));
        let _ = app.update(Msg::Clicar(0, 120., r.y + 10., true, 1));
        assert!(app.fantasma_na_pagina(0).is_some());
        let _ = app.update(Msg::Soltar);
        let b = &app.sessao.documento().blocos[0];
        assert_eq!((b.id, b.imagem.flutuante.as_ref().unwrap().horizontal.alinhar.as_str()), (id, "left"));
        assert_eq!(app.solta.as_ref().map(|s| (s.id, s.arrasto.is_none())), Some((id, true)), "segue selecionada");
        // Duplo clique na margem de cima: edita o cabeçalho ali mesmo, como no Word.
        app.foco_documento = true;
        let _ = app.update(Msg::Clicar(0, 80., 20., false, 2));
        assert!(app.formulario.is_none() && app.sessao.faixa_em_edicao() == Some((0, false)));
        assert!(app.quadros[0].operacoes.iter().any(|o| matches!(o, crate::quadro::Operacao::Texto { texto, .. } if texto == "Cabeçalho")),
            "a página já mostra que está no cabeçalho, antes de digitar");
        if let Ok(caminho) = std::env::var("CAPTURA_CABECALHO_VAZIO") {
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1200., 640.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
        let tecla = |app: &mut App, k: keyboard::Key, t: Option<&str>| { let _ = app.update(Msg::Tecla(k, keyboard::Modifiers::default(), t.map(Into::into))); };
        let letra = |c: &str| keyboard::Key::Character(c.into());
        let nomeada = |n| keyboard::Key::Named(n);
        for c in ["A", "C", "M", "E", "x"] {
            tecla(&mut app, letra(c), Some(c));
        }
        tecla(&mut app, nomeada(keyboard::key::Named::Backspace), None);
        tecla(&mut app, nomeada(keyboard::key::Named::Tab), None);
        tecla(&mut app, nomeada(keyboard::key::Named::Tab), None);
        tecla(&mut app, letra("1"), Some("1"));
        assert_eq!(app.sessao.faixa_textos(0, false), ["ACME".to_string(), String::new(), "1".to_string()]);
        assert_eq!(app.sessao.documento().extras.cabecalho.esquerda, "ACME");
        if let Ok(caminho) = std::env::var("CAPTURA_CABECALHO") {
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1200., 640.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
        tecla(&mut app, nomeada(keyboard::key::Named::Escape), None);
        assert!(app.sessao.faixa_em_edicao().is_none() && app.faixa.is_none());
        // E no rodapé; um clique no corpo sai.
        let altura = app.sessao.cfg_da_pagina(0).altura;
        let _ = app.update(Msg::Clicar(0, 200., altura - 20., false, 2));
        assert_eq!(app.sessao.faixa_em_edicao(), Some((0, true)));
        let _ = app.update(Msg::Clicar(0, 200., 300., false, 1));
        assert!(app.sessao.faixa_em_edicao().is_none());
        if let Ok(caminho) = std::env::var("CAPTURA_CONTORNO") {
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1200., 640.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
    }

    #[test]
    fn galeria_de_estilos_de_tabela_aplica_pela_faixa() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Tabela));
        let _ = app.update(Msg::Comando(Comando::TabelaEstilo(2)));
        let fundo = app.sessao.documento().blocos.iter().find_map(|b| b.tabela.celula(0, 0).map(|c| c.fundo));
        assert_eq!(fundo, Some(0x2c75_abff));
        if let Ok(caminho) = std::env::var("CAPTURA_ESTILOS") {
            let _ = app.update(Msg::Aba(faixa::Aba::Tabela));
            app.atualizar();
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1300., 520.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(caminho, png).unwrap();
        }
    }

    #[test]
    fn botoes_dos_cantos_da_tabela_poem_e_tiram_linha_e_coluna() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Tabela));
        app.atualizar();
        let (id, caixa, comeca, termina) = app.sessao.tabelas_na_pagina(0)[0];
        assert!(comeca && termina && caixa.w > 100. && caixa.h > 10.);
        let dim = |app: &App| app.sessao.documento().blocos.iter().find(|b| b.id == id)
            .and_then(|b| featherdocs_core::alvo::dimensoes(&b.conteudo)).unwrap();
        assert_eq!(dim(&app), (3, 3));
        for (acao, esperado) in [("coluna+", (3, 4)), ("linha+", (4, 4)), ("linha-", (3, 4)), ("coluna-", (3, 3))] {
            let _ = app.update(Msg::TabelaCanto(id, acao));
            assert_eq!(dim(&app), esperado, "{acao}");
        }
        if let Ok(caminho) = std::env::var("CAPTURA_CANTOS") {
            app.atualizar();
            let (_, r, ..) = app.sessao.tabelas_na_pagina(0)[0];
            let pagina: Element<'_, Msg> = canvas(Pagina {
                quadro: &app.quadros[0], visao: &app.visao, numero: 0, escala: 1., ativa: true,
                imagens: &app.imagens, arrastando: false, tabelas: app.sessao.tabelas_na_pagina(0),
                soltas: Vec::new(), solta: None, fantasma: None, alcas: None, editando_faixa: false, cursor_faixa: None,
            }).width(app.quadros[0].largura).height(260.).into();
            let mouse = Some(Point::new(r.x + r.w + 11., r.y + 7.));
            let png = pelicano::capture(&pagina, Size::new(app.quadros[0].largura, 260.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), mouse);
            std::fs::write(caminho, png).unwrap();
        }
    }

    #[test]
    fn seletor_de_cor_da_faixa_abre_pinta_e_fecha() {
        use feather_ui::seletor_cor::Evento as E;
        let mut app = App::default();
        digitar(&mut app, "Texto colorido");
        app.sessao.selecionar_tudo();
        app.atualizar();
        let abrir = Msg::MenuFaixa(Some(faixa::MenuFaixa::Cor(AlvoCor::Texto)));
        let _ = app.update(abrir.clone());
        assert_eq!(app.cor_hex, "#000000");
        // Vermelho pelo canal R; a transparência não chega ao motor.
        let _ = app.update(Msg::SeletorCor(E::Canal(0, "255".into())));
        assert_eq!(app.visao.formato.cor, "#ff0000");
        let _ = app.update(Msg::SeletorCor(E::Canal(3, "128".into())));
        assert_eq!(app.visao.formato.cor, "#ff0000");
        assert_eq!((app.cor_hex.as_str(), app.cor_hsva[3]), ("#ff0000", 1.));
        if std::env::var_os("CAPTURA_SELETOR").is_some() {
            let png = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1100., 560.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
            std::fs::write(std::env::var("CAPTURA_SELETOR").unwrap(), png).unwrap();
        }
        // O mesmo botão fecha; Fechar também.
        let _ = app.update(abrir.clone());
        assert_eq!(app.menu_faixa, None);
        let _ = app.update(abrir);
        let _ = app.update(Msg::SeletorCor(E::Fechar));
        assert_eq!(app.menu_faixa, None);
    }

    #[test]
    fn app008_cor_invalida_nao_modifica_documento() {
        let mut app = App::default();
        digitar(&mut app, "Teste");
        app.sessao.selecionar_tudo();
        app.atualizar();
        let antes = app.sessao.documento().clone();
        let _ = app.update(Msg::CorEscolhida(AlvoCor::Texto, "#zz".into()));
        assert_eq!(app.sessao.documento(), &antes);
        assert!(!app.status.is_empty());
    }

    #[test]
    fn cht016_ribbon_insere_grafico_real_e_reabre_fdoz() {
        use featherdocs_core::modelo::{Conteudo, Documento, Trecho};
        use featherdocs_io::grafico_docs::{eh_grafico, Tipo};
        let celula = |s: &str| vec![Trecho::simples(s)];
        let mut doc = Documento::vazio();
        doc.acrescentar(Conteudo::Tabela {
            cabecalho: true,
            linhas: vec![
                vec![celula("Mês"), celula("Consumo")],
                vec![celula("Jan"), celula("12,5")],
                vec![celula("Fev"), celula("13")],
            ],
        });
        let mut app = App::default();
        app.sessao = Sessao::com_documento(doc);
        app.atualizar();
        let _ = app.update(Msg::Comando(Comando::Grafico(Tipo::Colunas)));
        let grafico = app.sessao.documento().blocos.iter()
            .find(|b| matches!(b.conteudo, Conteudo::Imagem { .. }))
            .expect("a Ribbon não inseriu um bloco de gráfico");
        let id = grafico.id;
        let Conteudo::Imagem { origem, .. } = &grafico.conteudo else { unreachable!() };
        assert!(eh_grafico(origem), "a Ribbon não utilizou o adaptador Charts");
        let salvo = featherdocs_io::fdoz::gravar(app.sessao.documento()).unwrap();
        assert_eq!(featherdocs_io::fdoz::ler(&salvo).unwrap(), *app.sessao.documento());

        app.sessao.ir_para_bloco(id);
        let versao_antes = app.sessao.versao();
        let _ = app.update(Msg::Comando(Comando::AtualizarGrafico));
        assert_eq!(app.sessao.versao(), versao_antes, "gráfico igual não deve sujar o documento");
        assert_eq!(app.sessao.documento().blocos.iter().filter(|b| b.id == id).count(), 1);
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        // Atualização idempotente não adiciona um passo; Undo desfaz a inserção.
        assert!(!app.sessao.documento().blocos.iter().any(|b| b.id == id));
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert!(app.sessao.documento().blocos.iter().any(|b| b.id == id));
    }

    /// Digita `texto` no fim do editor de código e faz a pausa passar.
    fn digitar_no_codigo(app: &mut App, texto: &str) {
        // O editor do pelicano edita o `Content` sozinho e avisa com `on_change`: aqui o texto muda
        // como se a pessoa colasse no fim, e chegam o clique e o aviso.
        let _ = app.update(Msg::CodigoFoco);
        let painel = app.codigo.as_mut().unwrap();
        painel.conteudo = pelicano::Content::with_text(&(painel.conteudo.text() + texto));
        let _ = app.update(Msg::CodigoMudou);
    }
    /// Desenha a janela uma vez: o editor de código só tem cursor depois de montado.
    fn montar_codigo(app: &App) {
        let _ = pelicano::capture(&app.view(WindowId::MAIN), Size::new(1200., 800.), 1., &app.tema(WindowId::MAIN), &mut pelicano::Renderer::new(), None);
    }
    fn vencer_pausa(app: &mut App) {
        if let Some(p) = app.codigo.as_mut() {
            p.ultima_edicao = p.ultima_edicao.map(|t| t - painel_codigo::PAUSA);
        }
        let _ = app.update(Msg::CodigoPulso);
    }

    #[test]
    fn codigo_abrir_gera_latex_e_alterna_markdown() {
        let mut app = App::default();
        digitar(&mut app, "Olá mundo");
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Latex)));
        let texto = app.codigo.as_ref().unwrap().conteudo.text();
        assert!(texto.contains("\\begin{document}"), "{texto}");
        assert!(texto.contains("Olá mundo"));
        assert!(!app.codigo.as_ref().unwrap().blocos.is_empty());
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Markdown)));
        assert_eq!(app.fonte_do_codigo(), Some(Fonte::Markdown));
        assert_eq!(app.codigo.as_ref().unwrap().conteudo.text().trim(), "Olá mundo");
        let principal = window::novo_id();
        app.janelas.principal = Some(principal);
        let _ = app.view(principal);
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Markdown)));
        assert!(app.codigo.is_none(), "o mesmo botão desliga o painel");
    }

    #[test]
    fn codigo_editado_vai_ao_documento_depois_da_pausa_e_desfaz_num_passo() {
        let mut app = App::default();
        digitar(&mut app, "Primeiro");
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Markdown)));
        let antes = app.sessao.documento().clone();
        digitar_no_codigo(&mut app, "\n\n## Segundo título\n");
        assert!(!app.foco_documento, "editar o código tira o foco da página");
        assert!(app.codigo.as_ref().unwrap().pendente());
        // O pulso antes da pausa não aplica nada.
        let _ = app.update(Msg::CodigoPulso);
        assert_eq!(app.sessao.documento(), &antes);
        vencer_pausa(&mut app);
        assert!(!app.codigo.as_ref().unwrap().pendente());
        assert!(app.sessao.documento().blocos.iter().any(|b| matches!(
            &b.conteudo, featherdocs_core::modelo::Conteudo::Titulo { nivel: 2, .. })));
        assert!(app.status.contains("aplicado"), "{}", app.status);
        // O texto da pessoa continua como ela escreveu.
        assert!(app.codigo.as_ref().unwrap().conteudo.text().contains("## Segundo título"));
        // Ctrl+Z (pelo editor) desfaz a aplicação inteira e o código volta.
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento().blocos, antes.blocos);
        assert!(!app.codigo.as_ref().unwrap().conteudo.text().contains("Segundo"));
        let _ = app.update(Msg::Comando(Comando::Refazer));
        assert!(app.codigo.as_ref().unwrap().conteudo.text().contains("## Segundo título"));
    }

    #[test]
    fn codigo_pendente_e_aplicado_antes_de_editar_a_pagina() {
        let mut app = App::default();
        digitar(&mut app, "Base");
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Markdown)));
        digitar_no_codigo(&mut app, "\n\nDo código\n");
        // Clicar na página antes da pausa aplica o código primeiro.
        let _ = app.update(Msg::Clicar(0, 20.0, 20.0, false, 1));
        let texto = featherdocs_io::exportar::texto_simples(app.sessao.documento());
        assert!(texto.contains("Do código"), "{texto}");
        assert!(app.foco_documento);
    }

    #[test]
    fn codigo_regenera_quando_a_pagina_muda_e_segue_o_bloco_clicado() {
        let mut app = App::default();
        digitar(&mut app, "Um");
        let _ = app.update(Msg::Tecla(keyboard::Key::Named(keyboard::key::Named::Enter),
            keyboard::Modifiers::default(), None));
        digitar(&mut app, "Dois");
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Latex)));
        app.foco_documento = true;
        digitar(&mut app, " três");
        let painel = app.codigo.as_ref().unwrap();
        assert!(painel.conteudo.text().contains("Dois três"));
        assert_eq!(painel.versao, app.sessao.versao());
        // O cursor do código está na linha do bloco do cursor da página.
        let id = app.sessao.cursor().foco.bloco;
        let de = painel.blocos.iter().find(|b| b.id == id).unwrap().de;
        montar_codigo(&app);
        let painel = app.codigo.as_ref().unwrap();
        assert_eq!(painel.linha_do_cursor(), de);
        assert_eq!(painel.conteudo.line(de + 1).unwrap().trim(), "Dois três");
        // Ir ao primeiro bloco pela estrutura leva o código junto.
        let primeiro = app.sessao.documento().blocos[0].id;
        let _ = app.update(Msg::IrBloco(primeiro));
        let painel = app.codigo.as_ref().unwrap();
        let de = painel.blocos.iter().find(|b| b.id == primeiro).unwrap().de;
        assert_eq!(painel.linha_do_cursor(), de);
    }

    #[test]
    fn codigo_clicado_leva_a_pagina_ao_bloco() {
        let mut app = App::default();
        digitar(&mut app, "Um");
        let _ = app.update(Msg::Tecla(keyboard::Key::Named(keyboard::key::Named::Enter),
            keyboard::Modifiers::default(), None));
        digitar(&mut app, "Dois");
        let primeiro = app.sessao.documento().blocos[0].id;
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Markdown)));
        assert_ne!(app.sessao.cursor().foco.bloco, primeiro);
        // O clique no editor: o aviso do clique, o cursor no começo e, ao soltar, a conferência do bloco.
        montar_codigo(&app);
        let _ = app.update(Msg::CodigoFoco);
        app.codigo.as_ref().unwrap().conteudo.go_to_line(1);
        let _ = app.update(Msg::CodigoCursor);
        assert_eq!(app.sessao.cursor().foco.bloco, primeiro);
        assert!(!app.foco_documento);
    }

    #[test]
    fn colar_tex_no_painel_de_documento_vazio_da_o_mesmo_que_abrir_o_arquivo() {
        // O cabeçalho do currículo de teste do usuário: faixa azul com nome e subtítulo.
        let tex = "\\documentclass{article}\n\\usepackage{xcolor}\n\\definecolor{darkblue}{HTML}{1A3A5C}\n\\definecolor{lightblue}{HTML}{D6E8F7}\n\\begin{document}\n\\noindent\n\\colorbox{darkblue}{%\n  \\begin{minipage}{\\dimexpr\\textwidth-2\\fboxsep\\relax}\n    \\vspace{8pt}\n    \\centering\n    \\textbf{\\LARGE\\color{white}Marcelo A. Gonçalves}\\\\[3pt]\n    {\\color{lightblue}Engenheiro Eletricista}\n    \\vspace{8pt}\n  \\end{minipage}%\n}\\par\n\\begin{center}\n  {\\small Vitória -- ES}\n\\end{center}\nTexto do perfil.\n\\end{document}\n";
        let lido = featherdocs_io::latex::ler(tex);
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Latex)));
        // Selecionar tudo e colar: o editor troca o texto inteiro e avisa.
        let _ = app.update(Msg::CodigoFoco);
        app.codigo.as_mut().unwrap().conteudo = pelicano::Content::with_text(tex);
        let _ = app.update(Msg::CodigoMudou);
        vencer_pausa(&mut app);
        let d = app.sessao.documento();
        assert_eq!(d.blocos.len(), lido.blocos.len());
        for (a, b) in d.blocos.iter().zip(&lido.blocos) {
            assert_eq!((&a.conteudo, a.atrib), (&b.conteudo, b.atrib));
        }
        assert_ne!(d.blocos[0].atrib.fundo, 0, "o nome fica na faixa (não some branco no branco)");
        assert_eq!(d.blocos[0].atrib.fundo, d.blocos[1].atrib.fundo, "uma faixa só para nome e subtítulo");
    }

    #[test]
    fn abrir_tex_mostra_o_texto_original_no_painel() {
        let tex = "\\documentclass{article}\n% meu comentário\n\\begin{document}\nTexto do arquivo.\n\\end{document}\n";
        let p = std::env::temp_dir().join(format!("featherdocs-codigo-{}.tex", std::process::id()));
        std::fs::write(&p, tex).unwrap();
        let doc = crate::arquivos::ler(&p).unwrap();
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Codigo(Fonte::Markdown)));
        let _ = app.update(Msg::Aberto(Ok(Some((p.clone(), doc)))));
        std::fs::remove_file(&p).unwrap();
        let painel = app.codigo.as_ref().unwrap();
        assert_eq!(painel.fonte, Fonte::Latex, "o painel passa à língua do arquivo");
        assert_eq!(painel.conteudo.text(), tex.trim_end_matches('\n').to_string() + "\n");
        assert!(app.caminho.is_none(), "salvar continua pedindo um .fdoz");
    }

    #[test]
    fn imprimir_mostra_as_folhas_que_vao_sair_com_a_marca() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Imprimir));
        let mut o = app.opcoes_pdf.clone().expect("a janela abriu");
        assert!(o.imprimir && app.previa.len() == app.quadros.len());
        o.marca = "RASCUNHO".into();
        let _ = app.update(Msg::OpcoesPdf(o));
        let (_, marca, q) = app.previa_marcada.as_ref().expect("a folha à vista ganhou a marca");
        assert_eq!(marca, "RASCUNHO");
        assert!(matches!(&q.operacoes[0], crate::quadro::Operacao::Texto { texto, angulo: Some(_), .. } if texto == "RASCUNHO"), "a marca vem antes do texto da página");
    }

    #[test]
    fn icones_do_conferir_existem() {
        for nome in ["file-export", "square", "text-size", "line-height", "alert-triangle", "checkbox", "pencil", "world"] {
            assert!(feather_ui::icones::existe(nome), "{nome}");
        }
    }

    #[test]
    fn regras_da_abnt_entram_no_conferir_so_quando_ligadas() {
        let mut app = App::default();
        let _ = app.update(Msg::Comando(Comando::Conferir));
        let abnt = |app: &App| app.conferencia.as_ref().unwrap().iter().any(|p| p.tipo == featherdocs_core::conferir::TipoDePendencia::AbntMargens);
        assert!(!abnt(&app), "desligada de fábrica");
        let _ = app.update(Msg::Comando(Comando::ConferirAbnt));
        assert!(abnt(&app), "ligada, as margens de 2,5 cm aparecem");
    }

        #[test]
    fn clicar_no_campo_do_formulario_marca_a_caixa_e_abre_a_lista() {
        use featherdocs_core::modelo::{Bloco, Conteudo, Documento, Marca, Trecho};
        let marca = |xml: &str, fim: bool| Trecho::objeto(Marca::Controle { xml: xml.into(), fim, bloco: false });
        let texto = vec![
            marca("<w14:checkbox><w14:checked w14:val=\"0\"/></w14:checkbox>", false), Trecho::simples("☐"), marca("", true),
            Trecho::simples(" Turno: "),
            marca("<w:alias w:val=\"Turno\"/><w:showingPlcHdr/><w:dropDownList><w:listItem w:displayText=\"Manhã\" w:value=\"1\"/></w:dropDownList>", false), Trecho::simples("Escolha"), marca("", true),
        ];
        let mut app = App::default();
        app.sessao = Sessao::com_documento(Documento { blocos: vec![Bloco::novo(1, Conteudo::Paragrafo { texto })], ..Documento::default() });
        app.sessao.ir_para(featherdocs_core::cursor::Pos { bloco: 1, celula: None, desl: 1 });
        app.clicar_campo();
        assert_eq!(app.sessao.controle_no_cursor().map(|(_, t)| t).as_deref(), Some("☒"), "o clique marca a caixa");
        assert!(app.campo_aberto.is_none());
        app.sessao.ir_para(featherdocs_core::cursor::Pos { bloco: 1, celula: None, desl: 13 });
        app.clicar_campo();
        assert_eq!(app.campo_aberto.as_ref().map(|(c, t)| (c.titulo.as_str(), t.as_str())), Some(("Turno", "")), "a lista abre, sem o texto de exemplo");
        let _ = app.update(Msg::CampoEscolher("Manhã".into()));
        assert!(app.campo_aberto.is_none());
        assert_eq!(app.sessao.controle_no_cursor().map(|(_, t)| t).as_deref(), Some("Manhã"));
    }

        #[test]
    fn modelo_da_pessoa_abre_como_documento_novo_sem_arquivo() {
        let pasta = std::env::temp_dir().join(format!("featherdocs-meu-modelo-{}", std::process::id()));
        let mut origem = Sessao::default();
        origem.inserir_texto("Ofício nº ___");
        let p = crate::meus_modelos::gravar_em(&pasta, "Ofício", origem.documento()).unwrap();
        let mut app = App::default();
        let _ = app.update(Msg::Inicio(crate::inicio::Evento::MeuModelo(p.clone())));
        assert_eq!(app.sessao.documento().blocos, origem.documento().blocos);
        assert!(app.caminho.is_none(), "salvar pede um nome novo: o modelo nunca é gravado por cima");
        let _ = std::fs::remove_dir_all(&pasta);
    }

        #[test]
    fn pagina_a_mais_so_refaz_as_da_vista_e_a_rolagem_acerta_as_outras() {
        let mut app = App::default();
        app.sessao.inserir_texto(&"linha\n".repeat(600));
        app.atualizar();
        let antes = app.quadros.len();
        assert!(antes > 8);
        app.sessao.ir_para_bloco(app.sessao.documento().blocos[0].id);
        app.sessao.inserir_texto(&"nova\n".repeat(60));
        app.atualizar();
        let (total, versao) = (app.sessao.total_de_paginas(), app.sessao.versao());
        assert!(total > antes);
        assert_eq!((app.quadros.len(), app.versao_dos_quadros.len()), (total, total));
        assert_eq!(app.versao_dos_quadros[0], versao, "a página à vista");
        assert_ne!(app.versao_dos_quadros[antes - 1], versao, "a longe fica para a rolagem");
        let y: f32 = app.quadros.iter().take(antes - 1).map(|q| q.altura * app.config.zoom + 24.).sum();
        let _ = app.update(Msg::Rolou(Vector::new(0., y)));
        assert_eq!(app.versao_dos_quadros[antes - 1], versao);
        // Menos páginas: as que sobraram saem.
        while app.sessao.total_de_paginas() >= antes { app.sessao.desfazer().unwrap(); }
        app.atualizar();
        assert_eq!((app.quadros.len(), app.versao_dos_quadros.len()), (app.sessao.total_de_paginas(), app.sessao.total_de_paginas()));
    }

    #[test]
    fn estrutura_guardada_muda_com_o_documento_e_ao_abrir_outro() {
        use featherdocs_core::modelo::{Bloco, Conteudo, Documento, Trecho};
        let titulo = |t: &str| Documento { blocos: vec![Bloco::novo(1, Conteudo::Titulo { nivel: 1, texto: vec![Trecho::simples(t)] })], ..Documento::default() };
        let mut app = App::default();
        app.sessao = Sessao::com_documento(titulo("Primeiro"));
        let ver = |app: &App| app.pela_versao(&app.estrutura_guardada, || app.sessao.estrutura()).iter().map(|t| t.texto.clone()).collect::<Vec<_>>();
        assert_eq!(ver(&app), ["Primeiro"]);
        // Outro documento recém-aberto, sem nenhuma edição: não pode mostrar a Estrutura do anterior.
        app.sessao = Sessao::com_documento(titulo("Segundo"));
        assert_eq!(ver(&app), ["Segundo"]);
        app.sessao.inserir_texto("!");
        assert_eq!(ver(&app), ["!Segundo"]);
    }

    #[test]
    fn reabrir_volta_ao_paragrafo_onde_parou() {
        let p = std::env::temp_dir().join(format!("featherdocs-posicao-{}.md", std::process::id()));
        std::fs::write(&p, "Um.\n\nDois.\n\nTrês.\n").unwrap();
        let mut app = App::default();
        let _ = app.update(Msg::Aberto(Ok(Some((p.clone(), crate::arquivos::ler(&p).unwrap())))));
        let terceiro = app.sessao.documento().blocos[2].id;
        app.sessao.ir_para_bloco(terceiro);
        app.guardar_posicao();
        let _ = app.update(Msg::Aberto(Ok(Some((p.clone(), crate::arquivos::ler(&p).unwrap())))));
        std::fs::remove_file(&p).unwrap();
        let foco = app.sessao.cursor().foco.bloco;
        assert_eq!(app.sessao.documento().blocos.iter().position(|b| b.id == foco), Some(2));
    }

    #[test]
    fn formularios_aplicam_no_motor_e_erro_mantem_aberto() {
        use crate::dialogos::Tipo;
        let mut app = App::default();
        let _ = app.update(Msg::FormAbrir(Tipo::Margens));
        assert!(!app.foco_documento);
        let _ = app.update(Msg::FormCampo(0, "3,0".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none() && app.foco_documento);
        assert!((app.sessao.documento().pagina.margem_esq - 3.0 * 72.0 / 2.54).abs() < 0.01);

        let _ = app.update(Msg::FormAbrir(Tipo::Margens));
        let _ = app.update(Msg::FormCampo(1, "abc".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_some(), "campo inválido não fecha o diálogo");
        let _ = app.update(Msg::Cancelar);
        assert!(app.formulario.is_none());

        let _ = app.update(Msg::FormAbrir(Tipo::Cabecalho));
        let _ = app.update(Msg::FormCampo(2, "{titulo}".into()));
        let _ = app.update(Msg::FormOk);
        assert_eq!(app.sessao.documento().extras.cabecalho.direita, "{titulo}");

        digitar(&mut app, "x");
        let _ = app.update(Msg::FormAbrir(Tipo::Link));
        let _ = app.update(Msg::FormCampo(0, "https://exemplo.org".into()));
        let _ = app.update(Msg::FormCampo(1, "site".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none());
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        let _ = app.update(Msg::Comando(Comando::Desfazer));
        assert_eq!(app.sessao.documento().extras.cabecalho.direita, "{titulo}");
    }

    #[test]
    fn menu_do_botao_direito_executa_e_fecha() {
        let mut app = App::default();
        digitar(&mut app, "abc");
        let _ = app.update(Msg::Rolou(Vector::new(0.0, 100.0)));
        // O ponto já vem na janela: a rolagem não entra na conta (no Iced vinha no conteúdo rolado).
        let _ = app.update(Msg::BotaoDireito(0, 20.0, 20.0, Point::new(50.0, 300.0)));
        assert_eq!(app.menu_contexto, Some(Point::new(50.0, 300.0)));
        let _ = app.update(Msg::DoMenu(Box::new(Msg::FormAbrir(crate::dialogos::Tipo::Comentario))));
        assert!(app.menu_contexto.is_none() && app.formulario.is_some());
        let _ = app.update(Msg::Cancelar);
        let _ = app.update(Msg::BotaoDireito(0, 20.0, 20.0, Point::new(50.0, 300.0)));
        let _ = app.update(Msg::Cancelar);
        assert!(app.menu_contexto.is_none());
    }

    #[test]
    fn nova_fonte_e_citacao_pelos_dialogos() {
        use crate::dialogos::Tipo;
        let mut app = App::default();
        let _ = app.update(Msg::FormAbrir(Tipo::NovaFonte));
        for (i, v) in [(0, "silva2023"), (1, "artigo"), (2, "Silva, Ana; Souza, Bia"), (3, "Um título"), (4, "2023")] {
            let _ = app.update(Msg::FormCampo(i, v.into()));
        }
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none(), "{}", app.status);
        let f = &app.sessao.documento().bibliografia.fontes[0];
        assert_eq!((f.chave.as_str(), f.autores.len(), f.autores[1].nome.as_str()), ("silva2023", 2, "Bia"));

        let _ = app.update(Msg::FormAbrir(Tipo::Citacao));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_some(), "sem fonte marcada não insere");
        let _ = app.update(Msg::FormCampo(0, "silva2023".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none(), "{}", app.status);
        assert!(format!("{:?}", app.sessao.documento().blocos).contains("(Silva; Souza, 2023)"));
    }

    #[test]
    fn nota_inserida_e_editada_pelo_dialogo() {
        use crate::dialogos::Tipo;
        let mut app = App::default();
        let _ = app.update(Msg::FormAbrir(Tipo::NotaRodape));
        let _ = app.update(Msg::FormCampo(0, "primeira".into()));
        let _ = app.update(Msg::FormOk);
        let bloco = app.sessao.documento().blocos[0].id;
        let pos = featherdocs_core::cursor::Pos { bloco, celula: None, desl: 0 };
        assert_eq!(app.sessao.nota_info(&pos).unwrap().fonte, "primeira");
        let _ = app.update(Msg::FormAbrir(Tipo::EditarNota(pos, false)));
        assert_eq!(app.formulario.as_ref().unwrap().campos[0], "primeira");
        let _ = app.update(Msg::FormCampo(0, "segunda".into()));
        let _ = app.update(Msg::FormOk);
        assert_eq!(app.sessao.nota_info(&pos).unwrap().fonte, "segunda");
    }

    #[test]
    fn novo_estilo_guarda_a_formatacao_e_exclui() {
        use crate::dialogos::Tipo;
        let mut app = App::default();
        digitar(&mut app, "abc");
        let _ = app.update(Msg::Comando(Comando::Alinhar("centro")));
        let _ = app.update(Msg::FormAbrir(Tipo::NovoEstilo));
        let _ = app.update(Msg::FormCampo(0, "Destaque".into()));
        let _ = app.update(Msg::FormOk);
        assert!(app.formulario.is_none(), "{}", app.status);
        let e = &app.sessao.documento().estilos.lista[0];
        assert_eq!((e.nome.as_str(), e.alinhamento), ("Destaque", featherdocs_core::modelo::Alinhamento::Centro));
        assert_eq!(app.sessao.estilo_com_nome_no_cursor(), e.id);
        let _ = app.update(Msg::Comando(Comando::EstiloExcluir));
        assert!(app.sessao.documento().estilos.lista.is_empty(), "{}", app.status);
    }

    #[test]
    fn recentes_sem_repetir_e_no_maximo_dez() {
        let mut c = crate::configuracao::Configuracao::default();
        for i in 0..12 {
            c.lembrar(std::path::Path::new(&format!("/tmp/{i}.fdoz")));
        }
        c.lembrar(std::path::Path::new("/tmp/5.fdoz"));
        assert_eq!(c.recentes.len(), 10);
        assert_eq!(c.recentes[0], PathBuf::from("/tmp/5.fdoz"));
        assert_eq!(c.recentes.iter().filter(|p| p.ends_with("5.fdoz")).count(), 1);
    }

    #[test]
    fn recursos_embutidos_e_localidade_cobrem_a_faixa() {
        let dados: serde_json::Value =
            serde_json::from_str(include_str!("../dados/pt-BR.json")).unwrap();
        for chave in [
            "inicio",
            "salvar",
            "negrito",
            "tabela",
            "configuracoes",
            "salvar_pendente",
        ] {
            assert!(dados.get(chave).is_some());
        }
        assert!(crate::pagina::carregar_imagem("https://exemplo.com/imagem.png").is_none());
        assert!(crate::pagina::carregar_imagem("/tmp/imagem.png").is_none());
    }
}

/// Os diálogos de arquivo começam na pasta FeatherDocs dos Documentos,
/// se ela existir.
/// Abre um endereço ou arquivo no programa que o sistema escolhe (navegador, leitor de PDF).
/// Abre `alvo` no programa do sistema; uma thread espera o processo terminar, senão ele fica "defunto" até o app fechar.
/// O cabeçalho (`rodape = false`) ou rodapé da `pagina` em edição; o cursor no texto `campo`
/// (0 esquerda, 1 centro, 2 direita), antes do caractere `desl`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EdicaoFaixa {
    pagina: usize,
    rodape: bool,
    campo: usize,
    desl: usize,
}

impl App {
    /// A edição da faixa, se o motor ainda está nela (abrir outro documento a encerra).
    fn faixa_ativa(&mut self) -> Option<EdicaoFaixa> {
        if self.sessao.faixa_em_edicao().is_none() {
            self.faixa = None;
        }
        self.faixa
    }

    fn faixa_sair(&mut self) {
        self.faixa = None;
        self.figura = None;
        self.sessao.faixa_editar(None);
        self.status.clear();
    }

    fn faixa_inserir(&mut self, texto: &str) {
        let Some(f) = self.faixa else { return };
        let texto: String = texto.chars().filter(|c| !c.is_control()).collect();
        let mut t = self.sessao.faixa_textos(f.pagina, f.rodape);
        let i = t[f.campo].char_indices().nth(f.desl).map_or(t[f.campo].len(), |(i, _)| i);
        t[f.campo].insert_str(i, &texto);
        self.sessao.faixa_textos_definir(f.pagina, f.rodape, t);
        self.faixa = Some(EdicaoFaixa { desl: f.desl + texto.chars().count(), ..f });
    }

    /// As teclas na faixa em edição: texto, setas, apagar, Tab entre os três lugares e Esc para sair.
    fn tecla_na_faixa(&mut self, k: &keyboard::Key, m: keyboard::Modifiers, t: Option<&str>) {
        use keyboard::{key::Named, Key};
        let Some(f) = self.faixa else { return };
        let mut textos = self.sessao.faixa_textos(f.pagina, f.rodape);
        let n = textos[f.campo].chars().count();
        let mut novo = f;
        match k {
            Key::Named(Named::Escape) => return self.faixa_sair(),
            Key::Named(Named::Tab) => {
                novo.campo = if m.shift() { (f.campo + 2) % 3 } else { (f.campo + 1) % 3 };
                novo.desl = textos[novo.campo].chars().count();
            }
            Key::Named(Named::ArrowLeft) => novo.desl = f.desl.saturating_sub(1),
            Key::Named(Named::ArrowRight) => novo.desl = (f.desl + 1).min(n),
            Key::Named(Named::Home) => novo.desl = 0,
            Key::Named(Named::End) => novo.desl = n,
            Key::Named(Named::Backspace | Named::Delete) => {
                let apagar = if matches!(k, Key::Named(Named::Backspace)) { f.desl.checked_sub(1) } else { (f.desl < n).then_some(f.desl) };
                let Some(a) = apagar else { return };
                textos[f.campo] = textos[f.campo].chars().enumerate().filter(|(i, _)| *i != a).map(|(_, c)| c).collect();
                self.sessao.faixa_textos_definir(f.pagina, f.rodape, textos);
                novo.desl = a;
            }
            _ if m.control() && !m.alt() => return,
            _ => {
                if let Some(t) = t.filter(|t| !t.chars().any(char::is_control)) {
                    self.faixa_inserir(t);
                }
                return;
            }
        }
        self.faixa = Some(novo);
    }
}

/// A imagem solta selecionada na página (`Sessao::imagens_soltas_na_pagina`).
struct Solta {
    id: u64,
    arrasto: Option<Arrasto>,
}

/// O arrasto da imagem solta: onde o mouse a pegou (em relação ao canto dela), onde apertou e onde está.
struct Arrasto {
    pega: (f32, f32),
    de: (usize, f32, f32),
    agora: (usize, f32, f32),
}

impl App {
    /// A sombra da imagem solta que está sendo arrastada, se o mouse está na página `pagina`.
    fn fantasma_na_pagina(&self, pagina: usize) -> Option<pelicano::Rect> {
        let s = self.solta.as_ref()?;
        let a = s.arrasto.as_ref().filter(|a| a.agora.0 == pagina && a.agora != a.de)?;
        let (_, r, _) = self.sessao.imagens_soltas_na_pagina(a.de.0).into_iter().find(|(id, ..)| *id == s.id)?;
        Some(pelicano::Rect::new(Point::new(a.agora.1 - a.pega.0, a.agora.2 - a.pega.1), Size::new(r.w, r.h)))
    }
}

/// O painel Estrutura: largura padrão, mínima, e abaixo de quanto o arrasto o fecha (pixels da janela).
pub const LARGURA_ESTRUTURA: f32 = 220.0;
const LARGURA_ESTRUTURA_MIN: f32 = 140.0;
const LARGURA_ESTRUTURA_SOME: f32 = 60.0;

pub(crate) fn abrir_no_sistema(alvo: &std::ffi::OsStr) -> std::io::Result<()> {
    // O explorer se perde em endereço com `?` e `&` (o rascunho de e-mail); o rundll32 o recebe inteiro.
    #[cfg(target_os = "windows")]
    let r = if alvo.to_str().is_some_and(|a| ["http://", "https://", "mailto:"].iter().any(|p| a.starts_with(p))) {
        std::process::Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(alvo).spawn()
    } else {
        std::process::Command::new("explorer").arg(alvo).spawn()
    };
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(alvo).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(alvo).spawn();
    let mut filho = r?;
    std::thread::spawn(move || filho.wait());
    Ok(())
}

/// "Abrir": todos os formatos lidos num filtro só, e um filtro por formato.
fn dialogo_de_abrir() -> rfd::AsyncFileDialog {
    dialogo_de_arquivo()
        .add_filter(tr("Todos os documentos"), &["fdoz", "docx", "md", "markdown", "tex", "zip"])
        .add_filter("FeatherDocs", &["fdoz"])
        .add_filter("Word", &["docx"])
        .add_filter("Markdown", &["md", "markdown"])
        .add_filter("LaTeX", &["tex"])
        .add_filter(tr("Projeto LaTeX (.zip)"), &["zip"])
}

fn dialogo_de_arquivo() -> rfd::AsyncFileDialog {
    let casa = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let pasta = casa.and_then(|c| ["Documentos", "Documents"].iter().map(|d| c.join(d).join("FeatherDocs")).find(|p| p.is_dir()));
    match pasta {
        Some(p) => rfd::AsyncFileDialog::new().set_directory(p),
        None => rfd::AsyncFileDialog::new(),
    }
}

/// O que o painel mostra de um arquivo do projeto.
pub enum Visto {
    Texto(String),
    /// A imagem na resolução original e o tamanho dela em pixels.
    Imagem(pelicano::Image, u32, u32),
    Aviso(String),
}

/// A data de hoje por extenso no idioma da interface ("18 de outubro de 2026").
/// shortcut: conta o dia em UTC (sem fuso); perto da meia-noite pode mostrar o dia vizinho.
/// A palavra que o motor escreve no documento: na língua dele (inglês, espanhol), senão na da interface.
fn rotulo_do_documento(idioma: &str, pt: &'static str) -> String {
    featherdocs_core::paginacao::rotulo_no_idioma(idioma, pt).unwrap_or_else(|| tr(pt)).to_string()
}

fn hoje_por_extenso() -> String {
    let (ano, mes, dia) = hoje();
    let i = (mes - 1) as usize;
    match crate::localidade::atual() {
        "en-US" => format!("{} {dia}, {ano}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][i]),
        "es-ES" => format!("{dia} de {} de {ano}", ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"][i]),
        _ => format!("{dia} de {} de {ano}", ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"][i]),
    }
}

/// Ano, mês e dia de hoje (em UTC, como [`hoje_por_extenso`]).
fn hoje() -> (i64, i64, i64) {
    let dias = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Dias desde 1970-01-01 → ano, mês e dia do calendário civil.
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    (ano, mes, dia)
}

/// A tela sozinha numa pilha, como fica sob um menu aberto: o estado do pelicano (a rolagem do
/// documento) é guardado pelo caminho na árvore, e abrir ou fechar um menu não pode mudar esse caminho.
fn so(base: Element<'_, Msg>) -> Element<'_, Msg> {
    pelicano::stack![base].width(Length::FILL).height(Length::FILL).into()
}

/// O tema escuro pedido: o escolhido, ou no automático o do sistema.
fn tema_escuro(automatico: bool, escuro: bool) -> bool {
    // shortcut: o `dark_light` do pelicano dá claro no GNOME com `color-scheme` = prefer-dark; aqui se
    // pergunta ao gsettings também. Tirar quando o pelicano detectar direito.
    let gnome = || {
        std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output()
            .is_ok_and(|s| String::from_utf8_lossy(&s.stdout).contains("dark"))
    };
    escuro_resolvido(automatico, escuro) || automatico && cfg!(target_os = "linux") && gnome()
}
