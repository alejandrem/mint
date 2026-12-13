//! Auditoría automática de la superficie `unsafe` (issue #20):
//! - Solo puede aparecer en `src/fondos/runtime/`, más las excepciones
//!   documentadas (`src/fondos/windows.rs::set_static_image`, el lector de
//!   batería en `src/miniconsultas/bateria`, el synth WinMM en
//!   `src/musica/midi.rs`, el reloj del sistema en
//!   `src/miniconsultas/fecha_hora` y el cliente WinHTTP de
//!   `src/miniconsultas/clima`).
//! - Cada bloque `unsafe { ... }` mide como máximo 15 líneas.
//! - Cada ocurrencia lleva un comentario `SAFETY:` (o doc `///`) cerca.

use std::{fs, path::PathBuf};

const MAX_UNSAFE_BLOCK_LINES: usize = 15;
const ALLOWED_OUTSIDE_RUNTIME: [&str; 5] = [
    "src/fondos/windows.rs",
    "src/miniconsultas/bateria/mod.rs",
    "src/musica/midi.rs",
    "src/miniconsultas/fecha_hora.rs",
    "src/miniconsultas/clima.rs",
];

fn rust_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("src dir") {
        let entry = entry.expect("src entry");
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

fn unsafe_block_len(lines: &[String], start: usize) -> usize {
    let mut depth = 0i32;
    for (offset, line) in lines[start..].iter().enumerate() {
        for ch in line.chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        if depth <= 0 {
            return offset + 1;
        }
    }
    lines.len() - start
}

#[test]
fn unsafe_queda_confinado_documentado_y_en_bloques_chicos() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&manifest.join("src"), &mut files);
    assert!(!files.is_empty());

    let mut violations = Vec::new();
    for file in &files {
        let relative = file
            .strip_prefix(&manifest)
            .expect("src file under manifest")
            .to_string_lossy()
            .replace('\\', "/");
        let in_runtime = relative.starts_with("src/fondos/runtime/");
        let allowed_exception = ALLOWED_OUTSIDE_RUNTIME.contains(&relative.as_str());
        let text = fs::read_to_string(file).expect("read rust file");
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();

        for (index, line) in lines.iter().enumerate() {
            if is_comment(line) || !line.contains("unsafe") {
                continue;
            }
            if !in_runtime && !allowed_exception {
                violations.push(format!(
                    "{relative}:{} fuera de runtime/: {line}",
                    index + 1
                ));
                continue;
            }
            // SAFETY cercano: en las 6 líneas previas debe haber un
            // comentario SAFETY: o un doc /// que cubre la función.
            let window_start = index.saturating_sub(6);
            let covered = lines[window_start..index]
                .iter()
                .any(|prev| prev.contains("SAFETY:") || prev.trim_start().starts_with("///"));
            if !covered {
                violations.push(format!(
                    "{relative}:{} sin comentario SAFETY cercano: {line}",
                    index + 1
                ));
            }
            if line.contains("unsafe {") {
                let len = unsafe_block_len(&lines, index);
                if len > MAX_UNSAFE_BLOCK_LINES {
                    violations.push(format!(
                        "{relative}:{} bloque unsafe de {len} líneas (máx {MAX_UNSAFE_BLOCK_LINES})",
                        index + 1
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "superficie unsafe fuera de confinamiento:\n{}",
        violations.join("\n")
    );
}
