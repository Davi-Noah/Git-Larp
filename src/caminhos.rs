use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// Onde o app guarda as coisas dele. Os testes usam uma pasta temporária.
#[derive(Clone, Debug)]
pub struct Caminhos {
    pub pasta: PathBuf,
    /// Onde o sistema procura o que abrir junto com a sessão: uma pasta ou, no Windows,
    /// uma chave do registro.
    pub inicio_automatico: PathBuf,
    /// O executável a ser aberto pela bandeja, pela janela e pelo sistema.
    pub programa: PathBuf,
}

impl Caminhos {
    pub fn do_sistema() -> Result<Self, String> {
        let casa = env::home_dir().ok_or("Não encontrei a sua pasta de usuário.")?;
        // Em um AppImage, o executável atual fica em uma pasta temporária.
        let programa = match env::var_os("APPIMAGE") {
            Some(imagem) => imagem.into(),
            None => env::current_exe().map_err(|e| format!("Não achei o executável: {e}"))?,
        };
        Ok(Self {
            pasta: casa.join(".config").join("git-larp"),
            inicio_automatico: inicio_automatico(&casa),
            programa,
        })
    }

    pub fn config(&self) -> PathBuf {
        self.pasta.join("config.json")
    }

    pub fn log(&self) -> PathBuf {
        self.pasta.join("larp.log")
    }

    pub fn estado(&self) -> PathBuf {
        self.pasta.join("estado.json")
    }

    /// Existe por um instante, com o caminho do app que deve assumir o segundo plano.
    pub fn troca(&self) -> PathBuf {
        self.pasta.join("troca")
    }

    /// Existe por um instante, para pedir que a janela já aberta venha para a frente.
    pub fn mostrar(&self) -> PathBuf {
        self.pasta.join("mostrar")
    }
}

#[cfg(target_os = "linux")]
fn inicio_automatico(casa: &Path) -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| casa.join(".config"))
        .join("autostart")
}

#[cfg(target_os = "macos")]
fn inicio_automatico(casa: &Path) -> PathBuf {
    casa.join("Library/LaunchAgents")
}

#[cfg(windows)]
fn inicio_automatico(_casa: &Path) -> PathBuf {
    r"Software\Microsoft\Windows\CurrentVersion\Run".into()
}

/// Troca o arquivo de uma vez, para ninguém ler pela metade.
pub fn gravar(arquivo: &Path, texto: &str) -> Result<(), String> {
    let temporario = arquivo.with_extension(format!("tmp{}", std::process::id()));
    let gravar = || {
        if let Some(pasta) = arquivo.parent() {
            fs::create_dir_all(pasta)?;
        }
        fs::write(&temporario, texto)?;
        fs::rename(&temporario, arquivo)
    };
    gravar().map_err(|e: std::io::Error| format!("Não consegui gravar {}: {e}", arquivo.display()))
}
