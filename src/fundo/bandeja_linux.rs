use std::{cell::RefCell, sync::mpsc::Sender};

use ksni::{Icon, MenuItem, ToolTip, Tray, blocking::TrayMethods, menu::StandardItem};

use super::{Pedido, Resumo};
use crate::{caminhos::Caminhos, icone, sistema};

/// Mantém o ícone na bandeja enquanto `trabalho` roda. Se o ambiente gráfico não tem
/// bandeja, o app continua sem ela.
pub fn acompanhar<R>(
    caminhos: &Caminhos,
    pedidos: Sender<Pedido>,
    trabalho: impl FnOnce(&dyn Fn(Resumo)) -> R,
) -> Result<R, String> {
    let item = Item {
        caminhos: caminhos.clone(),
        pedidos,
        resumo: Resumo { texto: String::new(), erro: false, pausado: false },
    };
    // Ao ligar o computador, o app pode abrir antes da própria bandeja.
    let bandeja = item.assume_sni_available(true).spawn();
    if let Err(erro) = &bandeja {
        sistema::registrar(caminhos, &format!("Sem ícone na bandeja: {erro}"));
    }
    let ultimo = RefCell::new(None);
    Ok(trabalho(&|resumo| {
        if let Ok(bandeja) = &bandeja
            && ultimo.borrow().as_ref() != Some(&resumo)
        {
            bandeja.update(|item| item.resumo.clone_from(&resumo));
            ultimo.replace(Some(resumo));
        }
    }))
}

struct Item {
    caminhos: Caminhos,
    pedidos: Sender<Pedido>,
    resumo: Resumo,
}

impl Item {
    fn abrir_janela(&self) {
        if let Err(erro) = sistema::abrir_janela(&self.caminhos) {
            sistema::registrar(&self.caminhos, &format!("ERRO: {erro}"));
        }
    }

    fn pedir(&self, pedido: Pedido) {
        // Só falha se o processo já está saindo.
        let _ = self.pedidos.send(pedido);
    }
}

impl Tray for Item {
    fn id(&self) -> String {
        "git-larp".into()
    }

    fn title(&self) -> String {
        "Git Larp".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let apagado = self.resumo.pausado || self.resumo.erro;
        [icone::bandeja_22(apagado), icone::bandeja_44(apagado)]
            .map(|mut icone| {
                for pixel in icone.rgba.as_chunks_mut::<4>().0 {
                    pixel.rotate_right(1); // De RGBA para ARGB.
                }
                Icon { width: icone.width as i32, height: icone.height as i32, data: icone.rgba }
            })
            .into()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Git Larp".into(),
            description: self.resumo.texto.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        self.abrir_janela();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let pausado = self.resumo.pausado;
        let acao = |label: &str, acao: fn(&mut Self)| -> MenuItem<Self> {
            StandardItem {
                label: label.into(),
                activate: Box::new(move |item, _| acao(item)),
                ..Default::default()
            }
            .into()
        };
        vec![
            StandardItem { label: self.resumo.texto.clone(), enabled: false, ..Default::default() }
                .into(),
            MenuItem::Separator,
            acao("Abrir", |item| item.abrir_janela()),
            if pausado {
                acao("Continuar", |item| item.pedir(Pedido::Pausar(false)))
            } else {
                acao("Pausar", |item| item.pedir(Pedido::Pausar(true)))
            },
            acao("Sair", |item| item.pedir(Pedido::Sair)),
        ]
    }
}
