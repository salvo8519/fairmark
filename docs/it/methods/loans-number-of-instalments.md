---
source: methods/loans-number-of-instalments.md
source_hash: fd5464bd58c6
---
# Numero delle rate (`loans.number_of_instalments`)

Restituisce quante rate di un importo dato rimborsano un finanziamento: il numero esatto di
periodi, il numero intero delle rate e l'importo dell'ultima rata, che porta il debito
residuo esattamente a zero. Si usa quando il debitore può sostenere una certa rata e la
domanda è quanto dura il finanziamento.

Versione del metodo: 5. La versione 5 (SPEC-0009, emendamento B) risponde a una sola domanda:
con questa rata, quante rate rimborsano il finanziamento? Il numero è sempre quello matematico,
$N_0$, la prima rata il cui importo dovuto esatto non supera la rata, e la rata finale è
quell'importo dovuto esatto, al massimo pari alla rata. È richiesto un `regime`:
`contractual`, con il `rounding` con cui la rata è stata arrotondata, oppure `analytical`. Il
regime determina solo l'incertezza $e_A$ della rata, mezza unità dei suoi decimali dichiarati,
che decide due segnalazioni e mai il numero delle rate: l'avviso `FM-W025`, che dà la lettura
contrattuale quando l'ultima rata è solo il residuo di quell'arrotondamento, e l'avvertenza
`FM-W022`. Un tasso periodico negativo aggiunge `FM-W024`. La versione 4 decideva il numero
delle rate sull'intervallo e assorbiva il residuo in un conguaglio finale; vedi la [guida alla
migrazione](../reference/migration.md#regimi-dei-finanziamenti-contrattuale-e-analitico). La
versione 4 calcola il numero esatto di periodi dalla quota esatta della rata che resta dopo gli
interessi, senza arrotondare prima alcun quoziente, e tiene in modo esatto ogni importo dovuto
della ricorrenza del debito residuo, quindi la rata finale è l'importo dovuto esatto arrotondato
una sola volta. Con essa il numero delle rate può cambiare: 20.000 al 5% per periodo rimborsati
con rate di 1000,0000235424873127452507414 richiedono 360 rate, l'ultima di
1000,0000235424873127106412629, dove la versione 3, che arrotondava ogni importo dovuto, dava 361
rate con un'ultima rata di circa $10^{-15}$. `FM-E021` è deciso sulla condizione esatta della
ricorrenza del debito residuo (issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)).
Dalle decisioni del maintainer del 2026-12-28 il numero delle rate è deciso senza tolleranza, dal
primo importo dovuto esatto e dall'intervallo del numero di rate che la rata fornita e il
tasso ammettono; la rata finale porta il conguaglio finale quando quell'intervallo contiene un
solo numero intero, e un finanziamento il cui numero di rate dipende dall'ultima cifra della
rata riporta l'avvertenza `FM-W022`. La versione 3 calcola ogni rapporto $\ln(1 + x)/x$ con il
logaritmo dell'unica implementazione del motore, a 256 bit e arrotondato una sola volta, invece di
una serie sui decimali, e con rata anticipata divide il capitale per $1 + i$ in modo esatto,
arrotondato una sola volta: il numero esatto di periodi può variare nelle ultime cifre, verso il
valore esatto. Un tasso della forma (a) che non può essere convertito indica il tasso, e il capitale
un periodo prima della prima rata oltre l'intervallo dei decimali indica gli input da modificare. La
versione 2 modifica il contratto, non i numeri: `null` è letto come non fornito, le stringhe
decimali seguono la grammatica dei numeri pubblicata nello schema di input e lo schema contrassegna
i campi di importo con `x-fairmark-unit`. Vedi la [migrazione dalla
0.1.0-alpha.1](../reference/migration.md).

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

Il numero delle rate viene dalla ricorrenza del debito residuo, l'importo dovuto alla data di
pagamento di ogni rata, tenuto in modo esatto:

$$
b_1 = P\,(1 + i) \text{ (posticipata) oppure } P \text{ (anticipata)}, \qquad
b_k = (b_{k-1} - A)(1 + i)
$$

Con $e = 1$ con rata posticipata e 0 con rata anticipata, $u = 1 + i$ e
$s_k(u) = 1 + u + \dots + u^{k-1}$, il debito residuo dopo $k$ rate è
$r_k(A, u) = P\,u^{k-1+e} - A\,s_k(u) = b_k - A$. La rata è nota a meno di $e_A$, mezza unità
dei suoi decimali dichiarati (vedi sotto), e un tasso convertito a meno degli arrotondamenti
della sua conversione, $u_{lo} \le u \le u_{hi}$ (per un tasso fornito $u_{lo} = u_{hi} = u$).
Ogni rata e ogni tasso in quell'insieme rimborsano il finanziamento in un numero frazionario di
rate compreso tra i suoi valori in due angoli:

- $n_{lo}$, il primo $k$ il cui debito residuo nell'angolo veloce $(A + e_A, u_{lo})$ non è
  superiore a zero;
- $n_{hi}$, l'ultimo $k$ il cui debito residuo nell'angolo lento $(A - e_A, u_{hi})$ non è
  inferiore a zero.

Sono i numeri interi agli estremi dell'intervallo. Decidono solo le segnalazioni; il numero
delle rate è sempre $N_0$, il primo $k$ con $r_k(A, u) \le 0$, e la rata finale è $b_{N_0}$,
arrotondato una sola volta a un decimale:

- quando $n_{lo} = n_{hi} = N_0 - 1$, l'ultima rata è solo il residuo dell'arrotondamento
  dichiarato della rata, e l'avviso `FM-W025` dà la lettura contrattuale: con il conguaglio
  finale il contratto ha $N_0 - 1$ rate, l'ultima di $b_{N_0 - 1}$, esatto e arrotondato una sola
  volta. [`loans.amortisation_schedule`](loans-amortisation-schedule.md) calcola il piano di
  quel contratto, i cui importi, a differenza di questi due, sono ai decimali del regime;
- quando l'intervallo contiene più di un numero intero ($n_{hi} > n_{lo}$), oppure il suo
  angolo lento non rimborsa il finanziamento o richiede più di 10000 rate, l'avvertenza
  `FM-W022` indica che la dichiarazione non determina il numero delle rate, che resta $N_0$;
- altrimenti ($n_{lo} = n_{hi} = N_0$, oppure $n_{hi} < n_{lo}$), nessuna segnalazione.

$e_A$ viene dalla dichiarazione, mai dalle cifre della rata (costituzione IX): in regime
`contractual` è $10^{-d}/2$, mezza unità di `rounding.decimal_places`, poiché entrambe le
modalità offerte arrotondano al più vicino, e la rata non può avere più di $d$ decimali; in
regime `analytical` è $10^{-s}/2$, con $s$ la scala analitica di
[`loans.instalment`](loans-instalment.md#regimi) derivata con 10000 rate, il massimo ammesso, e
innalzata dai decimali del capitale e della rata. "131.50" e "131.5" danno lo stesso risultato.
Il limite di 10000 rate si applica a $N_0$: 150.000 allo 0,01% per periodo rimborsati con rate
di 23,730341 ne richiedono 10001 e sono rifiutati con `FM-E001`, il cui messaggio, in regime
`contractual` con 6 decimali, indica la lettura contrattuale di 10000 rate, l'ultima di
23,732051547395352725505443541.

I conteggi sono esatti perché il debito residuo ha il segno di $P - A\,V_k(u)$, con
$V_k(u) = \sum_{t=e}^{k-1+e} u^{-t}$ il valore attuale di $k$ rate unitarie: è decrescente in
$A$, crescente in $u$ per ogni $u > 0$ (anche sotto 1, per un tasso negativo) e decrescente in
$k$, quindi un debito residuo che non è superiore a zero resta tale (SPEC-0009 R36 punto 6), e
$n_{lo} \le N_0 \le n_{hi} + 1$: con $n_{lo} = n_{hi} = n$, $N_0$ è $n$ oppure $n + 1$ (R45).

L'andata e ritorno, con le sue condizioni esatte (senza balloon, che questo metodo non
accetta): sia $A$ la rata restituita da [`loans.instalment`](loans-instalment.md), la rata
esatta $A^*$ arrotondata al più vicino ai suoi decimali, per $n$ rate in un regime. Fornita di
nuovo con gli stessi input e lo stesso regime, questo metodo restituisce $n$ senza segnalazioni
quando $A \ge A^*$; $n + 1$ quando $A < A^*$, con una rata finale che è il minuscolo residuo
dell'arrotondamento, $(A^* - A)\,s_n(u)\,u$ con rata posticipata, e l'avviso `FM-W025` che
indica $n$; oppure l'uno o l'altro con `FM-W022` quando l'intervallo contiene più di un numero
intero. 1000 al 10% su 3 periodi: la rata analitica 402,114803625377643504531722 è inferiore ad
$A^* = 133100/331$ di circa $5{,}4 \times 10^{-26}$, quindi 4 rate, l'ultima di
$1{,}98 \times 10^{-25}$, con `FM-W025` che indica 3 rate, l'ultima di
402,11480362537764350453172218; la rata contrattuale 402,11, a 2 decimali, dà 4 rate, l'ultima
di 0,01749, con `FM-W025` che indica 3 rate, l'ultima di 402,1259. 424.002 allo 0,717% al mese
con rata posticipata di 20.900 richiedono 23 rate, l'ultima di 40,147121276861403264287323931,
senza segnalazioni in entrambi i regimi.

Misurato sui 520 finanziamenti con seme fisso di `python/tests/test_reference_loans.py` (seme
570283, 2026-12-30; capitali da 150 a circa $10^{9}$, tassi periodici da −5% a 30%, orizzonti
da 1 a 9999 periodi, rata posticipata e anticipata): la rata di `loans.instalment` fornita di
nuovo a questo metodo, nello stesso regime. I finanziamenti che `loans.instalment` o questo
metodo rifiutano non sono contati. Un numero diverso da $n$ o $n + 1$ si presenta solo con
`FM-W022` (per esempio una rata inferiore a un'unità dei suoi decimali con un tasso negativo):

| Regime | Finanziamenti | FM-W025 | FM-W022 | N0 = n | N0 = n + 1 | Altro, sempre con FM-W022 |
| --- | --- | --- | --- | --- | --- | --- |
| analytical | 448 | 180 | 12 | 256 | 180 | 12 |
| contractual, 2 decimali, half_even | 428 | 139 | 69 | 227 | 151 | 50 |

Per un tasso convertito, $u_{lo}$ e $u_{hi}$ limitano l'unico arrotondamento del tasso
periodico, che è un'espressione esatta del tasso fornito arrotondata una sola volta: mezza
unità della sua ultima cifra per una potenza intera o una divisione, correttamente arrotondate;
altrimenti, per una potenza o un esponenziale entro un'unità del tasso esatto, la distanza tra
due decimali vicini, un'unità della sua ultima cifra quando il tasso periodico è inferiore a 7
in valore assoluto, dieci unità sopra, con l'estremo inferiore mai sotto un limite inferiore
dimostrato e maggiore di zero del tasso lordo esatto, così che un tasso lordo di un'unità della
sua ultima cifra (−65 a capitalizzazione continua con rate annuali) conserva un intervallo (R36
punto 7).

Il tasso periodico si ricava come in [`loans.instalment`](loans-instalment.md): un tasso annuo
nominale con capitalizzazione e periodicità della rata, oppure un tasso periodico.

### Garanzie con un tasso negativo

Con un tasso periodico negativo il risultato è calcolato così come fornito, con l'avvertenza
`FM-W024`. Le garanzie, una per una:

- il numero delle rate è $N_0$, il primo $k$ il cui importo dovuto esatto non supera la rata:
  vale, perché il debito residuo è decrescente in $k$ per ogni $u > 0$, anche sotto 1;
- $n_{lo} \le N_0 \le n_{hi} + 1$: vale;
- la rata finale è l'importo dovuto esatto, al massimo pari alla rata e maggiore di zero: vale;
- $n^*$ entro un'unità della sua ultima cifra: vale (misurato con tassi fino a −2,99% per
  periodo, [Precisione](#precisione));
- una rata che non supera gli interessi del primo periodo è rifiutata con `FM-E021`: vale,
  qualunque sia il segno del tasso;
- l'andata e ritorno restituisce $n$ o $n + 1$: vale senza segnalazioni o con `FM-W025`; un
  numero diverso da $n$ o $n + 1$ si presenta solo con `FM-W022` (per esempio una rata
  inferiore a un'unità dei suoi decimali con un tasso negativo).

## Esempio

Un finanziamento di 3.000 al 2% trimestrale rimborsato con rate trimestrali di 800 richiede
quattro rate, l'ultima inferiore alle altre:

```python
from decimal import Decimal

import fairmark as fm

term = fm.loans.number_of_instalments(
    3000, 800, periodic_rate="0.02", timing="ordinary", regime="analytical"
)
assert term.number_of_instalments == 4
assert term.final_instalment == Decimal("750.01008")  # (((3000 x 1.02 - 800) x 1.02 - 800) x 1.02 - 800) x 1.02
assert abs(term.exact_number_of_periods - Decimal("3.936929191448856778307291")) < Decimal("1e-20")

# Rate mensili anticipate di 500, tasso annuo effettivo del 7%.
advance = fm.loans.number_of_instalments(
    15000, 500, rate="0.07", compounding="annual", payment_frequency="monthly", timing="due",
    regime="contractual", decimal_places=2, rounding_mode="half_up",
)
assert advance.number_of_instalments == 33

# La rata di 1000 al 10% su 3 periodi arrotondata al centesimo: 4 rate, l'ultima pari al
# residuo dell'arrotondamento, e il contratto di 3 rate nell'avviso FM-W025.
rounded = fm.loans.number_of_instalments(
    1000, "402.11", periodic_rate="0.1", timing="ordinary",
    regime="contractual", decimal_places=2, rounding_mode="half_up",
)
assert rounded.number_of_instalments == 4
assert rounded.final_instalment == Decimal("0.01749")
assert [w["code"] for w in rounded.warnings] == ["FM-W025"]
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `principal` | Capitale finanziato, in unità di valuta, maggiore di 0 | obbligatorio |
| `rate`, `compounding`, `payment_frequency` | Tasso annuo nominale con la sua capitalizzazione e il numero di rate all'anno (forma a); i valori sono quelli di [`loans.instalment`](loans-instalment.md), compresi `four_monthly` (3 all'anno) e `bimonthly` (6 all'anno) | una forma di tasso obbligatoria |
| `periodic_rate` | Tasso per periodo di pagamento, frazione decimale, maggiore di −1 (forma b) | una forma di tasso obbligatoria |
| `instalment` | Rata costante, in unità di valuta | obbligatorio |
| `timing` | `ordinary` (rata posticipata) o `due` (rata anticipata) | obbligatorio |
| `regime` | `contractual` (la rata è un importo arrotondato secondo `rounding`) o `analytical` (un importo del regime analitico); determina solo $e_A$ | obbligatorio, senza default |
| `rounding` | `decimal_places` (da 0 a 6) e `mode` (`half_up`, `half_even`) con cui la rata è stata arrotondata; la rata ha al massimo `decimal_places` decimali | obbligatorio in regime `contractual`, rifiutato in regime `analytical` |

Questa versione del metodo non accetta un balloon.

## Output

| Campo | Significato |
| --- | --- |
| `periodic_rate` | Tasso per periodo di pagamento utilizzato |
| `exact_number_of_periods` | $n^*$ |
| `number_of_instalments` | $N_0$, da 1 a 10000: la prima rata il cui importo dovuto esatto non supera la rata, $\lceil n^* \rceil$ confermato dalla ricorrenza |
| `final_instalment` | Importo dell'ultima rata, che porta il debito residuo a zero: l'importo dovuto esatto alla sua data di pagamento, al massimo pari alla rata e maggiore di zero, arrotondato una sola volta a un decimale (non ai decimali del regime); 0 solo sotto la precisione di un decimale, con il suo passaggio |
| `regime` | Il regime utilizzato |
| `scale` | I decimali del piano a cui questo numero di rate appartiene: `rounding.decimal_places`, oppure la scala analitica; la rata finale è esatta, arrotondata una sola volta a un decimale |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Forma del tasso | (a) tasso annuo con capitalizzazione e periodicità della rata, oppure (b) tasso periodico | esattamente una, obbligatoria |
| Momento di pagamento | `ordinary`, `due` | nessuno: va scelto |
| Regime | `contractual` o `analytical`, con la sua scala e l'ordine di calcolo del piano a cui questo numero di rate appartiene | obbligatorio |
| Numero delle rate | $N_0$, la prima rata il cui importo dovuto, tenuto in modo esatto dal $b_1$ esatto, non supera $A$, mai reinterpretato; senza tolleranza; la ricerca parte da $\lceil n^* \rceil$ | fissa |
| Incertezza degli input | $e_A$, mezza unità dei decimali dichiarati ($10^{-d}/2$ o $10^{-s}/2$), mai dalle cifre della rata; $u_{lo}$ e $u_{hi}$ dagli arrotondamenti di un tasso convertito; $e_A$, $u_{lo}$ e $u_{hi}$ sono scritti esattamente nelle formule dei loro passaggi; i passaggi "Uncertainty of the instalment, e_A", "Lowest gross periodic rate, u_lo", "Highest gross periodic rate, u_hi", "Fast corner, n_lo" e "Slow corner, n_hi" li riportano | fissa, riportata |
| Lettura contrattuale | `FM-W025` quando $n_{lo} = n_{hi} = N_0 - 1$, ripetuto nelle convenzioni | un avviso |
| Rata finale | importo dovuto esatto alla sua data di pagamento, debito residuo esattamente zero, al massimo $A$; sotto la precisione di un decimale è 0 con un passaggio e una convenzione, e il numero delle rate non cambia (1000 al −5% rimborsati con rate di $10^{-28}$: 1334 rate) | fissa |
| Tasso zero | $n^* = P / A$, mostrato come passaggio separato | applicato quando $i = 0$ |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

In un contratto di finanziamento il numero delle rate, il loro importo e la loro periodicità
sono indicati dal contratto, come li riporta il Prospetto informativo europeo standardizzato del
credito immobiliare (direttiva 2014/17/UE, allegato II, parte B, sezioni 6 e 7). Questo metodo ricostruisce il numero delle rate da una rata, come
verifica dell'analista; non sostituisce il piano del contratto: lo danno l'avviso `FM-W025` e
[`loans.amortisation_schedule`](loans-amortisation-schedule.md).

## Avvertenze

| Codice | Quando |
| --- | --- |
| `FM-W022` | Il numero restituito è quello matematico, ma la dichiarazione non lo determina: l'intervallo contiene più di un numero intero, $n_{hi} > n_{lo}$ (1000 al −5% rimborsati con rate di $10^{-28}$, regime analitico: $n_{lo} = 1326$, $n_{hi} = 1346$), oppure il suo angolo lento non rimborsa il finanziamento o richiede più di 10000 rate (1000 allo 0,1% rimborsati con rate di 1,00005 dichiarate a 5 decimali). Indicazione per regime: in regime `contractual` il numero vale per la rata così come dichiarata, e nessun'altra dichiarazione restringe l'intervallo; in regime `analytical` una rata di al massimo 6 decimali che il contratto arrotonda si dichiara con `regime` `contractual` e i suoi `rounding.decimal_places` e `rounding.mode`, altrimenti il numero vale per la rata così come fornita |
| `FM-W024` | Il tasso periodico è inferiore a zero: gli interessi sono inferiori a zero, e un valore attuale a quel tasso pesa gli importi successivi più di quelli precedenti; il risultato è calcolato così come fornito |
| `FM-W025` | L'ultima rata è solo il residuo dell'arrotondamento dichiarato: con il conguaglio finale il contratto ha una rata in meno, la cui ultima rata è indicata nel messaggio; vedi `loans.amortisation_schedule` per il piano del contratto |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Capitale pari a 0 o negativo, più di 10000 rate necessarie ($N_0$ superiore a 10000; il messaggio indica la lettura contrattuale quando l'intervallo ne dà una), forma di tasso incompleta o doppia, un campo `balloon_amount`, `regime` mancante o sconosciuto, `rounding` mancante in regime `contractual` o fornito in regime `analytical`, una rata con più decimali di `rounding.decimal_places` (con più di 6 decimali la correzione suggerisce `regime` `analytical`), oppure un campo mancante o sconosciuto |
| `FM-E003` | `periodic_rate` è pari o inferiore a −100%, oppure `rate` è pari o inferiore a −100% per periodo di capitalizzazione ($r \le -m$, confrontato sul tasso così come fornito); il messaggio indica il campo, `/periodic_rate` o `/rate` |
| `FM-E021` | La rata è pari a 0 o negativa, oppure non supera $i\,b_1/(1 + i)$, la quota interessi del primo periodo, dove $b_1$ è il primo importo dovuto ($P(1 + i)$ con rata posticipata, tenuto in modo esatto, quindi l'importo è $i\,P$; $P$ con rata anticipata), qualunque sia il segno del tasso: gli importi dovuti non scendono mai. Il confronto è esatto. Il messaggio e la correzione riportano quell'importo, calcolato in modo esatto e arrotondato verso zero, quindi un'unità in più della sua ultima cifra è accettata |
| `FM-E008` | Con `reason` `range`: un tasso della forma (a) che non può essere convertito, su `/rate`, come in [`rates.convert`](rates-convert.md#errori); il primo importo dovuto con rata posticipata, $P(1 + i)$, o l'importo che la rata deve superare, $i\,b_1/(1 + i)$, oltre l'intervallo dei decimali, su `/principal`, con i campi del tasso e `/timing` in `pointers`. Un numero esatto di periodi oltre l'intervallo corrisponde al rifiuto di più di 10000 rate, `FM-E001` |

## Precisione

$n^*$ si calcola dalla quota esatta della rata che resta dopo gli interessi su $b_1$,
$n^* = -\ln\big((A(1 + i) - i\,b_1)/(A(1 + i))\big) / \ln(1 + i)$, che è la formula sopra con
$P' = b_1/(1 + i)$. La quota è un numero razionale tenuto in modo esatto: nessun quoziente è
arrotondato prima dei logaritmi. I due logaritmi e il loro quoziente sono calcolati a 256 bit
con un numero fisso di termini e arrotondati una sola volta, quindi $n^*$ è entro un'unità
della sua ultima cifra, per tassi piccoli, positivi o negativi, e a ogni distanza dalla rata
che non rimborsa mai il finanziamento
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). Il
suo passaggio scrive esattamente ciò che è calcolato. $b_1$ è tenuto in modo esatto: $P$ con
rata anticipata, $P(1 + i)$ con rata posticipata, che il suo passaggio mostra arrotondato una
sola volta (decisione del 2026-12-28; prima era arrotondato una volta prima della ricorrenza, il
che pesava in proporzione a $A/(A - i P)$ vicino al limite). Misure contro la formula chiusa a 80
cifre su 440 finanziamenti con seme fisso (seme 20261217: orizzonti fino a 9.000 periodi con $(1 +
i)^{n^*}$ da 1/100 a 100, tassi periodici da −2,99% a 2,99%, zero, e $\pm 10^{-9}$ e $\pm 10^{-11}$,
rata posticipata e anticipata): $n^*$ differisce al massimo di $5 \times 10^{-25}$, al massimo $6
\times 10^{-29}$ del suo valore. Per 829.357,22 allo 0,69% con rata anticipata di 5.683,35, dove $(1
+ i)^{n^*}$ è circa $1{,}9 \times 10^{7}$, è entro $10^{-25}$; per 150 al 2,563% con rata anticipata
di 3,748427795598802687128886636, che supera gli interessi di $4{,}7 \times 10^{-28}$, è
2538,7777103070489265102833354 e $N = 2539$ (la versione 3 e la prima forma della versione 4,
che arrotondavano prima il quoziente $P'/A$, differivano di $3{,}3 \times 10^{-19}$ nel primo
caso e mostravano 2547,6 nel secondo). `python/tests/test_reference_loans.py` e
`crates/fairmark-core/tests/mutants_loans.rs` verificano questi valori. La ricerca parte da
$\lceil n^* \rceil$ e la ricorrenza del debito residuo, che decide, può spostarla (l'ultima
cifra di $n^*$ accanto a un numero intero): il passaggio "Number of instalments" allora lo
dichiara, e dichiara quale segnalazione dà l'intervallo. Il numero delle rate e la rata finale
non dipendono da questa precisione: $N$ è confermato dalla ricorrenza del debito residuo, e ogni
importo dovuto della ricorrenza è il suo valore esatto a partire dal $b_1$ esatto, in forma
chiusa, quindi la rata finale è l'importo dovuto esatto arrotondato una sola volta (SPEC-0009
R34). Su 400 finanziamenti con seme fisso (seme 20261218: fino a 10.000 rate con $(1 + i)^N$ al
massimo 100, tassi periodici da −2,99% a 2,99%, zero, e $\pm 10^{-9}$ e $\pm 10^{-11}$, rata
posticipata e anticipata) è entro mezza unità della sua ultima cifra dalla ricorrenza a 50
cifre; per 100.000 a $-10^{-11}$ per periodo con rate anticipate su 10.000 rate è
`9.999999500050008328333749611`, dove la versione 3, che arrotondava ogni importo dovuto, dava
`9.999999500050008328335237976`. Lo stesso file di test verifica questi valori. I casi di
riferimento sono verificati a $10^{-20}$.

## Verificato con

- Casi di riferimento in `tests/golden/loans.number_of_instalments/`, dal riferimento a
  razionali esatti dell'emendamento B (`scripts/reference_loans.py`), compresa la rata
  dell'esempio svolto di ECMA-376 (11 rate, il contratto di 10 in `FM-W025`), le andate e
  ritorno di AC43 e AC44, la rata finale sotto la precisione di un decimale, e tassi negativi
  piccoli su 1200 e 10000 periodi.
- La funzione del numero di periodi di `numpy_financial` su finanziamenti casuali, per entrambi
  i momenti di pagamento.
