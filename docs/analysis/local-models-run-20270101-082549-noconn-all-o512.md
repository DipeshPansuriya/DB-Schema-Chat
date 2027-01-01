# Local model test run 2027-01-01 08:25

App commit 51d7368. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views off, limit none, mode no connection.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

Mode: no connection. The app had only a schema file and ran nothing; this test ran each SQL it gave as not_run,
as the read-only account, in a read-only transaction with the time and row limit of a run.

## shop: qwen2.5-coder:1.5b (no connection)

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 1 | Q2 |
| Blocked by the guard | 5 | Q4, Q5, Q8, Q10, Q12 |
| Database error after retry | 2 | Q6, Q11 |

- Seconds per question: median 1.1, max 2.7 (first: 2.7; the model was already loaded).
- Prompt tokens per model call: median 591, max 605; context 8192. Prompt characters max 2207.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 5, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen3.5:2b-q4_K_M (no connection)

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 2 | Q6, Q8 |
| Blocked by the guard | 3 | Q2, Q5, Q12 |
| Database error after retry | 3 | Q4, Q10, Q11 |

- Seconds per question: median 4.2, max 7.2 (first: 3.4; the model was already loaded).
- Prompt tokens per model call: median 621, max 635; context 8192. Prompt characters max 2217.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 5, 'joins': 4, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b (no connection)

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E4, E8, E9, E12, E19 |
| Wrong result | 10 | E5, E11, E13, E14, E15, E17, E18, E20, E21, E22 |
| Blocked by the guard | 4 | E1, E3, E10, E16 |
| Database error after retry | 2 | E6, E7 |

- Seconds per question: median 9.8, max 10.8 (first: 10.6; the model was already loaded).
- Prompt tokens per model call: median 2504, max 2535; context 8192. Prompt characters max 8991.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen3.5:2b-q4_K_M (no connection)

**5 correct of 22 asked** (set has 22 scored questions).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Correct | 5 | E4, E8, E13, E17, E22 |
| Wrong result | 7 | E2, E7, E9, E11, E14, E15, E18 |
| Blocked by the guard | 3 | E12, E16, E20 |
| Output the app could not use | 1 | E19 |
| Database error after retry | 6 | E1, E3, E5, E6, E10, E21 |

- Seconds per question: median 6.7, max 15.3 (first: 6.2; the model was already loaded).
- Prompt tokens per model call: median 1426, max 1880; context 8192. Prompt characters max 6503.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-hard: qwen2.5-coder:1.5b (no connection)

**0 correct of 12 asked** (set has 36 scored questions).
Stopped: none of the first 12 hard questions was right (stop rule).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Blocked by the guard | 9 | J1, J2, J4, F1, F2, F3, F4, M1, W1 |
| Database error after retry | 3 | M2, M3, W2 |

- Seconds per question: median 12.3, max 14.7 (first: 12.5; the model was already loaded).
- Prompt tokens per model call: median 2514, max 2537; context 8192. Prompt characters max 9045.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-hard: qwen3.5:2b-q4_K_M (no connection)

**0 correct of 12 asked** (set has 36 scored questions).
Stopped: none of the first 12 hard questions was right (stop rule).

| Outcome (no connection) | Count | Questions |
|---|---|---|
| Blocked by the guard | 9 | J1, J2, J4, F1, F2, F3, M1, M2, W1 |
| Database error after retry | 3 | F4, M3, W2 |

- Seconds per question: median 10.1, max 16.9 (first: 10.2; the model was already loaded).
- Prompt tokens per model call: median 1460, max 1946; context 8192. Prompt characters max 6765.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
