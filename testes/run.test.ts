import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";
import { run } from "../src/comandos/run.js";
import { salvarConfig, type Config } from "../src/nucleo/config.js";
import { ErroLarp } from "../src/nucleo/erros.js";
import { gerarPlano } from "../src/nucleo/plano.js";
import { configExemplo, isolarGit } from "./apoio.js";

isolarGit();

const FIM_DO_DIA = new Date("2027-01-10T23:30:00-03:00");

function montar(t: TestContext, mudancas: Partial<Config> = {}, { remoto = true } = {}) {
  const raiz = mkdtempSync(join(tmpdir(), "larp com espaço-"));
  t.after(() => rmSync(raiz, { recursive: true, force: true }));
  const repo = join(raiz, "repo");
  const bare = join(raiz, "remoto.git");
  const pasta = join(raiz, "config");
  mkdirSync(repo);
  execFileSync("git", ["init", "-q", repo]);
  if (remoto) {
    execFileSync("git", ["init", "-q", "--bare", bare]);
    execFileSync("git", ["-C", repo, "remote", "add", "origin", bare]);
  }
  const config = configExemplo({ repo, folga: 0, min: 4, max: 4, ...mudancas });
  salvarConfig(pasta, config);

  const saida: string[] = [];
  const g = (onde: string, ...args: string[]) =>
    execFileSync("git", ["-C", onde, ...args], { encoding: "utf8", stdio: "pipe" }).trimEnd();
  return {
    raiz, repo, bare, pasta, config, saida,
    g,
    rodar: (agora = FIM_DO_DIA, dryRun = false) =>
      run(pasta, { agora, dryRun, dizer: (l) => saida.push(l) }),
    ids: (onde = repo) =>
      g(onde, "log", "--reverse", "--format=%(trailers:key=Larp-Id,valueonly)", "main")
        .split("\n").filter(Boolean),
    clonar: (nome: string) => {
      const destino = join(raiz, nome);
      execFileSync("git", ["clone", "-q", bare, destino]);
      return destino;
    },
  };
}

const IDS = ["2027-01-09", "2027-01-10"].flatMap((d) => [1, 2, 3, 4].map((n) => `${d}#${n}`));

test("faz os commits de ontem e hoje, com data, email e trailer, e dá push", (t) => {
  const m = montar(t);
  m.rodar();
  assert.deepEqual(m.ids(), IDS);
  assert.deepEqual(m.ids(m.bare), IDS);

  const plano = [...gerarPlano(m.config, "2027-01-09"), ...gerarPlano(m.config, "2027-01-10")];
  const commits = m.g(m.repo, "log", "--reverse", "--format=%at|%ct|%ai|%ae|%ce|%s").split("\n");
  commits.forEach((linha, i) => {
    const [autor, commit, iso, ae, ce, assunto] = linha.split("|");
    assert.equal(Number(autor) * 1000, +plano[i]!.horario);
    assert.equal(commit, autor);
    assert.match(iso!, /-0300$/);
    assert.equal(ae, m.config.email);
    assert.equal(ce, m.config.email);
    assert.equal(assunto, plano[i]!.mensagem);
  });
  assert.equal(m.g(m.repo, "log", "-1", "--format=%B").split("\n").at(-1), `Larp-Id: ${IDS.at(-1)}`);
  assert.equal(readFileSync(join(m.repo, "LARP.md"), "utf8").match(/^- /gm)!.length, 8);
  assert.equal(m.g(m.repo, "status", "--porcelain"), "");
});

test("rodar duas vezes não duplica", (t) => {
  const m = montar(t);
  m.rodar();
  m.rodar();
  assert.deepEqual(m.ids(), IDS);
  assert.equal(m.saida.at(-1), "Nada a fazer por enquanto.");
});

test("ao longo do dia, faz só o que já venceu", (t) => {
  const m = montar(t);
  const [, segundo, terceiro] = gerarPlano(m.config, "2027-01-10");
  m.rodar(segundo!.horario);
  assert.deepEqual(m.ids(), IDS.slice(0, 6));
  m.rodar(new Date(+terceiro!.horario - 1000));
  assert.deepEqual(m.ids(), IDS.slice(0, 6));
  m.rodar(terceiro!.horario);
  assert.deepEqual(m.ids(m.bare), IDS.slice(0, 7));
});

test("nada sai com data anterior a criadoEm", (t) => {
  const corte = gerarPlano(configExemplo({ folga: 0, min: 4, max: 4 }), "2027-01-10")[1]!.horario;
  const m = montar(t, { criadoEm: corte.toISOString() });
  m.rodar();
  assert.deepEqual(m.ids(), IDS.slice(5));
});

test("depois de dias desligado, recupera no máximo o dia anterior", (t) => {
  const m = montar(t);
  m.rodar(new Date("2027-01-03T23:30:00-03:00"));
  m.rodar();
  const datas = new Set(m.ids().map((id) => id.slice(0, 10)));
  assert.deepEqual([...datas], ["2027-01-02", "2027-01-03", "2027-01-09", "2027-01-10"]);
});

test("outros arquivos nunca entram nos commits e o stage continua como estava", (t) => {
  const m = montar(t);
  writeFileSync(join(m.repo, "codigo.txt"), "original\n");
  m.g(m.repo, "add", "codigo.txt");
  m.g(m.repo, "commit", "-qm", "inicial");
  writeFileSync(join(m.repo, "codigo.txt"), "modificado\n");
  writeFileSync(join(m.repo, "staged.txt"), "no stage\n");
  writeFileSync(join(m.repo, "solto.txt"), "solto\n");
  m.g(m.repo, "add", "staged.txt");
  const antes = m.g(m.repo, "status", "--porcelain");
  m.rodar();
  assert.equal(m.g(m.repo, "status", "--porcelain"), antes);
  assert.deepEqual(m.g(m.bare, "ls-tree", "--name-only", "main").split("\n"), ["LARP.md", "codigo.txt"]);
  assert.equal(m.g(m.bare, "show", "main:codigo.txt"), "original");
});

test("push que falha não perde nem duplica: vai na próxima, mesmo sem commits novos", (t) => {
  const m = montar(t);
  const recusar = join(m.bare, "hooks", "pre-receive");
  writeFileSync(recusar, "#!/bin/sh\nexit 1\n", { mode: 0o755 });
  assert.throws(() => m.rodar(), /próxima execução/);
  assert.deepEqual(m.ids(), IDS);
  assert.equal(m.g(m.bare, "for-each-ref"), "");
  rmSync(recusar);
  m.rodar();
  assert.deepEqual(m.ids(m.bare), IDS);
  assert.match(m.saida.at(-1)!, /Push feito/);
});

test("remoto fora do ar: commita localmente e envia quando ele volta", (t) => {
  const m = montar(t);
  renameSync(m.bare, `${m.bare}.fora`);
  assert.throws(() => m.rodar(), ErroLarp);
  assert.throws(() => m.rodar(), ErroLarp);
  assert.deepEqual(m.ids(), IDS);
  renameSync(`${m.bare}.fora`, m.bare);
  m.rodar();
  assert.deepEqual(m.ids(m.bare), IDS);
});

test("sem remoto, só commita", (t) => {
  const m = montar(t, {}, { remoto: false });
  m.rodar();
  assert.deepEqual(m.ids(), IDS);
});

test("repo local vazio recebe o histórico do remoto antes de commitar", (t) => {
  const m = montar(t);
  const outro = m.clonar("outro");
  writeFileSync(join(outro, "README.md"), "oi\n");
  m.g(outro, "add", ".");
  m.g(outro, "commit", "-qm", "inicial");
  m.g(outro, "push", "-q", "origin", "HEAD:main");
  m.rodar();
  assert.deepEqual(m.ids(m.bare), IDS);
  assert.ok(existsSync(join(m.repo, "README.md")));
});

test("histórico divergente sem conflito: rebase preserva alterações não salvas", (t) => {
  const m = montar(t);
  writeFileSync(join(m.repo, "meu.txt"), "a\n");
  m.g(m.repo, "add", "meu.txt");
  m.g(m.repo, "commit", "-qm", "meu");
  m.rodar(new Date("2027-01-09T23:30:00-03:00"));
  const outro = m.clonar("outro");
  writeFileSync(join(outro, "novo.txt"), "do remoto\n");
  m.g(outro, "add", ".");
  m.g(outro, "commit", "-qm", "do remoto");
  m.g(outro, "push", "-q");
  writeFileSync(join(m.repo, "local.txt"), "x\n");
  m.g(m.repo, "add", "local.txt");
  m.g(m.repo, "commit", "-qm", "local");
  writeFileSync(join(m.repo, "meu.txt"), "não salvo\n");
  m.rodar();
  assert.equal(readFileSync(join(m.repo, "meu.txt"), "utf8"), "não salvo\n");
  assert.ok(existsSync(join(m.repo, "novo.txt")));
  assert.deepEqual(m.ids(m.bare).slice(-4), IDS.slice(4));
  assert.equal(m.g(m.bare, "show", "main:meu.txt"), "a");
});

test("em conflito, desfaz o rebase, deixa o repo como estava e explica", (t) => {
  const m = montar(t);
  m.rodar(new Date("2027-01-09T23:30:00-03:00"));
  const outro = m.clonar("outro");
  appendFileSync(join(outro, "LARP.md"), "linha do remoto\n");
  m.g(outro, "commit", "-qam", "remoto");
  m.g(outro, "push", "-q");
  appendFileSync(join(m.repo, "LARP.md"), "linha local\n");
  m.g(m.repo, "commit", "-qam", "local");
  writeFileSync(join(m.repo, "rascunho.txt"), "x");
  const foto = () => [m.g(m.repo, "rev-parse", "HEAD"), m.g(m.repo, "status", "--porcelain", "-b").split("\n").slice(1)];
  const antes = foto();
  assert.throws(() => m.rodar(), /conflitam/);
  assert.deepEqual(foto(), antes);
  assert.equal(m.g(m.repo, "symbolic-ref", "--short", "HEAD"), "main");
  assert.equal(existsSync(join(m.pasta, "larp.lock")), false);
});

test("dry-run mostra o plano sem alterar nada", (t) => {
  const m = montar(t);
  m.rodar(FIM_DO_DIA, true);
  assert.equal(m.saida[0], "Faria 8 commits novos:");
  assert.equal(m.saida.length, 9);
  assert.equal(existsSync(join(m.repo, "LARP.md")), false);
  assert.equal(m.g(m.repo, "for-each-ref"), "");
  assert.equal(existsSync(join(m.pasta, "larp.lock")), false);
});

test("lock: recusa execução simultânea e recupera lock abandonado", (t) => {
  const m = montar(t);
  const lock = join(m.pasta, "larp.lock");
  writeFileSync(lock, String(process.pid));
  assert.throws(() => m.rodar(), /em andamento/);
  assert.ok(existsSync(lock), "não apaga o lock dos outros");
  writeFileSync(lock, "");
  assert.throws(() => m.rodar(), /em andamento/);
  const velho = new Date(Date.now() - 2 * 3600_000);
  writeFileSync(lock, String(process.pid));
  utimesSync(lock, velho, velho);
  m.rodar();
  writeFileSync(lock, "999999999");
  m.rodar();
  assert.equal(existsSync(lock), false);
});

test("ignora hooks e assinatura GPG da pessoa", (t) => {
  const m = montar(t);
  writeFileSync(join(m.repo, ".git/hooks/commit-msg"), "#!/bin/sh\nexit 1\n", { mode: 0o755 });
  m.g(m.repo, "config", "commit.gpgSign", "true");
  m.g(m.repo, "config", "gpg.program", "false");
  m.rodar();
  assert.deepEqual(m.ids(), IDS);
});

test("commit que falha não deixa sujeira no LARP.md", (t) => {
  const m = montar(t);
  writeFileSync(join(m.repo, ".git/index.lock"), "");
  assert.throws(() => m.rodar());
  assert.equal(existsSync(join(m.repo, "LARP.md")), false);
});

test("recusa repo ausente, pasta dentro de outro repo, HEAD solto e merge pela metade", (t) => {
  const m = montar(t);
  const com = (repo: string) => salvarConfig(m.pasta, { ...m.config, repo });
  com(join(m.raiz, "nada"));
  assert.throws(() => m.rodar(), /não existe/);
  mkdirSync(join(m.repo, "sub"));
  com(join(m.repo, "sub"));
  assert.throws(() => m.rodar(), /raiz/);
  com(m.raiz);
  assert.throws(() => m.rodar(), /Não é um repositório/);
  com(m.repo);
  m.rodar();
  writeFileSync(join(m.repo, ".git/MERGE_HEAD"), m.g(m.repo, "rev-parse", "HEAD") + "\n");
  assert.throws(() => m.rodar(), /pela metade/);
  rmSync(join(m.repo, ".git/MERGE_HEAD"));
  m.g(m.repo, "checkout", "-q", "--detach");
  assert.throws(() => m.rodar(), /branch/);
});

test("sem config, manda rodar o init", (t) => {
  const m = montar(t);
  assert.throws(() => run(join(m.raiz, "vazia"), { dizer: () => {} }), /larp init/);
});
