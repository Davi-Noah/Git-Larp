use egui::{
    Align2, CursorIcon, Pos2, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};
use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use super::estilo::{APAGADO, CAMPO_ATIVO, LINHA, TEXTO, TONS, forte, normal};
use crate::{
    config::Config,
    datas,
    plano::{Item, gerar_plano},
};

const SEMANAS: usize = 53;
/// Um ano, contando hoje.
const ULTIMO_DIA: i64 = 364;
const MARGEM_DIAS: f32 = 32.0;
const ALTURA_MESES: f32 = 22.0;
const VAO: f32 = 3.0;

/// Planos do próximo ano. Só são refeitos quando a config ou o dia mudam.
pub struct Previsao {
    config: Config,
    hoje: Date,
    domingo: Date,
    dias: Vec<Option<Vec<Item>>>,
    pub total: usize,
}

impl Previsao {
    pub fn nova(config: &Config, agora: Timestamp) -> Self {
        let hoje = dia_local(config, agora);
        let domingo = hoje - i64::from(hoje.weekday().to_sunday_zero_offset()).days();
        let ultimo = hoje + ULTIMO_DIA.days();
        let dias: Vec<_> = (0..SEMANAS as i64 * 7)
            .map(|n| domingo + n.days())
            .map(|dia| {
                (dia >= hoje && dia <= ultimo).then(|| {
                    let mut itens = gerar_plano(config, dia);
                    itens.retain(|i| i.horario >= config.criado_em);
                    itens
                })
            })
            .collect();
        let total = dias.iter().flatten().map(Vec::len).sum();
        Self { config: config.clone(), hoje, domingo, dias, total }
    }

    pub fn atualizar(&mut self, config: &Config, agora: Timestamp) {
        if self.config != *config || self.hoje != dia_local(config, agora) {
            *self = Self::nova(config, agora);
        }
    }

    /// Os próximos commits, como "hoje", "14:32" e a mensagem.
    pub fn proximos(&self, agora: Timestamp) -> impl Iterator<Item = (String, String, &str)> {
        let fuso = TimeZone::get(&self.config.fuso).unwrap_or(TimeZone::UTC);
        self.dias.iter().flatten().flatten().filter(move |i| i.horario > agora).map(move |i| {
            let local = i.horario.to_zoned_datetime(fuso.clone());
            let dia = datas::relativa(local.date(), self.hoje);
            (dia, local.strftime("%H:%M").to_string(), i.mensagem)
        })
    }

    fn nivel(&self, commits: usize) -> usize {
        (commits * 4).div_ceil(self.config.max.max(1) as usize).min(4)
    }

    pub fn hoje(&self) -> Date {
        self.hoje
    }

    /// Devolve os dias que a pessoa acabou de clicar ou arrastar, do primeiro ao último.
    pub fn desenhar(&self, ui: &mut Ui) -> Option<(Date, Date)> {
        let passo = (ui.available_width() - MARGEM_DIAS + VAO) / SEMANAS as f32;
        let lado = passo - VAO;
        let altura = ALTURA_MESES + passo * 7.0 - VAO;
        let (rect, r) =
            ui.allocate_exact_size(vec2(ui.available_width(), altura), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Commits do próximo ano"));
        let origem = rect.min + vec2(MARGEM_DIAS, ALTURA_MESES);
        let p = ui.painter();

        for (linha, nome) in [(1, "seg"), (3, "qua"), (5, "sex")] {
            let y = origem.y + linha as f32 * passo + lado / 2.0;
            p.text(pos2(rect.left(), y), Align2::LEFT_CENTER, nome, normal(13.0), APAGADO);
        }
        let mes = |semana: usize| (self.domingo + (semana as i64 * 7).days()).month();
        for semana in 0..SEMANAS - 1 {
            // Um mês que só aparece na primeira coluna não deixa espaço para o seguinte.
            let novo = if semana == 0 { mes(0) == mes(1) } else { mes(semana) != mes(semana - 1) };
            if novo {
                let x = origem.x + semana as f32 * passo;
                let nome = datas::mes(mes(semana));
                p.text(pos2(x, rect.top()), Align2::LEFT_TOP, nome, normal(13.0), APAGADO);
            }
        }

        let quadrado = |n: usize| {
            let canto = origem + vec2((n / 7) as f32 * passo, (n % 7) as f32 * passo);
            Rect::from_min_size(canto, vec2(lado, lado))
        };
        let posicao_do = |n: usize| self.domingo + (n as i64).days();
        // O dia mais perto do ponto, para o arrasto continuar valendo fora do gráfico.
        let dia_em = |ponto: Pos2| {
            let p = (ponto - origem) / passo;
            let coluna = p.x.floor().clamp(0.0, SEMANAS as f32 - 1.0) as usize;
            let linha = p.y.floor().clamp(0.0, 6.0) as usize;
            let dia = posicao_do(coluna * 7 + linha);
            dia.clamp(self.hoje, self.hoje + ULTIMO_DIA.days())
        };
        // Ao soltar, o egui já esqueceu onde o arrasto começou.
        if r.drag_started()
            && let Some(ponto) = ui.input(|i| i.pointer.press_origin())
        {
            ui.data_mut(|d| d.insert_temp(r.id, dia_em(ponto)));
        }
        let arrastando = r.dragged() || r.drag_stopped();
        let selecao = r.interact_pointer_pos().filter(|_| arrastando).and_then(|ponto| {
            let (a, b) = (ui.data(|d| d.get_temp::<Date>(r.id))?, dia_em(ponto));
            Some((a.min(b), a.max(b)))
        });

        for (n, itens) in self.dias.iter().enumerate() {
            let Some(itens) = itens else { continue };
            let (dia, area) = (posicao_do(n), quadrado(n));
            if self.config.bloqueia(dia) {
                p.rect_stroke(area, 2.0, Stroke::new(1.0, CAMPO_ATIVO), StrokeKind::Inside);
                let risco = area.shrink(lado * 0.3);
                p.line_segment([risco.left_bottom(), risco.right_top()], Stroke::new(1.0, LINHA));
            } else {
                p.rect_filled(area, 2.0, TONS[self.nivel(itens.len())]);
            }
            if selecao.is_some_and(|(a, b)| (a..=b).contains(&dia)) {
                p.rect_stroke(area, 2.0, Stroke::new(1.5, TEXTO), StrokeKind::Outside);
            }
        }
        if r.drag_stopped() {
            return selecao;
        }

        let sob = r.hover_pos().filter(|_| selecao.is_none()).and_then(|cursor| {
            self.dias.iter().enumerate().find_map(|(n, itens)| {
                let area = quadrado(n).expand(VAO / 2.0);
                itens.as_ref().filter(|_| area.contains(cursor)).map(|itens| (n, itens))
            })
        });
        let (n, itens) = sob?;
        let dia = posicao_do(n);
        p.rect_stroke(quadrado(n), 2.0, Stroke::new(1.0, TEXTO), StrokeKind::Outside);
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        let clicou = r.clicked();
        r.on_hover_ui_at_pointer(|ui| self.detalhes(ui, dia, itens));
        clicou.then_some((dia, dia))
    }

    fn detalhes(&self, ui: &mut Ui, data: Date, itens: &[Item]) {
        const VISIVEIS: usize = 6;
        let quando = format!("{} de {}", data.day(), datas::mes(data.month()));
        let titulo = match itens.len() {
            _ if self.config.bloqueia_semana(data) => format!("Sem commits em {quando}"),
            _ if self.config.bloqueia(data) => format!("Você bloqueou {quando}"),
            0 => format!("Folga em {quando}"),
            1 => format!("1 commit em {quando}"),
            n => format!("{n} commits em {quando}"),
        };
        ui.label(RichText::new(titulo).font(forte(15.0)));
        let fuso = TimeZone::get(&self.config.fuso).unwrap_or(TimeZone::UTC);
        for item in itens.iter().take(VISIVEIS) {
            let hora = item.horario.to_zoned_datetime(fuso.clone()).strftime("%H:%M");
            let texto = format!("{hora}  {}", item.mensagem);
            ui.label(RichText::new(texto).font(normal(14.0)).color(APAGADO));
        }
        if itens.len() > VISIVEIS {
            let texto = format!("e mais {}", itens.len() - VISIVEIS);
            ui.label(RichText::new(texto).font(normal(14.0)).color(APAGADO));
        }
        let ajuda = if self.config.bloqueia_semana(data) {
            "Libere esse dia da semana em Ritmo"
        } else if self.config.bloqueia(data) {
            "Clique para liberar"
        } else {
            "Clique para bloquear"
        };
        ui.label(RichText::new(ajuda).font(normal(13.0)));
    }
}

pub fn dia_local(config: &Config, agora: Timestamp) -> Date {
    agora.to_zoned_datetime(TimeZone::get(&config.fuso).unwrap_or(TimeZone::UTC)).date()
}
