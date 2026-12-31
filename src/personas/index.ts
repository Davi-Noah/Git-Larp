import { devIa } from "./dev-ia.js";
import { estagiario } from "./estagiario.js";
import { senior } from "./senior.js";
import { sextaFeira } from "./sexta-feira.js";

export const personas = {
  estagiario,
  senior,
  "dev-ia": devIa,
  "sexta-feira": sextaFeira,
} satisfies Record<string, readonly string[]>;

export type Persona = keyof typeof personas;

export function ehPersona(valor: unknown): valor is Persona {
  return typeof valor === "string" && Object.hasOwn(personas, valor);
}
