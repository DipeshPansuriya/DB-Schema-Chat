# Local model test run 2027-01-01 10:44

App commit 3795330. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views off, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop-sqlserver: qwen2.5-coder:1.5b

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q8, Q9 |
| Wrong result | 2 | Q2, Q7 |
| Blocked by the guard | 5 | Q5, Q6, Q10, Q11, Q12 |
| Database error after retry | 1 | Q4 |

- Seconds per question: median 1.0, max 2.4 (first: 2.4; the model was already loaded).
- Prompt tokens per model call: median 611, max 625; context 8192. Prompt characters max 2136.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-sqlserver: qwen3.5:2b-q4_K_M

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q7 |
| Wrong result | 2 | Q2, Q5 |
| Blocked by the guard | 1 | Q9 |
| Database error after retry | 6 | Q4, Q6, Q8, Q10, Q11, Q12 |

- Seconds per question: median 3.9, max 6.9 (first: 3.0; the model was already loaded).
- Prompt tokens per model call: median 642, max 656; context 8192. Prompt characters max 2146.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}
