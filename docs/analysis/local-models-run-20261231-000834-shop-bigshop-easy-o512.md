# Local model test run 2026-12-31 00:08

App commit 4162564. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**4 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | Q1, Q3, Q7, Q9 |
| Wrong result | 1 | Q2 |
| Should have asked, did not | 1 | Q10 |
| Blocked by the guard | 3 | Q4, Q5, Q12 |
| Database error after retry | 3 | Q6, Q8, Q11 |

- Seconds per question: median 11.4, max 21.4 (first: 3.4; the model was already loaded).
- Prompt tokens per model call: median 738, max 792; context 8192. Prompt characters max 2275.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen2.5-coder:1.5b

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q1, Q3, Q9 |
| Wrong result | 2 | Q2, Q7 |
| Blocked by the guard | 6 | Q4, Q5, Q6, Q8, Q10, Q12 |
| Database error after retry | 1 | Q11 |

- Seconds per question: median 3.1, max 6.2 (first: 3.3; the model was already loaded).
- Prompt tokens per model call: median 710, max 753; context 8192. Prompt characters max 2265.
- Repair attempts used on 7 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen3.5:2b-q4_K_M

**4 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | E2, E8, E17, E21 |
| Wrong result | 11 | E4, E5, E6, E9, E10, E11, E14, E15, E18, E19, E22 |
| Blocked by the guard | 5 | E3, E7, E12, E13, E16 |
| Database error after retry | 2 | E1, E20 |

- Seconds per question: median 7.3, max 38.9 (first: 35.8; the model was already loaded).
- Prompt tokens per model call: median 5294, max 5662; context 8192. Prompt characters max 17446.
- Repair attempts used on 11 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E2, E4, E8, E9, E12, E19 |
| Wrong result | 8 | E3, E6, E11, E14, E15, E17, E18, E20 |
| Blocked by the guard | 6 | E1, E5, E10, E13, E16, E22 |
| Database error after retry | 2 | E7, E21 |

- Seconds per question: median 2.8, max 48.1 (first: 48.1; the model was already loaded).
- Prompt tokens per model call: median 5064, max 5414; context 8192. Prompt characters max 17436.
- Repair attempts used on 8 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
