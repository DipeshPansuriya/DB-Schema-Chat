# Local model test run 2027-01-01 13:34

App commit 04e5b9f. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views off, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop-starters: qwen2.5-coder:1.5b

**9 of 9 ran.** No reference SQL: each answer is judged by reading its SQL and rows (in the .json).

| Outcome | Count | Questions |
|---|---|---|
| Answered, to be judged by reading | 9 | S1, S2, S3, S4, S5, S6, S7, S8, S9 |

- Seconds per question: median 0.3, max 3.4 (first: 3.4; the model was already loaded).
- Prompt tokens per model call: median 604, max 608; context 8192. Prompt characters max 2196.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-starters: qwen3.5:2b-q4_K_M

**9 of 9 ran.** No reference SQL: each answer is judged by reading its SQL and rows (in the .json).

| Outcome | Count | Questions |
|---|---|---|
| Answered, to be judged by reading | 9 | S1, S2, S3, S4, S5, S6, S7, S8, S9 |

- Seconds per question: median 3.0, max 3.0 (first: 3.0; the model was already loaded).
- Prompt tokens per model call: median 634, max 638; context 8192. Prompt characters max 2206.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-sqlserver-starters: qwen2.5-coder:1.5b

**7 of 9 ran.** No reference SQL: each answer is judged by reading its SQL and rows (in the .json).

| Outcome | Count | Questions |
|---|---|---|
| Blocked by the guard | 2 | S3, S5 |
| Answered, to be judged by reading | 7 | S1, S2, S4, S6, S7, S8, S9 |

- Seconds per question: median 0.3, max 2.4 (first: 2.4; the model was already loaded).
- Prompt tokens per model call: median 609, max 613; context 8192. Prompt characters max 2067.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-sqlserver-starters: qwen3.5:2b-q4_K_M

**8 of 9 ran.** No reference SQL: each answer is judged by reading its SQL and rows (in the .json).

| Outcome | Count | Questions |
|---|---|---|
| Database error after retry | 1 | S2 |
| Answered, to be judged by reading | 8 | S1, S3, S4, S5, S6, S7, S8, S9 |

- Seconds per question: median 2.9, max 3.4 (first: 2.9; the model was already loaded).
- Prompt tokens per model call: median 640, max 644; context 8192. Prompt characters max 2077.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now; qwen2.5-coder:1.5b d7372fd82851 1.3 GB 100% GPU 8192 llamacpp 6 minutes from now
