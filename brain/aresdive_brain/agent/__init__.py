# Copyright (c) 2026 Naiker Codes (https://naiker.codes)
# SPDX-License-Identifier: MIT
"""Structured agent loop helpers: tool schema, prompts, streaming and checks."""
from .loop import BatchStreamProcessor, BatchStreamResult
from .prompts import AGENT_SYSTEM_PROMPT
from .screenshot import estimated_image_tokens, is_pure_non_visual, turn_wants_screenshot
from .streaming import StreamingActionScanner
from .tools import EXECUTE_BATCH_TOOL, SUPPORTED_OPS, batch_action_to_line, validate_url
from .verify import check_expect, search_terms

__all__ = [
    "AGENT_SYSTEM_PROMPT",
    "BatchStreamProcessor",
    "BatchStreamResult",
    "EXECUTE_BATCH_TOOL",
    "SUPPORTED_OPS",
    "StreamingActionScanner",
    "batch_action_to_line",
    "check_expect",
    "estimated_image_tokens",
    "is_pure_non_visual",
    "search_terms",
    "turn_wants_screenshot",
    "validate_url",
]
