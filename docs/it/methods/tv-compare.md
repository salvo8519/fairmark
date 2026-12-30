---
source: methods/tv-compare.md
source_hash: 708cd54d46a3
---
# Confronto tra tecniche di valore terminale (`tv.compare`)

Esegue più tecniche di valore terminale su un unico insieme coerente di input e restituisce,
affiancati, i valori terminali all'orizzonte N con le ipotesi implicite di ciascuno. La
conclusione di una valutazione dipende spesso più dalla tecnica che da un singolo input; questo
metodo mostra di quanto. La coerenza è garantita dalla struttura: il tasso della fase
terminale, il limite alla crescita e l'approccio (asset side o equity side) sono forniti una
volta e valgono per ogni tecnica.

## Come funziona

Ogni tecnica si scrive `{"<id del metodo>": {termini}}`, dove i termini sono gli input di quel
metodo senza `rate` e `growth_cap`:

| Tecnica | Termini | Input comuni utilizzati |
| --- | --- | --- |
| [`tv.gordon`](tv-gordon.md) | `growth`, `next_flow` oppure `last_flow` | tasso, limite alla crescita |
| [`tv.value_driver`](tv-value-driver.md) | `nopat_next`, `growth`, `ronic` | tasso, limite alla crescita |
| [`tv.h_model`](tv-h-model.md) | `last_flow`, `short_term_growth`, `long_term_growth`, `half_life` | tasso, limite alla crescita |
| [`tv.exit_multiple`](tv-exit-multiple.md) | `multiple`, `metric`, `metric_value`, `next_flow` facoltativo | tasso e limite alla crescita quando è fornito `next_flow`; la grandezza deve essere sull'approccio dichiarato |
| [`tv.limited_horizon`](tv-limited-horizon.md) | `flow`, `periods`, `growth` e `residual_value` facoltativi | tasso, limite alla crescita |
| [`tv.normalised_income`](tv-normalised-income.md) | `income`, `capitalisation_rate`, `basis`, `growth` facoltativo | limite alla crescita; il tasso di capitalizzazione resta il proprio; `basis` deve coincidere con l'approccio dichiarato |
| [`tv.liquidation`](tv-liquidation.md) | `assets`, `liabilities`, `liquidation_costs`, `tax_on_gains`, `basis` | nessuno; `basis` deve coincidere con l'approccio dichiarato |

Ogni tecnica è calcolata dal proprio metodo, quindi una riga del confronto coincide con il
risultato di quel metodo eseguito da solo. Passaggi e convenzioni di ciascuna tecnica compaiono
in `explain`, preceduti dalla posizione e dall'id, ad esempio
`[1] tv.gordon: Terminal value at N`. La prima tecnica che fallisce restituisce il proprio
errore; non ci sono risultati parziali. Una tecnica deve avere esattamente una chiave, l'id
del metodo. Una voce con due o più chiavi tra le tecniche è un solo errore, `length` sulla
voce, il cui messaggio elenca le chiavi in ordine alfabetico; nulla all'interno della voce è
riportato, e una chiave che non è una tecnica è riportata a parte, sulla chiave. Sono
rifiutate anche una voce vuota e una chiave ripetuta nella stessa voce. Quando il tasso
comune `rate` è rifiutato (da una tecnica che ne controlla l'intervallo), nessuna tecnica
confronta la propria crescita con esso (ADR 0014 G5, decisione del maintainer del
2026-11-17).

Una tecnica il cui valore terminale supera l'intervallo di un decimale, circa 7,9 × 10^28, è
segnalata come all'interno di `dcf.fcff` (`FM-E008`, decisione D27 della SPEC-0015): `reason`
`range`, il limite in `expected` e un `fix` che nomina ogni campo di `pointers`. I campi sono
prima il tasso comune `/rate`, quando la tecnica lo usa, poi i campi che la tecnica indica nella
propria segnalazione, spostati sotto la sua voce (per esempio
`/techniques/1/tv.limited_horizon/periods`), oppure la voce della tecnica stessa (per esempio
`/techniques/0/tv.gordon`).

Versione del metodo: 5. La versione 5 calcola le tecniche alle versioni della stessa modifica
(`tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.normalised_income` e `tv.liquidation` 3),
ciascuno in modo esatto e arrotondato una sola volta (issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 4 esegue `tv.limited_horizon` versione 3, i cui output sono ciascuno un'unica espressione
degli input calcolata in modo esatto e arrotondata una sola volta, il valore residuo diviso per il
fattore di capitalizzazione: la riga di `tv.limited_horizon` può variare nelle ultime cifre, le
righe delle altre tecniche non cambiano. La versione 3 modifica il contratto, non i numeri: `null` è
letto come non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello
schema di input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la
[migrazione dalla 0.1.0-alpha.1](../reference/migration.md). La versione 2 rifiuta una chiave
ripetuta nella stessa voce (`{"tv.gordon": {...}, "tv.gordon": {...}}`) con `FM-E001`; la versione 1
la accettava e ne usava l'ultimo valore. I risultati per ogni altro input non cambiano.

Ogni riga riporta `method_version`, la versione della tecnica che l'ha prodotta. Una modifica
numerica in qualsiasi metodo `tv.*` richiede quindi anche una nuova versione di `tv.compare`;
un test vincola le versioni delle tecniche insieme alla versione di `tv.compare`.

`tv.normalised_income` e `tv.liquidation` dichiarano il proprio `basis`, confrontato con
l'approccio del confronto come per i multipli di uscita (`FM-E019` se differiscono). Nel
confronto, `tv.normalised_income` mantiene il proprio tasso di capitalizzazione, che non è il
tasso di attualizzazione comune; `explain.conventions` lo dichiara. Un multiplo di uscita senza
`next_flow` non ha una crescita implicita, quindi non è confrontato con il limite alla
crescita; `explain.conventions` lo dichiara quando si applica.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.tv.compare(
    "0.10",
    "enterprise",
    [
        {"tv.gordon": {"growth": "0.02", "last_flow": 100}},
        {"tv.value_driver": {"nopat_next": 150, "growth": "0.02", "ronic": "0.12"}},
        {"tv.exit_multiple": {"multiple": "7.5", "metric": "ebitda", "metric_value": 180,
                              "next_flow": 95}},
    ],
    growth_cap="0.03",
)
values = [row["terminal_value"] for row in r.results]
assert r.results[0]["method_version"] == "3"
assert values[0] == Decimal("1275")
assert values[2] == Decimal("1350")
assert round(r.results[2]["output"]["implied_growth"], 6) == Decimal("0.029630")

try:  # il P/E è una grandezza equity side: mai in un confronto asset side
    fm.tv.compare("0.10", "enterprise", [
        {"tv.exit_multiple": {"multiple": 12, "metric": "earnings", "metric_value": 50}},
    ])
except fm.FairmarkError as err:
    assert err.code == "FM-E019"
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `rate` | Tasso di attualizzazione della fase terminale, frazione decimale per periodo, comune | obbligatorio |
| `basis` | `enterprise` oppure `equity`, comune a tutti i valori terminali confrontati | obbligatorio |
| `growth_cap` | Limite alla crescita perpetua, frazione decimale per periodo, comune | nessuno, riportato come assente |
| `techniques` | Elenco di `{"<id del metodo>": {termini}}`, almeno uno; una tecnica può comparire più volte | obbligatorio |

Un valore predefinito applicato a un campo non fornito è elencato in `meta.defaults_applied` e
riportato per primo in `explain.conventions` (si veda
[tracciabilità del calcolo](../concepts/audit-trail.md)).

## Output

| Campo | Significato |
| --- | --- |
| `basis` | L'approccio dichiarato |
| `results` | Una riga per tecnica, nell'ordine richiesto: `method`, `method_version`, `terminal_value` e `output`, l'output della tecnica con le sue ipotesi implicite |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Approccio | enterprise oppure equity, dichiarato una volta | nessuno: va fornito |
| Tasso | un solo tasso per ogni tecnica che attualizza; il tasso di capitalizzazione di `tv.normalised_income` resta il proprio | nessuno: va fornito |
| Limite alla crescita | un solo valore per ogni tecnica basata sulla crescita, oppure nessuno | nessuno, riportato come assente |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | L'elenco delle tecniche è vuoto, una voce è vuota, ha più di una chiave distinta (`length` sulla voce, per esempio `/techniques/0`) o ripete una chiave, l'id di una tecnica è sconosciuto, oppure un campo manca o è sconosciuto; il messaggio indica il campo con il suo JSON Pointer, per esempio `/techniques/1/tv.gordon/next_flow`, `/techniques/0/tv.gordo` per un id sconosciuto, oppure ``invalid input at `/techniques/0`: duplicate key `tv.gordon`; keep one`` |
| `FM-E019` | Un multiplo di uscita, un reddito normalizzato o una liquidazione è sull'approccio diverso da quello dichiarato |
| Qualsiasi codice di una tecnica | La prima tecnica che fallisce restituisce il proprio errore (ad esempio `FM-E004`, `FM-E018`) |

## Precisione

Ogni riga ha la precisione del proprio metodo; il confronto non aggiunge calcoli.

## Verificato con

- `tests/golden/tv.compare/`: sette tecniche su un unico tasso, approccio e limite, ciascun
  valore atteso calcolato separatamente da uno script indipendente a 50 cifre
  (`scripts/reference_tv.py`).
- Un test Python verifica che ogni riga coincida con il metodo eseguito da solo.
