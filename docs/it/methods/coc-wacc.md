---
source: methods/coc-wacc.md
source_hash: 7610c82d3e93
---
# Costo medio ponderato del capitale (`coc.wacc`)

Restituisce il costo medio ponderato del capitale (WACC) a partire dal costo del capitale
proprio, dal costo del debito prima delle imposte, dall'aliquota fiscale dello scudo fiscale e
dalla struttura finanziaria obiettivo. La struttura è fornita come rapporto tra debito e
capitale proprio D/E oppure come peso del debito D/(D + E). Il risultato è il tasso di
attualizzazione di [`dcf.fcff`](dcf-fcff.md).

Versione del metodo: 3. La versione 3 riporta in `debt_to_equity` il D/E che fornisci, invariato:
la versione 2 lo ricalcolava dai pesi arrotondati, quindi 0.7 poteva risultare
0.6999999999999999999999999999. Il WACC è ora calcolato in modo esatto dagli input e arrotondato
una sola volta; la versione 2 sommava prodotti di pesi arrotondati e l'ultima cifra poteva
differire di un'unità (0.0744705882352941176470588236 invece di ...235 per un D/E di 0.7). Vedi
la [migrazione](../reference/migration.md#il-rapporto-fornito-e-un-solo-nome-per-algoritmo). La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito e le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input. Vedi la [migrazione dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
WACC = \frac{E}{V}\, k_e + \frac{D}{V}\, k_d \,(1 - t),
\qquad
\frac{E}{V} = \frac{1}{1 + D/E},
\qquad
\frac{D}{V} = 1 - \frac{E}{V}
$$

Dato il D/E, il motore calcola lo stesso WACC con un'unica espressione esatta,
$(k_e + D/E \cdot k_d (1 - t)) / (1 + D/E)$, e lo arrotonda una sola volta; dato
D/(D + E) $= w$, calcola in modo esatto $(1 - w)\, k_e + w\, k_d (1 - t)$ e lo arrotonda una
sola volta. I pesi riportati sono arrotondati ciascuno separatamente e non entrano nel WACC.

dove $V = D + E$, $k_e$ è il costo del capitale proprio (vedi
[`coc.cost_of_equity`](coc-cost-of-equity.md)), $k_d$ il costo del debito prima delle imposte
(vedi [`coc.cost_of_debt`](coc-cost-of-debt.md)) e $t$ l'aliquota fiscale dello scudo fiscale.
Tutti i tassi sono tassi annui effettivi, espressi come frazioni decimali.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

# Peso obiettivo del debito 30%: 0.7 × 0.10 + 0.3 × 0.06 × (1 − 0.25)
r = fm.coc.wacc("0.10", "0.06", "0.25", debt_weight="0.3")
assert r.wacc == Decimal("0.0835")
assert r.equity_weight == Decimal("0.7")

# D/E obiettivo 0.5, quindi pesi 2/3 e 1/3: (0.0852 + 0.5 × 0.055 × (1 − 0.24)) / 1.5
by_ratio = fm.coc.wacc("0.0852", "0.055", "0.24", debt_to_equity="0.5")
assert by_ratio.wacc == Decimal("0.0707333333333333333333333333")
assert by_ratio.debt_to_equity == Decimal("0.5")
assert by_ratio.debt_weight == Decimal("0.3333333333333333333333333333")
assert by_ratio.after_tax_cost_of_debt == Decimal("0.0418")
```

Usa lo stesso D/E obiettivo qui e nel ricalcolo del beta per il costo del capitale proprio,
così che i due input descrivano la stessa struttura finanziaria.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cost_of_equity` | Costo del capitale proprio, frazione decimale annua | obbligatorio |
| `pre_tax_cost_of_debt` | Costo del debito prima delle imposte, frazione decimale annua | obbligatorio |
| `tax_rate` | Aliquota fiscale dello scudo fiscale, frazione decimale da 0 (incluso) a 1 (escluso) | obbligatorio |
| `debt_to_equity` | D/E obiettivo, decimale, non negativo; fornire esattamente uno tra `debt_to_equity` e `debt_weight` | nessuno |
| `debt_weight` | D/(D + E) obiettivo, frazione decimale da 0 (incluso) a 1 (escluso); fornire esattamente uno tra `debt_to_equity` e `debt_weight` | nessuno |

## Output

| Campo | Significato |
| --- | --- |
| `wacc` | Costo medio ponderato del capitale, frazione decimale annua, calcolato in modo esatto dagli input e arrotondato una sola volta |
| `equity_weight` | E / (D + E) |
| `debt_weight` | D / (D + E) |
| `debt_to_equity` | Il D/E fornito, invariato; se è fornito `debt_weight` $w$, il D/E che ne deriva, $w / (1 - w)$, arrotondato una sola volta. Confrontarlo con il D/E usato per il relevering del beta |
| `after_tax_cost_of_debt` | $k_d (1 - t)$, frazione decimale annua |

I passaggi mostrano i pesi del capitale proprio e del debito (derivati dal D/E quando è fornito
in quella forma), il D/E (fornito, o derivato dal peso del debito), il costo del debito dopo le
imposte e il WACC, con la formula scritta sostituendo gli input.

## Coerenza con il beta

Usare la stessa struttura finanziaria nel costo del capitale proprio e nei pesi: applicare il
relevering al beta in base al D/E del WACC (restituito come `debt_to_equity`). I pesi
obiettivo presuppongono un rapporto D/V costante, coerente con Harris-Pringle; Hamada presuppone
un ammontare di debito costante. Combinare un beta Hamada con pesi obiettivo è
un'approssimazione diffusa e tollerata: va dichiarata quando è rilevante.

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Tassi | annui effettivi, frazioni decimali | fissa |
| Pesi | struttura finanziaria obiettivo, come D/E o D/(D + E) | nessuno: uno dei due va fornito |
| Aliquota fiscale dello scudo fiscale | input, senza logica fiscale specifica (IRAP inclusa o meno nell'aliquota fornita) | nessuno: va fornita |
| Arrotondamento | ogni risultato calcolato in modo esatto e arrotondato una sola volta a un decimale (al più 28 cifre decimali), un caso di parità alla cifra finale pari | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Sono forniti entrambi o nessuno tra `debt_to_equity` e `debt_weight`, il rapporto D/E è negativo, il peso del debito non è compreso tra 0 (incluso) e 1 (escluso), il D/E è così elevato che il peso dell'equity si arrotonda a zero, l'aliquota fiscale non è compresa tra 0 (incluso) e 1 (escluso), oppure un campo è mancante o sconosciuto |
| `FM-E008` | Dichiarato per ogni metodo; la versione 3 non lo restituisce mai: il WACC è compreso tra il costo del capitale proprio e il costo del debito dopo le imposte, e ogni valore è calcolato in modo esatto entro i limiti del tipo decimale (la versione 2 lo restituiva per un D/E pari al massimo decimale, ora `FM-E001`) |

## Precisione

La formula è razionale: il WACC, il costo del debito dopo le imposte e il D/E derivato sono
calcolati in modo esatto e arrotondati una sola volta, quindi ciascuno è il decimale più vicino
al suo valore esatto (al più 28 cifre decimali). I pesi derivati dal D/E che non sono decimali
finiti (come 1/3) sono arrotondati alla ventottesima cifra decimale; il WACC non li usa
arrotondati.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/coc.wacc/`, i cui valori attesi sono
  calcoli in forma chiusa esplicitati in ciascun file.
- Un confronto con seme fisso su 300 input casuali con i valori esatti di
  `scripts/reference_coc.py` (`fractions` di Python), arrotondati una sola volta
  (`python/tests/test_reference_coc.py`).
