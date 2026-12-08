//! Roda um documento LaTeX no motor, em duas passadas: primeiro o `latex.ltx` (até o `\dump`, que no TeX acaba o
//! formato), depois o documento. Mostra os avisos, as mensagens e o começo da saída. Uso: `cargo run --release --example documento -- doc.tex`.

use std::process::Command;

use featherdocs_tex::{como_texto, Motor};

fn achar(nome: &str) -> Option<String> {
    if nome.starts_with('/') {
        return std::fs::read_to_string(nome).ok();
    }
    let saida = Command::new("kpsewhich").arg(nome.trim_start_matches("./")).output().ok()?;
    std::fs::read_to_string(String::from_utf8(saida.stdout).ok()?.trim()).ok()
}

/// O formato e o documento num motor novo, com os arquivos que a passada anterior escreveu (o `.aux`).
fn passada(formato: &str, doc: &str, escritos: std::collections::HashMap<String, String>) -> (Motor, usize) {
    let mut m = Motor::novo();
    m.arquivos = Some(Box::new(|n: &str| achar(n)));
    m.limite_de_chamadas = 500_000_000;
    m.ler(formato);
    m.executar();
    let inicio = m.saida.len();
    m.avisos.clear();
    m.mensagens.clear();
    m.escritos = escritos;
    m.ler(doc);
    m.executar();
    (m, inicio)
}

fn main() {
    let Some(doc) = std::env::args().nth(1).and_then(|n| std::fs::read_to_string(n).ok()) else {
        eprintln!("uso: documento arquivo.tex");
        return;
    };
    let latex = achar("latex.ltx").expect("latex.ltx");
    let formato = &latex[..latex.rfind("\\dump").unwrap_or(latex.len())];
    let relogio = std::time::Instant::now();
    // Duas passadas, como o LaTeX: a segunda lê o `.aux` da primeira (o `\ref`, o sumário).
    let (primeira, _) = passada(formato, &doc, Default::default());
    eprintln!("primeira passada: {:?}", relogio.elapsed());
    if let Some(aux) = primeira.escritos.get("texput.aux") {
        println!("texput.aux:\n{aux}");
    }
    let (m, inicio) = passada(formato, &doc, primeira.escritos);
    println!("segunda passada: {:?}, parou no limite: {}", relogio.elapsed(), m.parou_no_limite);
    for a in m.avisos.iter().take(30) {
        println!("aviso: {a}");
    }
    for s in m.mensagens.iter().take(30) {
        println!("mensagem: {s}");
    }
    let resto = &m.saida[inicio..];
    let maximo = std::env::var("MAXIMO").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    println!("saída ({} tokens):\n{}", resto.len(), como_texto(&resto[..resto.len().min(maximo)]));
}
