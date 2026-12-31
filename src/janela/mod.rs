mod estilo;
mod formulario;
mod grafico;
mod rodape;

use std::{path::PathBuf, sync::mpsc, time::Duration};

use egui::{
    Align, Align2, Button, CentralPanel, Frame, Key, Layout, Margin, Panel, RichText, ScrollArea,
    Sense, Ui,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use jiff::{Timestamp, civil::Date};

use crate::{
    caminhos::Caminhos,
    config::{Config, nova_seed},
    datas, git, icone, preparo,
    sistema::{self, Estado},
};
use estilo::{APAGADO, FUNDO, TEXTO, normal};
use formulario::{campo, titulo};
use grafico::Previsao;
use rodape::{Andamento, Salva, Situacao};

pub use estilo::aplicar as aplicar_estilo;

const PROXIMOS: usize = 4;

pub struct Janela {
    /// O que está na tela, talvez ainda não salvo.
    pub config: Config,
    pub iniciar_com_o_pc: bool,
    caminhos: Caminhos,
    /// O que o segundo plano está usando. `None` antes do primeiro "Começar".
    salva: Option<Salva>,
    andamento: Andamento,
    /// Pasta e email da última conferência.
    conferido: (String, String),
    situacao: Situacao,
    /// Preenchido pelo git. Se a pessoa não mexer, muda junto com a pasta.
    email_sugerido: String,
    previsao: Previsao,
    /// O que está digitado no campo de bloquear datas, e o erro da última tentativa.
    data_digitada: String,
    erro_da_data: Option<&'static str>,
    escolhendo_pasta: Option<mpsc::Receiver<Option<PathBuf>>>,
}

impl Janela {
    /// O contexto precisa ter recebido `aplicar_estilo` antes de desenhar.
    pub fn nova(caminhos: Caminhos) -> Self {
        let (salva, andamento) = match Config::ler(&caminhos) {
            Ok(salva) => (salva, Andamento::Parado),
            Err(erro) => (None, Andamento::Erro(erro)),
        };
        let inicia = sistema::inicia_com_o_pc(&caminhos);
        let nova = salva.is_none();
        let mut config = salva.clone().unwrap_or_else(|| Config::nova(Timestamp::now()));
        if nova {
            config.email = git::email_global().unwrap_or_default();
        }
        let janela = Self {
            previsao: Previsao::nova(&config, Timestamp::now()),
            email_sugerido: config.email.clone(),
            conferido: (config.repo.clone(), config.email.clone()),
            config,
            iniciar_com_o_pc: nova || inicia,
            salva: salva.map(|config| Salva { config, inicia }),
            situacao: Situacao::ler(&caminhos),
            andamento,
            caminhos,
            data_digitada: String::new(),
            erro_da_data: None,
            escolhendo_pasta: None,
        };
        janela.retomar();
        janela
    }

    /// Se o app foi fechado pela bandeja ou mudou de lugar, abrir a janela conserta.
    fn retomar(&self) {
        let Some(salva) = &self.salva else { return };
        let mut consertos = Ok(());
        if salva.inicia {
            consertos = sistema::definir_inicio(&self.caminhos, true);
        }
        if !sistema::fundo_ativo(&self.caminhos) {
            consertos = consertos.and_then(|()| sistema::abrir_fundo(&self.caminhos));
        } else if Estado::ler(&self.caminhos).de != Some(sistema::identidade(&self.caminhos)) {
            consertos = consertos.and_then(|()| sistema::pedir_troca(&self.caminhos));
        }
        if let Err(erro) = consertos {
            sistema::registrar(&self.caminhos, &format!("ERRO: {erro}"));
        }
    }

    pub fn total_previsto(&self) -> usize {
        self.previsao.total
    }

    pub fn desenhar(&mut self, ui: &mut Ui) {
        self.receber_pasta();
        self.acompanhar();
        // Mantém a situação e os próximos commits em dia com a janela parada.
        ui.ctx().request_repaint_after(Duration::from_secs(5));

        // Fora da rolagem, para o botão de salvar estar sempre à vista.
        let moldura = Frame::new().fill(FUNDO).inner_margin(Margin { top: 12, ..Margin::same(32) });
        Panel::bottom("rodape")
            .frame(moldura)
            .show_separator_line(false)
            .show(ui, |ui| self.rodape(ui));
        let moldura =
            Frame::new().fill(FUNDO).inner_margin(Margin { bottom: 0, ..Margin::same(32) });
        CentralPanel::default().frame(moldura).show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                self.previsao.atualizar(&self.config, Timestamp::now());
                if let Some((inicio, fim)) = self.previsao.desenhar(ui) {
                    self.alternar(inicio, fim);
                }
                self.resumo(ui);
                ui.add_space(22.0);
                ui.spacing_mut().item_spacing.x = 36.0;
                ui.columns(2, |colunas| {
                    for coluna in colunas.iter_mut() {
                        coluna.spacing_mut().item_spacing.x = 8.0;
                    }
                    let [esquerda, direita] = colunas else { unreachable!() };
                    formulario::ritmo(esquerda, &mut self.config);
                    esquerda.add_space(18.0);
                    self.proximos_commits(esquerda);
                    self.repositorio(direita);
                    direita.add_space(18.0);
                    self.dias_bloqueados(direita);
                });
            });
        });
    }

    /// O primeiro dia decide: se ele estava livre, bloqueia todos. Senão, libera todos.
    fn alternar(&mut self, inicio: Date, fim: Date) {
        let datas = &mut self.config.datas_bloqueadas;
        let bloquear = !datas.contains(&inicio);
        for dia in datas::dias_entre(inicio, fim) {
            if bloquear {
                datas.insert(dia);
            } else {
                datas.remove(&dia);
            }
        }
    }

    fn resumo(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let total = milhar(self.previsao.total);
            ui.label(format!("{total} commits no próximo ano. Trabalho feito: nenhum."));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Sortear outros dias").clicked() {
                    self.config.seed = nova_seed();
                }
            });
        });
    }

    fn dias_bloqueados(&mut self, ui: &mut Ui) {
        const VISIVEIS: usize = 3;
        titulo(ui, "Dias sem commit");
        let rotulo = ui.label("Clique ou arraste no gráfico, ou digite a data");
        let hoje = self.previsao.hoje();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clicou = ui.button("Bloquear").clicked();
                let r = campo(ui, &mut self.data_digitada, "25/12 ou 20/12 a 05/01");
                let r = r.labelled_by(rotulo.id);
                if r.changed() {
                    self.erro_da_data = None;
                }
                if clicou || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                    match datas::ler_periodo(&self.data_digitada, hoje) {
                        Ok((inicio, fim)) => {
                            self.config.datas_bloqueadas.extend(datas::dias_entre(inicio, fim));
                            self.data_digitada.clear();
                        }
                        Err(erro) => self.erro_da_data = Some(erro),
                    }
                }
            });
        });
        if let Some(erro) = self.erro_da_data {
            ui.label(RichText::new(erro).color(estilo::ERRO));
        }

        let futuros = self.config.datas_bloqueadas.range(hoje..).copied().collect();
        let periodos = datas::periodos(&futuros);
        let mut liberar = None;
        // Com muitos períodos, só a lista rola.
        ScrollArea::vertical().id_salt("bloqueados").max_height(VISIVEIS as f32 * 32.0).show(
            ui,
            |ui| {
                for (inicio, fim) in periodos {
                    ui.horizontal(|ui| {
                        ui.set_min_width(ui.available_width());
                        let de = datas::curta(inicio, hoje);
                        let texto = if inicio == fim {
                            de
                        } else {
                            format!("{de} a {}", datas::curta(fim, hoje))
                        };
                        ui.label(RichText::new(&texto).color(TEXTO));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(8.0);
                            if ui.add(Button::new("Liberar").frame(false)).clicked() {
                                liberar = Some((inicio, fim));
                            }
                        });
                    });
                }
            },
        );
        if let Some((inicio, fim)) = liberar {
            self.config.datas_bloqueadas.retain(|dia| *dia < inicio || *dia > fim);
        }
    }

    fn proximos_commits(&self, ui: &mut Ui) {
        titulo(ui, "Próximos commits");
        let mut vazio = true;
        for (dia, hora, mensagem) in self.previsao.proximos(Timestamp::now()).take(PROXIMOS) {
            vazio = false;
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let coluna = |x: f32| rect.left_center() + vec2(x, 0.0);
            let p = ui.painter().with_clip_rect(rect);
            p.text(coluna(0.0), Align2::LEFT_CENTER, dia, normal(15.0), APAGADO);
            p.text(coluna(88.0), Align2::LEFT_CENTER, hora, normal(15.0), APAGADO);
            let mut texto = LayoutJob::simple_singleline(mensagem.into(), normal(15.0), TEXTO);
            texto.wrap = TextWrapping::truncate_at_width(rect.width() - 142.0);
            let texto = p.layout_job(texto);
            p.galley(coluna(142.0) - vec2(0.0, texto.size().y / 2.0), texto, TEXTO);
        }
        if vazio {
            ui.label("Nenhum. Assim ninguém vai acreditar.");
        }
    }

    fn repositorio(&mut self, ui: &mut Ui) {
        titulo(ui, "Onde fingir");
        let rotulo = ui.label("Pasta do repositório, de preferência um só para isso");
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let livre = self.escolhendo_pasta.is_none();
                if ui.add_enabled(livre, Button::new("Procurar")).clicked() {
                    self.escolher_pasta(ui.ctx());
                }
                campo(ui, &mut self.config.repo, "").labelled_by(rotulo.id);
            });
        });
        ui.add_space(6.0);
        let rotulo = ui.label("Email da sua conta no GitHub, GitLab etc.");
        campo(ui, &mut self.config.email, "").labelled_by(rotulo.id);
    }

    /// Abre o seletor do sistema em outra thread, para a janela não congelar.
    fn escolher_pasta(&mut self, ctx: &egui::Context) {
        let (envia, recebe) = mpsc::channel();
        let dialogo = rfd::AsyncFileDialog::new().set_title("Escolha a pasta do repositório");
        let escolha = dialogo.pick_folder();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let pasta = pollster::block_on(escolha).map(|p| p.path().to_owned());
            // Se a janela já fechou, ninguém espera a resposta.
            let _ = envia.send(pasta);
            ctx.request_repaint();
        });
        self.escolhendo_pasta = Some(recebe);
    }

    fn receber_pasta(&mut self) {
        let Some(recebe) = &self.escolhendo_pasta else {
            return;
        };
        match recebe.try_recv() {
            Ok(pasta) => {
                if let Some(pasta) = pasta {
                    self.config.repo = pasta.display().to_string();
                    let email = preparo::email_do_git(&self.config.repo).unwrap_or_default();
                    if self.config.email == self.email_sugerido && !email.is_empty() {
                        self.config.email.clone_from(&email);
                        self.email_sugerido = email;
                    }
                }
                self.escolhendo_pasta = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => self.escolhendo_pasta = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}

impl eframe::App for Janela {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.desenhar(ui);
    }
}

pub fn opcoes() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Git Larp")
            .with_app_id("git-larp")
            .with_icon(icone::janela())
            .with_inner_size([940.0, 730.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    }
}

fn milhar(n: usize) -> String {
    if n < 1000 { n.to_string() } else { format!("{}.{:03}", n / 1000, n % 1000) }
}
