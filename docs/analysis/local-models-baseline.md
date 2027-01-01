# Local model baseline, the app before the Phase 2 rebuild (2026-12-30)

**Answer: neither model is usable with today's flow.** Light (`qwen2.5-coder:1.5b`) got 3 of 18 right, Standard
(`qwen3.5:2b-q4_K_M`) 0 of 18. Light failed by writing until the output limit. Standard asked a question back instead
of writing SQL.

**This is a shortened run, not a full one.** It covers `shop` (12 questions) and only the first 6 of 22 easy `bigshop`
questions. `bigshop-hard` was **not run**. The coordinator changed the plan before any bigshop result existed: the small set had
already shown the flow does not work, a failing question can cost close to the full time limit, and the machine time
is needed to measure the rebuilt flow. The full easy and hard sets will be run on the rebuilt flow, and those runs
report E1 to E6 separately for a like-for-like comparison. The stop rule for the hard set was therefore never used.

## Method
- Only through `./model-test.command`. App code: `d484211`. The `shop` run built `29d2e2c`, whose `src/` is identical
  (docs-only difference). One pass per model, no re-runs.
- CPU only (`ollama ps`: 100% CPU), 4 threads, thinking off, context 8192, output limit 2048, temperature 0, time limit
  180 s per question, repair attempts 1 (app default), data sharing off. Ollama 0.40.26 (PLAN.md 9.11).
- All 30 questions run here are `scope: promised` (PLAN.md 9.6). **No stretch question was run.** The tags were set
  from question text only; some `shop` outcomes were already visible when I tagged.
- Before the baseline, one harness check ran (`--set shop --limit 1`, Light, Q1, correct, 12.8 s). Its files were
  discarded and it is not counted.

## Results (speed is this Mac, CPU only, 4 threads: far faster than an office PC)
| | Standard shop | Light shop | Standard easy 1-6 | Light easy 1-6 |
|---|---|---|---|---|
| Correct | 0/12 | 2/12 | 0/6 | 1/6 |
| Wrong result | 0 | 0 | 0 | 0 |
| Asked back, question was clear | 8 | 0 | 5 | 0 |
| Asked rightly, then asked again after the reply | 2 (Q10, Q11) | 0 | 0 | 0 |
| Asked, should have said "cannot answer" | 1 (Q12) | 0 | 0 | 0 |
| Said it cannot answer (wrongly) | 1 (Q2) | 0 | 0 | 0 |
| Output the app could not use (cut off) | 0 | 10 | 1 | 5 |
| Guard block, database error, timeout, prompt too big | 0 | 0 | 0 | 0 |
| Seconds, median / max | 12.9 / 21.2 | 35.6 / 69.7 | 17.9 / 80.6 | 133.0 / 164.4 |
| Prompt tokens per call | 753 to 807 | 723 | 5335 to 5350 | 5162 |
| Prompt characters | about 2,800 to 3,000 | about 2,800 | about 18,000 | about 18,000 |
| Model memory (`ollama ps`) | 2.2 GB | 1.6 GB | 2.2 GB | 1.6 GB |

The run files label Q10, Q11 and Q12 "Asked when the question was clear". The table above is the right reading; the
harness label is to be fixed with its next change.

Token counts are known only for replies the app accepted. All 69 tables were sent for every `bigshop` question.

## Where the time went on the slow questions
- **Every slow question was the model writing up to the output limit.** All 16 unusable replies ended with "The model
  reply was cut off", which `Llm/OllamaProvider.cs` raises when Ollama stops for length. 5,162 prompt + 2,048 output
  fits in 8,192, so it was the output limit, not the context.
- **No question reached the 180 s time limit**, but Light came close: 164 s.
- **Prompt reading was not the main cost.** On accepted replies it was 4 to 9 s for Standard, except the first
  `bigshop` question (30 s, nothing cached), and under 1 s for Light, whose accepted prompts were cached. An uncached
  read of the large prompt by Light was not measured. Model load was 3 s or less.
- Writing speed varied: about 13 to 55 tokens/s. At 13 tokens/s, 2,048 tokens take about 157 s.
- The app gives no timings for failed replies, so the split above is inferred for them, not measured.
- **For the output limit:** every accepted reply used 137 to 329 output tokens per call. A limit of 512 would cover
  all of them and cut the worst wait to about a quarter. Longer queries of the hard set are not covered by this data.

## Failure causes, with examples
**1. Light: runaway reply (15 of 18).** Only Q1, Q3 and E4 produced a reply, and all three were correct. The app
discards a cut-off reply, so what it was writing is unknown.
- E1 "How many customers do we have in each customer segment?" 151 s, cut off. Reference:
  `SELECT s.seg_nm, count(*) FROM cust_mst c JOIN cust_seg_lkp s ON s.seg_cd=c.seg_cd WHERE c.is_del='N' GROUP BY s.seg_nm`
- Q2 "How many orders are there in each status? Show the status name." 40 s, cut off.

What it did get right (E4): `SELECT whs_nm FROM whs_mst WHERE is_actv = 'N' ORDER BY whs_nm`, 13.7 s.

**2. Standard: asks instead of answering (13 clear questions, plus 3 other cases).** It never produced SQL.
- E1, reference as above. It asked: "Which date column should I use to determine if a customer is currently active?"
- E4 reference `SELECT whs_nm FROM whs_mst WHERE is_actv='N'`. It asked whether "not active" means `is_actv != 'Y'` or
  also something else.
- Q1 "How many customers are there in each city?" It asked: current address, or the city orders were shipped to.

The rules text in `Ask/Prompts.cs` invites a clarifying question, and `samples/shop/description.md` says "ask which
one" about last month. Standard raised date columns and status choices on questions that did not need them.

**3. Standard: wrong "cannot answer".** Q2: it said there is no table named `status`.

## Which model is better, and at what
- **Light** can write correct SQL (3 of 3 replies that finished), in 3 s on 6 tables and 14 s on 69 tables. It
  usually does not finish, and gets worse on the large prompt.
- **Standard** finishes and returns a well-formed reply (17 of 18) but did not write one query. It cannot be compared
  on SQL quality yet.
- Too little data to choose a default.

## What must change first for small models (ranked)
1. **A short reply form.** SQL only (or a small SQL block), explanation written by the app, output limit about 512.
   Addresses 16 of the 33 failures. Whether Light then finishes is not measured.
2. **Take "clarify" and "cannot answer" away from the model.** Ambiguity handled by the app's own choices, and no
   second question after the user has replied. Addresses 17 failures.
3. **Keep tokens, timings and the raw reply for failed answers.** Without them the runaway cannot be diagnosed.
4. **Send fewer tables.** 69 tables is about 5,300 tokens of which a query needs about 4 tables. Light's success rate
   fell and its failures got slower on the large prompt; how much narrowing helps is not measured.

## Defects for the builder (seen at `d484211`; later code not examined)
1. A cut-off or failed model reply returns 502 with no `details`, and the question is not saved in history.
2. The cut-off message advises raising the longest answer. For a runaway this only makes the wait longer.
3. After the user answers a clarifying question, the model may ask again (limit is 2 rounds).

## Sample database reload (incident)
- Before: 69 tables, all empty (the timeout test crash emptied the UNLOGGED tables).
- After `./model-test.command --seed-only`: 69 tables, 170,177 rows. The earlier run's per-question row counts match
  105 of 105, and 99 of 99 saved correct queries still equal their reference. Per-table counts of the first load were
  not saved; they are now in `samples/bigshop/counts.tsv` and checked before every run.
- `shop` unchanged (checksums of `ord_hdr` and `cust_mst` equal before and after).
- Tables stay UNLOGGED: the data lives in memory inside a 256 MB container that stood at 235 MB after the load, and
  logged tables would add log files there. The command reloads `bigshop` itself when it finds it empty or missing, and
  checks it again after each set.

## Limits
- 18 questions per model, one pass. Differences of one or two mean nothing.
- The Mac was shared: the builder was working on the app during the easy run, so timings there may be inflated.
- PostgreSQL only. Office PC speed is UNVERIFIED.

## Files
- Numbers per question: `local-models-baseline.json`
- Run files: `local-models-run-20261230-135902-shop.{md,json}`, `local-models-run-20261230-140926-bigshop-easy.{md,json}`
- Command: `./model-test.command <models> --set bigshop-easy --limit 6 --commit d484211` (`--help` for the rest)
