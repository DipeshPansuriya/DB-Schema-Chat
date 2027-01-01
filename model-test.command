#!/bin/sh
# Test local Ollama models on the sample databases, and check the app against its reference. Double-click for a menu, or:
#   ./model-test.command --list
#   ./model-test.command qwen35-2b qwen25coder-15b --set shop --max-output 512
#   ./model-test.command --check-engine
#   ./model-test.command --record-prompts                    (writes samples/prompt-parity/<commit>.json)
#   ./model-test.command --compare-prompts <commit-a> <commit-b>
#   ./model-test.command --check-references
#   ./model-test.command <model> --no-connection            (schema file only, no connection; see --help)
#   ./model-test.command --http-parity                       (gate 1: same calls, reference and app)
#   ./model-test.command --store-compat                      (gate 2: the reference's data folder in the app)
#   ./model-test.command --help
# The app under test is --commit (default HEAD, the Rust app; the .NET prototype is dotnet-final). Results: docs/analysis/local-models-*.
cd "$(dirname "$0")" || exit 1
PATH="$PATH:/usr/local/bin:/opt/homebrew/bin:/usr/local/share/dotnet:$HOME/.cargo/bin"
python3 -B samples/model_test.py "$@"
status=$?
if [ $# -eq 0 ] && [ -t 0 ]; then
    printf 'Press Enter to close. '
    read -r _
fi
exit $status
