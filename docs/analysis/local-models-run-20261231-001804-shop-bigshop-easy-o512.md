# Local model test run 2026-12-31 00:18

App commit 84436c9. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q9 |
| Wrong result | 5 | Q2, Q4, Q6, Q7, Q8 |
| Should have asked, did not | 2 | Q10, Q11 |
| Blocked by the guard | 1 | Q5 |
| Database error after retry | 1 | Q12 |

- Seconds per question: median 7.4, max 17.5 (first: 5.0; the model was already loaded).
- Prompt tokens per model call: median 682, max 804; context 8192. Prompt characters max 2428.
- Repair attempts used on 4 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen2.5-coder:1.5b

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q9 |
| Wrong result | 2 | Q2, Q7 |
| Said it cannot answer (wrongly) | 1 | Q11 |
| Blocked by the guard | 4 | Q4, Q5, Q8, Q12 |
| Database error after retry | 2 | Q6, Q10 |

- Seconds per question: median 2.5, max 4.6 (first: 3.2; the model was already loaded).
- Prompt tokens per model call: median 718, max 782; context 8192. Prompt characters max 2418.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen3.5:2b-q4_K_M

**3 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | E2, E8, E17 |
| Wrong result | 10 | E4, E5, E6, E9, E11, E15, E18, E19, E21, E22 |
| Blocked by the guard | 5 | E12, E13, E14, E16, E20 |
| Database error after retry | 4 | E1, E3, E7, E10 |

- Seconds per question: median 7.2, max 34.1 (first: 34.1; the model was already loaded).
- Prompt tokens per model call: median 5382, max 5754; context 8192. Prompt characters max 17599.
- Repair attempts used on 13 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E4, E8, E9, E12, E19 |
| Wrong result | 7 | E3, E6, E14, E15, E17, E18, E20 |
| Blocked by the guard | 6 | E1, E5, E10, E13, E16, E22 |
| Database error after retry | 3 | E7, E11, E21 |

- Seconds per question: median 2.3, max 33.9 (first: 33.9; the model was already loaded).
- Prompt tokens per model call: median 5098, max 5445; context 8192. Prompt characters max 17589.
- Repair attempts used on 9 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
