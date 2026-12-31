import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";
import { fileURLToPath } from "node:url";
import { linhaCrontab } from "../src/agendador/linux.js";
import { plist } from "../src/agendador/mac.js";
import { xmlTarefa } from "../src/agendador/windows.js";
import { temporario } from "../src/comandos/install.js";
import { isoLocal } from "../src/nucleo/tempo.js";
import { salvarConfig } from "../src/nucleo/config.js";
import { configExemplo, isolarGit } from "./apoio.js";

isolarGit();

const CLI = fileURLToPath(new URL("../src/cli.js", import.meta.url));
const soLinux = { skip: process.platform !== "linux" && "só no Linux" };

/** Guarda o crontab em um arquivo. Nunca chama o crontab de verdade. */
const CRONTAB_FALSO = `#!/bin/sh
arquivo="$CRONTAB_ARQUIVO"
if [ -n "$CRONTAB_FALHA" ]; then echo "permission denied" >&2; exit 1; fi
case "$1" in
  -l) if [ -f "$arquivo" ]; then cat "$arquivo"; else echo "no crontab for fulano" >&2; exit 1; fi ;;
  -r) rm "$arquivo" ;;
  -) cat > "$arquivo" ;;
esac
`;

function montar(t: TestContext) {
  // Aspas, espaço, acento e % no caminho: tudo o que costuma quebrar um crontab.
  const raiz = mkdtempSync(join(tmpdir(), "larp d'água 100%-"));
  t.after(() => rmSync(raiz, { recursive: true, force: true }));
  const bin = join(raiz, "bin");
  mkdirSync(bin);
  writeFileSync(join(bin, "crontab"), CRONTAB_FALSO, { mode: 0o755 });
  const repo = join(raiz, "repo");
  const bare = join(raiz, "remoto.git");
  execFileSync("git", ["init", "-q", repo]);
  execFileSync("git", ["init", "-q", "--bare", bare]);
  execFileSync("git", ["-C", repo, "remote", "add", "origin", bare]);
  execFileSync("git", ["-C", repo, "config", "user.name", "Fulano"]);
  const pasta = join(raiz, ".config", "github-larp");
  const ontem = isoLocal(new Date(Date.now() - 48 * 3600_000), "America/Fortaleza");
  salvarConfig(pasta, configExemplo({ repo, folga: 0, min: 5, max: 5, criadoEm: ontem }));
  const crontab = join(raiz, "crontab.txt");
  const env = { ...process.env, HOME: raiz, PATH: `${bin}:${process.env.PATH}`, CRONTAB_ARQUIVO: crontab };
  return {
    raiz, repo, bare, pasta, crontab,
    larp: (args: string[], extra: Record<string, string> = {}) =>
      spawnSync(process.execPath, [CLI, ...args], { encoding: "utf8", env: { ...env, ...extra } }),
  };
}

test("install e uninstall mexem só na entrada do larp", soLinux, (t) => {
  const m = montar(t);
  const original = "# backup\nMAILTO=x@y\n\n0 3 * * * /usr/bin/backup # github-larp-outro\n";
  writeFileSync(m.crontab, original);
  assert.match(m.larp(["status"]).stdout, /inativo/);

  const r = m.larp(["install"]);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /tudo certo/);
  m.larp(["install"]);
  const depois = readFileSync(m.crontab, "utf8");
  assert.ok(depois.startsWith(original));
  assert.equal(depois.match(/run --agendado/g)!.length, 1);
  assert.match(m.larp(["status"]).stdout, /ativo, a cada 30/);

  assert.match(m.larp(["uninstall"]).stdout, /removido/);
  assert.equal(readFileSync(m.crontab, "utf8"), original);
  assert.match(m.larp(["uninstall"]).stdout, /nada agendado/);
});

test("sem crontab anterior, install cria e uninstall apaga", soLinux, (t) => {
  const m = montar(t);
  assert.equal(m.larp(["install"]).status, 0);
  assert.ok(existsSync(m.crontab));
  m.larp(["uninstall"]);
  assert.equal(existsSync(m.crontab), false);
});

test("se não der para ler o crontab, não grava por cima", soLinux, (t) => {
  const m = montar(t);
  writeFileSync(m.crontab, "importante\n");
  const r = m.larp(["install"], { CRONTAB_FALHA: "1" });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Não consegui ler o crontab/);
  assert.equal(readFileSync(m.crontab, "utf8"), "importante\n");
});

test("a linha do crontab roda no ambiente mínimo do cron, commita, dá push e registra no log", soLinux, (t) => {
  const m = montar(t);
  m.larp(["install"]);
  const linha = readFileSync(m.crontab, "utf8").trim();
  assert.ok(linha.startsWith("*/30 * * * * "));
  // O cron troca \% por % antes de entregar o comando ao sh.
  const comando = linha.replace("*/30 * * * * ", "").replaceAll("\\%", "%");
  const r = spawnSync("/bin/sh", ["-c", comando], {
    encoding: "utf8",
    env: { HOME: m.raiz, PATH: "/usr/bin:/bin", SHELL: "/bin/sh" },
  });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout + r.stderr, "");
  assert.match(readFileSync(join(m.pasta, "larp.log"), "utf8"), /commits novos\. Push feito/);
  const n = execFileSync("git", ["-C", m.bare, "rev-list", "--count", "--all"], { encoding: "utf8" });
  assert.ok(Number(n) >= 5);
});

test("falha no run agendado vai para o log", soLinux, (t) => {
  const m = montar(t);
  rmSync(m.bare, { recursive: true });
  assert.equal(m.larp(["run", "--agendado"]).status, 1);
  assert.match(readFileSync(join(m.pasta, "larp.log"), "utf8"), /ERRO: .*próxima execução/);
});

test("install agenda, mas avisa se o push sem interação falha", soLinux, (t) => {
  const m = montar(t);
  rmSync(m.bare, { recursive: true });
  const r = m.larp(["install"]);
  assert.equal(r.status, 0);
  assert.match(r.stdout, /não vai conseguir dar push/);
  assert.ok(existsSync(m.crontab));
});

test("em repo sem commits, testa o push e não só a leitura", soLinux, (t) => {
  const m = montar(t);
  execFileSync("git", ["-C", m.repo, "config", "remote.origin.pushurl", join(m.raiz, "sem-acesso")]);
  assert.match(m.larp(["install"]).stdout, /não vai conseguir dar push/);
});

test("o teste de acesso não cria branch no remoto", soLinux, (t) => {
  const m = montar(t);
  m.larp(["run"]);
  assert.match(m.larp(["install"]).stdout, /tudo certo/);
  const refs = execFileSync("git", ["-C", m.bare, "for-each-ref", "--format=%(refname)"], { encoding: "utf8" });
  assert.equal(refs.trim().split("\n").length, 1);
});

test("reconhece caches temporários do npx, pnpm e bun", () => {
  for (const cli of [
    "/home/a/.npm/_npx/ab12/node_modules/github-larp/dist/src/cli.js",
    "C:\\Users\\a\\AppData\\Local\\npm-cache\\_npx\\ab\\node_modules\\github-larp\\dist\\src\\cli.js",
    "/home/a/.cache/pnpm/dlx/ab/node_modules/github-larp/dist/src/cli.js",
    "/tmp/bunx-1000-github-larp@latest/node_modules/github-larp/dist/src/cli.js",
  ]) assert.ok(temporario(cli), cli);
  assert.equal(temporario("/usr/local/lib/node_modules/github-larp/dist/src/cli.js"), false);
});

const TAREFA = { node: "/n & m/node", cli: "/a <b>/cli.js", log: "/c/larp.log", path: "/usr/bin:/bin" };

test("crontab: recusa quebra de linha no caminho", () => {
  assert.throws(() => linhaCrontab({ ...TAREFA, cli: "/a\n* * * * * x" }), /quebra de linha/);
});

test("macOS e Windows: escapam os caminhos no XML", () => {
  assert.match(plist(TAREFA), /<string>\/n &amp; m\/node<\/string>\n +<string>\/a &lt;b&gt;\/cli\.js<\/string>/);
  assert.match(plist(TAREFA), /<integer>1800<\/integer>/);
  assert.match(xmlTarefa(TAREFA), /--headless &quot;\/n &amp; m\/node&quot; &quot;\/a &lt;b&gt;\/cli\.js&quot; run --agendado</);
  assert.match(xmlTarefa(TAREFA), /<Interval>PT30M</);
});
