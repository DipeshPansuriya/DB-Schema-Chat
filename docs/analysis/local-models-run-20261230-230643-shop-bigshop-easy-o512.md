# Local model test run 2026-12-30 23:06

App commit e1e302b. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 3 | Q2, Q5, Q8 |
| Blocked by the guard | 2 | Q4, Q12 |
| Database error after retry | 3 | Q6, Q10, Q11 |

- Seconds per question: median 6.8, max 13.5 (first: 4.1; the model was already loaded).
- Prompt tokens per model call: median 681, max 758; context 8192. Prompt characters max 2296.
- Repair attempts used on 6 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen2.5-coder:1.5b

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q3, Q7, Q9 |
| Wrong result | 1 | Q2 |
| Blocked by the guard | 5 | Q4, Q5, Q8, Q10, Q12 |
| Output the app could not use | 1 | Q1 |
| Database error after retry | 2 | Q6, Q11 |

- Seconds per question: median 2.3, max 8.7 (first: 8.7; the model was already loaded).
- Prompt tokens per model call: median 669, max 694; context 8192. Prompt characters max 2296.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen3.5:2b-q4_K_M

**2 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 2 | E2, E17 |
| Wrong result | 8 | E4, E5, E6, E7, E8, E11, E13, E14 |
| Blocked by the guard | 9 | E1, E3, E9, E12, E15, E16, E18, E20, E22 |
| Output the app could not use | 1 | E21 |
| Database error after retry | 2 | E10, E19 |

- Seconds per question: median 12.8, max 33.1 (first: 33.1; the model was already loaded).
- Prompt tokens per model call: median 5262, max 5436; context 8192. Prompt characters max 17467.
- Repair attempts used on 11 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E3, E4, E9, E12, E19 |
| Wrong result | 12 | E1, E5, E6, E7, E8, E10, E11, E14, E15, E18, E20, E22 |
| Blocked by the guard | 2 | E13, E16 |
| Database error after retry | 2 | E17, E21 |

- Seconds per question: median 2.2, max 27.3 (first: 27.3; the model was already loaded).
- Prompt tokens per model call: median 5074, max 5137; context 8192. Prompt characters max 17467.
- Repair attempts used on 6 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 6 minutes from now
