# Cloud model candidates and what the measurement costs (task T4)

**Proposal only.** `crates/dbsc-ai/cloud_models.json` is not changed. Nothing was measured and no quality is claimed. Public pages were read on 2026-12-31 without a key; no project or sample data was sent.

**Answer first:** three candidates per provider (ADR 0002 section 3 allows at most three). All three runs of section 7 for all six are expected to cost about **USD 6.30**, at most about USD 32. Suggested spending limit on the new OpenRouter key: **USD 10**.

## Candidates

Prices are USD per million tokens. OpenRouter prices are those of the zero-retention endpoint, not of the model list (which can be lower).

| Provider | Exact id | Slot | Context | In | Out | Data policy shown | Three runs: expected / at most |
|---|---|---|---|---|---|---|---|
| openrouter | `qwen/qwen3-coder-30b-a3b-instruct` | cheap | 262,144 | 0.15 | 0.60 | ZDR endpoint (Amazon Bedrock), no safety retention | 0.16 / 0.89 |
| openrouter | `qwen/qwen3-coder` | open | 262,144 | 0.30 | 1.00 | ZDR endpoint (DeepInfra turbo), no safety retention | 0.30 / 1.62 |
| openrouter | `anthropic/claude-sonnet-4.6` | accurate | 1,000,000 | 3.00 | 15.00 | ZDR endpoints (Bedrock, Google Vertex), no safety retention | 3.24 / 20.46 |
| ollama-cloud | `gpt-oss:20b` | cheap | 128K | 0.07 | 0.30 | provider's statement, below | 0.13 / 0.43 |
| ollama-cloud | `gpt-oss:120b` | open | 128K | 0.15 | 0.60 | same | 0.27 / 0.89 |
| ollama-cloud | `glm-5.3` | accurate | 1M | 1.40 | 4.40 | same | 2.23 / 7.31 |

| Total | Expected | At most |
|---|---|---|
| OpenRouter | 3.70 | 22.97 |
| Ollama Cloud | 2.63 | 8.63 |
| Both | 6.33 | 31.60 |

- "Accurate" is a judgement from the model's size and price, not from a measurement.
- Ollama states (FAQ, docs.ollama.com/cloud): zero data retention; prompts and responses are processed to answer and are not stored, logged or trained on; account and usage metadata are kept. There is no per-request control. Its privacy page words it as "designed to minimize retention".
- OpenRouter: `zdr: true` follows the account's choice. A self-serve account **allows "safety retention" endpoints** unless it is set to "ZDR only". The three models above have none today. Set "ZDR only" anyway.
- OpenRouter charges 5.5% (at least USD 0.80) on a card purchase of credit; this is not in the figures.
- Ollama Cloud off-peak prices exist for some models, none of the three. Pay as you go needs no subscription.

## Entries for `cloud_models.json` (for the owner of that file)

```json
[
 {"provider":"openrouter","model":"qwen/qwen3-coder-30b-a3b-instruct","name":"Qwen3 Coder 30B","profile":"sql-block","sendTables":"wide","sendViews":false,"offered":false},
 {"provider":"openrouter","model":"qwen/qwen3-coder","name":"Qwen3 Coder 480B","profile":"sql-block","sendTables":"wide","sendViews":false,"offered":false},
 {"provider":"openrouter","model":"anthropic/claude-sonnet-4.6","name":"Claude Sonnet 4.6","profile":"sql-block","sendTables":"wide","sendViews":false,"offered":false},
 {"provider":"ollama-cloud","model":"gpt-oss:20b","name":"gpt-oss 20B","profile":"sql-block","sendTables":"wide","sendViews":false,"offered":false},
 {"provider":"ollama-cloud","model":"gpt-oss:120b","name":"gpt-oss 120B","profile":"sql-block","sendTables":"wide","sendViews":false,"offered":false},
 {"provider":"ollama-cloud","model":"glm-5.3","name":"GLM 5.3","profile":"sql-block","sendTables":"wide","sendViews":false,"offered":false}
]
```

## How the cost was estimated

- Per run 70 questions (12 + 22 + 36), taken as 80 calls to allow for asked-back questions and retries. Three runs: 240 calls.
- Input per call: 3,500 tokens. Measured here with the wide tables (local runs of 2026-12-31): at most about 2,600; views (run 2) and values (run 3) add some.
- Output per call: 200 tokens for a model that does not think (local runs: 66 to 322), 1,000 for a thinking one (gpt-oss, glm). An assumption, not measured.
- "At most": 420 calls of 6,000 in and 2,048 out (the app's output limit).
- Cost = calls x (in tokens x in price + out tokens x out price) / 1,000,000.

A limit of USD 10 covers the expected OpenRouter cost 2.7 times. It does not cover the "at most" figure; if the key runs out, the rest of a run fails and section 7 allows no second run. USD 25 covers the worst case.

## Risks to weigh before T5

1. **Thinking uses the 2,048 output tokens.** Ollama's page says `glm-5.3` thinks at level `max` unless told otherwise, and the app sends no `think`. It may often be cut off. `gpt-oss` thinks at `medium` and cannot be silenced by the app's request either. If cut-off answers are not acceptable for the accurate slot, `mistral-large-4` (0.70 / 2.10, 1M context) is the alternative; its thinking default was not read.
2. **The app's request excludes models.** It sends `temperature: 0` with `require_parameters: true`. No zero-retention endpoint of `openai/gpt-5.4-mini`, `openai/gpt-5.4-nano` or `anthropic/claude-haiku-5.5` lists `temperature`, so they are not candidates.
3. **One endpoint each** for the two Qwen models on OpenRouter: if it is down, the answer is "No provider of this model meets the privacy settings" (503), and there is no failover.
4. `openai/gpt-oss-120b` on OpenRouter (16 zero-retention endpoints, 0.03 to 0.35 in) was left out: its thinking cannot be turned off.

## UNVERIFIED

- That each request is accepted with a key (T5).
- Whether `anthropic/claude-sonnet-4.6` answers without thinking when the request says nothing about it. If it thinks, its expected cost is about USD 6.12.
- Whether any of the three Ollama Cloud models needs a paid plan (the price page says Pro gives "access to larger pro models" and names none), and that the ids work on `POST https://ollama.com/api/chat` (they are as listed by `https://ollama.com/api/tags`).
- Ollama's terms for use inside a product that is sold (already open in ADR 0002).

## Sources (read 2026-12-31)

`openrouter.ai/api/v1/models`, `/api/v1/endpoints/zdr`, `/docs/guides/features/zdr`, `/docs/faq`; `ollama.com/api/tags`, `/pricing`, `/privacy`, `/library/<model>`; `docs.ollama.com/cloud`, `/cloud/faq`, `/cloud/model-lifecycle`, `/capabilities/thinking`.
