import type { Config } from "../nucleo/config.js";
import { gerarPlano } from "../nucleo/plano.js";
import { dataLocal, somarDias } from "../nucleo/tempo.js";

const SEMANAS = 16;
const MESES = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
const DIAS = ["dom", "", "ter", "", "qui", "", "sáb"];
/** Tons do gráfico do GitHub no tema escuro, do vazio ao mais cheio. */
const TONS = ["48;5;237", "48;2;14;68;41", "48;2;0;109;50", "48;2;38;166;65", "48;2;57;211;83"];
const SEM_COR = ["··", "░░", "▒▒", "▓▓", "██"];

/** Gráfico das próximas semanas, a partir de hoje, com uma coluna por semana. */
export function desenharPreview(config: Config, agora: Date, cor: boolean): string {
  const hoje = dataLocal(agora, config.fuso);
  const criadoEm = new Date(config.criadoEm);
  const domingo = somarDias(hoje, -new Date(`${hoje}T00:00:00Z`).getUTCDay());
  const quadrado = (nivel: number) =>
    cor ? `\x1b[${TONS[nivel]}m  \x1b[0m` : SEM_COR[nivel]!;

  let total = 0;
  const linhas = DIAS.map((nome, dia) => {
    let linha = nome.padEnd(4);
    for (let semana = 0; semana < SEMANAS; semana++) {
      const data = somarDias(domingo, semana * 7 + dia);
      if (data < hoje) {
        linha += "   ";
        continue;
      }
      const n = gerarPlano(config, data).filter((i) => i.horario >= criadoEm).length;
      total += n;
      linha += `${quadrado(nivelDe(n, config.max))} `;
    }
    return linha.trimEnd();
  });

  return [
    cabecalhoMeses(domingo),
    ...linhas,
    "",
    `    menos ${[0, 1, 2, 3, 4].map(quadrado).join(" ")} mais`,
    "",
    `${total} commits nas próximas ${SEMANAS} semanas. Trabalho feito: nenhum.`,
  ].join("\n");
}

function nivelDe(commits: number, max: number): number {
  return commits === 0 ? 0 : Math.ceil((commits / max) * 4);
}

/** Nome do mês sobre a primeira semana que começa nele. */
function cabecalhoMeses(domingo: string): string {
  const mesDa = (semana: number) => MESES[Number(somarDias(domingo, semana * 7).slice(5, 7)) - 1]!;
  let linha = "";
  for (let semana = 0; semana < SEMANAS; semana++) {
    const mes = mesDa(semana);
    // Um mês que só aparece na primeira coluna não deixa espaço para o nome do seguinte.
    const novo = semana === 0 ? mes === mesDa(1) : mes !== mesDa(semana - 1);
    if (novo) linha = linha.padEnd(4 + semana * 3) + mes;
  }
  return linha;
}
