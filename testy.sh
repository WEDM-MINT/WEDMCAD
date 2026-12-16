#!/bin/bash
# Wszystkie testy WEDMCAD (pierwsze uruchomienie buduje biblioteki i trwa kilka minut).
set -e
cd "$(dirname "$0")"
cargo test --quiet --workspace
