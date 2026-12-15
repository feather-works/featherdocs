//! Argumento errado vira erro que diz o que é aceito, e o documento não muda (antes a ferramenta
//! ignorava o nome ou o tipo errado e respondia como se tivesse feito o pedido).
use featherdocs_mcp::chamar_ferramenta;
use featherdocs_mcp::hospede::{Avulso, Hospede};
use serde_json::{json, Value};

fn chamar(h: &mut Avulso, nome: &str, args: Value) -> (bool, String) {
    let r = chamar_ferramenta(h, &json!({ "name": nome, "arguments": args }));
    (r["isError"] == true, r["content"][0]["text"].as_str().unwrap_or("").to_string())
}

fn documento(h: &Avulso) -> String {
    serde_json::to_string(&h.sessao().documento().blocos).unwrap()
}

#[test]
fn argumentos_errados_viram_erro_e_nada_muda() {
    let mut h = Avulso::default();
    assert!(!chamar(&mut h, "docs_trocar", json!({ "de": 0, "markdown": "um\n\ndois" })).0);
    let antes = documento(&h);
    let casos = [
        ("docs_inserir", json!({ "markdown": "x", "pos": 0 }), "Argumento desconhecido `pos`"),
        ("docs_inserir", json!({ "markdown": "x", "posicao": "0" }), "precisa ser um inteiro"),
        ("docs_inserir", json!({ "markdown": "x", "posicao": 9 }), "`posicao` (9) fora do documento"),
        ("docs_inserir", json!({ "markdown": null }), "Faltou o argumento `markdown`"),
        ("docs_apagar", json!({ "de": -1 }), "inteiro de 0 para cima"),
        ("docs_apagar", json!({ "de": 5 }), "fora do documento"),
        ("docs_trocar", json!({ "de": 0, "ate": 0, "markdown": 3 }), "precisa ser um texto"),
        ("docs_substituir", json!({ "procurar": "um", "por": "dois", "maiusculas": "sim" }), "true ou false"),
        ("docs_ler", json!({ "de": 1, "ate": 0 }), "vem antes de `de`"),
        ("docs_ler", json!({ "de": 2 }), "`de` (2) fora do documento"),
        ("docs_metadados", json!({}), "Informe `titulo`"),
        ("docs_metadados", json!({ "title": "x" }), "Aceitos: `autor`, `titulo`"),
        ("docs_formulario", json!({ "campos": "Nome=Ana" }), "um objeto JSON"),
        ("docs_resumo", json!({ "detalhe": true }), "Aceitos: nenhum"),
        ("docs_desfazer", json!([1]), "objeto JSON"),
    ];
    for (nome, args, trecho) in casos {
        let (erro, texto) = chamar(&mut h, nome, args.clone());
        assert!(erro && texto.contains(trecho), "{nome} {args}: {texto}");
    }
    assert_eq!(documento(&h), antes, "nenhum pedido errado mexeu no documento");
    // `null` conta como não informado.
    let (erro, texto) = chamar(&mut h, "docs_ler", json!({ "de": null, "ate": null }));
    assert!(!erro && texto.contains("[0]") && texto.contains("[1]"), "{texto}");
    let (erro, _) = chamar(&mut h, "docs_inserir", json!({ "markdown": "fim", "posicao": 2 }));
    assert!(!erro, "posição igual ao total = no fim");
}

#[test]
fn resumo_mostra_as_sugestoes_pendentes() {
    let mut h = Avulso::default();
    chamar(&mut h, "docs_trocar", json!({ "de": 0, "markdown": "um dois" }));
    let s = h.sessao_mut();
    s.modo_edicao_definir("sugerindo").unwrap();
    s.inserir_texto("novo ");
    let (_, resumo) = chamar(&mut h, "docs_resumo", json!(null));
    assert!(resumo.contains("Sugestões pendentes: 1") && resumo.contains("[0] inserido por") && resumo.contains("novo"), "{resumo}");
}
