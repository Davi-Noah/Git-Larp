use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Persona {
    Estagiario,
    Senior,
    DevIa,
    SextaFeira,
}

impl Persona {
    pub const TODAS: [Self; 4] = [Self::Estagiario, Self::Senior, Self::DevIa, Self::SextaFeira];

    /// Completa "Fingir que sou".
    pub fn nome(self) -> &'static str {
        match self {
            Self::Estagiario => "Estagiário",
            Self::Senior => "Sênior",
            Self::DevIa => "Dev com IA",
            Self::SextaFeira => "Dev na sexta-feira",
        }
    }

    /// Uma das mensagens, curta o bastante para a tela de escolha.
    pub fn exemplo(self) -> &'static str {
        match self {
            Self::Estagiario => "agora vai",
            Self::Senior => "depende",
            Self::DevIa => "a IA disse que funciona",
            Self::SextaFeira => "segunda eu vejo",
        }
    }

    /// Uma mensagem por linha, em `personas/`.
    pub fn mensagens(self) -> Vec<&'static str> {
        let texto = match self {
            Self::Estagiario => include_str!("../personas/estagiario.txt"),
            Self::Senior => include_str!("../personas/senior.txt"),
            Self::DevIa => include_str!("../personas/dev-ia.txt"),
            Self::SextaFeira => include_str!("../personas/sexta-feira.txt"),
        };
        texto.lines().filter(|linha| !linha.is_empty()).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn toda_persona_tem_40_mensagens_distintas_e_curtas() {
        for persona in Persona::TODAS {
            let lista = persona.mensagens();
            assert!(lista.len() >= 40, "{persona:?}: {}", lista.len());
            assert!(lista.contains(&persona.exemplo()), "{persona:?}");
            assert_eq!(lista.iter().collect::<HashSet<_>>().len(), lista.len(), "{persona:?}");
            for m in lista {
                assert!(m == m.trim() && m.chars().count() <= 72, "{m}");
            }
        }
    }
}
