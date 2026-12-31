//! Commits de verdade em repos temporários, com um repo bare no lugar do servidor.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Once,
};

use git_larp::{
    caminhos::Caminhos, commits::executar, config::Config, fundo::Motor, git::Repo,
    plano::gerar_plano, preparo, sistema::Estado,
};
use jiff::{SignedDuration, Timestamp, civil::date};
use tempfile::TempDir;

struct Mundo {
    raiz: TempDir,
    repo: PathBuf,
    remoto: PathBuf,
    config: Config,
}

/// Fim do dia 10 de janeiro de 2027 em Fortaleza.
fn noite() -> Timestamp {
    "2027-01-10T23:30:00-03:00".parse().unwrap()
}

fn git(pasta: &Path, args: &[&str]) -> String {
    let r = Command::new("git").arg("-C").arg(pasta).args(args).output().unwrap();
    assert!(r.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&r.stderr));
    String::from_utf8(r.stdout).unwrap().trim_end().to_owned()
}

/// Isola os testes da config de git da máquina.
fn isolar_git() {
    static UMA_VEZ: Once = Once::new();
    UMA_VEZ.call_once(|| {
        let arquivo = tempfile::tempdir().unwrap().keep().join("gitconfig");
        let texto = "[user]\n\tname = Fulano\n\temail = global@exemplo.com\n[init]\n\tdefaultBranch = main\n";
        fs::write(&arquivo, texto).unwrap();
        // SAFETY: roda uma vez só, antes de qualquer teste criar threads ou processos.
        unsafe {
            env::set_var("GIT_CONFIG_GLOBAL", arquivo);
            env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        }
    });
}

impl Mundo {
    fn novo() -> Self {
        isolar_git();
        let raiz = tempfile::Builder::new().prefix("larp com espaço ").tempdir().unwrap();
        let (repo, remoto) = (raiz.path().join("repo"), raiz.path().join("remoto.git"));
        git(raiz.path(), &["init", "-q", "repo"]);
        git(raiz.path(), &["init", "-q", "--bare", "remoto.git"]);
        git(&repo, &["remote", "add", "origin", remoto.to_str().unwrap()]);
        let config = Config {
            repo: repo.display().to_string(),
            email: "fulano@exemplo.com".into(),
            min: 4,
            max: 4,
            folga: 0,
            fuso: "America/Fortaleza".into(),
            seed: "seed-de-teste".into(),
            criado_em: "2027-01-01T10:00:00-03:00".parse().unwrap(),
            ..Config::nova(Timestamp::now())
        };
        Self { raiz, repo, remoto, config }
    }

    fn ids(&self, onde: &Path) -> Vec<String> {
        let args = ["log", "--reverse", "--format=%(trailers:key=Larp-Id,valueonly)", "main"];
        git(onde, &args).lines().filter(|l| !l.is_empty()).map(str::to_owned).collect()
    }

    fn clonar(&self) -> PathBuf {
        git(self.raiz.path(), &["clone", "-q", "remoto.git", "outro"]);
        self.raiz.path().join("outro")
    }

    fn caminhos(&self) -> Caminhos {
        Caminhos {
            pasta: self.raiz.path().join("config"),
            inicio_automatico: self.raiz.path().join("autostart"),
            programa: "git".into(),
        }
    }
}

fn commitar(repo: &Path, arquivo: &str, texto: &str) {
    fs::write(repo.join(arquivo), texto).unwrap();
    git(repo, &["add", "--", arquivo]);
    git(repo, &["commit", "-qm", arquivo]);
}

fn ids(dias: &[&str]) -> Vec<String> {
    dias.iter().flat_map(|d| (1..=4).map(move |n| format!("{d}#{n}"))).collect()
}

fn dois_dias() -> Vec<String> {
    ids(&["2027-01-09", "2027-01-10"])
}

#[test]
fn faz_os_de_ontem_e_hoje_com_data_email_e_trailer() {
    let m = Mundo::novo();
    let r = executar(&m.config, noite()).unwrap();
    assert!(r.enviou && r.novos.len() == 8);
    assert_eq!(m.ids(&m.remoto), dois_dias());

    let plano = [date(2027, 1, 9), date(2027, 1, 10)].map(|d| gerar_plano(&m.config, d)).concat();
    let log = git(&m.repo, &["log", "--reverse", "--format=%at|%ct|%ai|%ae|%ce|%an|%s"]);
    for (linha, item) in log.lines().zip(plano) {
        let campos: Vec<&str> = linha.split('|').collect();
        assert_eq!(campos[0], item.horario.as_second().to_string());
        assert_eq!(campos[1], campos[0]);
        assert!(campos[2].ends_with("-0300"));
        assert_eq!(
            campos[3..],
            ["fulano@exemplo.com", "fulano@exemplo.com", "Fulano", item.mensagem]
        );
    }
    let texto = fs::read_to_string(m.repo.join("LARP.md")).unwrap();
    assert_eq!(texto.lines().filter(|l| l.starts_with("- 2027-01-")).count(), 8);
    assert_eq!(git(&m.repo, &["status", "--porcelain"]), "");
}

#[test]
fn repetir_nao_duplica_e_so_sai_o_que_ja_venceu() {
    let m = Mundo::novo();
    let hoje = gerar_plano(&m.config, date(2027, 1, 10));
    executar(&m.config, hoje[1].horario).unwrap();
    assert_eq!(m.ids(&m.repo), dois_dias()[..6]);
    let r = executar(&m.config, hoje[2].horario - SignedDuration::from_secs(1)).unwrap();
    assert_eq!(r, Default::default());
    executar(&m.config, noite()).unwrap();
    executar(&m.config, noite()).unwrap();
    assert_eq!(m.ids(&m.remoto), dois_dias());
}

#[test]
fn respeita_criado_em_e_recupera_no_maximo_o_dia_anterior() {
    let mut m = Mundo::novo();
    executar(&m.config, "2027-01-03T23:30:00-03:00".parse().unwrap()).unwrap();
    m.config.criado_em = gerar_plano(&m.config, date(2027, 1, 9))[2].horario;
    executar(&m.config, noite()).unwrap();
    let mut esperado = ids(&["2027-01-02", "2027-01-03"]);
    esperado.extend_from_slice(&dois_dias()[2..]);
    assert_eq!(m.ids(&m.repo), esperado);
}

#[test]
fn outros_arquivos_nunca_entram_e_o_stage_continua_como_estava() {
    let m = Mundo::novo();
    commitar(&m.repo, "codigo.txt", "original\n");
    fs::write(m.repo.join("codigo.txt"), "modificado\n").unwrap();
    fs::write(m.repo.join("staged.txt"), "x").unwrap();
    fs::write(m.repo.join("solto.txt"), "x").unwrap();
    git(&m.repo, &["add", "staged.txt"]);
    let antes = git(&m.repo, &["status", "--porcelain"]);
    executar(&m.config, noite()).unwrap();
    assert_eq!(git(&m.repo, &["status", "--porcelain"]), antes);
    assert_eq!(git(&m.remoto, &["ls-tree", "--name-only", "main"]), "LARP.md\ncodigo.txt");
    assert_eq!(git(&m.remoto, &["show", "main:codigo.txt"]), "original");
}

#[test]
fn remoto_fora_do_ar_guarda_os_commits_e_envia_depois() {
    let m = Mundo::novo();
    let fora = m.raiz.path().join("fora.git");
    fs::rename(&m.remoto, &fora).unwrap();
    for _ in 0..2 {
        assert!(executar(&m.config, noite()).unwrap().sem_rede.is_some());
    }
    assert_eq!(m.ids(&m.repo), dois_dias());
    fs::rename(&fora, &m.remoto).unwrap();
    let r = executar(&m.config, noite()).unwrap();
    assert!(r.enviou && r.novos.is_empty(), "envia mesmo sem commits novos");
    assert_eq!(m.ids(&m.remoto), dois_dias());
}

#[test]
fn sem_remoto_so_commita() {
    let m = Mundo::novo();
    git(&m.repo, &["remote", "remove", "origin"]);
    let r = executar(&m.config, noite()).unwrap();
    assert!(!r.enviou && r.sem_rede.is_none() && r.novos.len() == 8);
}

#[test]
fn historico_divergente_sem_conflito_preserva_o_que_nao_foi_salvo() {
    let m = Mundo::novo();
    commitar(&m.repo, "meu.txt", "a\n");
    executar(&m.config, "2027-01-09T23:30:00-03:00".parse().unwrap()).unwrap();
    let outro = m.clonar();
    commitar(&outro, "novo.txt", "do remoto\n");
    git(&outro, &["push", "-q"]);
    commitar(&m.repo, "local.txt", "x\n");
    fs::write(m.repo.join("meu.txt"), "não salvo\n").unwrap();
    executar(&m.config, noite()).unwrap();
    assert_eq!(fs::read_to_string(m.repo.join("meu.txt")).unwrap(), "não salvo\n");
    assert!(m.repo.join("novo.txt").exists());
    assert!(m.ids(&m.remoto).ends_with(&dois_dias()[4..]));
    assert_eq!(git(&m.remoto, &["show", "main:meu.txt"]), "a");
}

#[test]
fn conflito_desfaz_o_rebase_e_deixa_o_repo_como_estava() {
    let m = Mundo::novo();
    executar(&m.config, "2027-01-09T23:30:00-03:00".parse().unwrap()).unwrap();
    let outro = m.clonar();
    commitar(&outro, "LARP.md", "remoto\n");
    git(&outro, &["push", "-q"]);
    commitar(&m.repo, "LARP.md", "local\n");
    fs::write(m.repo.join("rascunho.txt"), "x").unwrap();
    let foto = || (git(&m.repo, &["rev-parse", "HEAD"]), git(&m.repo, &["status", "--porcelain"]));
    let antes = foto();
    let erro = executar(&m.config, noite()).unwrap_err();
    assert!(erro.contains("conflitam"), "{erro}");
    assert_eq!(foto(), antes);
    assert_eq!(git(&m.repo, &["symbolic-ref", "--short", "HEAD"]), "main");
}

#[test]
#[cfg(unix)]
fn ignora_hooks_e_gpg_e_nao_deixa_sujeira_quando_falha() {
    use std::os::unix::fs::PermissionsExt;
    let m = Mundo::novo();
    let hook = m.repo.join(".git/hooks/commit-msg");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(&m.repo, &["config", "commit.gpgSign", "true"]);
    git(&m.repo, &["config", "gpg.program", "false"]);

    fs::write(m.repo.join(".git/index.lock"), "").unwrap();
    assert!(executar(&m.config, noite()).is_err());
    assert!(!m.repo.join("LARP.md").exists());
    fs::remove_file(m.repo.join(".git/index.lock")).unwrap();
    executar(&m.config, noite()).unwrap();
    assert_eq!(m.ids(&m.repo), dois_dias());
}

#[test]
fn recusa_pasta_errada_e_repo_ocupado() {
    let m = Mundo::novo();
    let erro = |pasta: PathBuf| Repo::abrir(pasta).unwrap_err();
    fs::create_dir(m.repo.join("sub")).unwrap();
    assert!(erro(m.repo.join("sub")).contains("dentro de outro"));
    assert!(erro(m.raiz.path().into()).contains("não é um repositório"));
    assert!(erro(m.raiz.path().join("nada")).contains("não existe"));
    executar(&m.config, noite()).unwrap();
    let head = git(&m.repo, &["rev-parse", "HEAD"]);
    fs::write(m.repo.join(".git/MERGE_HEAD"), head + "\n").unwrap();
    assert!(executar(&m.config, noite()).unwrap_err().contains("pela metade"));
    fs::remove_file(m.repo.join(".git/MERGE_HEAD")).unwrap();
    git(&m.repo, &["checkout", "-q", "--detach"]);
    assert!(executar(&m.config, noite()).unwrap_err().contains("branch"));
}

#[test]
fn preparo_avisa_o_que_faria_os_commits_nao_contarem() {
    let m = Mundo::novo();
    // O primeiro aviso é sempre o de conferir o email.
    let conferir = || {
        let mut avisos = preparo::conferir(&m.config.repo, "fulano@exemplo.com").unwrap();
        assert!(avisos.remove(0).contains("fulano@exemplo.com"));
        avisos
    };
    assert_eq!(conferir(), Vec::<String>::new());
    assert!(preparo::conferir(&m.config.repo, "sem arroba").unwrap_err().contains("email"));
    assert_eq!(git(&m.remoto, &["for-each-ref"]), "", "o teste de envio não cria nada");

    commitar(&m.repo, "README.md", "x");
    git(&m.repo, &["push", "-q", "origin", "main"]);
    assert_eq!(conferir(), Vec::<String>::new(), "README não conta como outro arquivo");
    commitar(&m.repo, "codigo.rs", "x");
    git(&m.repo, &["checkout", "-q", "-b", "outra"]);
    let avisos = conferir();
    assert!(avisos.len() == 2 && avisos[0].contains("1 outro arquivo"), "{avisos:?}");
    assert!(avisos[1].contains("\"outra\"") && avisos[1].contains("\"main\""), "{avisos:?}");

    git(&m.repo, &["config", "remote.origin.pushurl", "/nao/existe"]);
    assert!(conferir()[1].contains("Não consegui dar push"));
}

/// O segundo plano, com o relógio na mão.
#[test]
fn motor_commita_na_hora_pausa_e_se_recupera() {
    let m = Mundo::novo();
    let caminhos = m.caminhos();
    let mut motor = Motor::novo(caminhos.clone());
    motor.passo(noite());
    assert_eq!(motor.resumo(noite()).texto, "Falta configurar");

    let hoje = gerar_plano(&m.config, date(2027, 1, 10));
    let mut config = m.config.clone();
    config.criado_em = hoje[0].horario - SignedDuration::from_mins(1);
    config.salvar(&caminhos).unwrap();
    motor.passo(config.criado_em);
    let texto = motor.resumo(config.criado_em).texto;
    assert!(texto.starts_with("Próximo commit hoje às "), "{texto}");
    assert!(!m.repo.join("LARP.md").exists());

    motor.passo(hoje[0].horario - SignedDuration::from_secs(1));
    assert!(!m.repo.join("LARP.md").exists());
    motor.passo(hoje[0].horario);
    assert_eq!(m.ids(&m.remoto), dois_dias()[4..5]);

    // Pausado, o segundo não sai. Ao continuar, ele não é recuperado.
    config.pausar(true, hoje[0].horario);
    config.salvar(&caminhos).unwrap();
    motor.passo(hoje[1].horario);
    assert!(motor.resumo(hoje[1].horario).pausado);
    config.pausar(false, hoje[1].horario + SignedDuration::from_secs(1));
    config.salvar(&caminhos).unwrap();

    // Sem rede no terceiro: avisa, tenta de novo dois minutos depois e limpa o aviso.
    let fora = m.raiz.path().join("fora.git");
    fs::rename(&m.remoto, &fora).unwrap();
    motor.passo(hoje[2].horario);
    assert!(motor.resumo(hoje[2].horario).erro);
    assert!(Estado::ler(&caminhos).erro.is_some());
    fs::rename(&fora, &m.remoto).unwrap();
    motor.passo(hoje[2].horario + SignedDuration::from_mins(1));
    assert!(motor.resumo(hoje[2].horario).erro);
    motor.passo(hoje[2].horario + SignedDuration::from_mins(2));
    assert!(!motor.resumo(hoje[2].horario).erro);
    assert_eq!(Estado::ler(&caminhos).erro, None);
    let feitos = dois_dias();
    assert_eq!(m.ids(&m.remoto), [feitos[4].clone(), feitos[6].clone()]);

    // Suspenso até o fim do dia: recupera o que faltou.
    motor.passo(noite());
    assert_eq!(m.ids(&m.remoto).last(), feitos.last());
    let log = fs::read_to_string(caminhos.log()).unwrap();
    assert!(log.contains("2027-01-10#1") && log.contains("ERRO") && log.contains("Voltou"));
}

/// Mudar o ritmo no meio do dia refaz o plano com os mesmos números. Os novos
/// horários precisam sair mesmo assim, e os antigos não podem se repetir.
#[test]
fn mudar_a_config_no_meio_do_dia_nao_pula_os_novos() {
    let mut m = Mundo::novo();
    m.config.criado_em = "2027-01-10T00:00:00-03:00".parse().unwrap();
    m.config.fim = 12 * 60;
    let meio_dia = "2027-01-10T12:00:00-03:00".parse().unwrap();
    assert_eq!(executar(&m.config, meio_dia).unwrap().novos.len(), 4);

    (m.config.inicio, m.config.fim) = (13 * 60, 14 * 60);
    m.config.criado_em = meio_dia;
    assert_eq!(executar(&m.config, noite()).unwrap().novos.len(), 4);
    assert_eq!(executar(&m.config, noite()).unwrap().novos.len(), 0);
    assert_eq!(m.ids(&m.remoto).len(), 8);
}
