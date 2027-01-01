# Local model test run 2027-01-01 08:55

App commit 0318c6d. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views off, limit none, mode no connection.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

Mode: no connection. The app had only a schema file and ran nothing; this test ran each SQL it gave as not_run,
as the read-only account, in a read-only transaction with the time and row limit of a run.

## bigshop-hard: qwen2.5-coder:1.5b (no connection)

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Wrong result | 6 | R2, A3, X1, X2, N1, N2 |
| Should have asked, did not | 3 | U2, U3, U5 |
| Blocked by the guard | 19 | J1, J2, J4, F1, F2, F3, F4, M1, W1, W4, R1, R3, A1, A2, P3, S1, S2, U1, U4 |
| Database error after retry | 8 | M2, M3, W2, W3, P1, P2, C1, C2 |

- Seconds per question: median 12.6, max 20.4 (first: 19.0; the model was already loaded).
- Prompt tokens per model call: median 2514, max 2557; context 8192. Prompt characters max 9085.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-hard: qwen3.5:2b-q4_K_M (no connection)

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Wrong result | 4 | R1, A1, A3, N1 |
| Should have asked, did not | 2 | U3, U5 |
| Blocked by the guard | 20 | J1, J2, J4, F1, F2, F3, M1, M2, W1, W3, W4, R2, A2, P1, P2, C1, C2, S1, S2, N2 |
| Database error after retry | 10 | F4, M3, W2, R3, P3, X1, X2, U1, U2, U4 |

- Seconds per question: median 10.6, max 33.2 (first: 11.5; the model was already loaded).
- Prompt tokens per model call: median 1482, max 1946; context 8192. Prompt characters max 6765.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
