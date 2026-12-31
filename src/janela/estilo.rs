use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Theme, Visuals, vec2,
};

pub const FUNDO: Color32 = Color32::from_rgb(31, 36, 33);
pub const CAMPO: Color32 = Color32::from_rgb(43, 49, 45);
pub const CAMPO_ATIVO: Color32 = Color32::from_rgb(56, 64, 59);
pub const LINHA: Color32 = Color32::from_rgb(91, 102, 95);
pub const TEXTO: Color32 = Color32::from_rgb(236, 239, 232);
pub const APAGADO: Color32 = Color32::from_rgb(163, 173, 165);
pub const ERRO: Color32 = Color32::from_rgb(240, 150, 120);

/// Do dia de folga ao mais cheio. O verde da janela existe só aqui: ele é o dado.
pub const TONS: [Color32; 5] = [
    CAMPO,
    Color32::from_rgb(27, 77, 48),
    Color32::from_rgb(33, 116, 62),
    Color32::from_rgb(53, 164, 78),
    Color32::from_rgb(108, 214, 113),
];

pub const RAIO: CornerRadius = CornerRadius::same(3);

pub fn normal(tamanho: f32) -> FontId {
    FontId::proportional(tamanho)
}

pub fn forte(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name("forte".into()))
}

pub fn aplicar(ctx: &Context) {
    ctx.set_fonts(fontes());
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|estilo| {
        estilo.text_styles = [
            (TextStyle::Small, normal(13.0)),
            (TextStyle::Body, normal(15.0)),
            (TextStyle::Button, normal(15.0)),
            (TextStyle::Heading, forte(26.0)),
            (TextStyle::Monospace, normal(15.0)),
        ]
        .into();
        estilo.spacing.item_spacing = vec2(8.0, 6.0);
        estilo.spacing.button_padding = vec2(12.0, 6.0);
        estilo.spacing.interact_size.y = 30.0;
        estilo.spacing.icon_width = 18.0;
        estilo.interaction.selectable_labels = false;
        estilo.visuals = visuais();
    });
}

fn fontes() -> FontDefinitions {
    let regular = include_bytes!("../../fontes/AtkinsonHyperlegibleNext-Regular.ttf").as_slice();
    let bold = include_bytes!("../../fontes/AtkinsonHyperlegibleNext-Bold.ttf").as_slice();
    let mut f = FontDefinitions::empty();
    f.font_data.insert("normal".into(), Arc::new(FontData::from_static(regular)));
    f.font_data.insert("forte".into(), Arc::new(FontData::from_static(bold)));
    f.families.insert(FontFamily::Proportional, vec!["normal".into()]);
    f.families.insert(FontFamily::Monospace, vec!["normal".into()]);
    f.families.insert(FontFamily::Name("forte".into()), vec!["forte".into()]);
    f
}

fn visuais() -> Visuals {
    let mut v = Visuals::dark();
    v.panel_fill = FUNDO;
    v.window_fill = CAMPO;
    v.window_stroke = Stroke::new(1.0, LINHA);
    v.window_corner_radius = RAIO;
    v.menu_corner_radius = RAIO;
    v.popup_shadow = Shadow::NONE;
    v.extreme_bg_color = CAMPO;
    v.weak_text_color = Some(APAGADO);
    v.selection.bg_fill = LINHA;
    v.selection.stroke = Stroke::new(2.0, TEXTO);
    let w = &mut v.widgets;
    for (estado, fundo) in [
        (&mut w.noninteractive, FUNDO),
        (&mut w.inactive, CAMPO),
        (&mut w.hovered, CAMPO_ATIVO),
        (&mut w.active, LINHA),
        (&mut w.open, CAMPO_ATIVO),
    ] {
        estado.bg_fill = fundo;
        estado.weak_bg_fill = fundo;
        estado.bg_stroke = Stroke::NONE;
        estado.fg_stroke = Stroke::new(1.5, TEXTO);
        estado.corner_radius = RAIO;
        estado.expansion = 0.0;
    }
    v
}
