# Local model test run 2026-12-31 03:03

App commit ff4b9de. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**3 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | Q4, Q6, Q9 |
| Wrong result | 5 | Q1, Q3, Q5, Q7, Q8 |
| Should have asked, did not | 2 | Q10, Q11 |
| Database error after retry | 2 | Q2, Q12 |

- Seconds per question: median 3.2, max 3.4 (first: 3.1; the model was already loaded).
- Prompt tokens per model call: median 552, max 636; context 8192. Prompt characters max 2283.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## shop: qwen2.5-coder:1.5b

**2 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 2 | Q4, Q9 |
| Wrong result | 5 | Q1, Q2, Q3, Q6, Q7 |
| Should have asked, did not | 2 | Q10, Q11 |
| Blocked by the guard | 3 | Q5, Q8, Q12 |

- Seconds per question: median 0.7, max 2.6 (first: 2.6; the model was already loaded).
- Prompt tokens per model call: median 530, max 606; context 8192. Prompt characters max 2273.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## bigshop-easy: qwen3.5:2b-q4_K_M

**4 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 4 | E2, E4, E8, E13 |
| Wrong result | 10 | E1, E3, E7, E9, E11, E12, E14, E15, E17, E18 |
| Blocked by the guard | 4 | E5, E6, E20, E22 |
| Database error after retry | 4 | E10, E16, E19, E21 |

- Seconds per question: median 8.8, max 11.6 (first: 7.1; the model was already loaded).
- Prompt tokens per model call: median 1940, max 2507; context 8192. Prompt characters max 9371.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## bigshop-easy: qwen2.5-coder:1.5b

**6 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 6 | E4, E8, E9, E14, E15, E21 |
| Wrong result | 8 | E1, E2, E6, E7, E13, E17, E18, E19 |
| Blocked by the guard | 7 | E3, E10, E11, E12, E16, E20, E22 |
| Database error after retry | 1 | E5 |

- Seconds per question: median 8.9, max 11.3 (first: 6.3; the model was already loaded).
- Prompt tokens per model call: median 2288, max 2590; context 8192. Prompt characters max 10034.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
