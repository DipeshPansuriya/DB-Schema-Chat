# Local model test run 2026-12-31 01:45

App commit dc2ce3d. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-hard: qwen3.5:2b-q4_K_M

**0 correct of 12 asked** (set has 36 scored questions).
Stopped: none of the first 12 hard questions was right (stop rule).

| Outcome | Count | Questions |
|---|---|---|
| Wrong result | 1 | J4 |
| Blocked by the guard | 9 | J1, J2, F1, F3, F4, M1, M2, M3, W1 |
| Database error after retry | 2 | F2, W2 |

- Seconds per question: median 9.2, max 12.3 (first: 9.4; the model was already loaded).
- Prompt tokens per model call: median 1460, max 1946; context 8192. Prompt characters max 6765.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 6 minutes from now
