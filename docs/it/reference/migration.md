---
source: reference/migration.md
source_hash: 92cce9e6e32a
---
# Migrazione dalla 0.1.0-alpha.1

--8<-- "docs/_includes/development-version.it.md"

La versione 0.1.0-alpha.1 ha pubblicato i primi contratti di Fairmark: uno schema di input e uno
di output per ogni versione dei metodi, e la versione 1 della busta (envelope) del risultato.
Dopo di essa tre modifiche del contratto sono state raccolte in un'unica finestra, così che un
client migri una sola volta: `null` letto come "non fornito" con un'unica grammatica dei
numeri, un unico catalogo dei codici di errore e di avvertenza, e il contratto del bilancio di
`statements.reorganise` versione 3. Una quarta modifica, la
[precisione dei valori attuali e delle potenze](#precisione-dei-valori-attuali-e-delle-potenze),
sposta le ultime cifre dei metodi che attualizzano o capitalizzano.

A parte quelle ultime cifre, nessun numero calcolato cambia. Gli stessi valori, forniti in una forma che entrambe le versioni
accettano, danno lo stesso `value` in entrambe le versioni. Cambiano ciò che un input può
contenere, il modo in cui il risultato descrive sé stesso e la struttura di
`statements.reorganise`.

Gli snapshot pubblicati della 0.1.0-alpha.1 sono immutabili, quindi ogni metodo il cui schema di
input o di output cambia riceve esattamente una nuova versione, e quella versione contiene tutte
le modifiche della finestra. Gli snapshot precedenti restano in `schemas/`, elencati nello
storico degli schemi: in `schemas/index.json` del tag `v0.1.0-alpha.2` e, dalla release
successiva, in `schema-history.json`, pubblicato sul sito della documentazione e con ogni
release, nello stesso formato (ADR 0020). `schemas/index.json` non è più mantenuto su `main`.

## Versioni

| Metodo | 0.1.0-alpha.1 | Ora | Input | Output |
| --- | --- | --- | --- | --- |
| `analysis.goal_seek` | 2 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#analisi-dove-puntano-gli-errori-del-metodo-valutato)) | modificato | invariato |
| `analysis.scenarios` | 2 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#analisi-dove-puntano-gli-errori-del-metodo-valutato)) | modificato | modificato (vincolo sul codice) |
| `analysis.sensitivity` | 2 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#analisi-dove-puntano-gli-errori-del-metodo-valutato)) | modificato | modificato (vincolo sul codice) |
| `analysis.tornado` | 2 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#analisi-dove-puntano-gli-errori-del-metodo-valutato)) | modificato | invariato |
| `coc.beta_peers`, `coc.beta_relever`, `coc.cost_of_debt`, `coc.cost_of_equity` | 1 | 2 (3 per `coc.beta_peers`, `coc.beta_relever` e `coc.cost_of_equity` con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta); 4 per gli stessi tre con la [struttura finanziaria dichiarata](#struttura-finanziaria-dichiarata-e-due-procedure-per-il-beta-da-comparabili)) | modificato | invariato (`coc.beta_peers` 4: tre campi nullable, tre nuovi) |
| `coc.wacc` | 1 | 2 (3 dopo la 0.1.0-alpha.2, [sotto](#il-rapporto-fornito-e-un-solo-nome-per-algoritmo); 4 con la [struttura finanziaria dichiarata](#struttura-finanziaria-dichiarata-e-due-procedure-per-il-beta-da-comparabili)) | modificato | invariato |
| `dates.schedule` | 1 | 2 | invariato | invariato |
| `dates.year_fraction` | 1 | 2 | invariato | invariato |
| `dcf.fcfe` | 1 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#metodi-dcf-pronti-per-la-promozione); 5 con la [regola dei totali](#la-regola-dei-totali); 6 con [il TIR della regola dei totali](#il-tir-della-regola-dei-totali); 7 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | modificato (`discount_factor` di un periodo può essere `null`) |
| `dcf.fcff` | 3 | 5 (6 dopo la 0.1.0-alpha.2, [sotto](#metodi-dcf-pronti-per-la-promozione); 7 con la [posizione finanziaria netta esatta e la regola dei totali](#la-regola-dei-totali); 8 con [il TIR della regola dei totali](#il-tir-della-regola-dei-totali); 9 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | modificato (`discount_factor` di un periodo può essere `null`) |
| `dcf.free_cash_flows` | 2 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#metodi-dcf-pronti-per-la-promozione); 5 con la [regola dei totali](#la-regola-dei-totali)) | modificato | invariato |
| `loans.amortisation_schedule` | 1 | 4 (5 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta); 6 con [regimi dei finanziamenti](#regimi-dei-finanziamenti-contrattuale-e-analitico)) | modificato | descrizioni corrette; aggiunti nella versione 6: `regime`, `scale`, una riga di scadenza con rate anticipate |
| `loans.instalment` | 1 | 4 (5 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta); 6 con [regimi dei finanziamenti](#regimi-dei-finanziamenti-contrattuale-e-analitico)) | modificato | aggiunti nella versione 6: `regime`, `scale` |
| `loans.number_of_instalments` | 1 | 3 (4 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta); 5 con [regimi dei finanziamenti](#regimi-dei-finanziamenti-contrattuale-e-analitico)) | modificato | aggiunti nella versione 5: `regime`, `scale` |
| `rates.convert` | 1 | 3 (4 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | modificato (`annual_growth_factor` può essere `null`) |
| `rates.real_nominal` | 1 | 2 (3 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | invariato |
| `ratios.capital_structure`, `ratios.covenants`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital` | 3 | 4 (5 dopo la 0.1.0-alpha.2, [sotto](#metodi-degli-indici-pronti-per-la-promozione)) | modificato | invariato |
| `ratios.debt_service` | 3 | 5 (6 dopo la 0.1.0-alpha.2, [sotto](#metodi-degli-indici-pronti-per-la-promozione)) | modificato | invariato |
| `series.project` | 1 | 3 (4 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | invariato |
| `statements.reorganise` | 2 | 3 (5 dopo la 0.1.0-alpha.2, [sotto](#statementsreorganise-versione-5); 4 mai rilasciata; 6 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato (modifica incompatibile) | modificato (modifica incompatibile) |
| `tv.compare` | 2 | 4 (5 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | invariato |
| `tv.exit_multiple`, `tv.gordon`, `tv.h_model`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver` | 1 | 2 (3 tranne `tv.exit_multiple`, con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | invariato |
| `tv.limited_horizon` | 1 | 3 | modificato | invariato |
| `tvm.annuity` | 1 | 3 | modificato | modificato (`future_value` può essere `null`) |
| `tvm.future_value` | 1 | 3 | modificato | invariato |
| `tvm.mirr` | 1 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#tvmmirr-versione-4)) | modificato | invariato |
| `tvm.perpetuity` | 1 | 2 (3 con [ogni valore esatto](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)) | modificato | invariato |
| `tvm.present_value` | 1 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#tvmpresent_value-versione-4)) | modificato | modificato (gli elementi di `discount_factors` possono essere `null`) |
| `tvm.xnpv` | 1 | 3 (4 dopo la 0.1.0-alpha.2, [sotto](#tvmnpv-versione-5-e-tvmxnpv-versione-4)) | modificato | modificato (`discount_factor` di un flusso può essere `null`) |
| `tvm.irr` | 3 | 5 (6 dopo la 0.1.0-alpha.2, [sotto](#il-rapporto-fornito-e-un-solo-nome-per-algoritmo); 7 con [il TIR della regola dei totali](#il-tir-della-regola-dei-totali)) | modificato | invariato |
| `tvm.npv` | 2 | 4 (5 dopo la 0.1.0-alpha.2, [sotto](#tvmnpv-versione-5-e-tvmxnpv-versione-4)) | modificato | invariato |
| `tvm.xirr` | 2 | 4 (5 dopo la 0.1.0-alpha.2, [sotto](#il-rapporto-fornito-e-un-solo-nome-per-algoritmo); 6 con [il TIR della regola dei totali](#il-tir-della-regola-dei-totali)) | modificato | invariato |
| Busta (envelope) del risultato | 1 | 2 | non applicabile | modificato |
| Schema del catalogo dei codici, `schemas/codes/v1.json` | nessuna | 1 | non applicabile | nuovo |

I diciotto metodi che attualizzano o capitalizzano hanno ricevuto due versioni nella finestra:
una per le modifiche del contratto e una per la precisione dei valori attuali e delle potenze. La
modifica dell'input di ogni metodo salvo `statements.reorganise` amplia ciò che lo schema
accetta: un input valido nella versione precedente è valido nella nuova e dà lo stesso valore.
`dates.schedule` e `dates.year_fraction` non hanno campi decimali, e i campi facoltativi di
`dates.schedule` ammettevano già `null`, quindi il loro contratto è invariato; passano alla
versione 2 solo per la precisione della frazione d'anno (vedi sotto).

La versione del metodo di un risultato è in `meta.method_version`; `fm.methods()` e
`fairmark methods` elencano la versione corrente di ogni metodo.

## Modifiche per tutti i metodi

### `null` equivale all'assenza

- Un campo facoltativo indicato come `null` è letto come non fornito, a ogni profondità. Un
  campo con un valore predefinito documentato lo prende ed è elencato in
  `meta.defaults_applied`, come per una chiave assente.
- Un campo obbligatorio indicato come `null` è `FM-E001` con `reason` `missing` al suo pointer,
  non `type`.
- Un elemento di un array indicato come `null` è `FM-E001` con `reason` `type` al pointer
  dell'elemento: una posizione in un elenco non può essere "non fornita". Questo vale anche per
  `statements.reorganise`, i cui importi per esercizio `null` sono sostituiti da voci datate (vedi
  [più avanti](#statementsreorganise-versione-3)).
- `meta.input_hash` è lo stesso per un input con un membro `null` e per lo stesso input senza
  la chiave.

Cosa cambiare: nulla, se il client omette già i campi facoltativi. Un client che invia `null`
per ogni campo facoltativo, come fanno le modalità strict dei tool di diversi fornitori, non
deve più rimuoverli.

### Un'unica grammatica dei numeri

- Ogni campo decimale di ogni nuovo schema di input pubblica il `pattern`
  `^-?\d+(\.\d+)?([eE][+-]?\d+)?$`, la grammatica con cui legge il motore (ADR 0014 G7). Gli
  snapshot precedenti pubblicavano `[eE]\d+`, senza il segno dell'esponente, sebbene il motore
  lo accettasse: un client che valida rispetto ai nuovi schemi e il motore accettano ora le
  stesse stringhe.
- Con il formato standard, una stringa decimale con una virgola o con più di un punto
  (`"1.000,5"`, `"1.000.000"`) è `FM-E001` `type` al suo pointer. Il `fix` riporta il valore
  riscritto (`write 1000.5 for "1.000,5"`) e indica il formato numerico italiano.
- Con il formato standard, una stringa decimale di un campo di importo scritta come un solo
  gruppo di migliaia italiano (`"12.500"`, `"1.000"`) è letta come è scritta (12,5, 1) e genera
  la nuova avvertenza `FM-W018`, che riporta la lettura italiana (12500, 1000). Un tasso, un
  beta, un multiplo, un fattore o un conteggio non la generano mai, e nemmeno un numero JSON.

Cosa cambiare: scrivere i decimali con il punto e senza separatore delle migliaia, oppure
dichiarare il formato numerico (sezione seguente). Considerare `FM-W018` come un invito a
controllare l'importo.

### Formato numerico dichiarato

`number_format` è un'opzione di esecuzione, non un campo dello schema di alcun metodo: `standard`
(il valore predefinito) o `it`. Si indica per chiamata in Python (`number_format="it"`) e da riga
di comando (`--number-format it`), e si fissa in configurazione per i tool di function calling e
per il server MCP. Con `it`, `"12.500"` vale 12500 e `"1.000,5"` vale 1000,5. I valori letti, il
risultato e `meta.input_hash` sono gli stessi degli stessi valori scritti nel formato standard.
I risultati sono sempre scritti nel formato standard. Vedi [formati
numerici](number-formats.md).

Cosa cambiare: nulla, salvo che il client copi cifre scritte nel formato italiano; in quel caso
dichiarare `it` invece di riscriverle.

### Schemi di input: campi nullable, valori predefiniti e campi di importo

Ogni nuovo schema di input:

- ammette `null` nel tipo di ogni proprietà non obbligatoria;
- riporta la parola chiave `default` con il valore predefinito effettivo di ogni campo che ne ha
  uno, e mai un `default` che contiene `null`. Per esempio `timing` di `dcf.fcff` e `dcf.fcfe`
  pubblica ora `"default": "end_of_period"`, e `reserve_balance` di `ratios.debt_service`
  pubblica `"default": "0"`. Due valori predefiniti dipendono dall'input e sono indicati invece
  nella descrizione del campo: `periods` di uno stage di `dcf.fcff` e `dcf.fcfe`, e
  `net_financial_position` di `dcf.fcff`, il cui valore predefinito è l'importo zero mentre il
  campo è un oggetto;
- contrassegna ogni campo decimale la cui unità è un importo in unità monetarie con
  l'annotazione `x-fairmark-unit: "amount"`. Non impone vincoli; indica a un client o a un agente
  quali campi sono importi, gli stessi campi su cui può essere generata `FM-W018`. I tool di
  function calling mantengono il contrassegno nel profilo predefinito e lo rimuovono nel profilo
  portabile, dove la descrizione del campo indica l'unità.

Cosa cambiare: un client che genera moduli o schemi dei tool dagli schemi di input può leggervi
i valori predefiniti e i contrassegni degli importi. Un client che rifiutava le parole chiave
sconosciute dello schema deve accettare `x-fairmark-unit`.

### Float di Python

Un `float` Python passato a `fairmark.run`, `fairmark.run_json` o a un helper dei metodi genera
l'avvertenza `FM-W017` al suo pointer, come già facevano il function calling, il server MCP e
LangChain. Il valore è comunque letto dal suo testo decimale più breve, quindi nessun numero
cambia.

Cosa cambiare: passare valori `Decimal` o stringhe per importi e tassi. Vedi [codici di
avvertenza](warnings.md).

### Versione 2 della busta (envelope) del risultato

- `meta.envelope_version` vale `2`.
- `meta.number_format` è nuovo e sempre presente: il formato in cui è stato letto l'input,
  `standard` quando l'opzione non è indicata. Non è un campo dell'input, quindi non è in
  `meta.defaults_applied` e non entra in `meta.input_hash`.
- Ogni `code` di errore e di avvertenza è vincolato dal suo pattern, `^FM-E[0-9]{3}$` o
  `^FM-W[0-9]{3}$`, e annotato con `x-fairmark-codes: "urn:fairmark:schema:codes"`, che indica
  il catalogo dei codici. Lo stesso vincolo si applica alle celle `{code, message}` di
  `analysis.sensitivity` e `analysis.scenarios`. L'enumerazione di tutti i codici è in
  `schemas/codes/v1.json`; l'envelope non rimanda a un elenco fisso, quindi un client accetta
  comunque un codice che non conosce.
- Ogni decimale di un risultato e di un report di errore ha un solo
  [testo canonico](../concepts/audit-trail.md#un-solo-testo-per-un-decimale): nessuno zero
  finale, nessun punto decimale per un numero intero, lo zero scritto `0`. Un risultato della
  versione 1 dell'envelope scriveva la scala lasciata dalla sua ultima operazione
  (`906.250000`, `0.090`, `71.00`); i numeri sono gli stessi. Nessuno schema e nessuna versione
  di metodo cambia per questo: il testo canonico rispetta il pattern che ogni schema di output
  già pubblica. L'avvertenza `FM-W001` e la correzione (`fix`) di una stringa decimale rifiutata
  ora citano il testo inviato tra virgolette doppie.
- `diagnostics.not_computed[].reason_code` acquisisce `not_representable`, un valore aggiuntivo
  (ADR 0014 G8; SPEC-0012 R21): un output il cui valore rientra nell'intervallo dei decimali ma
  il cui arrotondamento come richiesto non è rappresentabile esattamente nel tipo decimale (da
  28 a 29 cifre significative). Oggi lo scrive solo `ratios.covenants`, per un covenant il cui
  valore verificato arrotondato come stabilisce il contratto richiede più cifre di quante il
  tipo ne contenga. La voce non indica input da modificare e non ha
  `inputs_to_change_pointers`.

Cosa cambiare: un client che controlla `meta.envelope_version` accetta `2`. Un client che valida
i risultati usa `schemas/envelope/v2.json`. Un client che confronta i risultati come testo (uno
snapshot, un hash del JSON) salva di nuovo i suoi risultati una volta; `fairmark verify` non
richiede nulla, perché confronta un valore salvato nel suo testo canonico. Un client che mostra
gli importi con un numero fisso di decimali li formatta da sé.

### Catalogo dei codici

Ogni codice di errore e di avvertenza ha una voce in un catalogo fornito dal motore:
`fairmark codes`, `fairmark.codes()`, il tool `fairmark_codes` e le risorse MCP
`fairmark://codes`. Due codici sono nuovi: l'errore `FM-E028` (un codice del catalogo che non
esiste) e l'avvertenza `FM-W018`. Vedi [codici di errore](errors.md#il-catalogo-dei-codici).

### Input hash di un'analisi

Il `base_input` di `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` e
`analysis.tornado` è letto con lo schema del suo metodo prima del calcolo dell'hash, come ogni
altro input. Gli stessi valori scritti come numeri JSON o come stringhe, in entrambi i formati
numerici, danno un solo `meta.input_hash`. L'hash di un'analisi differisce quindi da quello che
la 0.1.0-alpha.1 dava per lo stesso input; i suoi valori no.

### Verificare un risultato salvato

`fairmark verify` rilegge l'input nel formato che il risultato salvato registra in
`meta.number_format`. Un risultato della versione 1 dell'envelope non ne registra alcuno ed è
letto nel formato standard. Un risultato di un'analisi o di `statements.reorganise` salvato con
la 0.1.0-alpha.1 non si verifica con le nuove versioni, perché il suo hash, e per il bilancio la
struttura del suo input, sono cambiati: verificarlo con la release che lo ha prodotto.

## Precisione dei valori attuali e delle potenze

Ogni valore attuale, fattore di sconto, fattore di capitalizzazione, fattore di rendita e valore
futuro è ora un'unica espressione degli input, calcolata in modo esatto e arrotondata una sola
volta ([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). I
metodi che attualizzano o capitalizzano passano per questo a una nuova versione: `tvm.npv`,
`tvm.present_value`, `tvm.xnpv`, `tvm.irr`, `tvm.xirr`, `tvm.mirr`, `tvm.annuity`,
`tvm.future_value`, `tv.limited_horizon`, `tv.compare`, `dcf.fcff`, `dcf.fcfe`,
`ratios.debt_service`, `loans.instalment`, `loans.amortisation_schedule`,
`loans.number_of_instalments`, `rates.convert` e `series.project`.

Una frazione d'anno è un unico razionale esatto della sua convenzione di calcolo dei giorni,
arrotondato una sola volta. Con Actual/Actual (ISDA) a cavallo di più anni, le due frazioni
degli anni parziali e gli anni interi tra di esse sono sommati in modo esatto prima di
quell'unico arrotondamento, invece di essere arrotondati e poi sommati: una frazione d'anno può
variare di un'unità nell'ultima cifra, verso il valore arrotondato correttamente.
`dates.year_fraction` e `dates.schedule` passano alla versione 2 per questo motivo; la
`year_fraction` riportata da `tvm.xnpv` e `series.project` segue, nelle versioni indicate sopra.

- **Ultime cifre.** I risultati possono cambiare nelle ultime cifre decimali, verso il valore
  esatto: su orizzonti lunghi, con tassi negativi, con un tasso vicino alla crescita di una
  rendita, con tempi frazionari e con capitalizzazione continua. Un valore che era esatto resta
  uguale. I casi di riferimento di ogni metodo rientrano nella loro tolleranza.
- **I risultati che rientrano nell'intervallo sono restituiti.** Un risultato all'interno
  dell'intervallo dei decimali è restituito anche quando una potenza o un prodotto intermedio non
  vi rientra, e un valore attuale sotto la precisione dei decimali è 0 con un passaggio di
  explain, anche con capitalizzazione continua, invece di `FM-E008`.
- **Tassi vicini al loro limite.** Un tasso è verificato rispetto al suo dominio sul tasso così
  come fornito ($r > -m$ con $m$ periodi di capitalizzazione all'anno), quindi un tasso appena
  superiore a $-m$ non è più rifiutato con `FM-E003`. L'algoritmo di `tvm.xirr` accetta ogni
  iterata all'interno di quel dominio, quindi può trovare un tasso tra $-m$ e −1. Un tasso
  all'interno del suo dominio che un decimale non può contenere è `FM-E008` sul tasso.
- **Output che possono essere `null`.** `future_value` di `tvm.annuity`, `annual_growth_factor`
  di `rates.convert` (stessa capitalizzazione dai due lati), gli elementi di `discount_factors` di
  `tvm.present_value`, `discount_factor` di un flusso di `tvm.xnpv` e di un periodo di `dcf.fcff`
  e `dcf.fcfe` sono `null` quando il loro valore supera l'intervallo dei decimali, con una voce di
  `diagnostics.not_computed` con il codice di motivo `out_of_range`. Una voce di questo tipo
  riporta anche `inputs_to_change_pointers`, gli input la cui modifica riporta il valore
  nell'intervallo; una voce con un altro codice di motivo non ha questa chiave. Entrambe sono
  modifiche additive della versione 2 dell'envelope.
- **Gli errori indicano il campo da modificare.** Un `FM-E008` di questi metodi ha `reason`
  `range`, un `pointer` sull'input che determina il valore, gli altri input in `pointers`, il
  limite in `expected` e un `fix` (vedi [codici di errore](errors.md)).
- **L'explain** mostra ogni valore attuale come la divisione eseguita, e l'explain di una curva
  di tassi diversi è una catena di crescite cumulate
  ([l'explain di una curva](../concepts/audit-trail.md#lexplain-di-una-curva)).
  `meta.arithmetic` dichiara l'aritmetica usata.

Che cosa modificare: un client che legge uno degli output sopra elencati accetta `null` e legge
la voce di `not_computed`. Un client che salva i risultati di questi metodi per confrontarli in
seguito li salva di nuovo una volta. Un risultato di questi metodi salvato con la 0.1.0-alpha.1
le cui ultime cifre sono cambiate non si verifica con `fairmark verify` rispetto alle nuove
versioni: verificarlo con la release che lo ha prodotto.

## Metodi DCF pronti per la promozione

`dcf.fcff` versione 6, `dcf.fcfe` versione 4 e `dcf.free_cash_flows` versione 4 (SPEC-0001,
emendamento del 2026-12-23, issue #539) correggono ogni rilievo della review e dell'audit di
promozione, perché i tre metodi possano uscire dall'anteprima. Cambia un
solo valore di output; le altre modifiche sono modifiche del contratto, elencate con ciò che un
client cambia. I tre metodi sono diventati disponibili con la issue #548 (decisione del
maintainer del 2026-12-24).

- **Aliquota dello scudo fiscale per periodo (numerica).** In `dcf.free_cash_flows`,
  `periods[].interest_tax_rate` ripete ora l'aliquota t fornita in ogni periodo (l'aliquota
  sull'EBIT, o `interest_tax_rate` con la forma a importi). La versione 3 scriveva 0 in un
  periodo in cui il trattamento `zero` si applica a un EBIT negativo. Lo scudo applicato è
  `interest_tax_shield`, come prima; nessun FCFF o FCFE cambia. Cosa cambiare: leggere lo scudo
  applicato in `interest_tax_shield`, non dall'aliquota.
- **Nessun tasso di attualizzazione: `FM-E027`.** `dcf.fcff` senza `wacc` e `wacc_per_period`,
  e `dcf.fcfe` senza `cost_of_equity` e `cost_of_equity_per_period`, restituiscono `FM-E027` con
  `missing_any_of` (la lista per periodo con il suo tasso terminale quando il valore terminale
  ne usa uno), al posto di `FM-E001` in `/wacc` o `/cost_of_equity`. Cosa cambiare: un client
  che riconosceva `FM-E001` per un tasso mancante riconosce `FM-E027`.
- **Tasso terminale solo quando è usato.** `tv.liquidation`, e `tv.exit_multiple` senza
  `next_flow`, non prendono alcun tasso: attualizzati all'orizzonte N, non richiedono più, e ora
  rifiutano (`FM-E001` in `/terminal_wacc` o `/terminal_cost_of_equity`), un tasso terminale
  accanto ai tassi per periodo, e `terminal.rate`, `terms.terminal_rate_given`,
  `terms.terminal_rate_used` e `terms.terminal_inflation` sono `null`, anche con un solo tasso.
  Attualizzati in N − 0.5 lo spostamento di mezzo periodo usa il tasso terminale, che resta
  obbligatorio. Cosa cambiare: togliere il tasso terminale da un input di questo tipo.
- **Enumerazioni.** `terminal.technique` e `acquisition.solver` sono enumerazioni; il valore
  "grid (exact root)" del risolutore si scrive `grid_exact_root`. `terminal.output` riceve la
  chiave `technique`, l'id del metodo della tecnica. Cosa cambiare: un client che confronta il
  testo del risolutore legge `grid_exact_root`; un client che confronta `terminal.output` con
  l'output del metodo `tv.*` eseguito da solo toglie prima la chiave `technique`.
- **Output `null` spiegati.** `diagnostics.not_computed` riceve una voce per ogni campo `null`
  di `terminal` (`not_applicable`), per un `terminal_value_weight` con denominatore zero
  (`not_defined`) e, in `dcf.free_cash_flows` senza le voci finanziarie, per ogni output del
  FCFE (`missing_input`, con gli oneri finanziari e il net borrowing di ogni periodo).
- **Liste del bridge non fornite.** `non_operating_assets`, `debt_like_items` e
  `non_controlling_interests` non forniti assumono il valore predefinito documentato `[]`,
  elencato in `meta.defaults_applied`; `meta.input_hash` e `value` non cambiano. Lo schema di
  `stages[].projection` non indica più `default`, perché il suo valore predefinito si applica
  solo a uno stage con `flows` o `lines`.
- **Altre liste non fornite.** `other_adjustments` non fornite, nelle voci di uno stage e nei
  periodi di `dcf.free_cash_flows`, e le `other_items` di una posizione finanziaria netta fornita
  senza di esse assumono il valore predefinito documentato `[]`, elencato in
  `meta.defaults_applied` senza avvertenza; `meta.input_hash` e `value` non cambiano. La stessa
  voce per `other_items` compare in `statements.reorganise` per la `position` di un anno
  riclassificato.
- **Avvertenze.** `FM-W021` per uno stage `linear_decline` la cui crescita sale; `FM-W007` anche
  per un valore terminale negativo con qualunque opzione e per un peso del valore terminale
  fuori dall'intervallo da 0 a 1, con il valore terminale e il peso nel messaggio. `FM-W008`
  confronta ancora la crescita perpetua solo con un ultimo stage generato; per i flussi forniti
  l'explain riporta come passo la crescita implicita dell'ultimo periodo fornito.
- **Convalida in un solo passaggio.** Una posizione finanziaria netta fornita a `dcf.fcfe`
  (`FM-E019`) e un base flow fornito con un primo stage `given` (`FM-E025`) sono riportati con
  ogni altro rifiuto dell'input.
- **Overflow localizzato.** Un valore di `dcf.free_cash_flows` oltre l'intervallo dei decimali è
  `FM-E008` in `/periods`, con `expected` e una correzione.

I risultati salvati con le versioni precedenti conservano il proprio `meta.method_version`; si
verificano con la release che li ha prodotti.

## Metodi degli indici pronti per la promozione

`ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`,
`ratios.working_capital` e `ratios.covenants` versione 5, e `ratios.debt_service` versione 6
(SPEC-0007, emendamento del 2026-12-24, issue #552), correggono ogni rilievo della review e
dell'audit di promozione. I risultati di input realistici non cambiano, salvo le ultime cifre del
ROE scomposto e delle somme esatte, e gli indici su un denominatore o numeratore positivo per
natura fornito pari a zero o negativo. La loro promozione è stata una decisione separata: i sei
metodi sono diventati disponibili con la issue #568 (decisione del maintainer del 2026-12-26).

- **Importi positivi per natura (numerica).** Un indice il cui denominatore o numeratore è positivo
  per natura ed è fornito pari a zero o negativo è `null` con una voce `not_defined`, per esempio
  "revenue is negative (-1000)". Novità di queste versioni: i denominatori ricavi, totale attivo,
  capitale investito nella rotazione del capitale investito, D della forma con leva finanziaria (il
  costo del debito), immobilizzazioni, passività correnti, costo del venduto e acquisti, che la
  versione 4 divideva con il loro segno (un DSO di −438 giorni su ricavi di −1000); e i numeratori
  ricavi nella rotazione del capitale investito e nella rotazione dell'attivo e totale attivo
  nell'equity multiplier, che la versione 4 usava con il loro segno (ricavi pari a zero davano una
  rotazione pari a 0). Invariati: capitale proprio, capitale investito nel ROI, oneri finanziari,
  EBITDA in PFN / EBITDA, servizio del debito e debito residuo come denominatori, ed EBIT ed EBITDA
  come numeratori delle coperture degli oneri finanziari. Ogni altro numeratore, una voce di
  bilancio o un importo di reddito, mantiene il suo segno: una voce di bilancio che può
  legittimamente essere nulla (attivo corrente, disponibilità liquide, rimanenze, crediti, debiti,
  debiti finanziari lordi, capitale proprio come numeratore, D in D / capitale proprio, posizione
  finanziaria netta) dà un indice pari a 0, mai un indice non definito. La tabella di SPEC-0007 R15
  elenca ogni indice; ogni campo indica la sua regola nella descrizione dello schema. Cosa cambiare:
  leggere un indice di questo tipo da `diagnostics.not_computed`, non come numero.
- **`roe_leverage.debt_basis_to_equity` (incompatibile).** Il rapporto D / capitale proprio della
  forma con leva finanziaria di `ratios.profitability` era `roe_leverage.debt_to_equity`; ora è
  `roe_leverage.debt_basis_to_equity`, perché D è sulla base di `leverage.debt_basis` e differisce
  da `debt_to_equity` di `ratios.capital_structure`, sempre sui debiti lordi. Cosa cambiare:
  leggere la nuova chiave.
- **Scomposizioni esatte (numerica, ultime cifre).** Il ROE in tre fattori e l'effetto leva, il
  ROE ante imposte e il ROE della forma con leva finanziaria sono calcolati dai valori esatti delle
  loro parti e arrotondati una sola volta: il ROE in tre fattori ora è uguale esattamente a `roe`,
  e la forma con leva finanziaria coincide con esso quando la base del rendimento operativo è
  capitale proprio + D, il risultato ante imposte è EBIT − oneri finanziari e l'utile netto è il
  risultato ante imposte − imposte. Ogni indice è un'unica frazione esatta arrotondata una sola
  volta, come la dà la divisione di un decimale; un indice in giorni n × giorni / d non va più in
  overflow quando n × giorni lo farebbe e l'indice rientra nell'intervallo. Medie, margini,
  posizione finanziaria netta e ciclo di conversione della cassa sono calcolati in modo esatto e
  arrotondati una sola volta; il valore attuale dei CFADS è la somma esatta dei valori attuali dei
  periodi mostrati e l'headroom di un covenant la differenza esatta tra la soglia e il valore
  verificato mostrato, ciascuno arrotondato una sola volta
  ([la regola dei totali](#la-regola-dei-totali)): 10000000000 / 3 almeno 3333333333 ha
  l'headroom 0.3333333333333333333, il valore verificato mostrato
  3333333333.3333333333333333333 meno la soglia, non 0.333… a 28 cifre decimali. La loro
  ultima cifra può differire dalla versione 4. Un passaggio scrive un operando il cui valore non
  è esatto (una media di 10^-28 e 0 mostrata come 0) come la sua espressione con gli importi
  sostituiti, tra parentesi, così che ricalcolare il passaggio ne dia il valore, e un operando
  negativo dopo un operatore tra parentesi (`100 − (-1)`).
- **Un indice oltre l'intervallo dei decimali.** Nei cinque gruppi di indici, un indice oltre
  l'intervallo dei decimali è `null` con una voce `out_of_range` il cui
  `inputs_to_change_pointers` elenca i suoi input, e gli altri indici sono restituiti (come in
  `ratios.debt_service` dalla versione 5); un margine o una somma oltre l'intervallo è `FM-E008`
  con i suoi campi. La versione 4 rifiutava l'intero input con un `FM-E008` che non indicava
  alcun campo. Un indice costruito su un indice oltre l'intervallo è calcolato dal suo valore
  esatto ed è `null` solo quando supera l'intervallo esso stesso. L'`FM-E008` della posizione
  finanziaria netta la nomina e indica i suoi debiti finanziari lordi, disponibilità liquide e
  altre voci. Cosa cambiare: leggere la voce al posto dell'errore.
- **Covenant: ogni output null elencato.** `value`, `headroom` e `headroom_relative`, e
  `value_unrounded` con `rounding`, sono elencati in `diagnostics.not_computed` ogni volta che
  sono `null`: `not_defined` con il motivo del denominatore per un covenant deciso da
  `if_denominator_not_positive`, `out_of_range` con gli importi (e la soglia per l'headroom, e
  per ogni output quando è l'headroom a superare l'intervallo) per un covenant non verificato
  con `overflow`. Un headroom relativo oltre l'intervallo è `out_of_range`, non più
  `not_defined`. Un covenant il cui valore verificato, arrotondato come stabilisce il contratto,
  non è rappresentabile esattamente nel tipo decimale (da 28 a 29 cifre significative) non è
  verificato con il nuovo `not_tested_code` `not_representable` (la versione 4 usava
  `overflow`), con questo motivo, anche quando il valore rientra nell'intervallo
  (6990003850776256989461337740.94 richiede 30 cifre): i suoi `value`, `headroom` e
  `headroom_relative` sono elencati con il nuovo codice di motivo `not_representable`, senza
  input da modificare, e il suo `value_unrounded`, che rientra nell'intervallo, è restituito (la
  versione 4 lo restituiva `null`). Un valore arrotondato che il tipo contiene con meno cifre
  decimali, come −8697957 × 10^21 a 6 cifre, è verificato. `overflow` e `out_of_range` indicano
  ora solo un valore oltre l'intervallo. Cosa cambiare: un client che riconosceva `overflow` o
  `out_of_range` per un valore arrotondato riconosce `not_representable`.
- **Messaggi.** `FM-E027` termina con "the inputs given compute no output" quando l'input
  fornisce importi, e con "the method choices alone compute nothing" altrimenti (anche in
  `dcf.fcff` e `dcf.fcfe`); un `debt_schedule.periods` vuoto è ancora `FM-E002`, con un messaggio
  che nomina i periodi; un arrotondamento di un covenant con troppe cifre decimali ha una
  correzione indicata (fix); `FM-W014` dice, quando l'LLCR non è definito, che l'ipotesi non
  cambia alcun numero.
- **Descrizioni.** Le descrizioni degli schemi non nominano versioni, indicano la regola di segno
  di ogni importo, dicono "non calcolato" per un piano di rimborso o un blocco `leverage` assenti,
  dicono quando un input è rifiutato in mancanza dello stato patrimoniale di
  apertura e usano un solo termine, la data di valutazione (l'inizio del primo periodo), per
  `pv_cfads`, `reserve_balance` e `debt_outstanding`.

I risultati salvati con le versioni precedenti conservano il proprio `meta.method_version`; si
verificano con la release che li ha prodotti.

## Metodi del piano dei periodi e delle serie disponibili

`dates.schedule` versione 2 e `series.project` versione 4 sono diventati disponibili con la issue
#600 (decisione del maintainer del 2026-12-29), dopo la verifica numerica del 2026-12-29 e la
revisione del codice della pull request #601. Nessun risultato, input o output cambia: il giro di
revisione cambia solo i testi dei report di errore e aggiunge un passaggio all'explain di
`series.project` con `period_1`. Un'analisi che li valuta non riporta più `FM-W016`.

## La regola dei totali

`dcf.fcff` versione 7, `dcf.fcfe` e `dcf.free_cash_flows` versione 5 (numerica, ultime cifre;
SPEC-0001 Decisioni da 33 a 35, decisione del maintainer del 2026-12-25). Un totale che
l'explain mostra riga per riga è la somma esatta dei valori mostrati nelle sue righe,
arrotondata una sola volta. La regola copre esattamente questi totali: in `dcf.fcff` la
posizione finanziaria netta, che condivide la somma esatta dei metodi degli indici; nei tre
metodi il valore attuale dei flussi espliciti, il value of operations (o il valore attuale dei
FCFE espliciti e del valore terminale), il totale delle attività non operative, l'enterprise
value, i totali dei debt-like items e delle partecipazioni di minoranza, l'equity value e, in
ogni periodo di una costruzione dei flussi, l'EBIT dopo le imposte, le rettifiche, il FCFF, gli
interessi dopo le imposte e il FCFE (SPEC-0001 R56); e i totali dei
[metodi degli indici](#metodi-degli-indici-pronti-per-la-promozione) (SPEC-0007: i margini, la
somma di capitale proprio e passività non correnti, la posizione finanziaria netta, il valore
attuale dei CFADS e l'headroom di un covenant). La regola è stata estesa a ogni metodo dalla
[modifica successiva](#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta).

- **Valori.** Chi somma in modo esatto le righe mostrate e arrotonda una sola volta ottiene le
  stesse cifre. Un valore cambia solo dove le versioni precedenti arrotondavano una somma
  parziale: importi che insieme vanno oltre le cifre significative del tipo decimale, da 28 a
  29. Per esempio debiti finanziari lordi 10^19, disponibilità liquide 0 e due altre voci di
  −0.0000000004 danno una posizione finanziaria netta di 9999999999999999999.999999999, dove la
  versione 6 dava 10000000000000000000; un equity value di 100 −
  0.0000000000000000000000110166 − 47.1460073663 è 52.853992633699999999999988983, dove il
  bridge che arrotondava dopo ogni sottrazione dava 52.85399263369999999999998898. Una somma
  parziale oltre l'intervallo dei decimali non produce più `FM-E008` quando il totale vi
  rientra. Nessun input realistico e nessun caso di riferimento cambia; i contratti sono
  invariati.
- **Explain.** Il totale delle attività non operative, quando ne è fornita almeno una, è un
  passaggio a sé, "Non-operating assets, total", in `dcf.fcff` e `dcf.fcfe`. In `dcf.fcfe` versione
  5 un nuovo passaggio, "Present value of the explicit FCFE and the terminal value, plus
  non-operating assets", precede la sottrazione dei debt-like items e delle partecipazioni di
  minoranza, e il passaggio "Equity value" scrive quel valore lordo − i debt-like items − le
  partecipazioni di minoranza.
- **Cosa cambiare.** Niente; un risultato di una versione precedente si verifica con la release
  che lo ha prodotto.

## Ogni valore mostrato esatto e arrotondato una sola volta

Issue #561, decisioni del maintainer del 2026-12-25 e del 2026-12-26 (numerica, ultime cifre;
emendamenti del 2026-12-26 a SPEC-0001, SPEC-0002, SPEC-0003, SPEC-0005, SPEC-0006, SPEC-0009 e
SPEC-0010). La [regola dei totali](#la-regola-dei-totali) vale ora per ogni metodo, con una
seconda regola accanto: una formula chiusa è calcolata in modo esatto dai valori che il suo
passaggio scrive e arrotondata una sola volta. Un passaggio di una sola operazione era già
arrotondato una sola volta; un passaggio di più operazioni, come CF_{N+1} / (r − g) o
(1 + r) / (1 + i) − 1, nelle versioni precedenti arrotondava ogni operazione. Ricalcolare
qualsiasi passaggio da ciò che scrive ne dà ora il valore.

| Metodo | Versione | Che cosa è ora esatto |
| --- | --- | --- |
| `tv.gordon`, `tv.value_driver`, `tv.normalised_income` | 3 | il flusso a N + 1 e il valore terminale, senza arrotondare prima r − g o i − g |
| `tv.h_model` | 3 | il valore a crescita stabile e il valore della crescita aggiuntiva; la loro somma con la regola dei totali |
| `tv.liquidation` | 3 | i totali delle righe e il valore netto di liquidazione, con la regola dei totali |
| `tv.compare` | 5 | esegue le tecniche qui sopra |
| `dcf.fcff`, `dcf.fcfe` | 9, 7 | il valore terminale della tecnica annidata, la crescita di un periodo `linear_decline`, un flusso fatto crescere dal precedente, la crescita implicita dell'ultimo periodo fornito, il flusso a t = 0 di un'acquisizione |
| `tvm.perpetuity` | 3 | P / (r − g) e PV × (1 + r) |
| `rates.real_nominal` | 3 | (1 + r) / (1 + i) − 1 e (1 + r) × (1 + i) − 1 |
| `rates.convert` | 4 | il tasso equivalente di una coppia senza rapporto intero, dal tasso fornito, mai dalla crescita su un anno arrotondata |
| `series.project` | 4 | il valore di ogni periodo, la crescita dichiarata di una regola lineare, una crescita convertita e la crescita annua effettiva |
| `loans.instalment` | 5 | il totale pagato n × A + B; il tasso periodico della forma (a), dal tasso fornito |
| `loans.number_of_instalments` | 4 | il numero esatto di periodi e la rata finale; il tasso periodico della forma (a), dal tasso fornito |
| `loans.amortisation_schedule` | 5 | ogni debito residuo, P meno le quote capitale fin lì; i totali e il conguaglio finale; il tasso periodico della forma (a), dal tasso fornito |
| `coc.cost_of_equity` | 3 | il costo del capitale proprio, una sola somma esatta |
| `coc.beta_relever`, `coc.beta_peers` | 3 | il fattore di leva, i beta levered e unlevered, la mediana e la somma dei beta |
| `statements.reorganise` | 6 | ogni aggregato e subtotale; ciò che resta di una fonte dopo le rettifiche; ogni relazione e identità verificata su valori esatti, le somme esatte degli importi forniti |

- **Valori, ultima cifra.** La maggior parte dei valori cambia solo nell'ultima cifra, dove le
  versioni precedenti arrotondavano dentro una formula o una somma parziale. Per esempio un valore
  terminale di Gordon con un flusso di 69772.755671500000000000000007, un tasso di 9 e una
  crescita di 10^-28 è 7752.5284079444444444444444461, dove la versione 2 dava
  7752.528407944444444444444446; una crescita mensile di 0.198 ha la crescita annua effettiva
  7.7394040104568885961612677274, dove la versione 3 dava 7.739404010456888596161267727. Un
  risultato parziale oltre l'intervallo dei decimali non solleva più `FM-E008` quando il valore vi
  rientra. `coc.cost_of_debt`, `coc.wacc`, `tv.exit_multiple`, `tv.limited_horizon` e
  `dcf.free_cash_flows` non cambiano. Un caso golden fissa una versione e cambia
  con essa; nessun valore atteso cambia. I contratti sono invariati, salvo due campi di output
  aggiunti a `statements.reorganise`. I finanziamenti e i prospetti
  cambiano di più, come segue.
- **`loans.number_of_instalments`: la rata finale e il numero delle rate.** La versione 3
  arrotondava ogni importo dovuto della ricorrenza del debito residuo; la versione 4 li tiene in
  modo esatto. La rata finale può differire da circa la ventesima cifra significativa (48310.1 al
  tasso 0.001739192908556241331787973 rimborsato con 212.2480531: 2.6896843895113554987789211189,
  dove la versione 3 dava 2.6896843895113554987789155555; 2.6896843895113554987789218262 da
  quando il primo importo dovuto P (1 + i) è tenuto in modo esatto, decisione del 2026-12-28).
  Può cambiare il numero stesso delle rate: 20.000 al 5% per periodo rimborsati con rate di
  1000.0000235424873127452507414 richiedono 360 rate, l'ultima di 1000.0000235424873127106412629,
  dove la versione 3 ne dava 361, l'ultima di circa 10^-15. `FM-E021` è deciso sulla condizione
  esatta della ricorrenza del debito residuo, A × (1 + i) > i × b_1 con b_1 il primo importo dovuto
  (A > i × P / (1 + i) con rata anticipata): una rata che la soddisfa è accettata anche quando gli
  interessi mostrati si arrotondano alla rata, dove la versione 3 la rifiutava (1000 allo 0.05 con
  rata anticipata rimborsati con rate di 47.61904761904761904761904762: 1355 rate).
- **`loans.number_of_instalments`: nessuna tolleranza, l'intervallo del numero delle rate, un
  conguaglio finale (decisioni del 2026-12-28).** La versione 4 decide il numero delle rate sui
  valori esatti senza tolleranza: la versione 3 prendeva un n* entro 10^-20 da un numero intero
  come quel numero e accettava un importo dovuto superiore alla rata fino a 10^-20 del
  capitale, il che con un tasso negativo e una rata minuscola fermava la ricerca troppo presto
  (1000 al −5% rimborsati con rate di 10^-28: 898 rate, l'ultima di 9,9 × 10^-18, ora 1334 con
  `FM-W022`). La rata è nota a meno di un'unità della sua ultima cifra decimale diversa da zero e un
  tasso convertito a meno degli arrotondamenti della sua conversione; quando il numero frazionario
  di rate di quell'insieme contiene un solo numero intero, quel numero è il risultato e la rata
  finale è l'importo dovuto esatto in quel punto, superiore o inferiore alla rata (1016 al 5%
  rimborsati con rate di 131.57: 10 rate, l'ultima di 131.65361990372115234375). Una rata di
  `loans.instalment` arrotondata in qualsiasi modo alla cifra delle unità o a una cifra decimale
  restituisce il suo numero di rate, oppure il risultato riporta la nuova avvertenza `FM-W022`,
  che significa che il numero delle rate dipende dall'ultima cifra della rata; il risultato vale
  allora per la rata così come fornita. Una rata arrotondata alle decine, alle centinaia o alle
  migliaia è l'importo esatto che indica (decisione del 2026-12-29): il risultato è il piano
  esatto per quell'importo, la cui ultima rata è più breve o porta il conguaglio finale (424.002
  allo 0,717% rimborsati con rate di 20.900: 23 rate, l'ultima di
  40.147121276861403264287323931). Un risultato può avere una rata in meno di quanto dava la
  versione 3 (150.000 al tasso 0.0034469485218691528261124614 rimborsati con rate di
  517.04227828037353247786336849: 9990, erano 9991). Gli zeri finali della rata non cambiano
  nulla: la sua incertezza è un'unità della sua ultima cifra decimale diversa da zero, le unità
  per un numero intero, i cui zeri prima della virgola sono significativi, più mezza unità quando
  le sue cifre riempiono un decimale. L'intervallo decide prima del limite di 10000 rate: 150.000
  allo 0,01% rimborsati con rate di 23,730341 richiedono 10000 rate con il conguaglio finale, e
  `FM-E001` si applica solo quando l'intervallo non decide (rate di 23,73).
- **Un tasso convertito dal tasso fornito (difetto D-R dell'audit finale, decisione D34 di
  SPEC-0015).** Per una coppia di capitalizzazioni la cui frequenza di origine non è un multiplo
  intero di quella di destinazione, `rates.convert` versione 3 prendeva la radice o il logaritmo
  della crescita su un anno arrotondata a 28 decimali, e la forma (a) dei metodi `loans.*`
  divideva quel tasso nominale per il numero di rate all'anno. Quando la crescita è minuscola il
  suo arrotondamento è lontano dalla crescita esatta: −64,5 a capitalizzazione continua
  convertito in mensile dava −11.944300933996646653291079084, il tasso esatto è
  −11.944428975197601046887750884, e ogni tasso continuo da −64,2 a −64,5 dava lo stesso tasso
  mensile. Il tasso è ora calcolato dal tasso fornito e arrotondato una sola volta:
  $m' ((1 + r/m)^{m/m'} - 1)$, $m' (e^{r/m'} - 1)$ o $m \ln(1 + r/m)$, e il tasso per periodo di
  pagamento di `loans.*` e di `series.project` senza il fattore $m'$. 1000 al −64,5 a
  capitalizzazione continua con rate mensili hanno il tasso periodico
  −0.9953690812664667539073125737, dove la versione 3 di `loans.number_of_instalments` dava
  −0.9953584111663872211075899237. I tassi ordinari variano al massimo nell'ultima cifra, dove
  il tasso nominale diviso per il numero di rate all'anno era arrotondato due volte. La crescita
  su un anno è ancora mostrata e ancora rifiutata quando è 0 come decimale o oltre l'intervallo.
  Nessun caso golden cambia. La release 0.1.0-alpha.2 ha lo stesso difetto.
- **`loans.amortisation_schedule`: i debiti residui, il conguaglio finale e l'intervallo.** Ogni
  debito residuo di fine periodo è il capitale meno le quote capitale fino a quel periodo, tenuto
  in modo esatto e arrotondato una sola volta; la versione 4 arrotondava ogni debito residuo dal
  precedente. Le quote capitale sommano al capitale entro il margine di SPEC-0009 AC14, non
  sempre esattamente: su 512 piani con seme fisso la loro somma esatta differisce dal capitale in
  118, al più di 2.2 × 10^-27 del capitale (versione 4: in 246). Il conguaglio finale cambia dove
  (1 + i)^n è grande: per 150.000 al 5% per periodo su 1.200 periodi è circa −11, dove la
  versione 4 dava 397. I totali sono somme esatte arrotondate una sola volta, quindi un piano al
  limite superiore dell'intervallo dei decimali che la versione 4 restituiva, perché sommava le
  righe una alla volta arrotondando ogni volta, può ora essere `FM-E008`: un capitale di
  50080293103587675113970109883 allo 0.01% per periodo su 10.000 periodi. Il conguaglio finale
  di un piano a quota capitale costante è ora la sua definizione, l'ultima rata meno il balloon
  meno la rata ordinaria del periodo, un'unica somma esatta arrotondata una sola volta; differisce
  dal valore precedente quando l'ultima rata è arrotondata (999999999999999999999999999.7 al tasso
  0.0123456789 su 2 periodi: 0.0019, era 0).
- **`statements.reorganise`: ogni verifica su valori esatti.** Ogni lato di una relazione,
  dell'identità tra i fondi investiti e le fonti e di ogni altra verifica è la somma esatta degli
  importi forniti. Un bilancio coerente non è mai rifiutato: la versione 5 falliva con `FM-E012`,
  o lo rifiutava con `FM-E026`, quando i suoi importi richiedevano insieme più di 28 cifre. Un
  bilancio i cui lati differiscono è sempre rifiutato con `FM-E026`: la versione 5 accettava una
  differenza inferiore all'ultima cifra che una somma di 29 cifre contiene (per esempio 0.02 su
  totali di 2 × 10^27). Il rifiuto mostra ciascun lato e la differenza in modo esatto, con ogni
  cifra, mai 0, anche quando un lato è oltre l'intervallo di un decimale, nella forma civilistica
  e in quella riclassificata; `FM-E008` è restituito solo per un bilancio coerente con un importo
  che non può essere mostrato. Gli importi mostrati seguono la regola dei totali. Un totale delle
  fonti fornito nella forma riclassificata è mostrato come il totale dei fondi investiti, a cui è
  uguale sui valori esatti. Si aggiungono due campi,
  `income_statement.rounding_difference` e `balance_sheet.sources.rounding_difference`, la
  differenza da arrotondamento: sempre presenti, 0 per ogni bilancio le cui somme un decimale
  contiene in modo esatto, e altrimenti l'importo che rende l'utile netto mostrato uguale alla
  voce 21 e total sources mostrato uguale a total funds invested mostrato, fino all'ultima
  cifra, come fa la prassi italiana con le differenze da arrotondamento dei bilanci in unità di
  euro ([Accuratezza](../methods/statements-reorganise.md#accuratezza)). Un client che legge il
  risultato con un elenco chiuso di campi deve ammetterli.
- **Errori: valori arrotondati alla lettura.** Un errore il cui report indica un campo
  arrotondato alla lettura dell'input (avvertenza `FM-W001` in un risultato) termina il suo
  messaggio con `; warning FM-W001: ` e il testo di quell'avvertenza, il valore dato e il valore
  usato; un errore che non indica alcun campo lo dice di ogni campo arrotondato. Vale per ogni
  metodo; il report non ha nuovi campi.
- **Chiamanti Rust (incompatibile).** Per i chiamanti Rust di `fairmark-core`: i campi `left`,
  `right` e `difference` di `error::Reconciliation` (i dettagli di `FM-E026`) sono `String`, il
  testo decimale esatto di ciascun importo, dove erano `Decimal`; vanno interpretati per usarli
  in un calcolo, e possono avere più cifre di quante un `Decimal` ne contenga. `error::Details`
  ha un nuovo campo pubblico, `note`: va costruito con `..Default::default()`. Il report JSON di
  un errore non cambia forma.
- **`series.project`: il campo di una crescita oltre l'intervallo.** Con `annual_compound` e
  periodi che dividono l'anno, una crescita indicata g il cui 1 + g supera l'intervallo dei
  decimali è `FM-E008` alla crescita indicata, con `/growth_basis` e `/timeline` in `pointers`;
  la versione 3 la segnalava su `/rate`, un campo di `rates.convert`.
- **Explain.** Ogni metodo nomina le sue formule chiuse e i suoi totali in
  `explain.conventions`, con l'arrotondamento della frazione esatta. `series.project` sostituisce
  la convenzione "values: computed with 28 to 29 significant digits, not rounded" con quella
  riga. Nei metodi di questa sezione un valore negativo scritto dopo un operatore è scritto tra
  parentesi, per esempio `100 / (0.09 − (-0.02))`.
- **Che cosa modificare.** Nulla; un risultato di una versione precedente si verifica con la
  release che lo ha prodotto. `tvm.npv`, `tvm.xnpv`, `tvm.present_value` e gli indicatori di
  capital budgeting seguono la regola dei totali con le loro versioni
  ([sotto](#tvmnpv-versione-5-e-tvmxnpv-versione-4)).

## Il rapporto fornito e un solo nome per algoritmo

`coc.wacc` versione 3, `tvm.irr` versione 6 e `tvm.xirr` versione 5 (SPEC-0003 e SPEC-0002,
emendamenti del 2026-12-24, issue #553) correggono due output di metodi disponibili. Gli input
non cambiano.

- **`coc.wacc`: il rapporto che fornisci è il rapporto che rileggi (numerico).** Con
  `debt_to_equity` fornito, l'output `debt_to_equity` è quel valore, invariato; la versione 2 lo
  ricalcolava dai pesi arrotondati, quindi 0.7 poteva risultare 0.6999999999999999999999999999.
  Con `debt_weight` w fornito è w / (1 − w) arrotondato una sola volta, come prima. Il WACC è
  calcolato in modo esatto dagli input e arrotondato una sola volta: con il D/E,
  (ke + D/E × kd × (1 − t)) / (1 + D/E). La versione 2 sommava i prodotti di pesi arrotondati,
  quindi l'ultima cifra poteva differire di un'unità: ke 0.1, kd 0.05, t 0.24 e D/E 0.7 danno
  0.0744705882352941176470588235, dove la versione 2 dava ...236. `equity_weight`, `debt_weight`
  e `after_tax_cost_of_debt` mantengono i loro valori; in `explain` cambiano il passaggio
  "Debt-to-equity ratio" (fornito) o "Implied debt-to-equity ratio" (dal peso del debito) e il
  passaggio del WACC, scritto sostituendo gli input, con la convenzione di arrotondamento. Cosa
  cambiare: nulla; un client che arrotondava `debt_to_equity` per confrontarlo con il rapporto
  fornito può confrontarlo direttamente. I risultati salvati con la versione 2 il cui
  `debt_to_equity` o `wacc` cambia non superano `fairmark verify` con la versione 3. Un D/E
  pari al massimo decimale, che la versione 2 rifiutava con `FM-E008` (1 + D/E andava in
  overflow), è rifiutato con `FM-E001` come ogni D/E il cui peso del capitale proprio si
  arrotonda a zero.
- **`tvm.irr` e `tvm.xirr`: l'algoritmo ha lo stesso nome ovunque.** `solver` è un elenco
  chiuso di valori, `newton`, `bisection` e `grid_exact_root`, il tipo che `acquisition.solver`
  di `dcf.fcff` e `dcf.fcfe` usa già, pubblicato nello schema di output; le versioni 5 e 4
  scrivevano il testo libero "grid (exact root)" per una radice che cade esattamente su un punto
  della griglia. Il passaggio "Internal rate of return" scrive lo stesso valore. Nessun numero
  cambia. Cosa cambiare: un client che confronta il testo dell'algoritmo legge
  `grid_exact_root`; `newton` e `bisection` non cambiano. Anche il passaggio del TIR di
  un'acquisizione in `dcf.fcff` e `dcf.fcfe` scrive `grid_exact_root`. Un risultato salvato con
  la versione 5 di `tvm.irr` o la versione 4 di `tvm.xirr` il cui `solver` riporta
  "grid (exact root)" non supera `fairmark verify` con la nuova versione: verificalo con la
  release che lo ha prodotto.
- **Analisi.** `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` e
  `analysis.tornado` mantengono le loro versioni; quando valutano uno di questi metodi, la
  convenzione "inner method ... version ..." indica la nuova versione.

## `loans.amortisation_schedule` versione 4

La versione 4 aggiunge `rounding.applies_to` ([metodologia](../methods/loans-amortisation-schedule.md)):
`every_amount` arrotonda anche la quota interessi di ogni periodo; `constant_amount`, il default
quando `rounding` è fornito, mantiene i valori della versione 3, salvo la modifica numerica qui
sotto.

- **Rifiuto di un arrotondamento troppo grossolano per il finanziamento.** Con `rounding`,
  anche senza `applies_to`, un piano la cui quota capitale è pari a zero o negativa in un
  periodo successivo al preammortamento e precedente l'ultimo è rifiutato con `FM-E023`, che
  indica il periodo. La versione 3 restituiva un piano di questo tipo, lasciando l'intero
  capitale all'ultima rata (oppure, quando il debito residuo cresceva oltre l'intervallo dei
  decimali, `FM-E008` su `/rounding`). Ogni altro input dà lo stesso `value`, salvo la modifica numerica qui
  sotto.
- **Hash dell'input.** Quando `rounding` è fornito senza `applies_to`, il default
  `constant_amount` è scritto nell'input coperto da `meta.input_hash` e riportato in
  `meta.defaults_applied`: l'hash differisce da quello della versione 3, il `value` no.
  Cambiano anche `meta.method_version` e la convenzione di arrotondamento in
  `explain.conventions`.
- **Chiamanti Rust.** Il tipo di `AmortisationScheduleInput.rounding` è ora
  `ScheduleRounding`, con il campo `applies_to`; `loans.instalment` mantiene `Rounding`.

Che cosa modificare: un client che si basava su un piano di questo tipo arrotonda a più
decimali o usa meno rate. Un risultato salvato con la versione 3 che fornisce `rounding` non
supera `fairmark verify` con la versione 4, perché il suo hash è cambiato: va verificato con la
release che lo ha prodotto.

## Rate esatte: `loans.instalment` versione 4

La rata costante (`loans.instalment` e il piano alla francese) è un unico razionale esatto,
$(P (1 + i)^n - B)\,i / ((1 + i)^n - 1)$, arrotondato una sola volta; la versione 3 divideva il
capitale finanziato per il fattore di rendita arrotondato. Una rata arrotondata, o una quota
capitale arrotondata di un piano all'italiana ($(P - B) / (n - g)$), è quel valore esatto
arrotondato una sola volta ai decimali scelti, non più un decimale a 28 cifre arrotondato una
seconda volta. Una rata non arrotondata può variare nella sua ultima cifra; una arrotondata di
un'unità dell'ultima cifra scelta quando il suo valore esatto è vicino a una metà:
1,0099999999999999999999999999 in 2 rate a tasso zero, arrotondata half up al centesimo, dà
0,50, dove la versione 3 dava 0,51. `loans.instalment` passa alla versione 4 per questo motivo;
`loans.amortisation_schedule` versione 4 lo comprende. Che cosa modificare: nulla; i risultati
salvati con la versione 3 che cambiano non superano `fairmark verify`.

## Regimi dei finanziamenti, contrattuale e analitico

`loans.instalment` versione 6, `loans.amortisation_schedule` versione 6 e
`loans.number_of_instalments` versione 5 ricevono un campo obbligatorio `regime`, senza valore
predefinito (SPEC-0009, emendamento B). `contractual` (regime contrattuale) arrotonda ogni
importo ai `decimal_places` e con il `mode` di `rounding`, come fa il contratto; `analytical`
(regime analitico) rifiuta `rounding` e arrotonda ogni importo, half even, a un'unica scala di s
decimali derivata dal finanziamento ([metodologia](../methods/loans-instalment.md#regimi)). Un
input senza `regime` è rifiutato con `FM-E001` su `/regime`, il cui `fix` indica entrambi i
valori: nulla cambia in modo silenzioso, ma ogni client, notebook e chiamata di strumento
aggiunge il campo.

- **Corrispondenza degli input precedenti.** Un input che indicava `rounding` diventa
  `contractual`, con lo stesso `rounding`; nel piano `rounding.applies_to` è ora obbligatorio,
  quindi va scritto `constant_amount` dove la versione precedente applicava il valore
  predefinito. I valori sono identici. Un input senza `rounding` diventa `analytical`, e i suoi
  valori cambiano: ogni importo è arrotondato a s decimali, con s = max(0, 28 − q) e q il numero
  di cifre della parte intera di X = n × P × max(1 + max(i, 0), |w|), w = i / (1 + i), innalzato
  ai decimali del capitale, del balloon e della rata quando ne hanno di più. Un finanziamento
  lungo ha meno decimali di quelli che la versione precedente dava ai suoi valori più piccoli:
  150000 allo 0,5% su 360 periodi ha s = 20 e la rata 899,32578772912859188719. Le identità di
  riga, la somma delle quote capitale e i totali diventano esatti; il conguaglio finale diventa
  un multiplo di un'unità della scala e può essere maggiore di prima nei finanziamenti lunghi a
  tassi elevati.
- **Contrattuale senza `rounding`, analitico con `rounding`.** Entrambi sono rifiutati con
  `FM-E001`: il primo su `/rounding`, che il regime contrattuale richiede, il secondo su
  `/rounding`, con `/regime`, perché il regime analitico fissa la propria scala.
- **Rate anticipate nel piano.** `timing: due`, prima rifiutato con `FM-E001`, è accettato: la
  rata k cade al tempo k − 1, la prima riga di ammortamento non paga interessi, una riga di soli
  interessi (preammortamento, bullet) paga w × D in anticipo, e la riga di scadenza di un
  finanziamento con balloon o bullet è il periodo n + 1 al tempo n
  ([metodologia](../methods/loans-amortisation-schedule.md#rate-anticipate)).
- **Tassi negativi.** Un tasso periodico negativo aggiunge l'avvertenza `FM-W024` nei tre
  metodi, anche sugli input che le versioni precedenti restituivano senza avvertenze.
- **Risultato.** L'output acquisisce `regime` e `scale`: i decimali di ogni importo, d in regime
  `contractual` e s in regime `analytical`; nel piano `scale` è `null` con `constant_amount`, le
  cui quote interessi non sono arrotondate. `meta.method_version`, le convenzioni e
  `meta.input_hash` cambiano, perché l'input acquisisce `regime`.

### Il numero delle rate di `loans.number_of_instalments` versione 5

La versione 5 riceve `regime` e, in regime `contractual`, il `rounding` della rata
(`decimal_places` e `mode`); una `instalment` con più decimali di `decimal_places` è rifiutata
con `FM-E001` su `/instalment`. Restituisce sempre il numero matematico N0, il primo k il cui
importo dovuto non supera la rata, e l'importo esatto dovuto in quel momento, al massimo pari
alla rata ([metodologia](../methods/loans-number-of-instalments.md)). Tre conseguenze:

- **Il numero delle rate può crescere di uno, con `FM-W025`.** Quando la versione 4 restituiva n
  rate e una rata finale b_n superiore alla rata (il conguaglio finale), la versione 5
  restituisce n + 1, una rata finale di (b_n − A) × (1 + i) (con rate anticipate, b_n − A), e
  `FM-W025`, che indica che con il conguaglio finale il contratto ha n rate, l'ultima di b_n. È
  il caso di ogni rata di `loans.instalment` arrotondata per difetto: 1000 al 10% su 3 periodi
  ha la rata 402,11 arrotondata half up al centesimo, e la versione 5 restituisce 4 rate,
  l'ultima di 0,01749, con `FM-W025`. Un client che legge `number_of_instalments` come il numero
  dei pagamenti del contratto legge `FM-W025`, oppure usa `loans.amortisation_schedule`.
- **`FM-W022` con l'incertezza della dichiarazione.** L'avvertenza conserva la sua condizione,
  l'intervallo della rata non determina il numero delle rate, con e_A = 10^−d / 2 in regime
  `contractual` e 10^−s / 2 in regime `analytical`. La versione 4 ricavava e_A dall'ultima cifra
  scritta (131,50 aveva e_A = 0,1); la versione 5 la ricava dalla dichiarazione (0,005 con 2
  decimali), quindi alcuni finanziamenti acquisiscono l'avvertenza e altri la perdono.
- **Il limite di 10000 rate si applica a N0.** Un finanziamento a cui la versione 4 rispondeva
  con 10000 rate e un conguaglio finale ha N0 = 10001 ed è rifiutato con `FM-E001` su
  `/instalment`: 150000 allo 0,01% rimborsati con rate di 23,730341, il cui messaggio indica le
  10000 rate della lettura contrattuale, l'ultima di 23,732051547395352725505443541.

Una rata finale al di sotto della precisione di un decimale è 0, con un passo di explain, come
nella versione 4 (1000 al −5% rimborsati con rate di 10^−28: 1334 rate in entrambe le versioni);
la rata finale è arrotondata una sola volta a un decimale, non alla griglia.

Cosa cambiare: aggiungere `regime` a ogni input dei tre metodi (e `applies_to` al `rounding` del
piano), aggiungere `rounding` agli input contrattuali del numero delle rate e leggere `FM-W024`
e `FM-W025`. I risultati salvati con le versioni precedenti non superano `fairmark verify` con
le nuove: vanno verificati con la release che li ha prodotti.

## `statements.reorganise` versione 3

È l'unica modifica incompatibile della finestra. Ogni punto seguente indica cosa un client deve
cambiare. La [pagina di metodologia](../methods/statements-reorganise.md) descrive la versione 3
per intero.

### Esercizi: datati, in qualsiasi ordine

- Con più di un esercizio, ogni esercizio indica la sua `date` (la data di chiusura, ISO 8601).
  Un esercizio senza data è `FM-E001` `missing` a `/years/<i>/date`. Un solo esercizio può
  ometterla.
- Gli esercizi possono essere forniti in qualsiasi ordine, per esempio dal più recente come li
  espone un bilancio depositato. Il motore li ordina per data; due esercizi con la stessa data
  sono `FM-E001` `conflict`. Gli esercizi consecutivi in ordine di data devono comunque distare
  un esercizio.
- `value.years` è in ordine cronologico. Ogni esercizio riporta il nuovo campo `input_pointer`,
  la sua posizione nell'input (`/years/<i>`). I pointer nell'input mantengono le posizioni
  fornite; i pointer nel risultato (`/value/years/<k>`) usano le posizioni cronologiche.
- Una riga di `explain.conventions` elenca le date in ordine con le loro posizioni nell'input.

Cosa cambiare: aggiungere `date` a ogni esercizio di un input con più esercizi. Leggere gli
esercizi del risultato in ordine, oppure abbinarli per `date` o `input_pointer`, non per la
posizione fornita.

### Rettifiche: una voce piatta per rettifica ed esercizio

La versione 2 indicava ogni rettifica una volta, con `amounts`, un elenco allineato per posizione
con `years`, `null` dove non si applicava. La versione 3 indica una voce per rettifica ed
esercizio, identificata dalla `date` dell'esercizio:

```json
"adjustments": [
  {"kind": "operating_cash", "date": "2024-12-31", "label": "Till cash",
   "reason": "Cash needed to run the business", "amount": "40"},
  {"kind": "operating_cash", "date": "2023-12-31", "label": "Till cash",
   "reason": "Cash needed to run the business", "amount": "30"}
]
```

- `amount` sostituisce `amounts`. Un esercizio senza voce non ha quella rettifica.
- Un `lease` indica i suoi sette importi (`asset`, `liability`, `liability_current`,
  `prepayment`, `payments`, `depreciation`, `interest`) come campi della voce, non come un
  oggetto per esercizio.
- `interest_cost` di un `debt_like_provision` è un importo facoltativo della voce, non un
  secondo elenco.
- `label` e `reason` sono ripetuti nella voce di ogni esercizio.
- Una voce la cui `date` non corrisponde a nessun esercizio è `FM-E001` `enum`, con le date
  degli esercizi in `expected`. Due voci con gli stessi `kind`, `label` e `date` sono `FM-E001`
  `duplicate`. Con esercizi datati, una voce senza `date` è `FM-E001` `missing`; con un solo
  esercizio senza data, le voci omettono `date`, e una voce che la indica è `FM-E001`
  `conflict`.

Cosa cambiare: scrivere una voce per esercizio al posto di ogni elenco `amounts`, ed eliminare
gli esercizi il cui importo era `null`.

### Rettifiche applicate: `input_pointer` sostituisce `index`

Ogni voce di `adjustments_applied` indica la sua rettifica con `input_pointer`
(`/adjustments/<k>`) invece di `index`. Un pointer a un importo di una rettifica, nei
`source_pointers` delle riconciliazioni e nei report di errore, indica il campo della voce:
`/adjustments/<k>/amount`, `/adjustments/<k>/<lease field>` o
`/adjustments/<k>/interest_cost`, al posto di `/adjustments/<k>/amounts/<i>` e
`/adjustments/<k>/interest_cost/<i>`.

Cosa cambiare: leggere `input_pointer` dove il client leggeva `index`, e i nuovi pointer di
origine nelle riconciliazioni.

### Un totale scritto come un solo numero

Un nodo con un totale e delle parti può essere fornito come un solo decimale, letto come
`{"total": <decimal>}`: `"receivables": "950000"`. I nodi sono `intangible_assets`,
`tangible_assets`, `receivables`, `prepayments_and_accrued_income`, `equity`, `provisions`,
`employee_severance_indemnity`, `payables` con `financial_debt` e `shareholder_loans`, e
`accruals_and_deferred_income` dello stato patrimoniale civilistico;
`depreciation_and_write_downs` del conto economico civilistico; `operating_working_capital` e
`net_financial_position` dello stato patrimoniale riclassificato. Errori, diagnostica e
`aggregate_pointer` indicano allora il nodo come inviato (`/.../receivables`), non
`/.../receivables/total`. Le due scritture danno lo stesso `meta.input_hash`. Una parte di un
nodo fornito come un solo decimale è comunque indicata dal suo puntatore dentro il nodo, in
`meta.defaults_applied` e in `missing_any_of` (`/.../receivables/beyond_one_year`); per fornire
quella parte, scrivere il nodo come oggetto.

Cosa cambiare: nulla; la forma a oggetto è ancora accettata.

### `amounts_unit`

Il campo facoltativo alla radice `amounts_unit` (`units`, `thousands` o `millions`) indica
l'unità di ogni importo dell'input e del risultato. È riportato in `value.amounts_unit`, `null`
se non è fornito, e in una riga di `explain.conventions`. Nessun importo è mai scalato.

Cosa cambiare: nulla; indicarlo quando il bilancio è esposto in migliaia o in milioni.

### Esercizi riclassificati: il blocco degli importi correnti e non correnti

Uno stato patrimoniale riclassificato accetta il blocco facoltativo `current_non_current`, con i
campi del blocco del risultato (`fixed_assets`, `current_assets`, `inventories`, `cash`,
`total_assets`, `current_liabilities`, `non_current_liabilities`), ciascuno zero o più. Il
blocco è calcolato dagli importi forniti, e il suo totale attivo e le sue rimanenze sono
verificati. Senza il blocco, i suoi output sono elencati in `diagnostics.not_computed` con
`reason_code` `missing_input` e il pointer del blocco, dove la versione 2 li elencava come
`not_applicable`: la forma riclassificata ora può fornirli. La composizione della posizione
finanziaria netta resta `not_applicable` in un esercizio riclassificato.

Cosa cambiare: un client che leggeva `not_applicable` come "mai disponibile" per questi output
legge `missing_input` e può fornire il blocco.

### Valori predefiniti pubblicati nello schema

`treatments.write_downs_of_receivables` e `treatments.write_downs_of_fixed_assets` pubblicano
`"default": "operating"`. Le voci considerate pari a zero quando non sono fornite (crediti verso
soci per versamenti ancora dovuti, le parti "di cui" e le voci separate D ed E esposte
all'interno di un altro aggregato) pubblicano `"default": "0"`. Quando si applica ciascun valore
predefinito, e come è riportato, non cambia.

## `statements.reorganise` versione 4

La versione 4 segue la 0.1.0-alpha.2 e non è mai stata rilasciata: la versione 5 la sostituisce
prima di ogni rilascio, quindi la 0.1.0 passa dalla versione 3 alla versione 5, e un client della
0.1.0 legge insieme questa sezione e la [successiva](#statementsreorganise-versione-5). La
versione 4 aggiunge le variazioni esatte tra esercizi consecutivi
(SPEC-0005, emendamento I) e calcola le parti di un importo fornito pari a zero senza la sua
ripartizione per scadenza (emendamento J, issue #503) e le parti "di cui" non fornite
all'interno di crediti o debiti forniti pari a zero (emendamento K, issue #503). Nessun campo di
input o di output diventa incompatibile; gli emendamenti J e K sono una modifica numerica rispetto
alla versione 3 per gli input a cui si applicano, portata da questa versione non rilasciata.

- **Input: invariato.** `schemas/statements.reorganise/v4.json` ha il contenuto di `v3.json`
  salvo le descrizioni: i nove campi `beyond_one_year`, `financial_debt` e `shareholder_loans`
  dicono che la parte oltre l'esercizio non è necessaria quando l'importo è zero, e
  `financial_debt`, `shareholder_loans` e i due campi `trade` che sono zero quando non forniti
  all'interno di un aggregato fornito pari a zero. Nessun campo, tipo, vincolo, enumerazione o
  valore predefinito cambia.
- **Output: aggiuntivo.** Un nuovo campo, `value.changes`, sempre presente: una lista con una
  voce per ogni coppia di esercizi consecutivi in ordine cronologico, vuota per un solo
  esercizio. Ogni voce ha `from_date`, `to_date`, `from_label`, `to_label` e undici variazioni
  in unità di valuta, ciascuna pari all'importo dell'esercizio successivo − l'importo del
  precedente, `null` se non calcolata (si veda
  [Variazioni tra esercizi](../methods/statements-reorganise.md#variazioni-tra-esercizi)). Nulla
  è rimosso, rinominato, ritipizzato o reso nullable. Le descrizioni di `current` e
  `non_current` della posizione finanziaria netta e delle sue componenti dicono "null quando la
  ripartizione per scadenza non è fornita e l'importo non è zero".
- **Valori: invariati, con un'eccezione.** Per ogni input valido nella versione 3,
  `value.years`, `value.amounts_unit`, `meta.defaults_applied`, e le verifiche e gli output non
  calcolati di ogni esercizio sono quelli della versione 3, salvo dove un importo è fornito pari
  a zero senza il suo `beyond_one_year` (emendamento J): debiti finanziari, debiti verso soci per
  finanziamenti classificati `financial_debt` o una parte `financial_debt` della loro
  ripartizione, C.II o D. La versione 3 lasciava `null` gli output che ne leggono le parti e li
  elencava in `diagnostics.not_computed`; la versione 4 li calcola con entrambe le parti pari a
  zero e toglie quelle voci. Per B, C, D dell'attivo ed E del passivo forniti pari a zero nessun
  valore cambia. Dove i debiti D sono forniti pari a zero senza debiti finanziari, debiti verso
  soci per finanziamenti o debiti commerciali, o i crediti C.II sono forniti pari a zero senza
  crediti commerciali (emendamento K), la versione 3 lasciava `null` la posizione finanziaria
  netta, l'operating working capital o il trade working capital, in attesa di quelle parti; la
  versione 4 considera le parti pari a zero e li calcola. `meta.defaults_applied` e le verifiche
  non cambiano.
- **Cos'altro vede un client.** `meta.method_version` è `"4"`. Con due o più esercizi,
  `diagnostics.checks` riceve una voce per coppia
  (`change_in_funds_invested_equals_change_in_sources` a `/value/changes/<p>`), prima delle
  verifiche degli esercizi (ordine di pointer), e `diagnostics.not_computed` riceve una voce per
  ogni variazione non calcolata, a `/value/changes/<p>/<field>`; un client che conta queste
  liste le conta di nuovo. `explain` riceve un passo per ogni variazione calcolata e le
  convenzioni delle variazioni (con un solo esercizio, una riga che indica che `changes` è vuota).
  Per ogni nodo fornito pari a zero senza la parte oltre l'esercizio, una convenzione per esercizio
  indica che entrambe le parti sono zero; per B, C, D dell'attivo ed E del passivo sostituisce la
  riga che leggeva l'importo come non corrente o corrente. Per ogni parte "di cui" considerata pari
  a zero, una convenzione per esercizio lo indica, e nessun passo di assegnazione è scritto per
  essa.
- **Snapshot.** `v3.json` e `v3.output.json` non sono modificati; la cronologia degli schemi
  registra la versione 4 come `unreleased`.

Cosa cambiare: nulla, salvo che un client conti le voci di `diagnostics.checks` o di
`diagnostics.not_computed` di una chiamata con due o più esercizi o di una chiamata con un importo
pari a zero senza la sua ripartizione, o confronti `explain` riga per riga. Un client che chiedeva
all'utente la parte oltre l'esercizio di un finanziamento o di un debito pari a zero, o le parti
di crediti o debiti pari a zero, non ha più bisogno di farlo. Un client che calcolava le variazioni
da `value.years` può leggere `value.changes`.

## `statements.reorganise` versione 5

La versione 5 segue la 0.1.0-alpha.2 e non è ancora rilasciata (`introduced_in` `unreleased`
nella cronologia degli schemi). Porta i rilievi della revisione e dell'audit di promozione
(SPEC-0005, emendamento L, issue #543). La versione 4 non è mai stata rilasciata, quindi la
0.1.0 passa dalla versione 3 alla versione 5: le modifiche della
[versione 4](#statementsreorganise-versione-4) e quelle che seguono si applicano insieme
(decisione del maintainer del 2026-12-24). Nessun campo di input o di output è rimosso o
rinominato; l'emendamento L è una modifica numerica rispetto alla versione 4 per gli input a cui
si applica. Il metodo è diventato disponibile con la issue #550 (decisione del maintainer del
2026-12-24).

- **Input: una parola chiave rimossa, due input rifiutati.** `schemas/statements.reorganise/v5.json`
  ha il contenuto di `v4.json` salvo le descrizioni e il `"default": "0"` delle sette voci
  considerate pari a zero quando non fornite (`subscribed_capital_unpaid`, le parti "di cui"
  `receivables.subscribed_capital_unpaid`, `receivables.prepayments_and_accrued_income`,
  `provisions.of_which_derivative_liabilities`, `payables.accruals_and_deferred_income`, e i
  totali delle voci separate D ed E): una voce non fornita è ancora considerata pari a zero, ora
  dichiarato nelle convenzioni. Un'etichetta `label` di esercizio vuota, o che nomina un esercizio
  già nominato (due etichette uguali una volta tolti gli spazi attorno, o un'etichetta uguale alla
  data che nomina un altro esercizio), e `treatment_overrides` per un esercizio senza alcuna
  forma, sono rifiutati con `FM-E001`. Nessun campo o tipo cambia.
- **Output: liste chiuse documentate.** `adjustments_applied[*].kind` e `line`, e
  `esma_view.not_separable[*].esma_lines` e `reported_in`, sono enumerazioni documentate; i
  valori scritti sono quelli della versione 4. Nulla è rimosso, rinominato o reso nullable.
- **Valori.** Un esercizio senza conto economico restituisce `income_from_operating_investments`
  `null`, elencato in `diagnostics.not_computed` con il pointer del prospetto, dove la
  versione 4 dava zero. Un esercizio senza stato patrimoniale restituisce `null` le attività non
  operative, i quasi-equity items, i debt-like items, i loro totali e la riga B della vista ESMA,
  elencati allo stesso modo, dove la versione 4 dava zero o una lista vuota, e le variazioni che
  li leggono sono `null`. La C17-bis non fornita, con `exchange_gains` ed `exchange_losses`
  entrambi forniti, è ricavata ed entra nel risultato della gestione finanziaria, nel risultato
  prima delle imposte e nell'utile netto, che la versione 4 lasciava `null`. Una parte oltre
  l'esercizio successivo di B, C, attivo D o passivo E fornita senza il totale del suo nodo dà
  ora gli importi non correnti. Le voci considerate pari a zero escono da `meta.defaults_applied`
  e sono dichiarate nelle convenzioni. Un input con più incongruenze tra totali e parti è
  rifiutato con ogni `FM-E026` in un solo rapporto, dove la versione 4 dava la prima.
- **Che cos'altro vede un client.** `meta.method_version` è `"5"`. Una convenzione di una
  rettifica non applicata dice se la sua fonte non è fornita o non è calcolata, e nomina gli
  input che le mancano. I requisiti della SPEC-0014 nelle convenzioni sono scritti
  `SPEC-0014 Rnn`.
- **Snapshot.** `v4.json` e `v4.output.json` non sono modificati; la cronologia degli schemi
  registra la versione 5 come `unreleased`.

Che cosa modificare: nulla, salvo che un client legga le voci considerate pari a zero in
`meta.defaults_applied`, conti le voci di `diagnostics.not_computed` di una chiamata con un
prospetto non fornito, legga solo la prima voce di un rapporto di errore, fornisca
un'etichetta di esercizio vuota o ripetuta, o confronti `explain` riga per riga.

## `tvm.xmirr` versione 2

`tvm.xmirr` è nuovo dopo la 0.1.0-alpha.2 ed è in anteprima; la versione 1 non è mai stata
rilasciata, e i suoi snapshot `v1.json` e `v1.output.json` non sono modificati (SPEC-0016 R34,
R37; issue #556).

- **Output.** Ogni elemento di `flows` sostituisce `value` con `present_value_at_origin` (il
  valore attuale alla data più vicina di un importo netto negativo) e `value_at_horizon` (il
  valore alla data più lontana di un importo netto positivo); il campo che non si applica è
  `null` ed elencato in `diagnostics.not_computed` come non applicabile.
- **Valori.** I flussi di uno stesso istante secondo la convenzione di calcolo dei giorni sono
  compensati, ogni netto la somma esatta dei suoi importi arrotondata una sola volta; la crescita
  viene dalle somme prima del loro arrotondamento, come in `tvm.mirr` versione 4; le somme
  mostrate sono le somme esatte arrotondate una sola volta.
- **Explain ed errori.** Il passaggio del tasso scrive le somme mostrate solo quando danno il
  tasso entro un'unità della sua ultima cifra; ogni errore di input dei flussi, dell'orizzonte e
  dei tassi arriva in un solo report.

Cosa cambiare: leggere `present_value_at_origin` o `value_at_horizon` invece di `value`.

## `tvm.mirr` versione 4

La versione 4 segue la 0.1.0-alpha.2 e non è ancora rilasciata (`introduced_in` `unreleased` nella
cronologia degli schemi). Porta la correzione del difetto di precisione trovato dall'audit di
promozione degli indicatori di capital budgeting (SPEC-0015, emendamento del 2026-12-25, issue
#556). Nessun campo di input o di output è aggiunto, rimosso, rinominato o cambiato di tipo;
`v3.json` e `v3.output.json` non sono modificati.

- **Valori.** Il tasso è la radice $n$-esima del quoziente delle due somme prima del loro
  arrotondamento, non più delle somme mostrate. Ogni flusso attualizzato e capitalizzato è
  arrotondato una sola volta, come nella versione 3. `pv_negative_flows` e `fv_positive_flows`
  sono le somme esatte arrotondate una sola volta, i valori arrotondati correttamente, dove la
  versione 3 mostrava le somme decimali dei valori arrotondati: possono variare di un'unità
  nell'ultima cifra (i flussi −10^-28, −10^-28, 1 con un tasso di finanziamento di 1 mostrano
  −0,0000000000000000000000000002, dove la versione 3 mostrava −0,0000000000000000000000000001).
  Il tasso cambia solo dove una somma
  mostrata conservava poche cifre significative: per i flussi 0, 0, −100, 50, 60 con un tasso di
  finanziamento di $10^{14}$ e un tasso di reinvestimento di 0,1, il valore attuale dell'uscita è
  mostrato come −0,00000000000000000000000001, e la versione 4 restituisce
  10355579,763416272802888176849, entro un'unità dell'ultima cifra, dove la versione 3 sbagliava
  dalla quarta cifra significativa. I tre casi golden di ECMA-376 non cambiano.
- **Errori.** Una somma sotto la precisione dei decimali, mostrata come 0, non dà più `FM-E008`:
  il tasso è calcolato. Un tasso sotto la precisione è 0, con il suo passo di explain segnalato e
  una riga di convenzione in più. `FM-E008` resta per un tasso che nessun decimale contiene, e il
  suo messaggio nomina il tasso interno di rendimento modificato.
- **Cos'altro vede un client.** `meta.method_version` è `"4"`; due righe in più in
  `explain.conventions` dicono che ogni somma mostrata è la somma esatta arrotondata una sola
  volta e che la crescita viene dalle somme prima del loro arrotondamento, con la garanzia del
  tasso.

Cosa cambiare: nulla, salvo che un client confronti le ultime cifre di `mirr`,
`pv_negative_flows` o `fv_positive_flows` con un risultato della versione 3, o faccia
affidamento su `FM-E008` per una somma sotto la precisione.

## `tvm.npv` versione 5 e `tvm.xnpv` versione 4

Entrambe seguono la 0.1.0-alpha.2 e non sono ancora rilasciate. Nessun campo di input o di
output cambia; `v4.json` di `tvm.npv` e `v3.json` di `tvm.xnpv`, con i loro snapshot di output,
non sono modificati (SPEC-0016 emendamento A, da R39 a R42; issue #556).

- **Valori (la regola dei totali).** Il valore attuale netto è la somma esatta dei valori
  attuali mostrati, arrotondata una sola volta, con le metà alla cifra pari, dove le versioni 4
  e 3 li sommavano uno alla volta in aritmetica decimale, ogni addizione arrotondata a 28 o 29
  cifre significative. Può spostarsi nelle ultime cifre (fino a 45 unità dell'ultima cifra in un
  campione con
  seme fisso di 300 serie): −1000, 1, 1, 1 al 10% danno
  −997.5131480090157776108189331, dove la versione 4 dava −997.5131480090157776108189332;
  `tvm.xnpv` dà lo stesso valore su date distanti un anno. Una somma parziale fuori
  dall'intervallo dei decimali non è più `FM-E008` quando il totale vi rientra: solo il totale
  può uscirne. Ogni golden case conserva le sue cifre. Il VAN di `tvm.profitability_index` e
  `tvm.equivalent_annual_annuity`, ancora alla versione 1, è lo stesso numero, e la funzione che
  `tvm.irr`, `tvm.xirr` e l'IRR dell'acquisizione di `dcf.fcff` e `dcf.fcfe` portano a zero è
  questa somma, quindi `npv_at_irr` resta il `npv` di `tvm.npv` al tasso restituito.
- **`tvm.npv` versione 5.** Il passaggio di explain "Net present value" scrive i valori attuali
  che somma, per esempio, per −1000, 300, 400 al 10%,
  `-1000 + 272.72727272727272727272727273 + 330.57851239669421487603305785`, dove la versione 4
  scriveva
  `Σ present values`, e una riga di `explain.conventions`, la riga della regola dei totali che
  scrivono i metodi DCF, dichiara come è formato il VAN.
- **`tvm.xnpv` versione 4.** La descrizione di `year_fraction` in `v4.output.json` dice "il
  rapporto esatto della convenzione di calcolo dei giorni arrotondato una sola volta a un
  decimale (al più 28 cifre decimali e una mantissa di 96 bit, quindi meno cifre decimali oltre
  circa 7,92 anni)": la versione 3 diceva "arrotondato una sola volta a 28 cifre decimali", che
  non è vero oltre circa 7,92 anni. Il passaggio di explain "Net present value" scrive i valori
  attuali che somma con la stessa funzione di `tvm.npv`, un pagamento dopo il primo flusso come
  sottrazione: al 10%, −1000 il 1° gennaio 2024, 300 il 1° gennaio 2025, −50 il 1° luglio 2025 e
  800 il 1° gennaio 2026 danno
  `-1000 + 272.65606644806214710081159459 − 43.344867420469736865782250032 +
  660.98440351045368994136144144`, dove la versione 3 scriveva
  `Σ present values`, e la riga della regola dei totali dichiara come è formato l'XNPV.

Cosa cambiare: nulla, salvo che un client confronti l'ultima cifra di `npv` o `xnpv` con un
risultato della versione precedente, si affidi a `FM-E008` per una somma parziale, confronti
`explain` riga per riga o controlli `meta.method_version`.

## `tvm.present_value` versione 4

La versione 4 segue la 0.1.0-alpha.2 e non è ancora rilasciata (SPEC-0016 R42, SPEC-0002 R15;
issue #556). Nessun campo di input o di output cambia; `v3.json` e `v3.output.json` non sono
modificati.

- **Valori.** `present_value` è la somma esatta di `present_values`, arrotondata una sola volta
  (la regola dei totali), dove la versione 3 li sommava uno alla volta in aritmetica decimale:
  può spostarsi nelle ultime cifre. 100, 1, 1, 1 al 10%, a fine periodo, danno
  93.16986544634929308107369715, dove la versione 3 dava 93.16986544634929308107369714. Una
  somma parziale fuori dall'intervallo dei decimali non è più `FM-E008` quando il totale vi
  rientra. Ogni golden case conserva le sue cifre.
- **Explain.** Una riga di `explain.conventions` dichiara la regola dei totali; il passaggio
  "Present value" conserva `Σ present values` sui valori attuali dei passaggi precedenti.

Cosa cambiare: nulla, salvo che un client confronti l'ultima cifra di `present_value` con un
risultato della versione 3, si affidi a `FM-E008` per una somma parziale o confronti `explain`
riga per riga.

## Il TIR della regola dei totali

`tvm.irr` versione 7, `tvm.xirr` versione 6, `dcf.fcff` versione 8 e `dcf.fcfe` versione 6
seguono la 0.1.0-alpha.2 e non sono ancora rilasciate (SPEC-0016 da R42 a R44; issue #556;
versioni confermate dal maintainer il 2026-12-26). `tvm.irr` e `tvm.xirr` cambiano perché
SPEC-0015 R10 chiede che i loro solutori portino a zero il VAN di `tvm.npv` e l'XNPV di
`tvm.xnpv`; i metodi DCF cambiano perché il solutore del TIR di un'acquisizione prende la sua
funzione dalla stessa somma (`PresentValueSum::total`). Nessun campo di input o di output
cambia; gli snapshot precedenti non sono modificati.

- **Valori.** La funzione che ogni solutore porta a zero è il valore attuale netto di `tvm.npv`
  versione 5 (o di `tvm.xnpv` versione 4), la somma esatta dei valori attuali arrotondata una
  sola volta, dove le versioni precedenti li sommavano uno alla volta in aritmetica decimale.
  `npv_at_irr` e `xnpv_at_xirr` restano il `npv` di `tvm.npv` e l'`xnpv` di `tvm.xnpv` al tasso
  restituito, e possono spostarsi nelle ultime cifre; il tasso può spostarsi nelle ultime cifre. Su
  un campione con seme fisso di 300 serie, `irr` si è spostato in 21 e
  `npv_at_irr` in 152, `xirr` in 38 e `xnpv_at_xirr` in 151; gli altri hanno conservato ogni
  cifra. In `dcf.fcff` e `dcf.fcfe` possono spostarsi solo il TIR dell'acquisizione e il suo
  valore attuale netto a quel tasso, quando `entry_price` è fornito. Ogni golden case conserva le
  sue cifre.
- **Netti esatti (`tvm.xirr` versione 6).** I flussi di uno stesso istante secondo la
  convenzione di calcolo dei giorni sono compensati come somma esatta dei loro importi
  arrotondata una sola volta, dove la versione 5 li sommava uno alla volta, ogni addizione
  arrotondata: un netto diverso da zero conserva il segno del netto esatto. I cambi di segno e
  la prova di unicità leggono questi netti: −5; 10^28, 0.4, −10^28 e −0.3 nella stessa data; −1;
  10 ha ora tre cambi di segno e `uniqueness_verified` falso, dove la versione 5 leggeva il
  netto −0.3 e dimostrava un tasso unico. Un netto che rientra nell'intervallo dei decimali non
  è più `FM-E008` perché una somma parziale ne usciva.
- **Flussi che perdono un segno con la compensazione.** `FM-E006` dice "after the flows of one
  instant under the day count are netted"; `pointers` indica le date dei flussi compensati
  insieme e `/day_count` quando fornito, e il `fix` nomina quelle date.
- **Un flusso fuori dall'intervallo ai tassi di prova (`tvm.xirr` versione 6).** Il solutore
  porta ancora a zero l'XNPV dei flussi così come sono forniti. Quando non converge perché un
  flusso di un istante con più flussi ha un valore attuale fuori dall'intervallo dei decimali
  ai tassi di prova, `FM-E005` indica quel flusso sul suo importo e il fix chiede i flussi di
  quell'istante compensati in un solo importo; la versione 5 dava il messaggio generale senza
  puntatore.
- **L'ultimo flusso di un'acquisizione (`dcf.fcff` versione 8, `dcf.fcfe` versione 6).** Quando
  l'ultimo flusso esplicito e il valore terminale cadono nello stesso istante, formano un solo
  flusso, la loro somma esatta arrotondata una sola volta, che una riga di convenzione dichiara.
- **Cos'altro vede un client.** `meta.method_version` è la nuova versione, e una riga di
  `explain.conventions` dichiara la funzione che il solutore porta a zero.

Cosa cambiare: nulla, salvo che un client confronti le ultime cifre di un TIR o del valore al
TIR con un risultato della versione precedente, legga `uniqueness_verified` per flussi di uno
stesso istante che si annullano alla scala di 10^28, o confronti il testo di `FM-E006`.

## Analisi: dove puntano gli errori del metodo valutato

Questa modifica segue la 0.1.0-alpha.2 e non è ancora rilasciata (issue #200, SPEC-0008
Amendment A). I quattro metodi di analisi passano alla versione 4 (`introduced_in`
`unreleased`): una versione di un metodo dà sempre lo stesso output, bit per bit, in ogni rilascio
(decisione del maintainer del 2026-12-23). Nessun valore calcolato cambia: non è una modifica
numerica. Gli schemi di input della v4 sono uguali a quelli della versione 3 salvo le
descrizioni; `v3.json` e `v3.output.json` non sono modificati.

- **Pointer di un errore interno (ricerca obiettivo e tornado versione 4).** Un errore o
  un'avvertenza del metodo valutato su un valore scritto dall'analisi punta ora al campo della
  richiesta che ha fornito il valore: `/bracket/0`, `/bracket/1` o `/bracket` per la variabile
  della ricerca obiettivo, `/variables/k/low` o `/variables/k/high` per uno shock del tornado.
  La versione 3 indicava `/base_input/<variabile>`, il cui valore nella richiesta non era il
  valore rifiutato. Ogni altro campo resta sotto `/base_input`. Per esempio, la ricerca
  obiettivo su `tvm.npv` con `bracket` `["-2", "0.5"]` su `/rate` è rifiutata con `FM-E003` su
  `/bracket/0`, dove la versione 3 diceva `/base_input/rate`. Il `pointer` e i `pointers` di un
  report sono stabili tra un rilascio e l'altro (ADR 0014 G5). Gli schemi di output della v4
  di questi due metodi sono uguali a quelli della versione 3 salvo le descrizioni.
- **Errori registrati (sensitività e scenari versione 4).** L'errore contenuto in una cella o in
  uno scenario in errore acquisisce `pointer`, `pointers` e `reason` accanto a `code` e
  `message`: la prima voce del report del metodo valutato, con i pointer collocati nello stesso
  modo (`/rows/values/i`, `/columns/values/j`, `/scenarios/k/overrides/m/value`, altrimenti sotto
  `/base_input`). Quando una cella o uno scenario ha più errori interni, quello registrato è il
  primo nell'ordine canonico dei pointer collocati (R25, R27), quindi l'errore registrato, codice
  compreso, può differire dalla versione 3, che registrava il primo nell'ordine dei pointer
  interni a `base_input`. L'ordine segue la richiesta: le voci sono ordinate per pointer
  collocato, quindi un errore su un campo sotto `/base_input` viene prima di uno su un valore
  scritto dall'analisi, gli input modificati di uno scenario nell'ordine indicato, e in una
  tabella il valore di colonna (`/columns/values/j`) prima del valore di riga
  (`/rows/values/i`); quale variabile sta sulle righe e quale sulle colonne decide quale errore è
  registrato. Per esempio,
  `tvm.perpetuity` con `base_input` `{payment: 100, rate: 0.05, growth: 0.01, timing: ordinary}`,
  righe `/growth` `["-1"]` e colonne `/rate` `["-1"]`: entrambi i valori sono rifiutati; la
  versione 3 registrava `FM-E001` (la crescita), la versione 4 registra `FM-E003` su
  `/columns/values/0` (il tasso). Solo il primo errore è registrato; gli altri si ottengono con
  un'esecuzione diretta del metodo. Gli errori di primo livello di questi due metodi
  vengono dall'input di base e dal caso base, che non scrivono valori, quindi i loro pointer non
  cambiano. Gli schemi di output della v4 acquisiscono le tre proprietà (e la definizione di
  `reason`); l'output della versione 3 resta com'è stato pubblicato.
- **Messaggi.** Il messaggio e la correzione di un errore interno, e il messaggio di
  un'avvertenza del metodo valutato, iniziano con una premessa che indica l'input a cui si
  riferiscono: `<method> on base_input: `, oppure `<method> on base_input with <p> = <v>, ...: `
  con i valori scritti dall'analisi; il resto è invariato. La correzione che `FM-W001` aggiunge
  dal metodo valutato per un campo di `base_input` inizia con `<method> on base_input: `.
  Messaggi e correzioni sono indicazioni, non contratto.
- **`expected` dentro un'analisi.** Un `expected` del metodo valutato che indica un campo con il
  suo pointer è scritto in parole dentro le quattro analisi, dove quel pointer non si
  risolverebbe nella richiesta: l'`FM-E004` di `dcf.fcff`, `dcf.fcfe` e `tvm.perpetuity` vi dice
  "a growth lower than the discount rate"; una chiamata diretta di qualsiasi metodo non cambia.
- **Convenzioni.** La regola per cella della sensitività e la regola per scenario degli scenari
  dicono che una voce in errore contiene il suo codice, messaggio, reason e il pointer del valore
  che lo ha causato.

Cosa cambiare: un client che leggeva il pointer di un errore interno della ricerca obiettivo o
del tornado come un campo di `base_input` lo legge come un campo della richiesta, che è ciò che
`pointer` ha sempre significato: l'estremo dell'intervallo di ricerca o lo shock da correggere.
Un client che analizzava il messaggio di una cella o di uno scenario in errore per trovare il
campo legge invece `pointer`. `fairmark verify`: un risultato di `analysis.sensitivity` o
`analysis.scenarios` salvato prima di questa modifica con almeno una cella o uno scenario in
errore non passa la verifica con il nuovo motore, perché il suo errore registrato acquisisce
campi e il suo messaggio la premessa; il suo report indica la versione del metodo salvata e
quella attuale, dice quali campi di `value` differiscono e indica il rilascio da installare per
verificarlo ([riga di comando](../guides/cli.md#verificare-un-risultato-salvato)). I risultati
senza voci in errore, e ogni risultato della ricerca obiettivo e del tornado, mantengono `value`
e `meta.input_hash`, quindi passano `fairmark verify` con il nuovo motore; il report dice
comunque che la versione del metodo è cambiata.

## Struttura finanziaria dichiarata e due procedure per il beta da comparabili

`coc.wacc`, `coc.beta_relever`, `coc.beta_peers` e `coc.cost_of_equity` versione 4 (SPEC-0003,
emendamento del 2026-12-29, issue #577). Un rapporto tra debito e capitale proprio indica ora su
quale base è misurato, quale struttura descrive e che cosa si considera debito; `coc.beta_peers`
indica anche l'ordine in cui esegue l'unlevering e l'aggregazione. Le dichiarazioni non cambiano
alcun numero. Una richiesta della versione 3 è rifiutata dalla versione 4 con `FM-E001`, motivo
`missing`, la cui correzione indica il campo da aggiungere.

- **Tre dichiarazioni obbligatorie.** In `coc.wacc` aggiungi `weight_basis`; in
  `coc.beta_relever` e `coc.beta_peers` aggiungi `debt_to_equity_basis`, alla radice dell'input;
  in `coc.cost_of_equity` aggiungi `debt_to_equity_basis` dentro `relever` (alla radice è
  rifiutato). Ogni metodo richiede anche `capital_structure_reference` e `debt_definition` nello
  stesso punto. I valori sono: base `market_value` o `book_value`; riferimento `current`,
  `target`, `industry`, `planned_by_buyer`, `implied_by_valuation` o `prescribed`; debito
  `gross` o `net`. Una richiesta che forniva la struttura obiettivo a valori di mercato con
  debito lordo aggiunge `weight_basis: market_value` (o `debt_to_equity_basis`),
  `capital_structure_reference: target` e `debt_definition: gross`. `coc.cost_of_equity` con
  `levered_beta` non richiede dichiarazioni.
- **Testi complementari.** `book_value` richiede `weight_basis_justification` o
  `debt_to_equity_basis_justification`, la convenzione che prescrive i valori contabili, e
  genera l'avviso `FM-W023`; `prescribed` richiede `prescribed_reference`. Forniti con un altro
  valore, entrambi i testi sono rifiutati (`FM-E001`, motivo `requires`): rimuovi il campo,
  oppure cambia la dichiarazione.
- **Che cosa dice il risultato.** Ogni dichiarazione è riportata in `explain.conventions` come
  `<name>: <value>, declared (changes no number)` (con il prefisso `relever: ` in
  `coc.cost_of_equity`); valori e passaggi sono quelli della versione 3, e `coc.beta_peers` con
`unlever_each_then_aggregate` aggiunge dopo di essi i passaggi dei suoi nuovi output. La convenzione
  "target weights from ..." di `coc.wacc` si legge "weights from ...". `meta.input_hash`
  cambia, perché cambia l'input: un risultato salvato con la versione 3 non supera
  `fairmark verify` con la versione 4; verificalo con la release che lo ha prodotto.
- **`coc.beta_peers`: `procedure`, obbligatorio.** `unlever_each_then_aggregate` è la procedura
  della versione 3, con i suoi numeri, e i suoi passaggi nel loro ordine seguiti da `Sum of
  levered betas`, `Mean levered beta` e `Median levered beta`; `aggregate_then_unlever` calcola la media o la
  mediana dei beta levered e vi applica l'unlevering al D/E di settore, che richiede
  `sector_debt_to_equity_measure` (`aggregate` o `median`) e `sector_tax_rate`, e rifiuta il
  `tax_rate` di ciascuna comparabile. I campi di settore sono rifiutati con
  `unlever_each_then_aggregate`. Una comparabile può fornire `debt` ed `equity`, in un'unica
  valuta e unità per tutte, invece di `debt_to_equity`; `aggregate` li richiede. Che cosa
  cambiare: aggiungi `procedure: unlever_each_then_aggregate` per mantenere i risultati della
  versione 3.
- **Output di `coc.beta_peers`.** `mean_levered_beta`, `median_levered_beta` e
  `sector_debt_to_equity` sono nuovi; `unlevered_betas`, `mean_unlevered_beta` e
  `median_unlevered_beta` sono `null` con `aggregate_then_unlever`, e `sector_debt_to_equity` è
  `null` con `unlever_each_then_aggregate`, ciascuno elencato in `diagnostics.not_computed` con
  il codice di motivo `not_applicable`. Un client che legge questi campi accetta `null`.
- **`coc.cost_of_equity`: nessun input senza effetto.** Una `specific_risk_justification`
  fornita mentre `specific_risk_premium` manca o è zero, e un `country_exposure` fornito mentre
  `country_risk_premium` manca o è zero, sono rifiutati (`FM-E001`, motivo `requires`); la
  versione 3 registrava il primo nelle convenzioni come "recorded, not used" e ignorava il
  secondo. Che cosa cambiare: rimuovi il campo, oppure fornisci il premio.
- **SDK Python.** `fm.coc.wacc` accetta gli argomenti keyword obbligatori `weight_basis`,
  `capital_structure_reference` e `debt_definition`, e quelli facoltativi
  `weight_basis_justification` e `prescribed_reference`; `fm.coc.beta_relever` e
  `fm.coc.beta_peers` gli stessi con `debt_to_equity_basis` e
  `debt_to_equity_basis_justification`; `fm.coc.beta_peers` anche `procedure` (obbligatorio),
  `sector_debt_to_equity_measure` e `sector_tax_rate`. La mappa `relever` di
  `fm.coc.cost_of_equity` porta le dichiarazioni. Una chiamata scritta per la versione 3
  solleva un `TypeError` per gli argomenti keyword mancanti.
- **Analisi.** `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` e
  `analysis.tornado` mantengono le loro versioni; un `base_input` per uno dei quattro metodi
  porta i nuovi campi, e la convenzione "inner method ... version ..." indica la versione 4.
