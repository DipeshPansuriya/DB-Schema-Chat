# Local model test run 2026-12-31 07:51

App commit 7688c7d. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 0, data_sharing on, views on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: hf.co/mradermacher/flash-sqlite-GGUF:Q4_K_M

**2 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 2 | Q1, Q9 |
| Wrong result | 1 | Q2 |
| Said it cannot answer (wrongly) | 1 | Q4 |
| Blocked by the guard | 3 | Q3, Q7, Q8 |
| Output the app could not use | 5 | Q5, Q6, Q10, Q11, Q12 |

- Seconds per question: median 15.8, max 28.4 (first: 6.3; the model was already loaded).
- Prompt tokens per model call: median 633, max 647; context 8192. Prompt characters max 2265.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: hf.co/mradermacher/flash-sqlite-GGUF:Q4_K_M c46f37839c50 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0, 'views': 1}

## bigshop-easy: hf.co/mradermacher/flash-sqlite-GGUF:Q4_K_M

**1 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 1 | E8 |
| Wrong result | 8 | E2, E3, E4, E7, E9, E15, E17, E18 |
| Blocked by the guard | 5 | E1, E12, E14, E19, E21 |
| Output the app could not use | 6 | E5, E6, E10, E11, E13, E20 |
| Database error after retry | 2 | E16, E22 |

- Seconds per question: median 34.4, max 50.2 (first: 36.8; the model was already loaded).
- Prompt tokens per model call: median 2586, max 2619; context 8192. Prompt characters max 8991.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: hf.co/mradermacher/flash-sqlite-GGUF:Q4_K_M c46f37839c50 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0, 'views': 11}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
