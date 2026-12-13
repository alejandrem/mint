use std::process::{Command, Output};

fn run_mint(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mint"))
        .args(args)
        .output()
        .expect("Mint binary should start")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn help_lists_the_query_tools() {
    let output = run_mint(&["--help"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    for command in ["hora", "fecha", "fecha-hora", "bateria", "clima"] {
        assert!(text.contains(command), "falta {command} en:\n{text}");
    }
}

#[test]
fn unknown_command_still_errors_with_help() {
    let output = run_mint(&["comando-que-no-existe"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("comando desconocido: comando-que-no-existe"),
        "{}",
        stderr(&output)
    );
    assert!(stdout(&output).contains("COMANDOS:"), "{}", stdout(&output));
}

#[cfg(windows)]
#[test]
fn hora_fecha_y_bateria_print_real_values() {
    let hora = run_mint(&["hora"]);
    assert!(hora.status.success(), "{}", stderr(&hora));
    let hora = stdout(&hora);
    let hora = hora.trim();
    assert_eq!(hora.len(), 8, "hora debe ser HH:MM:SS: {hora}");
    assert_eq!(&hora[2..3], ":", "{hora}");
    assert_eq!(&hora[5..6], ":", "{hora}");

    let fecha = run_mint(&["fecha"]);
    let fecha = stdout(&fecha);
    let fecha = fecha.trim();
    assert_eq!(fecha.len(), 10, "fecha debe ser AAAA-MM-DD: {fecha}");
    assert_eq!(&fecha[4..5], "-", "{fecha}");
    assert_eq!(&fecha[7..8], "-", "{fecha}");

    let ambas = run_mint(&["fecha-hora"]);
    assert!(ambas.status.success(), "{}", stderr(&ambas));
    let ambas = stdout(&ambas);
    assert_eq!(ambas.trim().len(), 19, "fecha-hora: {ambas}");

    let bateria = run_mint(&["bateria"]);
    assert!(bateria.status.success(), "{}", stderr(&bateria));
    let bateria = stdout(&bateria);
    assert!(
        bateria.contains('%') || bateria.contains("sin batería"),
        "{bateria}"
    );
}

/// Clima real contra Open-Meteo: requiere red y geolocalización por IP,
/// por eso va ignorado en la suite normal.
#[test]
#[ignore = "requiere red e internet (Open-Meteo / ip-api)"]
fn clima_real_consulta_open_meteo() {
    let output = run_mint(&["clima"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.starts_with("Clima:"), "{text}");
    assert!(text.contains("°C"), "{text}");
}
