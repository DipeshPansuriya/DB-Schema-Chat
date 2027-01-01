# Local model test run 2026-12-30 15:26

App commit d26fabc. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 512, time_limit_s 180, temperature 0, max_repairs 1, data_sharing off, limit none.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## shop: qwen3.5:2b-q4_K_M

**0 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Asked when the question was clear | 8 | Q1, Q3, Q4, Q5, Q6, Q7, Q8, Q9 |
| Asked rightly, then asked again after the reply | 2 | Q10, Q11 |
| Asked, should have said it cannot answer | 1 | Q12 |
| Said it cannot answer (wrongly) | 1 | Q2 |

- Seconds per question: median 6.7, max 14.9 (first: 6.3; the model was already loaded).
- Prompt tokens per model call: median 758, max 807; context 8192. Prompt characters max 3018.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## shop: qwen2.5-coder:1.5b

**2 correct of 12 asked** (set has 12 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 2 | Q1, Q3 |
| Output the app could not use | 10 | Q2, Q4, Q5, Q6, Q7, Q8, Q9, Q10, Q11, Q12 |

- Seconds per question: median 6.9, max 7.8 (first: 4.9; the model was already loaded).
- Prompt tokens per model call: median 723, max 723; context 8192. Prompt characters max 2826.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 6, 'joins': 4, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
