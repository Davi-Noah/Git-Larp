import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ErroLarp } from "../nucleo/erros.js";
import { escaparXml, executar, INTERVALO_MIN, type Agendador, type Tarefa } from "./comum.js";

const NOME = "github-larp";

const ativo = () => executar("schtasks", ["/Query", "/TN", NOME]).ok;

export const agendadorWindows: Agendador = {
  ativo,

  instalar(tarefa) {
    const pasta = mkdtempSync(join(tmpdir(), "github-larp-"));
    try {
      const arquivo = join(pasta, "tarefa.xml");
      // O schtasks só aceita o XML em UTF-16 com BOM.
      writeFileSync(arquivo, `\ufeff${xmlTarefa(tarefa)}`, "utf16le");
      const r = executar("schtasks", ["/Create", "/TN", NOME, "/XML", arquivo, "/F"]);
      if (!r.ok) throw new ErroLarp(`O Agendador de Tarefas recusou o agendamento: ${r.erro}`);
    } finally {
      rmSync(pasta, { recursive: true, force: true });
    }
  },

  remover() {
    if (!ativo()) return false;
    const r = executar("schtasks", ["/Delete", "/TN", NOME, "/F"]);
    if (!r.ok) throw new ErroLarp(`Não consegui remover a tarefa agendada: ${r.erro}`);
    return true;
  },
};

/**
 * O XML existe porque a linha de comando do schtasks não permite rodar na
 * bateria. O conhost com --headless evita uma janela piscando a cada execução.
 * O PATH não entra aqui: no Windows, a tarefa já recebe o da pessoa.
 */
export function xmlTarefa({ node, cli }: Tarefa): string {
  return `<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <TimeTrigger>
      <Repetition>
        <Interval>PT${INTERVALO_MIN}M</Interval>
      </Repetition>
      <StartBoundary>2020-01-01T00:00:00</StartBoundary>
    </TimeTrigger>
  </Triggers>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT15M</ExecutionTimeLimit>
  </Settings>
  <Actions>
    <Exec>
      <Command>conhost.exe</Command>
      <Arguments>${escaparXml(`--headless "${node}" "${cli}" run --agendado`)}</Arguments>
    </Exec>
  </Actions>
</Task>
`;
}
