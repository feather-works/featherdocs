# Paridade de abrangência do leitor LaTeX (FeatherDocs)

Levantamento de 18/10/2026, feito só lendo o código. **Conferido em 15/12/2026:** cada item que estava como `faz em parte`, `ignora em silêncio`, `avisa` ou `não faz` foi rodado com um trecho mínimo no leitor (`latex::ler_com_avisos`), olhando os blocos, a formatação e os avisos que saem. A coluna Estado mostra o resultado dessa rodada; muito do que faltava em outubro já funciona. Numa segunda passada os itens `faz em parte` de figura, tabela, referência, citação e título também foram rodados. A coluna "Onde no código" ficou como em outubro (os números de linha andaram). Itens sem a marca de conferência que continuam "(inferido)" não foram rodados.

**Relação com o inventário anterior.** Já existe `docs/PARIDADE-LATEX.md` (medição de 15/10/2026, gerada por exemplo `paridade_latex` que roda o leitor). Este documento é outra coisa: uma leitura do código, comando por comando, para responder "o leitor trata isto ou não". Não substitui a medição e não a corrige. Onde os dois se cruzam, a medição real vale mais que a leitura.

## Método e legenda

- Caminhos de código são relativos a `crates/featherdocs-io/src/` (ex.: `latex.rs:1145`, `latex/avisos.rs:182`). Fórmulas vão ao crate `feather-math` sem auditoria da matemática.
- Um item só recebe `faz` quando achei o tratamento no código. Quando não achei, a linha diz "não achei".
- Itens marcados "(inferido)" são comportamentos que deduzi lendo o código, sem executar. Devem ser confirmados com um trecho mínimo no exemplo de paridade.
- Estados, definidos pelo que aparece no documento lido:
  - `faz`: tratado e com efeito igual ao do LaTeX dentro do escopo do item.
  - `faz em parte`: tratado, mas falta algo (o que falta vem depois do traço).
  - `ignora em silêncio`: some do documento sem aviso e sem efeito.
  - `avisa`: não tratado; o leitor registra aviso (`avisos.rs`). O texto pode sumir ou vazar, o que vem na descrição.
  - `não faz`: não tratado e sem aviso, ou tratado de jeito que produz saída errada sem aviso (ex.: `\pageref` sai `[chave]`).
- Regra geral do código, verificada em `latex.rs:989` (função `barra`, fallback no fim da função): um comando desconhecido com argumento `{…}` tem o argumento impresso como texto e gera aviso. Por isso `\cref{fig:a}` sai `fig:a` e `\parbox{5cm}{x}` sai `5cm x`.
- Regra do preâmbulo: o leitor só analisa o preâmbulo para classe, pacotes (`pacotes.rs:7`), `\title`, `\author`, geometria, cabeçalho, cores, macros e `\setlist`. Outros comandos do preâmbulo somem sem aviso (ex.: `\newtcolorbox`, `\titlespacing`, `\lstdefinestyle`).

---

## 1. Núcleo LaTeX

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\documentclass[opções]{classe}` | Define a classe, o corpo (10/11/12 pt) e o papel | faz em parte - aceita article, report, book, letter, scrartcl, scrreprt, scrbook, extarticle, extreport, memoir, abntex2, minimal; corpo 10/11/12 pt; papel só a4paper e letterpaper; a5paper e b5paper somem sem aviso | `latex.rs:773` (Classe::do_preambulo), `latex.rs:301` (configurar_pagina), `latex/avisos.rs:216` |
| Classe desconhecida | Classe qualquer | avisa - sai como article e registra aviso de classe (conferido) | `latex/avisos.rs:216`, `latex/pacotes.rs:8` |
| Texto corrido e parágrafos (linha em branco) | Parágrafo | faz | `latex.rs:1865` (paragrafo), `latex.rs:1876` (fim_do_paragrafo) |
| `\\` e `\newline` | Quebra de linha | faz | `latex.rs:989` (barra, ramo `\\`) |
| `\linebreak` | Quebra de linha | faz | `latex.rs:989` |
| `\par` | Fim de parágrafo | faz | `latex.rs:1876` (fim_do_paragrafo), `latex.rs:1453` (IGNORADOS) |
| `\\[2mm]` (com medida) | Espaço vertical entre parágrafos | faz em parte - a medida vira espaço no fim do parágrafo; dentro de tabela o `[2mm]` vaza como texto na célula seguinte (inferido) | `latex.rs:1876`, `latex.rs:2253` |
| `\noindent`, `\indent` | Recuo da primeira linha | faz - o `\noindent` tira o recuo de primeira linha do parágrafo; o `\indent` some | `latex.rs:1453` (IGNORADOS), `latex.rs:401` (exportação) |
| `\bigskip`, `\medskip`, `\smallskip` | Espaço vertical padrão | faz - vira espaço depois do parágrafo (12 pt no `\bigskip`) | `latex.rs:1453` (IGNORADOS) |
| `\vspace{medida}` | Espaço vertical | faz em parte - vale entre blocos e no fim de parágrafo; dentro de parágrafo na linha é consumido e some | `latex.rs:1685` (declaracao_de_bloco), `latex.rs:1024` |
| `\vspace*{\fill}` no fim do corpo | Texto centralizado ou na base da página | faz | `latex.rs:366` (extras_da_pagina) |
| `\hspace{medida}`, `\hspace*` | Espaço horizontal | faz em parte - vira espaços inquebráveis com a largura da fonte (aproximação) | `latex.rs:1011` |
| `\hfill`, `\hfil` | Espaço que empurra o texto | faz em parte - vira tabulação no texto; o efeito de empurrar depende do fim da linha | `latex.rs:1143` (simbolo), `latex.rs:1011` |
| `\quad`, `\qquad`, `\,`, `\;`, `\!`, `\:`, `\enspace`, `\thinspace` | Espaços curtos | faz - viram um espaço (todos iguais, sem medida) | `latex.rs:1129` (simbolo) |
| `\ ` (contrabarra e espaço) | Espaço | faz | `latex.rs:1129` |
| `~` | Espaço inquebrável | faz | `latex.rs:888` (corre) |
| `\setlength{\comprimento}{medida}` no corpo | Muda medidas | ignora em silêncio - consome os dois argumentos e não aplica nada | `latex.rs:1024` |
| `\setlength{\parskip}{…}` no preâmbulo | Espaço entre parágrafos | faz | `latex.rs:265` (comprimento_definido) |
| `\setlength{\parindent}{…}` no preâmbulo | Recuo | faz - o recuo de primeira linha vale nos parágrafos (não no primeiro depois do título, como no LaTeX) | `latex.rs:265` (só parskip é lido) |
| `\onehalfspacing`, `\doublespacing`, `\singlespacing`, `\linespread` (setspace) | Entrelinha 1,5 ou 2 (ABNT pede 1,5) | faz - a entrelinha estica (1,25 no `\onehalfspacing`, 1,667 no `\doublespacing`, valor do `\setstretch`/`\linespread`) | `latex/avisos.rs:184` (comando_conhecido) |
| `\baselinestretch` via `\renewcommand` | Entrelinha | ignora em silêncio - sem aviso e sem efeito na entrelinha (use `\linespread` ou setspace) | `latex.rs:1450` (SEM_EFEITO), `latex.rs:1741` |
| `\centering`, `\raggedright`, `\raggedleft` entre blocos | Alinhamento do bloco seguinte | faz | `latex.rs:1685` (declaracao_de_bloco) |
| `\centering`, `\raggedright` dentro de parágrafo | Alinhamento | ignora em silêncio - some na linha; o alinhamento só vale entre blocos | `latex.rs:1143` (simbolo, lista de vazios) |
| `\raggedright` no preâmbulo (ou `ragged2e`) | Texto sem justificar por padrão | faz | `latex.rs:77` (ler_texto, campo alinhamento do Ctx) |
| `\begin{center}`, `flushleft`, `flushright`, `justify`, `raggedright` | Alinhamento de trecho | faz | `latex.rs:2060` (ambiente) |
| `\tiny` a `\Huge` (declarações) | Tamanho do texto | faz | `latex.rs:970` (declaracao), `latex.rs:790` (tamanho_de) |
| `\fontsize{t}{b}\selectfont` | Tamanho exato | faz | `latex/linha.rs:10` (extra); `\selectfont` em `latex.rs:1453` |
| `\bfseries`, `\bf`, `\mdseries`, `\itshape`, `\it`, `\em`, `\slshape`, `\sl`, `\upshape`, `\ttfamily`, `\tt`, `\normalfont`, `\rm` | Declarações de série, forma e família | faz | `latex.rs:970` (declaracao) |
| `\rmfamily`, `\sffamily` | Família serifada ou sem serifa | faz - `\sffamily` e `\rmfamily` mudam a família do trecho | `latex.rs:970`, `latex.rs:773` (Classe::do_preambulo, `\sfdefault`) |
| `\textbf`, `\mathbf` (fora de `$`) | Negrito | faz | `latex.rs:1157` (com_argumento) |
| `\textit`, `\textsl`, `\emph`, `\mathit` | Itálico | faz | `latex.rs:1157` |
| `\textup`, `\textrm`, `\textnormal`, `\text`, `\mbox` | Texto normal dentro de fórmula ou caixa | faz | `latex/linha.rs:19` |
| `\textsf` | Sem serifa | faz | `latex.rs:1157` |
| `\texttt`, `\code`, `\verb`, `\lstinline` (com chaves) | Código | faz em parte - com chaves sim; `\verb` com delimitador de barra não (ver linha seguinte) | `latex.rs:1169` |
| `\verb` com delimitador de barra (não é chave) | Código em linha | faz - `\verb|…|` e `\verb+…+` saem como código | `latex.rs:1169`, `latex.rs:1187` (fallback de barra) |
| `\underline`, `\uline` | Sublinhado | faz | `latex.rs:1157` |
| `\sout`, `\st` | Tachado | faz | `latex.rs:1157` |
| `\ul`, `\xout`, `\dashuline` (ulem) | Sublinhados e tachados extras | faz - `\ul`/`\uline` sublinham, `\xout`/`\sout` riscam, `\dashuline` sublinha | sem tratamento (fallback de `latex.rs:1187`) |
| `\hl`, `\sethlcolor` (soul) | Marca-texto | faz | `latex/linha.rs:25` (sethlcolor), `latex/linha.rs:30` (hl) |
| `\textsuperscript`, `\textsubscript` | Expoente e índice | faz | `latex/linha.rs:38` |
| `\MakeUppercase`, `\uppercase`, `\MakeLowercase`, `\lowercase` | Caixa | faz | `latex.rs:1206` (trocar_caixa) |
| `\textsc`, `\scshape` | Versalete | faz - versalete (minúsculas em maiúsculas menores) | `latex/linha.rs:1` (só menciona no comentário); sem tratamento |
| `\LaTeX`, `\TeX` | Logotipos | faz | `latex.rs:1129` (simbolo) |
| `\LaTeXe` | Logotipo | faz - sai `LaTeX2ε` | sem tratamento |
| `\today` | Data atual | faz - vira o campo de data do documento | `latex.rs:1145` (simbolo, ramo `"today"` vira ""); `exportar.rs:212` |
| `\date{…}` | Data no título | faz - a data entra no `\maketitle` | `latex.rs:1453` (IGNORADOS), `latex.rs:1788` (titulo_do_documento) |
| `\title{…}`, `\author{…}` | Título e autor | faz | `latex.rs:1666` (ramo), `latex.rs:1776` (guardar_meta) |
| `\maketitle` | Bloco de título | faz - título, autor e data centrados (com `\thanks` em nota) | `latex.rs:1632`, `latex.rs:1788` |
| `\thanks{…}` | Nota no título | faz - vira nota de rodapé do autor | `latex.rs:1187` (fallback) |
| `\and` (entre autores) | Separa autores | faz - os autores saem juntos no `\maketitle` | sem tratamento |
| `\part{…}` | Divisão de nível acima de capítulo | faz - vira título de divisão centrado e sem número | `latex.rs:1443` (DIVISOES não tem part) |
| `\chapter{…}`, `\section{…}`, `\subsection{…}`, `\subsubsection{…}`, `\paragraph{…}`, `\subparagraph{…}` | Divisões | faz | `latex.rs:1443` (DIVISOES), `latex.rs:1797` (divisao) |
| `\section*{…}` (sem número) | Título sem numeração | faz | `latex.rs:226` (numerar_como_o_fonte) |
| `\section[curto]{longo}` | Título com versão curta para sumário | faz - no texto vale o longo; o curto vai para o sumário (`Bloco::curto`, que volta no .fdoz, no .docx como campo `TC`, com o sumário e a lista do Word montados por `TC` (`\f`/`\l`) para o F9 manter o curto, e na exportação para LaTeX) (conferido 16/12) | `latex.rs` (divisao) |
| `\appendix` | Apêndices com letras | faz - os títulos seguintes ficam marcados como apêndice (numeração por letra) | `latex/avisos.rs:182` (comando_conhecido) |
| `\frontmatter`, `\mainmatter`, `\backmatter` | Divisão do livro | ignora em silêncio - sem aviso; a numeração romana do `\frontmatter` não é aplicada | `latex/avisos.rs:182` |
| `\tableofcontents` | Sumário | faz | `latex.rs:1639` (bloco) |
| `\listoffigures`, `\listoftables` | Lista de figuras e tabelas | faz | `latex.rs:1570` (bloco, ramos de `\listof…`) |
| `\listof…` (outras listas, ex.: algorithm) | Outras listas | avisa - `\listofalgorithms` e outras listas sem modelo avisam; `\listoffigures`/`\listoftables` funcionam | sem tratamento |
| `\label{rótulo}` | Marca um ponto para referência | faz | `latex.rs:1497` (rotular), `latex.rs:1392` (numeros_dos_rotulos) |
| `\ref{rótulo}` | Número do objeto marcado | faz - link interno com o número; com `\chapter`, a seção sai "1.1" | `latex.rs:1177`, `latex.rs:1187`, `latex.rs:1392` |
| `\autoref{rótulo}` | Referência com nome | faz - sai o tipo e o número ("Seção 1.1", "Figura 1"), com link; com `babel` em inglês ou espanhol, na língua dele ("Figure 1", "Sección 1") | `latex.rs:1177` |
| `\eqref{rótulo}` | Número de equação entre parênteses | faz | `latex.rs:1178` |
| `\pageref{rótulo}` | Número da página | faz - vira referência de página que a sessão preenche ao paginar; `\pageref{LastPage}` vira o campo de total de páginas | `latex.rs:1187`, `latex.rs:429` |
| `\footnote{…}` | Nota de rodapé | faz | `latex.rs:1188` |
| `\endnote{…}` | Nota final | faz | `latex.rs:1188` |
| `\footnotemark`, `\footnotetext` | Nota com marca separada | faz - o `\footnotetext` vira a nota no lugar do `\footnotemark` | sem tratamento |
| `\nocite{*}` | Lista todas as fontes | faz | `latex.rs:1720` (referencias), `latex.rs:77` (ler_texto, `nocite{*}`) |
| `\nocite{chave}` | Cita sem marcar | ignora em silêncio - a chave específica é descartada; só `*` tem efeito (não confirmado com `.bib` externo) | `latex.rs:1720` |
| `\hrule` | Linha horizontal | faz | `latex.rs:1642` (bloco) |
| `\rule[elev]{larg}{alt}` | Régua de tamanho livre | faz - vira um traço (objeto) no texto | sem tratamento |
| `\newpage` | Quebra de página | faz | `latex.rs:1637` (bloco) |
| `\clearpage`, `\pagebreak` | Quebra de página | faz - `\clearpage`, `\pagebreak` e `\newpage` viram quebra de página | `latex.rs:1453` (IGNORADOS) |
| `\cleardoublepage` | Quebra até página ímpar | faz - vira quebra de página (sem a página em branco do lado ímpar) | sem tratamento |
| `\vfill` | Espaço que empurra o resto | ignora em silêncio | `latex.rs:1453` (IGNORADOS) |
| `\hyphenation`, `\sloppy`, `\fussy`, `\frenchspacing`, `\microtype` | Ajustes finos do TeX | ignora em silêncio (não afetam o leitor) | `latex/avisos.rs:180`, `latex.rs:1453` |
| `\%`, `\&`, `\$`, `\#`, `\_`, `\{`, `\}` | Caracteres especiais | faz | `latex.rs:1129` (simbolo) |
| `\textbackslash` | Contrabarra | faz | `latex.rs:1129` |
| `\textasciitilde`, `\textasciicircum`, `\textless`, `\textgreater` | Caracteres | faz em parte - `\textless` e `\textgreater` saem; `\textasciitilde` e `\textasciicircum` avisam e somem | sem tratamento |
| `\textbar`, `\textbullet`, `\textendash`, `\textemdash` | Caracteres | faz | `latex.rs:1129` |
| `\S`, `\copyright`, `\ldots`, `\dots`, `\textellipsis` | Símbolos | faz | `latex.rs:1129` |
| `\P`, `\dag`, `\ddag`, `\pounds`, `\texteuro`, `\euro`, `\textregistered`, `\texttrademark`, `\textdegree` | Símbolos | faz - saem ¶ † ‡ £ € ® ™ ° | sem tratamento |
| `\ss`, `\o`, `\O`, `\ae`, `\AE`, `\oe`, `\OE`, `\aa`, `\AA`, `\i`, `\j` | Letras especiais | faz - saem ß ø Ø æ Æ œ Œ å Å ı ȷ | sem tratamento |
| `\'`, `` \` ``, `\^`, `\"`, `\~`, `\c` (com ou sem chaves) | Acentos | faz em parte - só para vogais com a tabela de `compor` (`latex.rs:1259`) e ç/Ç e ñ/Ñ | `latex.rs:1241` (acento), `latex.rs:1259` (compor) |
| `\'{\i}` (acento sobre i sem pingo) | Í | faz - sai í | `latex.rs:1241`, `latex.rs:1259` |
| `\=`, `\.`, `\u`, `\v`, `\H`, `\k`, `\r`, `\d`, `\b`, `\t` | Outros acentos | faz - saem ā ż ă č ő ą å ạ a̱ o͡o | sem tratamento |
| `\`` `` ` `` e `''`, `--`, `---` (aspas e travessões) | Aspas e travessões | faz | `latex.rs:925` (pontuacao) |
| `\hypersetup{…}` no preâmbulo | Opções de links | ignora em silêncio (no preâmbulo) | `latex/avisos.rs:182` |
| `\hypersetup{…}` no corpo | Opções de links | faz - as opções não vazam no texto | `latex.rs:1187` |
| `\input{arquivo}`, `\include{arquivo}` | Inclui outro arquivo | faz em parte - com o projeto (zip ou pasta) inclui; `\include` vira `\input` e não quebra a página (inferido); sem o arquivo, avisa | `latex/projeto.rs:128` (incluir), `latex/projeto.rs:153` |
| `\usepackage[…]{pacote}`, `\RequirePackage` | Carrega pacotes | faz em parte - pacote fora da lista conhecida gera aviso; as opções são lidas só por pacote (geometry, por exemplo) | `latex/avisos.rs:197` (pacote_conhecido), `latex/avisos.rs:221` (pacotes_do_preambulo), `latex/pacotes.rs:7` |
| `\title`, `\author` no preâmbulo | Dados do documento | faz | `latex.rs:77` (ler_texto) |
| `\newcommand{\nome}[n]{corpo}` | Macro com argumentos (`#1…#n`) | faz em parte - ver seção 8 | `latex.rs:622` (extrair_definicoes), `latex.rs:681` (expandir_macros) |
| `\renewcommand{\arraystretch}{x}` | Altura das linhas da tabela | faz | `latex.rs:1741` (ignorado), `latex.rs:1335` (estica_do) |
| `\renewcommand{\bibname}`, `\refname` (vazio) | Tira o título da bibliografia | faz | `latex.rs:1741` |
| `\renewcommand{\figurename}`, `\tablename`, `\contentsname` e outros nomes | Nome dos rótulos | avisa - SemEfeito (só bibname, refname e arraystretch são lidos) | `latex.rs:1450` (SEM_EFEITO), `latex.rs:1741` |

---

## 2. Floats: figure, table, \caption, posições

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\begin{figure}` (e `figure*`) | Flutuante com imagem e legenda | faz - cada `\includegraphics` vira um bloco de imagem; a legenda fica depois | `latex.rs:2053` (ambiente), `latex.rs:2110` (figura), `latex.rs:2137-2151` (remoção de todos os `\includegraphics`) |
| Segunda e demais imagens dentro de uma figura | Imagens extras | faz - cada imagem vira um bloco de imagem; a legenda fica depois | `latex.rs:2146-2151` |
| `\begin{table}` (e `table*`) com tabular | Tabela flutuante | faz em parte - a tabela sai no fluxo; a posição flutuante é perdida | `latex.rs:2055-2058` |
| `\begin{table}` com imagem dentro | Figura | faz (vira figura) | `latex.rs:2055` |
| Posições `[h]`, `[!htpb]`, `[H]`, `[t]` | Onde o flutuante vai | ignora em silêncio - o bloco fica onde está no texto (comentário no código) | `latex.rs:2016` (ambiente, pula `[…]`) |
| `\caption{…}` dentro de figura ou tabela | Legenda numerada ("Figura 1 – …") | faz | `latex.rs:2123` (legenda na figura), `latex.rs:1833` (legenda_solta), `latex.rs:1855` (push_legenda) |
| `\caption[curta]{longa}` | Legenda com versão curta para lista | faz - a longa fica na legenda e a curta vai para a lista de figuras ou de tabelas (conferido 16/12) | `latex.rs` (legenda_solta, figura) |
| `\captionof{figure}{…}`, `\captionof{table}{…}` | Legenda fora de flutuante | faz | `latex.rs:1833` |
| `\caption` antes da imagem (ordem da ABNT) | Legenda acima da figura | faz | `latex.rs:2110` (figura, `em_cima`) |
| `\label` dentro de figura ou tabela | Rótulo do flutuante | faz | `latex.rs:2137` (figura) |
| `\centering` dentro de figura | Figura centralizada | faz | `latex.rs:2110` (figura, `resto.contains("\\centering")`) |
| `\listoffigures`, `\listoftables` | Listas de flutuantes | faz | `latex.rs:1570` (bloco) |
| `\FloatBarrier`, `\floatplacement`, `\restylefloat` (placeins, float) | Controle de flutuantes | faz em parte - `\FloatBarrier` some sem efeito (correto); `\restylefloat` avisa e o argumento (`figure`) vaza no texto | `latex/avisos.rs:180` |
| `\begin{wrapfigure}` | Figura com texto em volta | faz em parte - vira imagem comum com a legenda, sem aviso e sem o texto em volta | `latex/pacotes.rs:22` (ambiente_extra) |

---

## 3. graphicx

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\includegraphics{arquivo}` | Insere imagem | faz - desde que o arquivo esteja no projeto; sem o arquivo, avisa | `latex.rs:1656` (ramo), `latex.rs:1819` (imagem_solta), `latex/projeto.rs:181` (embutir_imagens) |
| `\includegraphics{arquivo}` sem extensão | Acha png, jpg, jpeg, svg, gif, webp | faz | `latex/projeto.rs:181` |
| `[width=3cm]`, `[width=8pt]`, `[width=12mm]` | Largura absoluta | faz | `latex.rs:1342` (largura_da_imagem), `latex.rs:245` (dimensao) |
| `[width=0.5\linewidth]`, `\textwidth`, `\columnwidth`, `\hsize` | Largura relativa | faz | `latex.rs:1342` |
| `[width=0.8\textwidth]` | Largura padrão do FeatherDocs | faz | `latex.rs:1342` (trata como natural) |
| `[height=…]` | Altura | faz - vira a altura; com o arquivo, a largura sai da proporção (sem o arquivo, tamanho natural) | `latex.rs:1342`; `latex/projeto.rs:181` (comentário) |
| `[scale=…]` | Escala | faz - a fração do tamanho natural do arquivo (sem o arquivo, tamanho natural) | `latex.rs:1342` (só `width` é lido) |
| `[angle=…]` | Rotação | ignora em silêncio - a imagem não gira (o `width` junto é lido); o modelo não tem rotação | `latex.rs:1342` |
| `[trim=…]`, `[clip]`, `[keepaspectratio]`, `[page=…]` | Recorte e opções | faz em parte - `keepaspectratio` com largura e altura cabe na caixa sem deformar; `trim`, `clip` e `page` são ignorados | `latex.rs:1342` |
| PNG e JPEG (tamanho natural pelo cabeçalho) | Tamanho natural | faz | `latex/projeto.rs:212` (pixels), `latex/projeto.rs:262` (tipo) |
| GIF e WEBP | Imagem | faz em parte - entram como data URL; o tamanho natural não é lido (pixels só aceita PNG e JPEG) (inferido) | `latex/projeto.rs:212` |
| SVG | Vetor | faz em parte - entra como data URL; sem tamanho natural (inferido) | `latex/projeto.rs:181` |
| PDF e EPS | Vetor | não faz - o arquivo é embutido, mas não achei renderização nem tamanho natural | `latex/projeto.rs:181`, `latex/projeto.rs:262` |
| `\graphicspath{…}` | Pastas de imagens | ignora em silêncio - a busca é só na raiz do projeto | `latex/avisos.rs:182` |
| `\includegraphics` no meio de parágrafo (não no início do bloco) | Imagem em linha | faz em parte - o parágrafo é cortado: texto antes, a imagem como bloco, texto depois | `latex.rs:1187` (fallback) |
| `\rotatebox`, `\scalebox`, `\resizebox` | Girar ou escalar | faz em parte - o conteúdo sai sem giro nem escala; os argumentos numéricos não vazam e não há aviso | `latex.rs:1187` (fallback) |

---

## 4. subcaption e subfig (subfigure)

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\begin{subfigure}{larg}` (subcaption) | Subfigura lado a lado | faz - cada subfigura vira imagem com legenda (a), (b) | `latex/pacotes.rs:22` (ambiente_extra) |
| `\subcaption{…}` | Legenda da subfigura | avisa - fora de `subfigure` o texto da legenda sai como texto comum | `latex.rs:1187` (fallback) |
| `\subref{…}` | Referência à subfigura | avisa - sai a chave do rótulo (ex.: `fa`) como texto; use `\ref` (sai `1a`) | `latex.rs:1187` |
| `\subfloat[legenda]{…}` (subfig) | Subfigura | faz - cada imagem vira bloco com a legenda (a), (b) | `latex.rs:2146-2151` |
| `\begin{subfigure}` dentro de `figure` | Grade de imagens | faz - ver `subfigure` acima | `latex.rs:2110`, `latex.rs:2146` |

---

## 5. caption

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\captionsetup{font=bf}` | Legenda em negrito | faz | `latex.rs:77` (ler_texto, `legenda_negrito`) |
| `\captionsetup{…}` com outras opções (labelsep, justification, position, labelfont, font=it) | Ajustes de legenda | avisa - só `font=bf` é lido; o resto vai para SemEfeito | `latex.rs:77` (ler_texto, aviso SemEfeito), `latex.rs:1450` |
| `\captionof` | Legenda solta | faz (ver seção 2) | `latex.rs:1833` |
| `\caption*{…}` (sem número) | Legenda sem número | faz - sai centrada, sem número e sem o `*`, e não conta na numeração das figuras e tabelas | sem tratamento |
| `\captionsetup` no corpo | Ajustes de legenda | ignora em silêncio no caso `font=bf`; avisa nos outros (SemEfeito) | `latex.rs:1450` (SEM_EFEITO) |
| `\listoffigures` com legenda curta | Lista de figuras | faz - usa a curta; a figura com a legenda embaixo da imagem também entra na lista (conferido 16/12) | `core/sessao.rs` (entradas_da_lista) |

---

## 6. tabular, tabularx e longtable

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\begin{tabular}{colunas}` | Tabela simples | faz em parte - linhas e células sim; a especificação de colunas fica no bloco (réguas verticais e `l`/`c`/`r`), sem conferir na tela | `latex.rs:2164` (tabular), `latex.rs:2178` (tem_regua) |
| `\begin{tabular}[t]{…}` | Alinhamento vertical | ignora em silêncio - o `[t]` é pulado (correto: não muda o conteúdo) | `latex.rs:2164` |
| `&` (separa células) e `\\` (separa linhas) | Células e linhas | faz | `latex.rs:2247` (linhas_de_tabela), `latex.rs:2275` (dividir_celulas) |
| `\hline` | Régua horizontal | faz - vira fio desenhado entre as linhas | `latex.rs:2249` (linhas_de_tabela), `latex.rs:2180` (cabecalho) |
| `\cline{i-j}` | Régua em parte das colunas | faz - vira fio parcial nas colunas i a j | `latex.rs:2249` (lista de réguas sem `\cline`), `latex.rs:2179` |
| `\vline` e barra vertical nas colunas | Régua vertical | ignora em silêncio - só usado para decidir réguas; o modelo não tem réguas verticais | `latex.rs:2178` |
| `@{…}`, `>{…}`, `<{…}`, `p{larg}`, `m{larg}`, `b{larg}`, `X` (tabularx) | Tipos e larguras de coluna | ignora em silêncio - a especificação não é lida, só o `r` final e as réguas | `latex.rs:2164` |
| `\begin{tabularx}{larg}{…}` | Tabela de largura fixa | faz em parte - a largura é pulada; as colunas `X` não são distribuídas | `latex.rs:2032` (ambiente, pula `{larg}`), `latex.rs:2052` |
| `\multicolumn{n}{align}{texto}` | Célula que ocupa n colunas | faz - vira mesclagem horizontal da célula | `latex.rs:1187` (fallback de barra), `latex/tabelas.rs:1` (módulo só com documentação) |
| `\multirow{n}{larg}{texto}` | Célula que ocupa n linhas | faz - vira mesclagem vertical da célula (cortada no fim da tabela e antes de uma célula com texto, que não some); `\multirow{-n}` sobe e o texto vai para a célula de cima | `latex.rs:1187` (fallback) |
| `\cmidrule{i-j}`, `\addlinespace`, `\specialrule` (booktabs) | Réguas parciais e espaçamento | faz em parte - o `\cmidrule` vira fio parcial; `\addlinespace` e `\specialrule` não vazam, sem o espaço extra | `latex.rs:1187` (fallback) |
| `\toprule`, `\midrule`, `\bottomrule` (booktabs) | Réguas do booktabs | faz - viram os fios de cima, do meio e de baixo; o `\midrule` marca o cabeçalho | `latex.rs:2249` (linhas_de_tabela), `latex.rs:2178` |
| `\\[2pt]` (com medida) | Espaço entre linhas | faz - a medida não vaza na célula | `latex.rs:2253` |
| Tabela com uma só linha e sem réguas | Arrumação de texto | faz em parte - vira parágrafo (a última coluna `r` vai para a direita com tabulação) | `latex.rs:2183` |
| `\renewcommand{\arraystretch}{x}` | Altura das linhas | faz | `latex.rs:1741` (ignorado), `latex.rs:1335` (estica_do) |
| `\setlength{\tabcolsep}{…}` | Espaço entre colunas | ignora em silêncio | `latex.rs:1024` |
| `\begin{tabular*}{larg}{…}` | Tabela com largura exata | faz - vira tabela comum (a largura total é ignorada) | `latex/pacotes.rs:22` |
| `\begin{longtable}` | Tabela que quebra de página | faz - as linhas entram e o cabeçalho repetido não duplica | `latex.rs:2052` |
| `\endfirsthead`, `\endhead`, `\endfoot`, `\endlastfoot` (longtable) | Marcas de cabeçalho e rodapé | faz - o cabeçalho repetido não duplica | `latex.rs:1187` (fallback) |
| `\caption` dentro de longtable | Legenda de tabela longa | faz - vira legenda centrada antes da tabela | `latex.rs:1833` (só no nível de bloco) |
| `\caption` dentro de `table` (com tabular) | Legenda numerada | faz | `latex.rs:2056` (table executa os filhos), `latex.rs:1833` |
| `\begin{array}` fora de fórmula | Matriz no texto | faz - vira tabela, como o `tabular` | `latex/pacotes.rs:22` |
| `\tabularnewline` | Quebra de linha | faz - vale como `\\` | `latex.rs:1187` |

---

## 7. booktabs, multirow, multicolumn, colortbl e array

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| booktabs: `\toprule`, `\midrule`, `\bottomrule` | Réguas de tabela | faz - ver seção 6 | `latex.rs:2249` |
| booktabs: `\cmidrule`, `\addlinespace`, `\specialrule`, `\heavyrulewidth` | Réguas e espaços | faz em parte - ver seção 6 | `latex.rs:1187` |
| multirow: `\multirow` | Célula em várias linhas | faz - ver seção 6 | `latex/tabelas.rs:1` (só documentação) |
| `\multicolumn` | Célula em várias colunas | faz - ver seção 6 | `latex/tabelas.rs:1` (só documentação) |
| `\cline` | Régua parcial | faz - ver seção 6 | `latex.rs:2179` |
| colortbl: `\rowcolors{i}{cor1}{cor2}` | Faixas alternadas | faz - vira o fundo listrado da tabela | `latex.rs:1187` (fallback) |
| colortbl: `\cellcolor{cor}` | Cor da célula | avisa (SemEfeito) - a cor não é aplicada; o nome da cor não vaza | `latex.rs:1187` (fallback) |
| colortbl: `\rowcolor{cor}`, `\columncolor{cor}` | Cor da linha ou coluna | avisa (SemEfeito) - a cor não é aplicada; o nome da cor não vaza | `latex.rs:1187` (fallback) |
| `\arrayrulecolor{cor}` | Cor das réguas | avisa (SemEfeito) - a cor das réguas não é aplicada; a tabela fica tabela. Atenção: tabela de uma linha só e sem régua vira texto de propósito (é arrumação, nome à esquerda e data à direita) | `latex.rs:1450` (SEM_EFEITO) |
| `array` no texto (fora de equação) | Matriz | faz - ver seção 6 | `latex/pacotes.rs:22` |
| `array` dentro de equação | Matriz em fórmula | faz (repassa ao feather-math; matemática não auditada) | `latex.rs:2048` |

---

## 8. xcolor e cores

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\definecolor{nome}{HTML}{RRGGBB}` | Cor por hexadecimal | faz | `latex.rs:622` (extrair_definicoes), `latex.rs:567` (parsear_cor) |
| `\definecolor{nome}{RGB}{r,g,b}` com 0 a 255 | Cor RGB inteira | faz | `latex.rs:567` |
| `\definecolor{nome}{rgb}{r,g,b}` com 0 a 1 (padrão do xcolor) | Cor RGB fracionária | faz - lê de 0 a 1 | `latex.rs:567` (parsear_cor, parse::<u8>) |
| `\definecolor{nome}{gray}{x}` (0 a 1) | Tom de cinza | faz | `latex.rs:567` (GRAY) |
| `\definecolor{nome}{cmyk}{c,m,y,k}` | Cor CMYK | avisa (SemEfeito) - o `\textcolor` com a cor cmyk avisa e o texto sai sem cor | `latex.rs:567` |
| `\definecolor` com Hsb, tHsb, wave | Outros modelos | avisa (SemEfeito) - como o cmyk | `latex.rs:567` |
| Nomes padrão: white, black, red, green, blue, gray, lightgray, darkblue, midblue, lightblue, darktext, graytext | Cores prontas | faz em parte - só estes 12 nomes têm valor fixo | `latex.rs:592` (resolver_cor) |
| Nomes padrão: cyan, magenta, yellow, orange, purple, brown, olive, teal, violet, pink, lime, darkgray | Cores prontas do xcolor | faz - cyan, teal e os outros nomes do xcolor são reconhecidos | `latex.rs:592` |
| Mistura `red!80`, `blue!50!white`, `red!20!black` | Cor misturada | faz - a mistura é calculada | `latex.rs:592` |
| `\color{nome}` | Cor até o fim do grupo | faz em parte - só com os nomes lidos acima | `latex.rs:1061` (barra, ramo color) |
| `\textcolor{nome}{texto}`, `\textcolor[rgb]{…}{texto}` | Texto colorido | faz em parte - só com os nomes lidos acima | `latex.rs:1069`, `latex.rs:1111` (textcolor) |
| `\colorbox{cor}{texto}` no início de bloco | Caixa colorida de fundo | faz em parte - vira fundo do parágrafo; o padrão `[model]` é lido; funciona só no início de bloco | `latex.rs:1581` (colorbox de bloco) |
| `\colorbox{cor}{texto}` no meio de parágrafo | Caixa colorida em linha | faz em parte - o trecho vira um parágrafo próprio com fundo (o parágrafo em volta é cortado) | `latex.rs:1187` (fallback) |
| `\fcolorbox{borda}{fundo}{texto}` | Caixa com borda colorida | faz em parte - como o `\colorbox` (fundo); a cor da borda não é aplicada | `latex.rs:1187` (fallback) |
| `\pagecolor{cor}` | Cor do papel | faz | `latex.rs:366` (extras_da_pagina) |
| `\sethlcolor{cor}` | Cor do marca-texto | faz | `latex/linha.rs:25` |
| `\xcolorbox`, `\colorlet` | Outros | avisa (SemEfeito) - o `\colorlet` não registra a cor; o `\textcolor` com ela avisa | sem tratamento |

---

## 9. parbox, minipage e caixas

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\parbox[pos]{larg}{texto}` | Caixa de largura fixa | faz em parte - sai o texto, sem a largura; as opções não vazam | `latex.rs:1187` (fallback) |
| `\begin{minipage}[pos]{larg}` | Bloco de largura fixa | faz em parte - o conteúdo sai empilhado em blocos; largura e lado a lado não são aplicados (duas minipages ficam uma sobre a outra) | `latex.rs:2071` (minipage), `latex.rs:2016` (pula `[pos]{larg}`) |
| `\makebox{texto}` (sem opções) | Texto em caixa | faz em parte - só o texto; sem caixa e sem alinhamento | `latex/linha.rs:19` |
| `\makebox[larg][pos]{texto}` | Caixa com largura | faz em parte - sai o texto, sem a largura; as opções não vazam | `latex/linha.rs:19`, `latex.rs:1187` |
| `\framebox{texto}`, `\fbox{texto}` | Texto com moldura | faz em parte - o parágrafo inteiro ganha borda (não só o trecho) | `latex.rs:1187` |
| `\fboxsep`, `\fboxrule` | Medidas da moldura | ignora em silêncio (no preâmbulo) ou avisa (no corpo) | `latex/avisos.rs` (não achei lista própria) |
| `\hfill` entre minipages | Espaço para colunas | faz em parte - vira tabulação no parágrafo, sem colunas | `latex.rs:1143` |

---

## 10. amsmath

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `$…$` | Fórmula em linha | faz (repassa ao feather-math) | `latex.rs:937` (matematica) |
| `$$…$$` e `\[…\]` | Fórmula em destaque | faz (repassa ao feather-math) | `latex.rs:1811` (equacao_de), `latex.rs:1622` |
| `\(…\)` | Fórmula em linha | faz (repassa) | `latex.rs:959` (matematica_parenteses) |
| `equation`, `equation*` | Fórmula numerada | faz (repassa; numeração no feather-math) | `latex.rs:2048` |
| `align`, `align*`, `gather`, `multline`, `flalign`, `alignat`, `eqnarray`, `split` | Fórmulas alinhadas | faz (repassa) | `latex.rs:2048`, `latex.rs:2047` (split vira aligned) |
| `displaymath`, `math` | Fórmula | faz (repassa) | `latex.rs:2046` |
| `dmath`, `dgroup`, `dseries`, `empheq` | Pacotes de fórmula | faz (repassa) | `latex.rs:2048` |
| `cases`, `pmatrix`, `bmatrix`, `matrix`, `array` dentro de equação | Matrizes e casos | faz (repassa ao feather-math; não auditado) | `latex.rs:2048` |
| `\text{…}`, `\mbox{…}` dentro de fórmula | Texto na fórmula | faz (repassa) | feather-math |
| `\tag{…}`, `\nonumber` | Rótulo ou sem número | faz (repassa) | feather-math |
| `\intertext{…}` | Texto entre linhas de align | avisa - não achei tratamento | `latex.rs:1187` |
| `\eqref{…}` | Referência de equação | faz | `latex.rs:1178` |
| `\begin{subequations}` | Numeração em subgrupo | faz - as equações são lidas, sem aviso | `latex/pacotes.rs:22` |
| `\numberwithin{equation}{section}` | Numeração por seção | faz - lido sem aviso | sem tratamento |

---

## 11. amsthm

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\newtheorem{teorema}{Teorema}` no preâmbulo | Define o ambiente | faz - o ambiente fica registrado com nome e contador | `latex/avisos.rs:186` (só vale no corpo) |
| `\begin{teorema}…\end{teorema}` | Teorema numerado, em negrito | faz - sai `Teorema 1.` em destaque e o corpo | `latex/pacotes.rs:22` |
| `\begin{proof}…\end{proof}` | Prova com QED | faz - sai `Demonstração.` e o □ no fim | `latex/pacotes.rs:22` |
| `\qed`, `\qedhere` | Quadradinho de fim de prova | faz em parte - dentro de `proof` sai o □; solto no texto o `\qed` avisa | sem tratamento |
| `\theoremstyle{…}` | Estilo do teorema | faz (lido no preâmbulo) | `latex/avisos.rs:186` |
| Pacote amsthm | Reconhecido | faz - ver seção 13 | `latex/avisos.rs:197-210` |

---

## 12. siunitx

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\SI{valor}{unidade}` | Número com unidade e espaço | faz - sai `3,5 km/s` (vírgula decimal e espaço fino) | `latex.rs:1187` (fallback), `latex.rs:1157` |
| `\si{unidade}` | Unidade | faz - sai a unidade (`m`) | `latex.rs:1187` |
| `\num{1234.5}` | Número com separador e vírgula decimal | faz - sai `1234,5` | `latex.rs:1187` |
| `\SIrange`, `\numrange`, `\ang`, `\qty`, `\unit` | Intervalos e unidades | faz - `1 m a 2 m`, `1 a 2`, `30°`, `2 kg`, `m` | `latex.rs:1187` |
| `\sisetup{…}` | Opções do pacote | faz em parte - o `output-decimal-marker` do preâmbulo vale (ponto ou vírgula); as outras opções são ignoradas | `latex/avisos.rs:183` |
| Prefixos e nomes de unidades (kilo, metre, second…) | Vocabulário do siunitx | faz - prefixos e unidades comuns viram símbolos (`latex/unidades.rs`) | sem tratamento |

---

## 13. hyperref

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\href{url}{texto}` | Link | faz | `latex.rs:1173` (ramo href), `latex.rs:1224` (com_link) |
| `\url{endereço}` | Link com o próprio endereço | faz | `latex.rs:1171` |
| `\hyperref[rótulo]{texto}` | Link interno | faz - vira link para o bloco do rótulo | `latex.rs:1187` (fallback) |
| `\hyperlink{alvo}{texto}`, `\hypertarget{alvo}{texto}` | Link interno e alvo | faz - o `\hyperlink` vira link interno; o `\hypertarget` mostra o texto | `latex.rs:1187` (fallback) |
| `\autoref{rótulo}` | Referência | faz (ver seção 1) | `latex.rs:1177` |
| `\nameref{rótulo}` | Nome da seção | faz - sai o título da divisão com link | sem tratamento |
| `\texorpdfstring{a}{b}` | Texto diferente no PDF | faz - sai só o primeiro argumento | `latex.rs:1187` |
| `\hypersetup{…}` no preâmbulo | Opções | ignora em silêncio | `latex/avisos.rs:182` |
| `\phantomsection`, `\pdfbookmark` | Marcadores | ignora em silêncio (correto: só marcador do PDF) | `latex/avisos.rs:182`, `latex/avisos.rs:187` |
| Links internos (`\label` e `\ref`) | Ligação ao bloco | faz | `latex.rs:77` (ler_texto, `#rotulo:` vira `#bloco:`) |

---

## 14. cleveref

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\cref{rótulo}` | "figura 1" com o tipo | faz - sai `seção 1`, `figura 1` com link | `latex.rs:1187` (fallback) |
| `\Cref{rótulo}` | "Figura 1" com maiúscula | faz - sai `Figura 1` com link | `latex.rs:1187` |
| `\crefrange{a}{b}`, `\labelcref`, `\cpageref` | Intervalos e variantes | avisa - sai a chave do rótulo como texto | `latex.rs:1187` |
| `\crefname{tipo}{…}`, `\Crefname` | Nomes dos tipos | ignora em silêncio (no preâmbulo) | `latex/avisos.rs` (não lido) |
| Pacote cleveref | Reconhecido | faz - ver acima | `latex/avisos.rs:197-210` |

---

## 15. csquotes

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\enquote{texto}` | Aspas de citação | faz - sai entre aspas “…” | `latex.rs:1187` (fallback) |
| `\textquote{…}`, `\foreignquote{…}` | Aspas de citação | faz - sai entre aspas | `latex.rs:1187` |
| `\blockquote{…}` | Citação em bloco | avisa - sai o texto sem aspas nem recuo | `latex.rs:1187` |
| `\MakeOuterQuote`, `\MakeAutoQuote` | Configuração de aspas | ignora em silêncio (no preâmbulo) | `latex/avisos.rs` (não lido) |
| Pacote csquotes | Reconhecido | faz - ver acima | `latex/avisos.rs:197-210` |

---

## 16. babel

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\usepackage[brazil]{babel}` | Idioma | faz - com `english` ou `spanish` os rótulos saem na língua do documento: legendas e listas (Figure/Tabla), sumário (Contents/Índice general), capítulo, referências, `\autoref`/`\cref`/`\autopageref`, Listing/Listado, Proof, Abstract; sem `babel`, o `\selectlanguage`/`\foreignlanguage` do corpo troca as palavras do trecho onde vale; com `book`/`report` em inglês o título das referências é "Bibliography" ("Bibliografía" em espanhol); o documento guarda a língua, a exportação para LaTeX a devolve no `babel` e o .docx grava `SEQ`/`TOC \c` com "Figure"/"Tabla" (conferido 16/12) | `latex.rs` (idioma_do_preambulo, palavra), `core/paginacao.rs` (rotulo_no_idioma) |
| `\selectlanguage{idioma}` | Troca de idioma | faz - o idioma do trecho muda | `latex.rs:1187` |
| `\foreignlanguage{idioma}{texto}` | Trecho em outro idioma | faz - o texto sai no idioma; o nome do idioma não vaza | `latex.rs:1187` |
| `\hyphenation{…}` | Hifenização | ignora em silêncio | `latex/avisos.rs:180` |
| `\babelprovide`, `\languagename` | Outros | avisa - `\babelprovide` avisa e o argumento vaza; `\languagename` sai o nome do idioma | sem tratamento |

---

## 17. biblatex e natbib

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\cite{chaves}`, `\citep`, `\citet`, `\parencite`, `\textcite`, `\autocite`, `\footcite`, `\citeonline`, `\apud` | Citação | faz | `latex.rs:1074` (citacao), `latex.rs:1096` |
| `\cite[p.~4]{chave}` (página) | Citação com página | faz | `latex.rs:1096` (citacao, a última opção é a página) |
| `\citeauthor{chave}`, `\citeyear{chave}` | Autor ou ano | faz em parte - só se a chave existe na lista de fontes; senão sai `[chave]` | `latex.rs:1180` (ramo) |
| `\citealp`, `\citealt`, `\citeyearpar`, `\citetitle`, `\citeurl`, `\fullcite`, `\cites`, `\citeauthoronline` | Variantes | faz em parte - `\citealp` e `\citealt` viram citação (com os parênteses do `\citep`), `\citeyearpar` e `\citeauthoronline` funcionam; `\citetitle`, `\citeurl`, `\fullcite` e `\cites` avisam e a chave vaza | `latex.rs:1187` (fallback) |
| `\nocite{*}` | Lista todas as fontes | faz | `latex.rs:1720`, `latex.rs:77` |
| `\nocite{chave}` | Lista uma fonte | ignora em silêncio (só `*` tem efeito) | `latex.rs:1720` |
| `\printbibliography` | Lista de referências | faz | `latex.rs:1720` (referencias) |
| `\printbibliography[título=…]` | Lista com título próprio | faz - o `title=` vira o título da lista | `latex.rs:1720` (opções puladas) |
| `\bibliography{arquivo}` | Lista (BibTeX) | faz em parte - aceita o arquivo do projeto; a lista sai com o título padrão | `latex.rs:1720`, `latex/projeto.rs:153` |
| `\bibliographystyle{estilo}` | Estilo | ignora em silêncio - o estilo sai do preâmbulo, não do comando | `latex.rs:1461` (IGNORADOS), `latex.rs:196` (ler_fontes) |
| `\addbibresource{arquivo.bib}` | Fonte (biblatex) | faz - lido do projeto (zip ou pasta) | `latex/projeto.rs:153` |
| Estilos ABNT, APA, IEEE, Vancouver, Chicago (por `style=` ou pelo nome do pacote) | Formato da lista e da citação | faz em parte - a escolha é lida do preâmbulo; a formatação em si fica em outro módulo (não auditado) | `latex.rs:196` (ler_fontes) |
| Arquivo `.bib` (entradas) | Dados | faz (lido por `crate::bib`) | `latex.rs:196` |
| `\printindex`, `\index{termo}`, `\index{termo!sub}` | Índice remissivo | faz | `latex.rs:1157` (com_argumento, ramo index), `latex.rs:1637` |
| `\makeindex` | Liga o índice | ignora em silêncio | `latex/avisos.rs:186` |
| `\printglossaries`, `\newglossaryentry`, `\gls` | Glossário | faz - `\gls` sai o nome e `\printglossaries` monta o glossário | sem tratamento |

---

## 18. listings e minted

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\begin{lstlisting}` | Código literal | faz | `latex.rs:2043`, `latex.rs:2093` (codigo) |
| `\begin{lstlisting}[language=Python]` | Código com linguagem | faz | `latex.rs:2101` |
| `\begin{lstlisting}[caption=…, label=…]` | Legenda e rótulo do código | faz - a legenda sai como "Listagem n" e o `label` funciona no `\ref` | `latex.rs:2101` |
| `\begin{lstlisting}[numbers=left, frame=…, basicstyle=…, breaklines]` | Aparência | faz em parte - `basicstyle`, cores e moldura viram o estilo do bloco; `numbers` não conferido | `latex.rs:2101` |
| `\lstinputlisting{arquivo}` | Código de arquivo externo | faz em parte - com a pasta do projeto o arquivo entra como código; sem a pasta avisa (Arquivo) | `latex.rs:1187` (fallback) |
| `\lstinline{texto}` (com chaves) | Código em linha | faz | `latex.rs:1169` |
| `\lstinline` com delimitador de barra | Código em linha | faz - sai como código, sem as barras | `latex.rs:1169` |
| `\lstset{…}` | Padrões de código | faz - as opções valem para as listagens | `latex/avisos.rs:183` |
| `\lstdefinestyle{…}{…}` | Estilo de código | faz no preâmbulo; no corpo avisa e o nome do estilo vaza | `latex/avisos.rs:182` |
| `\begin{minted}{python}` | Código com linguagem | faz | `latex.rs:2096` |
| `\begin{minted}[linenos]{python}` (com opções) | Código com opções | faz - as opções não entram no código | `latex.rs:2016` (ambiente), `latex.rs:2096` (codigo) |
| `\inputminted{python}{arquivo}` | Código de arquivo | avisa - a linguagem e o nome do arquivo vazam como texto | `latex.rs:1187` |
| `\begin{verbatim}`, `Verbatim` (fancyvrb) | Texto literal | faz | `latex.rs:2043` |
| `\verb` (ver seção 1) | Texto literal em linha | avisa com delimitador | `latex.rs:1169` |

---

## 19. fancyhdr

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\pagestyle{fancy}` | Liga o cabeçalho e rodapé | faz | `latex.rs:408` (cabecalho_e_rodape) |
| `\pagestyle{empty}` | Sem cabeçalho nem rodapé | faz | `latex.rs:301`, `latex.rs:408` |
| `\pagestyle{plain}`, `headings` | Outros estilos | ignora em silêncio | `latex.rs:1453` (IGNORADOS) |
| `\fancyhf{}` | Limpa o cabeçalho e rodapé | faz | `latex.rs:408` |
| `\fancyhead[L/C/R]{…}`, `\fancyfoot[…]{…}` | Texto de cabeçalho e rodapé | faz em parte - lados L, C e R; `[LE,RO]` (página par e ímpar) usa só o lado indicado (o documento não tem página par diferente) | `latex.rs:408` (cabecalho_e_rodape) |
| `\lhead`, `\chead`, `\rhead`, `\lfoot`, `\cfoot`, `\rfoot` | Atalhos | faz | `latex.rs:408` |
| `\thepage` | Número da página | faz | `latex.rs:429` (`{pagina}`) |
| `\pageref{LastPage}` (lastpage) no cabeçalho ou rodapé | Total de páginas | faz | `latex.rs:429` (`{total}`) |
| `\headrulewidth`, `\footrulewidth` com `\renewcommand` | Régua do cabeçalho | faz - lido sem aviso | `latex.rs:1450` (SEM_EFEITO), `latex.rs:1741` |
| `\fancypagestyle{nome}{…}` | Estilo de página nomeado | avisa - o nome do estilo vaza no texto | sem tratamento |
| `\leftmark`, `\rightmark` | Marcas de seção no cabeçalho | avisa - saem vazios | `latex.rs:1187` |
| `\fancyheadoffset`, `\fancyhfoffset` | Ajuste de medida | avisa - a medida vaza no texto | `latex.rs:1187` |

---

## 20. titlesec

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\titleformat{\section}{…\MakeUppercase…}` | Título em maiúsculas | faz | `latex.rs:1358` (titulos_em_maiusculas) |
| `\titleformat{\section}{\bfseries\large\centering}` (negrito, tamanho, alinhamento) | Formato do título | faz - `\centering`/`\filcenter` centralizam, `\raggedleft`/`\filleft` alinham à direita; tamanho, negrito, itálico e cor também valem (no `\titleformat*` também) | `latex.rs:1358` |
| `\titleformat` nos níveis chapter, section, subsection, subsubsection | Por nível | faz - de `\chapter` a `\subparagraph` | `latex.rs:1358` |
| `\titlespacing{…}` | Espaços do título | ignora em silêncio (no preâmbulo) | `latex/avisos.rs:184` |
| `\titleclass`, `\titlecontents` | Outros | ignora em silêncio (no preâmbulo) | sem tratamento |
| `\titleformat` com `[display]` | Forma do título | ignora em silêncio | `latex.rs:1358` |

---

## 21. geometry

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\usepackage[a4paper]{geometry}` | Papel A4 | faz | `latex.rs:301` (configurar_pagina) |
| `letterpaper` | Papel carta | faz | `latex.rs:301` |
| `a5paper`, `b5paper`, `legalpaper`, `paperwidth=`, `paperheight=` | Outros papéis | faz em parte - só paperwidth e paperheight são lidos; a5paper, b5paper e legalpaper somem sem aviso | `latex.rs:301` |
| `landscape` | Paisagem | faz | `latex.rs:301` |
| `top`, `bottom`, `left`, `right`, `inner`, `outer` | Margens | faz em parte - `inner` e `outer` viram esquerda e direita, sem página par e ímpar | `latex.rs:301` |
| `margin=`, `hmargin=`, `vmargin=` | Margens | faz | `latex.rs:301` |
| `textwidth=`, `textheight=`, `headheight=`, `headsep=`, `footskip=`, `includehead`, `twoside` | Área do texto e cabeçalho | ignora em silêncio | `latex.rs:301` |
| `\geometry{…}` no corpo ou no preâmbulo | Mesmas opções | faz | `latex.rs:301` |
| Margens da abntex2 (3 cm em cima e à esquerda; 2 cm embaixo e à direita) | Margens ABNT | faz | `latex.rs:301` |

---

## 22. lastpage

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\pageref{LastPage}` no cabeçalho ou rodapé | Número total de páginas | faz | `latex.rs:429` |
| `\pageref{LastPage}` no corpo | Número total | faz - vira o campo de total de páginas | `latex.rs:1187` |
| Pacote lastpage | Reconhecido | faz em parte - aceito sem aviso; só funciona em cabeçalho ou rodapé | `latex/avisos.rs:203` |

---

## 23. tcolorbox

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\usepackage{tcolorbox}` | Carrega o pacote | faz - pacote conhecido, sem aviso | `latex/avisos.rs:197` |
| `\newtcolorbox{nome}[…]{opções}` | Define caixa | ignora em silêncio (no preâmbulo, não é lido) | `latex/avisos.rs:186` (só vale no corpo, e não é tratado) |
| `\begin{tcolorbox}[opções]…\end{tcolorbox}` | Caixa com título e cores | faz - vira caixa recuada com o título em destaque | `latex/pacotes.rs:22` |
| `\tcbset`, `\tcbuselibrary` | Ajustes | ignora em silêncio (no preâmbulo) | sem tratamento |

---

## 24. TikZ

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\usepackage{tikz}` | Carrega o pacote | faz - pacote conhecido | `latex/avisos.rs:197` |
| `\usetikzlibrary{…}`, `\tikzset{…}` | Bibliotecas e estilos | ignora em silêncio (no preâmbulo) | sem tratamento |
| `\begin{tikzpicture}…\end{tikzpicture}` | Desenho | faz em parte - vira imagem desenhada pelo leitor (`latex/tikz.rs`); comandos avançados podem faltar | `latex/pacotes.rs:22`, `latex/avisos.rs:253` (teste de aviso de tikz) |
| `\node`, `\draw`, `\fill`, `\path`, `\coordinate`, `\foreach`, `\begin{scope}` | Elementos do desenho | faz em parte - ver `tikzpicture` | `latex.rs:1187` (fallback) |
| Desenho TikZ como imagem | Renderizar o desenho | faz em parte - há desenhista próprio (`latex/tikz.rs`), não o TikZ completo | sem tratamento |

---

## 25. enumitem

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\usepackage[shortlabels]{enumitem}` | Carrega o pacote | faz em parte - pacote aceito sem aviso; as opções do pacote não são lidas | `latex/avisos.rs:206` |
| `\setlist[itemize]{itemsep=…}` (preâmbulo) | Espaço entre itens | faz | `latex.rs:465` (listas_do_preambulo) |
| `\setlist[itemize]{label=\textcolor{cor}{…}}` | Cor do marcador | faz em parte - só a cor; o formato do marcador não é lido | `latex.rs:465` |
| `\setlist[enumerate]{label=\alph*)}` | Marcador em letras | faz - o formato de marcador do preâmbulo vale | `latex.rs:465-470` |
| `\setlist` no corpo | Ajuste de lista | avisa (SemEfeito) | `latex.rs:1450` (SEM_EFEITO) |
| `\begin{enumerate}[label=\alph*)]` | Marcador em letras | faz - a lista sai com a), b), c) | `latex.rs:2042` (lista), `latex.rs:2196` (resultado de inline_em descartado) |
| `\begin{enumerate}[label=\Roman*.]`, `\arabic*`, `[resume]`, `[start=5]` | Outros marcadores e recomeços | faz em parte - `\alph*`/`\Roman*` sim; `[start=5]` é ignorado (a lista começa em 1) | `latex.rs:2196` |
| `\begin{itemize}[label=--]` | Marcador próprio | faz - o marcador vira `--` | `latex.rs:2196` |
| `\begin{itemize}[itemsep=…]` local | Espaço entre itens | ignora em silêncio | `latex.rs:2196` |
| `\item[rótulo]` em `itemize` ou `enumerate` | Rótulo próprio | faz - o rótulo vira o marcador do item | `latex.rs:2229` (itens_de) |
| `\begin{description}` com `\item[Termo]` | Lista de termos | faz - o termo sai antes da definição | `latex.rs:2042`, `latex.rs:2229` |
| Listas aninhadas (itemize dentro de enumerate, etc.) | Níveis | faz - até o nível 5 | `latex.rs:2191` (lista) |
| `\begin{compactitem}`, `\begin{inparaenum}` | Listas compactas | faz - `compactitem` é lista; `inparaenum` sai na linha (1. b 2. c) | `latex/pacotes.rs:22` |

---

## 26. \newcommand, \renewcommand e outras definições

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\newcommand{\nome}{corpo}` | Macro sem argumentos | faz | `latex.rs:622` (extrair_definicoes), `latex.rs:681` (expandir_macros) |
| `\newcommand{\nome}[n]{corpo}` com `#1…#n` | Macro com argumentos | faz - expansão em até 10 passadas | `latex.rs:681` |
| `\newcommand{\nome}[n][padrão]{corpo}` | Argumento opcional com valor padrão | faz - o padrão do argumento opcional vale | `latex.rs:622` |
| `\renewcommand{\nome}{corpo}` | Troca a macro | faz | `latex.rs:622` |
| `\providecommand{\nome}{…}` | Define se não existe | faz - a macro é registrada | `latex.rs:622` |
| `\def\nome{corpo}`, `\let` | Definição do TeX puro | faz - `\def` e `\let` são expandidos (no corpo e no preâmbulo) | `latex/avisos.rs:186` (comando_conhecido: `def`, `let`) |
| `\newenvironment{nome}{início}{fim}` | Ambiente novo | faz - o início e o fim entram em volta do conteúdo | `latex.rs:2016` (ambiente), `latex/pacotes.rs:22` |
| `\renewenvironment` | Troca de ambiente | avisa | `latex/pacotes.rs:22` |
| `\newlength{\x}`, `\addtolength{\x}{…}`, `\settowidth{\x}{…}` | Comprimentos | faz - não vazam no texto | `latex/avisos.rs:184`, `latex.rs:1187` |
| `\DeclareMathOperator`, `\DeclareRobustCommand` | Comandos de matemática e robustos | faz em parte - no preâmbulo sem aviso; operadores comuns (`\sen`, `\tg`) a fórmula já conhece; no corpo o `\DeclareRobustCommand` não vaza | sem tratamento |

---

## 27. abntex2 (classe e comandos da ABNT)

| Comando/ambiente | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| `\documentclass[12pt,a4paper,…]{abntex2}` | Classe da ABNT | faz em parte - classe aceita; 12 pt, margens ABNT e `section=TITLE` (títulos em maiúsculas) são lidos; as outras opções somem sem aviso | `latex/avisos.rs:216`, `latex.rs:301`, `latex.rs:1358` |
| `\usepackage[alf]{abntex2cite}` | Citação ABNT | faz em parte - o estilo ABNT é detectado; a formatação das citações fica fora deste arquivo (não auditado) | `latex/avisos.rs:210`, `latex.rs:196` |
| `\citeonline{chave}` | Citação ABNT | faz (ver seção 17) | `latex.rs:1074` |
| `\citeauthoronline{…}` | Citação com autor | faz - sai o autor sem maiúsculas ("Oliveira e Ferreira"), com link para as referências | `latex.rs:1187` |
| `\titulo`, `\autor`, `\local`, `\data`, `\instituicao`, `\orientador`, `\coorientador`, `\preambulo`, `\tipotrabalho`, `\data` | Dados da capa | faz - os dados entram na capa e na folha de rosto | `latex.rs:77` (ler_texto) |
| `\imprimircapa`, `\imprimirfolhaderosto`, `\imprimirfolhadeaprovacao` | Capa e folhas | faz em parte - `\imprimircapa` e `\imprimirfolhaderosto` montam as páginas; `\imprimirfolhadeaprovacao` avisa | `latex.rs:1187` |
| `\begin{resumo}…\end{resumo}` (e `\imprimirresumo`) | Resumo em português | faz - sai o título "Resumo" centrado e o texto | `latex/pacotes.rs:22` |
| `\begin{abstract}…\end{abstract}` | Resumo em inglês | faz - sai o título "Resumo" ("Abstract", "Resumen" com `babel`) centrado e o texto | `latex.rs:2051` |
| `\imprimirsumario`, `\imprimirlistadefiguras`, `\imprimirlistadetabelas`, `\imprimirindice`, `\imprimirbibliografia` | Listas e índices da ABNT | avisa - sem tratamento (o `\tableofcontents` e o `\printbibliography` funcionam) | `latex.rs:1187` |
| `\apendice`, `\anexo`, `\begin{apendice}`, `\begin{anexo}` | Apêndice e anexo | faz em parte - `apendicesenv`/`anexosenv` e `\apendices`/`\anexos` dão "APÊNDICE A –"; `\apendice` e `\anexo` (singular) avisam | `latex/pacotes.rs:22` |
| `\abntexchapterfont`, `\abntexsectionfont` | Fonte dos títulos | ignora em silêncio (no preâmbulo) | sem tratamento |
| Maiúsculas no sobrenome das citações (ABNT) | Autor em caixa alta | faz | `latex.rs:77` (ler_texto, `maiusculas`) |

---

## 28. Outros pacotes encontrados na lista de conhecidos (sem tratamento próprio)

Estes pacotes estão em `latex/avisos.rs:197-210` (`pacote_conhecido`). Ser reconhecido significa só que não gera aviso de pacote. Os comandos deles seguem as regras das seções acima.

| Pacote | O que faz no LaTeX | Estado | Onde no código |
|---|---|---|---|
| fontspec, times, mathptmx, helvet, palatino, lmodern, newtxtext, etc. | Trocam a fonte | ignora em silêncio - a fonte é a do FeatherDocs (comentário em `avisos.rs:198`) | `latex/avisos.rs:197-210` |
| ulem, soul | Sublinhado e marca-texto | faz - `\ul`, `\uline`, `\sout`, `\xout`, `\dashuline`, `\hl` | `latex.rs:1157`, `latex/linha.rs:30` |
| footmisc, endnotes | Notas | faz em parte - `\footnote` e `\endnote` sim; `\theendnotes` e opções do footmisc não | `latex.rs:1188` |
| makeidx, imakeidx | Índice | faz em parte - `\index`, `\printindex`; `\makeindex` silencioso | `latex.rs:1157`, `latex/avisos.rs:186` |
| varioref | `\vref`, `\vpageref` | avisa - sem tratamento | `latex.rs:1187` |
| multicol | `\begin{multicols}{2}` | faz em parte - o texto é lido sem aviso; as colunas vêm de `colunas_do_documento` | `latex/pacotes.rs:22` |
| fancyvrb, verbatim | Código | faz | `latex.rs:2043` |
| natbib, biblatex, cite | Citações | faz - ver seção 17 | `latex.rs:1074` |
| endnotes, longtable, array, colortbl, multirow, tabularx, booktabs | Tabelas | faz em parte - ver seções 6 e 7 | `latex.rs:2052` |
| placeins, afterpage | Flutuantes | ignora em silêncio (`\FloatBarrier`) ; `\afterpage` avisa | `latex/avisos.rs:203` |
| etoolbox, ifthen, calc, xparse | Programação do TeX | faz em parte - `\ifthenelse` com `\equal` é decidido; `\afterpage` avisa | `latex/avisos.rs:200` |
| lipsum, blindtext | Texto de teste | faz - `\lipsum` sai o texto de teste | `latex.rs:1187` |
| ragged2e | `\RaggedRight` | faz em parte - lido no preâmbulo (alinhamento); `\justifying` avisa | `latex.rs:77` |
| setspace | Espaçamento | faz - ver seção 1 | `latex/avisos.rs:184` |
| parskip | Espaço entre parágrafos | faz em parte - só `\setlength{\parskip}` no preâmbulo | `latex.rs:265` |

---

## Resumo

Contagem por estado depois da conferência de 15/12/2026 (linhas de tabela das seções 1 a 28, uma linha por comando ou ambiente; cada linha conta pelo primeiro estado da coluna).

| Estado | Linhas | Parcela |
|---|---|---|
| faz | 236 | 65% |
| faz em parte | 66 | 18% |
| ignora em silêncio | 37 | 10% |
| avisa | 25 | 7% |
| não faz | 1 | 0% |

Total de 365 linhas (atualizado em 16/12/2026, depois dos rótulos do `babel` e das legendas e títulos curtos). Em outubro eram 119 `faz` (33%) e 18 `não faz`.

O que ainda deixa o documento errado (conferido com trecho mínimo):

- **`\restylefloat{figure}`, `\fancypagestyle{nome}`, `\fancyheadoffset{medida}`, `\inputminted`, `\babelprovide`**: avisam e o argumento vaza como texto.
- **`\colorbox` e `\fcolorbox` no meio do parágrafo**: o trecho vira um parágrafo próprio com fundo.

### O que falta, do mais usado em relatórios e TCCs para o menos

1. **Cor de célula e de linha (`\cellcolor`, `\rowcolor`, `\columncolor`) e `\arrayrulecolor`.** Avisam e não pintam. O `\rowcolors` já funciona.
2. **Rotação de imagem (`angle=`).** O modelo não tem rotação.
3. **Réguas parciais (`\cline`, `\cmidrule`).** Não vazam mais; a régua parcial não é desenhada.
4. **abntex2: `\imprimirfolhadeaprovacao`, `\apendice`/`\anexo` no singular e `\imprimir…` das listas.** Capa, folha de rosto, resumo, `apendicesenv`/`anexosenv` e `\citeauthoronline` já funcionam.
5. **Citações menos comuns (`\citetitle`, `\citeurl`, `\fullcite`, `\cites`) e `\crefrange`, `\labelcref`, `\cpageref`, `\subref`.** Avisam e a chave vaza.
6. **`\setlength{\parindent}` no corpo e `\renewcommand{\baselinestretch}`.** Sem efeito e sem aviso (no preâmbulo o `\parindent` e o `setspace` funcionam).
7. **`enumerate[start=5]`.** A lista começa em 1.
8. **`\textasciitilde`, `\textasciicircum`, `\qed` fora de `proof`, `\blockquote`.** Avisam e somem.
9. **`\definecolor` com cmyk, Hsb e `\colorlet`.** A cor não é registrada (avisa).
10. **PDF e EPS como imagem.** Precisa de renderização fora do leitor.

---

## Coluna de volta: o que `exportar.rs` grava

Arquivo: `crates/featherdocs-io/src/exportar.rs`. Resposta curta por área.

| Área | Grava? | Observação |
|---|---|---|
| Texto, negrito, itálico, sublinhado, tachado, código, cor, tamanho, sobrescrito, subscrito, marca-texto | sim | `exportar.rs:218` (trecho_tex) |
| Títulos, divisões e numeração (`\section*` quando sem número) | sim | `exportar.rs:290` (bloco_tex) |
| `\title`, `\author`, `\maketitle` | sim | `exportar.rs:613-620` |
| `\date`, `\today` no corpo | não | `\today{}` só aparece no cabeçalho (`exportar.rs:212`) e não é lido de volta |
| Listas (itemize, enumerate) | sim | `exportar.rs:627-628`; description não |
| Itens com rótulo próprio | não | |
| Citação (`quote`) | sim | `exportar.rs:306` |
| Código | parcial | `verbatim` sempre; linguagem e legenda não são gravadas (`exportar.rs:307`) |
| Tabela | parcial | `tabular` só com colunas `l`, `\hline` em todas as linhas e `\arraystretch`; sem mesclagem, sem cabeçalho marcado, sem cor de célula |
| Imagem e figura com legenda | sim | `exportar.rs:315-318` |
| Legenda solta (`\captionof`) | sim | `exportar.rs:302` |
| Equação | sim | `exportar.rs:321` (`\[ … \]`) |
| Sumário, lista de figuras, lista de tabelas | sim | `exportar.rs:322-324` |
| Régua, quebra de página, quebra de seção | sim | `exportar.rs:325-329` |
| Bibliografia, citações (`\cite`) | sim | `exportar.rs:204-205`, `exportar.rs:331-332`, estilos em `exportar.rs:657-663` |
| Índice remissivo | sim | `exportar.rs:206-207`, `exportar.rs:333` |
| Notas de rodapé e finais | sim | `exportar.rs:202-203` |
| Link (`\href`) | sim | `exportar.rs:252` (`\url` não é gravado como tal) |
| `\label`, `\ref`, `\pageref` (fora do cabeçalho) | não | `exportar.rs` não grava `\label`; os links internos não voltam |
| Cores de texto (`\textcolor[HTML]`) | sim | `exportar.rs:240` |
| Fundo do bloco (`\colorbox`) | sim | `exportar.rs:337` |
| Cor de página, marca d'água, números de linha | sim | `exportar.rs:419-422`, `exportar.rs:440` |
| Geometria (papel, margens, paisagem) | sim | `exportar.rs:572-584` (`geometry`) |
| Cabeçalho e rodapé (fancyhdr) | sim | `exportar.rs:409-413` |
| Espaçamentos e recuos (`\setlength`: leftskip, rightskip, parindent, baselineskip, `\vspace`) | sim | `exportar.rs:354-388` |
| `\onehalfspacing` e entrelinha de 1,5 | não | grava `\setlength{\baselineskip}` em vez disso (`exportar.rs:367`) |
| Fontes e pacotes de fonte (times etc.) | não | sempre `T1`/`utf8`; o `babel` na língua do documento (brazilian, english, spanish) |
| Macros (`\newcommand`) | não | não grava definições |
| `\input`/`\include` | não | o `.tex` sai como arquivo único |
| abntex2 | não | sai como `article` ou `report` com geometria |
| Figuras com subfigura, `subcaption`, `wrapfigure`, TikZ, tcolorbox, siunitx, amsthm, cleveref, csquotes, listings (com opções), multirow, multicolumn, booktabs | não | o que não existe no modelo não é gravado |

---

**Arquivo deste levantamento:** `/run/media/maragon/Arquivos/GitHub/featherdocs/docs/PARIDADE-LATEX-ABRANGENCIA.md`
