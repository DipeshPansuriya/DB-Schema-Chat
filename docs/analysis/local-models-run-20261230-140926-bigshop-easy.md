# Local model test run 2026-12-30 14:09

App commit d484211. Speed is this Mac, CPU only, 4 threads: not an office PC.
Settings: threads 4, gpu_layers 0, think False, num_ctx 8192, max_output 2048, time_limit_s 180, temperature 0, max_repairs app default (1), data_sharing off, limit 6.

Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,
numbers within 0.011. A question that should be asked back passes only if the app asked first.

## bigshop-easy: qwen3.5:2b-q4_K_M

**0 correct of 6 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Asked when the question was clear | 5 | E1, E2, E3, E4, E5 |
| Output the app could not use | 1 | E6 |

- Seconds per question: median 17.9, max 80.6 (first: 36.0, includes model load).
- Prompt tokens per model call: median 5339, max 5350; context 8192. Prompt characters max 17990.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## bigshop-easy: qwen2.5-coder:1.5b

**1 correct of 6 asked** (set has 22 scored questions).

| Outcome | Count | Questions |
|---|---|---|
| Correct | 1 | E4 |
| Output the app could not use | 5 | E1, E2, E3, E5, E6 |

- Seconds per question: median 133.0, max 164.4 (first: 151.4, includes model load).
- Prompt tokens per model call: median 5162, max 5162; context 8192. Prompt characters max 17945.
- Repair attempts used on 0 questions.
- `ollama ps` while loaded: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now
- Workspace: {'tables': 69, 'joins': 103, 'joins_confirmed_by_test': 0}

## Notes

- Models already loaded in Ollama at the start: qwen2.5-coder:1.5b d7372fd82851 1.6 GB 100% CPU 8192 llamacpp 9 minutes from now; qwen3.5:2b-q4_K_M 1e2d21a4f03a 2.2 GB 100% CPU 8192 llamacpp 2 minutes from now
