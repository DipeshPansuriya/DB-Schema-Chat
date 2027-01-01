# Local model test run 2026-12-31 02:11

App commit a9368fd. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-hard: qwen3.5:2b-q4_K_M

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 1 | P3 |
| Should have asked, did not | 2 | U2, U3 |
| Blocked by the guard | 18 | J1, J4, F4, M1, M2, M3, W1, W2, W3, W4, R1, A2, A3, P1, S1, X2, N1, N2 |
| Output the app could not use | 8 | F1, F2, F3, R2, P2, C1, C2, S2 |
| Database error after retry | 7 | J2, R3, A1, X1, U1, U4, U5 |

- Seconds per question: median 8.5, max 30.4 (first: 30.4; the model was already loaded).
- Prompt tokens per model call: median 5242, max 5290; context 8192. Prompt characters max 17583.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
