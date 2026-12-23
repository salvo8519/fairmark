---
source: guides/mcp.md
source_hash: 2c4d549874df
---
# Server MCP

--8<-- "docs/_includes/development-version.it.md"

`fairmark-mcp` espone ogni metodo come tool MCP. Per impostazione predefinita gira in locale
via stdio: non c'è un server da ospitare e nessun dato lascia il tuo computer. Con `--http`
espone il trasporto Streamable HTTP, per n8n e per gli altri client che si collegano via HTTP.

## Configura il client

```json
{
  "mcpServers": {
    "fairmark": { "command": "uvx", "args": ["--from", "fairmark[mcp]", "fairmark-mcp"] }
  }
}
```

In alternativa, installalo in un ambiente con l'extra `mcp`, `pip install "fairmark[mcp]"`, e
usa `"command": "fairmark-mcp"`. Anche un semplice `pip install fairmark` installa il comando,
ma senza l'extra si ferma subito indicando il comando di installazione qui sopra.

Per Claude Desktop, un'estensione che si installa da un solo file, senza questa
configurazione, è descritta in [Estensione per Claude Desktop](claude-desktop.md), con il suo
stato attuale.

Per Claude Code, un plugin installa il server insieme alla skill di Fairmark: vedi
[Skill per Claude e plugin per Claude Code](claude-skill-and-plugin.md).

## Modalità HTTP (n8n e client remoti)

```bash
fairmark-mcp --http                                # http://127.0.0.1:8765/mcp
fairmark-mcp --http --host 0.0.0.0 --port 8765 --log-format json
```

In n8n: aggiungi un **MCP Client Tool** al nodo AI Agent, scegli il trasporto HTTP Streamable e
imposta l'URL `http://<host>:8765/mcp`. L'agente vede ogni metodo di Fairmark come tool.

Il server ascolta su `127.0.0.1` per impostazione predefinita. Esponilo in rete solo dietro un
tuo sistema di autenticazione (reverse proxy, VPN): la modalità HTTP non ha un controllo
d'accesso integrato.

## Meno tool o tool più piccoli

Per impostazione predefinita il server elenca ogni tool con lo schema completo. Due opzioni
riducono ciò che il modello vede, per i client con un contesto limitato o un compito ristretto:

```bash
fairmark-mcp --areas dcf,tvm          # solo i tool di queste aree
fairmark-mcp --compact                # schemi compatti
fairmark-mcp --http --areas statements,ratios --compact
```

Nella configurazione del client si aggiungono ad `args`, per esempio `["--from",
"fairmark[mcp]", "fairmark-mcp", "--areas", "dcf,tvm"]`. Le aree sono la parte
dell'identificativo del metodo prima del punto (`analysis`, `coc`, `dates`, `dcf`, `loans`,
`rates`, `ratios`, `series`, `statements`, `tv`, `tvm`); una selezione vuota o un'area
sconosciuta arresta il server con l'elenco di quelle note. Il profilo compatto è quello del
[function calling](function-calling.md#profilo-compatto): sono accettati esattamente gli stessi
input che senza di esso, e ogni valore enumerato conserva il suo significato. Un tool fuori
dalle aree scelte non è elencato, ma una sua chiamata viene comunque eseguita.

## Numeri nel formato italiano

`--number-format it`, in modalità stdio e HTTP, fa leggere a ogni tool le stringhe decimali nel
formato italiano (`"1.000,5"` vale 1000,5): gli schemi che il modello vede dichiarano il pattern
italiano e indicano il formato, e ogni chiamata è letta in quel formato. Il formato è fissato
all'avvio del server, mai scelto dal modello; un formato sconosciuto ferma il server con il
report `FM-E001` del motore. Vedi [formati numerici](../reference/number-formats.md).

```bash
fairmark-mcp --number-format it
fairmark-mcp --http --number-format it --areas dcf
```

## Log

I log vanno su stderr; `--log-format json` scrive un oggetto JSON per riga con il tool, l'esito
(`ok` o un codice di errore), la durata e l'hash dell'input. I log non contengono mai valori
finanziari.

## Che cosa riceve il client

- Un tool per metodo (`fairmark_dcf_fcff`, `fairmark_tvm_npv`, ...), con lo schema di input
  completo, marcato come di sola lettura e idempotente.
- Il significato di ogni valore enumerato nella descrizione del campo, ed esempi di input presi
  dai casi di riferimento (golden case) nella parola chiave `examples` dello schema (prima il
  minimo, poi il massimo dove utile; vedi [function calling](function-calling.md#esempi)).
- Lo stato e la versione di ogni metodo nel campo `_meta` del tool, per esempio
  `{"fairmark/status": "available", "fairmark/method_version": "2"}`; lo stato è
  `"available"` oppure `"preview"` e la versione è quella che ogni risultato riporta in
  `meta.method_version` (vedi
  [versioni dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-versions),
  in inglese). La descrizione di un tool in anteprima riporta "(preview)" dopo il titolo e una
  frase che inizia con "Status: preview", così il modello lo vede prima della chiamata. La
  pagina sullo
  [stato dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-status)
  (in inglese) definisce i due stati.
- Risultati che possono acquisire campi nuovi senza cambiare versione del metodo: i client
  ignorano i campi che non conoscono; un campo nuovo è una modifica additiva.
- Risultati che possono acquisire nuovi valori enumerati all'interno di una versione del
  metodo: un valore aggiunto a un'enumerazione di output non è una modifica incompatibile,
  quindi un client accetta un valore che non conosce (per esempio mostrandolo come testo)
  invece di rifiutare il risultato.
- Il tool `fairmark_codes` e le risorse `fairmark://codes`, `fairmark://codes/errors`,
  `fairmark://codes/warnings` e `fairmark://codes/{code}`: il
  [catalogo dei codici](../reference/errors.md#il-catalogo-dei-codici), intero, per tipo o
  una sola voce. Un codice sconosciuto è rifiutato con `FM-E028`.
- Istruzioni del server che chiedono al modello di usare i tool per ogni numero, di citare
  `explain.steps`, di dichiarare all'utente quando un risultato proviene da un metodo in
  anteprima e di presentare ogni risultato come un calcolo sotto la responsabilità
  dell'utilizzatore, mai come una consulenza (vedi le [avvertenze legali](../disclaimer.md)).
- Risultati come contenuto strutturato (la busta JSON completa) e come testo.
- Errori segnalati con `isError`, con il report di errore completo come contenuto
  strutturato: il codice stabile, l'argomento da correggere (`pointer`), il sottotipo
  (`reason`), i valori ammessi (`expected`), la correzione e tutti gli errori dell'input
  trovati (`errors`), così il modello può correggere la chiamata in un solo passaggio (vedi
  [il report di errore](../reference/errors.md#il-report-di-errore)).
- Decimali dichiarati come stringhe in ogni schema dei tool (vedi
  [function calling](function-calling.md#gli-schemi-visti-dal-modello)). Un client che invia
  un numero JSON con più di 17 cifre significative perde cifre nella libreria MCP, che lo legge
  come numero in virgola mobile binaria prima che Fairmark lo veda. Il server passa al motore il
  puntatore di ogni argomento arrivato in virgola mobile, e il motore lo segnala con l'avvertenza
  `FM-W017` in `diagnostics.warnings`, a quel puntatore, riportato nelle convenzioni come
  ``warning FM-W017: `/rate` arrived as a binary floating-point number (…)``; il server non
  modifica mai il risultato. L'SDK, il function calling e LangChain segnalano i float allo
  stesso modo.
- Argomenti letti dal lettore JSON della libreria MCP, non dal motore: il server li riceve già
  interpretati, quindi alcuni input arrivano a Fairmark modificati. Una chiave scritta due volte
  viene eseguita con il suo ultimo valore, senza errore. `NaN`, `Infinity` e `1e400` sono
  rifiutati con `FM-E001` al pointer dell'argomento; la CLI rifiuta `NaN` e `Infinity` come
  testo che non è JSON, senza pointer, e il suo report per `1e400` in un campo intero cita il
  numero come scritto. `-0` è letto come `0`. Un numero frazionario è un float binario e dà
  `FM-W017`, come sopra. Ogni altro input dà lo stesso risultato o lo stesso report di errore
  della CLI e dell'SDK.
