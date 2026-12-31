//! O processo que fica na bandeja e faz os commits.

mod motor;

#[cfg(target_os = "linux")]
#[path = "bandeja_linux.rs"]
mod bandeja;

#[cfg(not(target_os = "linux"))]
#[path = "bandeja_nativa.rs"]
mod bandeja;

#[cfg(target_os = "macos")]
mod reabrir_mac;

use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};

use jiff::Timestamp;

use crate::{
    caminhos::Caminhos,
    config::Config,
    sistema::{self, Trava},
};
pub use motor::{Motor, Resumo, quando_vem};

/// De quanto em quanto tempo olha o relógio e a config. Dormir direto até o próximo
/// commit não serve: o tempo em que o computador fica suspenso não conta.
const INTERVALO: Duration = Duration::from_secs(5);

pub enum Pedido {
    Pausar(bool),
    Sair,
}

pub fn rodar(caminhos: &Caminhos) -> Result<(), String> {
    let Some(trava) = esperar_a_trava(caminhos)? else {
        return Ok(());
    };
    let (envia, recebe) = mpsc::channel();
    let programa = {
        let caminhos = caminhos.clone();
        bandeja::acompanhar(&caminhos.clone(), envia, move |mostrar| {
            trabalhar(&caminhos, &recebe, mostrar)
        })?
    };
    drop(trava);
    match programa {
        Some(programa) => sistema::abrir_fundo(&Caminhos { programa, ..caminhos.clone() }),
        None => Ok(()),
    }
}

/// Só volta quando a pessoa sai, ou com o caminho do app que deve ficar no lugar deste.
fn trabalhar(
    caminhos: &Caminhos,
    pedidos: &Receiver<Pedido>,
    mostrar: &dyn Fn(Resumo),
) -> Option<PathBuf> {
    let mut motor = Motor::novo(caminhos.clone());
    loop {
        if let Some(programa) = sistema::receber_troca(caminhos) {
            return Some(programa);
        }
        motor.passo(Timestamp::now());
        mostrar(motor.resumo(Timestamp::now()));
        match pedidos.recv_timeout(INTERVALO) {
            Ok(Pedido::Sair) => return None,
            Ok(Pedido::Pausar(pausado)) => {
                if let Err(erro) = pausar(caminhos, pausado) {
                    sistema::registrar(caminhos, &format!("ERRO: {erro}"));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // Sem bandeja, ninguém manda pedidos.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(INTERVALO),
        }
    }
}

pub fn pausar(caminhos: &Caminhos, pausado: bool) -> Result<(), String> {
    if let Some(mut config) = Config::ler(caminhos)? {
        config.pausar(pausado, Timestamp::now());
        config.salvar(caminhos)?;
    }
    Ok(())
}

/// A janela segura a trava por um instante para saber se há alguém aqui. Por isso
/// vale insistir antes de concluir que já existe outro em andamento.
fn esperar_a_trava(caminhos: &Caminhos) -> Result<Option<Trava>, String> {
    for _ in 0..10 {
        if let Some(trava) = Trava::do_fundo(caminhos)? {
            return Ok(Some(trava));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(None)
}
