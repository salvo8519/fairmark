---
source: guides/mcp.md
source_hash: 3a97cc389359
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

In ascolto su `127.0.0.1`, il server risponde solo alle richieste indirizzate a quel nome: un
client in un container riceve HTTP 421 `Invalid Host header`. La
[guida rapida per n8n](quickstart-n8n.md) tratta questo caso.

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
  [function calling](function-calling.md#gli-schemi-visti-dal-modello)). Il motore accetta anche
  numeri JSON, e li legge in modo esatto.
- Argomenti letti dal motore così come il client li ha inviati (ADR 0022): il server prende dalla
  richiesta il testo di `params.arguments` e lo passa al motore invariato, su stdio e su entrambi
  gli ingressi di Streamable HTTP. Lo stesso testo degli argomenti dà lo stesso risultato o lo
  stesso report di errore della CLI. Una chiave scritta due volte è rifiutata con `FM-E001`
  `duplicate`; `NaN` e `Infinity` sono rifiutati come testo che non è JSON, senza pointer, come
  dalla CLI; ogni numero è letto in modo esatto, e uno con più cifre di quante un decimale ne
  contenga è arrotondato e segnalato con `FM-W001`. `FM-W017` non compare mai in un risultato
  MCP. Un membro `params`, `name` o `arguments` scritto due volte nella richiesta stessa è
  rifiutato con `FM-E001` `duplicate`, pointer `null` (la richiesta non è l'input). Se
  `arguments` è assente significa nessun argomento (`{}`); `"arguments": null` è passato al
  motore, che lo rifiuta come la CLI rifiuta `null`. Il server non usa mai gli argomenti così
  come li ha interpretati la libreria MCP: sul server avviato da `fairmark-mcp` (stdio o
  Streamable HTTP), se il testo di una chiamata non può essere associato alla chiamata, questa
  è rifiutata con `FM-E012` e nulla viene eseguito; in quel caso va segnalato. Un trasporto che
  non consegna il testo della richiesta, come il trasporto in memoria dell'SDK MCP, non è
  supportato: la chiamata è rifiutata con `FM-E029`, nulla viene calcolato, e la correzione
  indica le vie supportate (stdio, Streamable HTTP, oppure `fairmark.run` in Python, con gli
  stessi risultati).
- Limiti che appartengono alla libreria MCP, non a Fairmark. Un valore di `arguments` che non è
  un oggetto (un array, un numero, JSON malformato) è rifiutato dalla libreria prima che
  Fairmark lo veda: un errore JSON-RPC (`-32602` parametri non validi, o un errore di parsing);
  su stdio la libreria scarta senza risposta una riga che non è JSON. Un messaggio su stdio non
  ha limiti di dimensione; su Streamable HTTP la libreria risponde con HTTP 413 a un corpo della
  richiesta oltre 4 MiB. Byte che non sono UTF-8: su stdio ciascuno è sostituito da U+FFFD
  prima che Fairmark veda il testo, che il motore poi legge (un nome di campo o una stringa con
  quel carattere); su Streamable HTTP la libreria risponde alla richiesta con l'errore JSON-RPC
  `-32700` (errore di parsing) e nessun tool viene eseguito. Fairmark non può distinguere un
  U+FFFD che ha sostituito un byte da uno inviato dal client. Su stdio il server dà alla libreria un proprio lettore dello standard
  input, quindi lo standard input non è rediretto sul dispositivo nullo mentre il server è in
  esecuzione: l'output estraneo non può comunque raggiungere il flusso del protocollo, e nulla in
  Fairmark legge lo standard input.
