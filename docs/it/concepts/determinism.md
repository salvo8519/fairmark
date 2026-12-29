---
source: concepts/determinism.md
source_hash: 5d37a2f4bb71
---
# Il contratto di determinismo

Fairmark garantisce che lo stesso input produca lo stesso output, fino all'ultima cifra, su
ogni piattaforma e versione di Python supportate, per una data versione del motore e del
metodo. Questo documento è il contratto; la CI lo verifica a ogni commit.

## Regole

1. **Aritmetica decimale, un solo arrotondamento.** Ogni valore che entra in un calcolo o ne
   esce è un decimale di `rust_decimal` (mantissa a 96 bit, 28–29 cifre significative, al
   massimo 28 cifre decimali). All'interno dei tre blocchi di calcolo condivisi (building
   block), la funzione del valore attuale, le potenze dei tassi e la frazione esatta (ADR
   0019), il motore calcola con interi
   esatti più ampi di un decimale e arrotonda il risultato una sola volta (vedi la
   [precisione](#precisione-dei-valori-calcolati)). Nessun `f32`/`f64` compare in un percorso
   di calcolo.
2. **Lettura esatta.** I numeri JSON sono convertiti direttamente in decimali
   (`arbitrary_precision`), mai tramite la virgola mobile binaria. Gli output serializzano i
   decimali come stringhe, così nessun consumatore (JavaScript, fogli di calcolo) perde
   precisione senza accorgersene, ciascuno in un solo
   [testo canonico](audit-trail.md#un-solo-testo-per-un-decimale): numeri uguali hanno testi
   uguali. Un valore con più cifre di quante un decimale ne contenga
   (più di 28 cifre decimali) è arrotondato alla lettura (le metà si arrotondano allontanandosi dallo zero), e il risultato
   lo dichiara con l'avvertenza `FM-W001` in `diagnostics.warnings`, al pointer del campo, con il
   valore dato e il valore usato (vedi i [codici delle avvertenze](../reference/warnings.md) e il
   riferimento degli errori, grammatica dei numeri).
3. **Un'unica implementazione di ogni potenza.** Potenze intere, radici quadrate, potenze
   frazionarie, esponenziali e logaritmi sono calcolati in un solo punto, con operazioni su
   interi di ampiezza fissa e un numero fisso di termini. La stessa grandezza ha lo stesso
   valore in ogni metodo che la usa, su ogni piattaforma, e l'aggiornamento di una libreria non
   può spostare un'ultima cifra.
4. **Algoritmi iterativi riproducibili.** I metodi iterativi (TIR, XIRR) usano algoritmo,
   punto di partenza, tolleranza e numero massimo di iterazioni fissi. L'algoritmo usato e il
   numero di iterazioni sono riportati nel risultato.
5. **Nessun valore predefinito implicito.** I default esistono solo dove documentati nello
   schema di input. I campi sconosciuti sono rifiutati (`FM-E001`): un refuso non ricade mai
   su un valore predefinito. Un valore predefinito assegnato dal motore è riportato in
   `meta.defaults_applied` e in `explain.conventions`. Una voce non fornita e una voce fornita
   pari a zero sono diverse: un valore che un metodo legge come zero perché una voce non è
   fornita, senza un valore predefinito nello schema (per esempio la voce A o una parte "di cui"
   di uno stato patrimoniale civilistico in `statements.reorganise`), è indicato in
   `explain.conventions`, non in `meta.defaults_applied`, e non entra mai in una verifica; uno
   zero fornito è un dato, ed entra in ogni verifica di cui fa parte.
6. **Impronta dell'input.** `meta.input_hash` è lo SHA-256 dell'input canonico, con i valori
   predefiniti documentati già assegnati: un input che omette un campo e lo stesso input con il
   valore predefinito scritto per esteso hanno lo stesso hash e lo stesso valore. Due valori
   predefiniti sono riportati ma non scritti nell'input: la posizione finanziaria netta di
   `dcf.fcff` (zero, con l'avvertenza `FM-W012`) e il `reserve_balance` del piano di rimborso di
   `ratios.debt_service` (zero, con l'avvertenza `FM-W014`), perché un valore fornito pari a zero
   non comporta avvertenze; un input che fornisce l'uno o l'altro pari a zero ha quindi un altro
   hash.
   `fairmark verify` riesegue un risultato salvato e ne confronta hash e valore; i decimali del
   valore salvato sono confrontati nel loro
   [testo canonico](audit-trail.md#un-solo-testo-per-un-decimale), quindi un risultato salvato
   con zeri finali risulta verificato quando i suoi numeri sono gli stessi.
7. **Versionamento numerico.** Se un caso di riferimento cambia risultato a parità di input,
   la PR riceve l'etichetta `numerical-change`, incrementa `method_version` e porta nel
   commit la riga `Numerical-change: <metodo> v<N> -> v<N+1>`, che il CHANGELOG generato
   elenca per prima.

## Precisione dei valori calcolati

Ogni valore attuale, fattore di sconto, fattore di capitalizzazione, fattore di rendita e valore
futuro (montante) è un'unica espressione degli input, così come il motore li legge. Il motore
calcola quell'espressione in modo esatto, con interi più ampi di un decimale, e la arrotonda una
sola volta a un decimale (ADR 0019). La garanzia dipende dall'operazione:

| Operazione | Esempi | Garanzia |
| --- | --- | --- |
| Razionale | $1 + r/m$, il prodotto delle basi di periodo di una curva, una potenza intera, la divisione di un importo per il suo fattore di capitalizzazione, il fattore di rendita e il valore in $t = n$ di una rendita costante o crescente, una conversione tra capitalizzazioni in cui la frequenza di origine è un multiplo intero di quella di destinazione, $m' ((1 + r/m)^{m/m'} - 1)$, e il suo tasso per periodo | Il valore correttamente arrotondato: al massimo mezza unità dell'ultima cifra dal valore esatto |
| Radice quadrata | Il mezzo periodo della convenzione di metà periodo, da solo o con i fattori dei periodi interi | Il valore correttamente arrotondato |
| Serie | Una potenza frazionaria (un flusso datato a una frazione d'anno), l'esponenziale (capitalizzazione continua), il logaritmo (ogni altra conversione tra capitalizzazioni: una radice o un logaritmo della crescita su un anno; il numero delle rate) | Entro un'unità dell'ultima cifra: uno dei due decimali adiacenti al valore esatto, e il valore correttamente arrotondato ogni volta che l'errore del calcolo non lascia dubbi sull'arrotondamento |

- **L'ultima cifra** è l'ultima cifra che un decimale può contenere per quel valore: la 28ª
  cifra decimale per un valore inferiore a circa 7,9, una cifra in meno per ogni ulteriore
  cifra prima della virgola.
- **Le metà.** Un valore esattamente a metà tra due decimali è arrotondato a quello la cui
  ultima cifra è pari (half_even, le metà si arrotondano alla cifra pari), la regola della
  divisione di `rust_decimal` 1.43.0: un valore che era già esatto non cambia.
- **Serie.** Il logaritmo e l'esponenziale sono calcolati con un'ampiezza di lavoro fissa di
  256 bit e un numero fisso di termini, 60 per il logaritmo e 50 per l'esponenziale; una
  potenza frazionaria è $e^{e \ln b}$. L'errore dimostrato prima dell'unico arrotondamento è al
  massimo $2^{-200}$ del valore per il logaritmo, l'esponenziale e una potenza frazionaria,
  molto al di sotto di un'unità dell'ultima cifra. Nessun ciclo dipende dal valore calcolato,
  quindi il costo e il risultato sono fissi.
- **Flussi datati.** L'esponente del fattore di un flusso datato è la frazione d'anno esatta
  della sua convenzione di calcolo dei giorni, un rapporto come `181 / 365`, e l'explain la
  scrive come tale rapporto. L'output `year_fraction` è lo stesso rapporto arrotondato una sola
  volta, con le metà alla cifra pari, ad al massimo 28 cifre decimali; con Actual/Actual (ISDA) a
  cavallo di più anni le due frazioni e gli anni interi sono sommati in modo esatto prima di
  quell'unico arrotondamento.
- **Totali e formule.** Ogni totale che l'explain mostra riga per riga e ogni formula chiusa
  seguono una sola regola (ADR 0019, decisione 8; decisioni del maintainer del 2026-12-25 e del
  2026-12-26). Un totale che l'explain mostra riga per riga è la somma esatta dei valori mostrati
  nelle sue righe, arrotondata una sola volta, con le metà alla cifra pari (la regola dei
  totali): chi somma in modo esatto le righe mostrate e arrotonda una sola volta ottiene le
  stesse cifre, e nessuna somma parziale è arrotondata né può uscire dall'intervallo dei decimali
  quando il totale vi rientra. Una formula chiusa, come CF_{N+1} / (r − g) o
  (1 + r) / (1 + i) − 1, è calcolata in modo esatto dai valori che il suo passaggio scrive e
  arrotondata una sola volta: nessun operando è arrotondato prima. Un passaggio di una sola
  operazione è già arrotondato una sola volta, perché addizione, sottrazione, moltiplicazione e
  divisione del tipo decimale sono arrotondate correttamente. Così ognuno di questi passaggi si
  può ricalcolare da ciò che scrive. Ogni metodo nomina i suoi totali e le sue formule chiuse in
  `explain.conventions`. In un DCF i totali sono il valore attuale dei flussi espliciti, il
  value of operations, il totale delle attività non operative, l'enterprise value, la posizione
  finanziaria netta, i totali dei debt-like items e delle partecipazioni di minoranza e l'equity
  value, e in ogni periodo l'EBIT dopo le imposte, le rettifiche, il FCFF, gli interessi dopo le
  imposte e il FCFE (SPEC-0001 R56); il valore terminale di una tecnica annidata segue la regola
  della sua tecnica (SPEC-0006 R11, R12); nei metodi degli indici i margini, la somma di capitale
  proprio e passività non correnti, la posizione finanziaria netta, il valore attuale dei CFADS e
  l'headroom di un covenant, il valore verificato come mostrato meno la soglia o il contrario
  (SPEC-0007 R17); nel valore temporale del denaro il valore attuale netto di `tvm.npv`,
  `tvm.xnpv`, `tvm.profitability_index` e `tvm.equivalent_annual_annuity`, che negli ultimi due è
  lo stesso numero di `tvm.npv`, e il totale di `tvm.present_value` (SPEC-0016 R42). La funzione
  che i solutori di `tvm.irr`, `tvm.xirr` e dell'acquisizione di un DCF portano a zero è quel
  valore attuale netto, quindi `npv_at_irr` è il `npv` di `tvm.npv` al tasso restituito. Ogni
  totale è un passaggio che scrive le sue righe: il valore attuale dei flussi espliciti è la
  somma esatta dei valori attuali dei periodi mostrati, e il value of operations la somma esatta
  di quel valore e del valore attuale del valore terminale. La stessa regola vale nelle tecniche
  di valore terminale, nei finanziamenti, nel costo del capitale, nella proiezione di una serie
  e nei prospetti riclassificati (issue #561): ogni pagina di metodologia elenca i totali e le
  formule del suo metodo.
- **Somme di valori esatti.** Una somma usata per calcolare un altro risultato, non mostrata
  come totale delle sue righe, è la somma esatta dei valori esatti dei suoi termini, arrotondata
  una sola volta: le somme che mostrano `tvm.mirr` (versione 4), `tvm.xmirr` e
  `tvm.profitability_index` (`pv_negative_flows`, `fv_positive_flows`, `pv_future_flows`) e i
  valori cumulati di `tvm.payback`. Ciascuna è arrotondata correttamente quando ogni termine è di
  classe 1, con il totale esatto calcolato dove il limite a 256 bit non decide l'arrotondamento.
  Il suo passaggio è scritto con i termini arrotondati, ma il suo valore è la somma esatta dei
  valori esatti arrotondata una sola volta, quindi può differire nell'ultima cifra dalla somma
  dei termini scritti.
- **Netti di un istante.** `tvm.xirr` (versione 6) e `tvm.xmirr` compensano i flussi di uno
  stesso istante secondo la convenzione di calcolo dei giorni come somma esatta dei loro importi,
  arrotondata una sola volta. Gli importi hanno al più 28 cifre decimali, quindi un netto diverso
  da zero non si arrotonda mai a 0 e conserva il suo segno: i segni che decidono se un tasso
  esiste ed è unico sono quelli dei netti esatti.
- **Segni decisi in modo esatto.** Dove un risultato dipende dal segno di un totale, non dal suo
  valore, il segno è quello del totale esatto: il recupero di `tvm.payback` è deciso sul valore
  attuale cumulato esatto, quindi valori attuali di 1/3 ciascuno che sommano esattamente
  l'investimento lo recuperano, anche se la loro somma arrotondata è inferiore di un'unità
  dell'ultima cifra. I valori cumulati che `tvm.payback` mostra sono quei totali esatti
  arrotondati una sola volta, quindi il valore mostrato e la decisione concordano. Ciascuno è
  tenuto prima a 256 bit con un limite d'errore dimostrato, e calcolato come numero razionale
  esatto solo dove il limite non decide il suo arrotondamento o il suo segno.
- **Totali prima del loro arrotondamento.** Dove un risultato è calcolato da totali, non
  mostrato come tale, è calcolato dai totali prima del loro arrotondamento: la crescita di
  `tvm.mirr` (versione 4) e di `tvm.xmirr` è il quoziente tra la somma delle entrate capitalizzate
  e la somma delle uscite attualizzate, ogni valore tenuto a 256 bit entro $2^{-200}$ del suo
  valore esatto, il quoziente entro $2^{-196}$ di quello esatto. Un totale che una volta
  arrotondato conserva poche cifre significative, o che si arrotonda a 0, non toglie nulla al
  tasso.
- **Sotto la precisione.** Un valore attuale o un fattore il cui valore esatto non è zero ma si
  arrotonda a 0 (al massimo la metà di $10^{-28}$) è restituito come 0, il suo limite, e il
  relativo passaggio dell'explain lo dichiara.
- **Oltre l'intervallo.** Un valore superiore al decimale più grande, circa $7{,}9 \times 10^{28}$,
  non è mai restituito in silenzio: o la chiamata è rifiutata con `FM-E008` sull'input che
  determina il valore, oppure un output che può essere omesso è `null` ed è elencato in
  `diagnostics.not_computed` con il codice di motivo `out_of_range`
  ([tracciabilità del calcolo](audit-trail.md), [codici di errore](../reference/errors.md)).

Ogni risultato dichiara l'aritmetica usata. `meta.arithmetic` riporta:

```text
decimal, 96-bit mantissa (28-29 significant digits); wide building blocks: each result is
computed exactly and rounded once to a decimal (at most 28 decimal places, 96-bit mantissa),
a tie to the even last digit; logarithms, exponentials and fractional powers are computed at
256 bits with 60 terms (logarithm) and 50 terms (exponential), and are within one unit of the
last digit
```

(una sola riga nel risultato). Un metodo che usa un blocco di calcolo scrive anche la parte che
lo riguarda in `explain.conventions`: la riga sull'unico arrotondamento, quella sulle serie, o
entrambe.

**Misure.** Le garanzie sono verificate su campioni con seme fisso contro riferimenti
indipendenti a 50 cifre. Ogni valore attuale a periodi interi restituito su un campione di 300
estrazioni (tassi da −0,9 a 1, orizzonti da 1 a 10.000 periodi, importi da $10^{-6}$ a
$10^{12}$; un'estrazione oltre l'intervallo dei decimali è rifiutata con `FM-E008`), e ciascuno
dei 26.172 fattori di sconto riportati per curve da 1 a 60 periodi, a fine, inizio e metà
periodo, è il valore correttamente arrotondato. I valori attuali con tempi frazionari (300
valori), in capitalizzazione continua (250 valori) e con la convenzione di metà periodo (6.084
valori) sono entro mezza unità dell'ultima cifra sui rispettivi campioni, all'interno
dell'unità garantita dalle serie.

## Casi di riferimento (golden case)

`tests/golden/<metodo>/*.yaml` contiene coppie input/risultato atteso revisionate. I valori
attesi provengono da fonti indipendenti: implementazioni di riferimento
(`scripts/reference_values.py`), esempi svolti da professionisti o esempi pubblicati e
ricalcolati a mano. Le suite di test Rust e Python eseguono ogni caso.

Non vanno mai inseriti dati reali di clienti: i casi si anonimizzano o si ricostruiscono.
