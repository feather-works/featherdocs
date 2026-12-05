//! Roda um arquivo `.tex` no motor e lista as sequências de controle que ele não conhece (as que mais saem).
//! Os `\input` são achados pelo `kpsewhich` do TeX Live. Uso: `cargo run --release --example sondar -- plain.tex`.

use std::collections::HashMap;
use std::process::Command;

use featherdocs_tex::{Motor, Token};

fn achar(nome: &str) -> Option<String> {
    let saida = Command::new("kpsewhich").arg(nome).output().ok()?;
    let caminho = String::from_utf8(saida.stdout).ok()?;
    std::fs::read_to_string(caminho.trim()).ok()
}

fn main() {
    let nome = std::env::args().nth(1).unwrap_or_else(|| "plain.tex".into());
    let mut m = Motor::novo();
    m.arquivos = Some(Box::new(|n: &str| achar(n)));
    m.ler(&format!("\\input {nome} "));
    let inicio = std::time::Instant::now();
    m.executar();
    let mut contagem: HashMap<String, usize> = HashMap::new();
    for t in &m.saida {
        if let Token::Cs(n) = t {
            *contagem.entry(n.to_string()).or_default() += 1;
        }
    }
    let mut v: Vec<_> = contagem.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("{} tokens na saída, {} sequências diferentes, {:?}, parou no limite: {}", m.saida.len(), v.len(), inicio.elapsed(), m.parou_no_limite);
    let mut avisos: HashMap<&str, usize> = HashMap::new();
    for a in &m.avisos {
        *avisos.entry(a).or_default() += 1;
    }
    for (a, k) in &avisos {
        println!("aviso ({k}x): {a}");
    }
    for (n, k) in v.iter().take(60) {
        print!("\\{n}:{k}  ");
    }
    println!();
}
