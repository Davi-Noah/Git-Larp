import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { ErroLarp } from "../nucleo/erros.js";
import { escaparXml, executar, INTERVALO_MIN, type Agendador, type Tarefa } from "./comum.js";

const NOME = "com.github-larp.run";

const arquivo = () => join(homedir(), "Library", "LaunchAgents", `${NOME}.plist`);
const dominio = () => `gui/${process.getuid!()}`;
const carregado = () => executar("launchctl", ["print", `${dominio()}/${NOME}`]).ok;

export const agendadorMac: Agendador = {
  ativo: carregado,

  instalar(tarefa) {
    descarregar();
    mkdirSync(dirname(arquivo()), { recursive: true });
    writeFileSync(arquivo(), plist(tarefa));
    const r = executar("launchctl", ["bootstrap", dominio(), arquivo()]);
    if (!r.ok) throw new ErroLarp(`O launchd recusou o agendamento: ${r.erro}`);
  },

  remover() {
    const existia = carregado() || existsSync(arquivo());
    descarregar();
    rmSync(arquivo(), { force: true });
    return existia;
  },
};

function descarregar(): void {
  if (!carregado()) return;
  const r = executar("launchctl", ["bootout", `${dominio()}/${NOME}`]);
  if (!r.ok) throw new ErroLarp(`Não consegui remover o agendamento do launchd: ${r.erro}`);
}

export function plist({ node, cli, log, path }: Tarefa): string {
  const texto = (valor: string) => `<string>${escaparXml(valor)}</string>`;
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  ${texto(NOME)}
  <key>ProgramArguments</key>
  <array>
    ${[node, cli, "run", "--agendado"].map(texto).join("\n    ")}
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    ${texto(path)}
  </dict>
  <key>StartInterval</key>
  <integer>${INTERVALO_MIN * 60}</integer>
  <key>StandardOutPath</key>
  ${texto(log)}
  <key>StandardErrorPath</key>
  ${texto(log)}
</dict>
</plist>
`;
}
