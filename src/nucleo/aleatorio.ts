import { createHash } from "node:crypto";

/** Devolve um número em [0, 1). */
export type Aleatorio = () => number;

/** Gerador determinístico (sfc32) semeado pelo SHA-256 do texto. */
export function criarAleatorio(texto: string): Aleatorio {
  const hash = createHash("sha256").update(texto).digest();
  let a = hash.readInt32LE(0);
  let b = hash.readInt32LE(4);
  let c = hash.readInt32LE(8);
  let d = hash.readInt32LE(12);

  return () => {
    const t = (((a + b) | 0) + d) | 0;
    d = (d + 1) | 0;
    a = b ^ (b >>> 9);
    b = (c + (c << 3)) | 0;
    c = (c << 21) | (c >>> 11);
    c = (c + t) | 0;
    return (t >>> 0) / 2 ** 32;
  };
}

/** Inteiro em [min, max], com os dois extremos incluídos. */
export function inteiroEntre(aleatorio: Aleatorio, min: number, max: number): number {
  return min + Math.floor(aleatorio() * (max - min + 1));
}
