---
source: reference/errors.md
source_hash: a389228da462
---
# Codici di errore

--8<-- "docs/_includes/development-version.it.md"

I codici sono stabili: una volta rilasciato, un codice non cambia mai significato. Ogni
adattatore (Python, CLI, MCP, function calling) riporta un errore con lo stesso report,
descritto sotto: il codice, il messaggio e i campi che servono a un client per correggere
l'input senza leggere il messaggio. I messaggi sono in inglese. I messaggi indicano il campo
da correggere con il suo JSON Pointer (RFC 6901), per esempio `/stages/0/flows/1`, e la
correzione da apportare. Per un metodo valutato da un'analisi, il `pointer` del report parte
dalla radice dell'input dell'analisi: sul campo dell'analisi che ha fornito il valore rifiutato
(un estremo dell'intervallo di ricerca, un valore di un asse, un input modificato, un valore
basso o alto), altrimenti sotto `/base_input` (per esempio `/base_input/wacc`); il messaggio
mantiene il pointer interno a `base_input`, dopo una premessa che indica quell'input (vedi
[Errori del metodo valutato](#errori-del-metodo-valutato)).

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
| `pointer` | JSON Pointer del campo da correggere, sempre dalla radice dell'input inviato (dentro un'analisi, il campo dell'analisi che ha fornito il valore rifiutato, altrimenti sotto `/base_input`, [sotto](#errori-del-metodo-valutato)); `""` (il pointer vuoto) per l'input nel suo insieme, per esempio un input che non è un oggetto. È `null` solo per un testo che non è JSON (`reason` `syntax`, il messaggio indica riga e colonna), per un errore sollevato durante il calcolo che nessun singolo campo causa (per esempio `FM-E005`, un `FM-E008` di un valore oltre l'intervallo in un metodo che non lo localizza (elencati sotto "Un valore oltre l'intervallo dei decimali"), `FM-E012`, o un `FM-E026` il cui messaggio indica solo voci considerate pari a zero perché non fornite), per `FM-E027`, che indica i suoi input in `missing_any_of` (salvo quando una chiave scritta in modo errato sta per un campo che da solo forma un insieme: la voce è allora sul campo e sulla chiave, con la rinomina come correzione, come per un campo mancante), per un `FM-E001` `duplicate` di un membro `params`, `name` o `arguments` scritto due volte in una richiesta MCP (la richiesta non è l'input), per `FM-E029`, un trasporto MCP che non consegna il testo della richiesta (la chiamata non è un input), e per `FM-E007` quando l'id del metodo non fa parte dell'input (l'argomento del metodo della CLI, di `fairmark.run` o di una chiamata di tool; dentro un'analisi è `/method`). |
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
- **Cifre oltre quelle che un decimale contiene.** Un decimale contiene 28 cifre decimali e da 28 a
  29 cifre significative. Un valore con più cifre, come stringa o come numero JSON, è accettato e
  arrotondato alla lettura dell'input: si tengono le cifre che entrano e decide la prima cifra
  scartata, da 5 in su si arrotonda allontanandosi dallo zero (half up: le metà si arrotondano
  allontanandosi dallo zero, la regola del parser di `rust_decimal`). L'arrotondamento non è mai
  silenzioso: l'avvertenza [`FM-W001`](warnings.md) di `diagnostics.warnings` indica il campo, il
  valore dato e il valore usato, riportata nelle convenzioni come ``warning FM-W001: `/rate` has
  more digits than a decimal holds: given "0.009166666666666666666666666667", used
  0.0091666666666666666666666667, ...``; per un'analisi il campo è sotto `/base_input`, e una
  correzione del metodo valutato aggiunta al messaggio inizia con `<method> on base_input: `. Lo
  dice anche un errore: quando un campo indicato dal suo report (`pointer` o `pointers`) è stato
  arrotondato alla lettura, il suo messaggio termina con `; warning FM-W001: ` e quel testo, una
  volta per ciascuno di quei campi, così un errore non cita mai un valore che il chiamante non ha
  dato senza dirlo; un errore che non indica alcun campo lo dice di ogni campo arrotondato. Il
  report non ha altri campi per questo. `meta.input_hash` è calcolato sul valore usato. Un numero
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
  riportati sotto `/base_input` (o sul campo che ha fornito un valore scritto dall'analisi, come
  indicato in [Errori del metodo valutato](#errori-del-metodo-valutato)), anche quando l'input
  dell'analisi stesso non si riesce a leggere. Il controllo di `base_input` non aggiunge valutazioni: un'analisi valuta il metodo
  interno solo per i suoi risultati. `analysis.goal_seek` controlla `base_input` con la
  variabile all'estremo inferiore dell'intervallo, il primo valore che valuta, anche quando
  l'input dell'analisi stesso non si riesce a leggere, così il valore che la variabile
  sostituisce non viene mai rifiutato; un errore del metodo su quel valore è collocato su
  `/bracket/0`. Una variabile o una modifica che punta a un campo che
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
radice da `x-fairmark-error`. Le celle di una tabella di analisi e gli scenari mantengono il
proprio report compatto, `{"code", "message", "pointer", "pointers", "reason"}`, che fa parte
dell'output dei metodi di analisi.

### Errori del metodo valutato

Un'analisi (`analysis.*`) valuta un altro metodo su `base_input` con valori che scrive: la
variabile della ricerca obiettivo in ogni punto, i valori di riga e di colonna di una cella della
tabella, gli input modificati di uno scenario, il valore basso o alto di una variabile del
tornado. Un errore o un'avvertenza del metodo valutato è collocato dalla radice della richiesta
inviata (SPEC-0008 R24-R28):

- Un pointer che indica un valore scritto dall'analisi punta al campo della richiesta che ha
  fornito quel valore, così che si corregga il valore rifiutato e non il caso base:

  | Valutazione | Campo indicato |
  | --- | --- |
  | Ricerca obiettivo, la variabile all'estremo inferiore dell'intervallo di ricerca | `/bracket/0` |
  | Ricerca obiettivo, la variabile all'estremo superiore | `/bracket/1` |
  | Ricerca obiettivo, la variabile in un punto interno all'intervallo (compresa la valutazione risolta) | `/bracket` |
  | Sensitività, cella (i, j) | `/rows/values/i`, `/columns/values/j` |
  | Scenario k, input modificato m | `/scenarios/k/overrides/m/value` |
  | Tornado, variabile k al valore basso o alto | `/variables/k/low`, `/variables/k/high` |

- In un punto interno all'intervallo di ricerca, il valore valutato dalla ricerca obiettivo è
  l'iterato del metodo di Brent, un numero che la richiesta non contiene: il pointer è
  `/bracket`, e il valore compare solo nella premessa del messaggio
  (`... with <variabile> = <valore>: `). Il report non ha altri campi per esso.
- Ogni altro pointer è sotto `/base_input`, compreso un pointer a un oggetto che contiene un
  valore scritto. Il caso base di sensitività, scenari e tornado non scrive nulla: i suoi errori
  e le sue avvertenze sono tutti sotto `/base_input`.
- Codice e `reason` sono quelli del metodo valutato, e così `expected`, salvo che un `expected`
  che indica un campo con il suo pointer è scritto in parole, perché quel pointer non si
  risolverebbe nella richiesta (`FM-E004` di un terminal value o di una rendita perpetua: "a
  growth lower than the discount rate"); una chiamata diretta mantiene il pointer. Il messaggio e
  la correzione
  mantengono i pointer interni a `base_input`, dopo una premessa che indica l'input a cui si
  riferiscono: `<method> on base_input: ` quando nessun valore è stato scritto,
  `<method> on base_input with <p> = <v>, ...: ` altrimenti, con i valori nel testo canonico dei
  decimali. La premessa è un'indicazione, come il messaggio; i pointer sono ciò che un client
  legge.
- Le voci sono nell'ordine canonico dei loro pointer collocati, e due voci che diventano uguali
  sono una sola.

Per esempio, un tornado su `dcf.fcff` la cui variabile di crescita (la terza) ha `high` `0.12`,
sopra un `wacc` di `0.09`:

```json
{"error": {
  "code": "FM-E004",
  "message": "dcf.fcff on base_input with /terminal/tv.gordon/growth = 0.12: `/terminal/tv.gordon/growth` (0.12) must be lower than the discount rate `/wacc` (0.09): ...",
  "pointer": "/variables/2/high",
  "pointers": ["/variables/2/high", "/base_input/wacc"],
  "reason": "range", ...}}
```

Una cella di una tabella o uno scenario che fallisce registra la prima voce di quel report come
`{code, message, pointer, pointers, reason}`, collocata nello stesso modo; `pointer` è `null` e
`pointers` è vuoto quando l'errore non indica alcun campo (scostamenti di uno scenario oltre
l'intervallo dei decimali).

### Sottotipi

| `reason` | Significato | Codici |
| --- | --- | --- |
| `syntax` | Il testo non è JSON; `pointer` è `null` | `FM-E001` |
| `missing` | Manca un campo obbligatorio, o richiesto dagli altri campi indicati; per `FM-E027`, nessun output ha tutti gli input che gli servono | `FM-E001`, `FM-E025`, `FM-E027` |
| `unknown_field` | Un campo che l'input non definisce; `expected` elenca i campi ammessi | `FM-E001` |
| `duplicate` | Un campo indicato due volte nello stesso oggetto, un pointer ripetuto di un'analisi, o un membro `params`, `name` o `arguments` scritto due volte in una richiesta MCP (`pointer` `null`) | `FM-E001` |
| `type` | Un valore del tipo sbagliato, `null` come elemento di un array che non lo accetta, un input che non è un oggetto, un oggetto scritto come array posizionale, o una data che non è una data di calendario | `FM-E001`, `FM-E009` |
| `enum` | Un valore fuori da un elenco chiuso, o un valore di tipo diverso per una scelta; `expected` elenca i valori; un metodo sconosciuto (`expected` elenca gli id dei metodi) | `FM-E001`, `FM-E007` |
| `conflict` | Campi che si escludono a vicenda sono indicati insieme, o si contraddicono (basi, date fuori ordine) | `FM-E001`, `FM-E017`, `FM-E019` |
| `requires` | Un campo è indicato senza il campo che gli serve (flussi di cassa e tassi di attualizzazione in termini diversi senza inflazione attesa), o non è usato dalla scelta fatta | `FM-E001`, `FM-E020`, `FM-E022`, `FM-E024`, `FM-E025` |
| `sign` | Un importo con il segno sbagliato per il suo campo | `FM-E001`, `FM-E006` |
| `blank` | Un testo che deve dire qualcosa è vuoto o fatto di soli spazi | `FM-E001` |
| `range` | Un numero fuori dal dominio del suo campo, oppure un tasso all'interno del suo dominio che un decimale non può contenere (`FM-E008`) | `FM-E001`, `FM-E003`, `FM-E004`, `FM-E008`, `FM-E009`, `FM-E010`, `FM-E018`, da `FM-E020` a `FM-E023` |
| `length` | Una lista con un numero sbagliato di voci (vuota, troppo lunga, non una voce per periodo o per esercizio), o una scelta scritta come oggetto senza chiavi o con due | `FM-E001`, `FM-E002`, `FM-E025` |
| `reconcile` | I due lati di una relazione che devono coincidere differiscono | `FM-E026` |

I valori si aggiungono, non si rinominano né si rimuovono: un client accetta un valore che non
conosce. I codici sollevati durante il calcolo (`FM-E005`, `FM-E008`, da `FM-E011` a
`FM-E014`) hanno `reason` `null`, salvo un `FM-E008` localizzato su un input (sotto), come
`FM-E015` e `FM-E016`, che hanno un solo significato ciascuno; `FM-E015` indica comunque il campo
che contiene il pointer dell'analisi (`/variable`, `/output`, `/outputs/k`, il `pointer` di una
modifica).

**Una condizione, un testo.** Una regola comune a più metodi è verificata da una sola funzione
del motore, quindi dà lo stesso codice, lo stesso messaggio, lo stesso `expected` e lo stesso
`fix` in ogni metodo; cambiano solo il campo indicato e il valore dato. Il messaggio indica il
campo con il suo JSON pointer nell'input inviato, anche per una tecnica di valore terminale:
usata da sola (`/growth`), dentro `tv.compare` (`/techniques/0/tv.gordon/growth`) o dentro
`dcf.fcff` e `dcf.fcfe` (`/terminal/tv.gordon/growth`). Il `fix` non indica alcun campo, salvo quello di `FM-E003`.
`loans.*` e `statements.reorganise` adottano questi testi in una modifica successiva.

| Condizione | Codice | Messaggio, per esempio | `expected` | `fix` |
| --- | --- | --- | --- | --- |
| Un numero di periodi fuori da 1 a 10000 | `FM-E001` (`FM-E018` in `tv.limited_horizon`) | ``invalid input: `/periods` is 0: a number of periods must be from 1 to 10000, the largest number of periods the engine accepts`` | `a whole number from 1 to 10000` | `give a whole number from 1 to 10000` |
| Un tasso per periodo pari o inferiore a −100% | `FM-E003` | `` `/rate` is -1: a rate must be greater than -1 (-100%); rates are decimal fractions, 10% is 0.1 `` | `a rate greater than -1 (-100%)` | ``give `/rate` as a decimal fraction greater than -1`` |
| Una crescita pari o inferiore a −100% | `FM-E001` | ``invalid input: `/growth` is -1: a growth must be greater than -1 (-100%); growth rates are decimal fractions, 5% is 0.05`` | `a growth greater than -1 (-100%)` | `give a growth greater than -1 (-100%) as a decimal fraction (5% is 0.05)` |
| Un'aliquota fiscale o un peso fuori dall'intervallo da 0 a meno di 1 | `FM-E001` | ``invalid input: `/tax_rate` is 1: it must be a decimal fraction at least 0 and below 1`` | `a decimal fraction at least 0 and below 1` | `give a decimal fraction at least 0 and below 1 (24% is 0.24)` |
| Una lista vuota: di un'analisi, di `coc.beta_peers`, `dcf.free_cash_flows`, `ratios.covenants`, `tv.compare` o `tv.liquidation` | `FM-E001` (`length`) | ``invalid input: `/scenarios` is empty: give at least one scenario`` | nessuno | `give at least one scenario` |

In `tv.limited_horizon` il messaggio di `FM-E018` inizia con "terminal value input outside its
domain:". Il limite superiore, 10000, è l'unico massimo di ogni numero di periodi: gli schemi di
input lo riportano come `maximum`.

Un numero intero che il suo campo non può contenere, sotto 0 o sopra 4294967295, o un valore di
altro tipo in un campo a numero intero, è un errore della lettura. Quando il controllo del metodo
stesso su quel campo rifiuta lì 0 (per un numero sotto 0 o un valore di altro tipo) o
4294967295, la lettura riporta `expected` e `fix` di quel controllo, così il campo indica un solo
intervallo: `-1` per `/periods` di `tvm.annuity` riceve `a whole number from 1 to 10000`, come 0.
Un test di proprietà lo verifica per ogni campo a numero intero degli input dei golden case.
Quando il controllo accetta quel valore, `expected` è l'intervallo dello schema di input, per
esempio `a whole number from 1 to 4294967295` per un `period_months` di 4294967296, con il `fix`
del controllo di 0 quando ne ha uno. Il messaggio di un errore della lettura cita il valore come
è stato scritto e termina con `expected` (``invalid value: integer `-1`, expected a whole number
from 1 to 10000``); il `fix` dice che cosa indicare.

**Un tasso che un decimale non può contenere (`FM-E008` sul tasso).** Un tasso all'interno del
suo dominio può comunque essere troppo vicino al suo limite per un decimale, che contiene 28 cifre
decimali, oppure così grande che la sua crescita su un anno supera il decimale più grande.
Quattro condizioni danno un `FM-E008` con `reason` `range`, `pointer` il tasso fornito e il suo
campo di capitalizzazione (`/from`, `/compounding`) in `pointers` quando è stato fornito;
`expected` e `fix` indicano il tasso accettato:

- la base di un tasso a capitalizzazione composta: con m periodi di capitalizzazione all'anno il
  tasso è maggiore di -m, come richiede il suo dominio, ma `1 + rate / m` si arrotonda a 0 (un
  tasso entro circa m × 10^-28 da -m). `expected` è `a rate whose base 1 + rate / m is at least
  10^-28`. Non è mai l'`FM-E003` di un tasso fuori dal suo dominio, perché il tasso non lo è;
- la base di un tasso per periodo così grande che `1 + rate / m` supera il decimale più grande,
  per esempio un tasso di 79228162514264337593543950335. `expected` è `a rate
  whose base 1 + rate is at most about 7.9 × 10^28` (`1 + rate / m` con m periodi di
  capitalizzazione all'anno), e il fix chiede di ridurre il tasso e di verificare che sia una
  frazione decimale. Ogni metodo che verifica un tasso per periodo lo segnala sul proprio campo
  del tasso (`/rate`, `/period_rates/k`, `/finance_rate`, `/debt_schedule/discount_rate`,
  `/periodic_rate`);
- la crescita su un anno di un tasso dato a una conversione (`rates.convert`, la forma (a) del
  tasso dei finanziamenti) è 0 come decimale: arrotondata a 0, per esempio un tasso continuo di
  -66, oppure troppo piccola perché l'esponenziale possa essere valutato, per esempio -100.
  Nessun tasso equivalente può essere rappresentato: restituirne uno raggiungerebbe il limite del
  suo dominio solo per effetto della precisione finita. `expected` è `a rate whose growth over
  one year is at least 10^-28`; una crescita di 10^-28 o superiore viene convertita (un tasso
  continuo di -65). I finanziamenti non restituiscono mai `FM-E012` in questo caso;
- la crescita su un anno di un tasso dato a una conversione supera l'intervallo dei decimali,
  circa 7,9 × 10^28: un tasso continuo superiore a ln(7,9 × 10^28), circa 66,54, oppure un tasso
  mensile superiore a 12 × ((7,9 × 10^28)^(1/12) − 1), circa 3060. `expected` indica il tasso più
  alto con la stessa capitalizzazione che viene convertito, calcolato dal motore, per esempio
  `a rate of at most 66.542129333754749704054283659, whose growth over one year is at most
  about 7.9 × 10^28`; il fix indica la crescita, `e^rate` o `(1 + rate / m)^m`, e il limite che
  essa pone al tasso.

```json
{"code": "FM-E008",
 "message": "`/rate` is -66 with continuous compounding: its growth over one year is smaller than a decimal can hold (28 decimal places), so the equivalent rate with monthly compounding would reach the bound of its domain only through the finite precision",
 "pointer": "/rate", "pointers": ["/rate", "/from"], "reason": "range",
 "expected": ["a rate whose growth over one year is at least 10^-28"],
 "fix": "raise the rate `/rate` until its growth over one year, e^rate, is at least 10^-28: for this rate no equivalent rate with monthly compounding can be represented"}
```

**Un risultato oltre l'intervallo dei decimali (`FM-E008` su `/periods`).** Un risultato di
`tvm.annuity` (il suo valore attuale o il suo fattore), di `tvm.future_value` o di
`tv.limited_horizon` il cui valore supera il decimale più grande, circa 7,9 × 10^28, è rifiutato
per la propria dimensione: ogni risultato è un'unica espressione degli input, calcolata in modo
esatto e arrotondata una sola volta, quindi una potenza o un prodotto intermedio non causa mai il
rifiuto. L'errore ha `reason` `range`, `pointer` `/periods`, gli altri input forniti che ne
determinano la dimensione in `pointers` (`/rate`, `/growth`, `/payment`, `/present_value`,
`/flow`, `/residual_value`, secondo il metodo e secondo come determinano il valore rifiutato; un
campo lasciato al valore predefinito non è indicato), `expected` `a result of at most about
7.9 × 10^28 in absolute value`, e un `fix` che indica quei campi. In `tv.limited_horizon` il
valore dei flussi e il suo fattore di rendita indicano `/rate`, `/growth` e `/flow`, il fattore
di sconto da N + n a N indica `/rate`, il valore residuo riportato in N indica `/rate` e
`/residual_value`, e il valore terminale li indica tutti. Il valore futuro di `tvm.annuity` non è
rifiutato: oltre l'intervallo è `null` ed è elencato in `diagnostics.not_computed` con il codice
di motivo `out_of_range` (concetti, tracciabilità del calcolo).

```json
{"code": "FM-E008",
 "message": "arithmetic overflow while computing the result: it exceeds the decimal range, about 7.9 × 10^28",
 "pointer": "/periods", "pointers": ["/periods", "/rate", "/present_value"], "reason": "range",
 "expected": ["a result of at most about 7.9 × 10^28 in absolute value"],
 "fix": "change `/periods` or `/rate` or `/present_value`: the result must stay within the decimal range"}
```

In `tvm.present_value` l'errore è localizzato sul flusso il cui valore attuale supera il decimale
più grande, `/cash_flows/k`, oppure su `/cash_flows` quando è la somma dei valori attuali a
superarlo, con il campo del tasso in `pointers` (`/rate`, oppure `/period_rates`, poiché ogni
tasso fino al flusso determina il suo fattore), lo stesso `expected` e un `fix` che li indica. Un
fattore di sconto oltre l'intervallo (una crescita cumulata inferiore a circa 1,26 × 10^-29) non
è rifiutato quando il valore attuale del suo flusso rientra nell'intervallo: il fattore è `null`,
elencato in `diagnostics.not_computed` con il codice di motivo `out_of_range` e il campo del
tasso in `inputs_to_change_pointers`, e i valori attuali sono restituiti.

**Un valore oltre l'intervallo dei decimali (`FM-E008` sull'input che lo determina).** I metodi
seguenti, insieme a quelli dei paragrafi precedenti, localizzano un valore oltre l'intervallo dei
decimali: un importo è rifiutato sull'input che lo determina, con gli altri input forniti che ne
determinano la dimensione in `pointers`, `expected` `a result of at most about 7.9 × 10^28 in
absolute value` e un `fix` che indica ogni campo; un fattore di sconto, un indice o una crescita
effettiva che può essere omesso non è rifiutato ma restituito come `null`, elencato in
`diagnostics.not_computed` con il codice di motivo `out_of_range` e i suoi input in
`inputs_to_change_pointers`, con una riga di `explain.conventions` che li conta. Un campo
lasciato al valore predefinito non è mai indicato. Una variazione tra due esercizi consecutivi di
`statements.reorganise` (dalla versione 4) non è mai rifiutata: oltre l'intervallo è `null`,
elencata in `/value/changes/<p>/<field>` con il codice di motivo `out_of_range` e gli stati
patrimoniali dei due esercizi (`/years/<i>/statutory/balance_sheet` o
`/years/<i>/reclassified/balance_sheet`) in `inputs_to_change_pointers`, e il resto del risultato
è restituito.

- `dcf.free_cash_flows` (dalla versione 4): un valore della costruzione dei flussi oltre
  l'intervallo indica le voci, `/periods`, con `expected` e una correzione, come il DCF indica
  le voci di uno stage.
- `dcf.fcff` e `dcf.fcfe`: il valore attuale di un flusso indica prima il tasso di
  attualizzazione fornito (`/wacc`, `/cost_of_equity`, oppure la lista `/wacc_per_period`,
  `/cost_of_equity_per_period`), poi l'input del flusso (`/stages/i/flows/j`,
  `/stages/i/lines/j`, oppure `/stages/i` per un flusso proiettato); il valore attuale dei flussi
  espliciti, il value of operations (o il valore attuale dei FCFE e il valore terminale),
  l'enterprise value e l'equity value indicano il tasso di attualizzazione, `/stages`, il valore
  terminale quando è incluso (`/terminal/<technique>` o `/terminal/given/value`) e le voci del
  bridge fornite che sommano (`/non_operating_assets`, `/net_financial_position`,
  `/debt_like_items`, `/non_controlling_interests`); il valore attuale del valore terminale
  indica il tasso di attualizzazione e il valore terminale. Un valore terminale di una tecnica
  oltre l'intervallo indica il tasso terminale (quando la tecnica ne usa uno), poi i campi che la
  tecnica indica, riportati alla loro posizione nell'input del DCF
  (`/terminal/tv.limited_horizon/periods`), oppure la tecnica e l'ultimo flusso esplicito che fa
  crescere. Un flusso proiettato indica il suo stage e `/base_flow`; un flusso costruito dalle
  voci indica `/stages/i/lines`; un totale del bridge indica le sue voci; un tasso convertito con
  la relazione di Fisher esatta indica il tasso e l'inflazione. Un fattore di sconto di un
  periodo (`/value/periods/k/discount_factor`) o del valore terminale
  (`/value/terminal/discount_factor`) oltre l'intervallo mentre il valore attuale vi rientra è
  `null`, con il tasso di attualizzazione in `inputs_to_change_pointers`.
- `loans.instalment` e `loans.amortisation_schedule`: una rata, una riga del piano o un totale
  oltre l'intervallo è localizzato su `/principal`, con i campi del tasso,
  `/number_of_instalments` e `/balloon_amount` (quando fornito) in `pointers`. In un piano con
  `rounding`, quando lo stesso piano senza arrotondamento rientra nell'intervallo, l'errore è
  localizzato su `/rounding`: un importo ordinario arrotondato sposta il debito residuo del suo
  errore di arrotondamento, capitalizzato a ogni periodo. `loans.number_of_instalments` localizza
  il capitale un periodo prima della prima rata su `/principal` (con i campi del tasso e
  `/timing`); un numero esatto di periodi oltre l'intervallo corrisponde al rifiuto di più di
  10000 rate (`FM-E001` su `/instalment`).
- `tvm.npv`, `tvm.xnpv` e `tvm.mirr`: il valore attuale o il valore in t = n di un flusso indica
  il flusso (`/cash_flows/k`, `/cash_flows/k/amount`), una somma indica `/cash_flows`, ciascuno
  con il tasso che lo determina; il tasso di `tvm.mirr` oltre l'intervallo indica `/cash_flows` e
  entrambi i tassi. Un fattore di sconto di `tvm.xnpv` oltre l'intervallo mentre il valore
  attuale vi rientra è `null` (`/value/flows/k/discount_factor`). `tvm.xirr` localizza la somma
  dei flussi di una stessa data su `/cash_flows`, con `/day_count` quando fornito, `expected`
  `flows of one time whose sum is at most about 7.9 × 10^28 in absolute value`. `tvm.irr` e
  `tvm.xirr` localizzano il valore attuale netto (l'XNPV per `tvm.xirr`) della loro bisezione e
  della verifica al tasso trovato su `/cash_flows`, `expected` `flows whose net present value at
  the rates searched is at most about 7.9 × 10^28 in absolute value` (non osservato su input con
  seme fisso: la griglia e il metodo di Newton saltano un tasso che non possono valutare).
  `tvm.perpetuity` localizza il suo valore su `/payment`, con `/rate` e `/growth` quando forniti.
- `tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity` e `tvm.xmirr`
  (SPEC-0016, emendamento A): il messaggio nomina il valore oltre l'intervallo, mai "il
  risultato". Un valore attuale indica il suo flusso (`/cash_flows/k`) con `/rate`, come in
  `tvm.npv`; un valore cumulato di `tvm.payback` indica il flusso del suo periodo, con `/rate`
  per un valore attuale cumulato; il valore attuale netto, il valore attuale dei flussi futuri,
  l'indice di redditività e la rendita annua equivalente indicano `/cash_flows` con `/rate`, un
  fattore di rendita oltre l'intervallo `/rate` con `/cash_flows`. `tvm.xmirr` localizza un
  valore attualizzato o capitalizzato sul primo flusso del suo istante (`/cash_flows/k`) con il
  tasso applicato, con una correzione che nomina l'importo, il tasso e le due date che fissano
  il tempo; una somma su `/cash_flows` con quel tasso; lo XMIRR su `/cash_flows` con le date
  della prima e dell'ultima data in `pointers` (`/cash_flows/i/date`) e una correzione che
  nomina le date e l'orizzonte, perché lo fissa un orizzonte breve; e l'importo netto di un
  istante su `/cash_flows`. `tvm.mirr` (versione 4) nomina il tasso interno di rendimento
  modificato. Un valore sotto la precisione dei decimali non è mai `FM-E008` in questi metodi: è
  0, segnalato in `explain`.
- `dcf.fcff` e `dcf.fcfe` con un `entry_price`: un valore dell'acquisizione non è mai un errore,
  perché il prezzo è facoltativo e non fa mai rifiutare il DCF. Un VAN dell'acquisizione, o un
  flusso del suo TIR, oltre l'intervallo dei decimali è `null` (`/value/acquisition/npv`,
  `/value/acquisition/irr`), elencato in `diagnostics.not_computed` con il codice di ragione
  `out_of_range` e, in `inputs_to_change_pointers`, `/entry_price` con le voci del bridge fornite
  che ne determinano la grandezza; un TIR che non si può isolare è `null` con il codice di
  ragione `not_defined`. Ogni altro output è quello dell'input senza il prezzo.
- `ratios.debt_service`: un valore attuale dei CFADS indica il suo periodo e il tasso di
  attualizzazione, la loro somma `/debt_schedule/periods`, la somma con la riserva
  `/debt_schedule/reserve_balance`, la posizione finanziaria netta il suo stato patrimoniale; un
  indice oltre l'intervallo (un denominatore troppo piccolo) è `null` con numeratore e
  denominatore in `inputs_to_change_pointers`.
- `series.project`: un valore indica `/base_value`, la crescita indicata e `/timeline`; una
  crescita per periodo di un periodo più lungo di un anno indica la crescita indicata,
  `/growth_basis` e `/timeline`; una crescita annua effettiva oltre l'intervallo è `null`
  (`/value/periods/k/effective_annual_growth`). Una crescita dichiarata della sua regola lineare
  si trova tra i due estremi e non è mai oltre l'intervallo.
- `rates.real_nominal` localizza la relazione di Fisher esatta su `/rate`, con `/inflation`.

Gli altri metodi restituiscono un `FM-E008` senza pointer per un valore oltre l'intervallo, una
lacuna nota: `coc.*`, `ratios.capital_structure`, `ratios.liquidity`,
`ratios.profitability`, `ratios.working_capital`, `statements.reorganise`, `tv.exit_multiple`,
`tv.gordon`, `tv.h_model`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver`, e
`analysis.goal_seek` con un valore obiettivo al limite dell'intervallo. All'interno del DCF una
tecnica del valore terminale è localizzata come sopra.

**Una rata costante che non può essere rappresentata (`FM-E008` sul tasso).** In
`loans.instalment` e `loans.amortisation_schedule` (ammortamento alla francese) la rata divide
l'importo finanziato per il fattore di rendita del tasso periodico. Un tasso periodico così
vicino a -100% che il fattore di rendita supera il decimale più grande, per esempio un tasso
continuo di -65 nella forma (a), il cui tasso periodico è -0.9999999999999999999999999999, dà un
`FM-E008` con `reason` `range`, `pointer` il campo del tasso fornito (`/rate` nella forma (a),
`/periodic_rate` nella forma (b)), i campi che determinano il tasso periodico (`/compounding` e
`/payment_frequency` nella forma (a)) e `/number_of_instalments` in `pointers`, `expected` `a
periodic rate whose annuity factor is at most about 7.9 × 10^28`, e un `fix` che indica ogni
campo. La rata non è mai restituita pari a 0. Un balloon il cui valore attuale, il balloon diviso
per la crescita del tasso periodico sulla durata delle rate, supera il decimale più grande dà la
stessa segnalazione con `/balloon_amount` per ultimo in `pointers`, `expected` `a present value of
the balloon amount of at most about 7.9 × 10^28`, e un `fix` che chiede di aumentare il tasso
periodico o di ridurre `/number_of_instalments` o `/balloon_amount`.

```json
{"code": "FM-E008",
 "message": "arithmetic overflow while computing the annuity factor of the level instalment: at this periodic rate it exceeds the decimal range, about 7.9 × 10^28",
 "pointer": "/rate", "pointers": ["/rate", "/compounding", "/payment_frequency", "/number_of_instalments"], "reason": "range",
 "expected": ["a periodic rate whose annuity factor is at most about 7.9 × 10^28"],
 "fix": "raise the periodic rate (change `/rate` or `/compounding` or `/payment_frequency`), or reduce `/number_of_instalments`: at this rate the annuity factor of the instalments exceeds the decimal range"}
```

## Il catalogo dei codici

Il motore contiene un unico catalogo di tutti i codici di errore e di avvertenza: il
significato, i valori di `reason` che il codice può avere, la correzione, i metodi che possono
emetterlo, la radice da cui è scritto il pointer di un'avvertenza e la versione del motore che
lo ha introdotto. Ogni canale legge lo stesso catalogo: `fairmark codes` da riga di comando,
`fm.codes()` in Python, il tool `fairmark_codes` nel function calling e via MCP, e le risorse
MCP `fairmark://codes`, `fairmark://codes/errors`, `fairmark://codes/warnings` e
`fairmark://codes/{code}`. Gli elenchi dei suoi codici sono pubblicati in
`schemas/codes/v<N>.json`, un file per ogni versione del catalogo; `schemas/codes/history.json`
indica la versione corrente e la release di ciascuna.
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
| `FM-E001` | Input non valido: tipo errato, campo obbligatorio mancante, campo sconosciuto, campo indicato due volte, valore sconosciuto di una scelta; il messaggio indica il campo con il suo JSON Pointer e riporta i valori ammessi, per esempio ``invalid input at `/terminal/tv.gordon/first_flow`: missing required field `first_flow`; add it`` o ``invalid input at `/stages/0/projection`: unknown variant `constant`, expected one of `given`, `constant_growth`, `linear_decline` ``; un campo mancante il cui valore appartiene a un elenco chiuso (per esempio `/day_count`, `/interpolation`) riporta quei valori in `expected`; solo un testo JSON malformato (un errore di sintassi, un input troncato) indica invece la riga e la colonna. Inoltre: in `dates.schedule` e nella `timeline` di `series.project`, entrambi `frequency` e `period_months` (in `dates.schedule` anche nessuno dei due; il messaggio indica entrambi i pointer), un `period_months` pari a 0, oppure un `number_of_periods` fuori dall'intervallo da 1 a 10000; in `series.project`, un tasso di crescita pari a −1 o inferiore, come indicato o dopo la conversione (indicato con il suo pointer, per esempio `/growth/per_period/growth_rates/1`), una lista `per_period` senza un tasso per ogni passo di crescita, un `growth_basis` mancante o non applicabile, e un `timing` mancante con una `timeline` di tipo `schedule` o indicato con una `timeline` di tipo `periods` | `syntax`, `missing`, `unknown_field`, `duplicate`, `type`, `enum`, `conflict`, `requires`, `sign`, `blank`, `range`, `length` | tutti i metodi | Correggi il campo indicato dal pointer: aggiungi un campo mancante, elimina o rinomina un campo sconosciuto, usa uno dei valori elencati; indica esattamente uno tra `frequency` e `period_months`; `fairmark schema <method>` fornisce l'input completo | 0.1.0-alpha.1 |
| `FM-E002` | Serie di flussi di cassa vuota, oppure un piano di rimborso senza periodi (`ratios.debt_service`, il messaggio nomina `/debt_schedule/periods`) | `length` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.debt_service`, `tvm.equivalent_annual_annuity`, `tvm.irr`, `tvm.npv`, `tvm.payback`, `tvm.present_value`, `tvm.profitability_index`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | Fornisci almeno un flusso di cassa, oppure almeno un periodo del piano | 0.1.0-alpha.1 |
| `FM-E003` | Tasso fuori intervallo: il tasso per periodo, o per periodo di capitalizzazione, è pari o inferiore a −100%; il messaggio indica il tasso con il suo JSON Pointer, per esempio `/wacc_per_period/3` o `/inflation` nel DCF o `/finance_rate` in `tvm.mirr`; nel DCF un tasso convertito con l'inflazione attesa che raggiunge −100% (possibile solo al limite dell'intervallo dei decimali) mantiene il pointer del tasso fornito e aggiunge l'inflazione con cui è stato convertito; per un tasso nominale con $m$ periodi di capitalizzazione all'anno (`rates.convert`, `tvm.xnpv`, `tvm.xmirr`, `loans.*`) il messaggio indica il tasso, per esempio `/rate`, e la regola applicabile: il tasso per periodo di capitalizzazione $r/m$ deve essere maggiore di −1, quindi il tasso deve essere maggiore di $-m$; `tvm.irr` e `tvm.xirr` applicano la stessa regola a `guess`, prima di ogni iterazione, e indicano `/guess` | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `loans.amortisation_schedule`, `loans.instalment`, `loans.number_of_instalments`, `rates.convert`, `rates.real_nominal`, `ratios.debt_service`, `tv.compare`, `tv.limited_horizon`, `tvm.annuity`, `tvm.equivalent_annual_annuity`, `tvm.future_value`, `tvm.irr`, `tvm.mirr`, `tvm.npv`, `tvm.payback`, `tvm.perpetuity`, `tvm.present_value`, `tvm.profitability_index`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | I tassi sono frazioni decimali: 10% è `0.1`; un tasso nominale con capitalizzazione è verificato per periodo di capitalizzazione ($r/m$) | 0.1.0-alpha.1 |
| `FM-E004` | Crescita ≥ tasso di attualizzazione (valore terminale, rendita perpetua); nel DCF e in `tvm.perpetuity` il messaggio indica la crescita e il tasso con i loro JSON Pointer; nel DCF, quando il tasso terminale è stato convertito con l'inflazione attesa, indica anche il campo dell'inflazione | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare`, `tv.gordon`, `tv.h_model`, `tv.normalised_income`, `tv.value_driver`, `tvm.perpetuity` | Il modello di Gordon richiede g < r; per un tasso terminale convertito, verificare anche l'inflazione attesa | 0.1.0-alpha.1 |
| `FM-E005` | L'algoritmo del TIR o dell'XIRR non converge; il messaggio indica l'algoritmo e, per `tvm.xirr`, il flusso di un istante con più flussi il cui valore attuale esce dall'intervallo dei decimali ai tassi di prova, quando è questa la causa (sul suo importo) | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.xirr` | Il tasso può trovarsi fuori dall'intervallo dei decimali o lontano da `guess`: indica un `guess` vicino al tasso atteso | 0.1.0-alpha.1 |
| `FM-E006` | `cash_flows` non ha i segni che il metodo richiede: nessun importo positivo o nessun importo negativo per `tvm.irr`, `tvm.xirr`, `tvm.mirr` e `tvm.xmirr` (dopo la compensazione dei flussi di uno stesso istante con la convenzione di calcolo dei giorni, per `tvm.xirr` e `tvm.xmirr`, e il messaggio lo dice; `pointers` indica allora le date dei flussi compensati insieme e `/day_count` quando fornito, e il fix nomina quelle date); nessun importo negativo per `tvm.payback`, che non ha nulla da recuperare | `sign` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.mirr`, `tvm.payback`, `tvm.xirr`, `tvm.xmirr` | TIR, XIRR, MIRR e XMIRR richiedono sia uscite sia entrate; un periodo di recupero richiede un investimento, un importo negativo | 0.1.0-alpha.1 |
| `FM-E007` | Metodo o tool sconosciuto | `enum` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Usa uno degli id di metodo in `expected` (`fairmark methods`, `fm.methods()`) | 0.1.0-alpha.1 |
| `FM-E008` | Overflow aritmetico: un valore oltre l'intervallo di un decimale (circa 7,9 × 10^28), oppure un tasso nel suo dominio che un decimale non può contenere; in tal caso l'errore è localizzato sul tasso (`reason` `range`, `pointer` il tasso indicato, il campo della sua capitalizzazione in `pointers` quando indicato): un tasso a capitalizzazione composta entro m × 10^-28 da -m, la cui base 1 + tasso / m è sotto la precisione di un decimale (28 cifre decimali), oppure un tasso dato a una conversione il cui fattore di crescita su un anno è 0 come decimale (sotto 10^-28), per il quale nessun tasso equivalente è rappresentabile, oppure supera l'intervallo di un decimale, e allora `expected` indica il tasso più alto che viene convertito; un risultato di `tvm.annuity`, `tvm.future_value` o `tv.limited_horizon` oltre l'intervallo di un decimale è localizzato su `/periods` (`reason` `range`), con gli altri input indicati che ne determinano la grandezza in `pointers` e il limite in `expected`; la rata costante di `loans.instalment` o `loans.amortisation_schedule` il cui fattore di rendita supera l'intervallo di un decimale è localizzata sul tasso indicato (`reason` `range`), con i campi che determinano il tasso periodico e `/number_of_instalments` in `pointers` e il fattore di rendita che il tasso periodico deve rispettare in `expected`, e così un balloon il cui valore attuale supera l'intervallo di un decimale, con anche `/balloon_amount` in `pointers`; un valore attuale di `tvm.present_value` oltre l'intervallo di un decimale è localizzato sul suo flusso (`/cash_flows/k`; `/cash_flows` per la loro somma), con il campo del tasso in `pointers`; un tasso la cui base 1 + tasso / m supera l'intervallo di un decimale è localizzato sul tasso; un valore di `dcf.fcff` o `dcf.fcfe` oltre l'intervallo di un decimale è localizzato sul tasso di sconto indicato, con in `pointers` gli input dei flussi, del valore terminale e delle voci del bridge che somma; un valore terminale di una tecnica di `tv.compare` oltre l'intervallo di un decimale è localizzato sul tasso comune `/rate` quando la tecnica lo usa (`reason` `range`), con in `pointers` i campi che la tecnica indica, sotto `/techniques/k/<id>`, oppure la tecnica stessa; un importo di `loans.instalment`, `loans.amortisation_schedule` o `loans.number_of_instalments` è localizzato su `/principal` (su `/rounding` quando lo stesso piano senza arrotondamento rientra nell'intervallo); un valore di `tvm.npv`, `tvm.xnpv`, `tvm.irr`, `tvm.xirr`, `tvm.mirr`, `tvm.xmirr`, `tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity`, `tvm.perpetuity`, `rates.real_nominal`, `ratios.capital_structure`, `ratios.liquidity`, `ratios.debt_service` (un margine, una somma, una posizione finanziaria netta) o `series.project` oltre l'intervallo di un decimale è localizzato sull'input che lo determina (`reason` `range`), con gli altri input indicati che ne determinano la grandezza in `pointers`: la segnalazione indica il campo da modificare; un fattore di sconto (`tvm.present_value`, `tvm.xnpv`, `dcf.fcff`, `dcf.fcfe`), un indice (`ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`, `ratios.working_capital`, `ratios.debt_service`), una crescita annua effettiva (`series.project`) o una variazione tra due esercizi consecutivi (`statements.reorganise`, dalla versione 4) oltre l'intervallo è invece `null`, elencato in `diagnostics.not_computed` con il codice di motivo `out_of_range` e gli input da modificare in `inputs_to_change_pointers` (per una variazione, gli stati patrimoniali dei due esercizi) | `range` | tutti i metodi | Verifica unità e ordini di grandezza degli input: i tassi sono frazioni decimali e gli importi sono in unità di valuta; un decimale contiene al massimo circa 7,9 × 10^28. Per un errore localizzato su un tasso, modifica quel tasso come indicano `expected` e `fix` | 0.1.0-alpha.1 |
| `FM-E009` | Data non valida: malformata, inesistente (`2023-02-29`) o fuori dall'intervallo 1900-01-01 - 2199-12-31; una data letta dall'input è indicata con il suo JSON Pointer, per esempio `/cash_flows/1/date`; uno schedule (`dates.schedule`, oppure la `timeline` di tipo `schedule` di `series.project` in `/timeline/schedule/number_of_periods`) la cui data di fine generata cade dopo il 2199-12-31 è indicato in `/number_of_periods`, con la prima data fuori intervallo e l'ultimo periodo che rientra | `type`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dates.schedule`, `dates.year_fraction`, `ratios.covenants`, `series.project`, `statements.cash_flows`, `statements.reorganise`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | Scrivi le date in formato ISO 8601 `YYYY-MM-DD` entro l'intervallo supportato; per uno schedule, indica meno periodi o una lunghezza del periodo più breve | 0.1.0-alpha.1 |
| `FM-E010` | Un flusso ha una data anteriore alla data di valutazione | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.xnpv` | Sposta la data di valutazione alla data del primo flusso o prima, oppure omettila per usare la data del primo flusso | 0.1.0-alpha.1 |
| `FM-E011` | Nessun tasso unico può essere isolato: più tassi annullano il valore attuale, è possibile una radice multipla, oppure i cambi di segno dei flussi indicano che esiste un altro tasso; il messaggio elenca gli intervalli | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.xirr` | Il TIR è ambiguo: usa `tvm.npv` al costo del capitale, oppure `tvm.mirr` con tassi espliciti | 0.1.0-alpha.1 |
| `FM-E012` | Errore interno: un difetto di Fairmark, non dell'input | `null` | tutti i metodi | Segnalarlo con l'`input_hash`; l'input non serve mai | 0.1.0-alpha.1 |
| `FM-E013` | Ricerca obiettivo: l'output meno il valore obiettivo ha lo stesso segno a entrambi gli estremi dell'intervallo di ricerca | `null` | `analysis.goal_seek` | Amplia l'intervallo di ricerca in modo che il valore obiettivo sia compreso tra gli output ai due estremi | 0.1.0-alpha.1 |
| `FM-E014` | La ricerca obiettivo non ha raggiunto la tolleranza entro `max_iterations`; restituito anche quando l'output salta oltre il valore obiettivo (discontinuità) | `null` | `analysis.goal_seek` | Aumenta `max_iterations` o la tolleranza; verifica che l'output sia continuo nella variabile | 0.1.0-alpha.1 |
| `FM-E015` | Un puntatore di un'analisi (`variable`, `output` o il `pointer` di una modifica di scenario) non si risolve in un decimale | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Usa un JSON Pointer RFC 6901 a un campo decimale esistente, ad esempio `/discount_rate` | 0.1.0-alpha.1 |
| `FM-E016` | L'analisi richiede più di 10.000 valutazioni del metodo interno, oppure più di 1.000.000 di valutazioni × valori in `base_input` | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Suddividi la richiesta in tabelle più piccole o riduci l'input interno | 0.1.0-alpha.1 |
| `FM-E017` | A un metodo di analisi è stato chiesto di valutare un altro metodo di analisi | `conflict` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Esegui direttamente l'analisi interna; le analisi non si annidano | 0.1.0-alpha.1 |
| `FM-E018` | Un input del valore terminale è fuori dal suo dominio economico: rendimento del nuovo capitale investito o tasso di capitalizzazione pari a zero o negativi, multiplo o grandezza di riferimento pari a zero o negativi, orizzonte finito fuori dall'intervallo da 1 a 10.000 periodi, H negativo, oppure valore di realizzo, passività, costo di liquidazione o imposte sulle plusvalenze negativi | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare`, `tv.exit_multiple`, `tv.h_model`, `tv.limited_horizon`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver` | Controlla il segno e l'unità del campo indicato nel messaggio; le obbligazioni vanno in `liabilities`, non come attività negative | 0.1.0-alpha.1 |
| `FM-E019` | Grandezze enterprise ed equity mescolate: un confronto di valori terminali dichiarato su un approccio contiene un multiplo di uscita, un reddito normalizzato o una liquidazione dell'altro approccio, oppure la tecnica del valore terminale di un DCF è un multiplo di uscita, un reddito normalizzato o una liquidazione dell'altro approccio (P/E e P/BV sono equity side; EV/EBITDA, EV/EBIT, EV/Sales sono asset side; `dcf.fcff` è asset side, `dcf.fcfe` è equity side); `tv.value_driver` in `dcf.fcfe` (i suoi parametri, NOPAT e RONIC, sono grandezze a livello d'impresa, SPEC-0001 Decision 23); una posizione finanziaria netta fornita a `dcf.fcfe`, i cui FCFE includono già il debito; un `entry_price_basis` `enterprise` fornito a `dcf.fcfe`, che valuta solo l'equity | `conflict` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare` | Usa un solo approccio: un multiplo enterprise in un confronto asset side o in `dcf.fcff`, il P/E o il P/BV in un confronto equity side o in `dcf.fcfe`, e dichiara un reddito normalizzato o una liquidazione sull'approccio del confronto o del DCF; con `dcf.fcfe`, elimina la posizione finanziaria netta e indica in `non_operating_assets` la liquidità che i FCFE non riflettono, oppure valuta l'enterprise value con `dcf.fcff`; con `dcf.fcfe`, indica il prezzo dell'equity | 0.1.0-alpha.1 |
| `FM-E020` | Balloon fuori intervallo: negativo, non inferiore al capitale, oppure indicato con un piano `bullet` | `requires`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule`, `loans.instalment` | Indica un balloon di almeno 0 e inferiore al capitale; omettilo per `bullet` | 0.1.0-alpha.1 |
| `FM-E021` | La rata non rimborsa mai il finanziamento: è pari a 0 o negativa, oppure non supera la quota interessi del primo periodo, qualunque sia il segno del tasso | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.number_of_instalments` | Aumenta `instalment` oltre 0 e oltre tasso periodico × capitale (per rate anticipate, tasso periodico × capitale / (1 + tasso periodico)) | 0.1.0-alpha.1 |
| `FM-E022` | Preammortamento non inferiore al numero delle rate, oppure indicato con un piano `bullet` | `requires`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule` | Indica meno periodi di preammortamento che rate; omettili per `bullet`, che prevede solo interessi fino all'ultima rata | 0.1.0-alpha.1 |
| `FM-E023` | Con l'arrotondamento, il debito residuo diventerebbe negativo prima dell'ultimo periodo, il conguaglio finale renderebbe negativa l'ultima quota capitale o l'ultima rata, oppure una quota capitale dopo il preammortamento e prima dell'ultimo periodo sarebbe pari a zero o negativa (la rata arrotondata non supera gli interessi di quel periodo, o la quota capitale arrotondata è zero), quindi il piano rimborserebbe il capitale solo con l'ultima rata | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule` | Arrotonda a più decimali, oppure usa meno rate; verifica che il finanziamento sia abbastanza grande per l'arrotondamento scelto | 0.1.0-alpha.1 |
| `FM-E024` | I flussi di cassa e i tassi di attualizzazione di un DCF sono dichiarati in termini diversi (`nominal` e `real`) e non è fornita l'inflazione attesa | `requires` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | Fornire l'inflazione attesa (`inflation`, oppure `inflation_per_period` con `terminal_inflation`), in modo che i tassi di attualizzazione siano convertiti nei termini dei flussi di cassa con la relazione di Fisher esatta; oppure esprimere i tassi di attualizzazione o i flussi di cassa negli stessi termini, in modo che `cash_flow_terms` coincida con `discount_rate_terms`. Quando uno dei due non è fornito, assume il valore predefinito `nominal`; il messaggio lo indica insieme al valore da fornire | 0.1.0-alpha.1 |
| `FM-E025` | Un conteggio di un DCF non corrisponde agli stage: uno stage `given` con più o meno flussi dei suoi `periods`, tassi o inflazione attesa per periodo non uno per ogni periodo dell'orizzonte esplicito, un base flow (flusso dell'anno base) mancante per un primo stage generato, oppure fornito quando il primo stage è `given` | `missing`, `requires`, `length` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | Fornire esattamente un flusso, un tasso o un'inflazione per periodo, come indica il messaggio; fornire `base_flow` solo quando il primo stage è `constant_growth` o `linear_decline` | 0.1.0-alpha.1 |
| `FM-E026` | Il bilancio non quadra (`statements.reorganise`): un totale fornito differisce dalla somma delle sue componenti, un valore netto dal lordo meno il fondo, il totale attivo dal totale passivo e patrimonio netto, l'utile della voce A.IX del patrimonio netto dalla voce 21 del conto economico, una parte "di cui" (compresa B10 c, o in sua assenza B10 a e b, entro B10 a-c) o un importo esigibile oltre l'esercizio successivo supera il suo aggregato, la ripartizione di un override non somma all'aggregato dell'anno, gli importi esigibili oltre l'esercizio successivo delle parti di una ripartizione dei debiti verso soci per finanziamenti superano una parte o differiscono da quello dei debiti verso soci, un totale della forma riclassificata differisce dal valore derivato secondo l'Appendice B, il totale degli impieghi (`total_funds_invested`) differisce dalle fonti di un esercizio in forma riclassificata, oppure di uno in forma civilistica una volta contate le voci separate considerate pari a zero (la voce A, e le voci D ed E esposte all'interno di C.II o di D; il messaggio le indica, mentre con tutte le voci fornite la differenza è `FM-E012`), una rettifica (o l'onere finanziario del trattamento di fine rapporto) supera quanto resta nella sua voce di origine, una rettifica `intercompany_financing` supera quanto resta della voce di debiti verso imprese del gruppo che indica, una parte non ricorrente di C17-bis ha segno opposto o dimensione maggiore di quanto resta di C17-bis o supera quanto resta degli utili o delle perdite su cambi, gli utili su cambi meno le perdite su cambi differiscono da C17-bis o una parte derivata da essi è negativa, una parte non operativa di C.III supera C.III meno i derivati attivi di copertura in essa compresi, oppure la parte corrente di una passività per leasing supera la passività; il messaggio indica entrambi i lati con i JSON pointer delle voci lette, i due importi e la differenza. Il confronto è esatto, senza tolleranza, e usa solo voci fornite (una parte esposta all'interno di C.II o di D conta come fornita): una relazione con un lato mancante, o che si basa sulla voce A o su una parte "di cui" considerate pari a zero, non è verificata ed è riportata come `not_checked` | `reconcile` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `statements.cash_flows`, `statements.reorganise` | Correggere l'importo indicato dal messaggio, fornire la voce considerata pari a zero che non è zero, oppure omettere un lato della relazione per riceverla come non verificata; per i bilanci depositati in unità di euro, fornire la riserva da arrotondamento nelle altre riserve (A.VI) in modo che i totali quadrino | 0.1.0-alpha.1 |
| `FM-E027` | Input sotto la soglia minima di un metodo (ADR 0014 G10.1; `ratios.*`, SPEC-0007 R12; `dcf.fcff` e `dcf.fcfe` senza un tasso di attualizzazione, SPEC-0001 Decision 30; `statements.cash_flows` con meno di due esercizi, o senza una coppia che abbia le disponibilità liquide di entrambi gli esercizi e l'utile netto dell'esercizio successivo, SPEC-0011 R4): nessun output ha tutti gli input che gli servono (per `ratios.covenants`, nessun covenant può essere verificato o deciso dalla sua regola), quindi il risultato sarebbe fatto solo di null; il messaggio indica il metodo ed elenca gli insiemi alternativi di input, ciascuno dei quali basta, per esempio ``give at least one of these sets of inputs: [`/closing/cash`] or [`/closing/current_assets`]``; termina con "the inputs given compute no output", oppure con "the method choices alone compute nothing" quando l'input non fornisce altro (SPEC-0007 R21) | `missing` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `ratios.capital_structure`, `ratios.covenants`, `ratios.debt_service`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital`, `statements.cash_flows` | Fornire tutti gli input di uno degli insiemi elencati | 0.1.0-alpha.1 |
| `FM-E028` | Codice del catalogo sconosciuto: è stato richiesto un singolo codice che il catalogo non contiene; i codici che contiene sono elencati in `expected` | `enum` | nessun metodo | Usa uno dei codici elencati in `expected`, oppure ometti il codice per leggere l'intero catalogo | 0.1.0-alpha.2 |
| `FM-E029` | Trasporto MCP non supportato: una chiamata di tool è arrivata al server MCP attraverso un trasporto che non consegna il testo della richiesta (il trasporto in memoria dell'SDK MCP, ADR 0022); nulla è stato calcolato | `null` | nessun metodo | Chiama il server MCP su stdio (`fairmark-mcp`) o Streamable HTTP (`fairmark-mcp --http`), oppure chiama direttamente l'SDK Python (`fairmark.run`, con gli stessi risultati) | 0.1.0 |
<!-- generated:codes:end -->
