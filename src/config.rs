use std::{collections::BTreeSet, fs, io::ErrorKind};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::{
    caminhos::{self, Caminhos},
    persona::Persona,
};

pub const MAX_COMMITS_POR_DIA: u32 = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub repo: String,
    pub email: String,
    pub min: u32,
    pub max: u32,
    /// Início da janela, em minutos desde a meia-noite, inclusivo.
    #[serde(with = "hora")]
    pub inicio: u32,
    /// Fim da janela, em minutos desde a meia-noite, exclusivo.
    #[serde(with = "hora")]
    pub fim: u32,
    /// Chance, em %, de um dia não ter nenhum commit.
    pub folga: u32,
    /// Dias da semana sem commit, de 0 (domingo) a 6 (sábado).
    #[serde(default)]
    pub semana_bloqueada: BTreeSet<i8>,
    /// Dias específicos sem commit, como feriados e férias.
    #[serde(default)]
    pub datas_bloqueadas: BTreeSet<Date>,
    pub fuso: String,
    pub persona: Persona,
    pub seed: String,
    /// Nada é commitado com horário anterior a este.
    pub criado_em: Timestamp,
    #[serde(default)]
    pub pausado: bool,
}

impl Config {
    /// Config inicial, sem repo nem email, com o fuso do sistema.
    pub fn nova(agora: Timestamp) -> Self {
        Self {
            repo: String::new(),
            email: String::new(),
            min: 1,
            max: 8,
            inicio: 9 * 60,
            fim: 23 * 60,
            folga: 15,
            semana_bloqueada: BTreeSet::new(),
            datas_bloqueadas: BTreeSet::new(),
            fuso: TimeZone::system().iana_name().unwrap_or("UTC").to_owned(),
            persona: Persona::Estagiario,
            seed: nova_seed(),
            criado_em: agora,
            pausado: false,
        }
    }

    /// `None` se ainda não existe config.
    pub fn ler(caminhos: &Caminhos) -> Result<Option<Self>, String> {
        let arquivo = caminhos.config();
        let texto = match fs::read_to_string(&arquivo) {
            Ok(texto) => texto,
            Err(erro) if erro.kind() == ErrorKind::NotFound => return Ok(None),
            Err(erro) => return Err(format!("Não consegui ler {}: {erro}", arquivo.display())),
        };
        let config: Self = serde_json::from_str(&texto)
            .map_err(|erro| format!("Há um problema em {}: {erro}", arquivo.display()))?;
        config.validar()?;
        Ok(Some(config))
    }

    pub fn salvar(&self, caminhos: &Caminhos) -> Result<(), String> {
        self.validar()?;
        let texto = serde_json::to_string_pretty(self).map_err(|e| e.to_string())? + "\n";
        caminhos::gravar(&caminhos.config(), &texto)
    }

    /// Ao continuar, o que ficou para trás durante a pausa não é recuperado.
    pub fn pausar(&mut self, pausado: bool, agora: Timestamp) {
        if self.pausado && !pausado {
            self.criado_em = agora;
        }
        self.pausado = pausado;
    }

    /// Para configs editadas à mão. A janela não deixa chegar em valores inválidos.
    pub fn validar(&self) -> Result<(), String> {
        let erro = if self.min > self.max || self.max > MAX_COMMITS_POR_DIA {
            format!("os commits por dia vão de 0 a {MAX_COMMITS_POR_DIA}, com min até max")
        } else if self.inicio >= self.fim {
            "o início do horário precisa ser antes do fim".into()
        } else if self.folga > 100 {
            "a folga vai de 0 a 100".into()
        } else if TimeZone::get(&self.fuso).is_err() {
            format!("o fuso \"{}\" não existe", self.fuso)
        } else if !email_valido(&self.email) {
            "o email não parece válido".into()
        } else {
            return Ok(());
        };
        Err(format!("Configuração inválida: {erro}."))
    }

    pub fn bloqueia(&self, dia: Date) -> bool {
        self.bloqueia_semana(dia) || self.datas_bloqueadas.contains(&dia)
    }

    pub fn bloqueia_semana(&self, dia: Date) -> bool {
        self.semana_bloqueada.contains(&dia.weekday().to_sunday_zero_offset())
    }
}

pub fn email_valido(email: &str) -> bool {
    let proibido = |c: char| c.is_whitespace() || matches!(c, '<' | '>');
    match email.split_once('@') {
        Some((nome, dominio)) => {
            !nome.is_empty()
                && !dominio.is_empty()
                && !dominio.contains('@')
                && !email.contains(proibido)
        }
        None => false,
    }
}

pub fn nova_seed() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("o sistema não forneceu números aleatórios");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Minutos desde a meia-noite, gravados como "HH:MM".
pub mod hora {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn texto(minutos: u32) -> String {
        format!("{:02}:{:02}", minutos / 60, minutos % 60)
    }

    pub fn ler(texto: &str) -> Option<u32> {
        let (h, m) = texto.split_once(':')?;
        let numero = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse().ok())?;
        let (h, m): (u32, u32) = (numero(h)?, numero(m)?);
        (h < 24 && m < 60).then_some(h * 60 + m)
    }

    pub fn serialize<S: Serializer>(minutos: &u32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&texto(*minutos))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
        let texto = String::deserialize(d)?;
        ler(&texto).ok_or_else(|| D::Error::custom("use o formato \"HH:MM\""))
    }
}
