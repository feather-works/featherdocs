//! Compara o motor com o `pdftex -ini -etex` de verdade (o motor do LaTeX): roda as primeiras N linhas de um arquivo (o `latex.ltx`) nos
//! dois e compara o `\meaning` de cada macro que o motor definiu. Sem N, faz a busca binária da primeira
//! linha em que eles divergem.
//!
//! Uso: `cargo run --release --example comparar -- [arquivo] [N]` (precisa do TeX Live; os arquivos
//! temporários vão para o `TMPDIR`).

use std::process::Command;

use featherdocs_tex::Motor;

fn achar(nome: &str) -> Option<String> {
    // Um caminho absoluto (o `/dev/null` do teste de plataforma do expl3) é lido direto.
    if nome.starts_with('/') {
        return std::fs::read_to_string(nome).ok();
    }
    // `./nome` (o teste do `\@currdir`): o kpsewhich só olha a pasta atual.
    let saida = Command::new("kpsewhich").arg(nome.trim_start_matches("./")).output().ok()?;
    std::fs::read_to_string(String::from_utf8(saida.stdout).ok()?.trim()).ok()
}

/// Como o TeX escreve no log: os caracteres de controle em `^^`.
fn como_no_log(s: &str) -> String {
    s.chars()
        .map(|c| match c as u32 {
            // O `\newlinechar` do LaTeX é o `^^J`: sai como quebra de linha.
            10 => "\n".into(),
            n @ 0..=31 => format!("^^{}", char::from_u32(n + 64).unwrap_or('?')),
            127 => "^^?".into(),
            n @ 128..=255 => format!("^^{n:02x}"),
            _ => c.to_string(),
        })
        .collect()
}

/// Os nomes que dá para pedir pelo `\csname` sem mexer em categorias, e o `\meaning` de cada um no motor.
fn no_motor(texto: &str) -> Vec<(String, String)> {
    let mut m = Motor::novo();
    m.arquivos = Some(Box::new(|n: &str| achar(n)));
    m.limite_de_chamadas = 500_000_000;
    m.nome_do_trabalho = "comparar".into();
    m.ler(texto);
    m.executar();
    if m.parou_no_limite {
        eprintln!("o motor parou no limite de chamadas (laço?): a comparação vale só até ali");
    }
    let mut nomes: Vec<String> = m
        .nomes_de_macros()
        .into_iter()
        .filter(|n| !n.is_empty() && n.len() < 60 && n.chars().all(|c| c.is_ascii_alphanumeric() || "@:_".contains(c)))
        .collect();
    nomes.sort();
    nomes.into_iter().map(|n| {
        let s = como_no_log(&m.significado_de(&n));
        (n, s)
    }).collect()
}

/// O `\meaning` dos mesmos nomes no `pdftex -ini -etex`, na ordem.
fn no_pdftex(texto: &str, nomes: &[String]) -> Vec<String> {
    let pasta = std::env::temp_dir();
    let arquivo = pasta.join("comparar.tex");
    let mut fonte = format!("{texto}\n");
    for n in nomes {
        fonte.push_str(&format!("\\message{{@@<\\expandafter\\meaning\\csname {n}\\endcsname>@@}}\n"));
    }
    fonte.push_str("\\end\n");
    if std::fs::write(&arquivo, fonte).is_err() {
        return Vec::new();
    }
    let _ = Command::new("pdftex")
        .args(["-ini", "-etex", "-interaction=batchmode", "-output-directory"])
        .arg(&pasta)
        .arg(&arquivo)
        .env("max_print_line", "1000000")
        .current_dir(&pasta)
        .output();
    let log = std::fs::read(pasta.join("comparar.log")).unwrap_or_default();
    let log = String::from_utf8_lossy(&log);
    let mut v = Vec::new();
    let mut resto: &str = &log;
    while let Some(i) = resto.find("@@<") {
        let depois = &resto[i + 3..];
        let Some(f) = depois.find(">@@") else { break };
        v.push(depois[..f].to_string());
        resto = &depois[f + 3..];
    }
    v
}

/// O maior corte `<= n` logo antes de uma definição na coluna 0, para o pdftex não parar no meio de uma.
/// shortcut: olha só o começo da linha (contar chaves falha no `\def\@percentchar{%}`); serve para o latex.ltx.
fn corte(linhas: &[&str], n: usize) -> usize {
    const INICIOS: [&str; 8] = ["\\def", "\\gdef", "\\edef", "\\let", "\\long\\def", "\\cs_new", "\\cs_set", "\\newcommand"];
    (0..=n.min(linhas.len()))
        .rev()
        .find(|&i| i == 0 || i == linhas.len() || INICIOS.iter().any(|p| linhas[i].starts_with(p)))
        .unwrap_or(0)
}

/// As diferenças nas primeiras `n` linhas: (nome, motor, pdftex).
fn diferencas(linhas: &[&str], n: usize) -> Vec<(String, String, String)> {
    let texto = linhas[..corte(linhas, n)].join("\n");
    let nossos = no_motor(&texto);
    let nomes: Vec<String> = nossos.iter().map(|(n, _)| n.clone()).collect();
    let deles = no_pdftex(&texto, &nomes);
    if deles.len() != nossos.len() {
        return vec![("(sondas)".into(), format!("{} nomes", nossos.len()), format!("{} respostas", deles.len()))];
    }
    nossos.into_iter().zip(deles).filter(|((_, a), b)| a != b).map(|((n, a), b)| (n, a, b)).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arquivo = args.get(1).cloned().unwrap_or_else(|| "latex.ltx".into());
    let Some(texto) = achar(&arquivo) else {
        eprintln!("não achei {arquivo}");
        return;
    };
    let linhas: Vec<&str> = texto.lines().collect();
    let n = match args.get(2).and_then(|a| a.parse().ok()) {
        Some(n) => n,
        None => {
            // A primeira linha com diferença: busca binária (supondo que, uma vez diferentes, continuam).
            let (mut ok, mut ruim) = (0, linhas.len());
            if diferencas(&linhas, ruim).is_empty() {
                println!("sem diferenças em {} linhas", linhas.len());
                return;
            }
            while ruim - ok > 1 {
                let meio = (ok + ruim) / 2;
                if diferencas(&linhas, meio).is_empty() {
                    ok = meio;
                } else {
                    ruim = meio;
                }
                eprintln!("entre {ok} e {ruim}");
            }
            println!("primeira diferença na linha {ruim}: {}", linhas[ruim - 1]);
            ruim
        }
    };
    let todas = diferencas(&linhas, n);
    let maximo = std::env::var("MAXIMO").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    println!("{} diferenças", todas.len());
    for (nome, nosso, deles) in todas.iter().take(maximo) {
        println!("\\{nome}\n  motor:  {nosso}\n  pdftex: {deles}");
    }
}
