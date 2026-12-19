---
source: concepts/architecture.md
source_hash: 5856da4455ae
---
# Architettura

## Principi

- **Un solo motore, adattatori sottili.** Tutta la logica finanziaria vive in
  `fairmark-core` (Rust). Gli adattatori traducono, non calcolano mai.
- **Il registro è l'unica fonte di verità.** `registry.rs` elenca ogni metodo con la sua
  versione, il suo tipo di input e il suo tipo di output. Gli JSON Schema di entrambi sono
  generati dai tipi Rust (`schemars`) e ogni adattatore è generato da essi: helper Python e la
  decodifica dei loro risultati, CLI, tool MCP, definizioni per il function calling,
  documentazione.
- **JSON ai confini.** I dati attraversano il confine Rust/Python come stringhe JSON con i
  decimali come stringhe. L'interfaccia FFI resta limitata a nove funzioni e ogni adattatore
  si testa con gli stessi casi.
- **Nessun I/O nel core.** Il core è una funzione pura dall'input al risultato. Telemetria,
  file e rete vivono solo negli adattatori.

## Struttura

```
crates/
  fairmark-core/    metodi, matematica decimale, explain, registro, errori (nessun I/O)
  fairmark-cli/     binario `fairmark`: methods | schema | codes | run | verify
  fairmark-py/      ponte PyO3 (9 funzioni), compilato da maturin come fairmark._engine
python/fairmark/    API Python, tool per il function calling, server MCP
skills/fairmark/    Agent Skill per Claude Code, Codex e agenti compatibili
tests/golden/       casi di riferimento condivisi (Rust + Python)
docs/               documentazione in inglese (en) e italiano (it)
roadmap/            roadmap.yaml → milestone, epic e task su GitHub
```

## Aggiungere un metodo

1. Implementarlo nel modulo del suo tema, `crates/fairmark-core/src/<tema>.rs`: una struttura
   di input (serde + `JsonSchema`, `deny_unknown_fields`, commento con le unità su ogni campo),
   una struttura di output (`Serialize` + `JsonSchema`, commento con le unità sul tipo e su ogni
   campo) e un tipo che implementa il trait `Method` (id, versione, titolo, descrizione,
   `compute`, e `validate` quando il metodo controlla il suo input: ogni controllo dell'input,
   ogni errore riportato, nessun calcolo; `compute` esegue per primi gli stessi controlli)
   (ADR 0009, ADR 0014 G5).
2. Aggiungere una riga all'elenco in `registry.rs`; `uv run just generate` scrive i suoi schemi
   di input e di output in `schemas/<metodo>/v1.json` e `schemas/<metodo>/v1.output.json` e
   li registra nello storico del metodo, `schemas/<metodo>/history.json`. Non scrive nulla che
   un altro metodo condivida, quindi due metodi aggiunti in parallelo non vanno in conflitto
   (ADR 0020); il riferimento dei metodi è generato dalla build della documentazione.
3. Aggiungere casi di riferimento in `tests/golden/<metodo>/` da una fonte indipendente.
4. Aggiungere un helper Python sottile in `python/fairmark/<area>.py`.
5. Scrivere la pagina metodologica in `docs/en/methods/` e la sua traduzione in
   `docs/it/methods/`.

Tool per il function calling, tool MCP e supporto CLI arrivano senza lavoro aggiuntivo.

## Prestazioni

Il motore è codice nativo senza astrazioni costose; un DCF completo con explain richiede
microsecondi. L'aritmetica decimale è più lenta della virgola mobile, per scelta: nella
valutazione l'esattezza conta più dei nanosecondi, e il motore resta di ordini di grandezza più
veloce di qualsiasi chiamata a un LLM. I metodi di analisi (`analysis.sensitivity`,
`analysis.scenarios`, `analysis.tornado`, `analysis.goal_seek`) eseguono ogni valutazione del
metodo interno in Rust, in una sola chiamata, senza costi per chiamata. La simulazione Monte
Carlo con seme esplicito è nella [roadmap](https://github.com/salvo8519/fairmark/issues/88).
