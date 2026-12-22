//! Preferências locais da interface; nunca fazem parte do documento.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracao {
    pub escuro: bool,
    /// Segue o tema do sistema operacional quando o aplicativo é iniciado.
    pub tema_auto: bool,
    pub acento: usize,
    /// None = preferência legada; Some(false) restaura a logo de fábrica
    /// sem alterar a cor de destaque dos controles do aplicativo.
    pub marca_personalizada: Option<bool>,
    pub estrutura: bool,
    /// Ctrl+F1 alterna a faixa, preservado ao reabrir.
    pub faixa_recolhida: bool,
    /// Desenhar minimizar/maximizar/fechar como no FeatherSlide (na próxima abertura).
    pub barra_propria: bool,
    pub zoom: f32,
    /// Arquivos abertos ou salvos por último, o mais recente primeiro.
    pub recentes: Vec<PathBuf>,
    /// Idioma da interface (`pt-BR`, `en-US`, `es-ES`); vazio = ainda não escolhido (segue o sistema).
    pub idioma: String,
    /// Números de linha à esquerda do painel de código: [LaTeX, Markdown].
    pub numeros_de_linha: [bool; 2],
    /// O tema do realce do código (`painel_codigo::TEMAS`): [LaTeX, Markdown].
    pub tema_codigo: [usize; 2],
    /// Largura do painel Estrutura (a borda arrasta).
    pub largura_estrutura: f32,
    /// Os Primeiros passos já abriram uma vez (sozinhos, na primeira abertura).
    pub primeiros_passos_vistos: bool,
    /// A versão cujas novidades já foram mostradas; outra = atualizou.
    pub versao_vista: String,
    /// Aberturas na tela inicial, contadas até o app perguntar (uma vez) como está o uso.
    pub aberturas: u32,
    /// Atalhos trocados em Configurações → Atalhos (`atalhos::ATALHOS`): id → combinação.
    pub atalhos: std::collections::BTreeMap<String, String>,
    /// O papel dos documentos novos: `a4` ou `carta`.
    pub papel_novo: String,
    /// A cópia de recuperação a cada `intervalo_recuperacao` segundos, enquanto há mudança não salva.
    pub recuperacao: bool,
    pub intervalo_recuperacao: u64,
    /// Ao abrir um .docx, avisar o que não aparece igual ao Word.
    pub avisos_docx: bool,
    /// A ponte com a IA: o `featherdocs-mcp` age no documento aberto (desligada de fábrica).
    pub ponte_ia: bool,
    /// Sublinhar as palavras que o dicionário não conhece.
    pub ortografia: bool,
    /// Corrigir ao digitar: aspas curvas, travessão, reticências e maiúscula no começo da frase.
    pub autocorrecao: bool,
    /// Revisão → Conferir também confere as regras da ABNT (margens, fonte, entrelinha, citação longa).
    pub conferir_abnt: bool,
    /// O dicionário pessoal: palavras aceitas pelo botão direito ("Adicionar ao dicionário").
    pub palavras_aceitas: Vec<String>,
    /// A meta de palavras de cada arquivo (caminho → palavras), na barra de status.
    pub metas_de_palavras: std::collections::BTreeMap<String, u32>,
    /// A meta de caracteres (com espaços) de cada arquivo, como pedem redações e editais.
    pub metas_de_caracteres: std::collections::BTreeMap<String, u32>,
    /// Inserir → Autotexto: trechos com formatação guardados por nome, para qualquer documento.
    pub autotextos: std::collections::BTreeMap<String, Vec<featherdocs_core::modelo::Conteudo>>,
    /// Onde o cursor estava ao sair de cada arquivo recente (caminho → índice do parágrafo).
    pub posicoes: std::collections::BTreeMap<String, usize>,
    /// As preferências vieram de um arquivo (quem já usava o app está atualizando, não instalando).
    #[serde(skip)]
    pub existia: bool,
}
impl Default for Configuracao {
    fn default() -> Self {
        Self {
            escuro: true,
            tema_auto: false,
            acento: 0,
            marca_personalizada: None,
            estrutura: true,
            faixa_recolhida: false,
            barra_propria: true,
            zoom: 1.0,
            recentes: Vec::new(),
            idioma: String::new(),
            numeros_de_linha: [true; 2],
            tema_codigo: [0; 2],
            largura_estrutura: crate::app::LARGURA_ESTRUTURA,
            primeiros_passos_vistos: false,
            versao_vista: String::new(),
            aberturas: 0,
            atalhos: Default::default(),
            papel_novo: "a4".into(),
            recuperacao: true,
            intervalo_recuperacao: 20,
            avisos_docx: true,
            metas_de_palavras: Default::default(),
            metas_de_caracteres: Default::default(),
            autotextos: Default::default(),
            posicoes: Default::default(),
            ortografia: true,
            autocorrecao: true,
            conferir_abnt: false,
            ponte_ia: false,
            palavras_aceitas: Vec::new(),
            existia: false,
        }
    }
}
fn caminho() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        // No Windows não há `HOME`: sem isto as configurações (e os recentes) nunca eram gravadas.
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(base.join("featherdocs/config.json"))
}
impl Configuracao {
    /// Antes desta preferência existir, acento diferente do padrão era escolha manual.
    pub fn logo_usa_acento(&self) -> bool {
        self.marca_personalizada.unwrap_or(self.acento != 0)
    }

    /// O mesmo caminho de leitura do app, com arquivo explícito para
    /// testar persistência real sem interferir no HOME do usuário.
    fn carregar_de(path: &std::path::Path) -> Self {
        let bytes = std::fs::read(path).ok();
        let lida: Option<Self> = bytes.as_ref().and_then(|b| serde_json::from_slice(b).ok());
        // O arquivo ilegível é regravado logo na abertura: guarda uma cópia dele antes.
        if bytes.is_some() && lida.is_none() {
            let _ = std::fs::copy(path, path.with_extension("ilegivel.json"));
        }
        let existia = lida.is_some();
        let mut c = lida.unwrap_or_default();
        c.existia = existia;
        if !c.zoom.is_finite() { c.zoom = 1.0; }
        c.zoom = c.zoom.clamp(0.5, 2.0);
        if !c.largura_estrutura.is_finite() || c.largura_estrutura < 100.0 { c.largura_estrutura = crate::app::LARGURA_ESTRUTURA; }
        c.acento = c.acento.min(feather_ui::tema::ACENTOS.len() - 1);
        let sistema = if c.idioma.is_empty() { sys_locale::get_locale() } else { Some(c.idioma.clone()) };
        c.idioma = crate::localidade::suportado(sistema.as_deref()).to_string();
        c
    }
    fn gravar_em(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(pasta) = path.parent() {
            std::fs::create_dir_all(pasta)?;
        }
        featherdocs_io::arquivo::gravar(path, &serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)
    }
    /// Os autotextos como estão no arquivo: outra janela pode ter guardado ou excluído algum.
    fn autotextos_do_disco(path: &std::path::Path) -> Option<std::collections::BTreeMap<String, Vec<featherdocs_core::modelo::Conteudo>>> {
        let b = std::fs::read(path).ok()?;
        let v: serde_json::Value = serde_json::from_slice(&b).ok()?;
        serde_json::from_value(v.get("autotextos")?.clone()).ok()
    }
    /// Grava sem mexer nos autotextos do arquivo (a cópia desta janela pode estar velha; só
    /// `mudar_autotextos` os troca).
    fn gravar_mantendo_autotextos(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut v = serde_json::to_value(self).map_err(std::io::Error::other)?;
        if let Some(disco) = Self::autotextos_do_disco(path) {
            v["autotextos"] = serde_json::to_value(disco).map_err(std::io::Error::other)?;
        }
        if let Some(pasta) = path.parent() { std::fs::create_dir_all(pasta)?; }
        featherdocs_io::arquivo::gravar(path, &serde_json::to_vec_pretty(&v).map_err(std::io::Error::other)?)
    }
    /// Relê os autotextos do arquivo, aplica `f` e grava: duas janelas não apagam o que a outra guardou.
    pub fn mudar_autotextos<R>(&mut self, f: impl FnOnce(&mut std::collections::BTreeMap<String, Vec<featherdocs_core::modelo::Conteudo>>) -> R) -> R {
        self.recarregar_autotextos();
        let r = f(&mut self.autotextos);
        #[cfg(not(test))]
        if let Some(p) = caminho() {
            if let Err(e) = self.gravar_em(&p) {
                eprintln!("FeatherDocs: não consegui gravar as configurações em {}: {e}", p.display());
            }
        }
        r
    }
    /// Traz os autotextos que outra janela guardou (a lista do formulário abre com eles).
    pub fn recarregar_autotextos(&mut self) {
        #[cfg(not(test))]
        if let Some(disco) = caminho().and_then(|p| Self::autotextos_do_disco(&p)) { self.autotextos = disco; }
    }
    /// Põe `p` no topo dos recentes (sem repetir, no máximo 10) e grava.
    pub fn lembrar(&mut self, p: &std::path::Path) {
        self.recentes.retain(|r| r != p);
        self.recentes.insert(0, p.to_path_buf());
        self.recentes.truncate(10);
        self.gravar();
    }
    pub fn carregar() -> Self {
        caminho().map(|p| Self::carregar_de(&p)).unwrap_or_default()
    }
    #[cfg(not(test))]
    pub fn gravar(&self) {
        // Sem lugar na tela para isto: vai para o terminal, uma vez por falha.
        if let Some(p) = caminho() {
            if let Err(e) = self.gravar_mantendo_autotextos(&p) {
                eprintln!("FeatherDocs: não consegui gravar as configurações em {}: {e}", p.display());
            }
        }
    }
    #[cfg(test)]
    pub fn gravar(&self) {}
}

#[cfg(test)]
mod testes_ui010 {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    fn arquivo_teste() -> PathBuf {
        let i = CONTADOR.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("featherdocs-ui010-{}-{i}", std::process::id()))
            .join("config.json")
    }

    #[test]
    fn gravar_outra_coisa_nao_apaga_o_autotexto_de_outra_janela() {
        let p = arquivo_teste();
        let mut a = Configuracao::default();
        a.autotextos.insert("assinatura".into(), Vec::new());
        a.gravar_em(&p).unwrap();
        // A janela B abriu antes, sem o autotexto, e grava o zoom.
        let b = Configuracao { zoom: 1.5, ..Configuracao::default() };
        b.gravar_mantendo_autotextos(&p).unwrap();
        let lida = Configuracao::carregar_de(&p);
        assert!(lida.autotextos.contains_key("assinatura"));
        assert!((lida.zoom - 1.5).abs() < 1e-6);
    }

    #[test]
    fn configuracao_ilegivel_fica_guardada_numa_copia() {
        let p = arquivo_teste();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{ \"zoom\": ").unwrap();
        Configuracao::carregar_de(&p).gravar_em(&p).unwrap();
        assert_eq!(std::fs::read_to_string(p.with_extension("ilegivel.json")).unwrap(), "{ \"zoom\": ");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn marca_padrao_vs_acento_manual_preserva_preferencias_antigas() {
        let mut c=Configuracao::default();
        assert!(!c.logo_usa_acento());
        c.acento=2; // Preferência legada de uma cor escolhida.
        assert!(c.logo_usa_acento());
        c.marca_personalizada=Some(false);
        assert!(!c.logo_usa_acento()); // Restaurar apenas a logo.
        c.marca_personalizada=Some(true);
        assert!(c.logo_usa_acento()); // Acento explícito, mesmo índice 0.
        c.acento=0;
        assert!(c.logo_usa_acento());
    }
    #[test]
    fn preferencias_zoom_estrutura_e_ribbon_persistem_em_arquivo_isolado() {
        let p = arquivo_teste();
        let conf = Configuracao {
            escuro: false, tema_auto: true, acento: 2, marca_personalizada: Some(true), estrutura: false,
            faixa_recolhida: true, barra_propria: false, zoom: 1.75,
            recentes: vec![PathBuf::from("/tmp/a.fdoz")], idioma: "es-ES".into(),
            numeros_de_linha: [false, true], tema_codigo: [2, 1], largura_estrutura: 310.0,
            ..Configuracao::default()
        };
        conf.gravar_em(&p).unwrap();
        let lida = Configuracao::carregar_de(&p);
        assert!(!lida.escuro && lida.tema_auto && !lida.estrutura && lida.faixa_recolhida);
        assert!(!lida.barra_propria);
        assert_eq!(lida.acento, 2);
        assert!((lida.zoom - 1.75).abs() < 0.00001);
        assert_eq!(lida.recentes, conf.recentes);
        assert_eq!(lida.idioma, "es-ES");
        assert_eq!((lida.numeros_de_linha, lida.tema_codigo), ([false, true], [2, 1]));
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn preferencias_antigas_e_corrompidas_preservam_limites() {
        let p = arquivo_teste();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, br#"{"zoom":100.0,"acento":99999,"escuro":false}"#).unwrap();
        let lida = Configuracao::carregar_de(&p);
        assert!(!lida.escuro);
        assert!(!lida.tema_auto);
        assert_eq!(lida.zoom, 2.0);
        assert_eq!(lida.acento, feather_ui::tema::ACENTOS.len()-1);
        assert_eq!(lida.faixa_recolhida, Configuracao::default().faixa_recolhida);
        std::fs::write(&p, b"not json").unwrap();
        assert_eq!(Configuracao::carregar_de(&p).zoom, Configuracao::default().zoom);
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
