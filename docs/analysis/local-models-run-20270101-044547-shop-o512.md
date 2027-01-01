# Local model test run 2027-01-01 04:45

App commit baebadc. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Blocked by the guard | 4 | Q2, Q5, Q8, Q10 |
| Database error after retry | 4 | Q4, Q6, Q11, Q12 |

- Seconds per question: median 4.0, max 4.8 (first: 3.2; the model was already loaded).
- Prompt tokens per model call: median 636, max 650; context 8192. Prompt characters max 2275.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}
