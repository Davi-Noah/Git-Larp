//! O que o app pede ao sistema: abrir processos, iniciar com a sessão, travas e log.

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::caminhos::{Caminhos, gravar};

const TAMANHO_MAXIMO_DO_LOG: u64 = 1024 * 1024;

/// Vale enquanto existir. O sistema solta sozinho se o processo morrer.
pub struct Trava(#[expect(dead_code, reason = "segura o arquivo aberto")] File);

impl Trava {
    pub fn do_fundo(caminhos: &Caminhos) -> Result<Option<Self>, String> {
        Self::tomar(&caminhos.pasta.join("fundo.lock"))
    }

    pub fn da_janela(caminhos: &Caminhos) -> Result<Option<Self>, String> {
        Self::tomar(&caminhos.pasta.join("janela.lock"))
    }

    /// `None` se outro processo já está com ela.
    fn tomar(arquivo: &Path) -> Result<Option<Self>, String> {
        let abrir = || {
            fs::create_dir_all(arquivo.parent().unwrap_or(Path::new(".")))?;
            OpenOptions::new().create(true).truncate(false).write(true).open(arquivo)
        };
        let falha = |e| format!("Não consegui usar {}: {e}", arquivo.display());
        let arquivo_aberto = abrir().map_err(falha)?;
        match arquivo_aberto.try_lock() {
            Ok(()) => Ok(Some(Self(arquivo_aberto))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(falha(e)),
        }
    }
}

pub fn fundo_ativo(caminhos: &Caminhos) -> bool {
    matches!(Trava::do_fundo(caminhos), Ok(None))
}

/// Se já houver um em andamento, o novo percebe e sai.
pub fn abrir_fundo(caminhos: &Caminhos) -> Result<(), String> {
    abrir(caminhos, &["--fundo"])
}

pub fn abrir_janela(caminhos: &Caminhos) -> Result<(), String> {
    abrir(caminhos, &[])
}

fn abrir(caminhos: &Caminhos, args: &[&str]) -> Result<(), String> {
    let mut comando = Command::new(&caminhos.programa);
    comando.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Fora do grupo de quem abriu, para o Ctrl+C no terminal não derrubar os dois.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut comando, 0);
    let mut filho = comando
        .spawn()
        .map_err(|e| format!("Não consegui abrir {}: {e}", caminhos.programa.display()))?;
    // Recolhe o processo quando ele acabar, para não sobrar um zumbi.
    std::thread::spawn(move || filho.wait());
    Ok(())
}

#[cfg(target_os = "linux")]
#[path = "inicio_linux.rs"]
mod inicio;
#[cfg(target_os = "macos")]
#[path = "inicio_mac.rs"]
mod inicio;
#[cfg(windows)]
#[path = "inicio_windows.rs"]
mod inicio;

pub use inicio::{definir as definir_inicio, ligado as inicia_com_o_pc};

/// O que o segundo plano conta para a janela.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Estado {
    pub erro: Option<String>,
    /// Versão e caminho do app que está em segundo plano.
    pub de: Option<String>,
}

impl Estado {
    pub fn ler(caminhos: &Caminhos) -> Self {
        fs::read_to_string(caminhos.estado())
            .ok()
            .and_then(|texto| serde_json::from_str(&texto).ok())
            .unwrap_or_default()
    }

    pub fn salvar(&self, caminhos: &Caminhos) -> Result<(), String> {
        gravar(&caminhos.estado(), &serde_json::to_string(self).map_err(|e| e.to_string())?)
    }
}

pub fn identidade(caminhos: &Caminhos) -> String {
    format!("{} {}", env!("CARGO_PKG_VERSION"), caminhos.programa.display())
}

/// Depois de uma atualização, pede que o segundo plano dê lugar ao app novo.
pub fn pedir_troca(caminhos: &Caminhos) -> Result<(), String> {
    let programa =
        caminhos.programa.to_str().ok_or("O caminho do app tem caracteres inválidos.")?;
    gravar(&caminhos.troca(), programa)
}

pub fn receber_troca(caminhos: &Caminhos) -> Option<PathBuf> {
    let programa = fs::read_to_string(caminhos.troca()).ok()?;
    fs::remove_file(caminhos.troca()).ok()?;
    Some(programa.into()).filter(|p: &PathBuf| p.is_file())
}

/// Acrescenta ao log com data e hora. Ao passar de 1 MB, guarda o antigo em larp.log.1.
pub fn registrar(caminhos: &Caminhos, texto: &str) {
    let log = caminhos.log();
    if fs::metadata(&log).is_ok_and(|m| m.len() > TAMANHO_MAXIMO_DO_LOG) {
        let _ = fs::rename(&log, log.with_extension("log.1"));
    }
    let agora = Timestamp::now().to_zoned_datetime(TimeZone::system());
    let linha = format!("{} {texto}\n", agora.strftime("%Y-%m-%d %H:%M:%S"));
    // Sem log não há onde contar que o log falhou.
    let _ = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .and_then(|mut arquivo| arquivo.write_all(linha.as_bytes()));
}

#[cfg(test)]
mod testes {
    use super::*;

    fn caminhos(pasta: &Path) -> Caminhos {
        Caminhos {
            pasta: pasta.join("larp"),
            // No Windows é uma chave do registro, só deste teste.
            inicio_automatico: if cfg!(windows) {
                format!(r"Software\git-larp-teste-{}", std::process::id()).into()
            } else {
                pasta.join("inicio")
            },
            programa: std::env::current_exe().unwrap(),
        }
    }

    #[test]
    fn liga_e_desliga_o_inicio_automatico() {
        let pasta = tempfile::tempdir().unwrap();
        let caminhos = caminhos(pasta.path());
        definir_inicio(&caminhos, false).unwrap();
        assert!(!inicia_com_o_pc(&caminhos));
        definir_inicio(&caminhos, true).unwrap();
        definir_inicio(&caminhos, true).unwrap();
        assert!(inicia_com_o_pc(&caminhos));
        definir_inicio(&caminhos, false).unwrap();
        assert!(!inicia_com_o_pc(&caminhos));
    }

    #[test]
    fn a_trava_vale_para_um_so() {
        let pasta = tempfile::tempdir().unwrap();
        let caminhos = caminhos(pasta.path());
        let trava = Trava::do_fundo(&caminhos).unwrap();
        assert!(trava.is_some() && fundo_ativo(&caminhos));
        drop(trava);
        assert!(!fundo_ativo(&caminhos));
    }

    #[test]
    fn a_troca_e_recebida_uma_vez_e_so_por_um_app_que_existe() {
        let pasta = tempfile::tempdir().unwrap();
        let mut caminhos = caminhos(pasta.path());
        assert_eq!(receber_troca(&caminhos), None);
        pedir_troca(&caminhos).unwrap();
        assert_eq!(receber_troca(&caminhos), Some(caminhos.programa.clone()));
        assert_eq!(receber_troca(&caminhos), None);
        caminhos.programa = pasta.path().join("nada");
        pedir_troca(&caminhos).unwrap();
        assert_eq!(receber_troca(&caminhos), None);
    }
}
