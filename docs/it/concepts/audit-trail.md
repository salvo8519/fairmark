---
source: concepts/audit-trail.md
source_hash: ed6ebfddf37f
---
# La tracciabilità del calcolo (audit trail)

--8<-- "docs/_includes/development-version.it.md"

Ogni risultato è una busta (envelope) in cinque parti, in questo ordine (ADR 0014 G4; versione
dell'envelope 2):

```json
{
  "method": "dcf.fcff",
  "value":   { "value_of_operations": "1421.48…", "equity_value": "1221.48…", "...": "..." },
  "explain": {
    "formula": "Value of operations = Σ FCFF_k × DF_k + TV_N × DF_TV; ...",
    "conventions": ["timing: end of period (flow k discounted at t = k)", "..."],
    "steps": [ { "label": "Period 1: present value", "formula": "120 / (1 + 0.1)", "value": "109.09…" } ]
  },
  "diagnostics": { "not_computed": [], "warnings": [], "checks": [] },
  "meta": { "engine_version": "…", "envelope_version": 2, "method_version": "7", "method_status": "available",
            "input_hash": "b963…", "number_format": "standard", "arithmetic": "decimal, 96-bit mantissa…",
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
  analista può rifare a mano qualsiasi passaggio; un agente li cita invece di ricalcolarli. Un
  valore attuale è mostrato come la divisione eseguita, `120 / (1 + 0.1)`; l'explain di una
  curva di tassi per periodo è una catena (vedi [sotto](#lexplain-di-una-curva)).
- **`explain.conventions`** dichiara ogni scelta che cambia il numero (tempistica dei flussi,
  attualizzazione del valore terminale). Le convenzioni non sono mai implicite.
- **`diagnostics`** dice che cosa il risultato non contiene, che cosa il lettore potrebbe non
  notare e che cosa è stato verificato, in tre elenchi sempre presenti, vuoti quando non c'è
  nulla da segnalare:
  - `not_computed`: una voce per ogni output non calcolato, `{pointer, reason_code, reason,
    missing_any_of, permitted}`. `pointer` è l'output dalla radice dell'envelope (`/value/...`);
    `reason_code` è `missing_input` (gli input che lo renderebbero calcolabile sono in
    `missing_any_of`, insiemi alternativi di pointer dell'input), `choice_required` (una
    classificazione da fornire, con i valori ammessi in `permitted`), `not_defined` (un termine
    fornito rende l'indice non definito, per esempio un capitale proprio negativo), `not_applicable`
    (nessun input potrebbe fornirlo nella forma data), `out_of_range` (il suo valore supera
    l'intervallo dei decimali, circa 7,9 × 10^28, mentre gli altri output vi rientrano) o
    `not_representable` (il suo valore rientra nell'intervallo dei decimali, ma il suo
    arrotondamento come richiesto, per esempio l'arrotondamento che un contratto di finanziamento
    stabilisce per un covenant, non è rappresentabile esattamente nel tipo decimale, da 28 a 29
    cifre significative). Una voce `out_of_range`, e solo una voce di questo tipo, riporta
    `inputs_to_change_pointers`: gli input forniti, dalla radice dell'input inviato, la cui modifica
    può riportare il valore nell'intervallo. In ordine di pointer.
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
- **`meta.arithmetic`** dichiara l'aritmetica del risultato: decimali con mantissa a 96 bit, i
  blocchi di calcolo (building block) calcolati in modo esatto e arrotondati una sola volta con
  le metà arrotondate alla cifra pari, e l'ampiezza di lavoro e il numero di termini del
  logaritmo e dell'esponenziale (il testo completo e la garanzia di ogni operazione sono in
  [precisione dei valori calcolati](determinism.md#precisione-dei-valori-calcolati)).
- **`meta.number_format`** è il formato in cui sono state lette le stringhe decimali
  dell'input, `standard` o `it`, sempre presente, `standard` quando l'opzione di esecuzione non è
  indicata (vedi [formati numerici](../reference/number-formats.md)). Non è un campo dell'input:
  non è in `meta.defaults_applied` e non modifica `meta.input_hash`.
- **`meta.defaults_applied`** elenca i valori predefiniti documentati che il motore ha assegnato
  perché i relativi campi non erano forniti, nell'ordine dell'input (una visita in profondità
  dell'input, con gli oggetti nell'ordine delle proprietà dello schema di input del metodo e gli
  array per indice, uguale per ogni metodo): per ciascuno, `pointer` (il suo JSON pointer, per
  esempio `/timing`), `value` (il valore assegnato, come sarebbe scritto nell'input) e `reason` (una
  riga). Ciascuno compare anche tra le prime voci di `explain.conventions`, con il prefisso
  "default:". L'elenco è vuoto quando non si applica alcun valore predefinito, come per ogni metodo
  senza valori predefiniti documentati; un campo fornito esplicitamente prevale sempre e non è mai
  elencato. I metodi DCF la usano per il loro input minimo (Decision 24 di SPEC-0001, si veda
  [`dcf.fcff`](../methods/dcf-fcff.md#input-minimo)); `dcf.fcff` elenca anche una posizione
  finanziaria netta non fornita, sottratta come zero con un'avvertenza (Decision 25): per questa
  voce `value` (`"0"`) è l'importo sottratto, non un valore da scrivere nel campo, che è una
  struttura, e il valore predefinito non entra in `meta.input_hash`. Allo stesso modo
  `ratios.debt_service` elenca un `reserve_balance` non fornito, assunto pari a zero con
  un'avvertenza (SPEC-0007 R13): il valore predefinito è riportato e non scritto nell'input, quindi
  non entra in `meta.input_hash`, e una riserva fornita come `"0"` ha un altro hash. Un metodo che
  assegna voci dell'input a destinazioni vi elenca anche ogni voce fornita la cui destinazione è un
  valore predefinito documentato: `pointer` è il pointer della voce, `value` la destinazione, e la
  convenzione riporta "assigned to" invece di "not given, set to" (R8 di SPEC-0005, si veda
  [`statements.reorganise`](../methods/statements-reorganise.md#valori-predefiniti)).

  Ogni metodo elenca ogni valore predefinito documentato che applica (issue #604). Un valore
  predefinito che lo schema di input indica con la parola chiave `default` è scritto nell'input
  coperto da `meta.input_hash`. Un valore predefinito indicato solo nella descrizione del campo è
  riportato e non scritto nell'input, quindi `meta.input_hash` resta quello di quando il campo non
  era elencato: il beta del debito di `coc.beta_relever`, `coc.beta_peers` e di `relever` in
  `coc.cost_of_equity` (0); il premio per il rischio paese (0), l'esposizione al rischio paese
  (1), il premio dimensionale (0) e il premio per il rischio specifico (0) di
  `coc.cost_of_equity`; la crescita di `tvm.annuity` e `tvm.perpetuity` (0); il valore attuale e
  la rata di `tvm.future_value` (0, quando l'altro è fornito); il valore iniziale (`guess`) di
  `tvm.irr` e `tvm.xirr` (0,1); la convenzione di calcolo dei giorni (`act_365_fixed`) e la
  capitalizzazione (`annual`) di `tvm.xnpv` e `tvm.xirr`; la data di valutazione di `tvm.xnpv`
  (la data del flusso meno recente); la crescita e il valore residuo di `tv.limited_horizon` (0), anche
  in `tv.compare`; il balloon (`balloon_amount`) di `loans.instalment` e
  `loans.amortisation_schedule` e i periodi di preammortamento di quest'ultimo (0, non con
  `bullet`, che non li prevede). Una sola regola vale per ogni metodo: un valore predefinito è
  elencato quando lo schema lo indica come valore, con la parola chiave `default` o come
  "Default: <valore>" nella descrizione del campo, compreso un elenco vuoto quando la
  descrizione indica `[]` come valore (gli elenchi dei metodi DCF); un valore predefinito indicato
  come "nessuno" non assegna nulla e non è elencato, perché la sua assenza significa che il campo
  non è usato (un limite alla crescita, un arrotondamento, le rettifiche di
  `statements.reorganise`). Le convenzioni proprie del metodo non ripetono un valore
  predefinito: un valore non fornito è riportato una sola volta, dalla sua riga "default:".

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

## L'explain di una curva

Con un tasso diverso per ogni periodo (`tvm.present_value` con `period_rates`, `dcf.fcff` e
`dcf.fcfe` con un tasso per periodo) l'explain è una catena, un passaggio per periodo, quindi la
sua lunghezza cresce con l'orizzonte e non con il suo quadrato:

| Passaggio | Formula | Valore |
| --- | --- | --- |
| Period 1: cumulative growth G_1 | `1 + 0.1` | `1.1` |
| Period 2: cumulative growth G_2 | `G_1 × (1 + 0.11)` | `1.221` |
| Period 2: discount factor | `1 / G_2` | `0.819000819000819000819000819` |
| Period 2: present value | `135 / G_2` | `110.56511056511056511056511057` |

`G_k` è la crescita cumulata fino alla fine del periodo k. Un flusso a fine periodo k si divide
per `G_k`, a inizio periodo per `G_(k−1)`, a metà periodo per `G_(k−1) × (1 + r_k)^0.5`. Ogni
valore mostrato, `G_k` compreso, è calcolato dalla crescita esatta e arrotondato una sola volta;
il `G` arrotondato mostrato non entra mai in un altro valore. Due conseguenze, dichiarate in
`explain.conventions`:

- ricalcolare le formule in modo esatto restituisce ogni valore mostrato;
- ricalcolare un passaggio dai valori arrotondati dei passaggi a cui fa riferimento restituisce
  il suo valore entro 0,5 + max(5, 4 / G) unità della sua ultima cifra, dove G è il valore
  mostrato per cui il passaggio divide o moltiplica: 5,5 unità quando quel G è almeno 0,8. Una
  crescita arrotondata alla griglia dei decimali ha un errore relativo fino a circa
  $6{,}3 \times 10^{-29}$, che un valore di 29 cifre significative trasforma in qualche unità.

Un `G` oltre l'intervallo dei decimali o sotto la loro precisione è mantenuto esatto: il suo
passaggio lo dichiara e mostra il decimale più grande (un limite inferiore) o 0 (il suo limite),
e un passaggio che divide per esso dichiara di dividere per il `G` esatto. Con un unico tasso
per tutti i periodi l'explain mantiene la potenza, `100 / (1 + 0.1)^3`.
