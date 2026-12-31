//! O gabarito foi gerado pela primeira versão do projeto, em TypeScript. Se este
//! teste falhar, os planos de quem já usa o app mudaram.

use git_larp::{config::Config, datas, plano::gerar_plano};
use jiff::civil::{Weekday, date};
use serde::Deserialize;

#[derive(Deserialize)]
struct Caso {
    config: Config,
    dias: Vec<Dia>,
}

#[derive(Deserialize)]
struct Dia {
    data: jiff::civil::Date,
    plano: Vec<(String, i64, String)>,
}

fn casos() -> Vec<Caso> {
    serde_json::from_str(include_str!("gabarito.json")).unwrap()
}

#[test]
fn planos_iguais_ao_gabarito() {
    for Caso { config, dias } in casos() {
        for Dia { data, plano } in dias {
            let obtido: Vec<_> = gerar_plano(&config, data)
                .into_iter()
                .map(|i| (i.id, i.horario.as_second(), i.mensagem.to_owned()))
                .collect();
            assert_eq!(obtido, plano, "{data} em {}", config.fuso);
        }
    }
}

#[test]
fn config_vai_e_volta_no_json() {
    for Caso { config, .. } in casos() {
        let json = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), config);
    }
}

#[test]
fn bloquear_um_dia_esvazia_so_ele() {
    let Caso { mut config, .. } = casos().remove(0);
    config.folga = 0;
    let inicio = date(2027, 1, 1);
    let ano: Vec<_> = datas::dias_entre(inicio, date(2027, 12, 31)).collect();
    let antes: Vec<_> = ano.iter().map(|d| gerar_plano(&config, *d)).collect();
    config.datas_bloqueadas.insert(date(2027, 12, 25));
    config.semana_bloqueada.insert(6);
    for (dia, antes) in ano.into_iter().zip(antes) {
        let depois = gerar_plano(&config, dia);
        if dia == date(2027, 12, 25) || dia.weekday() == Weekday::Saturday {
            assert!(depois.is_empty(), "{dia}");
        } else {
            assert_eq!(depois, antes, "{dia}");
        }
    }
}

#[test]
fn config_sem_os_campos_de_bloqueio_continua_valendo() {
    let Caso { config, .. } = casos().remove(0);
    assert!(config.semana_bloqueada.is_empty() && config.datas_bloqueadas.is_empty());
}
