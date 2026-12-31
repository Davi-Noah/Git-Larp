//! O que é conferido antes de começar, para os commits não caírem no vazio.

use crate::{
    config::email_valido,
    git::{Destino, Erro, Repo},
};

/// Arquivos comuns em um repo recém-criado, que não indicam um projeto de verdade.
const NEUTROS: [&str; 5] = ["larp.md", "readme.md", "license", ".gitignore", ".gitattributes"];

/// Um erro impede de começar. Os avisos, a pessoa pode aceitar.
pub fn conferir(pasta: &str, email: &str) -> Result<Vec<String>, String> {
    if pasta.trim().is_empty() {
        return Err("Escolha a pasta do repositório.".into());
    }
    if !email_valido(email) {
        return Err("Preencha o email da sua conta no GitHub, GitLab etc.".into());
    }
    let repo = Repo::abrir(pasta).map_err(|erro| {
        if erro.contains("não é um repositório") {
            format!(
                "{erro} Crie um no GitHub ou GitLab, clone na sua máquina e escolha a pasta dele."
            )
        } else {
            erro
        }
    })?;
    repo.exigir_livre()?;

    let mut avisos = vec![format!(
        "Os commits vão sair como {email}. Confira letra por letra: se esse email não estiver na \
         sua conta, eles não contam no gráfico."
    )];
    let outros = outros_arquivos(&repo)?;
    if outros > 0 {
        avisos.push(format!(
            "Esse repositório já tem {outros} {}. Eles não serão alterados, mas o histórico vai \
             se encher de commits de mentira.",
            if outros == 1 { "outro arquivo" } else { "outros arquivos" }
        ));
    }
    match repo.destino()? {
        Some(destino) => avisos.extend(avisos_do_remoto(&repo, &destino)?),
        None => avisos.push(
            "Esse repositório não tem remoto. Os commits vão ficar só na sua máquina.".into(),
        ),
    }
    Ok(avisos)
}

fn outros_arquivos(repo: &Repo) -> Result<usize, String> {
    let lista = repo.git(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
    let neutro = |arquivo: &str| NEUTROS.contains(&arquivo.to_lowercase().as_str());
    Ok(lista.split('\0').filter(|a| !a.is_empty() && !neutro(a)).count())
}

fn avisos_do_remoto(repo: &Repo, destino: &Destino) -> Result<Vec<String>, String> {
    if let Err(Erro(erro)) = repo.testar_envio(destino) {
        return Ok(vec![format!(
            "Não consegui dar push. Os commits vão ficar na sua máquina até isso ser \
             resolvido. O git respondeu: {erro}"
        )]);
    }
    let mut avisos = Vec::new();
    let cabeca = repo.git_rede(&["ls-remote", "--symref", &destino.remoto, "HEAD"]);
    let padrao = cabeca.ok().and_then(|texto| {
        let linha = texto.lines().next()?.strip_prefix("ref: ")?;
        linha.split('\t').next().map(str::to_owned)
    });
    if let Some(padrao) = padrao.filter(|p| *p != destino.referencia) {
        let nome = |r: &str| r.trim_start_matches("refs/heads/").to_owned();
        avisos.push(format!(
            "A branch atual é \"{}\", mas a principal do repositório é \"{}\". Os commits só \
             contam no gráfico quando estão na principal.",
            nome(&destino.referencia),
            nome(&padrao)
        ));
    }
    let url = repo.git(&["remote", "get-url", &destino.remoto])?;
    if let Some(nome) = repo_do_github(&url) {
        // Sem credencial, o GitHub só responde se o repo for público.
        let publica = format!("https://github.com/{nome}.git");
        if repo.git_rede(&["-c", "credential.helper=", "ls-remote", &publica, "HEAD"]).is_err() {
            avisos.push(
                "Esse repositório é privado. Para contar no gráfico, abra seu perfil no GitHub, \
                 clique em \"Contribution settings\" e ligue \"Private contributions\"."
                    .into(),
            );
        }
    }
    Ok(avisos)
}

/// "dono/repo" se a URL for do GitHub. Aceita aliases de SSH, como "github.com-pessoal".
fn repo_do_github(url: &str) -> Option<&str> {
    let inicio = url.find("github.com")?;
    if !(inicio == 0 || url[..inicio].ends_with(['/', '@', '.'])) {
        return None;
    }
    let resto = &url[inicio..];
    let resto = &resto[resto.find([':', '/'])? + 1..];
    // Em "ssh.github.com:443/dono/repo", o primeiro trecho é a porta.
    let resto = match resto.split_once('/') {
        Some((porta, depois)) if porta.bytes().all(|b| b.is_ascii_digit()) => depois,
        _ => resto,
    };
    let nome = resto.trim_end_matches('/').trim_end_matches(".git");
    let (dono, repo) = nome.split_once('/')?;
    (!dono.is_empty() && !repo.is_empty() && !repo.contains('/')).then_some(nome)
}

/// Guarda o email só no repo, sem mexer na configuração global do git.
pub fn fixar_email(pasta: &str, email: &str) -> Result<(), String> {
    Repo::abrir(pasta)?.git(&["config", "--local", "user.email", email])?;
    Ok(())
}

/// O email que o git usaria nessa pasta.
pub fn email_do_git(pasta: &str) -> Option<String> {
    Repo::abrir(pasta).ok()?.config("user.email")
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::git::ARQUIVO;

    #[test]
    fn reconhece_urls_do_github() {
        for url in [
            "https://github.com/fulano/larp",
            "https://github.com/fulano/larp.git",
            "https://x@github.com/fulano/larp/",
            "git@github.com:fulano/larp.git",
            "git@github.com-pessoal:fulano/larp.git",
            "ssh://git@github.com/fulano/larp",
            "ssh://git@ssh.github.com:443/fulano/larp.git",
        ] {
            assert_eq!(repo_do_github(url), Some("fulano/larp"), "{url}");
        }
        for url in
            ["https://gitlab.com/a/b", "/home/a/b", "https://notgithub.com/a/b", "github.com"]
        {
            assert_eq!(repo_do_github(url), None, "{url}");
        }
        assert!(NEUTROS.contains(&ARQUIVO.to_lowercase().as_str()));
    }
}
