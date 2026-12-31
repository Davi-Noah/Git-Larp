use std::{
    collections::HashSet,
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub const ARQUIVO: &str = "LARP.md";

const CABECALHO: &str = "# LARP

Nenhum trabalho foi feito neste repositório. Cada linha abaixo é um commit
automático do [Git Larp](https://github.com/Davi-Noah/Git-Larp).

";

const LIMITE_LOCAL: Duration = Duration::from_secs(60);
const LIMITE_REDE: Duration = Duration::from_secs(120);

/// O git rodou e recusou, ou nem rodou. O texto é a resposta dele.
#[derive(Clone, Debug, PartialEq)]
pub struct Erro(pub String);

impl From<Erro> for String {
    fn from(erro: Erro) -> Self {
        erro.0
    }
}

/// Para onde a branch atual sincroniza.
#[derive(Clone, Debug, PartialEq)]
pub struct Destino {
    pub remoto: String,
    /// Ref no servidor, como "refs/heads/main".
    pub referencia: String,
    /// Cópia local dessa ref, como "refs/remotes/origin/main".
    rastreio: String,
}

/// ID e horário, em segundos. Só o ID não basta: mudar a config refaz o plano do dia
/// com os mesmos números em outros horários.
pub type Feitos = HashSet<(String, i64)>;

pub struct NovoCommit<'a> {
    pub id: &'a str,
    pub mensagem: &'a str,
    /// Data e hora no fuso da pessoa, como "2027-01-01T10:00:00-03:00".
    pub data: &'a str,
    pub email: &'a str,
}

/// Roda o git sem nunca abrir um pedido de senha.
fn git(
    pasta: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    limite: Duration,
) -> Result<String, Erro> {
    let mut comando = Command::new("git");
    comando
        .current_dir(pasta)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Definidas dentro de hooks do git, apontariam para outro repo.
    for nome in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        comando.env_remove(nome);
    }
    comando.envs(env.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        comando.creation_flags(CREATE_NO_WINDOW);
    }

    let mut filho = comando.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound if pasta.exists() => {
            Erro("O git não foi encontrado. Instale o git e tente de novo.".into())
        }
        _ => Erro(format!("Não consegui rodar o git: {e}")),
    })?;
    // Lê em paralelo, para o git não travar com o pipe cheio.
    fn ler(mut origem: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
        thread::spawn(move || {
            let mut dados = Vec::new();
            let _ = origem.read_to_end(&mut dados);
            dados
        })
    }
    let saida = ler(filho.stdout.take().expect("stdout foi pedido acima"));
    let erros = ler(filho.stderr.take().expect("stderr foi pedido acima"));

    let inicio = Instant::now();
    let status = loop {
        match filho.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if inicio.elapsed() < limite => thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err(Erro(format!("O git demorou demais: git {}", args[0])));
            }
            Err(e) => return Err(Erro(format!("Não consegui rodar o git: {e}"))),
        }
    };
    let texto = |dados: thread::JoinHandle<Vec<u8>>| {
        String::from_utf8_lossy(&dados.join().unwrap_or_default()).trim_end().to_owned()
    };
    let (saida, erros) = (texto(saida), texto(erros));
    if status.success() {
        Ok(saida)
    } else if !erros.is_empty() {
        Err(Erro(erros))
    } else if !saida.is_empty() {
        Err(Erro(saida))
    } else {
        Err(Erro(format!("git {} falhou ({status})", args[0])))
    }
}

pub fn email_global() -> Option<String> {
    let args = ["config", "--global", "user.email"];
    git(&std::env::temp_dir(), &args, &[], LIMITE_LOCAL).ok().filter(|email| !email.is_empty())
}

#[derive(Debug)]
pub struct Repo(PathBuf);

impl Repo {
    /// Confere que `pasta` é a raiz de um repo, e não uma pasta dentro de outro.
    pub fn abrir(pasta: impl Into<PathBuf>) -> Result<Self, String> {
        let pasta = pasta.into();
        if !pasta.is_dir() {
            return Err(format!("A pasta do repositório não existe: {}", pasta.display()));
        }
        let repo = Self(pasta);
        match repo.git(&["rev-parse", "--is-inside-work-tree"]) {
            Ok(dentro) if dentro == "true" => {}
            Err(Erro(texto)) if texto.contains("não foi encontrado") => return Err(texto),
            _ => return Err("Essa pasta não é um repositório git.".into()),
        }
        if !repo.git(&["rev-parse", "--show-prefix"])?.is_empty() {
            return Err(
                "Essa pasta fica dentro de outro repositório git. Escolha a raiz dele.".into()
            );
        }
        Ok(repo)
    }

    pub fn git(&self, args: &[&str]) -> Result<String, Erro> {
        git(&self.0, args, &[], LIMITE_LOCAL)
    }

    /// Acesso à rede sem ninguém para responder: se faltar senha, falha na hora.
    pub fn git_rede(&self, args: &[&str]) -> Result<String, Erro> {
        let ssh = std::env::var("GIT_SSH_COMMAND").ok();
        let ssh = ssh.or_else(|| self.config("core.sshCommand")).unwrap_or_else(|| "ssh".into());
        let ssh = format!("{ssh} -o BatchMode=yes -o ConnectTimeout=20");
        git(&self.0, args, &[("GIT_SSH_COMMAND", &ssh)], LIMITE_REDE)
    }

    pub fn config(&self, chave: &str) -> Option<String> {
        self.git(&["config", chave]).ok().filter(|valor| !valor.is_empty())
    }

    pub fn tem_commits(&self) -> bool {
        self.existe("HEAD")
    }

    pub fn branch(&self) -> Result<String, String> {
        self.git(&["symbolic-ref", "--short", "-q", "HEAD"]).map_err(|_| {
            "O repositório não está em uma branch, ou tem um rebase pela metade.".into()
        })
    }

    /// Impede de mexer no repo no meio de uma operação da própria pessoa.
    pub fn exigir_livre(&self) -> Result<(), String> {
        self.branch()?;
        if ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"].iter().any(|r| self.existe(r)) {
            return Err("O repositório tem um merge, cherry-pick ou revert pela metade.".into());
        }
        Ok(())
    }

    /// `None` se o repo não tem remoto.
    pub fn destino(&self) -> Result<Option<Destino>, String> {
        let branch = self.branch()?;
        let lista = self.git(&["remote"])?;
        let remotos: Vec<&str> = lista.lines().collect();
        let configurado = self.config(&format!("branch.{branch}.remote"));
        let candidatos = [configurado.as_deref(), Some("origin"), remotos.first().copied()];
        let Some(remoto) = candidatos.into_iter().flatten().find(|r| remotos.contains(r)) else {
            return Ok(None);
        };
        let referencia = (configurado.as_deref() == Some(remoto))
            .then(|| self.config(&format!("branch.{branch}.merge")))
            .flatten()
            .unwrap_or_else(|| format!("refs/heads/{branch}"));
        let nome = referencia.strip_prefix("refs/heads/").unwrap_or(&referencia);
        Ok(Some(Destino {
            rastreio: format!("refs/remotes/{remoto}/{nome}"),
            remoto: remoto.to_owned(),
            referencia,
        }))
    }

    pub fn buscar(&self, destino: &Destino) -> Result<(), Erro> {
        self.git_rede(&["fetch", "--quiet", &destino.remoto]).map(drop)
    }

    /// Traz para a branch atual o que `buscar` baixou. Equivale a `git pull --rebase`,
    /// mas só faz rebase quando os dois lados andaram, para não mexer à toa nos
    /// arquivos modificados. Em conflito, desfaz tudo e devolve erro.
    pub fn sincronizar(&self, destino: &Destino, email: &str) -> Result<(), String> {
        let remoto = destino.rastreio.as_str();
        if !self.existe(remoto) {
            return Ok(());
        }
        if self.tem_commits() {
            if self.contar(&format!("HEAD..{remoto}"))? == 0 {
                return Ok(());
            }
            if self.contar(&format!("{remoto}..HEAD"))? > 0 {
                return self.rebase(remoto, email);
            }
        }
        self.git(&["merge", "--quiet", "--ff-only", remoto]).map(drop).map_err(|Erro(e)| {
            format!("Não deu para trazer os commits do remoto. Nada foi alterado.\n{e}")
        })
    }

    fn rebase(&self, remoto: &str, email: &str) -> Result<(), String> {
        let stash = || self.git(&["rev-parse", "--verify", "-q", "refs/stash"]).ok();
        let antes = stash();
        let args = ["-c", "commit.gpgSign=false", "rebase", "--quiet", "--autostash", remoto];
        if let Err(Erro(e)) = git(&self.0, &args, &[("GIT_COMMITTER_EMAIL", email)], LIMITE_LOCAL) {
            // `exigir_livre` já garantiu que não havia rebase antes: se há um, é o nosso.
            let _ = self.git(&["rebase", "--abort"]);
            return Err(format!(
                "Os commits daqui conflitam com os do remoto. O repositório está como antes. \
                 Resolva com `git pull --rebase`.\n{e}"
            ));
        }
        if stash() != antes {
            return Err("Suas alterações não salvas conflitam com o que veio do remoto. Elas \
                        estão guardadas: recupere com `git stash pop`."
                .into());
        }
        Ok(())
    }

    /// Os commits do larp no histórico da branch atual.
    pub fn feitos(&self) -> Result<Feitos, String> {
        if !self.tem_commits() {
            return Ok(Feitos::new());
        }
        let formato = "--format=%at %(trailers:key=Larp-Id,valueonly,separator=%x20)";
        let saida = self.git(&["-c", "log.showSignature=false", "log", formato])?;
        Ok(saida
            .lines()
            .filter_map(|linha| {
                let (horario, id) = linha.split_once(' ')?;
                Some((id.trim().to_owned(), horario.parse().ok()?))
            })
            .collect())
    }

    /// Acrescenta uma linha ao LARP.md e commita só ele, mesmo que haja outros
    /// arquivos no stage.
    pub fn commitar(&self, novo: &NovoCommit) -> Result<(), String> {
        let NovoCommit { id, mensagem, data, email } = *novo;
        let arquivo = self.0.join(ARQUIVO);
        let antes = match fs::read(&arquivo) {
            Ok(dados) => Some(dados),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(format!("Não consegui ler o {ARQUIVO}: {e}")),
        };
        let mut texto = antes.clone().filter(|d| !d.is_empty()).unwrap_or(CABECALHO.into());
        if !texto.ends_with(b"\n") {
            texto.push(b'\n');
        }
        let quando = data[..16].replace('T', " ");
        texto.extend(format!("- {quando} {mensagem}\n").bytes());

        let gravar = || -> Result<(), String> {
            fs::write(&arquivo, texto)
                .map_err(|e| format!("Não consegui gravar o {ARQUIVO}: {e}"))?;
            self.git(&["add", "--", ARQUIVO])?;
            // Sem hooks nem assinatura: ninguém está lá para digitar a senha do GPG.
            let trailer = format!("Larp-Id: {id}");
            let args = [
                "commit",
                "--quiet",
                "--no-verify",
                "--no-gpg-sign",
                "--only",
                "-m",
                mensagem,
                "-m",
                &trailer,
                "--",
                ARQUIVO,
            ];
            // Sem nome configurado, o git recusaria o commit.
            let nome = self.config("user.name");
            let nome = nome.as_deref().or(email.split('@').next()).unwrap_or("larp");
            let env = [
                ("GIT_AUTHOR_DATE", data),
                ("GIT_COMMITTER_DATE", data),
                ("GIT_AUTHOR_EMAIL", email),
                ("GIT_COMMITTER_EMAIL", email),
                ("GIT_AUTHOR_NAME", nome),
                ("GIT_COMMITTER_NAME", nome),
            ];
            git(&self.0, &args, &env, LIMITE_LOCAL)?;
            Ok(())
        };
        gravar().inspect_err(|_| {
            let _ = match &antes {
                Some(dados) => fs::write(&arquivo, dados),
                None => fs::remove_file(&arquivo),
            };
            let _ = self.git(&["reset", "--quiet", "--", ARQUIVO]);
        })
    }

    pub fn tem_para_enviar(&self, destino: &Destino) -> Result<bool, String> {
        if !self.tem_commits() {
            return Ok(false);
        }
        let remoto = &destino.rastreio;
        Ok(!self.existe(remoto) || self.contar(&format!("{remoto}..HEAD"))? > 0)
    }

    pub fn enviar(&self, destino: &Destino) -> Result<(), Erro> {
        let refs = format!("HEAD:{}", destino.referencia);
        self.git_rede(&["push", "--quiet", &destino.remoto, &refs]).map(drop)
    }

    /// Simula um push. Testar só a leitura não serve: em repo público por HTTPS,
    /// ela funciona até sem credencial.
    pub fn testar_envio(&self, destino: &Destino) -> Result<(), Erro> {
        let commit = if self.tem_commits() { "HEAD".into() } else { self.commit_solto()? };
        let refs = format!("{commit}:refs/heads/larp-teste-de-acesso");
        self.git_rede(&["push", "--dry-run", "--no-verify", "--quiet", &destino.remoto, &refs])
            .map(drop)
    }

    /// Commit vazio que não pertence a nenhuma branch. O git o apaga depois de um tempo.
    fn commit_solto(&self) -> Result<String, Erro> {
        let arvore = self.git(&["mktree"])?;
        let env =
            ["GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL"]
                .map(|nome| (nome, "larp"));
        let args = ["commit-tree", "--no-gpg-sign", "-m", "teste de acesso", &arvore];
        git(&self.0, &args, &env, LIMITE_LOCAL)
    }

    fn existe(&self, referencia: &str) -> bool {
        self.git(&["rev-parse", "--verify", "-q", referencia]).is_ok()
    }

    fn contar(&self, faixa: &str) -> Result<u32, String> {
        let n = self.git(&["rev-list", "--count", faixa])?;
        n.parse().map_err(|_| format!("Resposta inesperada do git: {n}"))
    }
}
