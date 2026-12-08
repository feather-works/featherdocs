//! Os números e os registradores: inteiros, medidas (em `sp`), espaçamentos e listas de tokens;
//! o `\the`, as atribuições, o `\advance`/`\multiply`/`\divide` e o `\catcode`.

use crate::motor::{Chave, Motor, Prim, Sig, Tipo, Valor};
use crate::token::{Cat, Token};

/// Pontos escalados por ponto.
const PT: i64 = 65536;

impl Motor {
    /// O `=` opcional depois de um registrador (e os espaços antes dele).
    pub(crate) fn igual_opcional(&mut self) {
        while let Some(t) = self.token_x() {
            if self.espaco(&t) {
                continue;
            }
            if t != Token::Car('=', Cat::Outro) {
                self.devolver(vec![t]);
            }
            return;
        }
    }

    /// Um espaço para quem lê números e palavras: o caractere de categoria 10 ou um comando `\let` a ele (o
    /// `\exp_stop_f:` do expl3 encerra um número assim).
    pub(crate) fn espaco(&self, t: &Token) -> bool {
        t.e(Cat::Espaco) || matches!(self.significado(t), Some(Sig::Car(_, Cat::Espaco)))
    }

    fn espaco_opcional(&mut self) {
        if let Some(t) = self.token_x() {
            if !self.espaco(&t) {
                self.devolver(vec![t]);
            }
        }
    }

    /// Os sinais antes de um número (e os espaços entre eles): `-1` ou `1`.
    fn sinais(&mut self) -> i64 {
        let mut sinal = 1;
        while let Some(t) = self.token_x() {
            match t {
                t if self.espaco(&t) => {}
                Token::Car('+', Cat::Outro) => {}
                Token::Car('-', Cat::Outro) => sinal = -sinal,
                t => {
                    self.devolver(vec![t]);
                    break;
                }
            }
        }
        sinal
    }

    /// O registrador que o token seguinte nomeia (`\x` do `\countdef`, ou `\count5`), sem consumir outra coisa.
    fn registro(&mut self, t: &Token) -> Option<(Tipo, u32)> {
        let tipo = match self.significado(t)? {
            Sig::Registro(tipo, n) => return Some((tipo, n)),
            Sig::Prim(p) => (p.tabela()?, p.base()),
            _ => return None,
        };
        Some((tipo.0, tipo.1 + u32::try_from(self.inteiro()).unwrap_or(0)))
    }

    pub(crate) fn numero_de(&self, tipo: Tipo, n: u32) -> i64 {
        self.numeros.get(&(tipo, n)).copied().unwrap_or_else(|| crate::parametros::codigo_inicial(tipo, n))
    }

    /// Um inteiro do TeX: sinais, e dígitos (um espaço depois é engolido), `` `c `` ou um registrador.
    pub(crate) fn inteiro(&mut self) -> i64 {
        let sinal = self.sinais();
        let Some(t) = self.token_x() else { return 0 };
        match self.significado(&t) {
            Some(Sig::Constante(_, v)) => return sinal * v,
            Some(Sig::Prim(p @ (Prim::Numexpr | Prim::Dimexpr | Prim::Glueexpr | Prim::Muexpr))) => return sinal * self.expressao(tipo_da_expressao(p)),
            Some(Sig::Prim(p @ (Prim::NumeroDaFonte(_) | Prim::Fontdimen))) => return sinal * self.valor_da_fonte(p),
            Some(Sig::Prim(Prim::Inputlineno)) => return sinal * self.linha_atual(),
            Some(Sig::Prim(Prim::Versao(v))) => return sinal * v,
            Some(Sig::Prim(Prim::Nivel(se))) => return sinal * self.nivel(se),
            Some(Sig::Prim(Prim::Catcode)) => {
                let c = char::from_u32(u32::try_from(self.inteiro()).unwrap_or(0)).unwrap_or('\0');
                return sinal * (self.categoria(c) as i64);
            }
            _ => {}
        }
        match &t {
            Token::Car('`', Cat::Outro) => {
                let v = match self.token() {
                    Some(Token::Car(c, _)) => c as i64,
                    Some(Token::Cs(n)) => n.chars().last().map_or(0, |c| c as i64),
                    None => 0,
                };
                self.espaco_opcional();
                sinal * v
            }
            Token::Car(d, _) if d.is_ascii_digit() => sinal * self.digitos(d.to_digit(10).map_or(0, i64::from), 10),
            // `'177` (octal) e `"7FFF` (hexadecimal, com as letras maiúsculas).
            Token::Car('\'', Cat::Outro) => sinal * self.digitos(0, 8),
            Token::Car('"', Cat::Outro) => sinal * self.digitos(0, 16),
            _ => match self.registro(&t) {
                // Uma medida onde se pede um número vale em `sp`, como no TeX.
                Some((tipo, n)) if tipo != Tipo::Tokens => sinal * self.numero_de(tipo, n),
                _ => {
                    self.devolver(vec![t]);
                    0
                }
            },
        }
    }

    fn digitos(&mut self, mut v: i64, base: u32) -> i64 {
        let digito = |d: char| if d.is_ascii_lowercase() { None } else { d.to_digit(base) };
        while let Some(t) = self.token_x() {
            match t {
                Token::Car(d, Cat::Outro | Cat::Letra) if digito(d).is_some() => {
                    v = v.saturating_mul(i64::from(base)).saturating_add(digito(d).map_or(0, i64::from));
                }
                t if self.espaco(&t) => break,
                t => {
                    self.devolver(vec![t]);
                    break;
                }
            }
        }
        v
    }

    /// Uma medida, em `sp`: `2.5cm`, `-3pt`, `.5\dimen0`, `\x` (um registrador de medida ou espaçamento).
    /// O `\currentgrouplevel`, o `\currentiflevel` ou o `\currentgrouptype` (veja `Prim::Nivel`).
    fn nivel(&self, qual: u8) -> i64 {
        let n = match qual {
            0 => self.salvos.len(),
            1 => self.condicionais.len(),
            _ => usize::from(self.salvos.last().map_or(0, |g| g.tipo)),
        };
        i64::try_from(n).unwrap_or(0)
    }

    pub(crate) fn medida(&mut self) -> i64 {
        let sinal = self.sinais();
        let Some(t) = self.token_x() else { return 0 };
        let (inteira, fracao) = match self.significado(&t) {
            Some(Sig::Prim(p @ (Prim::Dimexpr | Prim::Glueexpr | Prim::Muexpr))) => return sinal * self.expressao(tipo_da_expressao(p)),
            // `\numexpr 2\relax pt`: o número, e a unidade depois.
            Some(Sig::Prim(Prim::Numexpr)) => (self.expressao(Tipo::Contador), 0),
            Some(Sig::Constante(_, v)) => (v, 0),
            Some(Sig::Prim(Prim::Fontdimen)) => return sinal * self.valor_da_fonte(Prim::Fontdimen),
            Some(Sig::Prim(p @ Prim::NumeroDaFonte(_))) => (self.valor_da_fonte(p), 0),
            _ => (0, -1),
        };
        if fracao == 0 {
            return sinal * self.unidade(inteira, 0);
        }
        // Um registrador de medida sozinho; um inteiro (`\count0`, `\lccode…`) pede a unidade depois, como no TeX.
        if !matches!(t, Token::Car(..)) {
            match self.registro(&t) {
                Some((tipo @ (Tipo::Medida | Tipo::Espaco | Tipo::Mu), n)) => return sinal * self.numero_de(tipo, n),
                Some((Tipo::Tokens, _)) | None => {}
                Some((tipo, n)) => {
                    let v = self.numero_de(tipo, n);
                    return sinal * self.unidade(v, 0);
                }
            }
        }
        let (inteira, fracao) = match t {
            Token::Car(c, _) if c.is_ascii_digit() || c == '.' || c == ',' => self.decimal(c),
            t => {
                self.devolver(vec![t]);
                return 0;
            }
        };
        sinal * self.unidade(inteira, fracao)
    }

    /// O número com a parte decimal (`.` ou `,`), já com o primeiro caractere lido: a parte inteira e a
    /// fração em `sp`, arredondada como o TeX (`round_decimals`, até 17 casas).
    fn decimal(&mut self, primeiro: char) -> (i64, i64) {
        let mut inteira = 0i64;
        let mut casas: Vec<i64> = Vec::new();
        let mut na_fracao = !primeiro.is_ascii_digit();
        if primeiro.is_ascii_digit() {
            inteira = i64::from(primeiro as u8 - b'0');
        }
        while let Some(t) = self.token_x() {
            match t {
                Token::Car(c, _) if c.is_ascii_digit() && na_fracao => {
                    if casas.len() < 17 {
                        casas.push(i64::from(c as u8 - b'0'));
                    }
                }
                Token::Car(c, _) if c.is_ascii_digit() => inteira = inteira.saturating_mul(10).saturating_add(i64::from(c as u8 - b'0')),
                Token::Car('.' | ',', _) if !na_fracao => na_fracao = true,
                t => {
                    self.devolver(vec![t]);
                    break;
                }
            }
        }
        let mut a = 0i64;
        for d in casas.iter().rev() {
            a = (a + d * 0x20000) / 10;
        }
        (inteira, (a + 1) / 2)
    }

    /// A unidade depois do número (ou um registrador de medida, como em `.5\textwidth`), em `sp`, com a
    /// aritmética inteira do TeX (`xn_over_d`), para dar o mesmo `sp` que ele.
    fn unidade(&mut self, inteira: i64, fracao: i64) -> i64 {
        // Os espaços antes da unidade.
        let mut t = self.token_x();
        while t.as_ref().is_some_and(|t| self.espaco(t)) {
            t = self.token_x();
        }
        if let Some(t) = t {
            if let Some((tipo, n)) = self.registro(&t) {
                let v = self.numero_de(tipo, n);
                return inteira.saturating_mul(v).saturating_add(xn_sobre_d(v, fracao, PT).0);
            }
            self.devolver(vec![t]);
        }
        self.palavra_chave("true");
        if self.palavra_chave("sp") {
            self.espaco_opcional();
            return inteira;
        }
        // `em` e `ex` são da fonte: os da Computer Modern de 10 pt.
        const UNIDADES: [(&str, i64, i64); 11] = [
            ("pt", 1, 1), ("in", 7227, 100), ("cm", 7227, 254), ("mm", 7227, 2540), ("bp", 7227, 7200), ("pc", 12, 1),
            ("dd", 1238, 1157), ("cc", 14856, 1157), ("em", 10, 1), ("ex", 43, 10),
            // shortcut: `mu` (da matemática) vale como `pt`; trocar quando a camada do documento compuser fórmulas.
            ("mu", 1, 1),
        ];
        let (mut i, mut f) = (inteira, fracao);
        for (u, num, den) in UNIDADES {
            if self.palavra_chave(u) {
                self.espaco_opcional();
                if (num, den) != (1, 1) {
                    let (v, resto) = xn_sobre_d(i, num, den);
                    f = (num * f + PT * resto) / den;
                    i = v + f / PT;
                    f %= PT;
                }
                break;
            }
        }
        i.saturating_mul(PT).saturating_add(f)
    }

    /// Um espaçamento: a medida natural; o `plus`/`minus` (com `fil`, `fill`…) é lido e descartado.
    pub(crate) fn espacamento(&mut self) -> i64 {
        let natural = self.medida();
        for chave in ["plus", "minus"] {
            if self.palavra_chave(chave) {
                let _ = self.medida();
                // `1fil`, `2fill`, `-1filll`: a elasticidade infinita.
                if self.palavra_chave("fil") {
                    while self.palavra_chave("l") {}
                }
            }
        }
        natural
    }

    /// O texto do `\the`: o valor do registrador (a medida em `pt`, como o TeX escreve) ou a lista de tokens.
    pub(crate) fn tokens_do_the(&mut self) -> Vec<Token> {
        let Some(t) = self.token_x() else { return Vec::new() };
        if self.significado(&t) == Some(Sig::Prim(Prim::Catcode)) {
            let c = char::from_u32(u32::try_from(self.inteiro()).unwrap_or(0)).unwrap_or('\0');
            return texto(&(self.categoria(c) as u8).to_string());
        }
        match self.significado(&t) {
            Some(Sig::Constante(_, v)) => return texto(&v.to_string()),
            Some(Sig::Prim(Prim::Numexpr)) => return texto(&self.expressao(Tipo::Contador).to_string()),
            Some(Sig::Prim(Prim::Inputlineno)) => return texto(&self.linha_atual().to_string()),
            Some(Sig::Prim(Prim::Versao(v))) => return texto(&v.to_string()),
            Some(Sig::Prim(Prim::Nivel(se))) => return texto(&self.nivel(se).to_string()),
            Some(Sig::Prim(p @ (Prim::Dimexpr | Prim::Glueexpr))) => return texto(&format!("{}pt", pontos(self.expressao(tipo_da_expressao(p))))),
            Some(Sig::Prim(Prim::Muexpr)) => return texto(&format!("{}mu", pontos(self.expressao(Tipo::Mu)))),
            Some(Sig::Prim(Prim::Fontdimen)) => return texto(&format!("{}pt", pontos(self.valor_da_fonte(Prim::Fontdimen)))),
            Some(Sig::Prim(p @ Prim::NumeroDaFonte(_))) => return texto(&self.valor_da_fonte(p).to_string()),
            _ => {}
        }
        match self.registro(&t) {
            Some((tipo @ (Tipo::Medida | Tipo::Espaco), n)) => texto(&format!("{}pt", pontos(self.numero_de(tipo, n)))),
            Some((Tipo::Mu, n)) => texto(&format!("{}mu", pontos(self.numero_de(Tipo::Mu, n)))),
            Some((Tipo::Tokens, n)) => self.listas.get(&n).cloned().unwrap_or_default(),
            Some((tipo, n)) => texto(&self.numero_de(tipo, n).to_string()),
            None => Vec::new(),
        }
    }

    /// `\number`, `\romannumeral`, `\the`: o valor como caracteres, na entrada.
    pub(crate) fn valor(&mut self, p: Prim) {
        let tokens = match p {
            Prim::Number => texto(&self.inteiro().to_string()),
            Prim::Romannumeral => texto(&romano(self.inteiro())),
            _ => self.tokens_do_the(),
        };
        self.inserir(tokens);
    }

    /// Depois de `\x` (um registrador): `= valor`.
    pub(crate) fn atribuir_registro(&mut self, tipo: Tipo, n: u32) {
        let global = std::mem::take(&mut self.global);
        self.igual_opcional();
        let valor = match tipo {
            Tipo::Medida => Valor::Num(self.medida()),
            Tipo::Espaco | Tipo::Mu => Valor::Num(self.espacamento()),
            Tipo::Tokens => Valor::Toks(self.lista_de_tokens()),
            _ => Valor::Num(self.inteiro()),
        };
        self.global = global;
        self.atribuir(Chave::Reg(tipo, n), valor);
    }

    /// `{…}` de um `\toks` (sem expandir), ou outro registrador de tokens.
    fn lista_de_tokens(&mut self) -> Vec<Token> {
        let mut t = self.token();
        while t.as_ref().is_some_and(|t| t.e(Cat::Espaco) || self.significado(t) == Some(Sig::Prim(Prim::Relax))) {
            t = self.token();
        }
        match t {
            Some(t) if t.e(Cat::Abre) => self.grupo_ate_fechar(),
            Some(t) => match self.registro(&t) {
                Some((Tipo::Tokens, m)) => self.listas.get(&m).cloned().unwrap_or_default(),
                _ => Vec::new(),
            },
            None => Vec::new(),
        }
    }

    /// `\count n = v` (e `\dimen`, `\skip`, `\toks`), `\countdef\x = n` (e os outros `…def`),
    /// `\advance\x by v` (e `\multiply`, `\divide`), `\catcode c = k`.
    pub(crate) fn atribuicao_numerica(&mut self, p: Prim) {
        let def = match p {
            Prim::Countdef => Some(Tipo::Contador),
            Prim::Dimendef => Some(Tipo::Medida),
            Prim::Skipdef => Some(Tipo::Espaco),
            Prim::Muskipdef => Some(Tipo::Mu),
            Prim::Toksdef => Some(Tipo::Tokens),
            _ => None,
        };
        let direto = p.tabela();
        if let Some(tipo) = def {
            let global = std::mem::take(&mut self.global);
            let Some(Token::Cs(nome)) = self.token() else { return };
            self.igual_opcional();
            let n = u32::try_from(self.inteiro()).unwrap_or(0);
            self.global = global;
            self.definir(nome, Sig::Registro(tipo, n));
        } else if let Some(tipo) = direto {
            let global = std::mem::take(&mut self.global);
            let n = p.base() + u32::try_from(self.inteiro()).unwrap_or(0);
            self.global = global;
            self.atribuir_registro(tipo, n);
        } else if p == Prim::Catcode {
            let global = std::mem::take(&mut self.global);
            let c = char::from_u32(u32::try_from(self.inteiro()).unwrap_or(0)).unwrap_or('\0');
            self.igual_opcional();
            let k = self.inteiro();
            self.global = global;
            self.atribuir(Chave::Cat(c), Valor::Cat(Some(Cat::de(k))));
        } else {
            self.conta(p);
        }
    }

    /// `\advance\x by v` (uma medida, se `\x` é de medida), `\multiply\x by n`, `\divide\x by n`.
    fn conta(&mut self, p: Prim) {
        let global = std::mem::take(&mut self.global);
        let Some(t) = self.token_x() else { return };
        let Some((tipo, n)) = self.registro(&t).filter(|(t, _)| *t != Tipo::Tokens) else { return };
        self.palavra_chave("by");
        let v = match (p, tipo) {
            (Prim::Advance, Tipo::Medida) => self.medida(),
            (Prim::Advance, Tipo::Espaco | Tipo::Mu) => self.espacamento(),
            _ => self.inteiro(),
        };
        let atual = self.numero_de(tipo, n);
        let novo = match p {
            Prim::Advance => atual.saturating_add(v),
            Prim::Multiply => atual.saturating_mul(v),
            _ if v != 0 => atual / v,
            _ => atual,
        };
        self.global = global;
        self.atribuir(Chave::Reg(tipo, n), Valor::Num(novo));
    }

    /// `\numexpr`/`\dimexpr` (do e-TeX): `+ - * /` e parênteses, até o que não é da expressão (um
    /// `\relax` no fim é engolido). Na `\dimexpr`, o `*` e o `/` são por números.
    /// `\numexpr`, `\dimexpr`, `\glueexpr` e `\muexpr` (o `tipo` dos fatores) até o `\relax`.
    pub(crate) fn expressao(&mut self, tipo: Tipo) -> i64 {
        let v = self.soma(tipo);
        if let Some(t) = self.token_x_sem_espaco() {
            if self.significado(&t) != Some(Sig::Prim(Prim::Relax)) {
                self.devolver(vec![t]);
            }
        }
        v
    }

    fn soma(&mut self, tipo: Tipo) -> i64 {
        let mut v = self.termo(tipo);
        loop {
            match self.token_x_sem_espaco() {
                Some(Token::Car('+', Cat::Outro)) => v = v.saturating_add(self.termo(tipo)),
                Some(Token::Car('-', Cat::Outro)) => v = v.saturating_sub(self.termo(tipo)),
                t => {
                    self.devolver(t.into_iter().collect());
                    return v;
                }
            }
        }
    }

    fn termo(&mut self, tipo: Tipo) -> i64 {
        let mut v = self.fator(tipo);
        loop {
            match self.token_x_sem_espaco() {
                Some(Token::Car('*', Cat::Outro)) => v = v.saturating_mul(self.fator(Tipo::Contador)),
                Some(Token::Car('/', Cat::Outro)) => v = dividir(v, self.fator(Tipo::Contador)),
                t => {
                    self.devolver(t.into_iter().collect());
                    return v;
                }
            }
        }
    }

    fn fator(&mut self, tipo: Tipo) -> i64 {
        match self.token_x_sem_espaco() {
            Some(Token::Car('(', Cat::Outro)) => {
                let v = self.soma(tipo);
                match self.token_x_sem_espaco() {
                    Some(Token::Car(')', Cat::Outro)) | None => {}
                    Some(t) => self.devolver(vec![t]),
                }
                v
            }
            t => {
                self.devolver(t.into_iter().collect());
                match tipo {
                    Tipo::Medida => self.medida(),
                    Tipo::Espaco | Tipo::Mu => self.espacamento(),
                    _ => self.inteiro(),
                }
            }
        }
    }

    /// Lê a palavra-chave (`by`, `pt`, `plus`…) se ela vier, sem diferença de maiúsculas; senão devolve o que leu.
    pub(crate) fn palavra_chave(&mut self, palavra: &str) -> bool {
        let mut lidos = Vec::new();
        for esperado in palavra.chars() {
            loop {
                let Some(t) = self.token_x() else {
                    self.devolver(lidos);
                    return false;
                };
                // Os espaços antes da palavra são descartados, como no `scan_keyword` do TeX.
                if lidos.is_empty() && self.espaco(&t) {
                    continue;
                }
                let bate = matches!(&t, Token::Car(c, _) if c.eq_ignore_ascii_case(&esperado));
                lidos.push(t);
                if !bate {
                    self.devolver(lidos);
                    return false;
                }
                break;
            }
        }
        true
    }
}

/// `x·n/d` e o resto, em inteiros (o `xn_over_d` do TeX).
fn xn_sobre_d(x: i64, n: i64, d: i64) -> (i64, i64) {
    let v = i128::from(x) * i128::from(n);
    let q = v / i128::from(d);
    let r = v % i128::from(d);
    (i64::try_from(q).unwrap_or(i64::MAX), i64::try_from(r).unwrap_or(0))
}

/// A divisão do e-TeX: arredonda, com a metade para longe do zero; por zero dá zero (o TeX dá erro).
fn dividir(a: i64, b: i64) -> i64 {
    if b == 0 {
        return 0;
    }
    let q = (2 * i128::from(a) + i128::from(b).signum() * i128::from(a).signum() * i128::from(b).abs()) / (2 * i128::from(b));
    i64::try_from(q).unwrap_or(0)
}

fn texto(s: &str) -> Vec<Token> {
    s.chars().map(|c| Token::Car(c, Cat::Outro)).collect()
}

/// A medida em `pt` como o TeX escreve (`print_scaled`): o menor número de casas que volta ao mesmo `sp`.
pub(crate) fn pontos(sp: i64) -> String {
    let mut s = String::new();
    let mut v = sp;
    if v < 0 {
        s.push('-');
        v = -v;
    }
    s.push_str(&(v / PT).to_string());
    s.push('.');
    let mut resto = 10 * (v % PT) + 5;
    let mut delta = 10;
    loop {
        if delta > PT {
            resto += 0x8000 - 50000;
        }
        s.push(char::from(b'0' + u8::try_from(resto / PT).unwrap_or(0)));
        resto = 10 * (resto % PT);
        delta *= 10;
        if resto <= delta {
            break;
        }
    }
    s
}

/// O `\romannumeral`: em minúsculas; zero ou negativo, nada.
fn romano(mut n: i64) -> String {
    let mut s = String::new();
    for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// O tipo dos fatores de uma expressão do e-TeX.
fn tipo_da_expressao(p: Prim) -> Tipo {
    match p {
        Prim::Dimexpr => Tipo::Medida,
        Prim::Glueexpr => Tipo::Espaco,
        Prim::Muexpr => Tipo::Mu,
        _ => Tipo::Contador,
    }
}
