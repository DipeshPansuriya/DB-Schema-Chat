# Local model test run 2026-12-30 22:54

App commit 0fdee2e. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**1 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 1 | Q7 |
| Wrong result | 3 | Q1, Q8, Q9 |
| Blocked by the guard | 5 | Q2, Q3, Q4, Q10, Q12 |
| Database error after retry | 3 | Q5, Q6, Q11 |

- Seconds per question: median 8.9, max 13.9 (first: 4.4; the model was already loaded).
- Prompt tokens per model call: median 712, max 774; context 8192. Prompt characters max 2286.
- Repair attempts used on 10 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen2.5-coder:1.5b

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q7 |
| Wrong result | 2 | Q2, Q9 |
| Blocked by the guard | 6 | Q4, Q5, Q6, Q8, Q10, Q12 |
| Database error after retry | 1 | Q11 |

- Seconds per question: median 2.2, max 3.8 (first: 3.0; the model was already loaded).
- Prompt tokens per model call: median 668, max 698; context 8192. Prompt characters max 2286.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen3.5:2b-q4_K_M

**1 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 1 | E18 |
| Wrong result | 9 | E2, E4, E5, E8, E10, E11, E12, E14, E17 |
| Blocked by the guard | 8 | E1, E3, E6, E9, E13, E15, E16, E20 |
| Database error after retry | 4 | E7, E19, E21, E22 |

- Seconds per question: median 11.6, max 33.1 (first: 33.1; the model was already loaded).
- Prompt tokens per model call: median 5274, max 5450; context 8192. Prompt characters max 17457.
- Repair attempts used on 13 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E4, E8, E9, E12, E19 |
| Wrong result | 9 | E3, E5, E6, E11, E15, E17, E18, E20, E22 |
| Blocked by the guard | 5 | E1, E10, E13, E14, E16 |
| Database error after retry | 2 | E7, E21 |

- Seconds per question: median 2.8, max 29.4 (first: 29.4; the model was already loaded).
- Prompt tokens per model call: median 5074, max 5168; context 8192. Prompt characters max 17457.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
