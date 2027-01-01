# Local model test run 2027-01-01 04:46

App commit baebadc. Speed is this Mac, CPU only, 1 threads: not an office PC.
Settings: threads 1, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen2.5-coder:1.5b

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 1 | Q2 |
| Blocked by the guard | 5 | Q4, Q5, Q8, Q10, Q12 |
| Database error after retry | 2 | Q6, Q11 |

- Seconds per question: median 2.2, max 6.9 (first: 6.9; the model was already loaded).
- Prompt tokens per model call: median 606, max 620; context 8192. Prompt characters max 2265.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}
