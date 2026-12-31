//! Datas como as pessoas escrevem: "25/12", "25/12/2027" ou "20/12 a 05/01".

use std::collections::BTreeSet;

use jiff::{ToSpan, civil::Date};

const MESES: [&str; 12] =
    ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
const SEMANA: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

pub fn mes(mes: i8) -> &'static str {
    MESES[mes as usize - 1]
}

/// `dia` vai de 0 (domingo) a 6 (sábado).
pub fn semana(dia: i8) -> &'static str {
    SEMANA[dia as usize]
}

/// "25 dez", com o ano só quando ele não é o atual.
pub fn curta(dia: Date, hoje: Date) -> String {
    let texto = format!("{} {}", dia.day(), mes(dia.month()));
    if dia.year() == hoje.year() { texto } else { format!("{texto} {}", dia.year()) }
}

/// "hoje", "amanhã" ou "sáb, 2 jan".
pub fn relativa(dia: Date, hoje: Date) -> String {
    if dia == hoje {
        "hoje".into()
    } else if dia == hoje + 1.day() {
        "amanhã".into()
    } else {
        let semana = semana(dia.weekday().to_sunday_zero_offset());
        format!("{semana}, {} {}", dia.day(), mes(dia.month()))
    }
}

/// Lê um dia ou um período. Sem o ano, vale a próxima vez que a data acontecer.
pub fn ler_periodo(texto: &str, hoje: Date) -> Result<(Date, Date), &'static str> {
    let texto = texto.trim().to_lowercase();
    let (inicio, fim) = match texto.split_once(" a ").or_else(|| texto.split_once('-')) {
        Some((inicio, fim)) => (inicio, Some(fim)),
        None => (texto.as_str(), None),
    };
    let inicio = ler(inicio, hoje)?;
    let fim = fim.map_or(Ok(inicio), |fim| ler(fim, inicio))?;
    if inicio < hoje {
        return Err("Essa data já passou.");
    }
    if fim < inicio {
        return Err("O período termina antes de começar.");
    }
    if fim > inicio + 366.days() {
        return Err("O período pode ter no máximo um ano.");
    }
    Ok((inicio, fim))
}

fn ler(texto: &str, a_partir_de: Date) -> Result<Date, &'static str> {
    const FORMATO: &str = "Use o formato 25/12 ou 20/12 a 05/01.";
    let partes: Vec<i16> = texto
        .split('/')
        .map(|p| p.trim().parse())
        .collect::<Result<_, _>>()
        .map_err(|_| FORMATO)?;
    let montar = |ano: i16, mes: i16, dia: i16| {
        Date::new(ano, i8::try_from(mes).ok()?, i8::try_from(dia).ok()?).ok()
    };
    match partes[..] {
        // Até 8 anos à frente, por causa de 29/02 (2100 não é bissexto).
        [dia, mes] => (0..=8)
            .filter_map(|n| montar(a_partir_de.year() + n, mes, dia))
            .find(|data| *data >= a_partir_de)
            .ok_or("Essa data não existe."),
        [dia, mes, ano] => {
            let ano = if ano < 100 { 2000 + ano } else { ano };
            montar(ano, mes, dia).ok_or("Essa data não existe.")
        }
        _ => Err(FORMATO),
    }
}

/// Junta dias seguidos em períodos, em ordem.
pub fn periodos(dias: &BTreeSet<Date>) -> Vec<(Date, Date)> {
    let mut lista: Vec<(Date, Date)> = Vec::new();
    for &dia in dias {
        match lista.last_mut() {
            Some((_, fim)) if *fim + 1.day() == dia => *fim = dia,
            _ => lista.push((dia, dia)),
        }
    }
    lista
}

pub fn dias_entre(inicio: Date, fim: Date) -> impl Iterator<Item = Date> {
    inicio.series(1.day()).take_while(move |dia| *dia <= fim)
}

#[cfg(test)]
mod testes {
    use super::*;
    use jiff::civil::date;

    const HOJE: Date = date(2026, 12, 31);

    #[test]
    fn le_dias_e_periodos() {
        for (texto, inicio, fim) in [
            ("31/12", HOJE, HOJE),
            ("1/1", date(2027, 1, 1), date(2027, 1, 1)),
            (" 25/12 ", date(2027, 12, 25), date(2027, 12, 25)),
            ("25/12/2028", date(2028, 12, 25), date(2028, 12, 25)),
            ("25/12/28", date(2028, 12, 25), date(2028, 12, 25)),
            ("20/12 a 05/01", date(2027, 12, 20), date(2028, 1, 5)),
            ("10/07 A 20/07", date(2027, 7, 10), date(2027, 7, 20)),
            ("10/07-20/07", date(2027, 7, 10), date(2027, 7, 20)),
            ("29/02", date(2028, 2, 29), date(2028, 2, 29)),
        ] {
            assert_eq!(ler_periodo(texto, HOJE), Ok((inicio, fim)), "{texto}");
        }
    }

    #[test]
    fn recusa_o_que_nao_e_data() {
        for texto in [
            "",
            "natal",
            "25",
            "31/02",
            "32/01",
            "1/13",
            "0/0",
            "1/2/3/4",
            "25/12/2020",
            "10/05/2027 a 01/05/2027",
            "300/1",
            "1/1/2027 a 1/1/2030",
            "1/1/99999",
        ] {
            assert!(ler_periodo(texto, HOJE).is_err(), "{texto}");
        }
    }

    #[test]
    fn junta_dias_seguidos() {
        let dias = [date(2026, 12, 31), date(2027, 1, 1), date(2027, 1, 3)].into();
        assert_eq!(
            periodos(&dias),
            [(date(2026, 12, 31), date(2027, 1, 1)), (date(2027, 1, 3), date(2027, 1, 3))]
        );
        assert_eq!(dias_entre(HOJE, date(2027, 1, 2)).count(), 3);
    }
}
