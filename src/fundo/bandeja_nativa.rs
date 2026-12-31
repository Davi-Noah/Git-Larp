//! Windows e macOS: a bandeja precisa de um laço de eventos na thread principal, então
//! o trabalho vai para outra.

use std::{
    sync::{Arc, mpsc::Sender},
    thread,
};

use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem},
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId,
};

use super::{Pedido, Resumo};
use crate::{caminhos::Caminhos, icone, sistema};

enum Evento<R> {
    Mostrar(Resumo),
    Menu(MenuId),
    Abrir,
    Fim(R),
}

/// Mantém o ícone na bandeja enquanto `trabalho` roda.
pub fn acompanhar<R: Send + 'static>(
    caminhos: &Caminhos,
    pedidos: Sender<Pedido>,
    trabalho: impl FnOnce(&dyn Fn(Resumo)) -> R + Send + 'static,
) -> Result<R, String> {
    let falha = |e: &dyn std::fmt::Display| format!("Não consegui criar a bandeja: {e}");
    let mut construtor = EventLoop::<Evento<R>>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        // Só o ícone na barra de menus, sem aparecer no Dock.
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        construtor.with_activation_policy(ActivationPolicy::Accessory);
    }
    let laco = construtor.build().map_err(|e| falha(&e))?;
    laco.set_control_flow(ControlFlow::Wait);

    let envia = laco.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |evento: MenuEvent| {
        // Só falha se o laço já acabou.
        let _ = envia.send_event(Evento::Menu(evento.id));
    })));
    let envia = laco.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |evento| {
        if cfg!(windows)
            && let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = evento
        {
            let _ = envia.send_event(Evento::Abrir);
        }
    }));
    let envia = laco.create_proxy();
    thread::spawn(move || {
        let fim = trabalho(&|resumo| {
            let _ = envia.send_event(Evento::Mostrar(resumo));
        });
        let _ = envia.send_event(Evento::Fim(fim));
    });

    #[cfg(target_os = "macos")]
    let envia = laco.create_proxy();
    let mut bandeja = Bandeja {
        #[cfg(target_os = "macos")]
        reabrir: super::reabrir_mac::Reabrir::novo(move || {
            let _ = envia.send_event(Evento::Abrir);
        }),
        caminhos: caminhos.clone(),
        pedidos,
        icone: None,
        resumo: None,
        texto: MenuItem::new("", false, None),
        abrir: MenuItem::new("Abrir", true, None),
        pausar: MenuItem::new("Pausar", true, None),
        sair: MenuItem::new("Sair", true, None),
        fim: None,
    };
    laco.run_app(&mut bandeja).map_err(|e| falha(&e))?;
    bandeja.fim.ok_or_else(|| "O segundo plano foi encerrado pelo sistema.".into())
}

struct Bandeja<R> {
    #[cfg(target_os = "macos")]
    reabrir: objc2::rc::Retained<super::reabrir_mac::Reabrir>,
    caminhos: Caminhos,
    pedidos: Sender<Pedido>,
    icone: Option<TrayIcon>,
    resumo: Option<Resumo>,
    texto: MenuItem,
    abrir: MenuItem,
    pausar: MenuItem,
    sair: MenuItem,
    fim: Option<R>,
}

impl<R> Bandeja<R> {
    fn criar(&self) -> Result<TrayIcon, String> {
        let menu = Menu::new();
        let separador = PredefinedMenuItem::separator();
        menu.append_items(&[&self.texto, &separador, &self.abrir, &self.pausar, &self.sair])
            .map_err(|e| e.to_string())?;
        TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            // No Windows, o clique esquerdo abre a janela. No macOS, abre o menu.
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_tooltip("Git Larp")
            .with_icon(desenho(false))
            .build()
            .map_err(|e| e.to_string())
    }

    fn mostrar(&mut self, resumo: Resumo) {
        if self.resumo.as_ref() == Some(&resumo) {
            return;
        }
        self.texto.set_text(&resumo.texto);
        self.pausar.set_text(if resumo.pausado { "Continuar" } else { "Pausar" });
        if let Some(icone) = &self.icone {
            // O Windows corta a dica em 127 caracteres.
            let dica: String = format!("Git Larp\n{}", resumo.texto).chars().take(120).collect();
            // Falhar aqui só deixa a dica ou a cor desatualizada.
            let _ = icone.set_tooltip(Some(dica));
            let _ = icone.set_icon(Some(desenho(resumo.pausado || resumo.erro)));
        }
        self.resumo = Some(resumo);
    }

    fn abrir_janela(&self) {
        if let Err(erro) = sistema::abrir_janela(&self.caminhos) {
            sistema::registrar(&self.caminhos, &format!("ERRO: {erro}"));
        }
    }
}

impl<R: 'static> ApplicationHandler<Evento<R>> for Bandeja<R> {
    fn resumed(&mut self, _laco: &ActiveEventLoop) {
        if self.icone.is_some() {
            return;
        }
        #[cfg(target_os = "macos")]
        self.reabrir.registrar();
        match self.criar() {
            Ok(icone) => self.icone = Some(icone),
            Err(erro) => {
                sistema::registrar(&self.caminhos, &format!("Sem ícone na bandeja: {erro}"));
            }
        }
        // O primeiro resumo pode ter chegado antes do ícone.
        if let Some(resumo) = self.resumo.take() {
            self.mostrar(resumo);
        }
    }

    fn user_event(&mut self, laco: &ActiveEventLoop, evento: Evento<R>) {
        match evento {
            Evento::Mostrar(resumo) => self.mostrar(resumo),
            Evento::Abrir => self.abrir_janela(),
            Evento::Menu(id) if id == *self.abrir.id() => self.abrir_janela(),
            Evento::Menu(id) if id == *self.pausar.id() => {
                let pausado = self.resumo.as_ref().is_some_and(|r| r.pausado);
                let _ = self.pedidos.send(Pedido::Pausar(!pausado));
            }
            Evento::Menu(id) if id == *self.sair.id() => {
                let _ = self.pedidos.send(Pedido::Sair);
            }
            Evento::Menu(_) => {}
            Evento::Fim(fim) => {
                self.fim = Some(fim);
                self.icone = None;
                laco.exit();
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

fn desenho(apagado: bool) -> Icon {
    let icone = icone::bandeja_44(apagado);
    Icon::from_rgba(icone.rgba, icone.width, icone.height).expect("44 x 44 pixels em RGBA")
}
