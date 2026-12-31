#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{fs, process::ExitCode, thread, time::Duration};

use egui::ViewportCommand;
use git_larp::{
    caminhos::Caminhos,
    fundo,
    janela::{self, Janela},
    sistema::Trava,
};

const AJUDA: &str = "Uso: git-larp [--fundo]

  sem opções   abre a janela
  --fundo      só o ícone na bandeja, fazendo os commits";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resultado = Caminhos::do_sistema().and_then(|caminhos| match args.as_slice() {
        [] => abrir_janela(caminhos),
        [opcao] if opcao == "--fundo" => fundo::rodar(&caminhos),
        _ => Err(AJUDA.into()),
    });
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::FAILURE
        }
    }
}

fn abrir_janela(caminhos: Caminhos) -> Result<(), String> {
    let mostrar = caminhos.mostrar();
    let Some(_trava) = Trava::da_janela(&caminhos)? else {
        // Já há uma aberta: pede para ela vir para a frente.
        return fs::write(&mostrar, "").map_err(|e| e.to_string());
    };
    let _ = fs::remove_file(&mostrar);
    eframe::run_native(
        "git-larp",
        janela::opcoes(),
        Box::new(move |cc| {
            janela::aplicar_estilo(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_millis(500));
                    if fs::remove_file(&mostrar).is_ok() {
                        for comando in [ViewportCommand::Minimized(false), ViewportCommand::Focus] {
                            ctx.send_viewport_cmd(comando);
                        }
                        ctx.request_repaint();
                    }
                }
            });
            Ok(Box::new(Janela::nova(caminhos)))
        }),
    )
    .map_err(|e| format!("Não consegui abrir a janela: {e}"))
}
