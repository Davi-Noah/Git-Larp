use jiff::{SignedDuration, Timestamp, tz::TimeZone};

use crate::{
    caminhos::Caminhos,
    commits::{dia_local, executar, proximo},
    config::Config,
    datas,
    sistema::{Estado, identidade, registrar},
};

const SEM_REDE: SignedDuration = SignedDuration::from_mins(2);
const COM_ERRO: SignedDuration = SignedDuration::from_mins(15);
const MAXIMO: SignedDuration = SignedDuration::from_hours(6);

/// Decide a hora de commitar. Não dorme nem usa a rede fora de `passo`.
pub struct Motor {
    caminhos: Caminhos,
    /// O resultado da última leitura, para perceber mudanças feitas na janela.
    lida: Option<Result<Option<Config>, String>>,
    proxima: Timestamp,
    estado: Estado,
}

/// O que a bandeja mostra.
#[derive(Clone, Debug, PartialEq)]
pub struct Resumo {
    pub texto: String,
    pub erro: bool,
    pub pausado: bool,
}

impl Motor {
    pub fn novo(caminhos: Caminhos) -> Self {
        let estado = Estado { de: Some(identidade(&caminhos)), ..Estado::ler(&caminhos) };
        if let Err(erro) = estado.salvar(&caminhos) {
            registrar(&caminhos, &format!("ERRO: {erro}"));
        }
        Self { caminhos, lida: None, proxima: Timestamp::MIN, estado }
    }

    fn config(&self) -> Option<&Config> {
        self.lida.as_ref()?.as_ref().ok()?.as_ref()
    }

    pub fn passo(&mut self, agora: Timestamp) {
        let lida = Config::ler(&self.caminhos);
        if self.lida.as_ref() != Some(&lida) {
            self.proxima = agora;
            if let Err(erro) = &lida {
                self.mudar_estado(Some(erro.clone()));
            }
            self.lida = Some(lida);
        }
        let Some(config) = self.config().filter(|c| !c.pausado) else {
            return;
        };
        // Se o relógio voltou muito, `proxima` ficou longe demais.
        if agora < self.proxima && self.proxima.duration_since(agora) <= MAXIMO {
            return;
        }

        let (erro, espera) = match executar(config, agora) {
            Ok(r) => {
                for item in &r.novos {
                    registrar(&self.caminhos, &format!("{} {}", item.id, item.mensagem));
                }
                if r.enviou {
                    registrar(&self.caminhos, "Push feito.");
                }
                let espera = if r.sem_rede.is_some() { SEM_REDE } else { MAXIMO };
                let erro = r.sem_rede.map(|e| {
                    format!("Não consegui dar push. Os commits estão salvos aqui e vão na próxima tentativa.\n{e}")
                });
                (erro, espera)
            }
            Err(erro) => (Some(erro), COM_ERRO),
        };
        let limite = agora + espera;
        self.proxima = proximo(config, agora).map_or(limite, |i| i.horario.min(limite));
        self.mudar_estado(erro);
    }

    /// Só registra quando muda, para uma queda de rede não encher o log.
    fn mudar_estado(&mut self, erro: Option<String>) {
        if self.estado.erro == erro {
            return;
        }
        match &erro {
            Some(erro) => registrar(&self.caminhos, &format!("ERRO: {erro}")),
            None => registrar(&self.caminhos, "Voltou ao normal."),
        }
        self.estado.erro = erro;
        if let Err(erro) = self.estado.salvar(&self.caminhos) {
            registrar(&self.caminhos, &format!("ERRO: {erro}"));
        }
    }

    pub fn resumo(&self, agora: Timestamp) -> Resumo {
        let pausado = self.config().is_some_and(|c| c.pausado);
        let texto = match (&self.estado.erro, self.config()) {
            (Some(erro), _) => erro.lines().next().unwrap_or_default().to_owned(),
            (None, Some(config)) if !pausado => quando_vem(config, agora),
            (None, Some(_)) => "Pausado".into(),
            (None, None) => "Falta configurar".into(),
        };
        Resumo { texto, erro: self.estado.erro.is_some(), pausado }
    }
}

/// "Próximo commit hoje às 14:54".
pub fn quando_vem(config: &Config, agora: Timestamp) -> String {
    let Some(item) = proximo(config, agora) else {
        return "Nenhum commit previsto".into();
    };
    let fuso = TimeZone::get(&config.fuso).unwrap_or(TimeZone::UTC);
    let local = item.horario.to_zoned_datetime(fuso);
    let dia = datas::relativa(local.date(), dia_local(config, agora));
    format!("Próximo commit {dia} às {}", local.strftime("%H:%M"))
}
