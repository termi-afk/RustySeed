"""Seed7 -> Rust backend package."""

from .codegen import CodegenError, generate_rust

__all__ = ["generate_rust", "CodegenError"]
