# Local model test run 2026-12-31 06:33

App commit ed50929. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q9 |
| Wrong result | 3 | Q4, Q5, Q7 |
| Blocked by the guard | 2 | Q2, Q12 |
| Database error after retry | 4 | Q6, Q8, Q10, Q11 |

- Seconds per question: median 7.0, max 8.8 (first: 7.9; the model was already loaded).
- Prompt tokens per model call: median 621, max 635; context 8192. Prompt characters max 2208.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## shop: qwen2.5-coder:1.5b

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 1 | Q2 |
| Blocked by the guard | 5 | Q4, Q5, Q6, Q8, Q12 |
| Database error after retry | 2 | Q10, Q11 |

- Seconds per question: median 1.1, max 3.6 (first: 3.6; the model was already loaded).
- Prompt tokens per model call: median 592, max 606; context 8192. Prompt characters max 2198.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## bigshop-easy: qwen3.5:2b-q4_K_M

**4 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | E4, E13, E17, E22 |
| Wrong result | 8 | E2, E7, E9, E10, E11, E14, E15, E18 |
| Blocked by the guard | 2 | E12, E19 |
| Database error after retry | 8 | E1, E3, E5, E6, E8, E16, E20, E21 |

- Seconds per question: median 11.6, max 24.2 (first: 11.5; the model was already loaded).
- Prompt tokens per model call: median 1411, max 1865; context 8192. Prompt characters max 6436.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E4, E8, E9, E12, E19 |
| Wrong result | 10 | E5, E6, E11, E13, E15, E17, E18, E20, E21, E22 |
| Blocked by the guard | 5 | E1, E3, E10, E14, E16 |
| Database error after retry | 1 | E7 |

- Seconds per question: median 19.9, max 24.9 (first: 22.5; the model was already loaded).
- Prompt tokens per model call: median 2490, max 2521; context 8192. Prompt characters max 8924.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
