# Small local models for text-to-SQL (1-2 GB model, CPU only)

All sources read on 2026-12-30. Target confirmed by the owner (relayed by the coordinator): a model of 1-2 GB, CPU only, no GPU. Nothing was downloaded or run; no model here has been tested on our app.

**Answer first:** yes, a 1-2 GB model can write simple queries on CPU, but expect about 1-2 minutes per question and clearly worse results than Claude. Test a SQL fine-tune (`flash-sqlite`, 1.27 GB) against its general base (`qwen3.5:2b-q4_K_M`, 1.9 GB), with `qwen2.5-coder:1.5b` (986 MB) as fallback. The app needs changes first, or the test will measure timeouts and truncation, not the model.

## 1. Picks (needs the owner's approval before any pull)

| Priority | Exact command | Download | RAM running | Why | Main risk |
|---|---|---|---|---|---|
| 1 (about 1 GB) | `ollama pull hf.co/mradermacher/flash-sqlite-GGUF:Q4_K_M` | 1.27 GB (1,274,397,248 bytes) | about 3 GB (estimate) | Qwen3.5-2B tuned for SQL; 57.05 on BIRD dev with a single answer [S1] | Third-party author and quantizer, small adoption; trained on SQLite only |
| 2 (about 2 GB) | `ollama pull qwen3.5:2b-q4_K_M` | 1.9 GB | 2.5 GB at 8k context [S3]; 3.8 GB whole Pi 5 system [S4] | Official, general (can also clarify), Apache 2.0 | No SQL score for the untuned model; thinking must be off |
| 3 (fallback) | `ollama pull qwen2.5-coder:1.5b` | 986 MB | about 2 GB (estimate) | Official, no thinking mode, best small base model in one zero-shot test [S5] | 2024 model; low untuned accuracy |

Total download about 4.2 GB. Sizes: [S1][S2]. Do not pull `qwen3.5:2b` without the quant suffix: it is a different 3.1 GB build [S2].

**"Best" means best on published evidence, not proven on PostgreSQL or SQL Server.** No small-model benchmark for either dialect was found (UNVERIFIED for all picks).

## 2. Speed to expect

Per question: 1,500-3,000 tokens in, 150-300 out. Seconds are calculated from the measured rates (model load and retries not included).

| Machine and model | Prompt / output tokens per s | Per question |
|---|---|---|
| Laptop i7-1260P, 16 GB, qwen3.5:2b [S3] | about 40 / 7.9 (measured) | about 55-115 s |
| Raspberry Pi 5 8 GB, qwen3.5:2b q4 [S4] | 58.7 / 7.5 (measured) | about 45-90 s |
| Pi 5, lfm3 1.7B, 2.1 GB peak [S4] | 64.7 / 10.2 (measured) | about 40-75 s |
| Pi 5, LFM2.5 1.2B [S4] | 93.4 / 15.7 (measured) | about 25-50 s |
| Pi 5, qwen3.5:4b (too big, for scale) [S4] | 23.2 / 3.6 (measured) | about 110-215 s |
| About 1 GB code model on an office PC | not found | about 20-60 s (estimate) |
| Old 4-core office PC, about 2 GB model | not found | 1-4 min (estimate) |

Tell users "about 1-2 minutes". Follow-up questions should be faster if the runner reuses the unchanged start of the prompt (estimate; the app already puts stable text first).

## 3. Accuracy to expect

Execution accuracy on BIRD (SQLite; higher is better). Numbers come from different setups, so compare within a row group only.

| Setup | Score |
|---|---|
| Same zero-shot test, correct tables given [S5]: GPT-4o / Qwen2.5-Coder-1.5B / Llama 3.2 1B | 63.7 / 36.8 / 11.9 |
| Qwen2.5-Coder-1.5B by difficulty, same test [S5]: simple / moderate / challenging | 46.8 / 24.8 / 11.5 |
| SQL fine-tunes, single or light use: flash-sqlite 2B greedy [S1]; XiYan 3B [S6] | 57.1; 55.1 |
| SQL fine-tunes with many candidates: SLM-SQL 1.5B [S7]; flash-sqlite 32 samples plus judge (test set) [S1] | 67.1; 73.7 |
| Best leaderboard system; human [S8] | 83.6; 93.0 |

Plain reading (judgment, not measured on our data):
- Simple questions on 1-2 tables: often right, not always.
- 3 or more joins, nested or CTE logic, window functions: usually the first to fail; do not promise them. The difficulty split above shows the drop [S5]; no per-construct figure was found (UNVERIFIED).
- Spotting ambiguity: weak. Even Llama3-70B found only 30.7% of ambiguous readings, and 8B about 18-20% [S9]. Nothing was found for 1-2B models. Do not rely on the model to ask back.
- "The query ran" is not "correct": 7B models passed SQL checks 88-93% of the time but factual consistency was 0.30-0.34 [S10].
- Claude scored 11/12 on our golden set (PLAN 4.6.1). Expect well below that.

## 4. Top 5 app changes

1. **Runtime settings** (small effort, without it the test is invalid).
   - Send `think: false` for thinking models; thinking-on runs took a median of about 9 minutes per case on a Pi 5 for qwen3.5:2b [S4][S11].
   - Lower default `num_ctx` from 32768 to about 8192, set `num_predict` and a longer `keep_alive` (default 5 min [S12]).
   - Raise or make configurable the 180 s HTTP timeout (`Program.cs:24`) and show progress (stream).
   - OpenAI-compatible provider: it cannot set context size. On Ollama `/v1` the model gets the 4k default on machines under 24 GiB VRAM, so the schema can be cut off; needs a Modelfile or `OLLAMA_CONTEXT_LENGTH` [S13][S14].
2. **Small-model prompt profile.** Today every model must return a 7-field JSON object with SQL near the start. For small models: let it write short reasoning, then one fenced SQL block, in the fine-tune's own prompt format; the app fills status, tables used and explanation. Format restrictions reduce reasoning ability [S15]; LM Studio warns that not all models under 7B can do structured output [S16].
3. **Always narrow the schema** to a handful of tables, compact, with column meanings and a few sample values (sharing switch permitting). Today the whole schema is sent until 150,000 characters (`SchemaPrompt.cs`). The reason here is speed and context: each extra 1,000 tokens costs about 17-25 s on the CPUs above. Accuracy gain is not proven: one 7B-70B study found linking gave no gain or hurt on BIRD's narrow schemas [S17].
4. **Verified question-SQL pairs and query templates** (not built). Match the question first: answer a stored metric or template without the model, otherwise give 2-3 similar pairs as examples. Examples helped most setups with 33B open models [S18] but hurt some 7B-class ones [S19], so measure it. Predefined metrics are the only reliable route for money questions.
5. **Clarification in code, not in the model.** Rules from the knowledge model: two date columns, "sales" with several meanings, cancelled rows. Ask before calling the model. Also show the SQL and a plain "check this answer" note.

## 5. What to tell end users (draft)

- Minimum: 64-bit PC, 4 modern cores, 8 GB RAM, about 5 GB free disk. Recommended: 16 GB RAM. (Estimate from the RAM figures above plus OS and browser.)
- Works: counts, sums, filters, top-N, grouping by date, one or two joined tables, saved reports.
- Often fails: many joins, "compare with last period", running totals and ranks, "customers who never ...", vague business words.
- Each answer can take 1-2 minutes. Always read the SQL and explanation before trusting a number.
- A machine with only 1-2 GB RAM in total is not supported: run the model on one office server and connect to it (the OpenAI-compatible setting already allows this).

---

# Details

## 6. Shortlist properties

| Model | Licence (commercial) | Context: max | JSON schema / tools in Ollama | SQL evidence for this exact size |
|---|---|---|---|---|
| flash-sqlite GGUF | Apache 2.0, yes [S1] | 256K, inherited from base (UNVERIFIED for this GGUF) | UNVERIFIED for this GGUF | Yes, but for the original weights, not the Q4 file [S1] |
| qwen3.5:2b-q4_K_M | Apache 2.0, yes [S20] | 256K [S2] | Ollama `format` takes a schema [S21]; page lists tools, thinking [S2] | None for the untuned model |
| qwen2.5-coder:1.5b | Apache 2.0, yes [S20] | 32K [S2] | `format` [S21]; page lists tools [S2] | 28.4 to 36.8 BIRD zero-shot [S5][S7] |

Ollama default context: 4,096 tokens (under 24 GiB VRAM). Change with `options.num_ctx` (the app does), `OLLAMA_CONTEXT_LENGTH`, or a Modelfile [S12][S13][S14]. Per-model JSON reliability is not documented; `format` was ignored for Qwen3.5 with thinking off until Ollama 0.31.2 [S11]. This Mac's 0.40.25 (PLAN.md) is newer.

## 7. Other candidates looked at

| Model | Size | Why not in the picks |
|---|---|---|
| `hf.co/mradermacher/SLM-SQL-1.5B-GGUF:Q4_K_M` | 1.12 GB | Apache 2.0, strong paper results, but the 67.1 uses 64 candidates and no single-answer score is given [S7]. First reserve if flash-sqlite fails |
| `hf.co/mradermacher/XiYanSQL-QwenCoder-3B-2504-GGUF:Q4_K_M` | 1.93 GB | Lists PostgreSQL support and 55.1 BIRD [S6]. **Licence risk:** card says Apache 2.0, but its architecture matches Qwen 3B, whose coder licence is non-commercial [S22]. Base lineage UNVERIFIED. Do not ship without a legal answer |
| `qwen2.5-coder:3b` | 1.9 GB | **Non-commercial licence** (research or evaluation only) [S22] |
| `granite4.2:3b` | 2.2 GB | Apache 2.0, 128K, tools and thinking [S2][S23]. No BIRD figure found. One small laptop test ranked it first overall but below qwen3.5:2b on code [S3b] |
| `lfm3:1.7b` | 1.1 GB | Fast, good general scores [S4]; licence free only under USD 10M yearly revenue [S24]; no SQL evidence found |
| `qwen3:1.7b` | 1.4 GB | Older than Qwen3.5; no SQL evidence found |
| `llama3.2:1b` | 1.3 GB | 11.9 BIRD [S5] |
| `sqlcoder`, `duckdb-nsql`, Arctic-Text2SQL-R1-7B | about 4 GB and up | Over the size limit |
| `gemma4:e2b`, `ministral-3:3b`, `nemotron-3-nano:4b` | 3 GB and up | Over the size limit [S2] |

## 8. Techniques, ranked by gain against effort for this app

| # | Technique | Evidence | In the app today |
|---|---|---|---|
| 1 | SQL fine-tuned model instead of general | Same 1.5B base: 52.3 without SFT and RL, 67.1 with the full method [S7] | No (model is a free text setting) |
| 2 | Model's own prompt format, reasoning before SQL | XiYan: M-Schema 55.1 vs DDL 52.1 [S6]; format limits hurt reasoning [S15] | No |
| 3 | Verified pairs and templates | Mixed for examples [S18][S19]; a modelled business layer took GPT-4 from 16% to 54% [S25], not tested on small models | No (saved verified queries not built) |
| 4 | Column descriptions and sample values | No small-model ablation found (UNVERIFIED gain); cheap | Meanings and value lists: yes. Sampling from the database: not checked |
| 5 | Repair from database errors | +3 to 3.7 points on 7-8B [S17] | **Yes**, 2 rounds, plus 1 retry for a bad reply |
| 6 | Schema pruning | Needed for speed; accuracy mixed [S17] | Only above 150,000 characters |
| 7 | Several candidates and vote | +5 points SLM-SQL [S7]; 57.1 to 62.9 with 32 votes [S1]; +0.13 on a 32B [S17]. Costs N times the output time on CPU | No. Offer later as "careful mode" |
| 8 | Split into steps (tables, columns, SQL) | No small-model evidence found (UNVERIFIED); each step adds CPU time | No |
| 9 | Model fills a query plan, app writes SQL | No small-model evidence found (UNVERIFIED); high effort | No |

Also present: parser guard, dialect rules, clarify flow (2 rounds), JSON-schema constrained output, temperature 0.

## 9. Other runners

| Runner | OpenAI-compatible | JSON schema | Note |
|---|---|---|---|
| Ollama | yes `/v1` [S14] | native `format` [S21] | Use the app's Ollama provider, not `/v1`, for context size and `think` |
| llama.cpp server | yes | accepts the OpenAI wrapper the app sends [S26] | Context set at server start (`-c`) [S26] |
| LM Studio | yes | same wrapper, GGUF by grammar [S16] | Context set in LM Studio (not verified) |
| Jan, GPT4All, llamafile and others | not checked | not checked | UNVERIFIED |

One OpenAI-compatible provider covers llama.cpp and LM Studio on paper (not tried). Thinking is switched off differently per runner (llama.cpp: `chat_template_kwargs` [S26]).

## 10. Not verified, and how to close it

- No model was run. Close it: after the owner's approval, run the 12 golden and the bigshop hard questions on all 3 picks, on both databases, and record pass count and seconds on a real office PC.
- PostgreSQL and SQL Server accuracy, ambiguity detection at 1-2B, Q4 loss on flash-sqlite: no published figure found.
- RAM for picks 1 and 3 and all old-PC timings are estimates.
- Whether Ollama applies the right chat template and thinking switch to the flash-sqlite GGUF.
- Pages were read through a fetch tool that summarises; re-check a number at source before quoting it outside.

## Sources (all read 2026-12-30)

- S1 flash-sqlite card and GGUF files: https://huggingface.co/AlioLeuchtmann/flash-sqlite , https://huggingface.co/mradermacher/flash-sqlite-GGUF
- S2 Ollama library tags and model pages: https://ollama.com/library/qwen3.5/tags , https://ollama.com/library/qwen2.5-coder/tags , https://ollama.com/library/granite4.2/tags , https://ollama.com/library/lfm3/tags , https://ollama.com/library/qwen3/tags , https://ollama.com/library/llama3.2/tags
- S3 Laptop CPU test (vendor blog, small): https://www.secondtalent.com/resources/qwen3-5-2b-review/
- S3b Same vendor's ranking, seen in search summary only (UNVERIFIED): https://www.secondtalent.com/resources/best-small-language-models-slms-with-open-source-development/
- S4 Pi 5 benchmark (no SQL track): https://github.com/monaj07/pi-llm-eval
- S5 RetrySQL, table S1: https://arxiv.org/html/2507.02529v2
- S6 XiYanSQL 3B card: https://huggingface.co/XGenerationLab/XiYanSQL-QwenCoder-3B-2504
- S7 SLM-SQL paper: https://arxiv.org/html/2507.22478 ; GGUF: https://huggingface.co/mradermacher/SLM-SQL-1.5B-GGUF
- S8 BIRD leaderboard: https://bird-bench.github.io/
- S9 AMBROSIA: https://ambrosia-benchmark.github.io/
- S10 Local NL-to-SQL benchmark: https://arxiv.org/html/2606.01338
- S11 Ollama issue: https://github.com/ollama/ollama/issues/14645 ; thinking: https://docs.ollama.com/capabilities/thinking
- S12 https://docs.ollama.com/faq
- S13 https://docs.ollama.com/context-length
- S14 https://docs.ollama.com/api/openai-compatibility
- S15 Format restrictions: https://arxiv.org/abs/2408.02442
- S16 https://lmstudio.ai/docs/developer/openai-compat/structured-output
- S17 On-prem size and technique study: https://arxiv.org/html/2606.29733v1
- S18 DAIL-SQL, section 4.4.3: https://arxiv.org/pdf/2308.15363
- S19 Open-SQL: https://arxiv.org/pdf/2405.06674
- S20 Licences: https://huggingface.co/Qwen/Qwen3.5-2B , https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct
- S21 https://docs.ollama.com/capabilities/structured-outputs
- S22 https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct/blob/main/LICENSE ; architecture: https://huggingface.co/XGenerationLab/XiYanSQL-QwenCoder-3B-2504/raw/main/config.json
- S23 https://ollama.com/library/granite4.2
- S24 https://huggingface.co/LiquidAI/LFM3-1.7B/raw/main/LICENSE
- S25 https://arxiv.org/abs/2311.07509
- S26 https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md (and server-common.cpp)
