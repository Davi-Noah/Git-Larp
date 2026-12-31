use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use std::{path::Path, thread, time::Duration};

use git_larp::{
    caminhos::Caminhos,
    config::Config,
    janela::{Janela, aplicar_estilo},
    persona::Persona,
};
use jiff::{ToSpan, ZonedDateTime, civil::Date};

/// Uma janela recém-instalada, em uma pasta temporária.
fn abrir(mudar: impl FnOnce(&mut Config)) -> Harness<'static, Janela> {
    let pasta = tempfile::tempdir().unwrap().keep();
    let mut janela = Janela::nova(caminhos(&pasta));
    janela.config.seed = "teste".into();
    mudar(&mut janela.config);
    montar(janela)
}

fn caminhos(pasta: &Path) -> Caminhos {
    Caminhos {
        pasta: pasta.join("larp"),
        // No Windows é uma chave do registro, só dos testes.
        inicio_automatico: if cfg!(windows) {
            r"Software\git-larp-teste-janela".into()
        } else {
            pasta.join("autostart")
        },
        programa: "git".into(),
    }
}

fn montar(janela: Janela) -> Harness<'static, Janela> {
    let mut h = Harness::builder()
        .with_size(vec2(940.0, 730.0))
        .with_context_setup(aplicar_estilo)
        .build_ui_state(|ui, janela: &mut Janela| janela.desenhar(ui), janela);
    h.run_steps(3);
    h
}

/// Clica em um número, digita outro por cima e confirma.
fn trocar(h: &mut Harness<Janela>, de: &str, para: &str) {
    h.get_by_value(de).click();
    h.run_steps(2);
    h.event(egui::Event::Text(para.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

#[test]
fn escolher_persona_sortear_e_marcar_inicio() {
    let mut h = abrir(|_| {});
    h.get_by_value("Estagiário").click();
    h.run_steps(3);
    h.get_by_label_contains("Sênior").click();
    h.run_steps(3);
    assert_eq!(h.state().config.persona, Persona::Senior);

    h.get_by_label("Sortear outros dias").click();
    h.run_steps(3);
    assert_ne!(h.state().config.seed, "teste");

    h.get_by_label("Abrir junto com o computador").click();
    h.run_steps(3);
    assert!(!h.state().iniciar_com_o_pc);
}

#[test]
fn digitar_nos_numeros_muda_a_config_e_a_previsao() {
    let mut h = abrir(|_| {});
    trocar(&mut h, "8", "12");
    trocar(&mut h, "09:00", "10:30");
    assert_eq!(h.state().config.max, 12);
    assert_eq!(h.state().config.inicio, 10 * 60 + 30);
    trocar(&mut h, "15%", "100");
    assert_eq!(h.state().config.folga, 100);
    assert_eq!(h.state().total_previsto(), 0);
    h.get_by_label("Nenhum. Assim ninguém vai acreditar.");
}

#[test]
fn valores_fora_do_limite_sao_ajustados_e_texto_invalido_e_ignorado() {
    let mut h = abrir(|c| (c.min, c.max) = (3, 7));
    trocar(&mut h, "7", "99");
    assert_eq!(h.state().config.max, 30);
    trocar(&mut h, "30", "1");
    assert_eq!(h.state().config.max, 3, "o máximo não passa para baixo do mínimo");
    trocar(&mut h, "23:00", "08:00");
    assert_eq!(h.state().config.fim, 9 * 60 + 1, "o fim fica depois do início");
    trocar(&mut h, "09:00", "abc");
    assert_eq!(h.state().config.inicio, 9 * 60);
}

/// Nada pode passar da borda, nem na menor janela e com os textos mais longos.
#[test]
fn tudo_cabe_na_largura_da_janela() {
    for largura in [760.0, 940.0, 1400.0] {
        let mut h = abrir(|c| {
            (c.min, c.max, c.folga) = (29, 30, 100);
            c.persona = Persona::SextaFeira;
        });
        h.set_size(vec2(largura, 730.0));
        h.run_steps(4);
        for no in ["Sortear outros dias", "Procurar", "Bloquear", "Começar a fingir", "sáb"] {
            let r = h.get_by_label(no).rect();
            assert!(r.left() >= 31.0 && r.right() <= largura - 31.0, "{no} em {largura}: {r:?}");
        }
        for valor in ["09:00", "23:00", "100%"] {
            assert!(h.get_by_value(valor).rect().right() <= largura - 31.0, "{valor} em {largura}");
        }
    }
}

#[test]
fn botoes_de_mais_e_menos_andam_de_passo_em_passo_e_param_no_limite() {
    let mut h = abrir(|c| (c.min, c.max, c.inicio) = (1, 2, 9 * 60 + 10));
    let clicar = |h: &mut Harness<Janela>, sinal: &str, n: usize| {
        h.get_all_by_label(sinal).nth(n).unwrap().click();
        h.run_steps(3);
    };
    clicar(&mut h, "+", 0);
    clicar(&mut h, "+", 0);
    assert_eq!(h.state().config.min, 2, "o mínimo não passa do máximo");
    clicar(&mut h, "+", 2);
    assert_eq!(h.state().config.inicio, 9 * 60 + 30);
    clicar(&mut h, "−", 2);
    assert_eq!(h.state().config.inicio, 9 * 60);
    clicar(&mut h, "+", 3);
    clicar(&mut h, "+", 3);
    assert_eq!(h.state().config.fim, 24 * 60 - 1);
}

#[test]
fn dia_da_semana_liga_e_desliga() {
    let mut h = abrir(|_| {});
    let antes = h.state().total_previsto();
    h.get_by_label("dom").click();
    h.run_steps(3);
    assert!(h.state().config.semana_bloqueada.contains(&0));
    assert!(h.state().total_previsto() < antes);
    h.get_by_label("dom").click();
    h.run_steps(3);
    assert_eq!(h.state().total_previsto(), antes);
}

#[test]
fn bloquear_digitando_a_data_e_liberar_pela_lista() {
    let mut h = abrir(|_| {});
    let digitar = |h: &mut Harness<Janela>, texto: &str| {
        h.get_by_label("Clique ou arraste no gráfico, ou digite a data").click();
        h.get_all_by_role(egui::Role::TextInput).last().unwrap().click();
        h.run_steps(2);
        h.event(Event::Text(texto.into()));
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(3);
    };
    digitar(&mut h, "20/06 a 25/06");
    assert_eq!(h.state().config.datas_bloqueadas.len(), 6);
    h.get_by_label("Liberar").click();
    h.run_steps(3);
    assert!(h.state().config.datas_bloqueadas.is_empty());

    digitar(&mut h, "31/02");
    h.get_by_label("Essa data não existe.");
    assert!(h.state().config.datas_bloqueadas.is_empty());
}

#[test]
fn clicar_e_arrastar_no_grafico_bloqueia_e_libera() {
    let mut h = abrir(|_| {});
    let hoje = ZonedDateTime::now().date();
    let domingo = hoje - i64::from(hoje.weekday().to_sunday_zero_offset()).days();
    let grafico = h.get_by_label("Commits do próximo ano").rect();
    let passo = (grafico.width() - 32.0 + 3.0) / 53.0;
    let ponto = |semana: f32, dia: f32| {
        grafico.min + vec2(32.0 + (semana + 0.4) * passo, 22.0 + (dia + 0.4) * passo)
    };
    let dia = |semana: i64, dia: i64| -> Date { domingo + (semana * 7 + dia).days() };
    let bloqueadas =
        |h: &Harness<Janela>| h.state().config.datas_bloqueadas.iter().copied().collect::<Vec<_>>();

    arrastar(&mut h, ponto(10.0, 2.0), ponto(10.0, 2.0));
    assert_eq!(bloqueadas(&h), [dia(10, 2)]);
    arrastar(&mut h, ponto(10.0, 2.0), ponto(10.0, 2.0));
    assert!(bloqueadas(&h).is_empty());

    // De trás para a frente, atravessando semanas.
    arrastar(&mut h, ponto(22.0, 1.0), ponto(20.0, 3.0));
    assert_eq!(bloqueadas(&h).len(), 13);
    assert_eq!(bloqueadas(&h)[0], dia(20, 3));
    assert_eq!(bloqueadas(&h)[12], dia(22, 1));

    // Soltar fora do gráfico vale até a borda, e nunca antes de hoje.
    h.state_mut().config.datas_bloqueadas.clear();
    arrastar(&mut h, ponto(1.0, 0.0), ponto(-5.0, -5.0));
    assert_eq!(bloqueadas(&h)[0], hoje);
    assert_eq!(*bloqueadas(&h).last().unwrap(), dia(1, 0));
}

fn arrastar(h: &mut Harness<Janela>, de: Pos2, para: Pos2) {
    let botao = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(Event::PointerMoved(de));
    h.step();
    h.event(botao(de, true));
    h.step();
    if de != para {
        for passo in 1..=4 {
            h.event(Event::PointerMoved(de + (para - de) * (passo as f32 / 4.0)));
            h.step();
        }
    }
    h.event(botao(para, false));
    h.run_steps(3);
}

/// Do primeiro clique até a config salva, com um repo de verdade.
#[test]
fn comecar_confere_avisa_e_salva() {
    let pasta = tempfile::tempdir().unwrap();
    let repo = pasta.path().join("repo");
    let git = |args: &[&str]| {
        let saida = std::process::Command::new("git").arg("-C").arg(&repo).args(args).output();
        String::from_utf8(saida.unwrap().stdout).unwrap().trim().to_owned()
    };
    std::fs::create_dir(&repo).unwrap();
    git(&["init", "-q"]);
    let caminhos = caminhos(pasta.path());
    let mut h = montar(Janela::nova(caminhos.clone()));
    let clicar = |h: &mut Harness<Janela>, botao: &str| {
        h.get_by_label(botao).click();
        h.run_steps(3);
        for _ in 0..100 {
            if h.query_by_label("Conferindo...").is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
            h.run_steps(1);
        }
        h.run_steps(2);
    };

    h.state_mut().config.email = "fulano@exemplo.com".into();
    clicar(&mut h, "Começar a fingir");
    h.get_by_label("Escolha a pasta do repositório.");

    h.state_mut().config.repo = repo.display().to_string();
    h.run_steps(2);
    clicar(&mut h, "Começar a fingir");
    h.get_by_label_contains("não tem remoto");
    assert_eq!(Config::ler(&caminhos), Ok(None), "só salva depois de a pessoa aceitar");

    // Trocar o email volta ao começo. Aceitar o aviso salva tudo.
    h.state_mut().config.email = "outro@exemplo.com".into();
    h.run_steps(2);
    clicar(&mut h, "Começar a fingir");
    clicar(&mut h, "Está certo, começar");
    let salva = Config::ler(&caminhos).unwrap().unwrap();
    assert_eq!(salva.email, "outro@exemplo.com");
    assert_eq!(git(&["config", "--local", "user.email"]), "outro@exemplo.com");
    assert!(git_larp::sistema::inicia_com_o_pc(&caminhos));

    // Mudar o ritmo salva direto, sem conferir de novo.
    assert!(!h.state().mudou());
    h.get_by_label("dom").click();
    h.run_steps(3);
    assert!(h.state().mudou());
    clicar(&mut h, "Salvar mudanças");
    assert!(Config::ler(&caminhos).unwrap().unwrap().semana_bloqueada.contains(&0));

    h.get_by_label("Pausar").click();
    h.run_steps(3);
    assert!(Config::ler(&caminhos).unwrap().unwrap().pausado);
    h.get_by_label("Continuar");

    // Reabrir mostra o que foi salvo.
    let h = montar(Janela::nova(caminhos));
    assert_eq!(h.state().config.email, "outro@exemplo.com");
    assert!(!h.state().mudou());
}

/// Digita letra por letra, como uma pessoa, nos dois campos de texto livre.
#[test]
fn digitar_o_email_e_a_pasta() {
    let mut h = abrir(|c| (c.email, c.repo) = ("antigo@exemplo.com".into(), String::new()));
    for (campo, texto) in [(1, "novo@exemplo.com"), (0, "/tmp/larp")] {
        h.get_all_by_role(egui::Role::TextInput).nth(campo).unwrap().click();
        h.run_steps(2);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run_steps(2);
        for letra in texto.chars() {
            h.event(Event::Text(letra.into()));
            h.run_steps(2);
        }
    }
    assert_eq!(h.state().config.email, "novo@exemplo.com");
    assert_eq!(h.state().config.repo, "/tmp/larp");
}
