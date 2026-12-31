//! Abre a janela com dados de exemplo, salva uma imagem e fecha. Se receber x e
//! y, deixa o mouse parado nesse ponto, e com "clique" também clica nele:
//! `cargo run --example print janela.png [x y [clique]]`
//!
//! Com "-" no lugar da imagem, a janela fica aberta para ser usada.
//! Com LARP_ATIVO=1, mostra a janela de quem já começou.

use egui::{Event, Modifiers, PointerButton, ViewportCommand, pos2};
use git_larp::{
    caminhos::Caminhos,
    config::Config,
    datas,
    janela::{self, Janela},
    sistema::Trava,
};
use jiff::{Timestamp, civil::date};

struct Print {
    janela: Janela,
    destino: String,
    mouse: Option<egui::Pos2>,
    clicar: bool,
    quadros: u32,
}

impl eframe::App for Print {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.janela.desenhar(ui);
        self.quadros += 1;
        // Dá tempo de as animações e a dica do mouse aparecerem.
        if self.quadros == 60 && self.destino != "-" {
            let (ctx, destino) = (ui.ctx().clone(), self.destino.clone());
            ui.ctx().request_screenshot(move |imagem| {
                let [l, a] = imagem.resolution().map(|n| n as u32);
                image::save_buffer(destino, imagem.as_raw(), l, a, image::ColorType::Rgba8)
                    .expect("não consegui salvar a imagem");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            });
        }
        ui.ctx().request_repaint();
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, entrada: &mut egui::RawInput) {
        if self.destino == "-" {
            return;
        }
        entrada.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerGone));
        if let (Some(p), true) = (self.mouse, self.quadros < 10) {
            entrada.events.push(Event::PointerMoved(p));
            if self.clicar && (self.quadros == 5 || self.quadros == 6) {
                entrada.events.push(Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed: self.quadros == 5,
                    modifiers: Modifiers::NONE,
                });
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let coordenada = |i: usize| args.get(i).and_then(|t| t.parse().ok());
    let mouse = coordenada(1).zip(coordenada(2)).map(|(x, y)| pos2(x, y));
    let clicar = args.get(3).is_some_and(|a| a == "clique");
    let destino = args.first().cloned().unwrap_or_else(|| "janela.png".into());
    let mut config = Config {
        repo: "/home/fulano/larp".into(),
        email: "fulano@exemplo.com".into(),
        seed: "exemplo".into(),
        semana_bloqueada: [0].into(),
        datas_bloqueadas: datas::dias_entre(date(2027, 7, 5), date(2027, 7, 23))
            .chain([date(2027, 2, 9), date(2027, 12, 24)])
            .collect(),
        ..Config::nova(Timestamp::now())
    };
    // Uma pasta vazia, para não usar nem mudar a config de verdade.
    let pasta = tempfile::tempdir().expect("não consegui criar uma pasta temporária");
    if destino == "-" {
        config.semana_bloqueada.clear();
        config.datas_bloqueadas.clear();
    }
    let caminhos = Caminhos {
        pasta: pasta.path().into(),
        inicio_automatico: pasta.path().into(),
        programa: "true".into(),
    };
    let ativo = std::env::var_os("LARP_ATIVO").is_some();
    // Faz a janela achar que o segundo plano está rodando.
    let _trava = ativo.then(|| Trava::do_fundo(&caminhos));
    eframe::run_native(
        "git-larp",
        janela::opcoes(),
        Box::new(move |cc| {
            janela::aplicar_estilo(&cc.egui_ctx);
            if ativo {
                config.salvar(&caminhos).expect("não consegui salvar o exemplo");
            }
            let mut janela = Janela::nova(caminhos);
            janela.config = config;
            Ok(Box::new(Print { janela, destino, mouse, clicar, quadros: 0 }))
        }),
    )
}
