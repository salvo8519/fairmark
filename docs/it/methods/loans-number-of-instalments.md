---
source: methods/loans-number-of-instalments.md
source_hash: 77569b5cfaee
---
# Numero delle rate (`loans.number_of_instalments`)

Restituisce quante rate di un importo dato rimborsano un finanziamento: il numero esatto di
periodi, il numero intero delle rate e l'importo dell'ultima rata, che porta il debito
residuo esattamente a zero. Si usa quando il debitore può sostenere una certa rata e la
domanda è quanto dura il finanziamento.

Versione del metodo: 4. La versione 4 calcola il numero esatto di periodi dai valori che il suo
passaggio scrive e tiene in modo esatto ogni importo dovuto della ricorrenza del debito residuo,
quindi la rata finale è l'importo dovuto esatto arrotondato una sola volta. Con essa il numero
delle rate può cambiare: 20.000 al 5% per periodo rimborsati con rate di
1000,0000235424873127452507414 richiedono 360 rate, l'ultima di 1000,0000235424873127106412629,
dove la versione 3, che arrotondava ogni importo dovuto, dava 361 rate con un'ultima rata di circa
$10^{-15}$. `FM-E021` è deciso sulla condizione esatta della ricorrenza del debito residuo (issue #561; vedi la
[guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 3 calcola ogni rapporto $\ln(1 + x)/x$ con il logaritmo dell'unica implementazione del
motore, a 256 bit e arrotondato una sola volta, invece di una serie sui decimali, e con rata
anticipata divide il capitale per $1 + i$ in modo esatto, arrotondato una sola volta: il numero
esatto di periodi può variare nelle ultime cifre, verso il valore esatto. Un tasso della forma (a)
che non può essere convertito indica il tasso, e il capitale un periodo prima della prima rata oltre
l'intervallo dei decimali indica gli input da modificare. La versione 2 modifica il contratto, non i
numeri: `null` è letto come non fornito, le stringhe decimali seguono la grammatica dei numeri
pubblicata nello schema di input e lo schema contrassegna i campi di importo con `x-fairmark-unit`.
Vedi la [migrazione dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Con il tasso periodico $i$, il capitale $P$ e la rata $A$:

$$
n^* = \frac{-\ln\left(1 - \dfrac{i\,P'}{A}\right)}{\ln(1 + i)}
\qquad
P' =
\begin{cases}
P & \text{rata posticipata} \\
P / (1 + i) & \text{rata anticipata}
\end{cases}
\qquad
n^* = \frac{P}{A} \text{ quando } i = 0
$$

Il numero delle rate è $N = \lceil n^* \rceil$. L'ultima rata è l'importo dovuto alla sua data
di pagamento, dalla ricorrenza del debito residuo:

$$
b_1 = P\,(1 + i) \text{ (posticipata) oppure } P \text{ (anticipata)}, \qquad
b_k = (b_{k-1} - A)(1 + i), \qquad
\text{ultima rata} = b_N
$$

Il tasso periodico si ricava come in [`loans.instalment`](loans-instalment.md): un tasso annuo
nominale con capitalizzazione e periodicità della rata, oppure un tasso periodico.

## Esempio

Un finanziamento di 3.000 al 2% trimestrale rimborsato con rate trimestrali di 800 richiede
quattro rate, l'ultima inferiore alle altre:

```python
from decimal import Decimal

import fairmark as fm

term = fm.loans.number_of_instalments(3000, 800, periodic_rate="0.02", timing="ordinary")
assert term.number_of_instalments == 4
assert term.final_instalment == Decimal("750.01008")  # (((3000 x 1.02 - 800) x 1.02 - 800) x 1.02 - 800) x 1.02
assert abs(term.exact_number_of_periods - Decimal("3.936929191448856778307291")) < Decimal("1e-20")

# Rate mensili anticipate di 500, tasso annuo effettivo del 7%.
advance = fm.loans.number_of_instalments(
    15000, 500, rate="0.07", compounding="annual", payment_frequency="monthly", timing="due"
)
assert advance.number_of_instalments == 33
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `principal` | Capitale finanziato, in unità di valuta, maggiore di 0 | obbligatorio |
| `rate`, `compounding`, `payment_frequency` | Tasso annuo nominale con la sua capitalizzazione e il numero di rate all'anno (forma a); i valori sono quelli di [`loans.instalment`](loans-instalment.md), compresi `four_monthly` (3 all'anno) e `bimonthly` (6 all'anno) | una forma di tasso obbligatoria |
| `periodic_rate` | Tasso per periodo di pagamento, frazione decimale, maggiore di −1 (forma b) | una forma di tasso obbligatoria |
| `instalment` | Rata costante, in unità di valuta | obbligatorio |
| `timing` | `ordinary` (rata posticipata) o `due` (rata anticipata) | obbligatorio |

Questa versione del metodo non accetta un balloon.

## Output

| Campo | Significato |
| --- | --- |
| `periodic_rate` | Tasso per periodo di pagamento utilizzato |
| `exact_number_of_periods` | $n^*$ |
| `number_of_instalments` | $N = \lceil n^* \rceil$, da 1 a 10000 |
| `final_instalment` | Importo dell'ultima rata, che porta il debito residuo a zero |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Forma del tasso | (a) tasso annuo con capitalizzazione e periodicità della rata, oppure (b) tasso periodico | esattamente una, obbligatoria |
| Momento di pagamento | `ordinary`, `due` | nessuno: va scelto |
| Numero intero di periodi | un $n^*$ entro $10^{-20}$ da un intero è considerato pari a quell'intero; $N$ è poi confermato dalla ricorrenza del debito residuo: la prima rata il cui importo dovuto supera $A$ al massimo di $10^{-20}$ del capitale | fissa |
| Ultima rata | importo dovuto alla sua data di pagamento, debito residuo esattamente zero: inferiore ad $A$ quando $n^*$ non è intero, superiore ad $A$ al massimo di $10^{-20}$ del capitale quando $n^*$ è considerato intero | fissa |
| Tasso zero | $n^* = P / A$, mostrato come passaggio separato | applicato quando $i = 0$ |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

La tolleranza sui numeri interi e la ricorrenza esistono perché una rata calcolata a piena
precisione da [`loans.instalment`](loans-instalment.md) restituisca il proprio numero di rate,
invece di una rata in più pari a una frazione di centesimo.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Capitale pari a 0 o negativo, più di 10000 rate necessarie, forma di tasso incompleta o doppia, un campo `balloon_amount`, oppure un campo mancante o sconosciuto |
| `FM-E003` | `periodic_rate` è pari o inferiore a −100%, oppure `rate` è pari o inferiore a −100% per periodo di capitalizzazione ($r \le -m$, confrontato sul tasso così come fornito); il messaggio indica il campo, `/periodic_rate` o `/rate` |
| `FM-E021` | La rata è pari a 0 o negativa, oppure non supera $i\,P'$, la quota interessi del primo periodo, qualunque sia il segno del tasso: il debito residuo non arriva mai a zero. Il confronto è esatto ed è la condizione della ricorrenza del debito residuo stessa: con $b_1$ il primo importo dovuto ($P(1 + i)$ arrotondato una sola volta con rata posticipata, $P$ con rata anticipata), gli importi dovuti scendono quando $A(1 + i) > i\,b_1$, cioè $A > i\,P/(1 + i)$ con rata anticipata. Non lo decidono né $P'$ arrotondato né gli interessi arrotondati: una rata superiore a quell'importo è accettata anche quando gli interessi mostrati si arrotondano a essa, e una pari o inferiore è rifiutata anche quando gli interessi mostrati si arrotondano sotto di essa |
| `FM-E008` | Con `reason` `range`: un tasso della forma (a) che non può essere convertito, su `/rate`, come in [`rates.convert`](rates-convert.md#errori); il capitale un periodo prima della prima rata, $P / (1 + i)$, oltre l'intervallo dei decimali, su `/principal`, con i campi del tasso e `/timing` in `pointers`. Un numero esatto di periodi oltre l'intervallo corrisponde al rifiuto di più di 10000 rate, `FM-E001` |

## Precisione

$n^*$ si calcola come $q \times \dfrac{\ln(1 - i q)/(-i q)}{\ln(1 + i)/i}$ con $q = P'/A$. Ogni
rapporto $\ln(1 + x)/x$ è il logaritmo del valore esatto $1 + x$, calcolato a 256 bit con un
numero fisso di termini e diviso per $x$ con la stessa ampiezza, poi arrotondato una sola volta:
entro un'unità della sua ultima cifra, anche per tassi piccoli, positivi o negativi
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). Con
rata anticipata, $P' = P / (1 + i)$ è il valore correttamente arrotondato. Misure contro la
formula chiusa a 80 cifre su 440 finanziamenti con seme fisso (seme 20261217: orizzonti fino a
9.000 periodi con $(1 + i)^{n^*}$ da 1/100 a 100, tassi periodici da −2,99% a 2,99%, zero, e
$\pm 10^{-9}$ e $\pm 10^{-11}$, rata posticipata e anticipata): $n^*$ differisce al massimo di
$5 \times 10^{-24}$, al massimo $2 \times 10^{-27}$ del suo valore. Più la rata si avvicina
all'interesse, più l'errore cresce: $1 - i P'/A$ è piccolo e l'ultima cifra di $P'/A$ pesa in
proporzione a $(1 + i)^{n^*}$. Per 829.357,22 allo 0,69% con rata anticipata di 5.683,35,
$(1 + i)^{n^*}$ è circa $1{,}9 \times 10^{7}$ e $n^*$ differisce di circa $3{,}3 \times 10^{-19}$.
`python/tests/test_reference_loans.py` verifica questi valori. Proprio al limite, quando
$i \times q$ si arrotonda a 1 o più, la forma sopra non ha logaritmo e $n^*$ è preso dalla
quota esatta della rata che resta dopo gli interessi su $b_1$,
$-\ln\big((A(1 + i) - i\,b_1)/(A(1 + i))\big) / \ln(1 + i)$, i due logaritmi e il loro
quoziente a 256 bit, arrotondato una sola volta; il suo passaggio lo dichiara, e quel valore è
entro un'unità della sua ultima cifra. Per $10^{27}$ con rata anticipata al 2,563% per periodo
rimborsati con rate di 24989518637325351247525910,904 è 2614,6700112713238806960143486 e
$N = 2615$. Appena prima di quel limite la forma con $q$ è mal condizionata, perché $q$ è
arrotondato: per $5 \times 10^{21}$ con rata anticipata al 30% per periodo rimborsati con rate
di 1153846153846153846153,84616 il passaggio dà $n^* = 230{,}603$ dove la quota esatta dà
230,580; entrambi danno $N = 231$. $n^*$ è il punto da cui parte la ricerca di $N$, mai ciò che
lo decide. Il numero delle rate e l'ultima
rata non dipendono da questa precisione: $N$ è confermato dalla ricorrenza del debito residuo, e
ogni importo dovuto della ricorrenza è il suo valore esatto a partire da $b_1$, in forma chiusa,
quindi l'ultima rata è l'importo dovuto esatto arrotondato una sola volta (SPEC-0009 R34). Su 400
finanziamenti con seme fisso (seme 20261218: fino a 10.000 rate con $(1 + i)^N$ al massimo 100,
tassi periodali da −2,99% a 2,99%, zero, e $\pm 10^{-9}$ e $\pm 10^{-11}$, entrambe le scadenze)
è entro mezza unità della sua ultima cifra dalla ricorrenza a 50 cifre; per 100.000 a $-10^{-11}$
per periodo con rate anticipate su 10.000 rate è `9.999999500050008328333749611`, dove la
versione 3, che arrotondava ogni importo dovuto, dava `9.999999500050008328335237976`. Lo stesso
file di test verifica questi valori. I casi di riferimento sono verificati a $10^{-20}$.

## Verificato con

- Casi di riferimento in `tests/golden/loans.number_of_instalments/`, da un riferimento
  indipendente a 50 cifre (`scripts/reference_loans.py`), compresa la rata dell'esempio svolto
  di ECMA-376, che restituisce esattamente 10 rate, e tassi negativi piccoli su 1200 e 10000
  periodi.
- La funzione del numero di periodi di `numpy_financial` su finanziamenti casuali, per entrambi
  i momenti di pagamento.
