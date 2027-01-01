# Local model test run 2026-12-30 22:31

App commit a70882a. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing on, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-easy: qwen3.5:2b-q4_K_M

**0 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Asked when the question was clear | 16 | E1, E2, E3, E4, E5, E8, E9, E10, E11, E12, E13, E14, E16, E18, E19, E21 |
| Said it cannot answer (wrongly) | 1 | E15 |
| Output the app could not use | 5 | E6, E7, E17, E20, E22 |

- Seconds per question: median 11.2, max 32.7 (first: 32.7; the model was already loaded).
- Prompt tokens per model call: median 5345, max 5360; context 8192. Prompt characters max 18053.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**3 correct of 22 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 3 | E4, E8, E17 |
| Wrong result | 6 | E1, E7, E9, E11, E14, E15 |
| Output the app could not use | 13 | E2, E3, E5, E6, E10, E12, E13, E16, E18, E19, E20, E21, E22 |

- Seconds per question: median 11.9, max 33.5 (first: 33.5; the model was already loaded).
- Prompt tokens per model call: median 5169, max 5178; context 8192. Prompt characters max 18021.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}
