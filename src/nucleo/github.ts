export interface InfoGitHub {
  /** O GitHub não conta commits em forks. */
  fork: boolean;
  /** Privado ou inexistente: sem login, o GitHub responde igual nos dois casos. */
  privado: boolean;
}

/** "dono/repo" se a URL for do GitHub. Aceita aliases de SSH, como "github.com-pessoal". */
export function repoDoGitHub(url: string): string | null {
  const m = /(?:^|[/@.])github\.com[^:/]*(?::\d+\/|[:/])([^/\s]+\/[^/\s]+?)(?:\.git)?\/?$/i.exec(url);
  return m?.[1] ?? null;
}

/** Consulta a API pública, sem token. Devolve `null` se não der para saber. */
export async function consultarGitHub(repo: string): Promise<InfoGitHub | null> {
  try {
    const r = await fetch(`https://api.github.com/repos/${repo}`, {
      headers: { Accept: "application/vnd.github+json", "User-Agent": "github-larp" },
      signal: AbortSignal.timeout(5000),
    });
    if (r.status === 404) return { fork: false, privado: true };
    if (!r.ok) return null;
    const corpo = (await r.json()) as { fork?: boolean; private?: boolean };
    return { fork: corpo.fork === true, privado: corpo.private === true };
  } catch {
    return null;
  }
}
