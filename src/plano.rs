use std::collections::BTreeSet;

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use sha2::{Digest, Sha256};

use crate::config::Config;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// "AAAA-MM-DD#n", com n a partir de 1, em ordem de horário.
    pub id: String,
    pub horario: Timestamp,
    pub mensagem: &'static str,
}

/// Plano de um dia no fuso da config. A mesma config e a mesma data geram sempre
/// o mesmo plano.
///
/// A ordem dos sorteios faz parte do contrato: mudá-la muda os planos de quem já
/// usa o app. Um fuso desconhecido resulta em um plano vazio.
pub fn gerar_plano(config: &Config, data: Date) -> Vec<Item> {
    // Antes de qualquer sorteio: bloquear um dia não muda o plano dos outros.
    if config.bloqueia(data) {
        return Vec::new();
    }
    let Ok(fuso) = TimeZone::get(&config.fuso) else {
        return Vec::new();
    };
    let mut sorteio = Sorteio::novo(&format!("{}|{data}", config.seed));

    if sorteio.fracao() * 100.0 < f64::from(config.folga) {
        return Vec::new();
    }
    let quantidade = sorteio.entre(config.min, config.max);
    let horarios = sortear_horarios(config, data, &fuso, quantidade, &mut sorteio);

    let mut mensagens = config.persona.mensagens();
    horarios
        .into_iter()
        .enumerate()
        .map(|(i, horario)| Item {
            id: format!("{data}#{}", i + 1),
            horario,
            mensagem: mensagens.remove(sorteio.entre(0, mensagens.len() as u32 - 1) as usize),
        })
        .collect()
}

/// Segundos distintos dentro de [início, fim), em ordem. A menor janela tem 60
/// segundos e o máximo é de 30 commits, então sempre cabem todos.
fn sortear_horarios(
    config: &Config,
    data: Date,
    fuso: &TimeZone,
    quantidade: u32,
    sorteio: &mut Sorteio,
) -> Vec<Timestamp> {
    let (inicio, fim) = (config.inicio * 60, config.fim * 60);
    if inicio >= fim {
        return Vec::new();
    }
    let quantidade = quantidade.min(fim - inicio) as usize;
    let mut segundos = BTreeSet::new();
    while segundos.len() < quantidade {
        segundos.insert(sorteio.entre(inicio, fim - 1));
    }
    segundos.into_iter().filter_map(|s| instante(data, s, fuso)).collect()
}

/// No horário de verão, uma hora repetida vira a primeira ocorrência e uma hora
/// que não existe naquele dia vira `None`.
fn instante(data: Date, segundo_do_dia: u32, fuso: &TimeZone) -> Option<Timestamp> {
    let s = segundo_do_dia;
    let local = data.at((s / 3600) as i8, (s / 60 % 60) as i8, (s % 60) as i8, 0);
    let ambiguo = fuso.to_ambiguous_timestamp(local);
    if matches!(ambiguo.offset(), jiff::tz::AmbiguousOffset::Gap { .. }) {
        return None;
    }
    ambiguo.earlier().ok()
}

/// Gerador determinístico (sfc32) semeado pelo SHA-256 de um texto.
struct Sorteio([u32; 4]);

impl Sorteio {
    fn novo(texto: &str) -> Self {
        let hash = Sha256::digest(texto.as_bytes());
        Self(std::array::from_fn(|i| u32::from_le_bytes(std::array::from_fn(|j| hash[i * 4 + j]))))
    }

    /// Número em [0, 1).
    fn fracao(&mut self) -> f64 {
        let [a, b, c, d] = self.0;
        let t = a.wrapping_add(b).wrapping_add(d);
        self.0 = [
            b ^ (b >> 9),
            c.wrapping_add(c << 3),
            c.rotate_left(21).wrapping_add(t),
            d.wrapping_add(1),
        ];
        f64::from(t) / 4_294_967_296.0
    }

    /// Inteiro em [min, max], com os dois extremos incluídos.
    fn entre(&mut self, min: u32, max: u32) -> u32 {
        let faixa = max.saturating_sub(min) + 1;
        min + (self.fracao() * f64::from(faixa)) as u32
    }
}
