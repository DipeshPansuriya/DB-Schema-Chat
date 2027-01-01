# Local model test run 2027-01-01 13:14

App commit 04e5b9f. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, views off, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-hard: qwen2.5-coder:1.5b

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 7 | W3, R2, A3, X1, X2, N1, N2 |
| Should have asked, did not | 4 | U1, U2, U3, U5 |
| Blocked by the guard | 17 | J1, J2, J4, F1, F2, F3, F4, M1, W1, W4, R1, R3, A2, P3, S1, S2, U4 |
| Output the app could not use | 1 | A1 |
| Database error after retry | 7 | M2, M3, W2, P1, P2, C1, C2 |

- Seconds per question: median 16.2, max 23.9 (first: 19.9; the model was already loaded).
- Prompt tokens per model call: median 2730, max 2950; context 8192. Prompt characters max 9085.
- Repair attempts used on 25 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-hard: qwen3.5:2b-q4_K_M

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 5 | R1, A3, P3, N1, N2 |
| Should have asked, did not | 2 | U3, U5 |
| Blocked by the guard | 20 | J1, J2, J4, F1, F2, F3, M1, W1, W3, W4, R2, R3, A2, P1, P2, C1, C2, S1, S2, U1 |
| Output the app could not use | 1 | M3 |
| Database error after retry | 8 | F4, M2, W2, A1, X1, X2, U2, U4 |

- Seconds per question: median 16.6, max 31.8 (first: 25.1; the model was already loaded).
- Prompt tokens per model call: median 1719, max 2368; context 8192. Prompt characters max 6765.
- Repair attempts used on 30 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 6 minutes from now
