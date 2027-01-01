# Local model test run 2026-12-31 02:01

App commit a9368fd. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-hard: qwen2.5-coder:1.5b

**0 correct of 36 asked** (set has 36 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 7 | M2, R2, R3, A3, C2, X2, N2 |
| Should have asked, did not | 3 | U1, U2, U5 |
| Blocked by the guard | 19 | J1, J2, J4, F1, F2, F4, M1, W1, W2, W4, R1, A2, P3, S1, S2, X1, N1, U3, U4 |
| Output the app could not use | 1 | A1 |
| Database error after retry | 5 | M3, W3, P1, P2, C1 |
| Other error | 1 | F3 |

- Seconds per question: median 3.2, max 27.7 (first: 27.7; the model was already loaded).
- Prompt tokens per model call: median 5070, max 5118; context 8192. Prompt characters max 17573.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
