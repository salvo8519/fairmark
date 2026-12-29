---
source: methods/dcf-fcfe.md
source_hash: 9772acdc5c17
---
# DCF, flussi di cassa disponibili per gli azionisti (`dcf.fcfe`)

Valuta direttamente il capitale proprio di un'impresa attualizzando i flussi di cassa
disponibili per gli azionisti (FCFE) al costo del capitale proprio lungo da uno a tre stage
(fasi del periodo di previsione esplicita), aggiunge un valore terminale con approccio equity
side, poi aggiunge le attività non operative e sottrae i debt-like items e le partecipazioni di
minoranza. Il debito è già nei flussi, attraverso gli oneri finanziari e il net borrowing (nuovi
finanziamenti al netto dei rimborsi), quindi non si sottrae alcuna posizione finanziaria netta.
Ogni scelta che modifica il valore è un input esplicito, come in [`dcf.fcff`](dcf-fcff.md), che
usa lo stesso motore.

Versione del metodo: 7. La versione 7 calcola il valore terminale della tecnica annidata, la
crescita di un periodo `linear_decline`, un flusso fatto crescere dal precedente, la crescita
implicita dell'ultimo periodo fornito e il flusso a t = 0 di un'acquisizione, ciascuno in modo
esatto e arrotondato una sola volta (issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 6 calcola il TIR di un'acquisizione sul valore attuale netto della regola dei totali, come
[`dcf.fcff`](dcf-fcff.md) versione 8: con `entry_price`, il TIR e il valore attuale netto a quel
tasso possono spostarsi nelle ultime cifre; nient'altro cambia
([migrazione](../reference/migration.md#il-tir-della-regola-dei-totali)). La
versione 5 calcola i totali della regola dei totali (il valore attuale dei flussi espliciti, il
valore attuale dei FCFE espliciti e del valore terminale, il totale delle attività non operative, lo
stesso più le attività non operative, i totali dei debt-like items e delle partecipazioni di
minoranza, l'equity value e i totali di una costruzione dei flussi) ciascuno come un'unica somma
esatta dei valori mostrati, arrotondata una sola volta: differisce dalla versione 4 solo quando gli
importi di un totale insieme vanno oltre le cifre significative del tipo decimale, da 28 a 29 (vedi
la [guida alla migrazione](../reference/migration.md#la-regola-dei-totali)). I totali e le formule
di una tecnica di valore terminale annidata nel metodo seguono la stessa regola dalla versione 7
(issue #561). La versione 4 recepisce le modifiche di `dcf.fcff` versione 6 (vedi la [guida alla
migrazione](../reference/migration.md#metodi-dcf-pronti-per-la-promozione)); una posizione
finanziaria netta è rifiutata insieme agli altri rifiuti dell'input. La versione 3 recepisce le
modifiche del motore di [`dcf.fcff`](dcf-fcff.md) versione 5: ogni valore attuale e ogni fattore di
sconto riportato è calcolato dal fattore di capitalizzazione esatto e arrotondato una sola volta,
quindi i risultati possono variare nelle ultime cifre, verso il valore esatto; con un tasso per
periodo l'explain è una catena di crescite cumulate; un fattore di sconto oltre l'intervallo dei
decimali è `null` invece di un errore, e un valore oltre l'intervallo indica gli input da
modificare. La versione 2 modifica il contratto, non i numeri: `null` è letto come non fornito, le
stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di input, lo schema di
input pubblica i valori predefiniti e contrassegna i campi di importo con `x-fairmark-unit`. Vedi la
[migrazione dalla 0.1.0-alpha.1](../reference/migration.md). Dalla Decision 24 di SPEC-0001 (issue
#197) sono obbligatori soltanto i flussi e il costo del capitale proprio: una modifica additiva,
ogni input precedente dà lo stesso risultato.

## Input minimo

Bastano una lista di FCFE e un costo del capitale proprio:

```python
import fairmark as fm

r = fm.dcf.fcfe(flows=[80, 85, 92, 96, 101], cost_of_equity="0.11")
print(r.equity_value)
print([d["pointer"] for d in r.meta["defaults_applied"]])
```

In JSON: `{"stages": [{"flows": ["80", "85", "92", "96", "101"]}], "cost_of_equity": "0.11"}`.
I valori predefiniti documentati sono quelli di [`dcf.fcff`](dcf-fcff.md#input-minimo),
applicati dallo stesso motore e riportati allo stesso modo: uno stage con flussi è `given` e ha
tanti periodi quanti flussi, i termini sono `nominal`, la collocazione temporale dei flussi è
`end_of_period` e non c'è valore terminale (`none`, con un'avvertenza); le liste del passaggio
all'equity value non fornite sono `[]`. Un valore terminale può
essere fornito dall'analista come importo in N con approccio equity side,
`{"given": {"value": "1500"}}`: l'equity value in N, di qualunque segno, attualizzato come
quello di una tecnica.

## Formula

$$
FCFE_t = FCFF_t - (\text{oneri finanziari}_t - S_t) + \text{net borrowing}_t
\qquad
S_t = t \times D_t
$$

$$
V = \sum_{k=1}^{N} FCFE_k \, DF_k + TV_N \, DF_{TV}
\qquad
DF_k = \prod_{i=1}^{k} (1 + k_{e,i})^{-1}
$$

$$
Equity = V + \sum \text{attività non operative} - \sum \text{debt-like items} - \sum
\text{partecipazioni di minoranza}
$$

$k_{e,i}$ è il costo del capitale proprio del periodo i: un unico tasso per tutti i periodi e
per il valore terminale (`cost_of_equity`), oppure un tasso per periodo
(`cost_of_equity_per_period`) con il tasso della fase terminale (`terminal_cost_of_equity`).
I FCFE si attualizzano al costo del capitale proprio, non al WACC, perché il FCFE è la cassa
che resta agli azionisti dopo che i finanziatori sono stati pagati (CFA Institute, Free Cash
Flow Valuation; Damodaran, *Investment Valuation*, capitolo 14).

I flussi si ottengono esattamente come in [`dcf.fcff`](dcf-fcff.md): l'orizzonte esplicito N è
la somma dei periodi degli stage, e ogni stage è `given`, `constant_growth` o `linear_decline`,
con le stesse formule, la stessa collocazione temporale dei flussi (fine periodo o metà
periodo, con il momento di attualizzazione del valore terminale) e gli stessi termini nominali
e reali con l'inflazione attesa. Gli importi sono FCFE: forniti direttamente, generati dal base
flow $CF_0$ (il FCFE del periodo base) oppure costruiti dalle voci.

## FCFE dalle voci

Uno stage `given` può ricevere i flussi come voci in `lines`, un oggetto per periodo, con
`ebit`, `depreciation_and_amortisation`, `capital_expenditure`,
`change_in_net_working_capital`, `other_adjustments` facoltative (valore predefinito `[]`,
elencato in `meta.defaults_applied`) e, nella forma a importi, `operating_taxes`, più le voci finanziarie `interest_expense` (oneri finanziari) e
`net_borrowing` (positivo per nuovi finanziamenti) in ogni voce. Il FCFE di ogni periodo è
costruito come in [`dcf.free_cash_flows`](dcf-free-cash-flows.md):

- con `notional_tax_rate` e `negative_ebit`, le imposte sull'EBIT derivano dall'aliquota e lo
  scudo fiscale sugli oneri finanziari $S_t$ usa la stessa aliquota. Con `credit` gli oneri
  finanziari deducibili $D_t$ sono l'intero importo. Con `zero` non sorge alcun credito
  d'imposta su una perdita prima delle imposte, quindi gli oneri finanziari deducibili sono
  limitati al reddito imponibile disponibile,
  $D_t = \min(\text{oneri finanziari}_t, \max(EBIT_t, 0))$ (SPEC-0001 Decision 22): con EBIT
  negativo non c'è scudo fiscale e gli oneri finanziari sono sottratti per intero; con EBIT
  positivo ma inferiore agli oneri finanziari lo scudo è t × EBIT; il FCFE coincide allora con
  il calcolo dall'utile netto in ogni periodo;
- con `operating_taxes` in ogni voce, l'aliquota dello scudo fiscale è il campo obbligatorio
  `interest_tax_rate` e gli oneri finanziari sono interamente deducibili.

**Limiti dello scudo.** Lo scudo fiscale sugli oneri finanziari non modella il limite italiano
dell'articolo 96 TUIR (interessi passivi netti deducibili fino al 30 per cento del risultato
operativo lordo, ROL, con i riporti) né il riporto delle perdite fiscali: fornisci oneri
finanziari, imposte e aliquote coerenti con essi.

`dcf.fcfe` applica questa regola fin dalla versione 1, attraverso `dcf.free_cash_flows`
versione 2.

Le voci senza le voci finanziarie sono rifiutate: l'approccio equity side le richiede in ogni
periodo. Con `cash_flow_terms` real, gli oneri finanziari devono essere in termini reali: la
parte degli interessi nominali che compensa l'inflazione è, in termini reali, un rimborso di
capitale e va nel net borrowing. È una nota di documentazione: il motore non la verifica. Ogni passo della costruzione è nell'explain, con il prefisso "Build-up:", e la tabella
dei periodi indica che il flusso è stato costruito dalle voci.

## Coerenza con il tasso di attualizzazione

Il costo del capitale proprio presuppone di solito uno scudo fiscale pieno sugli oneri
finanziari in ogni periodo. Un beta con relevering secondo la formula di Hamada,
$\beta_L = \beta_U [1 + (1 - t) D/E]$, applica l'aliquota t all'intero importo degli oneri
finanziari ogni anno, come un costo del debito dopo le imposte $K_d \times (1 - t)$ in un WACC.
Con `zero`, un periodo con EBIT inferiore agli oneri finanziari, o negativo, ottiene uno scudo
minore, o nessuno: in quel periodo il FCFE e il costo del capitale proprio si basano su due
benefici fiscali del debito diversi, e il valore del periodo risulta sovrastimato.

Ciascuno di questi periodi emette l'avvertenza `FM-W020` in `diagnostics.warnings`, una per
periodo, sull'EBIT della voce dello stage (`/stages/{i}/lines/{k}/ebit`), con il periodo
numerato sull'orizzonte esplicito. Il messaggio confronta lo scudo applicato con lo scudo pieno,
entrambi scritti con gli input forniti, per esempio "0.24 × 60 (EBIT) instead of 0.24 × 100
(interest)", e la sua eco è in `explain.conventions`. L'avvertenza riguarda solo la forma ad
aliquota con `zero`: con `credit` lo scudo pieno si applica per definizione, e la forma a
importi applica `interest_tax_rate` all'intero importo degli oneri finanziari in ogni periodo.

Fairmark non rettifica il costo del capitale proprio. L'avvertenza si risolve fornendo il
costo del capitale proprio per periodo, `cost_of_equity_per_period`, ciascun tasso coerente con
lo scudo applicato nel suo periodo, per esempio da un beta con relevering all'aliquota effettiva
sugli oneri finanziari di quel periodo. Con i tassi per periodo `FM-W020` non è emessa: il
motore considera il tasso fornito per ciascuno di questi periodi coerente con lo scudo applicato
in quel periodo, e lo riporta in una convenzione per periodo, con lo scudo applicato e lo scudo
pieno scritti con gli input forniti, per esempio "free cash flow build-up (dcf.free_cash_flows
v4): interest tax shield of period 2 limited to the taxable income (treatment zero): 0.24 × 60
(EBIT) instead of 0.24 × 100 (interest); the rate of period 2 given in
`cost_of_equity_per_period` is taken as consistent with the shield applied in that period". La
deduzione resta visibile nell'explain; se i tassi ne tengano conto è un giudizio dell'analista,
che il motore non verifica. Si usi `credit` quando il risparmio d'imposta di una perdita è
disponibile.

## Tecniche del valore terminale con approccio equity side

L'oggetto `terminal` indica esattamente una tecnica con l'identificativo del suo metodo, come
in [`dcf.fcff`](dcf-fcff.md#tecniche-del-valore-terminale) (due o più opzioni sono un solo
errore `length` su `/terminal`), calcolata dal proprio metodo al
costo del capitale proprio della fase terminale. La tecnica deve seguire l'approccio equity
side:

| Tecnica | Con approccio equity side |
| --- | --- |
| [`tv.gordon`](tv-gordon.md), [`tv.h_model`](tv-h-model.md), [`tv.limited_horizon`](tv-limited-horizon.md) | Accettate: seguono l'approccio dei flussi che ricevono, qui i FCFE |
| [`tv.exit_multiple`](tv-exit-multiple.md) | `earnings` (P/E) o `book_value` (P/BV); `ebitda`, `ebit` e `revenue` sono multipli asset side e sono rifiutati con `FM-E019` |
| [`tv.normalised_income`](tv-normalised-income.md) | Un utile netto normalizzato con `basis` `equity`; `enterprise` è rifiutato con `FM-E019` |
| [`tv.liquidation`](tv-liquidation.md) | `basis` `equity`, con i debiti finanziari tra le passività; `enterprise` è rifiutato con `FM-E019` |
| [`tv.value_driver`](tv-value-driver.md) | Rifiutato con `FM-E019`: i suoi parametri, il NOPAT e il rendimento del nuovo capitale investito (RONIC), sono grandezze a livello d'impresa (asset side), quindi la formula del value driver non è prassi accettata con approccio equity side (SPEC-0001 Decision 23); usare `tv.gordon` con un flusso normalizzato in N + 1, oppure un multiplo di uscita sugli utili o sul valore contabile del capitale proprio |

Un valore terminale di Gordon sull'ultimo FCFE fatto crescere porta in perpetuo il net
borrowing di quel flusso. Nella fase di crescita stabile il net borrowing dovrebbe essere
quello che mantiene costante il rapporto di indebitamento dell'impresa, come nel FCFE in
crescita stabile di Damodaran, *Investment Valuation*, capitolo 14; quando l'ultimo anno
esplicito ha nuovi finanziamenti o rimborsi non ricorrenti, si indichi un FCFE normalizzato in
N + 1 (`first_flow` = `normalised_next_flow`). È una nota di documentazione: nessuna avvertenza
è riportata.

## Dal valore attuale dei FCFE all'equity value

Il valore attuale dei FCFE espliciti e del valore terminale è il valore del diritto degli
azionisti sui flussi operativi. Tre tipi di voci completano l'equity value:

| Voce | Input | Segno |
| --- | --- | --- |
| Attività non operative | `non_operating_assets`: `{"label", "value"}`, valori pari a zero o positivi | aggiunte |
| Debt-like items | `debt_like_items`: `{"label", "value", "measurement_basis", "basis_note"}`, valori pari a zero o positivi | sottratti |
| Partecipazioni di minoranza | `non_controlling_interests`: `{"label", "value", "measurement_basis", "basis_note"}`, valori pari a zero o positivi | sottratte |

Le voci e i loro criteri di valutazione funzionano come in
[`dcf.fcff`](dcf-fcff.md#dal-value-of-operations-allenterprise-value-e-allequity-value): ogni
importo è misurato alla data di valutazione e preso come fornito, ogni debt-like item e ogni
partecipazione di minoranza dichiara il proprio `measurement_basis`, e una lista non fornita
assume il valore predefinito documentato `[]`, elencato in `meta.defaults_applied` e riportato
come "none given". Il risultato non contiene né il value of operations né
l'enterprise value.

Come si tratta ogni voce con l'approccio equity side:

- **Debito e posizione finanziaria netta.** Il FCFE paga già gli oneri finanziari e registra
  i nuovi finanziamenti e i rimborsi, quindi il debito è nei flussi. Una
  `net_financial_position` è rifiutata con `FM-E019`: sottrarla conterebbe il debito due volte.
- **Disponibilità liquide.** La posizione finanziaria netta compensa anche le disponibilità
  liquide, quindi la liquidità non si sottrae né si aggiunge attraverso di essa. La liquidità
  non necessaria all'attività operativa, i cui interessi attivi non sono nel FCFE, è
  un'attività non operativa: va indicata in `non_operating_assets`. La liquidità i cui
  interessi attivi sono nel FCFE, o che serve all'attività operativa, è già valutata dai flussi
  e non si aggiunge.
- **Debt-like items.** Si sottraggono solo le obbligazioni i cui flussi non sono nel FCFE, per
  esempio un obbligo pensionistico non finanziato i cui contributi di ripianamento non sono nel
  piano. Un'obbligazione i cui pagamenti sono già nel FCFE non va sottratta di nuovo; il motore
  non controlla i doppi conteggi.
- **Partecipazioni di minoranza.** Si sottraggono quando i FCFE sono quelli del gruppo
  consolidato, che includono il 100% dei flussi delle controllate non interamente possedute.

Un equity value negativo è riportato come calcolato, con un'avvertenza, e mai riportato a zero.

## Prezzo di ingresso e rendimento di un'acquisizione

Con `entry_price`, il prezzo di ingresso dell'acquisizione alla data di valutazione (maggiore di
0), il risultato aggiunge `acquisition`, accanto al valore e mai al suo posto: il valore
confrontato, il VAN dell'acquisizione (il valore confrontato meno il prezzo) e il suo TIR.
Il prezzo è il prezzo dell'equity, confrontato con `equity_value`: `entry_price_basis` ha come default `equity`, riportato in `meta.defaults_applied`, e `enterprise` è rifiutato (`FM-E019`). Senza `entry_price`, `acquisition` è `null` e nient'altro cambia: ogni altro output è
identico, cifra per cifra, al risultato dello stesso input senza il prezzo.

Il TIR è un tasso per periodo nei termini dei flussi di cassa (reali o nominali, come
`cash_flow_terms`): il tasso al quale i flussi del DCF così come calcolati, prezzo compreso,
hanno valore zero:

- a $t = 0$, il prezzo pagato più le voci del bridge, come indicate alla data di valutazione: il
  valore confrontato meno il valore dei flussi attualizzati;
- ogni flusso dei periodi espliciti al suo tempo di attualizzazione ($k$, o $k - 0.5$ con la
  convenzione di metà periodo);
- il valore terminale al suo tempo di attualizzazione ($N$, o $N - 0.5$), come entrata fissa:
  il valore che il DCF ha calcolato al proprio tasso, mai ricalcolato a un tasso di prova.

L'altra lettura del rendimento, il tasso di attualizzazione al quale il valore del DCF con il
valore terminale ricalcolato è pari al prezzo, è [`analysis.goal_seek`](analysis-goal-seek.md)
sul costo del capitale proprio fornito (`/cost_of_equity`, oppure `/cost_of_equity_per_period`);
le convenzioni indicano quel campo e, quando `cash_flow_terms` e `discount_rate_terms`
differiscono, dicono che dà un tasso nei termini di `discount_rate_terms`. Il risolutore è quello di [`tvm.irr`](tvm-irr.md)
(griglia fissa, metodo di Newton, bisezione, tolleranza $10^{-18}$, 200 iterazioni, regola di
unicità); a fine periodo il TIR è uguale a quello di `tvm.irr` sugli stessi flussi, cifra per
cifra; il suo punto di partenza, 0,1, è fisso. Con la convenzione di metà periodo ogni fattore usa il tasso di prova, mezzi periodi
compresi. Quando il TIR non si può isolare (flussi di un solo segno, più tassi, una radice
ripetuta, nessuna convergenza) è `null` con una voce con codice di ragione `not_defined` che
nomina la condizione, anche i campi del risolutore sono `null`, e il valore e il VAN sono
comunque restituiti. Il prezzo non fa mai rifiutare il DCF: un VAN o un flusso del TIR oltre
l'intervallo dei decimali è `null`, elencato con il codice di ragione `out_of_range` e, tra gli
input da modificare, `/entry_price` con le voci del bridge che ne determinano la grandezza.

```python
import fairmark as fm

r = fm.dcf.fcfe(flows=[80, 85, 92, 96, 101], cost_of_equity="0.11", entry_price=300)
a = r.value["acquisition"]
assert a["basis"] == "equity"
print(a["npv"], a["irr"])  # VAN circa 31,5; TIR circa 0,149
```


## Esempio

Un piano con tre anni di FCFE forniti, poi tre anni in cui la crescita si riduce linearmente
dal 7% al 2,5%, poi una crescita stabile del 2,5%, a un costo del capitale proprio dell'11,5%:

```python
import fairmark as fm

r = fm.dcf.fcfe(
    [
        fm.dcf.given([180, 195, 210]),
        fm.dcf.linear_decline(3, from_growth="0.07", to_growth="0.025"),
    ],
    cash_flow_terms="nominal",
    discount_rate_terms="nominal",
    cost_of_equity="0.115",
    timing="end_of_period",
    terminal=fm.dcf.gordon("0.025", first_flow="last_flow_grown"),
    non_operating_assets=[{"label": "Excess cash, interest income not in the FCFE", "value": 140}],
    non_controlling_interests=[
        fm.dcf.bridge_claim("20% of Subsidiary A", 85, measurement_basis="fair_value")
    ],
)
print([row["growth"] for row in r.periods][3:])  # 0.055, 0.04, 0.025
print(r.bridge["pv_explicit_and_terminal"])      # 2269.51242269056513224936544...
print(r.equity_value)                            # 2269.51... + 140 − 85 = 2324.51...
print(r.terminal_value_weight)                   # 0.61677753424248815718841...
assert r.equity_value - r.bridge["pv_explicit_and_terminal"] == 140 - 85
```

FCFE costruiti dalle voci con oneri finanziari e net borrowing, e un multiplo di uscita P/E:

```python
r = fm.dcf.fcfe(
    [
        fm.dcf.given_lines(
            [
                {"ebit": 400, "depreciation_and_amortisation": 60, "capital_expenditure": 80,
                 "change_in_net_working_capital": 10, "interest_expense": 30,
                 "net_borrowing": 20},
                {"ebit": 430, "depreciation_and_amortisation": 64, "capital_expenditure": 85,
                 "change_in_net_working_capital": 11, "interest_expense": 31,
                 "net_borrowing": 15},
            ]
        )
    ],
    notional_tax_rate="0.24",
    negative_ebit="zero",
    cash_flow_terms="nominal",
    discount_rate_terms="nominal",
    cost_of_equity="0.11",
    timing="end_of_period",
    terminal=fm.dcf.exit_multiple("12", "earnings", 300),
)
print([row["flow"] for row in r.periods])  # 274 − 30 × 0.76 + 20 = 271.2; 286.24
print(r.terminal["terminal_value"])        # 12 × 300 = 3600
```

Senza debito, i FCFE coincidono con i FCFF e `dcf.fcfe` a un costo del capitale proprio pari
al WACC dà l'equity value di `dcf.fcff` senza posizione finanziaria netta, fino all'ultima
cifra.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `stages` | Da uno a tre stage di FCFE, in ordine: `{"periods", "projection", ...}` con `flows` o `lines` (`given`), `growth` (`constant_growth`) oppure `from_growth` e `to_growth` (`linear_decline`); uno stage di flussi forniti può essere soltanto `{"flows": [...]}` | obbligatorio |
| `stages[].projection`, `stages[].periods` | Come in [`dcf.fcff`](dcf-fcff.md#input) | `given` e il numero di flussi o di `lines`, per uno stage con `flows` o `lines` |
| `base_flow` | FCFE del periodo base $CF_0$, quando il primo stage è generato | obbligatorio per un primo stage generato; rifiutato altrimenti |
| `notional_tax_rate` | Aliquota fiscale sull'EBIT per gli stage con `lines`, usata anche per lo scudo fiscale sugli oneri finanziari; in alternativa a `operating_taxes` in ogni voce | nessuno; rifiutata senza `lines` |
| `negative_ebit` | `credit` o `zero`, per gli stage con `lines` e `notional_tax_rate` | obbligatorio con `notional_tax_rate`; rifiutato altrimenti |
| `interest_tax_rate` | Aliquota dello scudo fiscale per gli stage con `lines` e `operating_taxes` | obbligatoria in quel caso; rifiutata altrimenti |
| `cash_flow_terms` | `nominal` oppure `real`: termini di ogni importo e di ogni tasso di crescita | `nominal`, riportato |
| `discount_rate_terms` | `nominal` oppure `real`: termini dei costi del capitale proprio; se diversi da `cash_flow_terms`, l'inflazione attesa è obbligatoria e i tassi sono convertiti nei termini dei flussi di cassa | `nominal`, riportato |
| `inflation`, `inflation_per_period`, `terminal_inflation` | Inflazione attesa, come in [`dcf.fcff`](dcf-fcff.md#termini-nominali-e-reali) | nessuna |
| `cost_of_equity` | Un unico costo del capitale proprio per tutti i periodi e per il valore terminale, frazione decimale | questo oppure `cost_of_equity_per_period` |
| `cost_of_equity_per_period` | Un costo del capitale proprio per ogni periodo dell'orizzonte esplicito | questo oppure `cost_of_equity` |
| `terminal_cost_of_equity` | Costo del capitale proprio della fase terminale | obbligatorio con `cost_of_equity_per_period` quando il valore terminale usa un tasso terminale; rifiutato con `cost_of_equity` e quando non è usato alcun tasso terminale |
| `timing` | `end_of_period` oppure `mid_period` | `end_of_period`, riportato |
| `terminal_discount_time` | `horizon` (t = N) oppure `mid_period` (t = N − 0.5) | obbligatorio con `mid_period` e un valore terminale; rifiutato con `end_of_period` e senza valore terminale |
| `terminal` | Una tecnica con approccio equity side indicata con l'identificativo del suo metodo, un importo fornito `{"given": {"value"}}` (l'equity value in N), oppure `{"none": {}}` | `none`, riportato con un'avvertenza |
| `net_financial_position` | Rifiutata con `FM-E019`: il debito è nei FCFE | non accettata |
| `non_operating_assets` | Lista di `{"label", "value"}`, valori pari a zero o positivi, aggiunte | `[]`, elencato in `meta.defaults_applied` |
| `debt_like_items` | Lista di `{"label", "value", "measurement_basis", "basis_note"}`, valori pari a zero o positivi, sottratti | `[]`, elencato in `meta.defaults_applied` |
| `non_controlling_interests` | Partecipazioni di minoranza: lista di `{"label", "value", "measurement_basis", "basis_note"}`, valori pari a zero o positivi, sottratte | `[]`, elencato in `meta.defaults_applied` |
| `entry_price` | Prezzo dell'equity alla data di valutazione, in unità di valuta, maggiore di 0 | nessuno: nessun `acquisition` |
| `entry_price_basis` | `equity`; `enterprise` è rifiutato; richiede `entry_price` | `equity` con un prezzo, riportato |

## Output

| Campo | Significato |
| --- | --- |
| `basis` | `equity` |
| `equity_value` | Valore attuale dei FCFE espliciti e del valore terminale, più le attività non operative, meno i debt-like items e le partecipazioni di minoranza |
| `pv_explicit_period` | Valore attuale dei FCFE espliciti |
| `terminal_value_weight` | Valore attuale del valore terminale diviso per la somma del valore attuale dei FCFE espliciti e del valore attuale del valore terminale; `null` quando la somma è zero, elencato in `diagnostics.not_computed` (`not_defined`) |
| `periods` | Per periodo, come in `dcf.fcff`: stage, proiezione, crescita applicata, flusso, tasso di attualizzazione fornito, tasso usato, inflazione usata, fattore di sconto (`null` quando supera l'intervallo dei decimali), valore attuale |
| `terms` | Termini dei flussi e dei tassi, conversione, tasso terminale fornito e usato, crescita perpetua in entrambi i termini |
| `terminal` | Tecnica (un'enumerazione, come in `dcf.fcff`) e versione del suo metodo, tasso terminale, valore in N, momento di attualizzazione, fattore, valore attuale, output proprio della tecnica con il suo discriminante `technique`; un campo che non si applica è `null` ed elencato in `diagnostics.not_computed`; il tasso terminale è usato solo quando il valore terminale lo usa, come in `dcf.fcff` |
| `bridge` | `pv_explicit_and_terminal`, ogni attività non operativa, debt-like item e partecipazione di minoranza con la sua descrizione e il suo criterio di valutazione, il totale di ciascuna lista ed `equity_value` |
| `acquisition` | Con `entry_price`: il prezzo, la sua base, il valore confrontato, il VAN e il TIR dell'acquisizione e i campi del risolutore (`uniqueness_verified`, `npv_at_irr`, `solver`, uno tra `newton`, `bisection` e `grid_exact_root`, i valori di `solver` in `tvm.irr` e `tvm.xirr`, `iterations`, `tolerance`); `null` senza prezzo; un campo non calcolato è `null` ed elencato in `diagnostics.not_computed` |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Approccio | equity side: FCFE attualizzati al costo del capitale proprio; equity value direttamente, senza posizione finanziaria netta | fissato dal metodo |
| FCFE di uno stage `given` | importi (`flows`) o voci con oneri finanziari e net borrowing (`lines`) | uno dei due, obbligatorio |
| Scudo fiscale sugli oneri finanziari | t × oneri finanziari deducibili, con t l'aliquota sull'EBIT o `interest_tax_rate`; gli oneri deducibili sono l'intero importo con `credit` e nella forma a importi, e min(oneri finanziari, max(EBIT, 0)) con `zero` (Decision 22) | fisso |
| Stage, tasso di attualizzazione, termini, inflazione, collocazione temporale dei flussi, momento di attualizzazione del valore terminale | come in [`dcf.fcff`](dcf-fcff.md), con il costo del capitale proprio come tasso di attualizzazione | come in `dcf.fcff`: stage e tasso di attualizzazione obbligatori; per impostazione predefinita flussi forniti, termini `nominal` e collocazione `end_of_period` |
| Opzione del valore terminale | una tecnica con approccio equity side, al costo del capitale proprio della fase terminale; `given`, un importo in N con approccio equity side; `none` | `none` |
| Voci del passaggio all'equity value | misurate alla data di valutazione come fornite; una lista non fornita è nessuna voce | `[]`, elencato in `meta.defaults_applied` |
| Segni delle voci | attività non operative aggiunte; debt-like items e partecipazioni di minoranza sottratti | fissi |
| Criterio di valutazione dei debt-like items e delle partecipazioni di minoranza | `book_value`, `market_value`, `fair_value`, `present_value`, `other` (con `basis_note`); riportato, non usato nel calcolo | obbligatorio per ogni voce |
| Prezzo di ingresso | il prezzo dell'equity, confrontato con l'equity value | `equity`, elencato in `meta.defaults_applied` |
| TIR dell'acquisizione | il prezzo e le voci del bridge a $t = 0$, ogni flusso al suo tempo di attualizzazione, il valore terminale come entrata fissa (sommato all'ultimo flusso esplicito quando ne condivide il tempo: la loro somma esatta arrotondata una sola volta, un solo flusso); la funzione portata a zero è il VAN della regola dei totali, ogni valore attuale arrotondato una sola volta e la loro somma esatta arrotondata una sola volta; l'altra lettura è `analysis.goal_seek` | fissa |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

Le avvertenze di `dcf.fcff` si applicano invariate, in `diagnostics.warnings` con la loro eco in
`explain.conventions` (crescita su un flusso negativo, un `linear_decline` la cui crescita sale,
crescita discontinua di un ultimo stage generato, momento di attualizzazione del valore
terminale con la convenzione di metà periodo, crescita perpetua inferiore all'inflazione,
assenza del valore terminale, valore terminale fornito negativo, un peso del valore terminale
non significativo); per i flussi forniti l'explain riporta la crescita implicita dell'ultimo
periodo fornito invece di confrontarla, come in `dcf.fcff`. Un equity value negativo è
riportato come avvertenza, mai riportato a zero, e un periodo di voci il cui scudo fiscale sugli oneri finanziari è limitato
con `zero` emette `FM-W020`, salvo che il costo del capitale proprio sia fornito per periodo
(si veda "Coerenza con il tasso di attualizzazione").

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Come in [`dcf.fcff`](dcf-fcff.md#errori), con i campi del costo del capitale proprio al posto di quelli del WACC (per esempio `/terminal_cost_of_equity` insieme a `cost_of_equity`); un campo di `dcf.fcff` che questo metodo non ha, come `wacc`; `lines` senza `interest_expense` e `net_borrowing`; `interest_tax_rate` senza `lines` |
| `FM-E003` | Un costo del capitale proprio, fornito o convertito, oppure un'inflazione attesa è pari o inferiore a −100% (per esempio `/cost_of_equity_per_period/2`) |
| `FM-E004` | La crescita perpetua è pari o superiore al costo del capitale proprio della fase terminale nei termini dei flussi di cassa |
| `FM-E008` | Un valore oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$, localizzato come in [`dcf.fcff`](dcf-fcff.md#errori), con il costo del capitale proprio fornito (`/cost_of_equity` o `/cost_of_equity_per_period`) come tasso di attualizzazione. Un fattore di sconto oltre l'intervallo mentre il valore attuale vi rientra è `null`, elencato in `diagnostics.not_computed` con il codice di motivo `out_of_range` |
| `FM-E018` | Un parametro della tecnica del valore terminale è fuori dal suo dominio, come in `dcf.fcff` |
| `FM-E019` | È fornita una `net_financial_position` (riportata con ogni altro rifiuto dell'input); oppure la tecnica del valore terminale segue l'approccio asset side: un multiplo di uscita su `ebitda`, `ebit` o `revenue`, un reddito normalizzato o una liquidazione con `basis` enterprise, oppure `tv.value_driver`, il cui NOPAT e il cui RONIC sono grandezze a livello d'impresa (Decision 23) |
| `FM-E024` | `cash_flow_terms` e `discount_rate_terms` sono diversi e non è fornita l'inflazione attesa; il messaggio indica quando uno dei due ha assunto il valore predefinito |
| `FM-E025` | Un conteggio non corrisponde agli stage: flussi o voci, costi del capitale proprio o inflazione per periodo, oppure un base flow fuori posto, riportato con ogni altro rifiuto |
| `FM-E027` | Nessun costo del capitale proprio: né `cost_of_equity` né `cost_of_equity_per_period`; `missing_any_of` elenca `["/cost_of_equity"]` e `["/cost_of_equity_per_period"]`, con `/terminal_cost_of_equity` nel secondo insieme quando il valore terminale usa un tasso terminale; il messaggio termina con "the inputs given compute no output" (SPEC-0007 R21) |
| `FM-E001` | `entry_price` pari a zero o negativo (`reason` `range`), o `entry_price_basis` senza `entry_price` (`reason` `requires`) |
| `FM-E019` | `entry_price_basis` è `enterprise`: `dcf.fcfe` valuta solo l'equity |

Ogni errore indica il campo con il suo JSON Pointer, per esempio
`/cost_of_equity_per_period/2`, e la correzione da apportare, compresi gli errori rilevati
durante la lettura dell'input: un campo mancante o sconosciuto
(`/terminal/tv.gordon/first_flow`), un tipo errato o una scelta sconosciuta
(`/stages/0/projection`, con i valori ammessi).

## Precisione

Il motore è quello di `dcf.fcff`: ogni valore attuale e ogni fattore di sconto riportato è il valore
correttamente arrotondato della sua formula, al massimo mezza unità della sua ultima cifra dal
valore esatto, a fine periodo e a metà periodo ([precisione dei valori
calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). Il valore attuale dei
flussi espliciti, il valore attuale dei FCFE espliciti e del valore terminale, il totale delle
attività non operative, lo stesso più le attività non operative, i totali dei debt-like items e
delle partecipazioni di minoranza e l'equity value sono ciascuno la somma esatta dei valori mostrati
nelle loro righe, arrotondata una sola volta (la regola dei totali); lo stesso vale per i totali e
le formule di una tecnica di valore terminale annidata (SPEC-0006 R11, R12). Il passaggio che
precede la sottrazione dei debt-like items e delle partecipazioni di minoranza è lo stesso totale
dell'enterprise value di `dcf.fcff`, quindi i due metodi coincidono fino all'ultima cifra sugli
stessi flussi senza debito. I casi di riferimento derivati dal calcolo indipendente sono verificati
entro $10^{-20}$.

## Verificato con

- Un'implementazione indipendente a 50 cifre, `scripts/reference_dcf.py` (`dcf_fcfe`), per ogni
  caso di riferimento derivato dal calcolo indipendente in `tests/golden/dcf.fcfe/`: tre stage
  con un costo del capitale proprio per periodo e le voci del passaggio all'equity value, un
  multiplo di uscita P/E, un utile netto normalizzato, flussi reali con inflazione con la
  convenzione di metà periodo, un equity value negativo; e su una griglia di stage, tassi e
  collocazioni temporali dei flussi.
- Stage con `lines`: la costruzione a 50 cifre di `scripts/reference_free_cash_flows.py`
  (`equity_stages_with_flows`) composta con `scripts/reference_dcf.py`, in entrambe le forme
  fiscali e con il trattamento `zero` di un EBIT negativo e di un EBIT positivo ma inferiore agli
  oneri finanziari (`stage-with-build-up-lines-*.yaml`).
- Coerenza con `dcf.fcff` (test parametrizzati con seme fisso): senza debito e senza net borrowing, l'equity
  value di `dcf.fcfe` è uguale all'equity value di `dcf.fcff` sugli stessi flussi, con un WACC
  pari al costo del capitale proprio e le stesse voci, fino all'ultima cifra; anche su voci con
  oneri finanziari e net borrowing pari a zero.
- L'identità di R24 su voci casuali: equity value = valore attuale dei FCFE e del valore
  terminale + attività non operative − debt-like items − partecipazioni di minoranza.
- Valori predefiniti documentati (Decision 24): l'input minimo e un valore terminale fornito con
  approccio equity side, confrontati con `scripts/reference_dcf.py`, che assegna i valori
  predefiniti con un proprio codice (`flows-only-single-cost-of-equity.yaml`,
  `terminal-given-equity-basis.yaml`).
