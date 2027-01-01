# Cross-check: phone-class models, open-source work, built-in AI connection

All sources read on **2026-12-30** (list at the end, cited as [n]). Nothing was installed, downloaded or run; no model was prompted. Extends `small-local-models-for-text-to-sql.md`.

## Summary

**Point 1, "models run on phones, so we can use them": they run, yes. Writing correct SQL is a different thing.** The two approved models are themselves phone-class: Google's mobile runtime team publishes on-device builds of both Qwen3.5-2B and Qwen2.5-Coder-1.5B [8]. No model up to 2 GB has published proof of good accuracy on PostgreSQL or SQL Server (UNVERIFIED for all). No newer phone model is proven better than the approved two for SQL. Two are worth testing.

**Point 2, "GitHub already has a lot": yes, but no project should replace our app.** Reuse test data and ideas, and embed an existing engine instead of building one.

### (a) Extra models worth testing (each needs the owner's approval; none is proven better)

| # | Exact command | Size | Licence | Publisher | Why / risk |
|---|---|---|---|---|---|
| 1 | `ollama pull openbmb/minicpm5-2b:q4_K_M` | 1.6 GB | Apache 2.0, commercial yes | OpenBMB (model maker) [3][4] | Vendor code score far above Qwen3.5-2B. No SQL score |
| 2 | `ollama pull hf.co/Privoid-ai/Privoid-SQL-Qwen3.5-2B-GGUF:Q4_K_M` | 1.31 GB | CC BY-SA 4.0: commercial yes, share-alike | Privoid (trained it, publishes own GGUF) [5] | Fine-tune of our approved base: Spider 72.0% vs 53.5%. SQLite only, self-tested, tiny adoption |
| 3 | `ollama pull lfm3:1.7b-q4_K_M` | 1.1 GB | LFM licence: free only under USD 10M yearly revenue [6] | Liquid AI model, Ollama library [2] | Speed option (the earlier research found it faster). No SQL evidence. Legal must accept the cap |

Check before pulling: the `openbmb/` Ollama namespace matching OpenBMB's official account is inferred from the name (UNVERIFIED). The maker's own file is `https://huggingface.co/openbmb/MiniCPM5-2B-GGUF/resolve/main/MiniCPM5-2B-Q4_K_M.gguf` (1,561,318,368 bytes, sha256 `ec2d5801640099e97d8d7e8003ad4d81f336e757811f03a26173dddf386602fd`) [4], but it needs a hand-written Ollama template [9].

`flash-sqlite` (earlier pick, not approved, so not listed again) still has the strongest independent SQL evidence at this size [7].

### (b) Worth reusing from GitHub / Hugging Face

1. **defog `sql-eval` + `defog-data`** (both Apache 2.0): question files for **PostgreSQL and T-SQL** [14]. Best way to score small models on our two databases.
2. **BIRD Mini-Dev, 2026 update** (CC BY-SA 4.0): 500 questions with PostgreSQL gold SQL and a PostgreSQL database image [15].
3. **Ideas, not code:** Wren's YAML/Markdown business-meaning layer and query memory [17]; saved verified question-SQL pairs; XiYan's M-Schema prompt layout (55.1 vs 52.1 for plain DDL, the earlier research [S6]).
4. **An engine** (below).

### (c) Engine ranking for a built-in AI connection

1. **llama.cpp `llama-server` as a child process** (recommended for the shipped product).
2. **Ollama** (best for the prototype now; already integrated).
3. **LLamaSharp** (in-process, all .NET).
4. **Foundry Local**, 5. ONNX Runtime GenAI, 6. LiteRT-LM, 7. llamafile, 8. MLC.

"Built-in model selection" then means: the app ships a short fixed list (name, URL, size, sha256, licence, thinking switch, prompt style), downloads on click, and starts the engine itself. The user types no endpoint.

---

## A. Phone-class and on-device models

| Model | Q4 size | Licence | Published formats (who) | Context | Thinking | SQL / code evidence |
|---|---|---|---|---|---|---|
| Qwen3.5-2B (approved) | 1.9 GB Ollama (includes vision part); 1.28 GB text GGUF [2][10] | Apache 2.0 | Ollama; GGUF (unsloth, third-party); ONNX (onnx-community); LiteRT int8 2.12 GB [8][10] | 256K | on by default in Ollama; `think:false` [1] | Spider 53.5% untuned, one third-party test [5] |
| Qwen2.5-Coder-1.5B (approved) | 986 MB Ollama; 1.12 GB official GGUF [1][10] | Apache 2.0 | Official GGUF; ONNX; LiteRT int4 1.12 GB [8][10] | 32K | none [1] | BIRD 28-37% |
| MiniCPM5-2B | 1.56 GB | Apache 2.0 | Official GGUF, MLX; LiteRT int4 1.55 GB; Ollama `openbmb/` [3][4][8] | 128K (131,072) | has think mode; llama.cpp `enable_thinking`. Ollama off-switch UNVERIFIED [3][9] | Vendor table, LiveCodeBench v6: 69.1 vs Qwen3.5-2B 20.2, LFM2.5-2.6B 42.1, Gemma-4-E2B 42.9 [3]. No SQL |
| MiniCPM5-1B | 0.69 GB | Apache 2.0 | Official GGUF, LiteRT [4][8] | UNVERIFIED | think / no-think [9] | none found |
| LFM3-1.7B | 1.1 GB | LFM 1.0, revenue cap | Official GGUF, Ollama library [2][11] | 256K (Ollama page) | UNVERIFIED | none found |
| LFM2.5-1.2B | 0.73 GB | LFM 1.0, revenue cap | Official GGUF [11] | UNVERIFIED | UNVERIFIED | none found |
| Aion-1.0-Instruct-2.3B (Microsoft) | UNVERIFIED | MIT | Safetensors official; GGUF third-party only [12] | 32K | UNVERIFIED | none found; needs custom model code in Transformers |
| Qwen3.5-0.8B | 1.0-1.2 GB | Apache 2.0 | Ollama, LiteRT [2][8] | 256K | yes | none found |
| Gemma 3 1B / 270M, FunctionGemma | 0.24-1.0 GB | Gemma terms (not Apache) | Ollama, official QAT GGUF, LiteRT [2][11] | 32K | none | not suited to multi-table SQL (judgment) |
| Gemma 4 E2B | **3.35 GB**: over budget | Apache 2.0 | official QAT GGUF [11] | - | - | - |
| Nemotron 3.5 Bolt E2B | **4.09 GB**: over budget | OpenMDW 1.1 | [11] | - | - | - |
| Granite 4.2 3B | **2.2 GB**: slightly over | - | Ollama [2] | 128K | - | - |

- **Structured output / tools:** engine features more than model features. Ollama takes a JSON schema [13]; MiniCPM5 emits XML-style tool calls [3].
- **CPU speed on ordinary PCs:** nothing found for MiniCPM5 or Aion (UNVERIFIED). The earlier research has measured figures for Qwen3.5-2B, LFM3 1.7B and LFM2.5 1.2B. A phone build does not mean fast on an old office PC.
- **Honest answer:** a phone runs these because they are small. Small is also why they fail on joins, nesting and ambiguity. MiniCPM5-2B's code score makes it worth a test, not a promise.

## B. Small models tuned for text-to-SQL

| Model | Base | Q4 size | Licence | Dialect | Published accuracy (own setup) | Prompt | Build / adoption / red flags |
|---|---|---|---|---|---|---|---|
| flash-sqlite [7] | Qwen3.5-2B | 1.27 GB | Apache 2.0 | SQLite | BIRD test 73.73 with self-checked candidates; 57.05 single | own structured analysis format | mradermacher GGUF, 382 downloads |
| Privoid SQL [5] | Qwen3.5-2B | 1.31 GB | CC BY-SA 4.0 | SQLite | Spider dev 72.0 (base 53.5), simpler check than official | system line + `Database schema:` CREATE TABLE + `Question:`; thinking off | own GGUF, 351 downloads, Nov 2026, only 240 training updates |
| SLM-SQL 0.5-1.5B | Qwen2.5-Coder | 1.12 GB (1.5B) | Apache 2.0 | SQLite | BIRD 67.1 with 64 candidates | paper's | mradermacher GGUF, about 500 downloads |
| XiYanSQL 3B | Qwen coder | 1.93 GB | card says Apache; lineage risk | SQLite, PostgreSQL, MySQL | BIRD 55.1 | M-Schema | third-party GGUF; do not ship without legal answer |
| prem-1B-SQL [18] | 1B coder | UNVERIFIED | card conflicts (Apache tag, MIT text) | SQLite | BIRD private 51.54, Spider 85 (self) | own | third-party GGUF, 2024 |
| SLMAgents Text2SQL-R1-1.5B [19] | Qwen2.5-Coder-1.5B | about 1.1 GB (UNVERIFIED) | Apache 2.0 | SQLite; tags claim more | "85%" on 100 Spider and a 20-question own set | schema + `### SQL Query` | **red flags:** claims to beat frontier cloud models, tiny test sets, 145 downloads, two weeks old. Do not use |
| gemma3-1b text-to-sql (litert-community) [8] | Gemma 3 1B | UNVERIFIED | Gemma, gated | UNVERIFIED | none read | - | demo sample |
| t5-small-awesome-text-to-sql [20] | T5-small | tiny (UNVERIFIED) | Apache 2.0 | generic | none published | table list as CREATE TABLE | 2023 toy; not usable for our schema size |

No small model tuned for **T-SQL** with published accuracy and real adoption was found (searched Hugging Face for `tsql`, `postgres-sql`) [21].

## C. Open-source text-to-SQL projects

Stars, last push, licence from the GitHub API on 2026-12-30 [16]. "Small local models" below means: none of these pages gave a measured result for 1-2B models (UNVERIFIED for every project).

| Project | Stars | Last push | Licence | Language | What it has that we do not | Reuse in .NET |
|---|---|---|---|---|---|---|
| Chat2DB | 28.4k | 2026-12 | modified Apache 2.0 (extra conditions from 5.3.0) | Java | full SQL client | no |
| pandas-ai | 24.0k | 2025-10 | custom | Python | dataframe chat | no |
| Vanna | 23.8k | **archived**, 2026-02 | MIT | Python | retrieval over verified question-SQL pairs | idea only |
| DB-GPT | 20.5k | 2026-12 | MIT | Python | agent platform (details not read) | no, heavy |
| Wren AI | 18.7k | 2026-12 | Apache 2.0 core, other paths AGPL / CC BY | Python/Rust | semantic layer in YAML, memory, dry-plan validation, value profiling | ideas; it is now a tool for coding agents, the old chat app is "Classic" [17] |
| SQLBot | 7.4k | 2026-12 | modified GPLv3, logo must stay | Python/JS | RAG chat BI | no (licence) |
| sqlchat | 5.9k | 2026-12 | MIT | TypeScript | chat SQL editor | no |
| nao | 2.1k | 2026-12 | Apache 2.0 | TypeScript | context files, evaluation of context (from its description) | ideas |
| DB-GPT-Hub | 2.0k | 2025-07 | MIT | Python | fine-tuning recipes | later, if we train |
| PremSQL | 461 | 2025-02 | none detected | Python | local-first pipeline with self-correction | no (no licence, stale) |
| XiYan-SQL | 1.0k | 2026-05 | Apache 2.0 | - | M-Schema, multi-generator | prompt format |
| Spider2 / BIRD-Interact | 0.9k / 1.0k | 2026 | MIT | Python | enterprise and multi-turn benchmarks | too hard for 2B |
| sql-eval | 743 | 2025-08 | Apache 2.0 | Python | evaluation harness + dialect question files | **yes** |
| hs-sql-agent / NaturalQuery (C#) | 13 / 4 | 2026 | Apache / MIT | C# | SQL AST guard over MCP; small NL2SQL library | too small to depend on |

**Build or reuse:** keep building. Every adopted project is Python, Java or TypeScript, so "sitting on top" means shipping a second runtime, against "install nothing extra". Our differences (end-user read-only connection, uploaded dictionary and ER diagram, clarifying question, .NET) are not offered as one piece by any project read. This rests on READMEs and metadata, not code reading.

**Testing note:** on the 2026 Mini-Dev leaderboard Claude Haiku 5.5 scores 59.6 on SQLite and Qwen3.6-35B-A3B 21.2 [15]. That is a harder, agent-style setting, so do not compare it with older BIRD numbers, and expect low scores for 2B models.

## D. Engines for a built-in AI connection

| Rank | Engine | Licence | How .NET uses it | Adds | Models: Qwen3.5-2B / Coder-1.5B / MiniCPM5-2B | Features | Maintenance / problems |
|---|---|---|---|---|---|---|---|
| 1 | llama.cpp server [22] | MIT | child process + HTTP (our OpenAI-compatible provider) | 27 MB Windows x64 CPU, 17 MB macOS arm64 (build b13810) | GGUF: unsloth (3rd party) / Qwen official / OpenBMB official [10][4] | `-c`, `--json-schema`, GBNF, `enable_thinking`, `--reasoning-budget`, stream, `/health`, API key | very active (several builds a day: pin one). App must build download + checksum + process supervision |
| 2 | Ollama 0.40.26 [23] | MIT | HTTP; optional `OllamaSharp` 5.5.7 | Windows zip 1.8 GB (includes NVIDIA libraries), macOS tgz 199 MB | two approved pulled; MiniCPM5 `openbmb/` tag | `num_ctx`, `think`, JSON schema, stream, pull with progress and digest | active. Standalone zip is documented for embedding. Trimming GPU libraries for CPU-only: UNVERIFIED |
| 3 | LLamaSharp 1.1.2 [24] | MIT | NuGet `LLamaSharp` + `LLamaSharp.Backend.Cpu` 1.1.2 | 67 MB backend package | same GGUF | context size, GBNF, stream, cancel in code | release 2026-12-19, pinned to llama.cpp v1.1.1; new architectures wait for a release; a native crash takes the app down; chat template, thinking, download are ours. Qwen3.5 on 1.1.2 not tested |
| 4 | Foundry Local 2.5.0 [25] | SDK MIT; native licence has a data-collection clause; models keep own licences | NuGet `Microsoft.AI.Foundry.Local` 2.5.0, in process | about 20 MB (vendor) | ONNX catalog pages exist for both approved (contents not readable, UNVERIFIED); MiniCPM5 not found | catalog + download built in; context / thinking / schema control UNVERIFIED | Windows, macOS Apple silicon, Linux. Curated list limits our choice |
| 5 | ONNX Runtime GenAI 0.20.0 [26] | MIT | NuGet `Microsoft.ML.OnnxRuntimeGenAI` | 105 MB package | onnx-community (third-party) for both approved; MiniCPM5-1B only | Lark / JSON / regex constraints, C# API | active; more plumbing, fewer ready models |
| 6 | LiteRT-LM 0.21.0 [27] | Apache 2.0 | **no official .NET**; third-party `LiteRtLmSharp` 1.4.0 (about 5k downloads) | UNVERIFIED | all three from litert-community | constrained decoding (release note) | strong on phones, weak .NET path |
| 7 | llamafile 0.10.7 [28] | Apache 2.0 | child process + HTTP | 47 MB thin | same GGUF | llama.cpp features of its pinned commit | Windows needs `.exe` rename; little gain over rank 1 |
| 8 | MLC [29] | Apache 2.0 | no NuGet found | - | own format | - | not for this app |

Why llama.cpp first: smallest addition, full control of context, thinking and constraints, official GGUF for two of three models, and a crash does not kill the app. Why Ollama still matters: it works today. A cheap path: use an installed Ollama if found, else the bundled `llama-server`. This informs the architect; it is not the decision. Code signing, antivirus behaviour and cancel behaviour of a bundled binary were not checked (UNVERIFIED).

## E. Constrained output (JSON schema, grammars)

| Evidence | Result |
|---|---|
| Qwen2.5-Instruct 4-bit on Spider dev with a SQL grammar [30] | At 3B and 7B the grammar **lowered** accuracy (0.445 vs 0.477; 0.600 vs 0.643) because it rejected valid correct SQL. A gain at 1.5B was seen only in the search summary (UNVERIFIED) |
| Llama-3-8B fine-tune, WikiSQL, hard constraint (one author, not peer reviewed) [31] | 83.85% to 66.75% |
| "Let Me Speak Freely?" (format limits hurt reasoning) [32] vs dottxt rerun [33] | Disagree. The rerun found structured output equal or better (e.g. GSM8K 0.77 to 0.78) |
| GRID paper: about +13 points at 0.5B, +1 at 7B [34] | search summary only (UNVERIFIED) |

Support: Ollama JSON schema [13]; llama-server JSON schema and GBNF [22]; LLamaSharp GBNF [24]; ONNX GenAI Lark, JSON schema, regex [26].

**Recommendation:** do not write a SQL grammar; an incomplete one rejects good queries, and PostgreSQL plus T-SQL grammars are large. Keep the parser guard. The app already sends a JSON schema to Ollama (`src/DbSchemaChat.Web/Llm/OllamaProvider.cs:27`): for each small model, score it both ways (JSON reply vs one fenced SQL block) and keep the winner per model.

## Not verified, and how to close it

- No model run. After the yes: score approved models and extras on `sql-eval` PostgreSQL and T-SQL files plus our bigshop questions; record pass count and seconds on an office PC.
- PostgreSQL / SQL Server accuracy of every model here; CPU speed of MiniCPM5; MiniCPM5 thinking-off in Ollama.
- Foundry catalog file sizes and controls; bundled-binary signing, antivirus, cancel.
- Pages were read with a fetch tool or text filtering; recheck any number before quoting it outside.

## Sources (all read 2026-12-30)

1. Local `ollama list` / `ollama show` (0.40.26)
2. Ollama tags: https://ollama.com/library/qwen3.5/tags , https://ollama.com/library/lfm3/tags , https://ollama.com/library/gemma3/tags , https://ollama.com/library/granite4.2/tags , https://ollama.com/openbmb/minicpm5-2b/tags
3. https://huggingface.co/openbmb/MiniCPM5-2B
4. https://huggingface.co/openbmb/MiniCPM5-2B-GGUF , https://huggingface.co/openbmb/MiniCPM5-1B-GGUF
5. https://huggingface.co/Privoid-ai/Privoid-SQL-Qwen3.5-2B , https://huggingface.co/Privoid-ai/Privoid-SQL-Qwen3.5-2B-GGUF
6. https://huggingface.co/LiquidAI/LFM3-1.7B/raw/main/LICENSE
7. https://huggingface.co/AlioLeuchtmann/flash-sqlite , https://huggingface.co/mradermacher/flash-sqlite-GGUF
8. https://huggingface.co/litert-community (Qwen3.5-2B, Qwen2.5-Coder-1.5B-Instruct, MiniCPM5-1B, MiniCPM5-2B, gemma3-1b-ft-text-to-sql)
9. https://github.com/OpenBMB/MiniCPM/blob/main/docs/deployment/ollama.md , .../llama_cpp.md
10. https://huggingface.co/unsloth/Qwen3.5-2B-GGUF , https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF , https://huggingface.co/onnx-community/Qwen3.5-2B-ONNX-OPT , https://huggingface.co/onnx-community/Qwen2.5-Coder-1.5B-Instruct
11. https://huggingface.co/LiquidAI/LFM3-1.7B-GGUF , https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct-GGUF , https://huggingface.co/google/gemma-4-E2B-it-qat-q4_0-gguf , https://huggingface.co/google/gemma-3-1b-it-qat-q4_0-gguf , https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-E2B-2GB
12. https://huggingface.co/microsoft/Aion-1.0-Instruct-2.3B
13. https://docs.ollama.com/capabilities/structured-outputs
14. https://github.com/defog-ai/sql-eval (README and `data/`), https://github.com/defog-ai/defog-data
15. https://huggingface.co/datasets/birdsql/bird_mini_dev , https://github.com/bird-bench/mini_dev
16. GitHub REST API repository and search records, `https://api.github.com/repos/<owner>/<name>` (vanna-ai/vanna, Canner/WrenAI, eosphoros-ai/DB-GPT, OtterMind/Chat2DB, sinaptik-ai/pandas-ai, dataease/SQLBot, sqlchat/sqlchat, getnao/nao, premAI-io/premsql, XGenerationLab/XiYan-SQL, and the rest in table C), plus each LICENSE file
17. https://github.com/Canner/WrenAI (README, LICENSE)
18. https://huggingface.co/prem-research/prem-1B-SQL
19. https://huggingface.co/slmagents/SLMAgents-Text2SQL-R1-1.5B
20. https://huggingface.co/cssupport/t5-small-awesome-text-to-sql
21. https://huggingface.co/api/models?search=tsql , ?search=postgres-sql
22. https://github.com/ggml-org/llama.cpp (tools/server/README.md, releases b13810)
23. https://github.com/ollama/ollama (release v0.40.26, docs/windows.mdx, docs/api.md)
24. https://github.com/SciSharp/LLamaSharp ; https://www.nuget.org/packages/LLamaSharp.Backend.Cpu
25. https://github.com/microsoft/Foundry-Local (README, LICENSE) ; https://www.nuget.org/packages/Microsoft.AI.Foundry.Local ; https://ai.azure.com/catalog/models/qwen3.5-2b-generic-cpu , .../qwen2.5-coder-1.5b-instruct-generic-cpu
26. https://github.com/microsoft/onnxruntime-genai (README, docs/ConstrainedDecoding.md) ; https://www.nuget.org/packages/Microsoft.ML.OnnxRuntimeGenAI
27. https://github.com/google-ai-edge/LiteRT-LM ; https://www.nuget.org/packages/LiteRtLmSharp
28. https://github.com/mozilla-ai/llamafile
29. https://github.com/mlc-ai/mlc-llm
30. https://arxiv.org/html/2608.25761v1
31. https://github.com/CalvinL10/text2sql-constrained
32. https://arxiv.org/abs/2408.02442
33. https://blog.dottxt.ai/say-what-you-mean.html
34. https://arxiv.org/pdf/2607.11951
