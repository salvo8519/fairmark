---
source: methods/tvm-npv.md
source_hash: 76bad88bbcc8
---
# Valore attuale netto (`tvm.npv`)

Attualizza in $t = 0$ una serie di flussi di cassa periodici a un unico tasso per periodo. Per
flussi in date di calendario usa [`tvm.xnpv`](tvm-xnpv.md); per un tasso diverso in ogni
periodo o per la convenzione di metà periodo usa [`tvm.present_value`](tvm-present-value.md).

Versione del metodo: 5. La versione 5 scrive il passaggio del valore attuale netto con i suoi
termini, i valori attuali sostituiti (per −1000, 300, 400 al 10%:
`-1000 + 272.72727272727272727272727273 + 330.57851239669421487603305785`), e calcola
il valore attuale netto come somma esatta dei valori attuali mostrati, arrotondata una sola
volta (la regola dei totali), che una riga di `explain.conventions` dichiara: può spostarsi
nelle ultime cifre rispetto alla versione 4, che sommava i valori attuali uno alla volta in
aritmetica decimale, e una somma parziale fuori dall'intervallo dei decimali non è più un
errore quando il totale vi rientra. Nessun campo di input o di output cambia. La versione 4 divide ogni flusso per il suo fattore di capitalizzazione
$(1 + r)^t$, calcolato in modo esatto e arrotondato una sola volta, invece di moltiplicarlo per un
fattore di sconto arrotondato: i risultati possono variare nelle ultime cifre, verso il valore
esatto, su orizzonti lunghi e con tassi negativi. Un valore oltre l'intervallo dei decimali è
rifiutato sul flusso che lo determina. La versione 3 modifica il contratto, non i numeri: `null` è
letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).
La versione 2 calcola i fattori di sconto per tassi negativi dal
reciproco di $1 + r$; solo le ultime cifre dei risultati con tassi negativi differiscono dalla
versione 1.

## Formula

$$
NPV = \sum_{t=0}^{n} \frac{CF_t}{(1+r)^t}
$$

Il primo flusso avviene in $t = 0$ e non viene attualizzato. È diverso dalla funzione `NPV`
(`VAN`) dei fogli di calcolo, che inizia ad attualizzare dal primo valore.

## Esempio

```python
import fairmark as fm

r = fm.tvm.npv("0.07", [-5000, 1200, 1500, 1800, 2100])
print(r.npv)   # 503.0695432159...
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `rate` | Tasso di attualizzazione per periodo, frazione decimale | obbligatorio |
| `cash_flows` | Flussi di cassa, il primo in $t = 0$ | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `npv` | Valore attuale netto in $t = 0$ |
| `present_values` | Valore attuale di ciascun flusso |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Origine dei tempi | `cash_flows[0]` in $t = 0$, non attualizzato | fissa |
| Valore attuale netto | la regola dei totali: la somma esatta dei valori attuali mostrati, arrotondata una sola volta, con le metà alla cifra pari; sommandoli in modo esatto e arrotondando una sola volta si ottengono le sue cifre | fissa (versione 5) |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Un campo è mancante o sconosciuto |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | Il tasso è pari o inferiore a −100% |
| `FM-E008` | Un tasso così grande che $1 + r$ supera l'intervallo dei decimali (su `/rate`), oppure un valore attuale o la somma oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (su `/cash_flows/k` o `/cash_flows`, con `/rate` in `pointers`) |

## Precisione

Ogni valore attuale è il valore correttamente arrotondato di $CF_t / (1 + r)^t$: al massimo
mezza unità della sua ultima cifra dal valore esatto, a ogni orizzonte e con tassi negativi,
senza un errore che cresce con $t$ ([precisione dei valori
calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
L'explain mostra ogni divisione con i numeri sostituiti, per esempio `1200 / (1 + 0.07)^1`. Il
valore attuale netto è la somma esatta dei valori attuali mostrati, arrotondata una sola volta, e
il suo passaggio scrive quella somma con i suoi termini: −1000, 1, 1, 1 al 10% danno
−997.5131480090157776108189331, dove sommare i valori attuali uno alla volta in aritmetica
decimale dava −997.5131480090157776108189332. Un valore attuale sotto la
precisione dei decimali è 0, e il suo passaggio lo dichiara. Misure contro un riferimento
indipendente a 50 cifre: ogni valore attuale di un campione con seme fisso di orizzonti da 1 a
10.000 periodi e tassi da −0,9 a 1 è il valore correttamente arrotondato, e così i flussi 0, 120,
135, 150, 160, 170 al 15% e cinque flussi a −2%. I flussi al 15% danno le stesse cifre del value
of operations di [`dcf.fcff`](dcf-fcff.md) con gli stessi flussi.

## Verificato con

- Caso di riferimento (golden case) in `tests/golden/tvm.npv/`.
- Concorda con `numpy_financial.npv` e `pyxirr.npv`, che usano la stessa origine dei tempi, e
  con l'espressione dei fogli di calcolo `NPV(r, CF_1, ..., CF_n) + CF_0` (Excel, LibreOffice).
