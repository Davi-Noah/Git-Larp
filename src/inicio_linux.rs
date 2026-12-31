use std::{fs, io::ErrorKind, path::PathBuf};

use crate::caminhos::{Caminhos, gravar};

fn arquivo(caminhos: &Caminhos) -> PathBuf {
    caminhos.inicio_automatico.join("git-larp.desktop")
}

pub fn ligado(caminhos: &Caminhos) -> bool {
    arquivo(caminhos).exists()
}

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
    // Dois níveis de escape: o das aspas do Exec e o do próprio arquivo .desktop.
    let mut exec = String::new();
    for c in programa.chars() {
        match c {
            '"' | '`' | '$' => exec.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => exec.push_str("\\\\\\\\"),
            '%' => exec.push_str("%%"),
            _ => exec.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Git Larp\n\
         Comment=Commits automáticos em segundo plano\nIcon=git-larp\n\
         Exec=\"{exec}\" --fundo\nTerminal=false\n"
    )
}

#[test]
fn escapa_o_caminho_do_programa() {
    let texto = entrada("/opt/Área de trabalho/100% \"larp\" $HOME");
    let esperado = r#"Exec="/opt/Área de trabalho/100%% \\"larp\\" \\$HOME" --fundo"#;
    assert!(texto.lines().any(|linha| linha == esperado), "{texto}");
}
