// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
//! Bind a single approved policy decision to a single isolated UIA action.
use crate::executor::{self, Action, Target, WorkerRequest};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone)]
pub(crate) struct Snapshot {
    pub target: Target,
    pub task: String,
    pub app: String,
    pub window: String,
    pub epoch: u64,
    pub elements: HashMap<u32, String>,
}

/// Only these validated Drive actions may arrive without a confirmation card
/// from the authenticated brain. A received card always takes precedence.
pub(crate) fn reversible(line: &str) -> bool {
    crate::open::is_launch(line)
        || ((line.starts_with("move ") || line.starts_with("scroll "))
            && crate::input::validate_command(line).is_ok())
}

pub(crate) fn execute_approved(
    snapshot: &Snapshot,
    command: &Value,
    approval: &mut Option<Value>,
    drive_mode: bool,
    pointer_speed: u16,
    document: Option<&std::path::Path>,
    cancelled: impl Fn() -> bool,
) -> Result<Option<Target>, &'static str> {
    if cancelled() {
        return Err("Tarea detenida.");
    }
    let accepted = approval.take();
    let line = command
        .get("line")
        .and_then(Value::as_str)
        .ok_or("Comando inválido.")?;
    let target = command.get("target").ok_or("Falta destino.")?;
    if command.get("task").and_then(Value::as_str) != Some(snapshot.task.as_str())
        || command.get("frame_epoch").and_then(Value::as_u64) != Some(snapshot.epoch)
        || target.get("device").and_then(Value::as_str) != Some("local-win")
        || target.get("app").and_then(Value::as_str) != Some(snapshot.app.as_str())
        || target.get("window").and_then(Value::as_str) != Some(snapshot.window.as_str())
        || match accepted {
            Some(card) => !crate::matches_approval(command, &card),
            None => !drive_mode || !reversible(line),
        }
    {
        return Err("La aprobación, el destino o la observación no coinciden.");
    }
    if drive_mode {
        if crate::open::is_launch(line) {
            snapshot.target.verify()?;
            return crate::open::launch(line, document, cancelled);
        }
        crate::input::validate_command(line).map_err(|_| "Acción no admitida en Drive.")?;
        // Never kill a child while it holds the mouse button. Run the bounded drag here.
        if line.starts_with("drag ") {
            snapshot.target.verify()?;
            return crate::input::execute_cancellable(
                snapshot.target.hwnd,
                line,
                pointer_speed,
                cancelled,
            )
            .map(|_| None)
            .map_err(|_| "Arrastre interrumpido.");
        }
        #[cfg(test)]
        return executor::handle_worker_request(WorkerRequest::Drive {
            target: snapshot.target,
            command: line.to_string(),
            pointer_speed,
        })
        .map(|_| None)
        .map_err(|_| {
            "Drive falló, se detuvo o agotó 15 segundos; revisa la ventana seleccionada."
        });
        #[cfg(not(test))]
        return executor::run_worker(
            WorkerRequest::Drive {
                target: snapshot.target,
                command: line.to_string(),
                pointer_speed,
            },
            cancelled,
        )
        .map(|_| None)
        .map_err(|_| {
            "Drive falló, se detuvo o agotó 15 segundos; revisa la ventana seleccionada."
        });
    }
    let (verb, arguments) = line.split_once(' ').ok_or("Comando inválido.")?;
    let (reference, action) = if verb == "type" {
        let (reference, encoded) = arguments.split_once(' ').ok_or("Falta texto.")?;
        let decoded: String = serde_json::from_str(encoded).map_err(|_| "Texto inválido.")?;
        (reference, Some(decoded))
    } else if verb == "press" {
        (arguments, None)
    } else {
        return Err("Acción no admitida.");
    };
    let index: u32 = reference
        .strip_prefix('#')
        .ok_or("Control no vinculado.")?
        .parse()
        .map_err(|_| "Control inválido.")?;
    let id = snapshot
        .elements
        .get(&index)
        .ok_or("Control fuera de la observación.")?;
    if cancelled() {
        return Err("Tarea detenida.");
    }
    let action = match action {
        Some(text) => Action::SetText {
            id: id.clone(),
            text,
        },
        None => Action::Invoke { id: id.clone() },
    };
    #[cfg(test)]
    {
        let _ = cancelled;
        executor::handle_worker_request(WorkerRequest::Execute {
            target: snapshot.target,
            index,
            expected_id: id.clone(),
            action,
        })
        .map(|_| None)
        .map_err(|_| "Falló la operación UIA.")
    }
    #[cfg(not(test))]
    {
        executor::run_worker(
            WorkerRequest::Execute {
                target: snapshot.target,
                index,
                expected_id: id.clone(),
                action,
            },
            cancelled,
        )
        .map(|_| None)
        .map_err(|_| "UIA falló, se detuvo o agotó 15 segundos; revisa el estado de la ventana.")
    }
}

#[test]
fn reversible_actions_exclude_clicks_text_and_arbitrary_launches() {
    assert!(reversible("move -40 2"));
    assert!(reversible("scroll 20 30 0 -1"));
    for line in [
        "double 20 30",
        "drag 1 2 3 4",
        "click 20 30",
        "press ENTER",
        "move 1",
        r#"open_app "cmd.exe""#,
        r#"focus_window "navegador""#,
        r#"read_file "f1""#,
        r#"remember "prefiero oscuro""#,
        r#"forget "oscuro""#,
    ] {
        assert!(!reversible(line));
    }
}
