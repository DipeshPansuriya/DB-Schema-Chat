# Local model test run 2027-01-01 12:47

App commit 04e5b9f. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, views off, limit none.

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

- Seconds per question: median 2.5, max 3.9 (first: 2.5; the model was already loaded).
- Prompt tokens per model call: median 711, max 746; context 8192. Prompt characters max 2265.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen3.5:2b-q4_K_M

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 2 | Q2, Q8 |
| Blocked by the guard | 2 | Q5, Q10 |
| Database error after retry | 4 | Q4, Q6, Q11, Q12 |

- Seconds per question: median 8.7, max 10.9 (first: 3.4; the model was already loaded).
- Prompt tokens per model call: median 749, max 788; context 8192. Prompt characters max 2275.
- Repair attempts used on 8 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-sqlserver: qwen2.5-coder:1.5b

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q8, Q9 |
| Wrong result | 2 | Q2, Q7 |
| Blocked by the guard | 3 | Q5, Q10, Q11 |
| Database error after retry | 3 | Q4, Q6, Q12 |

- Seconds per question: median 2.5, max 5.0 (first: 2.5; the model was already loaded).
- Prompt tokens per model call: median 672, max 786; context 8192. Prompt characters max 2136.
- Repair attempts used on 6 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop-sqlserver: qwen3.5:2b-q4_K_M

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 3 | Q2, Q5, Q12 |
| Should have asked, did not | 1 | Q10 |
| Database error after retry | 4 | Q4, Q6, Q8, Q11 |

- Seconds per question: median 7.9, max 13.7 (first: 3.1; the model was already loaded).
- Prompt tokens per model call: median 761, max 844; context 8192. Prompt characters max 2146.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E4, E8, E9, E12, E19 |
| Wrong result | 10 | E5, E11, E13, E14, E15, E17, E18, E20, E21, E22 |
| Blocked by the guard | 4 | E1, E3, E10, E16 |
| Database error after retry | 2 | E6, E7 |

- Seconds per question: median 9.5, max 13.6 (first: 13.6; the model was already loaded).
- Prompt tokens per model call: median 2516, max 2826; context 8192. Prompt characters max 8991.
- Repair attempts used on 6 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.5 GB 97%/3% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen3.5:2b-q4_K_M

**4 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | E4, E8, E16, E17 |
| Wrong result | 10 | E2, E5, E9, E10, E11, E12, E14, E15, E18, E22 |
| Blocked by the guard | 2 | E7, E13 |
| Output the app could not use | 1 | E19 |
| Database error after retry | 5 | E1, E3, E6, E20, E21 |

- Seconds per question: median 9.5, max 15.7 (first: 12.3; the model was already loaded).
- Prompt tokens per model call: median 1473, max 1880; context 8192. Prompt characters max 6503.
- Repair attempts used on 12 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 96%/4% CPU/GPU 8192 llamacpp 3 minutes from now
