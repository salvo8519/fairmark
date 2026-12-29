---
source: methods/coc-wacc.md
source_hash: 6a5b41b6d792
---
# Costo medio ponderato del capitale (`coc.wacc`)

Restituisce il costo medio ponderato del capitale (WACC) a partire dal costo del capitale
proprio, dal costo del debito prima delle imposte, dall'aliquota fiscale dello scudo fiscale e
dalla struttura finanziaria. La struttura è fornita come rapporto tra debito e capitale proprio
D/E oppure come peso del debito D/(D + E), con tre dichiarazioni obbligatorie: la base su cui
sono misurati debito e capitale proprio, la struttura che il rapporto descrive e la definizione
del debito. Il risultato è il tasso di attualizzazione di [`dcf.fcff`](dcf-fcff.md).

Versione del metodo: 4. La versione 4 richiede le dichiarazioni della
[struttura finanziaria](#struttura-finanziaria-dichiarata) (`weight_basis`,
`capital_structure_reference`, `debt_definition`); non cambiano alcun numero. Vedi la
[migrazione](../reference/migration.md#struttura-finanziaria-dichiarata-e-due-procedure-per-il-beta-da-comparabili).
La versione 3 riporta in `debt_to_equity` il D/E che fornisci, invariato:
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

# Peso obiettivo del debito 30% a valori di mercato: 0.7 × 0.10 + 0.3 × 0.06 × (1 − 0.25)
r = fm.coc.wacc(
    "0.10",
    "0.06",
    "0.25",
    debt_weight="0.3",
    weight_basis="market_value",
    capital_structure_reference="target",
    debt_definition="gross",
)
assert r.wacc == Decimal("0.0835")
assert r.equity_weight == Decimal("0.7")
assert "weight_basis: market_value, declared (changes no number)" in r.conventions

# D/E attuale 0.5, quindi pesi 2/3 e 1/3: (0.0852 + 0.5 × 0.055 × (1 − 0.24)) / 1.5
by_ratio = fm.coc.wacc(
    "0.0852",
    "0.055",
    "0.24",
    debt_to_equity="0.5",
    weight_basis="market_value",
    capital_structure_reference="current",
    debt_definition="gross",
)
assert by_ratio.wacc == Decimal("0.0707333333333333333333333333")
assert by_ratio.debt_to_equity == Decimal("0.5")
assert by_ratio.debt_weight == Decimal("0.3333333333333333333333333333")
assert by_ratio.after_tax_cost_of_debt == Decimal("0.0418")

# Pesi a valori contabili, prescritti da un contratto: lo stesso numero, un avviso e il motivo.
book = fm.coc.wacc(
    "0.0852",
    "0.055",
    "0.24",
    debt_to_equity="0.5",
    weight_basis="book_value",
    weight_basis_justification="Book-value weights under the shareholders' agreement, clause 7",
    capital_structure_reference="prescribed",
    prescribed_reference="Shareholders' agreement, clause 7",
    debt_definition="gross",
)
assert book.wacc == by_ratio.wacc
assert [w["code"] for w in book.warnings] == ["FM-W023"]
```

Usa lo stesso D/E qui e nel ricalcolo del beta per il costo del capitale proprio,
così che i due input descrivano la stessa struttura finanziaria.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cost_of_equity` | Costo del capitale proprio, frazione decimale annua | obbligatorio |
| `pre_tax_cost_of_debt` | Costo del debito prima delle imposte, frazione decimale annua | obbligatorio |
| `tax_rate` | Aliquota fiscale dello scudo fiscale, frazione decimale da 0 (incluso) a 1 (escluso) | obbligatorio |
| `debt_to_equity` | D/E, decimale, non negativo, misurato come indicano le dichiarazioni; fornire esattamente uno tra `debt_to_equity` e `debt_weight` | nessuno |
| `debt_weight` | D/(D + E), frazione decimale da 0 (incluso) a 1 (escluso), misurato come indicano le dichiarazioni; fornire esattamente uno tra `debt_to_equity` e `debt_weight` | nessuno |
| `weight_basis` | `market_value` o `book_value`: la base su cui sono misurati debito e capitale proprio | obbligatorio |
| `weight_basis_justification` | La convenzione che prescrive i valori contabili; obbligatoria con `book_value`, rifiutata con `market_value` | nessuno |
| `capital_structure_reference` | `current`, `target`, `industry`, `planned_by_buyer`, `implied_by_valuation` o `prescribed`: la struttura che i pesi descrivono | obbligatorio |
| `prescribed_reference` | La norma, il regolamento, la clausola contrattuale o il termine dell'incarico che fissa la struttura; obbligatoria con `prescribed`, rifiutata con ogni altro riferimento | nessuno |
| `debt_definition` | `gross` o `net`: la stessa definizione del debito sottratto nel passaggio all'equity value | obbligatorio |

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

## Struttura finanziaria dichiarata

Un rapporto tra debito e capitale proprio non ha un significato univoco finché non sono indicati
tre fatti: su quale base sono misurati debito e capitale proprio, quale struttura il rapporto
descrive e che cosa si considera debito. La versione 4 li richiede come dichiarazioni. Non
cambiano alcun numero: a parità degli altri input, ogni output e ogni passaggio è lo stesso
qualunque sia la dichiarazione. Ogni dichiarazione è riportata in `explain.conventions` come
`<name>: <value>, declared (changes no number)`, così l'ipotesi accompagna il risultato. Il
motore non sceglie al posto tuo e non verifica la dichiarazione rispetto ai numeri.

**Base: valori di mercato.** I pesi sono le proporzioni dei valori di mercato del capitale
proprio e del debito, come raccomandano le fonti (Damodaran, *Investment Valuation*, capitolo 8,
pp. 47-50 della numerazione a stampa; Koller, Goedhart e Wessels, *Valuation*, 6a edizione,
pp. 148-149; OIV, *Principi Italiani di Valutazione*, exposure draft del 20 marzo 2013, par.
21.3; Borsa Italiana, *Guida alla Valutazione*, p. 9, che parla di "valore corrente"). Un
rapporto tra valori contabili è una grandezza diversa: forniscilo solo dove una convenzione lo
prescrive, dichiara `book_value` e scrivi la convenzione in `weight_basis_justification`. Il
risultato è allora calcolato come con i valori di mercato, con l'avviso `FM-W023` e la
giustificazione nelle convenzioni. IVS 200 par. 130.13 (IVSC, in vigore dal 31 gennaio 2025)
accetta il valore contabile del debito come suo valore solo con una motivazione dichiarata.

**Quale struttura.** `capital_structure_reference` registra la struttura che il rapporto
descrive. Quale sia adeguata dipende dalla configurazione di valore dell'incarico: la struttura
attuale per un valore della società così com'è; una struttura normale, obiettivo o di settore per
un valore di mercato; la struttura che l'acquirente pianifica per un valore d'investimento; la
struttura prescritta per un valore convenzionale (`prescribed`, con `prescribed_reference`).
Questa è una lettura della regola sui fattori specifici di un soggetto (IVS 102 parr. 30.01 e
30.03; exposure draft OIV, parr. 6.1-6.2 e 21.3) e di Damodaran (figura 25.4, "Valuing an
Acquisition"; "The Value of Control", slide), non una regola enunciata da un principio; il
motore non sceglie la struttura.

**Circolarità di una società non quotata.** L'equity value di una società non quotata è il
risultato della valutazione, quindi il suo D/E di mercato non è osservato. O il rapporto viene
da fuori della valutazione (`target`, `industry`), oppure si itera finché il rapporto fornito e
il rapporto implicito nel risultato coincidono (`implied_by_valuation`) (Damodaran, valuation
questions, risposta 13; Fernandez, "WACC: Definition, Misconceptions and Errors", IESE WP-914,
2011, sezione 2.2 e nota 1). Fairmark non esegue l'iterazione: dichiara `implied_by_valuation`
per un rapporto ottenuto iterando al di fuori di questo metodo.

**Un rapporto costante.** Un unico WACC presuppone che il rapporto resti costante. Quando il
rapporto cambia nel periodo di previsione, fornisci un tasso per periodo (`wacc_per_period` di
[`dcf.fcff`](dcf-fcff.md)) oppure valuta a parte gli scudi fiscali (Koller, Goedhart e Wessels,
pp. 148-149; Fernandez, WP-914, sezione 2.3).

**I flussi che il WACC attualizza.** Il WACC attualizza i flussi destinati a tutti i fornitori
di capitale; i flussi destinati agli azionisti si attualizzano al costo del capitale proprio
(exposure draft OIV, par. 21.2, p. 52; IVS 200 parr. 60.03-60.04; IVS 103 par. A20.30).

**Definizione del debito.** Il debito ha la stessa definizione del debito sottratto nel
passaggio all'equity value, dichiarata in `debt_definition`: `gross` (debiti finanziari lordi,
prima della liquidità) o `net` (debiti finanziari al netto della liquidità). Damodaran considera
il debito lordo la base più sicura e chiede coerenza quando si usano rapporti sul debito netto
(*Investment Valuation*, capitolo 8, pp. 50-51 della numerazione a stampa).

**Aliquota fiscale e costo del debito.** L'aliquota fiscale dello scudo fiscale è l'aliquota
marginale: "the right tax rate to use is the marginal tax rate" (Damodaran, *Investment
Valuation*, capitolo 8, p. 42 della numerazione a stampa). Il costo del debito prima delle
imposte è "the market rate at which the firm can borrow" (lo stesso capitolo, p. 56 della
numerazione a stampa), "the current cost to the firm of borrowing funds" (p. 39); vedi
[`coc.cost_of_debt`](coc-cost-of-debt.md).

I *Principi Italiani di Valutazione* sono citati dall'exposure draft del 20 marzo 2013, con i
suoi numeri di paragrafo, che differiscono da quelli del testo finale.

## Coerenza con il beta

Usare la stessa struttura finanziaria nel costo del capitale proprio e nei pesi: applicare il
relevering al beta in base al D/E del WACC (restituito come `debt_to_equity`), con le stesse
dichiarazioni. Pesi mantenuti costanti presuppongono un rapporto D/V costante, coerente con
Harris-Pringle; Hamada presuppone un ammontare di debito costante. Combinare un beta Hamada con
pesi costanti è un'approssimazione diffusa e tollerata: va dichiarata quando è rilevante.

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Tassi | annui effettivi, frazioni decimali | fissa |
| Pesi | struttura finanziaria, come D/E o D/(D + E) | nessuno: uno dei due va fornito |
| Base dei pesi (`weight_basis`) | `market_value`, `book_value` con una giustificazione (avviso `FM-W023`) | nessuno: va dichiarata; non cambia alcun numero |
| Struttura finanziaria di riferimento | sei valori; `prescribed` con il suo riferimento | nessuno: va dichiarata; non cambia alcun numero |
| Definizione del debito | `gross`, `net` | nessuno: va dichiarata; non cambia alcun numero |
| Aliquota fiscale dello scudo fiscale | input, senza logica fiscale specifica (IRAP inclusa o meno nell'aliquota fornita) | nessuno: va fornita |
| Arrotondamento | ogni risultato calcolato in modo esatto e arrotondato una sola volta a un decimale (al più 28 cifre decimali), un caso di parità alla cifra finale pari | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Sono forniti entrambi o nessuno tra `debt_to_equity` e `debt_weight`, il rapporto D/E è negativo, il peso del debito non è compreso tra 0 (incluso) e 1 (escluso), il D/E è così elevato che il peso dell'equity si arrotonda a zero, l'aliquota fiscale non è compresa tra 0 (incluso) e 1 (escluso), una dichiarazione manca o non è uno dei suoi valori, `book_value` non ha la giustificazione o `prescribed` non ha il riferimento (`missing`), una giustificazione è fornita con `market_value` o un `prescribed_reference` con un altro riferimento (`requires`: rimuovi il campo, oppure cambia la dichiarazione), oppure un campo è mancante o sconosciuto |
| `FM-E008` | Dichiarato per ogni metodo; le versioni 3 e 4 non lo restituiscono mai: il WACC è compreso tra il costo del capitale proprio e il costo del debito dopo le imposte, e ogni valore è calcolato in modo esatto entro i limiti del tipo decimale (la versione 2 lo restituiva per un D/E pari al massimo decimale, ora `FM-E001`) |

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
