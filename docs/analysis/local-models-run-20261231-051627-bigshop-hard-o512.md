# Local model test run 2026-12-31 05:16

App commit 2f1bd19. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-hard: qwen3.5:2b-q4_K_M

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 3 | J4, R1, A3 |
| Should have asked, did not | 3 | U3, U4, U5 |
| Blocked by the guard | 21 | J1, J2, F1, F3, F4, M1, M2, M3, W1, W3, W4, R2, A1, A2, P1, P2, C1, C2, S1, S2, N2 |
| Output the app could not use | 1 | X2 |
| Database error after retry | 8 | F2, W2, R3, P3, X1, N1, U1, U2 |

- Seconds per question: median 7.9, max 12.9 (first: 9.2; the model was already loaded).
- Prompt tokens per model call: median 1482, max 1946; context 8192. Prompt characters max 6765.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## bigshop-hard: qwen2.5-coder:1.5b

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 8 | M2, W3, A1, A3, X1, X2, N1, N2 |
| Should have asked, did not | 4 | U2, U3, U4, U5 |
| Blocked by the guard | 18 | J1, J2, J4, F1, F2, F3, F4, M1, W1, W4, R1, R3, A2, P3, C1, S1, S2, U1 |
| Output the app could not use | 1 | R2 |
| Database error after retry | 5 | M3, W2, P1, P2, C2 |

- Seconds per question: median 12.2, max 18.4 (first: 13.1; the model was already loaded).
- Prompt tokens per model call: median 2514, max 2557; context 8192. Prompt characters max 9085.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
