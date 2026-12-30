---
source: methods/loans-amortisation-schedule.md
source_hash: '695949223433'
---
# Piano di ammortamento (`loans.amortisation_schedule`)

Restituisce il piano di ammortamento di un finanziamento: per ogni periodo la rata, la quota
interessi, la quota capitale e il debito residuo, con i totali e il conguaglio finale
che porta il debito residuo esattamente a zero. Sono disponibili tre tipi di ammortamento, a
rate posticipate o anticipate, con un preammortamento iniziale facoltativo e un balloon
facoltativo, in uno di due regimi indicati per nome: `contractual`, il piano che il mutuatario
paga, oppure `analytical`, il piano di un modello. Si usa per inserire gli interessi di ogni anno
e il debito residuo in un business plan e nella posizione finanziaria netta, o per riconciliare
un piano con quello della banca.

Versione del metodo: 6. La versione 6 (SPEC-0009, emendamento B) richiede `regime` e, in regime
`contractual`, `rounding.applies_to`, senza valore predefinito; accetta `timing` `due` per i tre
tipi, con preammortamento e balloon ([rate anticipate](#rate-anticipate)); e restituisce `regime`
e `scale`. Un input della versione 5 con `rounding` dà gli stessi valori in regime `contractual`
con `applies_to` scritto esplicitamente (`constant_amount` dove la versione 5 applicava il suo
default); uno senza `rounding` è `analytical`: ogni importo a un'unica scala, ogni identità
esatta, il conguaglio finale multiplo dell'unità della scala e talvolta maggiore nei
finanziamenti lunghi; vedi [Regimi e modalità](#regimi-e-modalita) e la [guida alla
migrazione](../reference/migration.md#regimi-dei-finanziamenti-contrattuale-e-analitico). Un
tasso periodico negativo aggiunge l'avvertenza `FM-W024`. La versione 5 calcola ogni debito residuo come capitale meno le quote
capitale fin lì, i totali delle righe e il conguaglio finale con la regola dei totali, ciascuno in
modo esatto e arrotondato una sola volta. Rispetto alla versione 4 cambiano le ultime cifre dei
debiti residui; il conguaglio finale cambia nei finanziamenti lunghi a tassi elevati (150.000 al
5% per periodo su 1.200 periodi: circa −11, dove la versione 4 dava 397); le quote capitale
sommano al capitale entro il margine indicato in [Precisione](#precisione), non sempre
esattamente; e un piano al limite superiore dell'intervallo dei decimali che la versione 4
restituiva può essere `FM-E008`, perché un totale è una sola somma esatta (issue #561; vedi la
[guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 4 aggiunge `rounding.applies_to`: con `every_amount` anche la quota interessi di ogni
periodo è arrotondata, così un piano può essere confrontato al centesimo con uno che arrotonda ogni
importo ([sotto](#confronto-con-un-piano-arrotondato-al-centesimo)). Con l'arrotondamento, anche
senza `applies_to`, rifiuta una rata o una quota capitale arrotondata che non rimborsa capitale
prima dell'ultimo periodo (`FM-E023`), che la versione 3 restituiva come un piano rimborsato
dall'ultima rata, oppure come `FM-E008` quando il debito residuo cresceva oltre l'intervallo dei
decimali. Ogni altro input della versione 3 dà lo stesso `value`, salvo le ultime cifre di una rata
alla francese e delle righe che ne derivano, ora calcolata in modo esatto (vedi la modifica numerica
della versione 4); quando `rounding` è fornito senza `applies_to`, `meta.defaults_applied` riporta
il default `constant_amount`, che entra anche in `meta.input_hash`
([migrazione](../reference/migration.md#loansamortisation_schedule-versione-4)).

La versione 3 recepisce la rata di [`loans.instalment`](loans-instalment.md)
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
| `bullet` | solo gli interessi: l'intero capitale si rimborsa a $t = n$, con l'ultima rata posticipata, nella riga di scadenza con rate anticipate | bullet (rimborso integrale del capitale con l'ultima rata) |

## Regimi e modalità

I regimi sono definiti nella pagina di [`loans.instalment`](loans-instalment.md#regimi), con la
scala del regime analitico. In un piano:

| Regime e modalità | Che cosa è arrotondato | Chiusura |
| --- | --- | --- |
| `contractual`, `applies_to` `every_amount` | l'importo costante e gli interessi di ogni periodo, ciascuno una sola volta dal suo valore esatto, a `decimal_places` | esattamente zero: ogni importo multiplo di $10^{-d}$, ogni identità di riga e la somma delle quote capitale esatte |
| `contractual`, `applies_to` `constant_amount` | solo la rata (`french`) o la quota capitale (`fixed_amortisation_schedule`); gli interessi non sono arrotondati | non esattamente zero: il debito residuo finale mostrato è 0 per costruzione, ma le identità e la somma delle quote capitale valgono entro $10^{-26}$ del capitale; `scale` è null; questa modalità riproduce le tabelle dei libri di testo |
| `analytical` | ogni importo una sola volta alla scala $s$, `half_even`, con lo stesso percorso di calcolo di `every_amount` | esattamente zero, come `every_amount`, a $10^{-s}$ |

`constant_amount` non chiude esattamente a zero; `every_amount` sì. In regime `analytical` una
quota capitale esattamente pari a zero, che si presenta solo quando il suo valore esatto è
inferiore a un'unità della scala (1000 all'1% su 10.000 periodi: la rata costante supera 10 di
circa $6 	imes 10^{-43}$), è restituita, e una convenzione indica il primo di questi periodi e
il loro numero; una quota inferiore a zero è rifiutata con `FM-E023` su
`/number_of_instalments`. Le convenzioni indicano il regime, la scala e la sua derivazione,
l'ordine di calcolo e il residuo della chiusura, la somma delle quote capitale meno il capitale,
che è 0 salvo con `constant_amount`.

## Rate anticipate

Con `timing` `due`, la rata $k$ si paga all'inizio del periodo $k$, al tempo $k - 1$, come in
[`loans.instalment`](loans-instalment.md) e
[`loans.number_of_instalments`](loans-number-of-instalments.md). Le righe seguono una
convenzione di Fairmark, derivata dall'equivalenza finanziaria descritta sotto:

- una rata di ammortamento porta gli interessi maturati dal pagamento precedente, quindi la
  prima, al tempo $g$ (tempo 0 senza preammortamento), non ne porta ed è solo capitale; la rata
  ordinaria di `french` è la rata costante anticipata su $m = n - g$ periodi,
  $A = (P - B\,v^m)/\ddot a_m$, $v = 1/(1 + i)$;
- una riga di soli interessi (un periodo di preammortamento, ogni periodo di `bullet`) paga gli
  interessi del suo periodo all'inizio, come interessi anticipati $w\,D$, con $w = i/(1 + i)$ il
  tasso di sconto del periodo, arrotondati una sola volta alla griglia del regime; la prima riga
  di ammortamento che segue non porta allora interessi, poiché gli interessi di quel periodo sono
  stati pagati in anticipo;
- quanto resta dopo l'ultima rata, al tempo $n - 1$, si rimborsa alla scadenza, $t = n$, in una
  riga di scadenza, `period` $n + 1$: per `bullet` il capitale, senza interessi; per un balloon
  $B$ il pagamento $B$, la cui quota capitale è il debito residuo $B\,v$ nel piano esatto e i cui
  interessi sono $i\,B\,v$, non $B$ e 0. La quota capitale costante di
  `fixed_amortisation_schedule` è $(P - B\,v)/(n - g)$ con rate anticipate;
- `final_adjustment` è l'ultima rata meno il suo importo ordinario; per la riga di scadenza, la
  sua rata meno $B$ (meno $P$ per `bullet`).

Ogni piano, con entrambi i momenti di pagamento, soddisfa l'equivalenza finanziaria: il valore
attuale al tasso del contratto dei pagamenti del piano esatto è pari al capitale, e il piano
restituito differisce dal capitale esattamente per l'arrotondamento netto attualizzato degli
interessi, $\sum_j v^{t_j} \varepsilon_j$ (SPEC-0009 R48). 1000 al 10% su 3 periodi con rate
anticipate e un periodo di preammortamento: righe di 1000/11 al tempo 0, 11000/21 ai tempi 1 e
2, valore attuale 1000; arrotondate al centesimo, 90,91, 523,81 e 523,81, il cui valore attuale
supera 1000 di $1/1100 + 0{,}001/1{,}21$. Nei libri di testo si trovano altre due letture:
l'ammortamento tedesco, con interessi anticipati in ogni riga (Palestini, sezioni 4.3 e 4.5.1),
e il riscatto del leasing alla fine dell'ultimo periodo, un periodo dopo l'ultimo canone
anticipato (Pratelli, lezione 12); Fairmark non implementa per intero né l'una né l'altra e
indica la propria nelle convenzioni.

## Formula

Con il tasso periodico $i$, $n$ rate (l'intera durata), $g$ periodi iniziali di soli interessi
(preammortamento) e un balloon $B$ rimborsato a $t = n$ (con l'ultima rata posticipata, nella
riga di scadenza con rate anticipate), ogni periodo $k$ parte dal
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
`final_adjustment` (conguaglio finale): assorbe l'arrotondamento accumulato, un multiplo intero
dell'unità della griglia in regime `analytical` e con `every_amount`.

**Arrotondamento dell'importo costante.** In entrambi i regimi l'importo che il tipo mantiene
costante è arrotondato una sola volta, così che il tipo conservi il suo significato: la rata di
un piano alla francese, la quota capitale di un piano all'italiana. L'importo arrotondato è il
suo valore esatto arrotondato una sola volta alla griglia del regime (i decimali di `rounding`
in regime `contractual`, la scala $s$ in regime `analytical`): la rata razionale esatta di
[`loans.instalment`](loans-instalment.md) sugli $n - g$ periodi di ammortamento (divisa per
$1 + i$ con rate anticipate), oppure $(P - B) / (n - g)$ per la quota capitale
($(P - B\,v) / (n - g)$ con rate anticipate); mai un decimale a 28 cifre arrotondato una seconda
volta. In regime `contractual` con `applies_to` pari a `constant_amount` le quote interessi non
sono arrotondate e un piano bullet, che non ha importi costanti oltre ai propri interessi, non
è modificato dall'arrotondamento.

Con `applies_to` pari a `every_amount` è arrotondata anche la quota interessi di ogni periodo,
con gli stessi decimali $d$ e la stessa modalità, e gli importi che ne derivano cambiano di
conseguenza:

$$
I_k = \operatorname{round}_d\left(i\,D_{k-1}\right)
$$

Ogni quota interessi è arrotondata una sola volta, dal prodotto esatto del debito residuo
iniziale e del tasso periodico: un valore esattamente a metà tra due multipli di $10^{-d}$ è
deciso dalla modalità, mai dalla precisione dell'aritmetica. Il tasso periodico è quello fornito
(forma b); nella forma (a), quando la capitalizzazione coincide con la periodicità della rata, il
quoziente esatto del tasso annuo e del numero di rate all'anno (0,05 / 12, che non ha uno
sviluppo decimale finito); altrimenti il tasso periodico così come il motore lo conserva, un
decimale correttamente arrotondato. Il capitale e il balloon devono avere al massimo $d$
decimali, così ogni importo di ogni riga e ogni totale è un multiplo intero di $10^{-d}$, e le
identità di riga e la somma delle quote capitale valgono esattamente. L'ultima rata assorbe il
residuo di tutti gli arrotondamenti, riportato in `final_adjustment`. Nei piani all'italiana e
bullet il debito residuo non dipende dagli interessi, quindi quote capitale, debiti residui e
`final_adjustment` sono gli stessi con entrambi i valori.

**Arrotondamento troppo grossolano per il finanziamento.** In regime `contractual`, ogni quota
capitale dopo il preammortamento e prima dell'ultimo periodo deve essere positiva: una rata
arrotondata che non supera gli interessi di un periodo, o una quota capitale arrotondata pari a
zero, lascerebbe l'intero capitale all'ultima rata. Un piano di questo tipo è rifiutato con
`FM-E023`, che indica il primo di questi periodi e i suoi importi; arrotondare a più decimali o
usare meno rate. In regime `analytical` è rifiutata solo una quota capitale inferiore a zero
([Regimi e modalità](#regimi-e-modalita)).

Con rate posticipate, la rata $k$ si paga alla fine del periodo $k$ (tempo $k$); le rate
anticipate sono descritte in [Rate anticipate](#rate-anticipate).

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
    amortisation_type="french", timing="ordinary", regime="contractual",
    decimal_places=2, rounding_mode="half_up", rounding_applies_to="constant_amount",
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
    amortisation_type="fixed_amortisation_schedule", timing="ordinary", regime="analytical",
)
assert [row["principal_portion"] for row in fixed.rows] == [Decimal(15000)] * 8
assert fixed.totals["interest"] == Decimal(8100)

# Due mesi di preammortamento, poi un piano alla francese con un balloon del 20% del capitale.
grace = fm.loans.amortisation_schedule(
    100000, 60, rate="0.048", compounding="monthly", payment_frequency="monthly",
    amortisation_type="french", timing="ordinary", principal_grace_periods=2,
    balloon_amount=20000, regime="analytical",
)
assert grace.rows[0]["instalment"] == Decimal(400)
assert grace.rows[-1]["balloon_amount"] == Decimal(20000)
assert grace.value["scale"] == 21
assert sum(row["principal_portion"] for row in grace.rows) == Decimal(100000)  # exact

# Un finanziamento bullet con rate anticipate: gli interessi di ogni periodo pagati all'inizio,
# w x 1000 con w = 0.1 / 1.1, e il capitale alla scadenza in una quarta riga al tempo 3.
bullet = fm.loans.amortisation_schedule(
    1000, 3, periodic_rate="0.1", amortisation_type="bullet", timing="due",
    regime="contractual", decimal_places=2, rounding_mode="half_up",
    rounding_applies_to="every_amount",
)
assert [(r["time"], r["instalment"]) for r in bullet.rows] == [
    (0, Decimal("90.91")), (1, Decimal("90.91")), (2, Decimal("90.91")), (3, Decimal("1000")),
]
```

### Confronto con un piano arrotondato al centesimo

Lo stesso finanziamento con ogni importo arrotondato al centesimo: gli interessi di ogni periodo
sono arrotondati, e i debiti residui e l'ultima rata ne derivano. Scegliere il valore di
`applies_to` che corrisponde al piano in esame: confrontare gli interessi dei primi periodi e
l'ultima rata.

```python
from decimal import Decimal

import fairmark as fm

loan = fm.loans.amortisation_schedule(
    50000, 6, rate="0.05", compounding="quarterly", payment_frequency="semi_annual",
    amortisation_type="french", timing="ordinary", regime="contractual",
    decimal_places=2, rounding_mode="half_up", rounding_applies_to="every_amount",
)
assert [row["interest_portion"] for row in loan.rows] == [
    Decimal("1257.81"), Decimal("1060.98"), Decimal("859.19"),
    Decimal("652.33"), Decimal("440.27"), Decimal("222.87"),
]
assert loan.rows[2]["outstanding_balance"] == Decimal("25931.26")
assert loan.rows[-1]["instalment"] == Decimal("9082.25")
assert loan.final_adjustment == Decimal("0.01")
assert loan.totals["interest"] == Decimal("4493.45")
```

Con `constant_amount`, il debito residuo dopo il periodo 3 è circa 25.931,2662 e
l'ultima rata circa 9.082,2571: i debiti residui differiscono di meno di un centesimo in ogni
periodo e l'ultima rata di circa 0,0071.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `principal` | Capitale finanziato, in unità di valuta, maggiore di 0 | obbligatorio |
| `rate`, `compounding`, `payment_frequency` | Tasso annuo nominale con la sua capitalizzazione e il numero di rate all'anno (forma a); i valori sono quelli di [`loans.instalment`](loans-instalment.md), compresi `four_monthly` (3 all'anno) e `bimonthly` (6 all'anno) | una forma di tasso obbligatoria |
| `periodic_rate` | Tasso per periodo di pagamento, frazione decimale, maggiore di −1 (forma b) | una forma di tasso obbligatoria |
| `number_of_instalments` | Intera durata, preammortamento compreso, da 1 a 10000 | obbligatorio |
| `timing` | `ordinary` (rata posticipata, rata $k$ al tempo $k$) o `due` (rata anticipata, rata $k$ al tempo $k - 1$; [rate anticipate](#rate-anticipate)) | obbligatorio |
| `amortisation_type` | `french`, `fixed_amortisation_schedule` o `bullet` | obbligatorio |
| `principal_grace_periods` | Periodi iniziali di soli interessi, inferiori a `number_of_instalments`; non con `bullet` | `0` |
| `balloon_amount` | Capitale rimborsato a $t = n$, con l'ultima rata posticipata, in una riga di scadenza con rate anticipate, $0 \le B < P$; non con `bullet` | `0` |
| `regime` | `contractual` o `analytical` ([Regimi e modalità](#regimi-e-modalita)) | obbligatorio, senza default |
| `rounding` | `decimal_places` (da 0 a 6), `mode` (`half_up` o `half_even`) e `applies_to` (`constant_amount` o `every_amount`), tutti obbligatori | obbligatorio in regime `contractual`, rifiutato in regime `analytical` |

Le forme del tasso sono descritte in [`loans.instalment`](loans-instalment.md).

## Output

| Campo | Significato |
| --- | --- |
| `periodic_rate` | Tasso per periodo di pagamento utilizzato |
| `rows` | Una riga per pagamento: `period` (da 1 a $n$, oppure $n + 1$ per la riga di scadenza con rate anticipate), `time` ($k$ con rate posticipate, $k - 1$ con rate anticipate, $n$ per la riga di scadenza), `instalment`, `interest_portion`, `principal_portion`, `outstanding_balance` e, nell'ultima riga, `balloon_amount` |
| `totals` | `instalments`, `interest` e `principal` (esatti in regime `analytical` e con `every_amount`; entro $10^{-26}$ del capitale con `constant_amount`: vedi [Precisione](#precisione)) |
| `final_adjustment` | Ultima rata meno il balloon meno la rata ordinaria dell'ultimo periodo (per la riga di scadenza: la sua rata meno $B$, oppure meno $P$ per `bullet`) |
| `regime` | Il regime utilizzato |
| `scale` | I decimali di ogni importo ($d$ con `every_amount`, $s$ in regime `analytical`); null con `constant_amount` |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Forma del tasso | (a) tasso annuo con capitalizzazione e periodicità della rata, oppure (b) tasso periodico | esattamente una, obbligatoria |
| Momento di pagamento | rata posticipata: rata $k$ al tempo $k$; rata anticipata: al tempo $k - 1$, con interessi anticipati nelle righe di soli interessi e una riga di scadenza a $t = n$ (una convenzione di Fairmark) | obbligatorio |
| Tipo di ammortamento | `french`, `fixed_amortisation_schedule`, `bullet` | obbligatorio |
| Preammortamento | da 0 a $n - 1$ periodi di soli interessi | 0, riportato come default |
| Balloon | $0 \le B < P$, rimborsato a $t = n$: con l'ultima rata posticipata, nella riga di scadenza con rate anticipate | 0, riportato come default |
| Regime | `contractual` (da 0 a 6 decimali con `half_up` o `half_even`) o `analytical` (la scala $s$, `half_even`), con la scala e la sua derivazione | obbligatorio |
| Arrotondamento applicato a | in regime `contractual`: `constant_amount` (solo la rata di `french` o la quota capitale di `fixed_amortisation_schedule`) o `every_amount` (anche la quota interessi di ogni periodo; l'ultima rata assorbe il residuo) | obbligatorio, senza default |
| Ordine di calcolo | prima gli interessi di ogni periodo sul debito residuo iniziale, arrotondati una sola volta; la quota capitale per differenza; il debito residuo finale per differenza; l'ultima quota capitale rimborsa il debito residuo iniziale | fissa, riportata |
| Residuo della chiusura | la somma delle quote capitale meno il capitale: 0, salvo con `constant_amount` | riportato |
| Interessi di un periodo | tasso periodico × debito residuo iniziale (regime di interesse composto); non arrotondati con `constant_amount`, oppure arrotondati una sola volta dal prodotto esatto con `every_amount` e in regime `analytical` (il quoziente esatto $r / m$ nella forma (a) quando la capitalizzazione coincide con la periodicità della rata) | fissa, riportata |
| Conguaglio finale | ultima quota capitale = debito residuo iniziale dell'ultimo periodo | sempre applicata, riportata |
| Aritmetica | la rata costante di `french` è un unico razionale esatto arrotondato una sola volta; con un tasso diverso da zero il fattore di rendita e il valore attuale del balloon mostrati (e nella forma (a) la conversione del tasso) sono ciascuno calcolati in modo esatto e arrotondati una sola volta a un decimale, con le metà alla cifra pari | fissa, riportata |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

La tracciabilità del calcolo (audit trail) ha un numero fisso di passaggi qualunque sia la
durata: il tasso periodico, l'importo ordinario e il suo arrotondamento, la ricorrenza
enunciata una volta, il primo periodo (e il primo periodo dopo il preammortamento) con i numeri
sostituiti, l'ultimo periodo con il conguaglio finale, e i totali. Con `every_amount` i primi
periodi mostrano gli interessi prima e dopo l'arrotondamento, e un ultimo passaggio riporta
l'arrotondamento netto degli interessi, $\sum_k (I_k - i\,D_{k-1})$: di quanto gli interessi
arrotondati differiscono da quelli non arrotondati sugli stessi debiti residui. Le righe
riportano i numeri di ogni periodo.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Capitale pari a 0 o negativo, `number_of_instalments` pari a 0 o superiore a 10000, forma di tasso incompleta o doppia, `regime` mancante o sconosciuto, `rounding` mancante in regime `contractual` o fornito in regime `analytical`, `rounding.applies_to` mancante in regime `contractual` (la correzione indica entrambe le modalità), arrotondamento senza modalità o con più di 6 decimali, un campo mancante o sconosciuto, oppure, con `every_amount`, un capitale o un balloon con più decimali di `decimal_places` (sull'importo, con `/rounding/decimal_places` in `pointers`) |
| `FM-E003` | `periodic_rate` è pari o inferiore a −100%, oppure `rate` è pari o inferiore a −100% per periodo di capitalizzazione ($r \le -m$, confrontato sul tasso così come fornito); il messaggio indica il campo, `/periodic_rate` o `/rate` |
| `FM-E020` | Il balloon è negativo, non inferiore al capitale, oppure indicato con `bullet` |
| `FM-E022` | Il preammortamento non è inferiore al numero delle rate, oppure è indicato con `bullet`; fuori intervallo, `expected` e `fix` indicano i periodi di preammortamento accettati, un numero intero da 0 a n − 1, e un numero intero negativo o troppo grande è rifiutato con lo stesso intervallo |
| `FM-E023` | Il debito residuo diventerebbe negativo prima dell'ultima riga, l'ultima quota capitale sarebbe negativa o l'ultima rata pari a zero o negativa, oppure una quota capitale di una riga di ammortamento prima dell'ultima sarebbe pari a zero o negativa in regime `contractual` (inferiore a zero in regime `analytical`): arrotondamento troppo grossolano per il finanziamento. In regime `contractual` su `/rounding/decimal_places` con `/number_of_instalments` in `pointers`, con il messaggio che indica il periodo e i suoi importi: arrotondare a più decimali, oppure usare meno rate. In regime `analytical`, la cui scala è derivata, su `/number_of_instalments` con `/regime` in `pointers`: usare meno rate. Le righe di preammortamento con un tasso periodico pari a zero, il cui pagamento è 0, sono mantenute e indicate da una convenzione |
| `FM-W024` (avvertenza) | Il tasso periodico è inferiore a zero: gli interessi sono inferiori a zero e una quota capitale supera la sua rata ovunque si trovi; la chiusura a zero, le identità di riga e la somma delle quote capitale valgono con ogni tasso |
| `FM-E008` | Con `reason` `range`, un campo da modificare e un `fix` che indica ogni campo. Un piano alla francese la cui rata costante non può essere rappresentata, perché il tasso periodico è così vicino a −100% che il fattore di rendita supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (per esempio un tasso continuo di −65 nella forma (a)), o il cui balloon ha un valore attuale oltre l'intervallo: sul campo del tasso fornito (`/rate` o `/periodic_rate`), con `/compounding` e `/payment_frequency` nella forma (a), `/number_of_instalments` e, per il balloon, `/balloon_amount` in `pointers`, come in [`loans.instalment`](loans-instalment.md#errori). Un tasso della forma (a) che non può essere convertito, come in [`rates.convert`](rates-convert.md#errori). Una rata, una riga o un totale oltre l'intervallo: su `/principal`, con i campi del tasso, `/number_of_instalments` e `/balloon_amount` quando forniti; con `rounding`, quando lo stesso piano nel regime analitico rientra nell'intervallo, su `/rounding`, perché un importo arrotondato sposta il debito residuo del suo errore di arrotondamento, capitalizzato a ogni periodo. La rata non è mai restituita pari a 0. Con `every_amount`, un importo che un decimale non può contenere esattamente con `decimal_places` decimali (vedi [Precisione](#precisione)): su `/principal`, con `/rounding/decimal_places` e `/number_of_instalments` in `pointers` |

## Precisione

La rata costante di un piano alla francese è quella di `loans.instalment`: un unico razionale
esatto, arrotondato una sola volta
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
È calcolata a una larghezza fissa di 256 bit con un limite dimostrato del suo errore, e in modo
esatto solo quando quel limite non può decidere l'arrotondamento (ADR 0019): il risultato è in
ogni caso quello esatto. Misurato con una build di release su 150.000 a un tasso periodico di 28
decimali, una valutazione compreso l'avvio del processo: circa 4 ms a 360, 1.000 e 10.000
periodi per `loans.instalment` (come prima della versione 4; circa 0,9 s a 10.000 periodi con il
solo calcolo esatto), e 8 ms, 11 ms e 71 ms per un piano alla francese nella versione 5, che
tiene anche in modo esatto la somma delle quote capitale (misurato il 2026-12-27; 7 ms, 10 ms e
80 ms nella versione 4 e 8 ms, 13 ms e 98 ms nella versione 3, ciascuno sulla macchina della
propria misura). Il costo vale per ogni valutazione, quindi si moltiplica per le valutazioni
di `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` e `analysis.tornado`.

Ogni periodo usa una moltiplicazione e due sottrazioni, ciascuna arrotondata al massimo una
volta: la rata è la quota interessi più la quota capitale, e ogni debito residuo finale è il
capitale meno le quote capitale fin lì, P − (quota_1 + … + quota_k), tenuto in modo esatto e
arrotondato una sola volta (SPEC-0009 R35). Ogni riga è esatta entro $10^{-26}$ del capitale: rata
= quota interessi + quota capitale e debito residuo finale = debito residuo iniziale − quota
capitale. Le quote capitale sommano al capitale salvo l'unico arrotondamento dell'ultimo debito
residuo iniziale, che l'ultima quota capitale rimborsa: su 512 piani con seme fisso (i tre tipi,
preammortamento, balloon e arrotondamento, fino a 120 periodi) la somma esatta delle quote capitale
riportate differisce dal capitale in 118 casi, al massimo di $2{,}2 \times 10^{-27}$ del capitale
(verificato da `crates/fairmark-core/tests/properties.rs`; la versione 4, che arrotondava ogni
debito residuo dal precedente, differiva in 246); per 150.000 allo 0,5% su 360 periodi è esatta.
`totals.principal` è la somma esatta delle righe arrotondata una sola volta. Il debito residuo
finale dell'ultima riga è sempre esattamente zero, per costruzione: l'ultimo periodo rimborsa il
debito residuo iniziale. Questi valori descrivono `constant_amount`; in regime `analytical` e con
`every_amount` ogni importo è un multiplo intero dell'unità della griglia e ogni identità è
esatta: sui 512 piani con seme fisso, quelli analitici chiudono esattamente, e i 27 le cui quote
capitale differiscono dal capitale sono tutti con `constant_amount` (118 nella versione 5, quando
i piani senza arrotondamento erano calcolati a 28 cifre significative).

In regime `analytical` la rata è arrotondata una sola volta alla scala, e l'ultimo periodo paga
il debito residuo effettivamente rimasto: il conguaglio finale è un multiplo di $u = 10^{-s}$ e
al massimo $u \sum_{m=0}^{n-g-1} (1 + i)^m$ (più un'unità) con un tasso pari a zero o superiore.
Misurato su un capitale di 150.000 (`schedule_exact` di `scripts/reference_loans.py`, uguale al
motore): $1{,}77 \times 10^{-18}$ su 360 periodi mensili allo 0,5% ($s = 20$); $7{,}7 \times
10^{-12}$ su 10000 periodi allo 0,1% ($s = 18$); $2{,}6 \times 10^{-11}$ al 25% su 100 periodi;
$-5{,}1 \times 10^{-9}$ all'1,9% su 1200 periodi e $-3{,}8 \times 10^{-10}$ al 5% su 470 periodi.
La versione 5, a 28 cifre significative, dava $2{,}8 \times 10^{-23}$, $5{,}4 \times 10^{-20}$,
$6{,}8 \times 10^{-15}$ e meno di $10^{-18}$ del capitale per gli ultimi due: il regime analitico
rende esatta ogni identità al prezzo di un conguaglio finale maggiore nei finanziamenti lunghi.
Al 5% su 1200 periodi la rata costante esatta supera 7.500 di meno di un'unità della scala,
quindi ogni quota capitale prima dell'ultima è 0 e l'ultima riga rimborsa 150.000, indicata da
una convenzione (versione 5: circa −11). Su una griglia di finanziamenti lunghi il conguaglio più
grande misurato è di 1.832.767.669 unità della scala, entro il limite
(`crates/fairmark-core/tests/loans_regimes.rs`). In pratica: un finanziamento trentennale a rate
mensili al 15% annuo ha $(1 + i)^n$ pari a circa 88, ben dentro l'intervallo.

Il valore attuale delle rate al tasso periodico, ricalcolato a 80 cifre dalle righe restituite, è
stato misurato rispetto al capitale su 200 piani con seme fisso senza arrotondamento, ora
analitici (seme 20261219: i tre tipi, preammortamento e balloon, da 1 a 3.000 periodi, tassi
periodici da −4,99% a 4,99% e di ±$10^{-9}$ fino a ±$10^{-7}$). Differisce dal capitale per
l'arrotondamento netto attualizzato degli interessi (R48): con un tasso pari a zero o superiore
entro $4 \times 10^{-23}$ del capitale; con un tasso negativo, dove ogni fattore di sconto
$(1 + i)^{-k}$ è maggiore di 1 e amplifica gli arrotondamenti, entro $7 \times 10^{-15}$ finché
$(1 + i)^{-n} \le 10^{10}$, e senza un limite utile oltre: un ammortamento all'italiana di 150.000
a $-4{,}83\%$ su 2.017 periodi, dove $(1 + i)^{-n}$ è circa $2{,}3 \times 10^{43}$, dà circa
$3{,}1 \times 10^{18}$ volte il capitale (versione 5: $9{,}3 \times 10^{10}$, versione 4:
$1{,}3 \times 10^{13}$). Quattro dei 200 piani, con tassi negativi, sono rifiutati. Le garanzie con
un tasso negativo, una per una: la chiusura esattamente a zero, le identità di riga e la somma
delle quote capitale valgono (in regime `analytical` e con `every_amount`); rate uguali dopo il
preammortamento valgono; una quota capitale inferiore alla sua rata non vale dove gli interessi
sono inferiori a zero; un valore attuale pari al capitale entro un limite piccolo non vale oltre
$(1 + i)^{-n} = 10^{10}$. `python/tests/test_reference_loans.py` verifica questi limiti e questo
esempio, il caso a 360 periodi e i conguagli finali indicati sopra. I casi di riferimento sono verificati a
$10^{-20}$, oppure esattamente quando tutti i valori sono decimali finiti.

Con `every_amount` non c'è errore aritmetico da limitare: ogni quota interessi è arrotondata una
sola volta dal suo valore esatto, e ogni altro importo è una somma o una differenza di multipli
interi di $10^{-d}$, calcolata esattamente in unità di $10^{-d}$. Un decimale contiene un importo
di questo tipo finché il suo valore per $10^d$ è al massimo
circa $7{,}9 \times 10^{28}$: circa $7{,}9 \times 10^{22}$ con $d = 6$, $7{,}9 \times 10^{26}$ con
$d = 2$. Un totale può superare il limite prima del capitale. Oltre il limite il piano è
rifiutato con `FM-E008` su `/principal`, con `/rounding/decimal_places` e
`/number_of_instalments` in `pointers`, mai arrotondato. Il conguaglio finale differisce allora
da quella di `constant_amount` al massimo di $\frac{1}{2}10^{-d}\sum_{m=0}^{n-g-1}(1+i)^m$ per
un piano alla francese con un tasso pari a zero o superiore (ogni arrotondamento sposta il debito
residuo al massimo di mezza unità, capitalizzata fino all'ultimo periodo), e per niente negli
altri due tipi. Le quote interessi dei due valori differiscono al massimo di
$\frac{1}{2}10^{-d}$ in un periodo quando il tasso è fornito per periodo; con il quoziente
esatto $r / m$, al massimo di $\frac{1}{2}10^{-d} + 5 \times 10^{-29} D_{k-1}$ più mezza unità
dell'ultima cifra degli interessi di `constant_amount`, che usa il tasso periodico così come è
conservato.

## Verificato con

- Casi di riferimento dell'emendamento B (SPEC-0009 da AC33 a AC47), tolleranza 0, dal
  riferimento a razionali esatti `scripts/reference_loans.py` e dalle derivazioni a mano della
  specifica, ciascuno verificato con il suo valore attuale: piani alla francese analitici e
  contrattuali con rate posticipate e anticipate, al −10%, con preammortamento, bullet con rate
  anticipate e la sua riga di scadenza, e il balloon a $t = n$.
- Due esempi svolti da libri di testo, entro mezzo centesimo: Valerie Watts, *Business and
  Financial Mathematics* (Fanshawe College Pressbooks), sezione 6.1, il finanziamento alle
  imprese di 50.000; Jean-Paul Olivier, *Business Math: A Step-by-Step Handbook* (Lyryx
  Learning, 2018 Revision A), Example 13.3A.
- Casi di riferimento in `tests/golden/loans.amortisation_schedule/`: gli esempi svolti di
  ECMA-376 della quota capitale e un riferimento indipendente a 50 cifre
  (`scripts/reference_loans.py`), confrontato anche riga per riga su finanziamenti casuali dei
  tre tipi.
- Con `every_amount`: il finanziamento di Watts ricalcolato al centesimo, un mutuo mensile
  sintetico di 144 righe impostato come il piano di ammortamento del Prospetto informativo
  europeo standardizzato (dichiarato sintetico nel suo caso di riferimento) e i casi di parità
  di entrambe le modalità, rispetto a un riferimento esatto in numeri razionali
  (`scripts/reference_loans.py`, `fractions.Fraction`), confrontato anche su finanziamenti
  casuali. Nessun piano bancario pubblicato è stato ancora verificato con questa opzione.
- Le funzioni della quota interessi e della quota capitale di `numpy_financial` per piani alla
  francese senza arrotondamento.
