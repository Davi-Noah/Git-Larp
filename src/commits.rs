use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use crate::{
    config::Config,
    git::{Erro, Feitos, NovoCommit, Repo},
    plano::{Item, gerar_plano},
};

#[derive(Debug, Default, PartialEq)]
pub struct Resultado {
    pub novos: Vec<Item>,
    pub enviou: bool,
    /// Os commits foram feitos, mas não deu para falar com o remoto.
    pub sem_rede: Option<String>,
}

/// Faz os commits que já deveriam ter saído e dá um push só no final.
pub fn executar(config: &Config, agora: Timestamp) -> Result<Resultado, String> {
    let repo = Repo::abrir(&config.repo)?;
    repo.exigir_livre()?;
    let destino = repo.destino()?;
    let mut resultado = Resultado::default();

    // Nada a fazer: nem toca na rede.
    let parado = match &destino {
        Some(destino) => !repo.tem_para_enviar(destino)?,
        None => true,
    };
    if parado && pendentes(config, &repo.feitos()?, agora).is_empty() {
        return Ok(resultado);
    }

    // Sem rede, os commits do dia ainda saem e ficam guardados até a próxima vez.
    if let Some(destino) = &destino {
        match repo.buscar(destino) {
            Ok(()) => repo.sincronizar(destino, &config.email)?,
            Err(Erro(e)) => resultado.sem_rede = Some(e),
        }
    }

    let fuso = TimeZone::get(&config.fuso).map_err(|e| e.to_string())?;
    for item in pendentes(config, &repo.feitos()?, agora) {
        let local = item.horario.to_zoned_datetime(fuso.clone());
        repo.commitar(&NovoCommit {
            id: &item.id,
            mensagem: item.mensagem,
            data: &local.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
            email: &config.email,
        })?;
        resultado.novos.push(item);
    }

    if let Some(destino) = &destino
        && resultado.sem_rede.is_none()
        && repo.tem_para_enviar(destino)?
    {
        match repo.enviar(destino) {
            Ok(()) => resultado.enviou = true,
            Err(Erro(e)) => resultado.sem_rede = Some(e),
        }
    }
    Ok(resultado)
}

/// Itens de ontem e de hoje, entre `criado_em` e agora, que ainda não viraram commit.
pub fn pendentes(config: &Config, feitos: &Feitos, agora: Timestamp) -> Vec<Item> {
    let hoje = dia_local(config, agora);
    [hoje - 1.day(), hoje]
        .into_iter()
        .flat_map(|dia| gerar_plano(config, dia))
        .filter(|i| {
            i.horario >= config.criado_em
                && i.horario <= agora
                && !feitos.contains(&(i.id.clone(), i.horario.as_second()))
        })
        .collect()
}

/// O primeiro commit depois de `agora`, procurando em até um ano.
pub fn proximo(config: &Config, agora: Timestamp) -> Option<Item> {
    let hoje = dia_local(config, agora);
    (0..=366)
        .flat_map(|n| gerar_plano(config, hoje + n.days()))
        .find(|i| i.horario > agora && i.horario >= config.criado_em)
}

pub fn dia_local(config: &Config, agora: Timestamp) -> Date {
    let fuso = TimeZone::get(&config.fuso).unwrap_or(TimeZone::UTC);
    agora.to_zoned_datetime(fuso).date()
}
