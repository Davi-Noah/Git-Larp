//! A parte de baixo da janela: situação, avisos e o botão de salvar.

use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use egui::{Align, Button, Layout, RichText, Ui, vec2};
use jiff::Timestamp;

use super::{
    Janela,
    estilo::{ERRO, FUNDO, TEXTO, forte},
};
use crate::{
    caminhos::Caminhos,
    config::Config,
    fundo, preparo,
    sistema::{self, Estado},
};

pub struct Salva {
    pub config: Config,
    pub inicia: bool,
}

/// Do clique no botão até a config ser salva.
pub enum Andamento {
    Parado,
    /// Fora da thread da janela, porque a conferência usa a rede.
    Conferindo(mpsc::Receiver<Result<Vec<String>, String>>),
    /// À espera de a pessoa aceitar.
    Avisos(Vec<String>),
    Erro(String),
}

/// O que o segundo plano está fazendo. Relido de tempos em tempos.
pub struct Situacao {
    ativo: bool,
    estado: Estado,
    lida: Instant,
}

impl Situacao {
    const VALIDADE: Duration = Duration::from_secs(2);

    pub fn ler(caminhos: &Caminhos) -> Self {
        Self {
            ativo: sistema::fundo_ativo(caminhos),
            estado: Estado::ler(caminhos),
            lida: Instant::now(),
        }
    }
}

impl Janela {
    /// Recebe o fim da conferência e percebe pausas feitas pela bandeja.
    pub(super) fn acompanhar(&mut self) {
        // Mexer na pasta ou no email depois de conferir exige conferir de novo.
        if self.conferido.0 != self.config.repo || self.conferido.1 != self.config.email {
            self.andamento = Andamento::Parado;
        }
        if let Andamento::Conferindo(recebe) = &self.andamento {
            match recebe.try_recv() {
                Ok(Ok(avisos)) if avisos.is_empty() => self.salvar(),
                Ok(Ok(avisos)) => self.andamento = Andamento::Avisos(avisos),
                Ok(Err(erro)) => self.andamento = Andamento::Erro(erro),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.andamento = Andamento::Erro("A conferência parou no meio.".into());
                }
            }
        }
        if self.situacao.lida.elapsed() > Situacao::VALIDADE {
            self.situacao = Situacao::ler(&self.caminhos);
            if let (Some(salva), Ok(Some(atual))) = (&mut self.salva, Config::ler(&self.caminhos)) {
                for config in [&mut salva.config, &mut self.config] {
                    config.pausado = atual.pausado;
                    config.criado_em = atual.criado_em;
                }
            }
        }
    }

    pub(super) fn rodape(&mut self, ui: &mut Ui) {
        self.mensagem(ui);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.iniciar_com_o_pc, "Abrir junto com o computador");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (texto, ativo) = match &self.andamento {
                    Andamento::Conferindo(_) => ("Conferindo...", false),
                    Andamento::Avisos(_) => ("Está certo, começar", true),
                    _ if self.salva.is_none() => ("Começar a fingir", true),
                    _ => ("Salvar mudanças", self.mudou()),
                };
                let texto = RichText::new(texto).font(forte(16.0)).color(FUNDO);
                let botao = Button::new(texto).fill(TEXTO).min_size(vec2(180.0, 38.0));
                if ui.add_enabled(ativo, botao).clicked() {
                    self.confirmar(ui.ctx());
                }
                if self.salva.is_some() {
                    let nome = if self.config.pausado { "Continuar" } else { "Pausar" };
                    if ui.add(Button::new(nome).min_size(vec2(96.0, 38.0))).clicked() {
                        self.alternar_pausa();
                    }
                }
            });
        });
    }

    fn mensagem(&self, ui: &mut Ui) {
        match &self.andamento {
            Andamento::Erro(erro) => {
                ui.label(RichText::new(erro).color(ERRO));
            }
            Andamento::Avisos(avisos) => {
                ui.label(RichText::new("Antes de começar").font(forte(15.0)).color(TEXTO));
                for aviso in avisos {
                    ui.label(aviso);
                }
            }
            Andamento::Parado | Andamento::Conferindo(_) => {
                let Some(salva) = &self.salva else { return };
                if let Some(erro) = &self.situacao.estado.erro {
                    ui.label(RichText::new(erro).color(ERRO));
                } else if salva.config.pausado {
                    ui.label("Pausado. Nenhum commit vai sair até você continuar.");
                } else if self.situacao.ativo {
                    let quando = fundo::quando_vem(&salva.config, Timestamp::now());
                    ui.label(format!("Fingindo. {quando}."));
                } else {
                    ui.label("Iniciando...");
                }
            }
        }
    }

    pub fn mudou(&self) -> bool {
        self.salva
            .as_ref()
            .is_none_or(|s| s.config != self.config || s.inicia != self.iniciar_com_o_pc)
    }

    /// Só confere o repo de novo se ele ou o email mudaram.
    fn confirmar(&mut self, ctx: &egui::Context) {
        let Config { repo, email, .. } = &self.config;
        let conhecido =
            self.salva.as_ref().is_some_and(|s| s.config.repo == *repo && s.config.email == *email);
        if conhecido || matches!(self.andamento, Andamento::Avisos(_)) {
            return self.salvar();
        }
        self.conferido = (repo.clone(), email.clone());
        let (repo, email, ctx) = (repo.clone(), email.trim().to_owned(), ctx.clone());
        let (envia, recebe) = mpsc::channel();
        thread::spawn(move || {
            // Se a janela já fechou, ninguém espera a resposta.
            let _ = envia.send(preparo::conferir(&repo, &email));
            ctx.request_repaint();
        });
        self.andamento = Andamento::Conferindo(recebe);
    }

    fn salvar(&mut self) {
        self.config.email = self.config.email.trim().to_owned();
        self.conferido.1.clone_from(&self.config.email);
        // As mudanças valem daqui para a frente: o novo sorteio não preenche o que já passou.
        self.config.criado_em = Timestamp::now();
        let gravar = || {
            preparo::fixar_email(&self.config.repo, &self.config.email)?;
            sistema::definir_inicio(&self.caminhos, self.iniciar_com_o_pc)?;
            self.config.salvar(&self.caminhos)?;
            if !sistema::fundo_ativo(&self.caminhos) {
                sistema::abrir_fundo(&self.caminhos)?;
            }
            Ok(())
        };
        self.andamento = match gravar() {
            Ok(()) => {
                let (config, inicia) = (self.config.clone(), self.iniciar_com_o_pc);
                self.salva = Some(Salva { config, inicia });
                Andamento::Parado
            }
            Err(erro) => Andamento::Erro(erro),
        };
    }

    /// Vale na hora e não salva as outras mudanças da tela.
    fn alternar_pausa(&mut self) {
        let Some(salva) = &mut self.salva else { return };
        let mut config = salva.config.clone();
        config.pausar(!config.pausado, Timestamp::now());
        match config.salvar(&self.caminhos) {
            Ok(()) => {
                self.config.pausado = config.pausado;
                self.config.criado_em = config.criado_em;
                salva.config = config;
            }
            Err(erro) => self.andamento = Andamento::Erro(erro),
        }
    }
}
