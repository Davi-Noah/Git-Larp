const DIA_MS = 24 * 60 * 60 * 1000;

const formatadores = new Map<string, Intl.DateTimeFormat>();

function formatador(fuso: string): Intl.DateTimeFormat {
  let f = formatadores.get(fuso);
  if (!f) {
    f = new Intl.DateTimeFormat("en-US", {
      timeZone: fuso,
      calendar: "gregory",
      numberingSystem: "latn",
      hourCycle: "h23",
      year: "numeric",
      month: "numeric",
      day: "numeric",
      hour: "numeric",
      minute: "numeric",
      second: "numeric",
    });
    formatadores.set(fuso, f);
  }
  return f;
}

export function fusoValido(fuso: string): boolean {
  try {
    formatador(fuso);
    return true;
  } catch {
    return false;
  }
}

/** Aceita só datas "YYYY-MM-DD" que existem no calendário. */
export function dataValida(data: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(data)) return false;
  const d = new Date(`${data}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().startsWith(data);
}

/** O que o relógio de parede do fuso marca no instante, codificado como se fosse UTC. */
function relogioLocal(instante: number, fuso: string): number {
  const p: Record<string, number> = {};
  for (const { type, value } of formatador(fuso).formatToParts(instante)) {
    p[type] = Number(value);
  }
  return Date.UTC(p.year!, p.month! - 1, p.day!, p.hour!, p.minute!, p.second!);
}

/**
 * Converte data + segundo do dia, no relógio do fuso, em um instante.
 * No horário de verão, uma hora repetida vira a primeira ocorrência e uma hora
 * que não existe naquele dia vira `null`.
 */
export function instanteLocal(data: string, segundoDoDia: number, fuso: string): Date | null {
  const local = Date.parse(`${data}T00:00:00Z`) + segundoDoDia * 1000;
  const candidatos = [local - DIA_MS, local + DIA_MS]
    .map((perto) => local - (relogioLocal(perto, fuso) - perto))
    .filter((instante) => relogioLocal(instante, fuso) === local);
  return candidatos.length > 0 ? new Date(Math.min(...candidatos)) : null;
}

/** Instante em ISO 8601 com o deslocamento do fuso, como "2027-01-01T10:00:00-03:00". */
export function isoLocal(instante: Date, fuso: string): string {
  const segundos = Math.floor(instante.getTime() / 1000) * 1000;
  const local = relogioLocal(segundos, fuso);
  const minutos = Math.round((local - segundos) / 60_000);
  const doisDigitos = (n: number) => String(n).padStart(2, "0");
  const absoluto = Math.abs(minutos);
  return (
    new Date(local).toISOString().slice(0, 19) +
    (minutos < 0 ? "-" : "+") +
    `${doisDigitos(Math.floor(absoluto / 60))}:${doisDigitos(absoluto % 60)}`
  );
}

/** Data "YYYY-MM-DD" que o calendário do fuso marca no instante. */
export function dataLocal(instante: Date, fuso: string): string {
  return isoLocal(instante, fuso).slice(0, 10);
}

export function somarDias(data: string, dias: number): string {
  return new Date(Date.parse(`${data}T00:00:00Z`) + dias * DIA_MS).toISOString().slice(0, 10);
}
