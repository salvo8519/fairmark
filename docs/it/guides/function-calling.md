---
source: guides/function-calling.md
source_hash: 00268edb32e9
---
# Function calling

--8<-- "docs/_includes/development-version.it.md"

Fairmark genera le definizioni dei tool per qualsiasi LLM che supporti il function calling. Sono
costruite dagli JSON Schema del motore, quindi corrispondono sempre all'implementazione.

| Provider | Definizioni | Formato |
| --- | --- | --- |
| Anthropic Messages API | `fm.tools.anthropic()` | `name`, `description`, `input_schema` |
| Chat Completions di OpenAI e compatibili | `fm.tools.openai(portable=False)` | `{"type": "function", "function": {...}}` |
| OpenAI Responses API | `fm.tools.openai_responses()` | `{"type": "function", "name": ..., "parameters": ...}` |
| Google Gemini | `fm.tools.gemini()` | `name`, `description`, `parametersJsonSchema` |
| Per nome del provider | `fm.tools.for_provider("ollama")` | il formato giusto per quel provider |
| Qualsiasi altro | `fm.tools.definitions(portable=False)` | `name`, `description`, `parameters` (JSON Schema) |

Ogni funzione qui sopra accetta anche due opzioni per nome, entrambe disattivate per
impostazione predefinita: `compact=True` (schemi più piccoli, vedi
[Profilo compatto](#profilo-compatto)) e `areas=[...]` (solo alcuni tool, vedi
[Sottoinsiemi di tool per area](#sottoinsiemi-di-tool-per-area)).

Provider supportati ed esempi completi: [Provider LLM](providers.md).

## Eseguire le chiamate

```python
result = fm.tools.dispatch(name, arguments)   # arguments: dict o stringa JSON
```

`dispatch` non solleva eccezioni su input non validi. Restituisce `{"error": <report>}`, da
rimandare al modello come risultato del tool perché corregga i parametri. Il report
([codici di errore](../reference/errors.md#il-report-di-errore)) indica l'argomento da
correggere con il suo JSON Pointer (`pointer`), il sottotipo (`reason`, per esempio `missing`,
`unknown_field`, `enum` o `sign`), i valori ammessi (`expected`) e la correzione (`fix`), ed
elenca in `errors` tutti gli errori dell'input trovati, così il modello li corregge tutti in
un solo passaggio.

Gli argomenti dati come testo JSON arrivano al motore senza modifiche: solo il motore legge il
JSON, quindi un testo non ben formato, una chiave scritta due volte o argomenti che non sono un
unico oggetto tornano con il report del motore stesso, lo stesso della CLI. Una mappa Python, o
un oggetto con `keys()` e `[]` come `sqlite3.Row`, è letta come oggetto; ogni altro valore (una
lista di coppie, `None`) non viene trasformato in un oggetto: il motore lo rifiuta allo stesso
modo, e un valore senza forma JSON (`d.items()`, un `set`) è rifiutato con `FM-E001` `type` al
suo pointer. Il server MCP prende da ogni richiesta il testo degli argomenti e lo passa a
`dispatch`, quindi si comporta come la CLI (vedi [server MCP](mcp.md#che-cosa-riceve-il-client)).
La suite di test verifica a ogni modifica che il core, l'SDK e `dispatch` diano lo stesso
risultato o lo stesso report di errore per ogni caso di riferimento (golden case) e per un
insieme di input malformati generati con seme fisso, il server MCP per ciascuno di essi su stdio
e su entrambi gli ingressi di Streamable HTTP, e la CLI per un campione con seme fisso.

```python
fm.tools.dispatch("fairmark_tvm_npv", '[["rate", "0.1"]]')["error"]["message"]
# 'invalid input: an array is given where an object is expected; give the fields by name'
```

Per esempio, con due errori:

```python
out = fm.tools.dispatch("fairmark_loans_instalment",
                        {"principal": "0", "number_of_instalments": 0,
                         "timing": "ordinary", "periodic_rate": "0.01"})
[e["pointer"] for e in out["error"]["errors"]]   # ['/principal', '/number_of_instalments']
```

Ogni elenco di definizioni termina con il tool `fairmark_codes`, qualunque cosa selezioni
`areas`. Non è un metodo: restituisce il
[catalogo dei codici](../reference/errors.md#il-catalogo-dei-codici), lo stesso di
`fm.codes()`, così il modello può consultare il significato e la correzione di ogni `code` che
riceve, in un report di errore o in `diagnostics.warnings`. Entrambi gli argomenti sono
facoltativi: `kind` (`error` o `warning`) e `code` (per esempio `FM-E004`). Li legge il
motore, quindi un argomento sbagliato torna come report di errore, come per un metodo (vedi
[il catalogo dei codici](../reference/errors.md#il-catalogo-dei-codici)).
`fm.tools.method_id` non lo converte, perché non indica alcun metodo.

In Python, `fm.FairmarkError` ha gli stessi campi come attributi: `err.pointer`,
`err.pointers`, `err.reason`, `err.expected`, `err.fix`, `err.missing_any_of` e
`err.errors`.

## Leggere i risultati

I client ignorano i campi che non conoscono; un campo nuovo è una modifica additiva. Un risultato può acquisire un campo nuovo senza cambiare versione del metodo,
in `value` o nell'envelope; leggi i campi che ti servono e tralascia gli altri (vedi
[versioni dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-versions),
in inglese).

## Metodi in anteprima

Ogni metodo ha uno stato, `available` (disponibile) o `preview` (anteprima), riportato da
`fm.methods()` (vedi lo
[stato dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-status), in
inglese). La definizione di un metodo in anteprima riporta "(preview)" dopo il titolo e la
frase `fm.tools.PREVIEW_NOTE` ("Status: preview. ...") nella descrizione, così il modello lo
sa prima di chiamare il tool e può dirlo all'utente. Le definizioni non contengono chiavi
aggiuntive, quindi ogni provider le accetta.

```python
[m["id"] for m in fm.methods() if m["status"] == "preview"]
```

## Nomi dei tool

Il metodo `dcf.fcff` diventa il tool `fairmark_dcf_fcff`. Usa `fm.tools.method_id(name)` per
la conversione inversa.

## Gli schemi visti dal modello

Gli schemi sono espansi (senza `$ref`) per la compatibilità tra fornitori. I campi decimali
sono dichiarati come stringhe con la grammatica dei numeri dell'ADR 0014 G7 (`pattern`
`^-?\d+(\.\d+)?([eE][+-]?\d+)?$`), e gli esempi li scrivono come stringhe; le descrizioni
dichiarano le unità in modo esplicito ("decimal fraction, 0.09 = 9%"), ed è questo che porta i
modelli a estrarre i tassi correttamente. La
variante portabile (`portable=True`, usata per Gemini e per i runtime locali di modelli
open-weight) dichiara i decimali come stringhe, trasforma i valori opzionali (`X or null`) in
semplici `X` (un campo opzionale è semplicemente non obbligatorio) e rimuove `pattern` e
`additionalProperties`. Le date sono stringhe ISO 8601 (`"2026-06-30"`) in entrambe le
varianti. La variante predefinita mantiene su ogni campo di importo l'annotazione
`x-fairmark-unit: "amount"` dello schema di input, così un client distingue gli importi dai
tassi; la variante portabile la rimuove insieme a `pattern`, e la descrizione del campo indica
l'unità.

Ogni parola chiave `type` indica un solo tipo, in entrambe le varianti e nel server MCP. Un
valore che può essere nullo è scritto `{"anyOf": [{"type": "string", ...}, {"type": "null"}]}`,
non `{"type": ["string", "null"]}`: entrambe le forme sono JSON Schema valido e accettano gli
stessi input, ma i client che traducono gli schemi degli strumenti in un dialetto a tipo unico
possono rifiutare una lista di tipi o perderne i vincoli. Gli schemi del registro in `schemas/`
mantengono la forma generata dal motore; vengono riscritte solo le definizioni degli strumenti
costruite a partire da essi. La CI verifica il server MCP con l'MCP Inspector, che non segnala
alcun problema di portabilità.

Invia i decimali come stringhe. Il motore accetta anche i numeri JSON, ma la maggior parte
delle librerie client legge un numero JSON negli argomenti di un tool come un numero in
virgola mobile binaria, che conserva circa 17 cifre significative: le cifre oltre si perdono
prima che Fairmark veda il valore, e nessuna avvertenza può recuperarle. `fm.tools.dispatch` legge
in modo esatto gli argomenti dati come testo JSON; il server MCP gli passa il testo degli
argomenti così come il client li ha inviati (vedi [il server MCP](mcp.md)). Con un dizionario già
letto dalla libreria client (LangChain, per esempio), passa al motore il puntatore di ogni valore arrivato come
float Python, e il motore segnala ciascuno di essi con l'avvertenza `FM-W017` in `diagnostics.warnings`;
l'envelope è quello del motore, invariato. L'SDK segnala un float allo stesso modo, con la
stessa funzione, quindi un valore dà le stesse avvertenze su ogni canale Python (vedi
[codici di avvertenza](../reference/warnings.md#i-float-su-ogni-canale-python-fm-w017)). Una
stringa con più cifre di quante un
decimale ne contenga è arrotondata e segnalata (vedi il
[riferimento degli errori](../reference/errors.md), grammatica dei numeri).

## Valori enumerati e loro significato

Molti campi accettano uno tra un insieme fisso di valori, ciascuno con un significato: i codici
civilistici di `statements.reorganise` (`A1`, `B6`, `B7`, ...), `period_0` e `period_1` in
`series.project`, i tipi di ammortamento di `loans.amortisation_schedule`. Il motore documenta
ogni valore separatamente; la definizione del tool trasforma l'elenco in un semplice `enum` e
aggiunge alla descrizione del campo il significato di ogni valore, così nulla va perso:

```text
`french` (constant instalment), `fixed_amortisation_schedule` (constant principal
portion) or `bullet` (principal repaid at t = n: with the last instalment in arrears, in
the maturity row in advance). Values: `french` (Constant instalment (French amortisation,
"ammortamento alla francese")); `fixed_amortisation_schedule` (Constant principal portion
("ammortamento all'italiana")); `bullet` (Interest only; the full principal is repaid at
t = n: with the last instalment in arrears, in the maturity row in advance).
```

## Esempi

Ogni definizione contiene esempi di input, presi dai casi di riferimento (golden case) del
metodo:

- l'esempio minimo: un input piccolo e tipico;
- dove utile, un esempio massimo: un input che mostra la maggior parte dei campi opzionali.

Nelle definizioni predefinite si trovano nella parola chiave `examples` dello JSON Schema dei
parametri (`[minimo, massimo]`). Nella variante portabile, dove alcuni fornitori rifiutano le
parole chiave che non conoscono, sono scritti nella descrizione ("Minimal input example:
{...}"), con ogni decimale scritto come stringa, come richiede lo schema portabile.
`fm.tools.examples("dcf.fcff")` li restituisce come dati.

Quale caso di riferimento (golden case) fornisce ogni esempio è stabilito in un piccolo file per
metodo, `tests/tool_examples/<metodo>.yaml`; `python scripts/tool_examples.py` copia gli input
in `python/fairmark/tool_examples/<metodo>.json` (generato, mai modificato a mano, parte di
`just generate`). I test verificano che ogni esempio sia valido rispetto allo schema del metodo
e che il motore lo esegua senza errori.

## Profilo compatto

`compact=True` produce definizioni più piccole per i client con un contesto limitato. Rimuove
solo annotazioni, mai una parola chiave di validazione: accetta quindi esattamente gli stessi
input della definizione senza `compact` e conserva il significato di ogni valore enumerato:

- una descrizione di almeno 40 caratteri, o un elenco di valori enumerati, già data prima nello
  stesso tool compare una sola volta: le occorrenze successive dello stesso campo non hanno
  descrizione;
- `"default": null` è rimosso (assente e null hanno lo stesso significato);
- i valori di `format` non standard (`uint32`) sono rimossi; `minimum` resta valido;
- nella variante portabile, l'indicazione sui decimali ripetuta su ogni importo è dichiarata una
  volta nella descrizione del tool, dove è più breve;
- resta solo l'esempio minimo.

Il `pattern` dei decimali resta su ogni importo: un importo con separatori delle migliaia
(`"1,200"`) o con il segno di percentuale (`"5%"`) è rifiutato prima della chiamata, come lo
rifiuterebbe il motore.

Il risparmio è maggiore per i metodi più grandi: circa un sesto per `statements.reorganise` e
un decimo per `dcf.fcff`, un terzo e un quinto nella variante portabile; i metodi piccoli
cambiano poco. Gran parte di uno schema grande è documentazione non ripetuta, e il profilo
compatto la conserva.

## Sottoinsiemi di tool per area

Un client che usa solo alcuni metodi può chiedere i tool di alcune aree. L'area è la parte
dell'identificativo del metodo prima del punto:

```python
fm.tools.areas()                                   # ["analysis", "coc", "dates", "dcf", ...]
fm.tools.definitions(areas=["dcf", "tvm"])         # solo i tool dcf.* e tvm.*
fm.tools.for_provider("ollama", compact=True, areas=["ratios"])
```

Una selezione vuota o un'area sconosciuta solleva `ValueError` con l'elenco delle aree note.
`dispatch` esegue comunque ogni tool: un sottoinsieme riduce ciò che il modello vede, non ciò
che Fairmark può eseguire.

## Numeri nel formato italiano

Ogni builder accetta `number_format` (`"standard"`, il predefinito, oppure `"it"`). Con `"it"`
ogni campo decimale degli schemi dichiara il pattern italiano, e le descrizioni del tool e dei
campi indicano il formato; il profilo portabile, che non porta pattern, lo indica solo nelle
descrizioni. Le chiamate devono poi essere lette nello stesso formato: passare lo stesso
`number_format` a `dispatch`, oppure costruire tutto da un solo `toolset`, che lega i builder e
`dispatch` al formato in modo che non possano differire:

```python
italian = fm.tools.toolset(number_format="it")
tools = italian.anthropic()                           # schemi con il pattern italiano
result = italian.dispatch(name, arguments)            # "1.000,5" è letto come 1000,5
```

Il modello non sceglie mai il formato: nessun tool ha un argomento `number_format`. Con `"it"`
i tool non portano esempi di input, che sono scritti nel formato standard; la descrizione del
tool dà esempi nel formato italiano e precisa che i numeri nelle descrizioni dei campi sono
scritti nel formato standard. Un formato sconosciuto solleva il report `FM-E001` del motore.
Vedi [formati numerici](../reference/number-formats.md).
