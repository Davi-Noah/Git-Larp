use std::{fs, io::ErrorKind, path::PathBuf};

use crate::caminhos::{Caminhos, gravar};

const NOME: &str = "com.git-larp.fundo";

fn arquivo(caminhos: &Caminhos) -> PathBuf {
    caminhos.inicio_automatico.join(format!("{NOME}.plist"))
}

pub fn ligado(caminhos: &Caminhos) -> bool {
    arquivo(caminhos).exists()
}

/// O launchd lê a pasta a cada login. Não é preciso avisá-lo agora.
pub fn definir(caminhos: &Caminhos, ligar: bool) -> Result<(), String> {
    let arquivo = arquivo(caminhos);
    if ligar {
        let programa =
            caminhos.programa.to_str().ok_or("O caminho do app tem caracteres inválidos.")?;
        return gravar(&arquivo, &entrada(programa));
    }
    match fs::remove_file(&arquivo) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(format!("Não consegui apagar {}: {e}", arquivo.display()))
        }
        _ => Ok(()),
    }
}

fn entrada(programa: &str) -> String {
    let programa = programa.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{NOME}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{programa}</string>
    <string>--fundo</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>ProcessType</key>
  <string>Background</string>
</dict>
</plist>
"#
    )
}

#[test]
fn o_plist_e_valido() {
    let arquivo = tempfile::NamedTempFile::new().unwrap();
    fs::write(&arquivo, entrada("/Applications/Git & <Larp>.app/git-larp")).unwrap();
    let r = std::process::Command::new("plutil").arg("-lint").arg(arquivo.path()).output();
    assert!(r.unwrap().status.success());
}
