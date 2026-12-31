use std::io::{self, ErrorKind};

use winreg::{RegKey, enums::HKEY_CURRENT_USER};

use crate::caminhos::Caminhos;

const NOME: &str = "Git Larp";

pub fn ligado(caminhos: &Caminhos) -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(&caminhos.inicio_automatico)
        .and_then(|chave| chave.get_value::<String, _>(NOME))
        .is_ok()
}

pub fn definir(caminhos: &Caminhos, ligar: bool) -> Result<(), String> {
    let mudar = || -> io::Result<()> {
        let (chave, _) =
            RegKey::predef(HKEY_CURRENT_USER).create_subkey(&caminhos.inicio_automatico)?;
        if ligar {
            let comando = format!("\"{}\" --fundo", caminhos.programa.display());
            return chave.set_value(NOME, &comando);
        }
        match chave.delete_value(NOME) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    };
    mudar().map_err(|e| format!("Não consegui mudar o início automático: {e}"))
}
