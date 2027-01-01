# ADR 0001: Engine for the built-in local AI

Status: accepted for stage 1; stage 2 waits for an install approval. Date: 2026-12-30. State 2026-12-31: stage 1 is built in Rust (`LocalEngine` in `crates/dbsc-core/src/ai.rs`, Ollama in `crates/dbsc-ai/src/ollama.rs`); the `.cs` names below are the .NET prototype; stage 2 is not built.

**Answer first:** one interface, two stages. Now: the installed Ollama. Release: llama.cpp's `llama-server`, shipped with the app and run as a child process, after it passes the same measured test.

## Context
- Local models only, 1-2 GB, CPU only. The end user types no address or key and ideally installs nothing besides the app.
- Assumed target: Windows 10/11 x64, 4 cores, 8 GB; macOS Apple silicon second.
- Today the app already talks to Ollama with context size, thinking, schema, streaming and cancel (`Llm/OllamaProvider.cs`). The two approved models are installed there. No llama.cpp on this Mac.

## Options

| | Ollama (installed by the user, managed by the app) | `llama-server` bundled, child process | LLamaSharp, in-process |
|---|---|---|---|
| End-user steps | install Ollama, then pick a model | unzip or install the app, pick a model | same as bundled |
| Size added | Windows installer 2.1 GB, standalone zip 1.8 GB (carries NVIDIA libraries), at least 4 GB installed; macOS 199 MB | 28 MB Windows x64 CPU, 18 MB macOS arm64 (b13810) | 67 MB CPU backend package |
| Licence | MIT | MIT | MIT |
| A crash | separate process | separate process | takes the app down |
| Context, thinking, schema, stream, cancel | all, per request | all; context fixed at start; cancel on disconnect (from source) | all, but chat template and thinking are our code |
| Download with progress and checksum | built in | we write it (HTTP range + SHA-256, no package) | we write it |
| Version control | user's machine updates itself | pinned by us | pinned NuGet, trails llama.cpp |
| Offline promise | covers our app, not Ollama's own update checks or cloud features | covers everything | covers everything |
| New on this Mac | nothing | 18 MB binary + 2.4 GB of GGUF | NuGet packages + 2.4 GB of GGUF |

Also looked at (research): **Foundry Local** (curated model list limits our choice; native licence has a data-collection clause; controls unverified): rejected. **ONNX Runtime GenAI** (more plumbing, third-party model files), **LiteRT-LM** (no official .NET), **llamafile** (little over `llama-server`, Windows rename quirk): not chosen.

## Decision
1. `ILocalEngine` in the app; nothing else knows which engine runs.
2. Stage 1: `OllamaEngine`. It works today, the baseline is measured on it, and the question flow (the larger risk) can be built without waiting for an install.
3. Stage 2: `LlamaEngine`, default for release, once both GGUF files score no lower than on Ollama (within 1 question per set) and are no slower. Ollama stays as an Advanced choice for machines that already have it.
4. Not LLamaSharp: a native fault would end the app, new model architectures wait for a package release, and we would own template and thinking handling. Qwen3.5 on it is untested.

## Consequences
- We own download, checksum, process supervision and shipping updates of `llama-server` (stage 2).
- Stage 2 uses different model builds (Qwen3.5-2B GGUF is a third-party quantization by unsloth), so results are measured again.
- Unchecked: code signing and antivirus behaviour of a bundled binary, Visual C++ runtime need on Windows, speed of `llama-server` against Ollama on the same file.
- Way back: one setting, the Ollama engine stays in the code.

Sources read 2026-12-30: llama.cpp `tools/server/README.md` and server sources, release b13810; Ollama `docs/api.md`, `api/types.go`, https://docs.ollama.com/faq , https://docs.ollama.com/windows , release v0.40.26; `research/cross-check-mobile-models-and-github.md`.
