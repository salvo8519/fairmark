---
source: concepts/financial-statements.md
source_hash: 43bfb6d4d74f
---
# Dal bilancio agli input della valutazione

La maggior parte degli input di una valutazione proviene dal bilancio d'esercizio. In Italia una
società non quotata lo deposita negli schemi del Codice civile (art. 2424 e 2425, forma
abbreviata art. 2435-bis); una banca o un analista spesso lo ha già riclassificato. I metodi di
Fairmark non leggono il bilancio direttamente: accettano importi con un significato definito,
come un reddito operativo, una posizione finanziaria netta o una variazione del capitale
circolante. Un metodo,
[`statements.reorganise`](../methods/statements-reorganise.md), trasforma il bilancio in quegli
importi, così che nessun valore venga copiato o ricalcolato a mano tra il bilancio depositato e
la valutazione.

## Una riclassificazione, molti utilizzi

`statements.reorganise` legge ogni esercizio in una di due forme:

- **civilistica**: gli aggregati degli schemi civilistici, come depositati;
- **riclassificata**: totali già riclassificati, per esempio dalla pratica di fido di una
  banca; oppure solo alcuni di essi, quando l'analista dispone soltanto di quelli.

Ogni importo è facoltativo. Ciò che gli input consentono è calcolato; ciò che non consentono è
`null` ed è elencato in `diagnostics.not_computed` con gli input che lo renderebbero
calcolabile. Un importo mancante non è mai considerato pari a zero, e ogni relazione tra totali
forniti è verificata in modo esatto.

Il risultato restituisce, per ogni esercizio, lo stato patrimoniale riclassificato in ciò che
l'impresa impiega nella gestione (operating fixed assets, operating working capital, operating
provisions: il capitale investito), ciò che detiene fuori dalla gestione (attività non
operative) e come è finanziata (patrimonio netto, quasi-equity items, posizione finanziaria
netta, debt-like items); il conto economico per natura riclassificato nei suoi livelli, dal
valore della produzione all'utile netto; e gli importi correnti e non correnti. Tra esercizi
consecutivi restituisce le variazioni esatte degli importi dello stato patrimoniale.

| Output di `statements.reorganise` | Input di |
| --- | --- |
| `net_financial_position.position`, `non_operating_assets`, `debt_like_items` | il bridge dal valore delle attività operative al capitale proprio di [`dcf.fcff`](../methods/dcf-fcff.md) |
| `operating_profit`, `depreciation_and_amortisation` di un esercizio | `ebit` e `depreciation_and_amortisation` di [`dcf.free_cash_flows`](../methods/dcf-free-cash-flows.md) |
| `changes[p].change_in_operating_working_capital` | `change_in_net_working_capital` di `dcf.free_cash_flows` per l'esercizio successivo della coppia |
| `current_non_current` | [`ratios.liquidity`](../methods/ratios-liquidity.md) e [`ratios.capital_structure`](../methods/ratios-capital-structure.md) |
| `revenue`, `ebitda` con `ebitda_definition`, `net_income`, `invested_capital` | [`ratios.profitability`](../methods/ratios-profitability.md) |
| `profit_before_financing_and_taxes`, `interest_and_other_financial_charges` | [`ratios.debt_service`](../methods/ratios-debt-service.md) |

Ogni output mantiene il suo significato e il suo segno nel metodo che lo riceve: una variazione
dell'operating working capital è positiva per un aumento in entrambi i casi, e una posizione
finanziaria netta è positiva per un indebitamento netto.

## Le scelte sono dell'analista

Una riclassificazione richiede giudizio: se le immobilizzazioni finanziarie servono la gestione,
se i finanziamenti dei soci sono debito o quasi-equity, quanta cassa serve alla gestione. Il
metodo non le indovina mai. Le scelte che lo schema civilistico non può risolvere sono
classificazioni obbligatorie; le rettifiche spostano un importo con un'etichetta e un motivo.
Ogni destinazione, valore predefinito e rettifica è riportato, in `assignments`,
`adjustments_applied`, `meta.defaults_applied` ed `explain.conventions`, così che un revisore
legga nel risultato come è stato collocato ogni importo.

## Da uno a più esercizi

Con più esercizi, ogni esercizio è datato e gli esercizi possono essere forniti in qualsiasi
ordine; il risultato li restituisce in ordine cronologico. Le classificazioni sono indicate una
volta per tutti gli esercizi; le rettifiche sono fornite per esercizio. Le variazioni tra
esercizi consecutivi sono calcolate dagli importi che ogni esercizio restituisce, quindi
includono ogni classificazione e rettifica di ciascun esercizio, e una convenzione indica quando
due esercizi differiscono per forma, schema o scelte. Gli investimenti (capital expenditure) non
sono stimati da queste variazioni: cessioni, svalutazioni e rivalutazioni non sono negli
aggregati.
