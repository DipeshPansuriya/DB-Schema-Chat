# Memory and speed of the two small models for a hosted demo

Measured 2027-01-01 on a Mac (Apple M6, 12 cores, 32 GB), app commit baebadc, Ollama 0.40.26.
One harness run at a time, one model loaded at a time (checked in every memory sample).

## Answer first

- `qwen2.5-coder:1.5b` fits a 2 GB limit (peak about 1.55 GiB).
- `qwen3.5:2b-q4_K_M` does not fit 2 GB (peak about 2.7 GiB). It fits 3 GB with a small margin. Whether the server has that much room is decided in ADR 0005, not here.
- On 1 CPU of a shared x86 server, expect roughly 6 to 13 seconds per answer for the 1.5b model (estimate, not measured).
- Both models answer only 4 of 12 easy `shop` questions correctly. Memory is not the only limit for a demo.

## Numbers

| | qwen2.5-coder:1.5b | qwen3.5:2b-q4_K_M | 1.5b with 1 thread |
|---|---|---|---|
| CPU threads | 4 | 4 | 1 |
| Peak resident memory, model process (llama-server) | 1500 MiB | 2713 MiB | 1497 MiB |
| Peak resident memory, Ollama server process | 55 MiB | 58 MiB | 58 MiB |
| Peak of both together | 1555 MiB | 2770 MiB | 1556 MiB |
| Peak `footprint` of both (macOS private memory) | about 1464 MiB | about 2691 MiB | about 1469 MiB |
| Size in `ollama ps` | 1.5 GB (1.51e9 bytes) | 2.2 GB (2.21e9 bytes) | 1.5 GB |
| Context size (app setting `contextTokens`) | 8192 | 8192 | 8192 |
| Seconds per answer, median | 0.95 | 4.0 | 2.15 |
| Seconds per answer, worst | 2.5 (first question) | 4.8 | 6.9 (first question) |
| Worst after the first question | 1.3 | 4.8 | 3.2 |
| Output tokens per second (all 12 answers) | 94 | 63 | 39 |
| Right answers, `shop` set | 4 of 12 | 4 of 12 | 4 of 12 |

Notes:

- The peak of both together is the largest sum seen in one sample. It includes the first load of each run as far as the sampling caught it.
- The 2b model takes about 550 MiB more than `ollama ps` reports. `ollama show` lists a vision projector for it, which is the likely reason (not proven).
- The 2b model rose slowly during the run (2628 to 2713 MiB). A long run with many questions was not tested.
- The 1.5b model reused the already read prompt after the first question (prompt time about 0.1 s at 4 threads). The 2b model did not: about 2.6 s of prompt time on every question.
- Settings of all runs: max output 512, no repair attempts, temperature 0, thinking off, views on, `gpu_layers 0`. `ollama ps` still showed 3 to 4 percent on the GPU.
- The 1 thread run used the harness option `--threads 1`. The model process never went above 100 percent CPU, so the limit worked.

## Verdict by container memory limit

Margin is the limit minus the peak of both processes together (resident memory). 2 GB is taken as 2048 MiB and 3 GB as 3072 MiB.

| Model | 2 GB limit | 3 GB limit |
|---|---|---|
| qwen2.5-coder:1.5b | Fits, about 490 MiB spare | Fits, about 1500 MiB spare |
| qwen3.5:2b-q4_K_M | Does not fit, about 720 MiB over | Fits, about 300 MiB spare (tight) |

What the verdicts assume:

- Only this one model is loaded. If Ollama keeps another model loaded at the same time, neither verdict holds. It should be limited to one loaded model.
- The app and its database need memory too. They are not in these numbers.

## Speed on 1 CPU of a shared x86 server (ESTIMATE)

Measured on the Mac with 1 thread, 1.5b model: median 2.15 s, worst 6.9 s, prompt reading about 100 tokens per second, output about 39 tokens per second.

Assumption, not measured: one shared x86 virtual CPU is 3 to 6 times slower than one Mac core for this work.

| Estimate on 1 shared x86 CPU | 1.5b | 2b |
|---|---|---|
| Output tokens per second | 6 to 13 | 4 to 9 |
| Median seconds per answer | 6 to 13 | 30 to 65 |
| Worst seconds per answer | 20 to 40 (first question) | 40 to 80 |

The 2b column is weaker: it was not run with 1 thread. It applies the 1.5b slow-down from 4 threads to 1 thread (2.9 times for prompt reading, 2.4 times for output) to the 2b numbers, then the same 3 to 6 factor.

A larger database than `shop` gives a longer prompt and slower answers. Loading the model after it was unloaded adds time that was not measured.

## Not verified

- Real speed on x86.
- Memory under Linux x86. llama.cpp can use different buffers there, and a Linux container limit also counts file cache (the model file is memory mapped; part of that can be reclaimed). Measure once on the target machine before relying on the 490 MiB margin.
- Whether another Ollama version behaves the same, and whether it honours 1 thread inside a 1 CPU limit (set the app's thread setting to 1).
- A smaller context size (for example 4096) would probably lower memory. Not measured.

## How it was measured

```
./model-test.command qwen25coder-15b --set shop --max-output 512 --commit baebadc
ollama stop qwen2.5-coder:1.5b
./model-test.command qwen35-2b --set shop --max-output 512 --commit baebadc
ollama stop qwen3.5:2b-q4_K_M
./model-test.command qwen25coder-15b --set shop --max-output 512 --commit baebadc --threads 1
ollama stop qwen2.5-coder:1.5b
```

During each run a small temporary script (not kept in the repository) took a sample about every 0.3 to 2 seconds:

- `ps -axo pid=,ppid=,rss=,%cpu=,comm=`, kept only the `ollama` and `llama-server` processes (names only, no command lines or environment).
- `footprint -p <pid>`, kept only the footprint lines.
- `GET /api/ps` on the local Ollama, for the loaded model and its size.

Run files (answers, timings, tokens):

- `local-models-run-20270101-044510-shop-o512` (1.5b, 4 threads)
- `local-models-run-20270101-044547-shop-o512` (2b, 4 threads)
- `local-models-run-20270101-044658-shop-o512` (1.5b, 1 thread)
