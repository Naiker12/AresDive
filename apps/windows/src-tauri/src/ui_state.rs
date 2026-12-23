// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UiState { Idle, Listening, Thinking, Working, Waiting, Paused, Error, Done }

pub fn from_phase(phase: &str, paused: bool) -> Option<UiState> {
    if paused && matches!(phase, "awaiting_confirmation" | "interpreting" | "acting" | "proposing" | "verifying") {
        return Some(UiState::Paused);
    }
    match phase {
        "idle" | "stopped" => Some(UiState::Idle),
        "listening" | "session" | "transcribing" => Some(UiState::Listening),
        "interpreting" => Some(UiState::Thinking),
        "proposing" | "acting" | "verifying" => Some(UiState::Working),
        "awaiting_confirmation" => Some(UiState::Waiting),
        "paused" => Some(UiState::Paused),
        "error" => Some(UiState::Error),
        "done" => Some(UiState::Done),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_lifecycle_and_keeps_pause_distinct_from_confirmation() {
        let phases = ["idle", "listening", "transcribing", "interpreting", "proposing", "awaiting_confirmation", "acting", "done", "error", "stopped"];
        let states: Vec<_> = phases.into_iter().map(|p| from_phase(p, false).unwrap()).collect();
        assert_eq!(states, [UiState::Idle, UiState::Listening, UiState::Listening, UiState::Thinking, UiState::Working, UiState::Waiting, UiState::Working, UiState::Done, UiState::Error, UiState::Idle]);
        assert_eq!(from_phase("awaiting_confirmation", true), Some(UiState::Paused));
        assert_eq!(from_phase("unknown", false), None);
    }
}
