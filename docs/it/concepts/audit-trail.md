---
source: concepts/audit-trail.md
source_hash: 4d2fff194802
---
# La tracciabilità del calcolo (audit trail)

Ogni risultato è una busta (envelope) in cinque parti, in questo ordine (ADR 0014 G4; versione
dell'envelope 2):

```json
{
  "method": "dcf.fcff",
  "value":   { "value_of_operations": "1421.48…", "equity_value": "1221.48…", "...": "..." },
  "explain": {
    "formula": "Value of operations = Σ FCFF_k × DF_k + TV_N × DF_TV; ...",
    "conventions": ["timing: end of period (flow k discounted at t = k)", "..."],
    "steps": [ { "label": "Period 1: discount factor", "formula": "1 / (1 + 0.1)", "value": "0.909…" } ]
  },
  "diagnostics": { "not_computed": [], "warnings": [], "checks": [] },
  "meta": { "engine_version": "…", "envelope_version": 2, "method_version": "4", "method_status": "preview",
            "input_hash": "b963…", "number_format": "standard", "arithmetic": "decimal…",
            "defaults_applied": [] }
}
```

- **`value`** contiene i risultati, esatti, come stringhe decimali, ciascuna nel suo
  [testo canonico](#un-solo-testo-per-un-decimale). Il suo JSON Schema
  documenta ogni campo con la sua unità (`fairmark schema <metodo> --output`,
  `fm.output_schema(metodo)`); in Python `result.value` è decodificato in base a esso: ogni
  decimale diventa un `Decimal`, mentre etichette, id, versioni, puntatori e messaggi restano
  testo anche quando sembrano numeri.
- **`explain.steps`** elenca ogni calcolo intermedio con i numeri effettivi sostituiti. Un
  analista può rifare a mano qualsiasi passaggio; un agente li cita invece di ricalcolarli.
- **`explain.conventions`** dichiara ogni scelta che cambia il numero (tempistica dei flussi,
  attualizzazione del valore terminale). Le convenzioni non sono mai implicite.
- **`diagnostics`** dice che cosa il risultato non contiene, che cosa il lettore potrebbe non
  notare e che cosa è stato verificato, in tre elenchi sempre presenti, vuoti quando non c'è
  nulla da segnalare:
  - `not_computed`: una voce per ogni output non calcolato, `{pointer, reason_code, reason,
    missing_any_of, permitted}`. `pointer` è l'output dalla radice dell'envelope
    (`/value/...`); `reason_code` è `missing_input` (gli input che lo renderebbero calcolabile
    sono in `missing_any_of`, insiemi alternativi di pointer dell'input), `choice_required`
    (una classificazione da fornire, con i valori ammessi in `permitted`), `not_defined` (un
    termine fornito rende l'indice non definito, per esempio un capitale proprio negativo) o
    `not_applicable` (nessun input potrebbe fornirlo nella forma data). In ordine di pointer.
  - `warnings`: `{code, pointer, message}`, con un codice stabile `FM-Wnnn` documentato nei
    [codici delle avvertenze](../reference/warnings.md); ciascuna è riportata in
    `explain.conventions` come `warning FM-Wnnn: <message>`. Lo schema vincola `code` a
    `^FM-W[0-9]{3}$` e indica il catalogo dei codici con `x-fairmark-codes`; non enumera i
    codici, quindi un client accetta un codice aggiunto da una release successiva.
  - `checks`: ogni relazione che il metodo ha verificato, `{id, status, pointer, pointers}`,
    `status` `reconciled` o `not_checked` (una relazione che non quadra è un errore,
    `FM-E026`, mai un controllo).
- **`meta`** rende il risultato riproducibile: lo stesso `input_hash` con le stesse versioni
  produce sempre lo stesso valore. `meta.method_status` indica se il metodo era `available`
  (disponibile) o `preview` (anteprima) al momento dell'esecuzione (vedi lo
  [stato dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-status), in
  inglese); un risultato in anteprima va presentato come tale.
- **`meta.envelope_version`** è la versione di questo envelope: una modifica di `explain`,
  `diagnostics` o `meta` segue le regole di versionamento rispetto a essa, non rispetto alla
  versione del metodo (snapshot `schemas/envelope/v2.json`). La versione 2 ha aggiunto
  `meta.number_format` e il pattern di ogni codice di errore e di avvertenza; la versione 1,
  pubblicata con la 0.1.0-alpha.1, è conservata in `schemas/envelope/v1.json` (vedi
  [migrazione](../reference/migration.md)).
- **`meta.number_format`** è il formato in cui sono state lette le stringhe decimali
  dell'input, `standard` o `it`, sempre presente, `standard` quando l'opzione di esecuzione non è
  indicata (vedi [formati numerici](../reference/number-formats.md)). Non è un campo dell'input:
  non è in `meta.defaults_applied` e non modifica `meta.input_hash`.
- **`meta.defaults_applied`** elenca i valori predefiniti documentati che il motore ha
  assegnato perché i relativi campi non erano forniti, nell'ordine dell'input (una visita in
  profondità dell'input, con gli oggetti nell'ordine delle proprietà dello schema di input del
  metodo e gli array per indice, uguale per ogni metodo): per ciascuno,
  `pointer` (il suo JSON pointer, per esempio `/timing`), `value` (il valore assegnato, come
  sarebbe scritto nell'input) e `reason` (una riga). Ciascuno compare anche tra le prime voci di
  `explain.conventions`, con il prefisso "default:". L'elenco è vuoto quando non si applica
  alcun valore predefinito, come per ogni metodo senza valori predefiniti documentati; un campo
  fornito esplicitamente prevale sempre e non è mai elencato. I metodi DCF la usano per il loro
  input minimo (Decision 24 di SPEC-0001, si veda
  [`dcf.fcff`](../methods/dcf-fcff.md#input-minimo)); `dcf.fcff` elenca anche una posizione
  finanziaria netta non fornita, sottratta come zero con un'avvertenza (Decision 25): per
  questa voce `value` (`"0"`) è l'importo sottratto, non un valore da scrivere nel campo, che è
  una struttura, e il valore predefinito non entra in `meta.input_hash`. Un metodo che assegna voci dell'input a
  destinazioni vi elenca anche ogni voce fornita la cui destinazione è un valore predefinito
  documentato: `pointer` è il pointer della voce, `value` la destinazione, e la convenzione
  riporta "assigned to" invece di "not given, set to" (R8 di SPEC-0005, si veda
  [`statements.reorganise`](../methods/statements-reorganise.md#valori-predefiniti)).

Le etichette dei passaggi sono in inglese, perché fanno parte dell'output del motore. In
Python, `result.steps`, `result.conventions`, `result.diagnostics` e `result.meta` contengono la
stessa traccia come dati, con `result.not_computed`, `result.warnings`, `result.checks` e
`result.defaults_applied` come elenchi.

## Un solo testo per un decimale

Ogni decimale che il motore scrive, in un risultato o in un report di errore, ha un solo testo
canonico (ADR 0019):

- nessuno zero finale dopo il punto decimale: `906.25`, mai `906.250000`;
- nessun punto decimale per un numero intero: `96`, mai `96.0`;
- lo zero è `0`, senza segno, qualunque sia il calcolo che lo ha prodotto;
- uno zero prima del punto (`0.5`, mai `.5`) e mai un esponente, un `+`, un separatore delle
  migliaia o un simbolo di valuta.

Come pattern: `^-?(0|[1-9]\d*)(\.\d*[1-9])?$`. Due numeri uguali hanno lo stesso testo e due
testi diversi sono due numeri diversi, quindi due risultati si possono confrontare come testo:
in un test di snapshot, in un hash del JSON, in un confronto testuale di un file di audit.

La regola vale ovunque nell'output: `value`, il `value`, la `formula` e la `label` di ogni
passaggio, `explain.formula`, `explain.conventions`, `diagnostics`, `meta.defaults_applied`, le
celle di un'analisi, e `message`, `expected` e `fix` di un report di errore. Ne consegue che:

- **La scala non porta informazione.** Un importo arrotondato al centesimo è scritto `100.5`,
  non `100.50`. Che sia stato arrotondato, e come, lo dicono la convenzione e l'input che lo ha
  chiesto. La presentazione con un numero fisso di decimali spetta al client.
- **Decimale o intero lo dice lo schema, mai il testo.** Un campo decimale è una stringa, anche
  quando il suo valore è intero (`"96"`); un numero di periodi o di iterazioni è un numero JSON.
- **Un input mostrato di nuovo è il numero letto.** Un tasso inviato come `"0.050"` compare
  come `0.05` in una formula, in un output che lo ripete e in un messaggio. Il testo inviato dal
  chiamante compare solo come citazione, tra virgolette doppie e carattere per carattere, dove
  un messaggio riporta ciò che è stato inviato: il valore dato dell'avvertenza `FM-W001`, la
  stringa di `FM-W018`, una stringa rifiutata. Il motore scrive virgolette doppie proprie in due
  punti, e il decimale tra di esse è canonico come ogni altro: un valore predefinito
  documentato mostrato come sarebbe scritto nell'input (`set to "0"`), e l'esempio di una
  stringa decimale in una voce di `expected` (`a string such as "0.1"`).
- **Nessun numero cambia.** Il testo canonico è applicato quando il risultato lascia il
  motore, mai a un valore dentro un calcolo.

Un limite. `solved_input` di [`analysis.goal_seek`](../methods/analysis-goal-seek.md) è un
input da rieseguire, non un risultato, e non è riscritto: i decimali di `base_input` conservano
le cifre scritte dal chiamante (un numero JSON diventa una stringa con le stesse cifre), e la
variabile risolta ha la scala prodotta dalla ricerca, quindi può leggersi `"0.1000"` dove
`solution`, lo stesso numero nel testo canonico, si legge `"0.1"`.

`fairmark verify` confronta il `value` salvato nel suo testo canonico: un risultato salvato da
0.1.0-alpha.1, i cui decimali avevano zeri finali, risulta verificato quando i suoi numeri sono
gli stessi.
