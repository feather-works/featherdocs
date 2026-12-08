//! Roda um documento LaTeX no motor: primeiro o `latex.ltx` (até o `\dump`, que no TeX acaba o formato), depois o
//! documento. Mostra os avisos, as mensagens e o começo da saída. Uso: `cargo run --release --example documento -- doc.tex`.

use std::process::Command;

use featherdocs_tex::{como_texto, Motor};

fn achar(nome: &str) -> Option<String> {
    if nome.starts_with('/') {
        return std::fs::read_to_string(nome).ok();
    }
    let saida = Command::new("kpsewhich").arg(nome.trim_start_matches("./")).output().ok()?;
    std::fs::read_to_string(String::from_utf8(saida.stdout).ok()?.trim()).ok()
}

fn main() {
    let Some(doc) = std::env::args().nth(1).and_then(|n| std::fs::read_to_string(n).ok()) else {
        eprintln!("uso: documento arquivo.tex");
        return;
    };
    let latex = achar("latex.ltx").expect("latex.ltx");
    let formato = &latex[..latex.rfind("\\dump").unwrap_or(latex.len())];
    let mut m = Motor::novo();
    m.arquivos = Some(Box::new(|n: &str| achar(n)));
    m.limite_de_chamadas = 500_000_000;
    m.ler(formato);
    let inicio = std::time::Instant::now();
    m.executar();
    let saida_do_formato = m.saida.len();
    eprintln!("formato: {:?}, {} avisos", inicio.elapsed(), m.avisos.len());
    m.avisos.clear();
    m.mensagens.clear();
    m.ler(&doc);
    m.executar();
    println!("documento: {:?}, parou no limite: {}", inicio.elapsed(), m.parou_no_limite);
    for a in m.avisos.iter().take(30) {
        println!("aviso: {a}");
    }
    for s in m.mensagens.iter().take(30) {
        println!("mensagem: {s}");
    }
    let resto = &m.saida[saida_do_formato..];
    let maximo = std::env::var("MAXIMO").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    println!("saída ({} tokens):\n{}", resto.len(), como_texto(&resto[..resto.len().min(maximo)]));
}
