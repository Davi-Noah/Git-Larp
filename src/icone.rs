use egui::IconData;

pub fn janela() -> IconData {
    ler(include_bytes!("../icones/128.png"))
}

#[cfg(target_os = "linux")]
pub fn bandeja_22(apagado: bool) -> IconData {
    bandeja(include_bytes!("../icones/bandeja-22.png"), apagado)
}

pub fn bandeja_44(apagado: bool) -> IconData {
    bandeja(include_bytes!("../icones/bandeja-44.png"), apagado)
}

fn ler(png: &[u8]) -> IconData {
    eframe::icon_data::from_png_bytes(png).expect("o ícone embutido é um PNG válido")
}

/// Pausado ou com problema, o ícone perde a cor.
fn bandeja(png: &[u8], apagado: bool) -> IconData {
    let mut icone = ler(png);
    if apagado {
        for [r, g, b, _] in icone.rgba.as_chunks_mut::<4>().0 {
            let cinza = ((u32::from(*r) * 3 + u32::from(*g) * 6 + u32::from(*b)) / 10) as u8;
            (*r, *g, *b) = (cinza, cinza, cinza);
        }
    }
    icone
}

#[test]
fn os_icones_embutidos_abrem() {
    assert_eq!(janela().width, 128);
    assert_eq!(bandeja_44(true).height, 44);
}
