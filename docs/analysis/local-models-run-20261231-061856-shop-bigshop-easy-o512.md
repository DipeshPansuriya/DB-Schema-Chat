# Local model test run 2026-12-31 06:18

App commit 5e22434. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Should have asked, did not | 1 | Q10 |
| Blocked by the guard | 3 | Q2, Q5, Q12 |
| Database error after retry | 4 | Q4, Q6, Q8, Q11 |

- Seconds per question: median 5.9, max 7.9 (first: 4.9; the model was already loaded).
- Prompt tokens per model call: median 636, max 650; context 8192. Prompt characters max 2275.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## shop: qwen2.5-coder:1.5b

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q9 |
| Wrong result | 2 | Q2, Q7 |
| Blocked by the guard | 6 | Q4, Q5, Q6, Q8, Q10, Q12 |
| Database error after retry | 1 | Q11 |

- Seconds per question: median 1.5, max 4.0 (first: 4.0; the model was already loaded).
- Prompt tokens per model call: median 606, max 620; context 8192. Prompt characters max 2265.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## bigshop-easy: qwen3.5:2b-q4_K_M

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E4, E8, E13, E17, E21, E22 |
| Wrong result | 5 | E2, E9, E14, E15, E18 |
| Blocked by the guard | 3 | E7, E11, E12 |
| Database error after retry | 8 | E1, E3, E5, E6, E10, E16, E19, E20 |

- Seconds per question: median 9.1, max 21.6 (first: 7.2; the model was already loaded).
- Prompt tokens per model call: median 1426, max 1880; context 8192. Prompt characters max 6503.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## bigshop-easy: qwen2.5-coder:1.5b

**7 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 7 | E2, E4, E8, E9, E12, E19, E21 |
| Wrong result | 9 | E3, E5, E6, E11, E15, E17, E18, E20, E22 |
| Blocked by the guard | 5 | E1, E10, E13, E14, E16 |
| Database error after retry | 1 | E7 |

- Seconds per question: median 21.5, max 50.0 (first: 26.6; the model was already loaded).
- Prompt tokens per model call: median 2504, max 2535; context 8192. Prompt characters max 8991.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
