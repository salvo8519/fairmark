---
source: reference/warnings.md
source_hash: 9608258c861b
---
# Codici delle avvertenze

--8<-- "docs/_includes/development-version.it.md"

Un'avvertenza segnala al lettore di un risultato qualcosa che potrebbe non notare: un valore
che il motore ha usato come fornito anche se sembra errato, un valore predefinito che ha
determinato un importo, una convenzione che sposta un valore. Un'avvertenza non interrompe mai
il calcolo e non cambia mai un numero: il risultato è completo ed esatto. Le condizioni che
rendono impossibile un risultato sono errori, con i loro codici (vedi
[codici di errore](errors.md)).

Ogni avvertenza è una voce di `diagnostics.warnings` nella busta (envelope) del risultato:

```json
{"code": "FM-W012", "pointer": "/net_financial_position",
 "message": "no net financial position given (`/net_financial_position`): zero is subtracted, ..."}
```

- **`code`** è stabile: `FM-W` e tre cifre. Un codice non è mai riutilizzato né rinumerato; una
  nuova condizione prende il primo codice libero, ed è una modifica additiva dell'envelope. Un
  client accetta i codici che non conosce.
- **`pointer`** è un JSON pointer RFC 6901 al campo cui si riferisce l'avvertenza, dalla radice
  indicata nella tabella: l'**input** inviato dal client (in un'analisi, il campo dell'analisi
  che ha fornito il valore, altrimenti sotto `/base_input`, vedi "Avvertenze in un'analisi") o
  l'**envelope** del risultato (allora è `/value` o un pointer che inizia con `/value/`). È
  `null` solo dove la tabella lo
  indica.
- **`message`** è una frase in inglese. È un'indicazione, non un contratto: il testo può cambiare
  tra una release e l'altra; `code` e `pointer` no.

Ogni avvertenza è riportata una sola volta anche in `explain.conventions`, come
`warning FM-Wnnn: <message>`, nello stesso ordine di `diagnostics.warnings`. Nessuna
convenzione inizia con `warning` senza la sua voce. Leggere `diagnostics.warnings` invece di
analizzare il testo delle convenzioni.

## Ordine delle avvertenze

`diagnostics.warnings` elenca le avvertenze nell'ordine in cui il motore le scrive, lo stesso
della loro eco in `explain.conventions`. Vengono prima le avvertenze del metodo, nell'ordine del
calcolo; in un'analisi sono la sua `FM-W016`, poi le avvertenze della valutazione di
`base_input` (o, per il goal seek, della valutazione risolta). Vengono per ultime le avvertenze
sull'input così come è stato letto: ogni `FM-W001` (un decimale arrotondato alla lettura), poi
ogni `FM-W018` (un importo scritto come gruppo di migliaia italiano), poi ogni `FM-W017` (un
valore arrivato come float binario), ciascun tipo in ordine di pointer, con gli indici degli
array confrontati come numeri. L'ordine non dipende dall'ordine
delle chiavi dell'input.

## Catalogo

Il motore espone queste voci su ogni canale, insieme ai codici di errore, come
[catalogo dei codici](errors.md#il-catalogo-dei-codici).

<!-- generated:codes:start (scripts/codes_reference.py) -->
| Codice | Significato | Metodi | Radice del pointer | Correzione | Aggiunto in |
| --- | --- | --- | --- | --- | --- |
| `FM-W001` | Un decimale dell'input ha più cifre di quante un decimale ne contenga ed è arrotondato alla lettura (ADR 0014 G7) | tutti i metodi | `input` | Indica il valore con al massimo 28 cifre decimali e 28 cifre significative, oppure usa il valore arrotondato riportato dall'avvertenza | 0.1.0-alpha.1 |
| `FM-W002` | Il valore base è negativo, quindi una crescita positiva rende i valori più negativi | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `series.project` | `input` | Verifica il segno di `base_value`: una base negativa è proiettata così come è indicata | 0.1.0-alpha.1 |
| `FM-W003` | Una crescita è applicata a un flusso negativo, una volta per periodo | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Verifica il segno della proiezione; indica esplicitamente i flussi dello stadio con `projection` `given` quando la crescita di un flusso negativo non è voluta | 0.1.0-alpha.1 |
| `FM-W004` | La crescita perpetua nominale è inferiore all'inflazione attesa della fase terminale | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Porta la crescita perpetua almeno al livello dell'inflazione attesa, oppure mantienila per valutare un declino in termini reali dopo l'orizzonte | 0.1.0-alpha.1 |
| `FM-W005` | Nessun valore terminale è incluso, per scelta o per valore predefinito | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Indica un valore terminale in `terminal` (`given`, o una tecnica `tv.*`), oppure includi un valore di uscita nell'ultimo flusso | 0.1.0-alpha.1 |
| `FM-W006` | Un valore terminale fornito è negativo | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Verifica il segno del valore terminale fornito; mantienilo negativo per un costo all'orizzonte, come un costo di smantellamento | 0.1.0-alpha.1 |
| `FM-W007` | Il valore terminale è negativo, oppure il suo peso è fuori dall'intervallo da 0 a 1, quindi il peso non è significativo come quota del valore; dentro un'analisi diversa dal goal seek il pointer è `null`, perché il risultato che indica non è restituito | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `envelope` | Nulla da correggere: considera il peso del valore terminale non significativo; il valore terminale e il valore sono riportati come calcolati. Con un valore terminale pari a zero o positivo, un peso fuori dall'intervallo da 0 a 1 nasce da un valore attuale negativo dei flussi espliciti: controllane i segni | 0.1.0-alpha.1 |
| `FM-W008` | La crescita di un'ultima fase generata è diversa dalla crescita perpetua | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Allinea la crescita dell'ultimo periodo esplicito alla crescita perpetua, oppure estendi l'orizzonte esplicito finché la crescita è stabile | 0.1.0-alpha.1 |
| `FM-W009` | Un prezzo a una data (multiplo di uscita, liquidazione, valore residuo, valore fornito) è attualizzato a N − 0,5 | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Indica `terminal_discount_time` `horizon` per un prezzo a una data, a meno che non si voglia attualizzarlo mezzo periodo prima | 0.1.0-alpha.1 |
| `FM-W010` | Con la tempistica a metà periodo un valore terminale a crescita perpetua è attualizzato a N | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Indica `terminal_discount_time` `mid_period` per un valore terminale a crescita perpetua con la tempistica a metà periodo, a meno che non si voglia attualizzarlo all'orizzonte | 0.1.0-alpha.1 |
| `FM-W011` | L'equity value è negativo; dentro un'analisi diversa dal goal seek il pointer è `null`, perché il risultato che indica non è restituito | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `envelope` | Verifica la posizione finanziaria netta, le voci di raccordo e i flussi; un equity value negativo è riportato come calcolato, non portato a zero | 0.1.0-alpha.1 |
| `FM-W012` | Posizione finanziaria netta non fornita: si sottrae zero | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcff` | `input` | Indica `net_financial_position` per valutare l'equity value, con importi pari a zero quando non ci sono né debito né liquidità | 0.1.0-alpha.1 |
| `FM-W013` | Altre voci di una posizione finanziaria netta non fornite: si applica il valore predefinito `[]`, quindi nessun'altra voce entra nella posizione finanziaria netta | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.capital_structure`, `ratios.debt_service` | `input` | Elenca le altre voci della posizione finanziaria netta in `other_items`, oppure indica `[]` se non ce ne sono | 0.1.0-alpha.1 |
| `FM-W014` | Saldo della riserva non fornito: il LLCR non considera alcun conto di riserva; quando il LLCR non è definito (debito residuo nullo o negativo) il messaggio dice che l'ipotesi non cambia alcun numero | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.debt_service` | `input` | Indica il saldo della riserva in `/debt_schedule/reserve_balance`, oppure 0 se non c'è | 0.1.0-alpha.1 |
| `FM-W015` | Un B10 c o un B10 d diverso da zero è collocato sotto l'EBITDA dalla classificazione predefinita `operating` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `statements.reorganise` | `input` | Indica la classificazione della svalutazione in `treatments` (`write_downs_of_fixed_assets` o `write_downs_of_receivables`), `operating` o `investing`, per confermarne o cambiarne la collocazione | 0.1.0-alpha.1 |
| `FM-W016` | Il metodo valutato da un'analisi è in anteprima (`preview`, ADR 0012) | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | `input` | Considera i risultati come non verificati in modo indipendente, oppure valuta un metodo con stato `available` | 0.1.0-alpha.1 |
| `FM-W017` | Un valore dell'input è arrivato all'adapter come numero in virgola mobile binaria: un `float` Python dato all'SDK, o un numero JSON che una libreria client ha letto come float, quindi le cifre oltre circa 17 possono essere perse; segnalato su ogni canale Python che riceve valori Python (l'SDK, il function calling con un dizionario e LangChain); il server MCP legge i suoi argomenti dal testo della richiesta e non riceve mai un float (ADR 0022) | tutti i metodi | `input` | Invia i decimali come stringhe, o come numeri JSON che nessuna libreria converte in float; in Python usa `Decimal` o stringhe | 0.1.0-alpha.1 |
| `FM-W018` | Una stringa decimale di un campo di importo è scritta come un solo gruppo di migliaia in formato italiano (per esempio `12.500`): è letta con il punto come separatore decimale (dodici e mezzo, `12.5`), come la legge il formato numerico standard, e l'avvertenza indica il valore che darebbe una lettura italiana (12500); tassi, beta, multipli, fattori e conteggi non la generano mai | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `coc.beta_peers`, `dcf.fcfe`, `dcf.fcff`, `dcf.free_cash_flows`, `loans.amortisation_schedule`, `loans.instalment`, `loans.number_of_instalments`, `ratios.capital_structure`, `ratios.covenants`, `ratios.debt_service`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital`, `statements.cash_flows`, `statements.reorganise`, `tv.compare`, `tv.exit_multiple`, `tv.gordon`, `tv.h_model`, `tv.limited_horizon`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver`, `tvm.annuity`, `tvm.equivalent_annual_annuity`, `tvm.future_value`, `tvm.irr`, `tvm.mirr`, `tvm.npv`, `tvm.payback`, `tvm.perpetuity`, `tvm.present_value`, `tvm.profitability_index`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | `input` | Scrivi l'importo senza separatore delle migliaia (12500) oppure, se è inteso così come è scritto, con i decimali che ha (12.5); oppure dichiara il formato numerico `number_format` `it` per leggere i numeri scritti in formato italiano | 0.1.0-alpha.2 |
| `FM-W019` | I flussi della prima o dell'ultima data di `tvm.xmirr` si compensano a zero: la data fissa comunque l'origine dei tempi o l'orizzonte, come un periodo iniziale o finale a zero in `tvm.mirr`, e allunga il tempo su cui il tasso è misurato, spostando lo XMIRR verso il tasso di finanziamento (un'origine anticipata) o verso il tasso di reinvestimento (un orizzonte posticipato) | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.xmirr` | `input` | Elimina la data i cui flussi si compensano a zero per misurare dal primo e fino all'ultimo flusso diverso da zero, oppure mantienila quando il periodo dell'investimento inizia o finisce davvero in quella data | 0.1.0 |
| `FM-W020` | Con il trattamento `zero` lo scudo fiscale sugli oneri finanziari di un periodo è inferiore a t × oneri finanziari (EBIT inferiore agli oneri finanziari, o negativo), mentre un tasso di attualizzazione costruito con lo scudo fiscale pieno (Kd × (1 − t), un beta con relevering con (1 − t)) lo presuppone in ogni periodo | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.free_cash_flows` | `input` | Indica i tassi di attualizzazione per periodo (`cost_of_equity_per_period` in `dcf.fcfe`, che attualizza questi flussi), ciascuno coerente con lo scudo fiscale applicato nel suo periodo, per esempio costruito con l'aliquota effettiva sugli oneri finanziari di quel periodo: l'avvertenza allora non è generata e una convenzione di ogni periodo indicato riporta lo scudo fiscale applicato e lo scudo fiscale pieno; usa `credit` quando il risparmio d'imposta di una perdita è disponibile (metodologia: coerenza con il tasso di attualizzazione) | 0.1.0 |
| `FM-W021` | Una fase `linear_decline` ha una crescita che sale (`to_growth` superiore a `from_growth`): è calcolata come fornita | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Correggi `to_growth` o `from_growth` della fase in modo che la crescita diminuisca (`to_growth` non superiore a `from_growth`), oppure usa `constant_growth`; una crescita che deve salire è calcolata come fornita | 0.1.0 |
| `FM-W022` | Il numero delle rate di `loans.number_of_instalments` dipende dall'ultima cifra della rata, le rate entro un'unità della sua ultima cifra decimale diversa da zero e i tassi che il tasso fornito ammette rimborsano il finanziamento in un numero frazionario di rate il cui intervallo contiene più di un numero intero (n_hi superiore a n_lo). Oppure l'intervallo non può deciderlo, il suo angolo lento non rimborsa il finanziamento o richiede più delle rate ammesse. Nessun conguaglio finale è applicato | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.number_of_instalments` | `input` | Il risultato vale per la rata così come fornita, il suo numero di rate è il primo il cui importo dovuto non supera la rata, senza conguaglio finale. Per decidere il numero di rate del finanziamento inteso, fornisci `instalment` con più decimali significativi, oppure fornisci il numero di rate a `loans.instalment` e usa la rata che restituisce | 0.1.0 |
| `FM-W023` | La struttura finanziaria è dichiarata a valori contabili (`weight_basis` o `debt_to_equity_basis` `book_value`), le fonti della metodologia raccomandano i pesi e il D/E a valori di mercato, quindi il risultato poggia sulla convenzione che la giustificazione indica | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `coc.beta_peers`, `coc.beta_relever`, `coc.cost_of_equity`, `coc.wacc` | `input` | Fornisci i rapporti a valori di mercato e dichiara `market_value`; mantieni `book_value` solo dove una convenzione lo prescrive, come indica la giustificazione | 0.1.0 |
| `FM-W024` | `classification.interest_and_dividends` non è fornito: il default `operating` dell'OIC 10 (dicembre 2016) decide i totali dell'attività operativa, di investimento e di finanziamento | `statements.cash_flows` | `input` | Fornisci `classification.interest_and_dividends`, `operating` (OIC 10, il testo in vigore) o `by_source` (IAS 7 come modificato dall'IFRS 18), per confermare o cambiare dove sono presentati interessi e dividendi | 0.1.0 |
| `FM-W025` | Per una coppia di esercizi non sono fornite dismissioni (`disposals`); il default nessuna lascia plusvalenze e minusvalenze da cessione nell'attività operativa e le dismissioni nell'investimento netto dell'attività di investimento; la variazione delle disponibilità liquide è esatta | `statements.cash_flows` | `envelope` | Fornisci `disposals` (prezzo di realizzo e valore contabile) tra i movimenti dell'esercizio per presentare le dismissioni al prezzo di realizzo e togliere la plusvalenza o minusvalenza dall'attività operativa | 0.1.0 |
| `FM-W026` | Le riserve di rivalutazione (A.III) sono fornite in entrambi gli esercizi di una coppia e aumentano mentre nessuna rivalutazione è fornita; il default nessuna legge l'aumento come un investimento e un movimento del patrimonio netto | `statements.cash_flows` | `input` | Fornisci `revaluations` tra i movimenti dell'esercizio, la rivalutazione accreditata al patrimonio netto, per escluderla dall'attività di investimento e dai movimenti del patrimonio netto come operazione non monetaria | 0.1.0 |
| `FM-W027` | Gli utili e le perdite su cambi (C17-bis) dell'esercizio successivo di una coppia, forniti o derivati, non sono zero; l'effetto dei cambi sulle disponibilità liquide non è separato e resta nei flussi | `statements.cash_flows` | `envelope` | Nulla da correggere: leggi i flussi come comprensivi dell'effetto dei cambi sulle disponibilità liquide, che due stati patrimoniali non separano | 0.1.0 |
<!-- generated:codes:end -->

## Dove punta ogni avvertenza

La tabella indica la radice di ogni pointer; il campo che nomina è:

| Codice | Pointer |
| --- | --- |
| `FM-W001` | input: il campo |
| `FM-W002` | input: `/base_value` |
| `FM-W003` | input: `/stages/{i}`, lo stadio generato |
| `FM-W004` | input: la crescita della tecnica, `/terminal/{id}/growth` o `/terminal/tv.h_model/long_term_growth` |
| `FM-W005` | input: `/terminal` |
| `FM-W006` | input: `/terminal/given/value` |
| `FM-W007` | envelope: `/value/terminal_value_weight`; dentro un'analisi diversa dal goal seek, `null` (il risultato interno non è restituito) |
| `FM-W008` | input: la crescita della tecnica, come per `FM-W004` |
| `FM-W009` | input: `/terminal_discount_time` |
| `FM-W010` | input: `/terminal_discount_time` |
| `FM-W011` | envelope: `/value/equity_value`; dentro un'analisi diversa dal goal seek, `null` |
| `FM-W012` | input: `/net_financial_position` |
| `FM-W013` | input: `/{closing,opening}/net_financial_position/other_items` |
| `FM-W014` | input: `/debt_schedule/reserve_balance` |
| `FM-W015` | input: `/treatments/write_downs_of_fixed_assets` o `/treatments/write_downs_of_receivables` |
| `FM-W016` | input: `/method` |
| `FM-W017` | input: il campo |
| `FM-W018` | input: il campo |
| `FM-W019` | input: il primo flusso della data i cui flussi si compensano a zero, `/cash_flows/k` |
| `FM-W020` | input: l'EBIT del periodo, `/periods/{k}/ebit` in `dcf.free_cash_flows`, `/stages/{i}/lines/{k}/ebit` in `dcf.fcfe`; un'avvertenza per periodo |
| `FM-W021` | input: `/stages/{i}/to_growth` della fase `linear_decline` la cui crescita sale; un'avvertenza per fase |
| `FM-W022` | input: `/instalment` |
| `FM-W023` | input: il campo della base dell'insieme di dichiarazioni, `/weight_basis` in `coc.wacc`, `/debt_to_equity_basis` in `coc.beta_relever` e `coc.beta_peers`, `/relever/debt_to_equity_basis` in `coc.cost_of_equity` |
| `FM-W024` | input: `/classification/interest_and_dividends`, compilato con il suo default |
| `FM-W025` | envelope: `/value/pairs/{p}`, la coppia i cui movimenti non danno `disposals`; un avviso per coppia |
| `FM-W026` | input: `/years/{i}/statutory/balance_sheet/equity/revaluation_reserves` dell'esercizio successivo della coppia; un avviso per coppia |
| `FM-W027` | envelope: `/value/pairs/{p}`, la coppia il cui esercizio successivo ha C17-bis diverso da zero; un avviso per coppia |

## I float su ogni canale Python (FM-W017)

Un `float` Python conserva circa 17 cifre significative e può portare artefatti binari:
`0.1 + 0.2` vale `0.30000000000000004`. Ogni canale Python segnala ogni float dell'input con
l'avvertenza `FM-W017` al suo pointer: l'SDK (`fairmark.run`, `fairmark.run_json` con un
dizionario, gli helper dei metodi), il function calling con un dizionario
(`fairmark.tools.dispatch`) e LangChain. Il server MCP non riceve mai un float: passa al motore il
testo degli argomenti così come il client lo ha inviato, quindi un numero JSON è letto in modo
esatto, come dalla CLI, e non genera `FM-W017` (ADR 0022).
Il valore è letto dal testo decimale più breve del float, il letterale scritto
dall'analista (`0.095` resta `0.095`), quindi il risultato e `meta.input_hash` sono quelli dello
stesso input scritto come testo; l'avvertenza dice che le cifre oltre quelle di un float non
potevano essere verificate. Un `int`, un `Decimal` o una stringa non generano nulla: per importi
e tassi passare `Decimal` o stringhe, soprattutto per i valori calcolati. Un float NaN o
infinito non è un numero: è rifiutato con `FM-E001` `type` al suo pointer. Un infinito è inviato
al motore come un numero oltre l'intervallo dei decimali (10^400), quindi il report è quello
del motore stesso per un numero simile; un NaN è inviato come testo `"nan"`, rifiutato come
valore fuori dalla grammatica dei numeri.

## Gruppi di migliaia italiani negli importi (FM-W018)

Il formato numerico standard legge il punto come separatore decimale. Una stringa decimale
scritta come un solo gruppo di migliaia italiano, da una a tre cifre che non iniziano con zero,
un punto ed esattamente tre cifre (`"12.500"`, `"-1.500"`, non `"0.500"`), è valida, quindi è
letta come è scritta (dodici e mezzo, `12.5`); quando il campo è un importo, il motore aggiunge l'avvertenza
`FM-W018` con il valore che darebbe una lettura italiana (12500). `"12.500"` e `"12.5"` sono lo stesso numero, e il risultato lo mostra in un solo
[testo canonico](../concepts/audit-trail.md#un-solo-testo-per-un-decimale), `12.5`, in entrambi
i casi; `meta.input_hash` è diverso, perché l'impronta copre ogni decimale come è letto, con la
sua scala. Tassi, beta, multipli, fattori
e conteggi non la generano mai: un beta di `"1.150"` o un fattore di crescita di `"1.025"` è
un decimale qualsiasi. I campi di
importo sono quelli la cui descrizione indica unità di valuta; ogni schema di input li
contrassegna con l'annotazione `x-fairmark-unit: "amount"`, così un client vede in anticipo dove
l'avvertenza può essere generata. Una stringa con la virgola decimale o con più punti
(`"1.000,5"`, `"1.000.000"`) non è un numero del formato standard ed è rifiutata con `FM-E001`
`type`.

Per leggere i numeri scritti in formato italiano, dichiarare l'opzione di esecuzione
`number_format` `it`: vedi [formati numerici](number-formats.md).

## Avvertenze in un'analisi

Un'analisi (`analysis.*`) riporta le avvertenze della valutazione di `base_input` una sola volta,
qualunque sia il numero di celle, scenari o barre, con i pointer dell'input sotto `/base_input`,
dopo la propria `FM-W016`. `analysis.goal_seek` riporta invece le avvertenze della valutazione
risolta, con i pointer del suo risultato sotto `/value/inner_value`; un'avvertenza sulla
variabile che ha risolto è collocata sul campo dell'intervallo di ricerca che ha fornito il
valore (`/bracket` per una soluzione interna all'intervallo, `/bracket/0` o `/bracket/1` a un
estremo), mai su `/base_input/<variabile>`, il cui valore il goal seek non usa (SPEC-0008 R28).
Per esempio, una crescita perpetua risolta sotto l'inflazione genera `FM-W004` su `/bracket`. La
stessa regola colloca i pointer dell'input delle voci di `not_computed` e dei controlli della
valutazione risolta. Ogni messaggio di un'avvertenza del metodo valutato inizia con una premessa
che indica l'input a cui si riferisce, `<method> on base_input: ` o
`<method> on base_input with <p> = <v>: `, come per gli errori
([codici di errore](errors.md#errori-del-metodo-valutato)). Una cella o uno scenario che
fallisce mantiene il suo errore compatto `{code, message, pointer, pointers, reason}` e non
aggiunge avvertenze; una barra del tornado che fallisce interrompe la richiesta con il suo errore.

Le avvertenze sull'input così come è stato letto (`FM-W001`, `FM-W018`, `FM-W017`) indicano i
valori di `base_input` con i loro pointer, tranne il valore che il goal seek sostituisce con la
sua variabile: quel valore non è mai usato, quindi non porta avvertenze. La correzione del metodo
valutato che `FM-W001` aggiunge per un campo di `base_input` inizia con
`<method> on base_input: `, perché indica il campo nei termini di quel metodo. I valori che
un'analisi indica per un altro campo (i valori di `rows` e `columns`, i valori degli override,
`low` e `high` del tornado, `target` e `bracket` del goal seek) prendono l'unità di quel campo
e non sono classificati come importi: non generano mai `FM-W018`.

## Come è mantenuto il catalogo

I codici sono dichiarati una sola volta nel core (`crates/fairmark-core/src/diagnostics.rs`) e
scritti solo tramite la sua API delle avvertenze. Un test fallisce quando un codice dichiarato dal
motore manca da questa pagina, quando un codice di questa pagina non è dichiarato o non ha un
punto di emissione, o quando il codice di produzione scrive una convenzione che inizia con
`warning` al di fuori dell'API.
