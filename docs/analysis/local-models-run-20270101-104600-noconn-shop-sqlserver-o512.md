# Local model test run 2027-01-01 10:46

App commit 3795330. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views off, limit none, mode no connection.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

Mode: no connection. The app had only a schema file and ran nothing; this test ran each SQL it gave as not_run,
as the read-only account, in a read-only transaction with the time and row limit of a run.

## shop-sqlserver: qwen2.5-coder:1.5b (no connection)

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q9 |
| Wrong result | 2 | Q2, Q7 |
| Blocked by the guard | 5 | Q5, Q6, Q8, Q11, Q12 |
| Database error after retry | 2 | Q4, Q10 |

- Seconds per question: median 1.1, max 2.5 (first: 2.5; the model was already loaded).
- Prompt tokens per model call: median 583, max 597; context 8192. Prompt characters max 2044.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 5, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-sqlserver: qwen3.5:2b-q4_K_M (no connection)

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q7 |
| Blocked by the guard | 3 | Q2, Q9, Q12 |
| Output the app could not use | 1 | Q11 |
| Database error after retry | 5 | Q4, Q5, Q6, Q8, Q10 |

- Seconds per question: median 3.8, max 10.8 (first: 2.9; the model was already loaded).
- Prompt tokens per model call: median 613, max 627; context 8192. Prompt characters max 2054.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 5, 'joins': 4, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
