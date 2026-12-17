---
source: reference/errors.md
source_hash: 53956351c69b
---
# Codici di errore

I codici sono stabili: una volta rilasciato, un codice non cambia mai significato. Ogni
adattatore (Python, CLI, MCP, function calling) riporta un errore con lo stesso report,
descritto sotto: il codice, il messaggio e i campi che servono a un client per correggere
l'input senza leggere il messaggio. I messaggi sono in inglese. I messaggi indicano il campo
da correggere con il suo JSON Pointer (RFC 6901), per esempio `/stages/0/flows/1`, e la
correzione da apportare. Per un metodo valutato da un'analisi, il messaggio mantiene il
pointer interno a `base_input`, mentre il `pointer` del report parte dalla radice dell'input
dell'analisi, sotto `/base_input` (per esempio `/base_input/wacc`).

## Il report di errore

Una chiamata rifiutata restituisce `{"error": <report>}` (ADR 0014 G5):

```json
{"error": {
  "code": "FM-E001",
  "message": "invalid input: `number_of_instalments` must be between 1 and 10000 (got 0)",
  "pointer": "/number_of_instalments",
  "pointers": [],
  "reason": "range",
  "expected": ["a whole number from 1 to 10000"],
  "fix": null,
  "errors": [
    {"code": "FM-E001",
     "message": "invalid input: `number_of_instalments` must be between 1 and 10000 (got 0)",
     "pointer": "/number_of_instalments", "pointers": [], "reason": "range",
     "expected": ["a whole number from 1 to 10000"], "fix": null},
    {"code": "FM-E001", "message": "invalid input: `principal` must be greater than 0 (got 0)",
     "pointer": "/principal", "pointers": [], "reason": "range",
     "expected": ["an amount greater than 0"], "fix": null}
  ]
}}
```

| Campo | Contenuto |
| --- | --- |
| `code` | Il codice stabile della tabella sotto. |
| `message` | Che cosa non va e, quando è noto, come correggerlo, in inglese. Lo stesso testo di prima che il report avesse gli altri campi. |
| `pointer` | JSON Pointer del campo da correggere, sempre dalla radice dell'input inviato (dentro un'analisi, sotto `/base_input`); `""` (il pointer vuoto) per l'input nel suo insieme, per esempio un input che non è un oggetto. È `null` solo per un testo che non è JSON (`reason` `syntax`, il messaggio indica riga e colonna), per un errore sollevato durante il calcolo che nessun singolo campo causa (per esempio `FM-E005`, `FM-E008`, `FM-E012`, o un `FM-E026` il cui messaggio indica solo voci considerate pari a zero per default), per `FM-E027`, che indica i suoi input in `missing_any_of`, e per `FM-E007` quando l'id del metodo non fa parte dell'input (l'argomento del metodo della CLI, di `fairmark.run` o di una chiamata di tool; dentro un'analisi è `/method`). |
| `pointers` | Tutti i campi di una relazione: i due lati di una quadratura `FM-E026`, i due campi di un conflitto, un valore e il campo da cui dipende il suo dominio (un `/rate` nominale e il suo `/compounding`, se indicato, o `/from`, una tecnica di un'altra base e `/basis`, `metric_value` e `metric` di un multiplo di uscita), un campo mancante e la chiave scritta male che lo rappresenta; vuoto quando l'errore riguarda un solo campo. Ogni campo indicato da `pointer` e `pointers` è nell'input inviato, oppure è un campo da indicare (`reason` `missing` o `requires`, per esempio `/inflation` di `FM-E024`), definito dallo schema di input; una voce `requires` è collocata su un campo inviato. Un campo lasciato al suo default (un `compounding`, `timing`, `terminal` o un campo dei termini non indicato, una voce del bilancio considerata pari a zero) non è mai indicato, anche se il messaggio può dire quale default è stato usato, e un conflitto indica solo i campi presenti. |
| `reason` | Il sottotipo dell'errore (valori sotto), che distingue le condizioni che condividono un codice, soprattutto `FM-E001`; `null` quando il codice ha un solo significato. |
| `expected` | Una lista di stringhe. Quando i valori ammessi formano un elenco chiuso, i valori letterali: i valori di un'enumerazione (`reason` `enum`, e gli id dei metodi di `FM-E007`), i campi che un oggetto accetta (`unknown_field`, compreso il tag di un oggetto etichettato internamente), le chiavi di una scelta scritta come oggetto con una sola chiave (`length`, `unknown_field`). Altrimenti brevi descrizioni della forma ammessa in parole semplici, per esempio `"an amount greater than 0"` o `"a whole number of 0 or more"`, mai il nome di un tipo Rust. Vuota quando non sono noti. Quando anche il messaggio cita i valori ammessi, l'elenco completo è `expected`, non il messaggio. |
| `fix` | Una frase che risolve l'errore; `null` quando il messaggio è l'unica indicazione. La formulazione è un'indicazione e può cambiare tra un rilascio e l'altro; fai affidamento su `code`, `pointer` e `reason`. |
| `missing_any_of` | Solo `FM-E027`: insiemi alternativi di pointer dell'input, ciascuno dei quali basta a portare l'input sopra il minimo del metodo, per esempio `[["/closing/cash"], ["/closing/current_assets"]]`. |
| `errors` | Tutti gli errori trovati, almeno uno (`minItems` 1), nell'ordine canonico descritto sotto; il primo è il report di primo livello stesso. Le voci non hanno un proprio `errors`. |

**Ordine delle voci.** Le voci di `errors` sono in un ordine canonico, così l'ordine delle
chiavi dell'input non cambia nulla nel report (ADR 0014 G5, decisione del maintainer del
2026-11-17): prima le voci senza `pointer`; poi per `pointer`, token per token come lo scrive
la RFC 6901, con un indice di array confrontato come numero e prima di un nome (`/periods/2`
prima di `/periods/10` e prima di `/periods/total`; `01` è un nome, non un indice); poi per
`code`; poi per `message`; le voci uguali su questi tre per `reason`, poi `pointers`,
`expected`, `fix` e `missing_any_of`, così l'ordine è totale. Il primo livello è la prima voce. L'ordine in cui il metodo
controlla l'input decide quali errori vengono trovati, mai dove sono elencati: la prima voce
non è necessariamente l'errore a cui si sarebbe fermato un singolo controllo.

**Tutti gli errori dell'input, in una chiamata.** Ogni metodo valida tutto l'input prima di
calcolare qualsiasi cosa: la validazione prosegue dopo un rifiuto e riporta tutti gli errori che
trova. Un controllo che dipende da un input rifiutato viene saltato (per esempio il conteggio
dei tassi quando uno stadio del DCF è rifiutato, il confronto di una crescita con un tasso a sua
volta rifiutato, o il resto di una rettifica i cui importi non sono uno per esercizio); un
controllo che non ne dipende viene comunque fatto (un `wacc` rifiutato non nasconde una crescita
terminale rifiutata, un `principal` rifiutato non nasconde un tasso fuori intervallo).

- **Lettura dell'input.** Viene riportato ogni campo che non si riesce a leggere: il primo
  come lo riporta `serde` (ADR 0013), e ogni altro valore di tipo errato, campo obbligatorio
  mancante e valore sconosciuto di un'enumerazione, ciascuno con il messaggio, il pointer, la
  reason, `expected` e `fix` che avrebbe se fosse l'unico errore. Il testo viene anche letto
  come JSON e percorso secondo lo schema del metodo, e vengono riportate tutte le chiavi
  sconosciute, tutte le chiavi indicate due volte nello stesso oggetto e tutti gli oggetti
  scritti come array posizionale, ciascuno con il suo pointer. Una chiave sconosciuta riporta in
  `expected` i campi che il suo oggetto accetta e una `fix` che indica il campo ammesso più
  vicino quando la chiave sembra un errore di battitura, senza distinguere maiuscole e
  minuscole (per esempio "rename `wac` to `wacc`"). `reason` `syntax` vale solo per un testo
  che non è JSON; un valore di tipo diverso per una scelta (`true` per `timing`, o un oggetto
  per `formula`) è `enum` sul suo campo, con i valori ammessi. Un campo ha la stessa reason e
  lo stesso `expected` ovunque si trovi: dentro una tecnica di `tv.compare` come nella tecnica
  indicata direttamente.
- **Errori di lettura e controlli del metodo.** Quando l'input non si riesce a leggere, i
  controlli del metodo vengono eseguiti comunque sui campi letti, e i loro errori sono
  riportati insieme a quelli di lettura: un `"+0.1"` in un tasso non nasconde un'aliquota di -1.
  Ogni valore rifiutato è sostituito da uno che lo schema accetta solo per poter leggere
  l'input, e quel valore non decide mai un errore riportato: il valore è rifiutato dove viene
  messo (una tecnica di `tv.compare` con due chiavi è sostituita per intero, quindi nulla al suo
  interno è riportato oltre alla sua voce `length`). Ogni errore dipende da campi
  noti: il suo `pointer`, i suoi `pointers` e i campi che il suo controllo ha letto in altro
  modo (per esempio la proiezione di uno stadio, che decide i campi che lo stadio accetta).
  Viene riportato solo quando nessuno di essi è un campo rifiutato, un campo al suo interno o
  un campo che lo contiene: con `compounding` rifiutato, la regola di `rate`, che ne dipende,
  non viene controllata; con `stages/0/periods` rifiutato, un `cost_of_equity` di -5 viene
  comunque riportato. Un controllo non si ferma mai a un rifiuto prima di un controllo che non
  ne dipende.
- **Una chiave scritta male rappresenta il suo campo.** Una chiave con un suggerimento di
  rinomina (`wac` per `wacc`) vale come il campo che indica: nessun controllo che dipende da
  quel campo viene riportato e, quando il campo è obbligatorio, la sua voce `missing` ha
  `pointers` `[campo, chiave]` (per esempio `["/wacc", "/wac"]`) e la stessa fix della chiave,
  "rename `wac` to `wacc`".
- **Una voce per condizione.** Un oggetto scritto come array è un solo errore `type`
  sull'oggetto, senza errori per i suoi elementi. Una condizione incontrata più volte (una
  crescita costante controllata per ogni periodo) è riportata una volta. Quando il tag di un
  oggetto è rifiutato (il `kind` di una rettifica di `statements.reorganise`, mancante o
  sconosciuto), l'errore del tag è l'unica voce di quell'oggetto, con le sue chiavi
  sconosciute: gli altri campi dipendono dal tipo e non vengono indovinati. Una chiave
  sconosciuta di un oggetto così riporta in `expected` i campi di tutti i tipi.
- **Grammatica dei numeri.** Un decimale è un numero JSON o una stringa con la grammatica dei
  numeri dell'ADR 0014 G7, `^-?\d+(\.\d+)?([eE][+-]?\d+)?$`: punto decimale, cifre da entrambi
  i lati, un esponente facoltativo con segno facoltativo (`"1E-7"`, `"1e+3"`), nessun altro
  segno salvo un meno iniziale, nessun separatore delle migliaia e nessun simbolo di valuta.
  Una stringa fuori dalla grammatica (`"+0.1"`, `".1"`, `"1."`, `"1_000"`, `"1,000"`) è `type`
  sul suo campo, in tutti i metodi; per una virgola decimale o più punti (`"1.000,5"`,
  `"1.000.000"`) il `fix` indica il formato numerico italiano. Il `pattern` di ogni campo
  decimale dello schema di input di ogni versione corrente dei metodi è questa grammatica,
  ripresa dalla definizione con cui legge il motore, quindi validare un input rispetto al suo
  schema accetta esattamente le stringhe che il motore accetta; gli snapshot della
  0.1.0-alpha.1 pubblicano `[eE]\d+`, senza il segno dell'esponente (vedi
  [migrazione](migration.md)). Una stringa scritta come un solo
  gruppo di migliaia italiano in un campo di importo (`"12.500"`) è letta come è scritta e genera
  l'avvertenza `FM-W018` (vedi [codici di avvertenza](warnings.md)).
- **`null` equivale all'assenza.** Un membro `null` di un oggetto si legge come se il campo non
  fosse fornito, a ogni profondità: un campo facoltativo non è fornito (se ha un valore
  predefinito documentato lo prende, elencato in `meta.defaults_applied`), e un campo
  obbligatorio indicato come `null` è `missing` al suo pointer. Un elemento di un array non è un
  membro: `null` in un elenco è `type` al pointer dell'elemento, in tutti i metodi. Gli schemi
  di input ammettono `null` per ogni proprietà non obbligatoria.
- **Cifre oltre quelle che un decimale contiene.** Un decimale contiene 28 cifre decimali e da
  28 a 29 cifre significative. Un valore con più cifre, come stringa o come numero JSON, è
  accettato e arrotondato alla lettura dell'input: si tengono le cifre che entrano e decide la
  prima cifra scartata, da 5 in su si arrotonda allontanandosi dallo zero (half up: le metà si
  arrotondano allontanandosi dallo zero, la regola del parser di `rust_decimal`). L'arrotondamento non è mai
  silenzioso: l'avvertenza [`FM-W001`](warnings.md) di `diagnostics.warnings` indica il campo, il
  valore dato e il valore usato, riportata nelle convenzioni come ``warning FM-W001: `/rate` has
  more digits than a decimal holds: given "0.009166666666666666666666666667", used
  0.0091666666666666666666666667, ...``; per un'analisi
  il campo è sotto `/base_input`. `meta.input_hash` è calcolato sul valore usato. Un numero
  prodotto da Fairmark entra sempre, quindi un risultato usato di nuovo come input è letto
  invariato. Un valore troppo grande per un decimale (più di 28-29 cifre prima del punto) non è
  arrotondato: è rifiutato come `type` sul suo campo.
- **Il JSON ambiguo viene rifiutato.** Una chiave indicata due volte nello stesso oggetto
  (`duplicate`, sulla chiave) e un oggetto scritto come array dei suoi valori (`type`,
  sull'array; `""` per un input che è un array) sono rifiutati in tutti i metodi: verrebbero
  letti con l'ultimo valore o per posizione.
- **Scelte scritte come oggetto con una sola chiave** (`terminal` del DCF, le tecniche di
  `tv.compare`, `growth` e `timeline` di `series.project`, `destination` e `split` nei
  `treatment_overrides` di `statements.reorganise`), con una sola regola in tutti i metodi
  (decisione del maintainer del 2026-11-17, ADR 0014): una chiave che non è tra le scelte è
  `unknown_field` sulla chiave, con il messaggio di qualsiasi campo sconosciuto, le scelte e la più
  vicina, anche accanto a una o due chiavi della scelta; quando è l'unica chiave (`{"tv.godon":
  {...}}`), è l'unica voce, senza `length` per la scelta che lascia vuota. Nessuna chiave è `length`
  sull'oggetto, con le scelte in `expected`. Due o più chiavi tra le scelte sono una sola voce,
  `length` sull'oggetto, il cui messaggio indica le chiavi trovate in ordine alfabetico (per esempio
  `(got 2 keys: tv.gordon, tv.h_model)`), con le scelte in `expected`, qualunque sia il loro
  contenuto: la scelta è rifiutata per intero e nulla al suo interno è riportato, in qualsiasi
  ordine delle chiavi.
- **Analisi.** I campi dell'analisi e il suo `base_input` sono controllati in un solo
  passaggio: `base_input` è controllato dal metodo che indica, con la sola validazione di quel
  metodo (ogni controllo del suo input, nessun calcolo), e i suoi errori di input sono
  riportati sotto `/base_input`, anche quando l'input dell'analisi stesso non si riesce a
  leggere. Il controllo di `base_input` non aggiunge valutazioni: un'analisi valuta il metodo
  interno solo per i suoi risultati. `analysis.goal_seek` controlla `base_input` con la
  variabile all'estremo inferiore dell'intervallo, il primo valore che valuta, anche quando
  l'input dell'analisi stesso non si riesce a leggere, così il valore che la variabile
  sostituisce non viene mai rifiutato. Una variabile o una modifica che punta a un campo che
  accetta un numero intero è `FM-E015` sul proprio campo. Una variabile o una modifica che punta
  a un valore che `base_input` rifiuta in lettura (un valore di tipo errato, un campo mancante,
  un campo rappresentato da una chiave scritta male), o a un campo al suo interno, non viene
  controllata: il rifiuto è riportato sotto `/base_input`, senza un `FM-E015`. Un metodo
  sconosciuto (`FM-E007`) è
  l'unico errore che lo riguarda: le variabili non sono controllate rispetto a esso. La
  dimensione della richiesta (`FM-E016`, un errore di input) è controllata per prima: una
  richiesta oltre i limiti non valuta nulla. Gli input che un'analisi costruisce per le sue
  valutazioni da un `base_input` già controllato sono letti solo da `serde`, senza percorrerli
  di nuovo secondo lo schema.
- **Errori del calcolo.** Un errore del calcolo (un overflow, un solver che non converge, un
  difetto) non compare mai accanto agli errori dell'input: quando l'input ha errori, vengono
  riportati quelli; solo un input senza errori arriva al calcolo, il cui primo errore lo
  interrompe ed è l'unica voce.
- **Condizioni dell'input trovate dal calcolo.** Alcune condizioni dell'input si possono
  trovare solo calcolando: non fanno parte della validazione (né del controllo di `base_input`
  in un'analisi) e sono riportate da sole, quando l'input non ha altri errori: una quadratura
  dei totali di `statements.reorganise` (`FM-E026`); un arrotondamento troppo grossolano per un
  piano di ammortamento (`FM-E023`, su `/rounding/decimal_places`); per
  `loans.number_of_instalments`, una rata che non rimborsa mai il finanziamento (`FM-E021`) e
  un numero di rate calcolato oltre il limite (`FM-E001`); una data generata da
  `dates.schedule` dopo il 2199-12-31 (`FM-E009`); un input di un metodo `ratios.*` sotto il suo
  minimo (`FM-E027`).

Lo schema del report fa parte di ogni schema del risultato (`fairmark schema <method>
--envelope`, `fairmark.result_schema(method)`): `$defs/FairmarkErrorResponse`, indicato alla
radice da `x-fairmark-error`. Le celle di una tabella di analisi mantengono il proprio report
compatto, `{"code", "message"}`, che fa parte dell'output dei metodi di analisi.

### Sottotipi

| `reason` | Significato | Codici |
| --- | --- | --- |
| `syntax` | Il testo non è JSON; `pointer` è `null` | `FM-E001` |
| `missing` | Manca un campo obbligatorio, o richiesto dagli altri campi indicati; per `FM-E027`, nessun output ha tutti gli input che gli servono | `FM-E001`, `FM-E025`, `FM-E027` |
| `unknown_field` | Un campo che l'input non definisce; `expected` elenca i campi ammessi | `FM-E001` |
| `duplicate` | Un campo indicato due volte nello stesso oggetto, o un pointer ripetuto di un'analisi | `FM-E001` |
| `type` | Un valore del tipo sbagliato, `null` come elemento di un array che non lo accetta, un input che non è un oggetto, un oggetto scritto come array posizionale, o una data che non è una data di calendario | `FM-E001`, `FM-E009` |
| `enum` | Un valore fuori da un elenco chiuso, o un valore di tipo diverso per una scelta; `expected` elenca i valori; un metodo sconosciuto (`expected` elenca gli id dei metodi) | `FM-E001`, `FM-E007` |
| `conflict` | Campi che si escludono a vicenda sono indicati insieme, o si contraddicono (basi, date fuori ordine) | `FM-E001`, `FM-E017`, `FM-E019` |
| `requires` | Un campo è indicato senza il campo che gli serve (flussi di cassa e tassi di attualizzazione in termini diversi senza inflazione attesa), o non è usato dalla scelta fatta | `FM-E001`, `FM-E020`, `FM-E022`, `FM-E024`, `FM-E025` |
| `sign` | Un importo con il segno sbagliato per il suo campo | `FM-E001`, `FM-E006` |
| `blank` | Un testo che deve dire qualcosa è vuoto o fatto di soli spazi | `FM-E001` |
| `range` | Un numero fuori dal dominio del suo campo | `FM-E001`, `FM-E003`, `FM-E004`, `FM-E009`, `FM-E010`, `FM-E018`, da `FM-E020` a `FM-E023` |
| `length` | Una lista con un numero sbagliato di voci (vuota, troppo lunga, non una voce per periodo o per esercizio), o una scelta scritta come oggetto senza chiavi o con due | `FM-E001`, `FM-E002`, `FM-E025` |
| `reconcile` | I due lati di una relazione che devono coincidere differiscono | `FM-E026` |

I valori si aggiungono, non si rinominano né si rimuovono: un client accetta un valore che non
conosce. I codici sollevati durante il calcolo (`FM-E005`, `FM-E008`, da `FM-E011` a
`FM-E014`) hanno `reason` `null`, come `FM-E015` e `FM-E016`, che hanno un solo significato
ciascuno; `FM-E015` indica comunque il campo che contiene il pointer dell'analisi
(`/variable`, `/output`, `/outputs/k`, il `pointer` di una modifica).

## Il catalogo dei codici

Il motore contiene un unico catalogo di tutti i codici di errore e di avvertenza: il
significato, i valori di `reason` che il codice può avere, la correzione, i metodi che possono
emetterlo, la radice da cui è scritto il pointer di un'avvertenza e la versione del motore che
lo ha introdotto. Ogni canale legge lo stesso catalogo: `fairmark codes` da riga di comando,
`fm.codes()` in Python, il tool `fairmark_codes` nel function calling e via MCP, e le risorse
MCP `fairmark://codes`, `fairmark://codes/errors`, `fairmark://codes/warnings` e
`fairmark://codes/{code}`. Gli elenchi dei suoi codici sono pubblicati in
`schemas/codes/v1.json`.
Negli schemi del risultato (versione 2 dell'envelope), ogni `code` di errore ha il pattern
`^FM-E[0-9]{3}$` e ogni `code` di avvertenza il pattern `^FM-W[0-9]{3}$`, ciascuno con
l'annotazione `x-fairmark-codes: "urn:fairmark:schema:codes"`, che indica il catalogo; così
anche le celle `{code, message}` di `analysis.sensitivity` e `analysis.scenarios`. Gli schemi
non enumerano i codici, quindi un client accetta un codice aggiunto da una release successiva.

Il motore legge i filtri su ogni canale, `kind` (`error` o `warning`) e `code`, entrambi
facoltativi, con `null` equivalente all'assenza:

- un codice che il catalogo non contiene è l'errore `FM-E028`, con tutti i codici noti in
  `expected`;
- un tipo sconosciuto è `FM-E001` `enum`, e un codice dell'altro tipo (`kind` `warning` con un
  codice di errore) è `FM-E001` `conflict`: una richiesta contraddittoria è rifiutata, mai
  risolta senza alcuna voce;
- argomenti che non sono un oggetto, un argomento sconosciuto o un valore del tipo sbagliato
  sono rifiutati come l'input di un metodo, con il pointer dell'argomento.

Come è mantenuto il catalogo: le voci sono scritte una sola volta, nel core
(`crates/fairmark-core/src/codes.rs`); il significato di un'avvertenza è scritto nella sua
dichiarazione (`diagnostics.rs`). Tre controlli lo mantengono completo e vero:

- i test del core falliscono quando una variante di errore o una dichiarazione di avvertenza
  non ha una voce, quando una voce non ha una variante o una dichiarazione, quando due voci
  hanno lo stesso codice, o quando un significato o una correzione sono vuoti;
- un test di copertura esegue ogni caso golden, ogni caso di contratto, le fixture di
  `crates/fairmark-core/tests/fixtures/codes_coverage.yaml` e input che costruisce (un input che
  non è un oggetto, un decimale con troppe cifre, un valore segnalato come float, una richiesta
  oltre il limite di valutazioni). Fallisce quando un codice osservato non ha una voce, è
  osservato per un metodo che la sua voce non elenca o ha una `reason` che la sua voce non
  elenca; quando un metodo elencato da una voce non è mai osservato e nessun motivo lo spiega
  (un motivo può coprire ogni analisi, o ogni metodo di una voce dichiarata per tutti i metodi);
  e quando un motivo non copre più alcun metodo;
- `scripts/codes_reference.py --check` (in `just check` e in CI) e `scripts/i18n.py check`
  falliscono quando una tabella generata qui sotto o in [codici di avvertenza](warnings.md)
  differisce dal catalogo, o quando l'edizione italiana (`i18n/codes.it.yaml`) non contiene un
  codice, ne contiene uno sconosciuto o traduce un testo inglese superato.

La prosa delle due pagine, compresa la tabella "Dove punta ogni avvertenza", è scritta a mano.
I codici non sono mai riutilizzati né rinumerati.

## Codici

<!-- generated:codes:start (scripts/codes_reference.py) -->
| Codice | Significato | Motivi | Metodi | Correzione | Aggiunto in |
| --- | --- | --- | --- | --- | --- |
| `FM-E001` | Input non valido: tipo errato, campo obbligatorio mancante, campo sconosciuto, campo indicato due volte, valore sconosciuto di una scelta; il messaggio indica il campo con il suo JSON Pointer e riporta i valori ammessi, per esempio ``invalid input at `/terminal/tv.gordon/first_flow`: missing required field `first_flow`; add it`` o ``invalid input at `/stages/0/projection`: unknown variant `constant`, expected one of `given`, `constant_growth`, `linear_decline` ``; solo un testo JSON malformato (un errore di sintassi, un input troncato) indica invece la riga e la colonna. Inoltre: in `dates.schedule` e nella `timeline` di `series.project`, entrambi `frequency` e `period_months` (in `dates.schedule` anche nessuno dei due; il messaggio indica entrambi i pointer), un `period_months` pari a 0, oppure un `number_of_periods` fuori dall'intervallo da 1 a 10000; in `series.project`, un tasso di crescita pari a −1 o inferiore, come indicato o dopo la conversione (indicato con il suo pointer, per esempio `/growth/per_period/growth_rates/1`), una lista `per_period` senza un tasso per ogni passo di crescita, un `growth_basis` mancante o non applicabile, e un `timing` mancante con una `timeline` di tipo `schedule` o indicato con una `timeline` di tipo `periods` | `syntax`, `missing`, `unknown_field`, `duplicate`, `type`, `enum`, `conflict`, `requires`, `sign`, `blank`, `range`, `length` | tutti i metodi | Correggi il campo indicato dal pointer: aggiungi un campo mancante, elimina o rinomina un campo sconosciuto, usa uno dei valori elencati; indica esattamente uno tra `frequency` e `period_months`; `fairmark schema <method>` fornisce l'input completo | 0.1.0-alpha.1 |
| `FM-E002` | Serie di flussi di cassa vuota | `length` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.debt_service`, `tvm.irr`, `tvm.npv`, `tvm.present_value`, `tvm.xirr`, `tvm.xnpv` | Fornisci almeno un flusso di cassa | 0.1.0-alpha.1 |
| `FM-E003` | Tasso fuori intervallo: il tasso per periodo, o per periodo di capitalizzazione, è pari o inferiore a −100%; il messaggio indica il tasso con il suo JSON Pointer, per esempio `/wacc_per_period/3` o `/inflation` nel DCF o `/finance_rate` in `tvm.mirr`; nel DCF un tasso convertito con l'inflazione attesa che raggiunge −100% (possibile solo al limite dell'intervallo dei decimali) mantiene il pointer del tasso fornito e aggiunge l'inflazione con cui è stato convertito; per un tasso nominale con $m$ periodi di capitalizzazione all'anno (`rates.convert`, `tvm.xnpv`, `loans.*`) il messaggio indica il tasso, per esempio `/rate`, e la regola applicabile: il tasso per periodo di capitalizzazione $r/m$ deve essere maggiore di −1, quindi il tasso deve essere maggiore di $-m$; `tvm.irr` e `tvm.xirr` applicano la stessa regola a `guess`, prima di ogni iterazione, e indicano `/guess` | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `loans.amortisation_schedule`, `loans.instalment`, `loans.number_of_instalments`, `rates.convert`, `rates.real_nominal`, `ratios.debt_service`, `tv.compare`, `tv.limited_horizon`, `tvm.annuity`, `tvm.future_value`, `tvm.irr`, `tvm.mirr`, `tvm.npv`, `tvm.perpetuity`, `tvm.present_value`, `tvm.xirr`, `tvm.xnpv` | I tassi sono frazioni decimali: 10% è `0.1`; un tasso nominale con capitalizzazione è verificato per periodo di capitalizzazione ($r/m$) | 0.1.0-alpha.1 |
| `FM-E004` | Crescita ≥ tasso di attualizzazione (valore terminale, rendita perpetua); nel DCF e in `tvm.perpetuity` il messaggio indica la crescita e il tasso con i loro JSON Pointer; nel DCF, quando il tasso terminale è stato convertito con l'inflazione attesa, indica anche il campo dell'inflazione | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare`, `tv.gordon`, `tv.h_model`, `tv.normalised_income`, `tv.value_driver`, `tvm.perpetuity` | Il modello di Gordon richiede g < r; per un tasso terminale convertito, verificare anche l'inflazione attesa | 0.1.0-alpha.1 |
| `FM-E005` | L'algoritmo del TIR o dell'XIRR non converge; il messaggio indica l'algoritmo | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.xirr` | Il tasso può trovarsi fuori dall'intervallo dei decimali o lontano da `guess`: indica un `guess` vicino al tasso atteso | 0.1.0-alpha.1 |
| `FM-E006` | `cash_flows` non contiene alcun importo positivo o alcun importo negativo | `sign` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.mirr`, `tvm.xirr` | TIR, XIRR e MIRR richiedono sia uscite sia entrate | 0.1.0-alpha.1 |
| `FM-E007` | Metodo o tool sconosciuto | `enum` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Usa uno degli id di metodo in `expected` (`fairmark methods`, `fm.methods()`) | 0.1.0-alpha.1 |
| `FM-E008` | Overflow aritmetico: un valore oltre l'intervallo di un decimale (circa 7,9 × 10^28), oppure un tasso nel suo dominio che un decimale non può contenere; in tal caso l'errore è localizzato sul tasso (`reason` `range`, `pointer` il tasso indicato, il campo della sua capitalizzazione in `pointers` quando indicato): un tasso a capitalizzazione composta entro m × 10^-28 da -m, la cui base 1 + tasso / m è sotto la precisione di un decimale (28 cifre decimali), oppure un tasso dato a una conversione il cui fattore di crescita su un anno è 0 come decimale (sotto 10^-28), per il quale nessun tasso equivalente è rappresentabile, oppure supera l'intervallo di un decimale, e allora `expected` indica il tasso più alto che viene convertito; un risultato di `tvm.annuity`, `tvm.future_value` o `tv.limited_horizon` oltre l'intervallo di un decimale è localizzato su `/periods` (`reason` `range`), con gli altri input indicati che ne determinano la grandezza in `pointers` e il limite in `expected`; la rata costante di `loans.instalment` o `loans.amortisation_schedule` il cui fattore di rendita supera l'intervallo di un decimale è localizzata sul tasso indicato (`reason` `range`), con i campi che determinano il tasso periodico e `/number_of_instalments` in `pointers` e il fattore di rendita che il tasso periodico deve rispettare in `expected`, e così un balloon il cui valore attuale supera l'intervallo di un decimale, con anche `/balloon_amount` in `pointers`; un valore attuale di `tvm.present_value` oltre l'intervallo di un decimale è localizzato sul suo flusso (`/cash_flows/k`; `/cash_flows` per la loro somma), con il campo del tasso in `pointers`; un tasso la cui base 1 + tasso / m supera l'intervallo di un decimale è localizzato sul tasso; un valore di `dcf.fcff` o `dcf.fcfe` oltre l'intervallo di un decimale è localizzato sul tasso di sconto indicato, con in `pointers` gli input dei flussi, del valore terminale e delle voci del bridge che somma; un importo di `loans.instalment`, `loans.amortisation_schedule` o `loans.number_of_instalments` è localizzato su `/principal` (su `/rounding` quando lo stesso piano senza arrotondamento rientra nell'intervallo); un valore di `tvm.npv`, `tvm.xnpv`, `tvm.irr`, `tvm.xirr`, `tvm.mirr`, `tvm.perpetuity`, `rates.real_nominal`, `ratios.debt_service` o `series.project` oltre l'intervallo di un decimale è localizzato sull'input che lo determina (`reason` `range`), con gli altri input indicati che ne determinano la grandezza in `pointers`: la segnalazione indica il campo da modificare; un fattore di sconto (`tvm.present_value`, `tvm.xnpv`, `dcf.fcff`, `dcf.fcfe`), un indice (`ratios.debt_service`) o una crescita annua effettiva (`series.project`) oltre l'intervallo è invece `null`, elencato in `diagnostics.not_computed` con il codice di motivo `out_of_range` e gli input da modificare in `inputs_to_change_pointers` | `range` | tutti i metodi | Verifica unità e ordini di grandezza degli input: i tassi sono frazioni decimali e gli importi sono in unità di valuta; un decimale contiene al massimo circa 7,9 × 10^28. Per un errore localizzato su un tasso, modifica quel tasso come indicano `expected` e `fix` | 0.1.0-alpha.1 |
| `FM-E009` | Data non valida: malformata, inesistente (`2023-02-29`) o fuori dall'intervallo 1900-01-01 - 2199-12-31; una data letta dall'input è indicata con il suo JSON Pointer, per esempio `/cash_flows/1/date`; uno schedule (`dates.schedule`, oppure la `timeline` di tipo `schedule` di `series.project` in `/timeline/schedule/number_of_periods`) la cui data di fine generata cade dopo il 2199-12-31 è indicato in `/number_of_periods`, con la prima data fuori intervallo e l'ultimo periodo che rientra | `type`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dates.schedule`, `dates.year_fraction`, `ratios.covenants`, `series.project`, `statements.reorganise`, `tvm.xirr`, `tvm.xnpv` | Scrivi le date in formato ISO 8601 `YYYY-MM-DD` entro l'intervallo supportato; per uno schedule, indica meno periodi o una lunghezza del periodo più breve | 0.1.0-alpha.1 |
| `FM-E010` | Un flusso ha una data anteriore alla data di valutazione | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.xnpv` | Sposta la data di valutazione alla data del primo flusso o prima, oppure omettila per usare la data del primo flusso | 0.1.0-alpha.1 |
| `FM-E011` | Nessun tasso unico può essere isolato: più tassi annullano il valore attuale, è possibile una radice multipla, oppure i cambi di segno dei flussi indicano che esiste un altro tasso; il messaggio elenca gli intervalli | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.xirr` | Il TIR è ambiguo: usa `tvm.npv` al costo del capitale, oppure `tvm.mirr` con tassi espliciti | 0.1.0-alpha.1 |
| `FM-E012` | Errore interno: un difetto di Fairmark, non dell'input | `null` | tutti i metodi | Segnalarlo con l'`input_hash`; l'input non serve mai | 0.1.0-alpha.1 |
| `FM-E013` | Ricerca obiettivo: l'output meno il valore obiettivo ha lo stesso segno a entrambi gli estremi dell'intervallo di ricerca | `null` | `analysis.goal_seek` | Amplia l'intervallo di ricerca in modo che il valore obiettivo sia compreso tra gli output ai due estremi | 0.1.0-alpha.1 |
| `FM-E014` | La ricerca obiettivo non ha raggiunto la tolleranza entro `max_iterations`; restituito anche quando l'output salta oltre il valore obiettivo (discontinuità) | `null` | `analysis.goal_seek` | Aumenta `max_iterations` o la tolleranza; verifica che l'output sia continuo nella variabile | 0.1.0-alpha.1 |
| `FM-E015` | Un puntatore di un'analisi (`variable`, `output` o il `pointer` di una modifica di scenario) non si risolve in un decimale | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Usa un JSON Pointer RFC 6901 a un campo decimale esistente, ad esempio `/discount_rate` | 0.1.0-alpha.1 |
| `FM-E016` | L'analisi richiede più di 10.000 valutazioni del metodo interno, oppure più di 1.000.000 di valutazioni × valori in `base_input` | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Suddividi la richiesta in tabelle più piccole o riduci l'input interno | 0.1.0-alpha.1 |
| `FM-E017` | A un metodo di analisi è stato chiesto di valutare un altro metodo di analisi | `conflict` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Esegui direttamente l'analisi interna; le analisi non si annidano | 0.1.0-alpha.1 |
| `FM-E018` | Un input del valore terminale è fuori dal suo dominio economico: rendimento del nuovo capitale investito o tasso di capitalizzazione pari a zero o negativi, multiplo o grandezza di riferimento pari a zero o negativi, orizzonte finito fuori dall'intervallo da 1 a 10.000 periodi, H negativo, oppure valore di realizzo, passività, costo di liquidazione o imposte sulle plusvalenze negativi | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare`, `tv.exit_multiple`, `tv.h_model`, `tv.limited_horizon`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver` | Controlla il segno e l'unità del campo indicato nel messaggio; le obbligazioni vanno in `liabilities`, non come attività negative | 0.1.0-alpha.1 |
| `FM-E019` | Grandezze enterprise ed equity mescolate: un confronto di valori terminali dichiarato su un approccio contiene un multiplo di uscita, un reddito normalizzato o una liquidazione dell'altro approccio, oppure la tecnica del valore terminale di un DCF è un multiplo di uscita, un reddito normalizzato o una liquidazione dell'altro approccio (P/E e P/BV sono equity side; EV/EBITDA, EV/EBIT, EV/Sales sono asset side; `dcf.fcff` è asset side, `dcf.fcfe` è equity side); `tv.value_driver` in `dcf.fcfe` (i suoi parametri, NOPAT e RONIC, sono grandezze a livello d'impresa, SPEC-0001 Decision 23); una posizione finanziaria netta fornita a `dcf.fcfe`, i cui FCFE includono già il debito | `conflict` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare` | Usa un solo approccio: un multiplo enterprise in un confronto asset side o in `dcf.fcff`, il P/E o il P/BV in un confronto equity side o in `dcf.fcfe`, e dichiara un reddito normalizzato o una liquidazione sull'approccio del confronto o del DCF; con `dcf.fcfe`, elimina la posizione finanziaria netta e indica in `non_operating_assets` la liquidità che i FCFE non riflettono, oppure valuta l'enterprise value con `dcf.fcff` | 0.1.0-alpha.1 |
| `FM-E020` | Balloon fuori intervallo: negativo, non inferiore al capitale, oppure indicato con un piano `bullet` | `requires`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule`, `loans.instalment` | Indica un balloon di almeno 0 e inferiore al capitale; omettilo per `bullet` | 0.1.0-alpha.1 |
| `FM-E021` | La rata non rimborsa mai il finanziamento: è pari a 0 o negativa, oppure non supera la quota interessi del primo periodo, qualunque sia il segno del tasso | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.number_of_instalments` | Aumenta `instalment` oltre 0 e oltre tasso periodico × capitale (per rate anticipate, tasso periodico × capitale / (1 + tasso periodico)) | 0.1.0-alpha.1 |
| `FM-E022` | Preammortamento non inferiore al numero delle rate, oppure indicato con un piano `bullet` | `requires`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule` | Indica meno periodi di preammortamento che rate; omettili per `bullet`, che prevede solo interessi fino all'ultima rata | 0.1.0-alpha.1 |
| `FM-E023` | Con l'arrotondamento, il debito residuo diventerebbe negativo prima dell'ultimo periodo, oppure la rettifica dell'ultima rata renderebbe negativa l'ultima quota capitale o l'ultima rata | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule` | Arrotonda a più decimali, oppure verifica che il finanziamento sia abbastanza grande per l'arrotondamento scelto | 0.1.0-alpha.1 |
| `FM-E024` | I flussi di cassa e i tassi di attualizzazione di un DCF sono dichiarati in termini diversi (`nominal` e `real`) e non è fornita l'inflazione attesa | `requires` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | Fornire l'inflazione attesa (`inflation`, oppure `inflation_per_period` con `terminal_inflation`), in modo che i tassi di attualizzazione siano convertiti nei termini dei flussi di cassa con la relazione di Fisher esatta; oppure esprimere i tassi di attualizzazione o i flussi di cassa negli stessi termini, in modo che `cash_flow_terms` coincida con `discount_rate_terms`. Quando uno dei due non è fornito, assume il valore predefinito `nominal`; il messaggio lo indica insieme al valore da fornire | 0.1.0-alpha.1 |
| `FM-E025` | Un conteggio di un DCF non corrisponde agli stage: uno stage `given` con più o meno flussi dei suoi `periods`, tassi o inflazione attesa per periodo non uno per ogni periodo dell'orizzonte esplicito, un base flow (flusso dell'anno base) mancante per un primo stage generato, oppure fornito quando il primo stage è `given` | `missing`, `requires`, `length` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | Fornire esattamente un flusso, un tasso o un'inflazione per periodo, come indica il messaggio; fornire `base_flow` solo quando il primo stage è `constant_growth` o `linear_decline` | 0.1.0-alpha.1 |
| `FM-E026` | Il bilancio non quadra (`statements.reorganise`): un totale fornito differisce dalla somma delle sue componenti, un valore netto dal lordo meno il fondo, il totale attivo dal totale passivo e patrimonio netto, l'utile della voce A.IX del patrimonio netto dalla voce 21 del conto economico, una parte "di cui" (compresa B10 c, o in sua assenza B10 a e b, entro B10 a-c) o un importo esigibile oltre l'esercizio successivo supera il suo aggregato, la ripartizione di un override non somma all'aggregato dell'anno, gli importi esigibili oltre l'esercizio successivo delle parti di una ripartizione dei debiti verso soci per finanziamenti superano una parte o differiscono da quello dei debiti verso soci, un totale della forma riclassificata differisce dal valore derivato secondo l'Appendice B, il totale degli impieghi (`total_funds_invested`) differisce dalle fonti di un esercizio in forma riclassificata, oppure di uno in forma civilistica una volta contate le voci separate considerate pari a zero (la voce A, e le voci D ed E esposte all'interno di C.II o di D; il messaggio le indica, mentre con tutte le voci fornite la differenza è `FM-E012`), una rettifica (o l'onere finanziario del trattamento di fine rapporto) supera quanto resta nella sua voce di origine, oppure la parte corrente di una passività per leasing supera la passività; il messaggio indica entrambi i lati con i JSON pointer delle voci lette, i due importi e la differenza. Il confronto è esatto, senza tolleranza, e usa solo voci fornite (una parte esposta all'interno di C.II o di D conta come fornita): una relazione con un lato mancante, o che si basa sulla voce A o su una parte "di cui" considerate pari a zero, non è verificata ed è riportata come `not_checked` | `reconcile` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `statements.reorganise` | Correggere l'importo indicato dal messaggio, fornire la voce considerata pari a zero che non è zero, oppure omettere un lato della relazione per riceverla come non verificata; per i bilanci depositati in unità di euro, fornire la riserva da arrotondamento nelle altre riserve (A.VI) in modo che i totali quadrino | 0.1.0-alpha.1 |
| `FM-E027` | Input sotto la soglia minima di un metodo (ADR 0014 G10.1; `ratios.*`, SPEC-0007 R12): nessun output ha tutti gli input che gli servono (per `ratios.covenants`, nessun covenant può essere verificato o deciso dalla sua regola), quindi il risultato sarebbe fatto solo di null; il messaggio indica il metodo ed elenca gli insiemi alternativi di input, ciascuno dei quali basta, per esempio ``give at least one of these sets of inputs: [`/closing/cash`] or [`/closing/current_assets`]`` | `missing` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.capital_structure`, `ratios.covenants`, `ratios.debt_service`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital` | Fornire tutti gli input di uno degli insiemi elencati; le sole scelte di metodo non calcolano nulla | 0.1.0-alpha.1 |
| `FM-E028` | Codice del catalogo sconosciuto: è stato richiesto un singolo codice che il catalogo non contiene; i codici che contiene sono elencati in `expected` | `enum` | nessun metodo | Usa uno dei codici elencati in `expected`, oppure ometti il codice per leggere l'intero catalogo | 0.1.0 |
<!-- generated:codes:end -->
