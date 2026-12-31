import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";
import { init } from "../src/comandos/init.js";
import { desenharPreview } from "../src/comandos/preview.js";
import { run } from "../src/comandos/run.js";
import { descreverStatus } from "../src/comandos/status.js";
import { lerConfig, salvarConfig } from "../src/nucleo/config.js";
import { repoDoGitHub, type InfoGitHub } from "../src/nucleo/github.js";
import { gerarPlano } from "../src/nucleo/plano.js";
import { isoLocal } from "../src/nucleo/tempo.js";
import { configExemplo, isolarGit } from "./apoio.js";

isolarGit();

const g = (onde: string, ...args: string[]) =>
  execFileSync("git", ["-C", onde, ...args], { encoding: "utf8", stdio: "pipe" }).trimEnd();

/** Responde pelo trecho da pergunta. Perguntas não previstas recebem Enter. */
function montar(t: TestContext, respostas: Record<string, string | string[]>, info: InfoGitHub | null = null) {
  const raiz = realpathSync(mkdtempSync(join(tmpdir(), "larp-init-")));
  t.after(() => rmSync(raiz, { recursive: true, force: true }));
  const fila = new Map(Object.entries(respostas).map(([k, v]) => [k, [v].flat()]));
  const saida: string[] = [];
  const pasta = join(raiz, "config");
  return {
    raiz, pasta, repo: join(raiz, "larp"), saida,
    texto: () => saida.join("\n"),
    iniciar: () => {
      if (!fila.has("Pasta do repo")) fila.set("Pasta do repo", [join(raiz, "larp")]);
      return init(pasta, {
        dizer: (l) => saida.push(l),
        perguntar: async (p) => {
          saida.push(p);
          assert.ok(saida.length < 200, "o init entrou em loop");
          const chave = [...fila.keys()].find((k) => p.includes(k));
          return (chave && fila.get(chave)!.shift()) || "";
        },
        consultarGitHub: async () => info,
        fusoPadrao: "America/Fortaleza",
        agora: () => new Date("2027-01-01T13:00:00Z"),
      });
    },
  };
}

function criarRepo(repo: string): void {
  mkdirSync(repo, { recursive: true });
  execFileSync("git", ["init", "-q", repo]);
}

test("init: Enter em tudo cria um repo e uma config válida", async (t) => {
  const m = montar(t, {});
  await m.iniciar();
  const { seed, ...config } = lerConfig(m.pasta);
  assert.match(seed, /^[0-9a-f]{32}$/);
  assert.deepEqual(config, {
    repo: m.repo, email: "global@exemplo.com", min: 1, max: 8, inicio: "09:00", fim: "23:00",
    folga: 15, fuso: "America/Fortaleza", persona: "estagiario", criadoEm: "2027-01-01T10:00:00-03:00",
  });
  assert.equal(g(m.repo, "symbolic-ref", "--short", "HEAD"), "main");
  assert.match(m.texto(), /ainda não tem remoto/);
});

test("init: email novo fica só no repo do larp", async (t) => {
  const antes = readFileSync(process.env.GIT_CONFIG_GLOBAL!, "utf8");
  const m = montar(t, { "conta certa": "n", "Email vinculado": ["errado", "certo@exemplo.com"] });
  await m.iniciar();
  assert.equal(lerConfig(m.pasta).email, "certo@exemplo.com");
  assert.equal(g(m.repo, "config", "--local", "user.email"), "certo@exemplo.com");
  assert.equal(readFileSync(process.env.GIT_CONFIG_GLOBAL!, "utf8"), antes);
});

test("init: repete a pergunta até a resposta valer", async (t) => {
  const m = montar(t, {
    Mínimo: ["-1", "x", "10"], Máximo: ["5", "31", "12"], Começar: ["9h", "23:59", "23:30"],
    Parar: ["22:00", "23:45"], folga: ["200", "20%"], Fuso: ["Marte", "UTC"], Persona: ["9", "dev-ia"],
  });
  await m.iniciar();
  const c = lerConfig(m.pasta);
  assert.deepEqual(
    [c.min, c.max, c.inicio, c.fim, c.folga, c.fuso, c.persona, c.criadoEm],
    [10, 12, "23:30", "23:45", 20, "UTC", "dev-ia", "2027-01-01T13:00:00+00:00"],
  );
});

test("init: avisa sobre outros arquivos e não insiste", async (t) => {
  const m = montar(t, {});
  const projeto = join(m.raiz, "projeto");
  criarRepo(projeto);
  writeFileSync(join(projeto, "index.js"), "");
  const m2 = montar(t, { "Pasta do repo": [projeto, m.repo], "mesmo assim": "n" });
  await m2.iniciar();
  assert.match(m2.texto(), /outros arquivos \(index\.js\)/);
  assert.equal(lerConfig(m2.pasta).repo, m.repo);
});

test("init: README e LICENSE não contam como outros arquivos", async (t) => {
  const m = montar(t, {});
  criarRepo(m.repo);
  for (const nome of ["README.md", "LICENSE", ".gitignore"]) writeFileSync(join(m.repo, nome), "");
  await m.iniciar();
  assert.doesNotMatch(m.texto(), /outros arquivos/);
});

test("init: recusa URL, arquivo e pasta dentro de outro repo", async (t) => {
  const m = montar(t, {});
  criarRepo(m.repo);
  mkdirSync(join(m.repo, "sub"));
  writeFileSync(join(m.raiz, "arquivo"), "");
  const m2 = montar(t, {
    "Pasta do repo": ["https://github.com/a/b", join(m.raiz, "arquivo"), join(m.repo, "sub"), join(m.repo, "nova"), m.repo],
  });
  await m2.iniciar();
  assert.match(m2.texto(), /Isso é uma URL/);
  assert.match(m2.texto(), /Isso é um arquivo/);
  assert.equal(m2.texto().match(/dentro de outro repo/g)!.length, 2);
  assert.equal(existsSync(join(m.repo, "nova")), false);
});

test("init: avisa branch diferente da padrão e fork, e para se a pessoa quiser", async (t) => {
  const m = montar(t, { "mesmo assim": "n" }, { fork: true, privado: false });
  criarRepo(m.repo);
  const bare = join(m.raiz, "github.com", "fulano", "larp.git");
  execFileSync("git", ["init", "-q", "--bare", bare]);
  g(m.repo, "remote", "add", "origin", bare);
  g(m.repo, "commit", "-q", "--allow-empty", "-m", "x");
  g(m.repo, "push", "-q", "origin", "main");
  g(m.repo, "checkout", "-q", "-b", "outra");
  await assert.rejects(m.iniciar(), /Cancelado/);
  assert.match(m.texto(), /branch atual é "outra", mas a padrão do repo é "main" e esse repo é um fork/);
  assert.equal(existsSync(join(m.pasta, "config.json")), false);
});

test("init: explica como mostrar contribuições de repo privado", async (t) => {
  const m = montar(t, {}, { fork: false, privado: true });
  const bare = join(m.raiz, "github.com", "fulano", "larp.git");
  criarRepo(m.repo);
  execFileSync("git", ["init", "-q", "--bare", bare]);
  g(m.repo, "remote", "add", "origin", bare);
  await m.iniciar();
  assert.match(m.texto(), /Private contributions/);
});

test("init: não troca a config existente sem confirmação", async (t) => {
  const m = montar(t, {});
  await m.iniciar();
  const antes = readFileSync(join(m.pasta, "config.json"), "utf8");
  await assert.rejects(m.iniciar(), /Cancelado/);
  assert.equal(readFileSync(join(m.pasta, "config.json"), "utf8"), antes);
});

test("repoDoGitHub reconhece os formatos comuns", () => {
  for (const url of [
    "https://github.com/fulano/larp", "https://github.com/fulano/larp.git", "https://x@github.com/fulano/larp/",
    "git@github.com:fulano/larp.git", "git@github.com-pessoal:fulano/larp.git", "ssh://git@github.com/fulano/larp",
    "ssh://git@ssh.github.com:443/fulano/larp.git",
  ]) assert.equal(repoDoGitHub(url), "fulano/larp", url);
  for (const url of ["https://gitlab.com/a/b", "/home/a/b", "https://notgithub.com/a/b"]) {
    assert.equal(repoDoGitHub(url), null, url);
  }
});

test("preview: começa hoje, soma os commits e usa os níveis", () => {
  const config = configExemplo({ folga: 0, min: 8, max: 8, criadoEm: "2027-01-05T00:00:00-03:00" });
  const texto = desenharPreview(config, new Date("2027-01-06T12:00:00-03:00"), false); // quarta
  const linhas = texto.split("\n");
  assert.match(linhas[0]!, /^ {4}jan +fev +mar +abr/);
  assert.equal(linhas[1], `dom   ${" ██".repeat(15)}`);
  assert.equal(linhas[4], `    ${Array(16).fill("██").join(" ")}`);
  assert.match(texto, new RegExp(`^${(16 * 7 - 3) * 8} commits`, "m"));
  assert.ok(!texto.includes("\x1b"));
  assert.ok(desenharPreview(config, new Date(), true).includes("\x1b[48;"));
});

test("preview: mês com uma semana só não esconde o seguinte", () => {
  const texto = desenharPreview(configExemplo(), new Date("2026-12-31T12:00:00-03:00"), false);
  assert.match(texto.split("\n")[0]!, /^ {7}jan +fev +mar +abr$/);
});

test("preview: aguenta max 0", () => {
  assert.match(desenharPreview(configExemplo({ min: 0, max: 0 }), new Date(), false), /^0 commits/m);
});

test("status: antes e depois do run, folga e agendamento", async (t) => {
  const m = montar(t, {});
  criarRepo(m.repo);
  const config = configExemplo({ repo: m.repo, folga: 0, min: 4, max: 4 });
  salvarConfig(m.pasta, config);
  const plano = gerarPlano(config, "2027-01-10");
  const agora = plano[1]!.horario;
  const ver = (c = config, agendado = false) => descreverStatus(c, { agora, agendado, log: "/log" });
  const hora = isoLocal(plano[2]!.horario, config.fuso).slice(11, 16);

  assert.match(ver(), /0 de 4 commits feitos/);
  assert.match(ver(), /2 commits já deveriam ter saído\. Rode/);
  assert.match(ver(), /inativo/);
  run(m.pasta, { agora, dizer: () => {} });
  assert.match(ver(config, true), /2 de 4 commits feitos/);
  assert.match(ver(config, true), /ativo, a cada 30/);
  assert.ok(ver().includes(`hoje às ${hora}, "${plano[2]!.mensagem}"`));
  assert.doesNotMatch(ver(), /deveriam/);
  assert.match(ver({ ...config, folga: 100 }), /nenhum previsto/);
  criarRepo(join(m.raiz, "vazio"));
  assert.match(ver({ ...config, folga: 100, repo: join(m.raiz, "vazio") }), /folga, nenhum commit/);
});
