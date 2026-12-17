---
source: methods/loans-amortisation-schedule.md
source_hash: 0720dfdcb91c
---
# Piano di ammortamento (`loans.amortisation_schedule`)

Restituisce il piano di ammortamento di un finanziamento: per ogni periodo la rata, la quota
interessi, la quota capitale e il debito residuo, con i totali e la rettifica dell'ultima rata
che porta il debito residuo esattamente a zero. Sono disponibili tre tipi di ammortamento, con
un preammortamento iniziale facoltativo e un balloon facoltativo. Si usa per inserire gli
interessi di ogni anno e il debito residuo in un business plan e nella posizione finanziaria
netta, o per riconciliare un piano con quello della banca.

Versione del metodo: 3. La versione 3 recepisce la rata di [`loans.instalment`](loans-instalment.md)
versione 3: il fattore di rendita, il valore attuale del balloon e, nella forma (a), la conversione
del tasso sono ciascuno calcolati in modo esatto e arrotondati una sola volta, quindi le righe
possono variare nelle ultime cifre. Un tasso periodico così vicino a −100% che la rata costante
non può essere rappresentata è rifiutato con `FM-E008` sul campo del tasso, e un importo oltre
l'intervallo dei decimali indica gli input da modificare. La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Tipi di ammortamento

I nomi sono quelli del regolamento europeo sulle segnalazioni del credito (Regolamento (UE)
2016/867, Allegato IV, "tipo di ammortamento"):

| Tipo | Che cosa resta costante | Prassi italiana |
| --- | --- | --- |
| `french` | la rata: il totale di capitale e interessi è uguale in ogni rata | ammortamento alla francese (a rata costante) |
| `fixed_amortisation_schedule` | la quota capitale: il capitale rimborsato in ogni rata è uguale | ammortamento all'italiana (a quota capitale costante) |
| `bullet` | solo gli interessi: l'intero capitale si rimborsa con l'ultima rata | bullet (rimborso integrale del capitale con l'ultima rata) |

## Formula

Con il tasso periodico $i$, $n$ rate (l'intera durata), $g$ periodi iniziali di soli interessi
(preammortamento) e un balloon $B$ rimborsato con l'ultima rata, ogni periodo $k$ parte dal
debito residuo iniziale $D_{k-1}$ ($D_0 = P$):

$$
I_k = i\,D_{k-1}
\qquad
C_k =
\begin{cases}
0 & k \le g \text{ (preammortamento) o bullet prima dell'ultimo periodo} \\
A - I_k & \text{french} \\
(P - B) / (n - g) & \text{fixed amortisation schedule}
\end{cases}
\qquad
D_k = D_{k-1} - C_k
$$

La rata del periodo $k$ è $I_k + C_k$. Per `french`, $A$ è la rata costante di
[`loans.instalment`](loans-instalment.md) sugli $n - g$ periodi successivi al preammortamento,
con il balloon (la stessa implementazione):

$$
A = \frac{\left(P - B\,(1 + i)^{-(n-g)}\right) i}{1 - (1 + i)^{-(n-g)}}
$$

**Ultimo periodo.** La quota capitale del periodo $n$ è il debito residuo iniziale $D_{n-1}$,
balloon compreso, quindi il debito residuo finale è esattamente zero. La differenza tra
l'ultima rata, al netto del balloon, e la rata ordinaria di quel periodo è riportata come
`final_adjustment` (rettifica dell'ultima rata). Senza arrotondamento è zero salvo le ultime
cifre dell'aritmetica; con l'arrotondamento assorbe l'arrotondamento accumulato.

**Arrotondamento.** Quando è scelto, l'arrotondamento si applica all'importo che il tipo
mantiene costante, così che il tipo conservi il suo significato: la rata di un piano alla
francese, la quota capitale di un piano all'italiana. Le quote interessi non sono mai
arrotondate. Un piano bullet non ha importi costanti da arrotondare oltre ai propri interessi,
quindi l'arrotondamento non lo modifica.

La rata $k$ si paga alla fine del periodo $k$ (tempo $k$): questa versione del metodo supporta
solo rate posticipate.

## Esempio

L'esempio svolto di un finanziamento alle imprese in Watts, *Business and Financial
Mathematics*, sezione 6.1: 50.000 al 5% con capitalizzazione trimestrale, rimborsati con sei
rate semestrali arrotondate al centesimo. Il tasso periodico è $1.0125^2 - 1 = 0.02515625$:
quattro è un multiplo intero di due, quindi il motore calcola questa espressione in modo esatto e
la arrotonda una sola volta, e il tasso è esatto:

```python
from decimal import Decimal

import fairmark as fm

loan = fm.loans.amortisation_schedule(
    50000, 6, rate="0.05", compounding="quarterly", payment_frequency="semi_annual",
    amortisation_type="french", timing="ordinary", decimal_places=2, rounding_mode="half_up",
)
assert loan.periodic_rate == Decimal("0.02515625")  # (1 + 0.05 / 4)^2 − 1, exact
first, last = loan.rows[0], loan.rows[-1]
assert first["instalment"] == Decimal("9082.24")
assert round(first["interest_portion"], 20) == Decimal("1257.8125")  # not rounded
assert round(last["instalment"], 2) == Decimal("9082.26")  # the book's final payment
assert last["outstanding_balance"] == 0
assert round(loan.final_adjustment, 4) == Decimal("0.0171")
assert round(loan.totals["interest"], 2) == Decimal("4493.46")

# Ammortamento all'italiana: 120.000 in 8 trimestri al 6% con capitalizzazione trimestrale.
fixed = fm.loans.amortisation_schedule(
    120000, 8, rate="0.06", compounding="quarterly", payment_frequency="quarterly",
    amortisation_type="fixed_amortisation_schedule", timing="ordinary",
)
assert [row["principal_portion"] for row in fixed.rows] == [Decimal(15000)] * 8
assert fixed.totals["interest"] == Decimal(8100)

# Due mesi di preammortamento, poi un piano alla francese con un balloon del 20% del capitale.
grace = fm.loans.amortisation_schedule(
    100000, 60, rate="0.048", compounding="monthly", payment_frequency="monthly",
    amortisation_type="french", timing="ordinary", principal_grace_periods=2,
    balloon_amount=20000,
)
assert grace.rows[0]["instalment"] == Decimal(400)
assert grace.rows[-1]["balloon_amount"] == Decimal(20000)
assert abs(grace.final_adjustment) < Decimal("1e-18")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `principal` | Capitale finanziato, in unità di valuta, maggiore di 0 | obbligatorio |
| `rate`, `compounding`, `payment_frequency` | Tasso annuo nominale con la sua capitalizzazione e il numero di rate all'anno (forma a); i valori sono quelli di [`loans.instalment`](loans-instalment.md), compresi `four_monthly` (3 all'anno) e `bimonthly` (6 all'anno) | una forma di tasso obbligatoria |
| `periodic_rate` | Tasso per periodo di pagamento, frazione decimale, maggiore di −1 (forma b) | una forma di tasso obbligatoria |
| `number_of_instalments` | Intera durata, preammortamento compreso, da 1 a 10000 | obbligatorio |
| `timing` | `ordinary` (rata posticipata); `due` non è accettato da questa versione del metodo | obbligatorio |
| `amortisation_type` | `french`, `fixed_amortisation_schedule` o `bullet` | obbligatorio |
| `principal_grace_periods` | Periodi iniziali di soli interessi, inferiori a `number_of_instalments`; non con `bullet` | `0` |
| `balloon_amount` | Capitale rimborsato con l'ultima rata, $0 \le B < P$; non con `bullet` | `0` |
| `rounding` | `decimal_places` (da 0 a 6) e `mode` (`half_up` o `half_even`), entrambi obbligatori | nessuno |

Le forme del tasso sono descritte in [`loans.instalment`](loans-instalment.md).

## Output

| Campo | Significato |
| --- | --- |
| `periodic_rate` | Tasso per periodo di pagamento utilizzato |
| `rows` | Una riga per periodo: `period`, `time`, `instalment`, `interest_portion`, `principal_portion`, `outstanding_balance` e, nell'ultima riga, `balloon_amount` |
| `totals` | `instalments`, `interest` e `principal` (le quote capitale sommano al capitale entro $10^{-26}$ del capitale, non esattamente: vedi [Precisione](#precisione)) |
| `final_adjustment` | Ultima rata meno il balloon meno la rata ordinaria dell'ultimo periodo |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Forma del tasso | (a) tasso annuo con capitalizzazione e periodicità della rata, oppure (b) tasso periodico | esattamente una, obbligatoria |
| Momento di pagamento | rata posticipata: rata $k$ al tempo $k$ | obbligatorio, solo `ordinary` |
| Tipo di ammortamento | `french`, `fixed_amortisation_schedule`, `bullet` | obbligatorio |
| Preammortamento | da 0 a $n - 1$ periodi di soli interessi | 0, riportato come default |
| Balloon | $0 \le B < P$, rimborsato con l'ultima rata | 0, riportato come default |
| Arrotondamento | nessuno, oppure da 0 a 6 decimali con `half_up` o `half_even`, sulla rata (`french`) o sulla quota capitale (`fixed_amortisation_schedule`) | nessuno |
| Interessi di un periodo | tasso periodico × debito residuo iniziale (regime di interesse composto), mai arrotondati | fissa |
| Rettifica dell'ultima rata | ultima quota capitale = debito residuo iniziale dell'ultimo periodo | sempre applicata, riportata |
| Aritmetica | con un tasso diverso da zero, il fattore di rendita di `french` e il valore attuale del balloon (e nella forma (a) la conversione del tasso) sono ciascuno calcolati in modo esatto e arrotondati una sola volta a un decimale, con le metà alla cifra pari | fissa, riportata |

La tracciabilità del calcolo (audit trail) ha un numero fisso di passaggi qualunque sia la
durata: il tasso periodico, l'importo ordinario e il suo arrotondamento, la ricorrenza
enunciata una volta, il primo periodo (e il primo periodo dopo il preammortamento) con i numeri
sostituiti, l'ultimo periodo con la rettifica, e i totali. Le righe riportano i numeri di ogni
periodo.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Momento di pagamento `due`, capitale pari a 0 o negativo, `number_of_instalments` pari a 0 o superiore a 10000, forma di tasso incompleta o doppia, arrotondamento senza modalità o con più di 6 decimali, oppure un campo mancante o sconosciuto |
| `FM-E003` | `periodic_rate` è pari o inferiore a −100%, oppure `rate` è pari o inferiore a −100% per periodo di capitalizzazione ($r \le -m$, confrontato sul tasso così come fornito); il messaggio indica il campo, `/periodic_rate` o `/rate` |
| `FM-E020` | Il balloon è negativo, non inferiore al capitale, oppure indicato con `bullet` |
| `FM-E022` | Il preammortamento non è inferiore al numero delle rate, oppure è indicato con `bullet` |
| `FM-E023` | Con l'arrotondamento, il debito residuo diventerebbe negativo prima dell'ultimo periodo, oppure l'ultima quota capitale o l'ultima rata sarebbe negativa (arrotondamento troppo grossolano per il finanziamento) |
| `FM-E008` | Con `reason` `range`, un campo da modificare e un `fix` che indica ogni campo. Un piano alla francese la cui rata costante non può essere rappresentata, perché il tasso periodico è così vicino a −100% che il fattore di rendita supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (per esempio un tasso continuo di −65 nella forma (a)), o il cui balloon ha un valore attuale oltre l'intervallo: sul campo del tasso fornito (`/rate` o `/periodic_rate`), con `/compounding` e `/payment_frequency` nella forma (a), `/number_of_instalments` e, per il balloon, `/balloon_amount` in `pointers`, come in [`loans.instalment`](loans-instalment.md#errori). Un tasso della forma (a) che non può essere convertito, come in [`rates.convert`](rates-convert.md#errori). Una rata, una riga o un totale oltre l'intervallo: su `/principal`, con i campi del tasso, `/number_of_instalments` e `/balloon_amount` quando forniti; con `rounding`, quando lo stesso piano senza arrotondamento rientra nell'intervallo, su `/rounding`, perché un importo arrotondato sposta il debito residuo del suo errore di arrotondamento, capitalizzato a ogni periodo. La rata non è mai restituita pari a 0 |

## Precisione

La rata costante di un piano alla francese è quella di `loans.instalment`: il suo fattore di
rendita e il valore attuale del balloon sono i valori correttamente arrotondati delle loro
espressioni ([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)),
e la rata è il loro quoziente in aritmetica decimale.

Ogni periodo usa una moltiplicazione e due sottrazioni, ciascuna arrotondata al massimo una volta
alle 28 cifre significative del motore, quindi ogni riga è esatta entro $10^{-26}$ del capitale:
rata = quota interessi + quota capitale e debito residuo finale del periodo = debito residuo
iniziale − quota capitale. Queste identità non sono esatte: una quota capitale o un debito residuo
finale il cui valore esatto richiede più cifre di quante un decimale ne contenga è arrotondato una
sola volta, e nessuna riga rimborsa il residuo di un debito residuo finale (345 delle 360 righe di
150.000 allo 0,5% su 360 periodi ne hanno uno). Le quote capitale sommano quindi al capitale entro
$10^{-26}$ del capitale, e non esattamente: su 512 piani con seme fisso (i tre tipi, preammortamento,
balloon e arrotondamento, fino a 120 periodi) la somma esatta delle quote capitale riportate
differisce dal capitale in 246 casi, al massimo di $2{,}2 \times 10^{-27}$ del capitale (verificato
da `crates/fairmark-core/tests/properties.rs`); nel caso a 360 periodi, di $5{,}6 \times 10^{-23}$
in unità di valuta, $3{,}7 \times 10^{-28}$ del capitale. `totals.principal` rispetta lo stesso limite. Il debito residuo finale dell'ultima riga è sempre
esattamente zero, per costruzione: l'ultimo periodo rimborsa il debito residuo iniziale.

La rata è memorizzata con 28-29 cifre significative. L'ultimo periodo paga il debito residuo
effettivamente rimasto, quindi la rettifica dell'ultima rata assorbe quell'errore di
memorizzazione, amplificato di $(1 + i)$ a ogni periodo. Misurata senza arrotondamento su un
capitale di 150.000: circa $3 \times 10^{-22}$ su 360 periodi mensili allo 0,5%;
$8 \times 10^{-19}$ su 10000 periodi allo 0,1%; $1{,}3 \times 10^{-14}$ al 25% su 100 periodi.
Resta sotto $10^{-18}$ del capitale finché $(1 + i)^n \le 10^{10}$ (ad esempio 1200 periodi
all'1,9%, oppure 470 periodi al 5%); oltre cresce con $(1 + i)^n$, fino a circa 397 al 5% su 1200
periodi, che è la conseguenza dell'ultima cifra della rata, non della ricorrenza. In pratica: un
finanziamento trentennale a rate mensili al 15% annuo ha $(1 + i)^n$ pari a circa 88, ben dentro
l'intervallo. Con l'arrotondamento, la rettifica è dominata dall'arrotondamento stesso.

Il valore attuale delle rate al tasso periodico, ricalcolato a 80 cifre dalle righe restituite, è
stato misurato rispetto al capitale su 200 piani con seme fisso senza arrotondamento (seme
20261219: i tre tipi, preammortamento e balloon, da 1 a 3.000 periodi, tassi periodici da
−4,99% a 4,99% e di ±$10^{-9}$ fino a ±$10^{-7}$). Con un tasso pari a zero o superiore coincide
con il capitale entro $5 \times 10^{-26}$ del capitale. Con un tasso negativo ogni fattore di
sconto $(1 + i)^{-k}$ è maggiore di 1 e amplifica l'ultima cifra memorizzata delle righe: entro
$10^{-19}$ del capitale finché $(1 + i)^{-n} \le 10^{10}$, e senza un limite utile oltre: un
ammortamento all'italiana di 150.000 a $-4{,}83\%$ su 2.017 periodi, dove $(1 + i)^{-n}$ è circa
$2{,}3 \times 10^{43}$, dà circa $1{,}3 \times 10^{13}$ volte il capitale.
`python/tests/test_reference_loans.py` verifica questi limiti e questo esempio, il caso a 360
periodi e le rettifiche dell'ultima rata indicate sopra.
I casi di riferimento sono verificati a $10^{-20}$, oppure esattamente quando
tutti i valori sono decimali finiti.

## Verificato con

- Due esempi svolti da libri di testo, entro mezzo centesimo: Valerie Watts, *Business and
  Financial Mathematics* (Fanshawe College Pressbooks), sezione 6.1, il finanziamento alle
  imprese di 50.000; Jean-Paul Olivier, *Business Math: A Step-by-Step Handbook* (Lyryx
  Learning, 2018 Revision A), Example 13.3A.
- Casi di riferimento in `tests/golden/loans.amortisation_schedule/`: gli esempi svolti di
  ECMA-376 della quota capitale e un riferimento indipendente a 50 cifre
  (`scripts/reference_loans.py`), confrontato anche riga per riga su finanziamenti casuali dei
  tre tipi.
- Le funzioni della quota interessi e della quota capitale di `numpy_financial` per piani alla
  francese senza arrotondamento.
