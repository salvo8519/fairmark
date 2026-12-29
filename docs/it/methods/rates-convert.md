---
source: methods/rates-convert.md
source_hash: b39cfde16aec
---
# Conversione di tassi (`rates.convert`)

Converte un tasso annuo espresso con una convenzione di capitalizzazione nel tasso annuo
equivalente espresso con un'altra. Due tassi sono equivalenti quando producono la stessa
crescita di un'unità di capitale in un anno. Serve per riconciliare il tasso di un
finanziamento a capitalizzazione mensile con un costo del capitale espresso come tasso annuo
effettivo, oppure per passare da tassi periodali a tassi a capitalizzazione continua prima
dell'attualizzazione.

Versione del metodo: 4. La versione 4 calcola il tasso equivalente dal tasso fornito, mai dalla
crescita su un anno così come arrotondata: per le coppie la cui frequenza di origine non è un
multiplo intero di quella di destinazione, la versione 3 prendeva la radice o il logaritmo di
quella crescita arrotondata, che per una crescita minuscola è lontana da quella esatta (−64,5 a
capitalizzazione continua convertito in mensile dava −11.944300933996646653291079084, il tasso
esatto è −11.944428975197601046887750884). I risultati di queste coppie possono variare nelle
ultime cifre, e da una cifra precedente quando la crescita su un anno è piccola: il suo
arrotondamento, fino a mezza unità della ventottesima cifra decimale, pesa di più su una crescita
minore. La versione 3 calcola la crescita su un anno in modo esatto e la arrotonda una sola volta, e
il tasso equivalente una sola volta: quando la frequenza di origine è un multiplo intero di quella
di destinazione, come razionale esatto $m' \left((1 + r/m)^{m/m'} - 1\right)$ arrotondato una
sola volta. Un tasso
la cui crescita su un anno è 0 come decimale (un tasso continuo di −66 o −100), o supera
l'intervallo dei decimali, è rifiutato con `FM-E008` su `/rate` invece di restituire un tasso al
limite del suo dominio. Con la stessa capitalizzazione dai due lati il tasso è restituito
esattamente come fornito, e `annual_growth_factor` può essere `null` (vedi sotto); un client che
lo legge deve accettare `null`. La versione 2 modifica il contratto, non i numeri: `null` è letto
come non fornito e le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input. Vedi la [migrazione dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

La crescita di un'unità in un anno al tasso $r$ con $m$ periodi di capitalizzazione all'anno è

$$
G = \left(1 + \frac{r}{m}\right)^{m}
\qquad\text{or}\qquad
G = e^{r}\ \text{(continuous compounding)}
$$

Il tasso equivalente con capitalizzazione di destinazione $m'$ è il tasso la cui crescita su un
anno è $G$. Il motore lo calcola dal tasso fornito, che definisce $G$ in modo esatto:

$$
r' = m' \left(\left(1 + \frac{r}{m}\right)^{m/m'} - 1\right),
\qquad
r' = m' \left(e^{r/m'} - 1\right)\ \text{(from continuous compounding)},
\qquad
r' = m \ln\left(1 + \frac{r}{m}\right)\ \text{(to continuous compounding)}
$$

Per una destinazione annuale ($m' = 1$) il fattore $m'$ è 1: $r' = e^{r} - 1$ dalla
capitalizzazione continua. La crescita su un anno è un passaggio a sé e il valore di
`annual_growth_factor`; nulla è calcolato dal suo valore arrotondato (issue #561).

Quando la frequenza di origine è un multiplo intero di quella di destinazione ($k = m / m'$
intero: da mensile a trimestrale, semestrale o quadrimestrale, da bimestrale a quadrimestrale,
da qualsiasi capitalizzazione periodica ad annuale), un periodo di destinazione contiene
esattamente $k$ periodi di origine e lo stesso tasso è

$$
r' = m' \left(\left(1 + \frac{r}{m}\right)^{k} - 1\right)
$$

un'espressione razionale del tasso fornito. Il motore la calcola in questa forma, e il passaggio
"Equivalent rate" dell'explain la mostra con i numeri sostituiti, per esempio
`2 × ((1 + 0.177156 / 12)^6 − 1)`. Per le altre coppie il passaggio mostra l'espressione sopra,
per esempio `12 × ((1 + 0.12 / 4)^(4/12) − 1)`, `12 × (e^((-64.5) / 12) − 1)` o
`ln(1 + 0.12)`; un tasso negativo dopo un operatore è scritto tra parentesi.

Il tasso equivalente di un tasso diverso da zero non scende mai sotto la precisione dei
decimali: vicino a zero è all'incirca il tasso stesso (verificato per $\pm 10^{-28}$ tra ogni
coppia di capitalizzazioni). Il tasso per periodo di
[`loans.instalment`](loans-instalment.md#il-tasso-periodico) invece può scendervi; il suo
passaggio riporta allora la nota "below the decimal precision (10^-28), taken as 0, its limit",
l'unica formulazione di questa condizione, che riporterebbe anche il passaggio "Equivalent rate".

| Capitalizzazione | Valore di `from` / `to` | $m$ |
| --- | --- | --- |
| Annuale (tasso annuo effettivo) | `annual` | 1 |
| Semestrale | `semi_annual` | 2 |
| Quadrimestrale (ogni quattro mesi) | `four_monthly` | 3 |
| Trimestrale | `quarterly` | 4 |
| Ogni due mesi (non due volte al mese) | `bimonthly` | 6 |
| Mensile | `monthly` | 12 |
| Continua | `continuous` | nessuno, crescita $e^{r}$ |

I valori periodali sono le periodicità definite una sola volta nel motore e condivise con la
periodicità di pagamento dei finanziamenti.

## Esempio

Un tasso del 12% annuo a capitalizzazione mensile corrisponde a un tasso annuo effettivo di
$(1 + 0.12/12)^{12} - 1 = 12.6825\ldots\%$. La crescita è una potenza intera, calcolata in
modo esatto e arrotondata una sola volta; qui ha 24 cifre decimali ed è esatta.

```python
from decimal import Decimal

import fairmark as fm

r = fm.rates.convert("0.12", "monthly", "annual")
print(r.rate)                  # 0.126825030131969720661201
print(r.annual_growth_factor)  # 1.126825030131969720661201
assert r.rate == Decimal("1.01") ** 12 - 1

# 10% annuo effettivo come tasso a capitalizzazione continua: ln(1.1).
c = fm.rates.convert("0.10", "annual", "continuous")
assert abs(c.rate - Decimal("0.09531017980432486004")) < Decimal("1e-15")
```

In Python l'argomento per la capitalizzazione di partenza è `from_` (con il trattino basso
finale, perché `from` è una parola riservata di Python); in JSON, nella CLI e nel server MCP il
campo è `from`.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `rate` | Tasso annuo come frazione decimale (0.12 = 12% annuo), espresso con la capitalizzazione `from` | obbligatorio |
| `from` | Capitalizzazione del tasso fornito | obbligatorio |
| `to` | Capitalizzazione del tasso da restituire | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `rate` | Tasso annuo equivalente con capitalizzazione `to`, frazione decimale |
| `annual_growth_factor` | Crescita di un'unità in un anno, identica per i due tassi; `null` solo quando `from` e `to` coincidono e la crescita supera l'intervallo dei decimali (vedi sotto) |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Capitalizzazione di partenza (`from`) | annuale, semestrale, quadrimestrale, trimestrale, ogni due mesi, mensile, continua | nessuno: un tasso senza la sua capitalizzazione è ambiguo |
| Capitalizzazione di destinazione (`to`) | stesse opzioni | nessuno |
| Espressione del tasso | i tassi sono sempre espressi su base annua: un tasso di 0.12 a capitalizzazione mensile significa 1% al mese | fissa |

Quando `from` e `to` coincidono il tasso viene restituito esattamente come fornito. La sua
crescita su un anno è comunque riportata in `annual_growth_factor`. Quando quella crescita supera
l'intervallo dei decimali (circa 7,9 × 10^28), il campo è `null` e `diagnostics.not_computed`
elenca `/value/annual_growth_factor` con il codice di motivo `out_of_range`, il tasso più alto la
cui crescita un decimale può contenere, e `inputs_to_change_pointers` `["/rate", "/from"]`; una
riga di `explain.conventions` riporta la stessa informazione. Il tasso non è un errore. Con
capitalizzazioni diverse la stessa crescita rende impossibile la conversione, e il risultato è
`FM-E008` su `/rate`.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Un campo è mancante o sconosciuto, oppure una capitalizzazione non è una delle sette opzioni |
| `FM-E003` | Il tasso per periodo di capitalizzazione, $r/m$, è pari o inferiore a −100%, cioè $r \le -m$, confrontato sul tasso così come fornito; il messaggio indica `/rate` e, con più di un periodo di capitalizzazione all'anno, il limite $-m$ |
| `FM-E008` | Su `/rate`, con `reason` `range` e `/from` in `pointers`; `expected` e `fix` indicano il tasso accettato. Il tasso è superiore a $-m$ ma la sua base $1 + r/m$ è sotto la precisione dei decimali (entro circa $m \times 10^{-28}$ da $-m$); oppure, con un'altra capitalizzazione come destinazione, la sua crescita su un anno è 0 come decimale (sotto $10^{-28}$, per esempio un tasso continuo di −66, o −100), quindi nessun tasso equivalente può essere rappresentato; oppure la sua crescita su un anno supera l'intervallo dei decimali, ed `expected` indica il tasso più alto che viene convertito (con capitalizzazione continua circa 66,54) |

Un tasso continuo di −65 ha una crescita su un anno di $10^{-28}$ come decimale e viene
convertito. L'errore di una crescita sotto la precisione indica il limite di precisione, così che
un agente spieghi che l'input è troppo vicino al limite del suo dominio per un decimale, non che
è non valido:

```python
import fairmark as fm

try:
    fm.rates.convert("-66", "continuous", "monthly")
except fm.FairmarkError as error:
    print(error.code, error.pointer, error.pointers)  # FM-E008 /rate ['/rate', '/from']
    print(error.expected)  # ['a rate whose growth over one year is at least 10^-28']
```

## Precisione

La crescita su un anno è calcolata in modo esatto dal tasso e arrotondata una sola volta: il
valore correttamente arrotondato di $(1 + r/m)^m$, al massimo mezza unità della sua ultima cifra
dal valore esatto, oppure entro un'unità per $e^r$. Il tasso equivalente è arrotondato una sola
volta, e la sua garanzia dipende dalla coppia di capitalizzazioni
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)):

| Coppia | Calcolato come | Garanzia |
| --- | --- | --- |
| Frequenza di origine multiplo intero di quella di destinazione, destinazione annuale compresa | $m' ((1 + r/m)^{k} - 1)$, in modo esatto, dal tasso fornito | Il valore correttamente arrotondato: al massimo mezza unità della sua ultima cifra |
| Ogni altra coppia di capitalizzazioni periodiche | $m' ((1 + r/m)^{m/m'} - 1)$, la potenza della base esatta a 256 bit | Uno dei due decimali adiacenti al tasso esatto: entro un'unità della sua ultima cifra sotto una grandezza di 7, al massimo dieci unità sopra |
| Da capitalizzazione continua | $m' (e^{r/m'} - 1)$, l'esponenziale del quoziente esatto a 256 bit | Uno dei due decimali adiacenti al tasso esatto: entro un'unità della sua ultima cifra sotto una grandezza di 7, al massimo dieci unità sopra |
| Verso capitalizzazione continua | $m \ln(1 + r/m)$, il logaritmo della base esatta a 256 bit | Uno dei due decimali adiacenti al tasso esatto: entro un'unità della sua ultima cifra sotto una grandezza di 7, al massimo dieci unità sopra |

Sotto una grandezza di 7 ogni decimale ha 28 cifre decimali, quindi i due decimali adiacenti al
tasso esatto distano un'unità dell'ultima cifra; sopra, due decimali adiacenti possono avere un
numero di cifre decimali che differisce di uno, quindi lo scarto è al massimo di dieci unità
dell'ultima cifra del tasso restituito (SPEC-0015 D34, riformulata il 2026-12-29).

La stessa regola dà il tasso per periodo di pagamento della forma (a) dei metodi `loans.*`:
$(1 + r/m)^{k} - 1$ arrotondato una sola volta per un rapporto intero, il tasso fornito diviso
per il numero di rate all'anno per la stessa capitalizzazione, altrimenti $(1 + r/m)^{m/m'} - 1$
o $e^{r/m'} - 1$ arrotondati una sola volta, mai il tasso equivalente diviso per il numero di
rate all'anno. La radice di una crescita è l'unica radice del motore: la stessa funzione dà il
tasso di [`tvm.mirr`](tvm-mirr.md) su periodi interi e di [`tvm.xmirr`](tvm-xmirr.md) sulla
frazione d'anno esatta di una convenzione di calcolo dei giorni, con la stessa garanzia. Per
questi due metodi $G$ è il quoziente di due somme tenute prima del loro arrotondamento
(`tvm.mirr` versione 4), entro $2^{-196}$ del quoziente esatto, un errore che la garanzia
ammette; il loro tasso sotto la precisione dei decimali è 0, dichiarato nel loro explain, mai un
errore.
Una conversione seguita dalla sua inversa restituisce il tasso originale entro $10^{-20}$. I casi
di riferimento sono verificati entro $10^{-19}$.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/rates.convert/`, da un calcolo
  indipendente a 50 cifre (`scripts/reference_time.py`), compresi il 7,35% annuo effettivo
  convertito in `bimonthly` e in `four_monthly` e il rifiuto di un tasso di −3 a
  capitalizzazione quadrimestrale ($r/m = -1$).
- Le conversioni tra una capitalizzazione periodale e `annual` concordano con le funzioni
  `EFFECT` e `NOMINAL` dei fogli di calcolo (Excel, LibreOffice).
