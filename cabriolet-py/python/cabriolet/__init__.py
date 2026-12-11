"""Microsoft CAB reader backed by the Rust cabriolet engine."""

from cabriolet._native import Cabinet, detect  # noqa: F401

__all__ = ["Cabinet", "detect"]
