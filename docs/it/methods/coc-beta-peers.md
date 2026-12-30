---
source: methods/coc-beta-peers.md
source_hash: 3fae990e618c
---
# Beta da società comparabili (`coc.beta_peers`)

Stima il beta di una società non quotata a partire da società comparabili quotate (peers), con
una di due procedure che scegli tu: l'unlevering del beta di ciascuna comparabile e
l'aggregazione dei beta unlevered, oppure l'aggregazione dei beta levered e l'unlevering del
risultato al D/E di settore. In entrambi i casi al beta unlevered si applica il relevering alla
struttura finanziaria della società oggetto di valutazione, con le formule di
[`coc.beta_relever`](coc-beta-relever.md). I D/E delle comparabili e della società portano le
dichiarazioni della struttura finanziaria.

Versione del metodo: 4. La versione 4 richiede `procedure` e le dichiarazioni
(`debt_to_equity_basis`, `capital_structure_reference`, `debt_definition`), aggiunge la procedura
`aggregate_then_unlever`, accetta il D/E di una comparabile come suo debito e capitale proprio e
restituisce la media e la mediana dei beta levered; con `unlever_each_then_aggregate` i numeri
della versione 3 sono invariati. Vedi la [migrazione](../reference/migration.md#struttura-finanziaria-dichiarata-e-due-procedure-per-il-beta-da-comparabili).
La versione 3 calcola i fattori di leva, i beta unlevered, la mediana e il beta relevered, e somma
i beta unlevered con la regola dei totali, ciascuno in modo esatto e arrotondato una sola volta
(issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 2 modifica il contratto, non i numeri: `null` è letto come non fornito e le stringhe
decimali seguono la grammatica dei numeri pubblicata nello schema di input. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Con `unlever_each_then_aggregate`:

$$
\beta_{U,i} = \frac{\beta_{L,i} + \beta_D\, k_i}{1 + k_i},
\qquad
\bar\beta_U = \operatorname{mean}\ \text{or}\ \operatorname{median}(\beta_{U,i})
$$

Con `aggregate_then_unlever`:

$$
\beta_S = \operatorname{mean}\ \text{or}\ \operatorname{median}(\beta_{L,i}),
\qquad
\bar\beta_U = \frac{\beta_S + \beta_D\, k_s}{1 + k_s}
$$

e in entrambe

$$
\beta_L = \bar\beta_U + (\bar\beta_U - \beta_D)\, k^{*}
$$

dove $k_i = (1 - t_i)\,(D/E)_i$ (Hamada) oppure $(D/E)_i$ (Harris-Pringle) per la comparabile
$i$, $k_s$ è lo stesso fattore al D/E di settore e a `sector_tax_rate`, e $k^{*}$ al D/E e
all'aliquota fiscale della società. Il D/E di settore è `aggregate`, $\sum D_i / \sum E_i$,
oppure `median`, la mediana dei $(D/E)_i$. Con un numero pari di valori la mediana è la media
dei due valori centrali. Il D/E di una comparabile fornita come `debt` ed `equity` è
$D_i / E_i$, calcolato in modo esatto e arrotondato una sola volta.

## Due procedure

Le due procedure danno numeri diversi: la media e l'unlevering non commutano, quindi la scelta è
un input, `procedure`, senza default, ed è riportata nelle convenzioni.

- **`aggregate_then_unlever`.** Damodaran calcola prima la media dei beta di regressione e ne
  esegue l'unlevering al D/E di settore, perché "unlevering an erroneous regression beta is
  likely to compound the error" (*Investment Valuation*, capitolo 8, p. 23 della numerazione a
  stampa); "I prefer to average first and then unlever" ("Ten Questions about Bottom-up Betas",
  domanda 5). Il D/E di settore è la mediana o il D/E aggregato delle comparabili, come quella
  pagina consiglia, e l'aliquota fiscale è quella dell'analista (`sector_tax_rate`): "to be
  safe, go with a marginal tax rate" (la stessa domanda). Con `aggregate`, ogni comparabile
  fornisce il suo debito e il suo capitale proprio.
- **`unlever_each_then_aggregate`.** Una procedura che Fairmark offre: l'unlevering di ciascuna
  comparabile al suo D/E e alla sua aliquota fiscale, poi la media o la mediana dei beta
  unlevered. Nessuna fonte letta indica questo ordine, quindi qui non gliene è attribuita
  alcuna.

Nessuna fonte letta lega l'ordine alla configurazione di valore. Il D/E di ciascuna comparabile dovrebbe
essere a valori di mercato (`debt_to_equity_basis` registra la base usata), e la sua aliquota fiscale (procedura 1) è la scelta dell'analista tra
l'aliquota marginale e quella effettiva. Gli importi `debt` ed `equity` di tutte le comparabili
sono in un'unica valuta e unità: nessun campo lo registra e il motore non può verificarlo.

L'esempio svolto del capitolo 8 di Damodaran (Vans Shoes, pp. 26-28 della numerazione a stampa)
esegue l'unlevering alla media semplice dei D/E delle comparabili (Table 8.2, "Average
(Simple)") con un'aliquota effettiva. Fairmark non offre la media semplice dei D/E, perché il
consiglio successivo di Damodaran nella pagina delle Ten Questions è di usare la mediana o il D/E
aggregato, dato che i valori anomali fanno "go haywire" le medie semplici (domanda 5). Quell'esempio
quindi non si può riprodurre con la versione 4.

## Esempio

Cinque comparabili, l'unlevering di ciascuna con Hamada; alla mediana si applica il relevering a
D/E 0.5 con aliquota fiscale 24%. Poi tre comparabili fornite come debito e capitale proprio: alla
media dei loro beta levered si applica l'unlevering al D/E di settore aggregato.

```python
from decimal import Decimal

import fairmark as fm

declared = {
    "debt_to_equity_basis": "market_value",
    "capital_structure_reference": "target",
    "debt_definition": "gross",
}
peers = [
    {"name": "Peer A", "levered_beta": "1.15", "debt_to_equity": "0.40", "tax_rate": "0.24"},
    {"name": "Peer B", "levered_beta": "0.95", "debt_to_equity": "0.20", "tax_rate": "0.25"},
    {"name": "Peer C", "levered_beta": "1.30", "debt_to_equity": "0.75", "tax_rate": "0.21"},
    {"name": "Peer D", "levered_beta": "1.05", "debt_to_equity": "0.35", "tax_rate": "0.24"},
    {"name": "Peer E", "levered_beta": "0.88", "debt_to_equity": "0.10", "tax_rate": "0.28"},
]
r = fm.coc.beta_peers(
    peers,
    formula="hamada",
    statistic="median",
    procedure="unlever_each_then_aggregate",
    target_debt_to_equity="0.5",
    target_tax_rate="0.24",
    **declared,
)
# La mediana è Peer B: 0.95 / (1 + 0.75 × 0.2) = 0.95 / 1.15; relevering × (1 + 0.76 × 0.5)
assert r.median_unlevered_beta == Decimal("0.8260869565217391304347826087")
assert r.mean_unlevered_beta == Decimal("0.8349189472537530893029774557")
assert r.relevered_beta == Decimal("1.14")
assert r.median_levered_beta == Decimal("1.05")
assert r.sector_debt_to_equity is None

sector = fm.coc.beta_peers(
    [
        {"name": "Peer A", "levered_beta": "1.2", "debt": "40", "equity": "100"},
        {"name": "Peer B", "levered_beta": "0.9", "debt": "5", "equity": "50"},
        {"name": "Peer C", "levered_beta": "1.8", "debt": "150", "equity": "250"},
    ],
    formula="hamada",
    statistic="mean",
    procedure="aggregate_then_unlever",
    sector_debt_to_equity_measure="aggregate",
    sector_tax_rate="0.25",
    target_debt_to_equity="0.5",
    target_tax_rate="0.25",
    **declared,
)
# D/E di settore 195 / 400 = 0.4875; unlevering della media dei beta levered 1.3:
# 1.3 / (1 + 0.75 × 0.4875)
assert sector.sector_debt_to_equity == Decimal("0.4875")
assert sector.selected_unlevered_beta == Decimal("0.9519450800915331807780320366")
assert sector.relevered_beta == Decimal("1.3089244851258581235697940503")
assert sector.unlevered_betas is None
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `peers` | Società comparabili, almeno una: `name`, `levered_beta`, oppure `debt_to_equity` (non negativo) oppure `debt` (zero o più) ed `equity` (maggiore di zero), importi in un'unica valuta e unità, e `tax_rate` (da 0 incluso a 1 escluso) solo con `unlever_each_then_aggregate`; `name` è usato solo nella tracciabilità del calcolo | obbligatorio |
| `formula` | `hamada` oppure `harris_pringle`, usata sia per l'unlevering sia per il relevering | obbligatorio |
| `statistic` | `mean` (media) oppure `median` (mediana): dei beta unlevered con `unlever_each_then_aggregate`, dei beta levered con `aggregate_then_unlever` | obbligatorio |
| `procedure` | `unlever_each_then_aggregate` oppure `aggregate_then_unlever` | obbligatorio |
| `sector_debt_to_equity_measure` | `aggregate` (somma dei debiti sulla somma del capitale proprio) oppure `median` (dei D/E); solo con `aggregate_then_unlever` | obbligatorio con `aggregate_then_unlever` |
| `sector_tax_rate` | Aliquota fiscale per l'unlevering del beta di settore, frazione decimale da 0 (incluso) a 1 (escluso); solo con `aggregate_then_unlever` | obbligatorio con `aggregate_then_unlever` |
| `target_debt_to_equity` | D/E della società oggetto di valutazione, decimale, non negativo | obbligatorio |
| `target_tax_rate` | Aliquota fiscale della società oggetto di valutazione, frazione decimale da 0 (incluso) a 1 (escluso) | obbligatorio |
| `debt_beta` | Beta del debito, adimensionale, applicato alle comparabili e alla società | `0` (debito privo di rischio) |
| `debt_to_equity_basis` | `market_value` o `book_value`, un'unica base per le comparabili e la società | obbligatorio |
| `debt_to_equity_basis_justification` | La convenzione che prescrive i valori contabili; obbligatoria con `book_value`, rifiutata con `market_value` | nessuno |
| `capital_structure_reference` | La struttura che `target_debt_to_equity` descrive: `current`, `target`, `industry`, `planned_by_buyer`, `implied_by_valuation` o `prescribed` | obbligatorio |
| `prescribed_reference` | La norma o la clausola contrattuale che fissa la struttura; obbligatoria con `prescribed`, rifiutata con ogni altro riferimento | nessuno |
| `debt_definition` | `gross` o `net`, la stessa per le comparabili, la società e il passaggio all'equity value | obbligatorio |

Un valore predefinito applicato a un campo non fornito è elencato in `meta.defaults_applied` e
riportato per primo in `explain.conventions` (si veda
[tracciabilità del calcolo](../concepts/audit-trail.md)).

Un campo dell'altra procedura è rifiutato (`FM-E001`, motivo `requires`), mai ignorato. Le
dichiarazioni sono quelle di [`coc.wacc`](coc-wacc.md#struttura-finanziaria-dichiarata); non
cambiano alcun numero.

## Output

| Campo | Significato |
| --- | --- |
| `unlevered_betas` | Beta unlevered di ciascuna comparabile, nell'ordine di input; `null` con `aggregate_then_unlever` |
| `mean_unlevered_beta` | Media aritmetica dei beta unlevered; `null` con `aggregate_then_unlever` |
| `median_unlevered_beta` | Mediana dei beta unlevered; `null` con `aggregate_then_unlever` |
| `mean_levered_beta` | Media aritmetica dei beta levered, in entrambe le procedure |
| `median_levered_beta` | Mediana dei beta levered, in entrambe le procedure |
| `sector_debt_to_equity` | Il D/E di settore; `null` con `unlever_each_then_aggregate` |
| `selected_unlevered_beta` | Il beta unlevered selezionato: la statistica dei beta unlevered, oppure la statistica dei beta levered dopo l'unlevering al D/E di settore |
| `relevered_beta` | Beta levered ottenuto con il relevering del beta unlevered selezionato alla struttura finanziaria della società |

Entrambe le statistiche sono sempre restituite, così l'effetto della scelta è visibile. Un output
dell'altra procedura è `null` ed è elencato in `diagnostics.not_computed` con il codice di motivo
`not_applicable`. I passaggi mostrano il D/E di ciascuna comparabile fornita come importi,
ciascuna comparabile per nome (procedura 1) oppure le somme e il D/E di settore (procedura 2), le
statistiche e il beta relevered.

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Procedura | `unlever_each_then_aggregate`, `aggregate_then_unlever` | nessuno: va scelta |
| Formula | Hamada, Harris-Pringle | nessuno: va scelta |
| Statistica | media, mediana (media dei due valori centrali per un numero pari) | nessuno: va scelta |
| D/E di settore (procedura 2) | aggregate, median | nessuno: va scelto |
| Aliquota fiscale di settore (procedura 2) | input | nessuno: va fornita |
| Beta del debito | qualsiasi valore | 0, debito privo di rischio |
| Base, struttura finanziaria di riferimento, definizione del debito | come in [`coc.wacc`](coc-wacc.md#struttura-finanziaria-dichiarata) | nessuno: vanno dichiarate; non cambiano alcun numero |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `peers` è vuoto; un D/E o un debito è negativo, oppure un capitale proprio non è maggiore di zero; un'aliquota fiscale non è compresa tra 0 (incluso) e 1 (escluso); una comparabile fornisce entrambe le forme del suo D/E (`conflict`) o nessuna (`missing`); manca un campo che la procedura richiede, oppure è fornito un campo dell'altra procedura (`requires`); `aggregate` con una comparabile fornita solo come D/E; una dichiarazione manca, non è uno dei suoi valori, oppure è fornita con un campo complementare che la dichiarazione non usa; un'opzione non è tra quelle elencate; oppure un campo è mancante o sconosciuto |
| `FM-E008` | Overflow aritmetico (input molto al di fuori di un intervallo realistico) |

## Precisione

Ogni D/E, fattore di leva, beta unlevered, media, mediana e il beta relevered sono calcolati
ciascuno in modo esatto dai valori che i loro passaggi scrivono e arrotondati una sola volta, con
le metà alla cifra pari; le somme dei beta, dei debiti e del capitale proprio seguono la regola
dei totali. I casi di riferimento di `aggregate_then_unlever` sono verificati in modo esatto
(tolleranza 0).

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/coc.beta_peers/`: per la procedura 1, la
  forma chiusa per ciascuna comparabile esplicitata nel file, confermata da un calcolo
  indipendente a 50 cifre; per la procedura 2, tre casi derivati a mano nella specifica
  (SPEC-0003, AC17) e ricalcolati con `fractions` di Python da `scripts/reference_coc.py`, che
  confronta anche in modo esatto 150 input casuali con seme fisso
  (`python/tests/test_reference_coc.py`).
- Le formule di Hamada e di Harris-Pringle nella forma comunemente pubblicata.
