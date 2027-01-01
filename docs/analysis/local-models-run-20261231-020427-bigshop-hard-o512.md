# Local model test run 2026-12-31 02:04

App commit 0e33f7e. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-hard: qwen2.5-coder:1.5b

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 8 | M2, W3, A1, A3, X1, X2, N1, N2 |
| Should have asked, did not | 4 | U2, U3, U4, U5 |
| Blocked by the guard | 18 | J1, J2, J4, F1, F2, F3, F4, M1, W1, W4, R1, R3, A2, P3, C1, S1, S2, U1 |
| Output the app could not use | 1 | R2 |
| Database error after retry | 5 | M3, W2, P1, P2, C2 |

- Seconds per question: median 12.2, max 18.4 (first: 12.5; the model was already loaded).
- Prompt tokens per model call: median 2514, max 2557; context 8192. Prompt characters max 9085.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
