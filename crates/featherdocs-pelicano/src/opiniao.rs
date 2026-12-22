//! "Enviar opinião…": o diálogo da suíte (`feather_ui::opiniao`) por cima da janela. O app só abre o
//! rascunho no e-mail ou no navegador; nada é enviado daqui.
use crate::app::{App, Msg};
use crate::localidade::{tr, trf};
use feather_ui::opiniao::{self, Acao, Opiniao};
use pelicano::Task;

impl App {
    pub(crate) fn abrir_opiniao(&mut self) {
        self.menu_aberto = false;
        self.foco_documento = false;
        self.opiniao_aviso.clear();
        self.opiniao = Some(Opiniao::nova("FeatherDocs", crate::boas_vindas::versao_atual(), "featherdocs"));
    }

    /// Na abertura sem boas-vindas: conta as que chegam à tela inicial e, na décima, pergunta uma vez só.
    /// As outras (com arquivo, cópia a recuperar ou novidades) não contam, então a vez não se perde.
    pub(crate) fn talvez_perguntar_opiniao(&mut self) {
        if !self.inicio.tela_cheia || self.config.aberturas >= opiniao::ABERTURA_DA_PERGUNTA {
            return;
        }
        if opiniao::ao_abrir(&mut self.config.aberturas) {
            self.abrir_opiniao();
        }
        self.config.gravar();
    }

    pub(crate) fn evento_opiniao(&mut self, m: opiniao::Msg) -> Task<Msg> {
        let Some(o) = self.opiniao.as_mut() else { return Task::none() };
        match o.atualizar(m) {
            Acao::Nada => {}
            Acao::Fechar => {
                self.opiniao = None;
                self.foco_documento = true;
            }
            Acao::Copiar(t) => {
                self.opiniao_aviso = tr("Texto copiado").into();
                return Task::write_clipboard(t);
            }
            Acao::Abrir(url) => {
                let r = if cfg!(test) { Ok(()) } else { crate::app::abrir_no_sistema(url.as_ref()) };
                self.opiniao_aviso = match r {
                    Ok(()) => tr("Rascunho aberto: confira e envie por lá. Se nada abriu, use Copiar texto.").into(),
                    Err(e) => trf("Não consegui abrir o rascunho: {}. Use Copiar texto.", &[&e]),
                };
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pergunta_uma_vez_na_decima_abertura_da_tela_inicial() {
        let mut app = App::default();
        for _ in 0..20 { app.talvez_perguntar_opiniao(); }
        assert_eq!(app.config.aberturas, 0, "com arquivo aberto não conta");
        app.inicio.tela_cheia = true;
        for n in 1..=30 {
            app.opiniao = None;
            app.talvez_perguntar_opiniao();
            assert_eq!(app.opiniao.is_some(), n == 10, "abertura {n}");
        }
    }

    #[test]
    fn abre_avisa_e_o_esc_fecha_devolvendo_o_foco() {
        let mut app = App::default();
        let janela = pelicano::WindowId::MAIN;
        app.janelas.principal = Some(janela);
        let _ = app.update(Msg::OpiniaoAbrir);
        assert!(!app.foco_documento);
        let _ = app.view(janela);
        let _ = app.update(Msg::Opiniao(opiniao::Msg::Nota(2)));
        let _ = app.update(Msg::Opiniao(opiniao::Msg::Copiar));
        assert_eq!(app.opiniao_aviso, "Texto copiado");
        let _ = app.update(Msg::Opiniao(opiniao::Msg::Email));
        assert!(app.opiniao_aviso.starts_with("Rascunho aberto") && app.opiniao.is_some());
        app.sessao.inserir_texto("carta");
        let antes = app.sessao.documento().clone();
        let _ = app.update(Msg::AtalhoJanela(janela, crate::compat::keyboard::Key::Character("n".into()), crate::compat::keyboard::Modifiers::CONTROL));
        assert!(app.opiniao.is_some() && app.sessao.documento() == &antes, "Ctrl+N não age por trás");
        let esc = crate::compat::keyboard::Key::Named(crate::compat::keyboard::key::Named::Escape);
        let _ = app.update(Msg::AtalhoJanela(janela, esc, Default::default()));
        assert!(app.opiniao.is_none() && app.foco_documento);
    }

    #[test]
    fn textos_da_biblioteca_traduzidos() {
        for t in opiniao::TEXTOS.iter().chain(&["Enviar opinião…"]) {
            for idioma in ["en-US", "es-ES"] {
                assert_ne!(crate::localidade::tr_em(idioma, t), *t, "{t} sem tradução em {idioma}");
            }
        }
    }
}
