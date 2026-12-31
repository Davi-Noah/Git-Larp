use std::ops::RangeInclusive;

use egui::{
    Align, Button, Color32, ComboBox, DragValue, Frame, Id, Layout, Margin, Response, RichText,
    Stroke, TextEdit, Ui, vec2,
};

use super::estilo::{APAGADO, CAMPO, LINHA, RAIO, TEXTO, TONS, forte, normal};
use crate::{
    config::{Config, MAX_COMMITS_POR_DIA, hora},
    datas,
    persona::Persona,
};

const ULTIMO_MINUTO: u32 = 24 * 60 - 1;
const LARGURA_ROTULO: f32 = 124.0;

/// Como um valor aparece no campo e como volta do que a pessoa digitou.
struct Formato {
    texto: fn(u32) -> String,
    ler: fn(&str) -> Option<u32>,
    passo: u32,
}

const NUMERO: Formato =
    Formato { texto: |n| n.to_string(), ler: |t| t.trim().parse().ok(), passo: 1 };
const HORARIO: Formato = Formato { texto: hora::texto, ler: |t| hora::ler(t.trim()), passo: 30 };
const PORCENTO: Formato = Formato {
    texto: |n| format!("{n}%"),
    ler: |t| t.trim().trim_end_matches('%').trim().parse().ok(),
    passo: 5,
};

pub fn ritmo(ui: &mut Ui, c: &mut Config) {
    titulo(ui, "Ritmo");
    linha(ui, "Fingir que sou", |ui, rotulo| persona(ui, rotulo, &mut c.persona));
    linha(ui, "Commits por dia", |ui, rotulo| {
        passos(ui, rotulo, "o mínimo", &mut c.min, 0..=c.max, &NUMERO);
        ui.label("a");
        passos(ui, rotulo, "o máximo", &mut c.max, c.min..=MAX_COMMITS_POR_DIA, &NUMERO);
    });
    linha(ui, "Horário", |ui, rotulo| {
        passos(ui, rotulo, "o início", &mut c.inicio, 0..=c.fim - 1, &HORARIO);
        ui.label("às");
        passos(ui, rotulo, "o fim", &mut c.fim, c.inicio + 1..=ULTIMO_MINUTO, &HORARIO);
    });
    linha(ui, "Dias da semana", |ui, _| semana(ui, c));
    linha(ui, "Folga surpresa", |ui, rotulo| {
        passos(ui, rotulo, "a folga", &mut c.folga, 0..=100, &PORCENTO);
        ui.label("dos dias, no sorteio");
    });
}

pub fn titulo(ui: &mut Ui, texto: &str) {
    ui.label(RichText::new(texto).font(forte(17.0)).color(TEXTO));
}

pub fn campo(ui: &mut Ui, texto: &mut String, exemplo: &str) -> Response {
    let moldura =
        Frame::new().fill(CAMPO).corner_radius(RAIO).inner_margin(Margin::symmetric(10, 6));
    ui.add(
        TextEdit::singleline(texto)
            .hint_text(RichText::new(exemplo).color(APAGADO))
            .frame(moldura)
            .desired_width(f32::INFINITY),
    )
}

fn linha(ui: &mut Ui, nome: &str, controles: impl FnOnce(&mut Ui, Id)) {
    ui.horizontal(|ui| {
        let tamanho = vec2(LARGURA_ROTULO, ui.spacing().interact_size.y);
        let rotulo =
            ui.allocate_ui_with_layout(tamanho, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(LARGURA_ROTULO);
                ui.label(RichText::new(nome).color(APAGADO)).id
            });
        controles(ui, rotulo.inner);
    });
}

fn persona(ui: &mut Ui, rotulo: Id, persona: &mut Persona) {
    let menu = ComboBox::from_id_salt("persona")
        .width(228.0)
        .selected_text(persona.nome())
        .show_ui(ui, |ui| {
            ui.set_min_width(320.0);
            for opcao in Persona::TODAS {
                let exemplo = RichText::new(opcao.exemplo()).font(normal(13.0)).color(APAGADO);
                let botao = Button::selectable(opcao == *persona, opcao.nome()).right_text(exemplo);
                if ui.add(botao).clicked() {
                    *persona = opcao;
                }
            }
        });
    menu.response.labelled_by(rotulo);
}

/// Número com botões de menos e mais. Também dá para digitar por cima.
fn passos(
    ui: &mut Ui,
    rotulo: Id,
    nome: &str,
    valor: &mut u32,
    faixa: RangeInclusive<u32>,
    formato: &Formato,
) {
    let Formato { texto, ler, passo } = *formato;
    let (min, max) = (*faixa.start(), *faixa.end());
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        ui.spacing_mut().button_padding.x = 0.0;
        let tamanho = vec2(26.0, ui.spacing().interact_size.y);
        let botao = |ui: &mut Ui, sinal: &str, acao: &str, ativo: bool| {
            let r = ui.add_enabled(ativo, Button::new(sinal).min_size(tamanho));
            r.on_hover_text(format!("{acao} {nome}")).clicked()
        };
        // Vai de um múltiplo do passo a outro: de 09:10, o próximo é 09:30.
        if botao(ui, "−", "Diminuir", *valor > min) {
            *valor = (valor.div_ceil(passo).saturating_sub(1) * passo).max(min);
        }
        let numero = DragValue::new(valor)
            .range(faixa)
            .speed(0.08 * f64::from(passo))
            .min_size(vec2(50.0, tamanho.y))
            .custom_formatter(|n, _| texto(n as u32))
            .custom_parser(|t| ler(t).map(f64::from));
        ui.add(numero).labelled_by(rotulo).on_hover_text("Clique para digitar");
        if botao(ui, "+", "Aumentar", *valor < max) {
            *valor = ((*valor / passo + 1) * passo).min(max);
        }
    });
}

/// Verde é dia com commit, como no gráfico.
fn semana(ui: &mut Ui, c: &mut Config) {
    ui.spacing_mut().item_spacing.x = 3.0;
    ui.spacing_mut().button_padding.x = 0.0;
    for dia in 0..7 {
        let bloqueado = c.semana_bloqueada.contains(&dia);
        let nome = RichText::new(datas::semana(dia)).font(normal(14.0));
        let mut botao =
            Button::new(if bloqueado { nome.color(APAGADO) } else { nome.color(TEXTO) })
                .min_size(vec2(36.0, 0.0));
        botao = if bloqueado {
            botao.fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, LINHA))
        } else {
            botao.fill(TONS[2])
        };
        let ajuda =
            if bloqueado { "Sem commits. Clique para liberar" } else { "Clique para bloquear" };
        if ui.add(botao).on_hover_text(ajuda).clicked() && !c.semana_bloqueada.remove(&dia) {
            c.semana_bloqueada.insert(dia);
        }
    }
}
