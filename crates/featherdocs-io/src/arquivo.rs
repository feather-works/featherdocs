//! Ler e gravar o arquivo do documento no disco, para o aplicativo e para o servidor MCP: a leitura
//! tem teto e só aceita arquivo comum; a gravação é atômica (nunca expõe um arquivo pela metade).
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// O maior arquivo que se abre.
pub const LIMITE: u64 = 256 * 1024 * 1024;

/// O erro do arquivo que passa de [`LIMITE`] (o `ErrorKind::FileTooLarge` pede Rust 1.83, acima da
/// versão mínima do crate): quem abre pergunta por [`grande_demais`].
#[derive(Debug)]
pub struct GrandeDemais;

impl std::fmt::Display for GrandeDemais {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "o arquivo passa de {} MiB", LIMITE >> 20)
    }
}

impl std::error::Error for GrandeDemais {}

/// O erro de [`ler`] é o do arquivo grande demais.
pub fn grande_demais(e: &std::io::Error) -> bool {
    e.get_ref().is_some_and(|i| i.is::<GrandeDemais>())
}

/// Os bytes do arquivo `p`. Recusa o que não é arquivo comum (um FIFO travaria a leitura) e o que
/// passa de [`LIMITE`] ([`grande_demais`]), sem ler tudo antes.
pub fn ler(p: &Path) -> std::io::Result<Vec<u8>> {
    let grande = || std::io::Error::new(std::io::ErrorKind::InvalidData, GrandeDemais);
    let arquivo = std::fs::File::open(p)?;
    let meta = arquivo.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "não é um arquivo comum"));
    }
    if meta.len() > LIMITE {
        return Err(grande());
    }
    let mut bytes = Vec::new();
    arquivo.take(LIMITE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMITE {
        return Err(grande());
    }
    Ok(bytes)
}

/// Como [`ler`], mas o arquivo que não existe é `None`. Qualquer outro erro (arquivo preso por outro
/// programa, sem permissão) continua erro: quem grava por cima não pode tomar isso por "não havia nada".
pub fn ler_se_existir(p: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match ler(p) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Grava `bytes` em `p` por um arquivo temporário na mesma pasta, gravado até o disco e renomeado
/// por cima; o arquivo de antes fica inteiro até o fim e as permissões dele continuam.
pub fn gravar(p: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Um atalho (symlink) é seguido: o renomear trocaria o atalho por um arquivo e o original ficaria velho.
    let real = std::fs::canonicalize(p).ok().filter(|r| r != p);
    let p = real.as_deref().unwrap_or(p);
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let pasta = p.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp: PathBuf = pasta.join(format!(".featherdocs-{}-{seq}.tmp", std::process::id()));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let resultado = (|| {
        f.write_all(bytes)?;
        if let Ok(antes) = std::fs::metadata(p) {
            f.set_permissions(antes.permissions())?;
        }
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, p)
    })();
    if resultado.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    resultado
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn arquivo_grande_demais_se_reconhece() {
        let e = std::io::Error::new(std::io::ErrorKind::InvalidData, GrandeDemais);
        assert!(grande_demais(&e));
        assert_eq!(e.to_string(), "o arquivo passa de 256 MiB");
        assert!(!grande_demais(&std::io::Error::new(std::io::ErrorKind::InvalidData, "outro")));
    }

    #[test]
    fn grava_por_cima_mantendo_as_permissoes_e_le_de_volta() {
        let p = std::env::temp_dir().join(format!("featherdocs-arquivo-{}.md", std::process::id()));
        std::fs::write(&p, b"antes").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        gravar(&p, b"depois").unwrap();
        assert_eq!(ler(&p).unwrap(), b"depois");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&p).unwrap().permissions()) & 0o777, 0o600);
        std::fs::remove_file(&p).unwrap();
        assert!(ler(&std::env::temp_dir()).is_err(), "pasta não é arquivo");
        assert_eq!(ler_se_existir(&p).unwrap(), None, "apagado é None");
        assert!(ler_se_existir(&std::env::temp_dir()).is_err(), "ilegível continua erro");
    }

    #[cfg(unix)]
    #[test]
    fn gravar_num_atalho_grava_no_arquivo_de_verdade() {
        let pasta = std::env::temp_dir().join(format!("featherdocs-atalho-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let (real, atalho) = (pasta.join("real.md"), pasta.join("atalho.md"));
        std::fs::write(&real, b"antes").unwrap();
        std::os::unix::fs::symlink(&real, &atalho).unwrap();
        gravar(&atalho, b"depois").unwrap();
        assert!(std::fs::symlink_metadata(&atalho).unwrap().file_type().is_symlink(), "o atalho continua atalho");
        assert_eq!(std::fs::read(&real).unwrap(), b"depois");
        std::fs::remove_dir_all(pasta).unwrap();
    }
}
