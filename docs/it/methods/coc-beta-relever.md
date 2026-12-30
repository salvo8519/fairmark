---
source: methods/coc-beta-relever.md
source_hash: b39aa2c5caa9
---
# Unlevering e relevering del beta (`coc.beta_relever`)

Converte un beta dalla forma unlevered (beta dell'attivo, o asset beta) alla forma levered
(beta del capitale proprio) a una data struttura finanziaria, o viceversa. Serve per il
relevering del beta di settore o delle società comparabili al rapporto D/E della società
oggetto di valutazione, oppure per l'unlevering di un beta osservato. Il rapporto porta tre
dichiarazioni obbligatorie: la sua base, la struttura che descrive e la definizione del debito.

Versione del metodo: 4. La versione 4 richiede le dichiarazioni del D/E (`debt_to_equity_basis`,
`capital_structure_reference`, `debt_definition`, vedi [D/E dichiarato](#de-dichiarato)); non
cambiano alcun numero. Vedi la [migrazione](../reference/migration.md#struttura-finanziaria-dichiarata-e-due-procedure-per-il-beta-da-comparabili).
La versione 3 calcola il fattore di leva e il beta levered o unlevered, dal
fattore di leva come lo mostra il suo passaggio, ciascuno in modo esatto e arrotondato una sola
volta (issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 2 modifica il contratto, non i numeri: `null` è letto come non fornito e le stringhe
decimali seguono la grammatica dei numeri pubblicata nello schema di input. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
\beta_L = \beta_U + (\beta_U - \beta_D)\, k
\qquad
\beta_U = \frac{\beta_L + \beta_D\, k}{1 + k}
$$

$$
k = (1 - t)\,\frac{D}{E}\ \text{(Hamada)}
\qquad
k = \frac{D}{E}\ \text{(Harris-Pringle)}
$$

dove $\beta_L$ è il beta levered, $\beta_U$ il beta unlevered, $\beta_D$ il beta del debito,
$D/E$ il rapporto tra debito e capitale proprio e $t$ l'aliquota fiscale dello scudo fiscale.
Con $\beta_D = 0$ si ottengono le note espressioni $\beta_L = \beta_U [1 + (1 - t) D/E]$ e
$\beta_L = \beta_U (1 + D/E)$.

## Scelta della formula

Hamada assume un debito costante in valore assoluto: lo scudo fiscale ha quindi lo stesso
rischio del debito e riduce l'effetto della leva del fattore $(1 - t)$. Harris-Pringle assume
un debito ribilanciato verso un rapporto obiettivo: lo scudo fiscale ha il rischio delle
attività operative e l'aliquota fiscale non entra nella formula. Un beta del debito positivo
riconosce che il debito di una società indebitata sopporta parte del rischio d'impresa; a
parità di beta unlevered riduce il beta levered, mentre il default pari a 0 tratta il debito
come privo di rischio.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

# Le dichiarazioni di ogni D/E qui sotto: valori di mercato, struttura obiettivo, debito lordo.
declared = {
    "debt_to_equity_basis": "market_value",
    "capital_structure_reference": "target",
    "debt_definition": "gross",
}

# Hamada, debito privo di rischio: 0.8 × (1 + (1 − 0.24) × 0.5)
r = fm.coc.beta_relever(
    "0.8",
    direction="relever",
    debt_to_equity="0.5",
    tax_rate="0.24",
    formula="hamada",
    **declared,
)
assert r.beta == Decimal("1.104")
assert [d["pointer"] for d in r.defaults_applied] == ["/debt_beta"]

# Harris-Pringle con beta del debito 0.2: 0.8 + (0.8 − 0.2) × 0.5
hp = fm.coc.beta_relever(
    "0.8",
    direction="relever",
    debt_to_equity="0.5",
    tax_rate="0.24",
    formula="harris_pringle",
    debt_beta="0.2",
    **declared,
)
assert hp.beta == Decimal("1.1")

# Hamada, unlevering con beta del debito 0.1: 1.245 / 1.45
u = fm.coc.beta_relever(
    "1.2",
    direction="unlever",
    debt_to_equity="0.6",
    tax_rate="0.25",
    formula="hamada",
    debt_beta="0.1",
    **declared,
)
assert u.beta == Decimal("0.8586206896551724137931034483")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `beta` | Beta da convertire: unlevered per `relever`, levered per `unlever`; adimensionale | obbligatorio |
| `direction` | `relever` oppure `unlever` | obbligatorio |
| `debt_to_equity` | Rapporto tra debito e capitale proprio D/E, decimale (0.5 = debito pari alla metà del capitale proprio), non negativo | obbligatorio |
| `tax_rate` | Aliquota fiscale dello scudo fiscale, frazione decimale da 0 (incluso) a 1 (escluso) | obbligatorio |
| `formula` | `hamada` oppure `harris_pringle` | obbligatorio |
| `debt_beta` | Beta del debito, adimensionale | `0` (debito privo di rischio) |
| `debt_to_equity_basis` | `market_value` o `book_value`: la base su cui sono misurati il debito e il capitale proprio di `debt_to_equity` | obbligatorio |
| `debt_to_equity_basis_justification` | La convenzione che prescrive i valori contabili; obbligatoria con `book_value`, rifiutata con `market_value` | nessuno |
| `capital_structure_reference` | `current`, `target`, `industry`, `planned_by_buyer`, `implied_by_valuation` o `prescribed`: la struttura che `debt_to_equity` descrive, in entrambe le direzioni | obbligatorio |
| `prescribed_reference` | La norma o la clausola contrattuale che fissa la struttura; obbligatoria con `prescribed`, rifiutata con ogni altro riferimento | nessuno |
| `debt_definition` | `gross` o `net`: la stessa definizione del debito sottratto nel passaggio all'equity value | obbligatorio |

Un valore predefinito applicato a un campo non fornito è elencato in `meta.defaults_applied` e
riportato per primo in `explain.conventions` (si veda
[tracciabilità del calcolo](../concepts/audit-trail.md)).

L'aliquota fiscale è quella che l'analista considera deducibile ai fini dello scudo fiscale; il
motore non applica alcuna logica fiscale specifica (per le società italiane, l'inclusione
dell'IRAP si decide nell'aliquota fornita). Harris-Pringle non la utilizza, ma l'aliquota viene
comunque validata e riportata.

## D/E dichiarato

Il D/E è misurato su una base dichiarata, per una struttura dichiarata, con una definizione del
debito dichiarata, come i pesi di [`coc.wacc`](coc-wacc.md#struttura-finanziaria-dichiarata):
usa le stesse dichiarazioni in entrambi. Le fonti raccomandano i valori di mercato (Damodaran,
*Investment Valuation*, capitolo 8, pp. 47-50 della numerazione a stampa; Koller, Goedhart e
Wessels, *Valuation*, 6a edizione, pp. 148-149); `book_value` richiede la sua giustificazione e
genera l'avviso `FM-W023`. Le dichiarazioni non cambiano alcun numero e sono riportate in
`explain.conventions`; la pagina del WACC spiega quale struttura è adeguata a quale
configurazione di valore, la circolarità di una società non quotata e la definizione del debito.

## Output

| Campo | Significato |
| --- | --- |
| `beta` | Il beta convertito: levered per `relever`, unlevered per `unlever` |

I passaggi mostrano il fattore di leva $k$ e il beta convertito.

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Formula | Hamada, Harris-Pringle | nessuno: va scelta |
| Beta del debito | qualsiasi valore | 0, debito privo di rischio |
| Base, struttura finanziaria di riferimento, definizione del debito | come in [`coc.wacc`](coc-wacc.md#struttura-finanziaria-dichiarata) | nessuno: vanno dichiarate; non cambiano alcun numero |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Il rapporto D/E è negativo, l'aliquota fiscale non è compresa tra 0 (incluso) e 1 (escluso), la formula o la direzione non è tra le opzioni elencate, una dichiarazione manca o non è uno dei suoi valori, `book_value` non ha la giustificazione o `prescribed` non ha il riferimento, è fornita una giustificazione o un `prescribed_reference` che la dichiarazione non usa (`requires`), oppure un campo è mancante o sconosciuto |
| `FM-E008` | Overflow aritmetico (input molto al di fuori di un intervallo realistico) |

## Precisione

Il fattore di leva e il beta sono calcolati ciascuno in modo esatto dai valori che i loro passaggi
scrivono e arrotondati una sola volta, con le metà alla cifra pari: il valore correttamente
arrotondato. Applicando l'unlevering e poi il relevering alla stessa struttura si ottiene il beta
originale entro $10^{-26}$ (property test, entrambe le formule, con e senza beta del debito).

## Verificato con

- Esempi pubblicati (Damodaran, slide pubbliche dei corsi alla NYU Stern): Tata Motors, beta
  unlevered 0.8601, con relevering a D/E 41.41% e aliquota 32.45%, dà 1.1007; un beta mediano di
  1.24, con unlevering a D/E lordo 27.06% e aliquota 40%, dà 1.0668. Entrambi sono golden case.
  Le stesse slide riportano la versione con beta del debito, algebricamente identica a quella usata qui.

- Casi di riferimento (golden case) in `tests/golden/coc.beta_relever/`, i cui valori attesi
  sono calcoli in forma chiusa esplicitati in ciascun file.
- Le formule di Hamada e di Harris-Pringle, con e senza beta del debito, nella forma comunemente
  pubblicata.
