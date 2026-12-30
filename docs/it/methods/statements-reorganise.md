---
source: methods/statements-reorganise.md
source_hash: 3ff3cced304c
---
# Bilancio riclassificato (`statements.reorganise`)

Riclassifica il bilancio di uno o più esercizi distinguendo ciò che l'impresa impiega nella
gestione (area operativa), ciò che detiene fuori dalla gestione (attività non operative) e come
è finanziata. Ogni esercizio è fornito come aggregati degli schemi civilistici (art. 2424 e 2425
del Codice civile, bilancio in forma ordinaria o in forma abbreviata, art. 2435-bis) oppure come
totali già riclassificati, per esempio da una banca. Il risultato ha le forme che
[`dcf.fcff`](dcf-fcff.md) e i gruppi `ratios.*` accettano senza modifiche.

Questa versione restituisce, per ogni esercizio, il **reorganised balance sheet** (stato
patrimoniale riclassificato in area operativa, non operativa e finanziaria: capitale investito,
attività non operative, patrimonio netto, quasi-equity items, posizione finanziaria netta con
composizione e scadenze, debt-like items e importi correnti e non correnti) e il **conto
economico** per natura dell'art. 2425 riclassificato (valore della produzione, value added,
margine operativo lordo, reddito operativo, investing result, reddito operativo aziendale,
componenti non ricorrenti, financing result, risultato prima delle imposte, imposte sul reddito e
utile netto), con la riconciliazione dei suoi due subtotali allineati a IFRS 18
con A − B. Tra esercizi consecutivi restituisce le variazioni esatte degli importi dello stato
patrimoniale (`changes`, si veda [Variazioni tra esercizi](#variazioni-tra-esercizi)).

Versione del metodo: 6. La versione 6 calcola ogni aggregato e subtotale con la regola dei totali,
tiene in modo esatto ciò che resta di una fonte dopo le rettifiche e verifica ogni relazione e
identità su valori esatti, le somme esatte degli importi forniti: un bilancio coerente non è mai
rifiutato e uno i cui lati differiscono, di qualunque importo, è sempre rifiutato con `FM-E026`.
Il suo risultato ha due nuovi campi, `income_statement.rounding_difference` e
`balance_sheet.sources.rounding_difference`, le righe che fanno quadrare l'utile netto e total
sources come mostrati fino all'ultima cifra; valgono 0 per ogni bilancio con importi ordinari
([Accuratezza](#accuratezza); issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 4, mai rilasciata, aggiunge `changes` al risultato, la relazione di ogni coppia di esercizi
a `diagnostics.checks` e le convenzioni e i passi delle variazioni, e dà parti pari a zero a un
importo fornito pari a zero senza la sua ripartizione e a una parte non fornita all'interno di un
aggregato fornito pari a zero (emendamenti J e K). La versione 5 la sostituisce, e la versione 6
sostituisce la versione 5, prima di ogni rilascio, quindi la 0.1.0 passa dalla versione 3 alla
versione 6. Versione 5: un prospetto non fornito lascia
`null` ogni output di quel prospetto; la C17-bis ricavata dagli utili e dalle perdite su cambi entra
nel financing result; le quote oltre l'esercizio fornite senza il loro totale sono lette; e ogni
incongruenza tra totali e parti di ogni esercizio è segnalata in una sola chiamata (emendamento L).
Le versioni 4 e 5 sono modifiche numeriche rispetto alla versione 3. Vedi la
[migrazione](../reference/migration.md#statementsreorganise-versione-4) della versione 4 e quella
della [versione 5](../reference/migration.md#statementsreorganise-versione-5). La versione 3 chiede
una data per ogni esercizio quando ce n'è più di uno, accetta gli esercizi in qualsiasi ordine e li
restituisce in ordine cronologico; le rettifiche sono una voce per rettifica ed esercizio,
identificata dalla data dell'esercizio; un totale può essere scritto come un solo numero; il campo
facoltativo `amounts_unit` indica l'unità degli importi; e un esercizio riclassificato può fornire
il suo blocco degli importi correnti e non correnti. Come ogni metodo di questa release, legge
inoltre `null` come non fornito, e il suo schema di input pubblica la grammatica dei numeri, i
valori predefiniti e i contrassegni degli importi (`x-fairmark-unit`). Nessun numero cambia per un
input valido in entrambe le versioni. Vedi la [migrazione dalla
0.1.0-alpha.1](../reference/migration.md#statementsreorganise-versione-3).

## Calcolo sui dati disponibili

Ogni importo è facoltativo; con più di un esercizio, ogni esercizio indica la sua data. Un output
è calcolato quando sono forniti gli input di cui ha bisogno; altrimenti è `null` ed è elencato in `diagnostics.not_computed` con i JSON pointer degli input mancanti. Un
input mancante non è mai considerato zero e non è mai un errore. Un agente che legge pochi
totali da un testo può passarli, ricevere ciò che consentono e chiedere all'utente soltanto i
pointer elencati.

`missing_any_of` elenca ogni modo di calcolare l'output, ciascuno un insieme di pointer che
insieme bastano. Un totale che il metodo ricava dalle sue parti (un'immobilizzazione netta o
lorda meno il fondo, il patrimonio netto, i totali B e C, il totale attivo, A − B e i suoi
totali, e ogni totale della forma riclassificata, come il capitale investito) è elencato prima
come il totale da fornire, poi come le parti che mancano alla sua derivazione. Per esempio, un
esercizio riclassificato senza capitale investito e senza capitale circolante operativo elenca
`[["/years/0/reclassified/balance_sheet/invested_capital"], ["/years/0/reclassified/balance_sheet/operating_working_capital"]]`.

Alcune voci sono considerate pari a zero quando non sono fornite, così che gli schemi
civilistici siano utilizzabili come depositati. Una voce non fornita e una voce fornita pari a
zero sono diverse (decisione L1 del 2026-12-23): la prima è considerata pari a zero e indicata
con una convenzione per esercizio e per voce, nell'ordine dell'art. 2424, e non è un valore
predefinito dello schema (nulla in `meta.defaults_applied`, nessun `default` nello schema di
input); la seconda è un dato ed entra in ogni verifica di cui fa parte. Le voci sono:

- la voce A dell'attivo, crediti verso soci per versamenti ancora dovuti (decisione D1 del
  2026-11-08): lo stesso zero è dedotto dal patrimonio netto e dal totale attivo del blocco
  degli importi correnti e non correnti;
- una parte "di cui" (decisione D2): voce A o voce D dell'attivo compresa nei crediti, voce E
  del passivo compresa nei debiti, parte in derivati dei fondi per rischi e oneri, anche quando
  l'aggregato che la contiene non è fornito; nel bilancio in forma ordinaria ciascuna è una
  voce separata;
- la voce separata D o E, quando la voce D dell'attivo è fornita all'interno di C.II o la voce E
  del passivo all'interno di D (bilancio in forma abbreviata, art. 2435-bis; approvazione del
  maintainer del 2026-11-08).

La voce A e le parti "di cui" considerate pari a zero non entrano mai in una verifica, e un
errore non le nomina mai nei suoi pointer; una parte esposta all'interno di C.II o di D conta
come fornita: si veda [Verifiche](#verifiche). Una parte "di cui" ha il nome della sua voce
(`trade`, `financial_debt`, `shareholder_loans`, `subscribed_capital_unpaid`); la parte in
derivati dei fondi per rischi e oneri si chiama `of_which_derivative_liabilities`, perché il nome
senza prefisso si leggerebbe come una voce separata.

I debiti finanziari e i debiti verso soci per finanziamenti compresi nei debiti sono necessari
per la posizione finanziaria netta e per l'operating working capital (Decision 4): senza di essi
nessuno dei due è calcolato, e ogni output non calcolato indica `payables/financial_debt` o
`payables/shareholder_loans` come l'input da fornire. Quando i debiti D sono forniti pari a zero,
non sono necessari (emendamento K, più sotto).

Un importo pari a zero non richiede la ripartizione per scadenza (emendamento J, issue #503).
Quando un importo con una parte esigibile oltre l'esercizio successivo (debiti finanziari,
debiti verso soci per finanziamenti e le parti della loro ripartizione, C.II, D, B, C, D
dell'attivo, E del passivo) è fornito pari a zero, `0` o `0.00`, senza il suo `beyond_one_year`,
entrambe le sue parti sono zero: una parte è zero o più e al massimo pari al suo importo, quindi
zero è il suo unico valore. Ogni output che legge le parti è calcolato, e il risultato lo indica
con una convenzione per esercizio e per nodo. Non è un valore predefinito: nulla è elencato in
`meta.defaults_applied`, e la verifica della parte rispetto al suo importo resta `not_checked`.
Una parte oltre l'esercizio superiore a un importo pari a zero è `FM-E026`. Un importo diverso da
zero senza la sua ripartizione lascia ancora non calcolati gli output che ne hanno bisogno, con
il puntatore del suo `beyond_one_year` come l'unico input da fornire.

Le parti "di cui" dei crediti e dei debiti forniti pari a zero seguono lo stesso ragionamento
(emendamento K, issue #503). Quando i debiti D sono forniti pari a zero e i debiti finanziari, i
debiti verso soci per finanziamenti o i debiti commerciali non sono forniti al loro interno, ogni
parte non fornita è zero; i debiti finanziari e i debiti verso soci per finanziamenti hanno anche
le parti entro e oltre l'esercizio pari a zero. Quando i crediti C.II sono forniti pari a zero
senza i crediti commerciali, anche questi sono zero. Le parti di un aggregato sono zero o più e
insieme al massimo pari all'aggregato, quindi zero è il loro unico valore. La posizione
finanziaria netta, l'operating working capital e il trade working capital sono calcolati, e il
risultato lo indica con una convenzione per esercizio e per parte. Non è un valore predefinito:
nulla è elencato in `meta.defaults_applied`, le verifiche leggono solo le parti fornite, e
nessun passo di assegnazione è scritto per una parte non fornita. I finanziamenti considerati
pari a zero non richiedono un trattamento. Una parte fornita superiore a zero all'interno di un
aggregato pari a zero è `FM-E026` sotto `receivables_of_which` o `payables_of_which`. Un
aggregato diverso da zero richiede ancora le sue parti: un output che ne attende una ne indica il
puntatore, per esempio `receivables/trade`.

Un prospetto non fornito lascia `null` ogni output di quel prospetto (decisione L2 del
2026-12-23). Un esercizio senza conto economico elenca `income_from_operating_investments` in
`diagnostics.not_computed` con il pointer del conto economico, come ogni altro livello; un
esercizio senza stato patrimoniale elenca le attività non operative, i quasi-equity items, i
debt-like items, i loro totali e la riga B della vista ESMA con il pointer dello stato
patrimoniale. Nessuno di essi è mai restituito pari a zero per la mancanza di un prospetto, e
non sono calcolate nemmeno le variazioni tra esercizi che li leggono.

Le quote oltre l'esercizio successivo dei fondi per rischi e oneri (B), del trattamento di fine
rapporto (C), dei ratei e risconti attivi (voce D dell'attivo) e dei ratei e risconti passivi
(voce E del passivo) sono lette quando sono fornite senza il totale della loro voce, come quelle
di C.II e D: le passività e le attività non correnti sono calcolate, e solo gli output che
leggono il totale, come le passività correnti, lo attendono.

Una rettifica la cui fonte non è fornita per un esercizio, o non è calcolata, non è applicata a
quell'esercizio: gli output raggiunti dalla sua destinazione non sono calcolati, con il pointer
della fonte in `missing_any_of`, e una convenzione indica la rettifica e la sua fonte. Il suo
importo non è mai considerato pari a zero e non è mai verificato rispetto a una fonte mancante.

## Formula

$$
\text{capitale investito} = \text{operating fixed assets} + \text{operating working capital} - \text{operating provisions}
$$

$$
\text{total funds invested} = \text{capitale investito} + \sum \text{attività non operative}
$$

$$
= \text{patrimonio netto} + \sum \text{quasi-equity items} + \text{PFN} + \sum \text{debt-like items}
$$

$$
\text{PFN} = \text{debiti finanziari lordi} - \text{disponibilità liquide} + \sum \text{altre voci}
$$

con, per un esercizio in forma civilistica (Appendice B.1 di SPEC-0005):

- operating fixed assets (immobilizzazioni operative) = B.I + B.II + B.III classificate come
  operative − parti spostate tra le attività non operative;
- operating working capital (capitale circolante netto operativo) = C.I + C.II (parte operativa)
  + voce D dell'attivo + liquidità operativa − debiti D (parte operativa) − voce E del passivo
  (parte operativa);
- operating provisions = fondi per rischi e oneri B e trattamento di fine rapporto C
  classificati come operativi;
- patrimonio netto = voce A del passivo − crediti verso soci per versamenti ancora dovuti (zero
  se non forniti) − dividendi deliberati;
- debiti finanziari lordi = debiti finanziari + debiti verso soci per finanziamenti classificati
  come debito finanziario + debiti per leasing rappresentati con una rettifica `lease`
  (decisione P3 del 2026-11-09) + debiti verso imprese del gruppo spostati con una rettifica
  `intercompany_financing`; disponibilità liquide = C.IV − liquidità operativa; altre voci,
  ciascuna con il suo segno: C.III, crediti finanziari, B.III classificate come attività
  finanziaria e strumenti finanziari derivati attivi di copertura compresi in C.III quando
  forniti (negative), derivati passivi, ratei per interessi e debiti commerciali con dilazione
  (positive);
- excess cash (liquidità eccedente) = C.IV − liquidità operativa, le disponibilità liquide della
  posizione finanziaria netta.

Le parti corrente e non corrente della posizione finanziaria netta sono le somme delle parti delle
sue componenti. Un finanziamento fornito pari a zero senza la parte oltre l'esercizio ha entrambe
le parti pari a zero, quindi un esercizio con debiti verso soci per finanziamenti pari a zero
classificati `financial_debt` restituisce le parti corrente e non corrente senza la loro
ripartizione (emendamento J). Un esercizio con debiti D forniti pari a zero non richiede né i
debiti finanziari né i debiti verso soci per finanziamenti: entrambi sono zero (emendamento K).

**Rispetto alla tabella ESMA** (ESMA32-382-1138, orientamento 39; decisione P4 del
2026-11-09). La posizione finanziaria netta di Fairmark è la misura dell'analista di SPEC-0007,
non il "total financial indebtedness" dell'ESMA. Se ne discosta dove Fairmark deduce ciò che la
tabella ESMA non deduce: le attività finanziarie non correnti (B.III classificate come
`financial_asset`, i crediti finanziari esigibili oltre l'esercizio successivo, i derivati attivi
compresi in B.III) e i derivati attivi di copertura compresi in C.III, che l'ESMA esclude dalle
altre attività finanziarie correnti; e la riga A dell'ESMA comprende tutta la C.IV, liquidità
operativa compresa. La vista funzionale resta quella che alimenta `dcf.fcff` e `ratios.*`.

**ESMA view** (vista ESMA, emendamento H3). Con `net_financial_position_views: ["esma"]`, ogni
esercizio civilistico restituisce anche `sources.net_financial_position.esma_view`, la tabella
ESMA dell'indebitamento finanziario netto (ESMA) costruita dalle stesse componenti della vista
funzionale (ogni componente porta la riga in cui entra). Le righe sono indicate con la lettera
della tabella e con il campo di `esma_view`; la loro denominazione italiana è da verificare sul
testo pubblicato:

| Riga | Campo | Contenuto |
| --- | --- | --- |
| A | `cash` | tutta la C.IV, liquidità operativa compresa |
| B | `cash_equivalents` | zero: lo schema civilistico espone i mezzi equivalenti in C.IV e C.III |
| C | `other_current_financial_assets` | C.III al netto delle parti non operative e di `hedging_derivative_assets_within_current_financial_assets`; crediti finanziari entro l'esercizio successivo |
| D | `liquidity` | A + B + C |
| G (E + F) | `current_financial_indebtedness` | le parti correnti di debiti finanziari e debiti per leasing (paragrafo 180), e delle voci collocate `financial_debt` |
| H | `net_current_financial_indebtedness` | G − D |
| I + J | `non_current_financial_debt_and_debt_instruments` | le parti non correnti delle stesse voci |
| K | `non_current_trade_and_other_payables` | le voci `non_current_trade_payables` e le parti non correnti delle voci collocate in K (paragrafo 183); zero quando nulla vi è collocato, indicato; non calcolata per un esercizio senza stato patrimoniale |
| L | `non_current_financial_indebtedness` | (I + J) + K |
| M | `total_financial_indebtedness` | H + L; con una scadenza mancante, tutte le voci di G e L per intero meno D |

`esma_view.reconciliation` va dal `total` funzionale (`start`) alla riga M (`end`) attraverso le
voci che una sola delle due viste considera, ciascuna solo se diversa da zero: la liquidità
operativa (negativa), B.III classificate `financial_asset`, i crediti finanziari oltre
l'esercizio successivo e gli strumenti finanziari derivati attivi di copertura compresi in C.III
(positivi), e la differenza prodotta da ciascuna collocazione dichiarata più sotto. `start` + Σ
`lines` = `end` esattamente; una differenza è un difetto (`FM-E012`). I debt-like items non sono
in nessuna delle due viste salvo che siano collocati.

**Collocazioni dichiarate dall'analista** (decisioni del maintainer del 2026-12-19). Il
Guideline 39 colloca il debito fruttifero di interessi nel debito finanziario (paragrafo 180) e i
finanziamenti infruttiferi in K (paragrafo 183), ed esclude i derivati di copertura dalla riga C
(paragrafo 179); non tratta i derivati passivi, i ratei per interessi né i debiti tributari, e il
bilancio non dice se un finanziamento è fruttifero. L'analista indica quindi in
`esma_placements` dove vanno cinque voci:

- `shareholder_loans` (qualunque sia la loro classificazione funzionale) e
  `intercompany_financing` (le rettifiche `intercompany_financing`): `financial_debt` se
  fruttiferi (la parte entro l'esercizio successivo in G, la parte oltre in I + J), oppure
  `non_current_trade_and_other_payables` se infruttiferi. K comprende solo importi non correnti,
  quindi un finanziamento collocato in K vi entra con la parte oltre l'esercizio successivo; la
  parte entro l'esercizio resta fuori dalla tabella, come riga di riconciliazione, e senza la
  parte oltre l'esercizio K la attende. Un finanziamento non può essere `excluded`.
- `derivative_liabilities` (classificati `financial_liability`), `accrued_interest` e
  `tax_instalments`: `financial_debt` (parte corrente in G, parte non corrente in I + J),
  `non_current_trade_and_other_payables` (K; non per i ratei per interessi, che sono correnti,
  né per le imposte rateizzate entro l'esercizio successivo) oppure `excluded`.

Una voce diversa da zero senza collocazione lascia `null` le righe in cui potrebbe entrare,
elencate come `choice_required` con i valori che l'input accetta; un importo ancora mancante,
come i derivati passivi senza classificazione, trattiene solo le righe che la sua collocazione
riempie. Le convenzioni indicano ogni collocazione e il suo fondamento ("not addressed by
Guideline 39; placement declared by the analyst" dove il testo tace).

I limiti che restano: la riga B è zero; E ed F, e I e J, non sono separabili dagli aggregati
civilistici (D.4 e D.5 non separano la parte corrente del debito non corrente; le obbligazioni
D.1 e D.2 sono in `financial_debt`), quindi G e I + J sono le loro somme, dichiarate in
`esma_view.not_separable`; le righe mantengono i nomi inglesi nel codice e nello schema, e le
denominazioni italiane compaiono solo nella documentazione italiana e nel glossario (decisione L4
del 2026-12-23). Un esercizio riclassificato non ha la composizione:
la sua `esma_view` è `null`, `not_applicable`. Senza richiesta il campo è assente e nulla viene
elencato.

Fonte: ESMA32-382-1138 del 4 marzo 2021, Guideline 39 (paragrafi 175-189), applicabile in Italia
dal 5 maggio 2021 (Consob, Richiamo di attenzione n. 5/21 del 29 aprile 2021). Il documento di
consultazione ESMA ESMA32-753890202-3085 del 9 settembre 2026 propone di abrogare questi
orientamenti (relazione finale attesa nel primo trimestre 2027); la tabella resta un riferimento
di mercato riconosciuto. La posizione finanziaria netta funzionale resta quella usata dal DCF e
dagli indici.

Derivati (decisione D3): i derivati passivi compresi nei fondi per rischi e oneri B classificati
come `financial_liability` sono non correnti nella posizione finanziaria netta. I derivati attivi
non sono forniti separatamente: quelli compresi in B.III (B.III.4) seguono la classificazione di
B.III e sono non correnti; quelli compresi in C.III (C.III.5) sono attività finanziarie correnti
della posizione finanziaria netta.

Una posizione finanziaria netta positiva è indebitamento netto. Il suo totale è calcolato dalla
funzione degli indici (SPEC-0007), quindi coincide con il totale dell'oggetto restituito.

### Conto economico (Appendice B.2)

$$
\text{MOL} = \text{value added} - \text{costi per il personale}
$$

$$
\text{reddito operativo aziendale} = \text{reddito operativo} + \text{investing result}
$$

$$
\text{risultato prima delle imposte} = \text{reddito operativo aziendale} + \text{componenti non ricorrenti} + \text{financing result}
$$

con, per un esercizio in forma civilistica:

- valore della produzione = A1 + A2 e A3 + A4 + A5, parte caratteristica (al netto delle parti
  spostate dalle rettifiche `investing` e `non_recurring`); il totale A è usato quando fornito;
- external costs (costi esterni) = B6 + B7 + B8 + B11 + B14, ciascuna parte caratteristica, B8
  anche al netto dei canoni di leasing (con segno; decisione E1 del 2026-11-09); value added
  (valore aggiunto) = valore della produzione − external costs; `materials_consumed` = B6 + B11;
- margine operativo lordo (MOL, EBITDA) = value added − B9; ammortamenti e svalutazioni (B10),
  accantonamenti (B12, B13), investing result, financing result e componenti non ricorrenti sono
  sotto di esso. La definizione è restituita a parole in `ebitda_definition`, pronta per i
  gruppi `ratios.*`;
- ammortamenti = B10 a e b, + B10 c con la classificazione
  `write_downs_of_fixed_assets: operating` (la predefinita, P1), + ammortamento dei beni in
  leasing;
- other charges below EBITDA (altri oneri sotto il MOL) = B12 + B13, + B10 d con la
  classificazione `write_downs_of_receivables: operating` (la predefinita, E3), ciascuna parte
  caratteristica (E2);
- income from operating investments (proventi da partecipazioni, voce C15, di immobilizzazioni
  finanziarie operative) = C15 quando le immobilizzazioni finanziarie (B.III) sono interamente
  `operating` per l'esercizio, zero altrimenti (decisione P2 del 2026-11-09);
- reddito operativo della gestione caratteristica (margine operativo netto, MON) = MOL −
  ammortamenti − other charges below EBITDA + income from operating investments;
- investing result (risultato della gestione accessoria) = parti `investing` di A5 − parti
  `investing` di B14 + C15 (salvo che B.III sia operativa) + C16 + (D18 − D19), − B10 c e
  − B10 d solo con la classificazione `investing`; il totale D è usato quando fornito;
- reddito operativo aziendale (EBIT nella prassi italiana) = reddito operativo + investing
  result;
- componenti non ricorrenti = Σ proventi non ricorrenti − Σ oneri non ricorrenti, dalle
  rettifiche `non_recurring`: zero, con la convenzione "no item labelled non-recurring", se
  assenti; nullo, ed elencato in `diagnostics.not_computed`, quando l'esercizio non fornisce il conto
  economico (E6);
- financing result (risultato della gestione finanziaria) = C17-bis (fornita, oppure utili su
  cambi − perdite su cambi quando non è fornita e lo sono entrambi) − C17 (C17 più gli
  interessi dei beni in leasing, restituito come `interest_and_other_financial_charges`) − la
  rivalutazione del TFR (interest cost) considerato debt-like, quando fornita (P2). C16,
  che comprende gli interessi sulle disponibilità liquide e sui crediti finanziari della
  posizione finanziaria netta, è nell'investing result (categoria investing di IFRS 18), quindi
  il financing result è al lordo di quegli interessi;
- utile netto = risultato prima delle imposte − voce 20, imposte come fornite, + la differenza
  da arrotondamento (`rounding_difference`, pari a zero salvo quando gli importi richiedono
  insieme più cifre di quante un decimale ne contenga; vedi [Accuratezza](#accuratezza)).

I due subtotali corrispondono ai subtotali richiesti da IFRS 18, "operating profit or loss" e
"profit or loss before financing and income taxes", secondo le convenzioni di questa pagina (la
decisione P1 modifica R16): le voci indicate come non ricorrenti sono escluse da
`operating_profit`, mentre IFRS 18 le terrebbe nella categoria operativa, e le svalutazioni
seguono le loro classificazioni. IFRS 18 si applica a chi redige il bilancio secondo gli IFRS e
l'art. 2425 a chi applica gli OIC, e la riclassificazione riconduce entrambi agli stessi
subtotali. `operating_profit` esclude l'area degli investimenti (proventi da partecipazioni e da
liquidità, D18 e D19) e le componenti non ricorrenti.

**Svalutazioni e rivalutazioni** (Decision 17 di SPEC-0005, modificata da E3 e P1 del
2026-11-09). D18 e D19 (attività finanziarie) sono nell'investing result, sotto il reddito
operativo e sopra il reddito operativo aziendale; nessuna rettifica le sposta. B10 c
(svalutazioni delle immobilizzazioni materiali e immateriali) è operativa come predefinito, sotto
il MOL insieme agli ammortamenti (IFRS 18; OIC 12 paragrafo 75); la classificazione
`write_downs_of_fixed_assets: investing` la colloca nell'investing result. B10 d (svalutazioni
dei crediti dell'attivo circolante e delle disponibilità liquide) è operativa come predefinito,
negli altri oneri sotto il MOL, come fa la prassi IFRS 18 per la svalutazione dei crediti
commerciali; la classificazione `write_downs_of_receivables: investing` la colloca
nell'investing result. Il MOL è lo stesso con l'una o l'altra classificazione. Una svalutazione
non ricorrente si isola con una rettifica `non_recurring`. B10 a-c fornita come importo unico
(bilancio in forma abbreviata, art. 2435-bis) con la sua parte B10 a e b e senza B10 c dà B10 c
come differenza, e tutti i livelli sono calcolati (correzione D1-IS del 2026-11-09: più dati non
danno mai meno output); un passaggio mostra B10 a-c − B10 a e b con gli importi, una convenzione
indica la lettura e l'assegnazione indica il gruppo. Con B10 c operativa, il gruppo dà gli stessi output con o senza le sue
parti; con la classificazione `investing`, un gruppo fornito senza alcuna parte è letto come
ammortamenti, e le convenzioni lo indicano (Decision 8).

**Proventi e oneri seguono la voce patrimoniale collegata** (decisione P2 del 2026-11-09). I
proventi da partecipazioni (C15) seguono le immobilizzazioni finanziarie (B.III): quando B.III è
interamente `operating` per l'esercizio (classificazione o override), C15 è
`income_from_operating_investments`, sotto il MOL e nel reddito operativo; il MOL non cambia.
D18 e D19 restano nell'investing result, e così C16, la cui parte relativa a B.III non è fornita
separatamente. Con B.III non fornita, pari a zero, o senza stato patrimoniale per l'esercizio,
non vi è alcun investimento operativo da seguire: `income_from_operating_investments` è zero e
C15 resta nell'investing result, anche con la classificazione `operating`, e le convenzioni lo
indicano (D2-IS). Con B.III ripartita tra più destinazioni per l'esercizio, i proventi di
ciascuna parte non sono forniti: C15 resta nell'investing result e le convenzioni lo indicano.
Con B.III fornita e diversa da zero e la sua classificazione mancante, C15 la attende solo
quando C15 è fornita e diversa da zero (A3): income from operating investments, reddito
operativo, investing result e i livelli sottostanti non sono calcolati e sono elencati in
`diagnostics.not_computed` con il pointer della classificazione e le destinazioni ammesse (R8). C15 fornita
pari a zero non attende nulla; C15 non fornita manca con il proprio pointer.

La rivalutazione del TFR (interest cost) è compresa in B9. Quando una rettifica
`debt_like_provision` considera il TFR debt-like, il campo facoltativo `interest_cost` della sua
voce per un esercizio (zero o più, al massimo quanto resta di B9) sposta quell'importo dai costi
per il personale e dal MOL al financing result; è una riga di entrambe le riconciliazioni, e il
risultato prima delle imposte non cambia. Poiché `interest_and_other_financial_charges` resta
C17 più gli interessi dei beni in leasing, il financing result è allora C17-bis −
`interest_and_other_financial_charges` − la rivalutazione, e le convenzioni lo indicano. La
rivalutazione si sposta anche quando B9 non è fornita: il financing result è calcolato, i costi
per il personale e il MOL no, e la verifica `interest_cost_within_personnel_costs` è riportata
come non verificata (D3-IS). Senza di esso nulla si sposta e le convenzioni lo indicano. `interest_cost` è
accettato solo con `aggregate` `employee_severance_indemnity` (`FM-E001` altrimenti); oltre
quanto resta di B9 è `FM-E026`.

**Riconciliazioni** (R19). `reconciliations.operating_profit` e
`reconciliations.profit_before_financing_and_taxes` partono da A − B del conto economico
civilistico, elencano ogni importo spostato (svalutazioni, parti `investing` e `non_recurring`,
righe del leasing, rivalutazioni del TFR, C15, C16 e D) con i pointer effettivamente letti
(`source_pointers`: D18 e D19 entrambe quando sono lette entrambe; il gruppo B10 a-c, con la
correzione, quando B10 c è letta come assente; per una rettifica, l'importo della voce che sposta,
per esempio `/adjustments/0/payments` o `/adjustments/1/interest_cost`), e arrivano al subtotale, in
modo esatto. Sui valori esatti, il risultato prima delle imposte è uguale ad A − B ± C ± D e l'utile
netto alla voce 21, salvo la differenza dei leasing, canoni − ammortamento − interessi (E4). Anche
l'utile netto mostrato è uguale alla voce 21, fino all'ultima cifra, con la differenza da
arrotondamento di [Accuratezza](#accuratezza) quando serve.

## Variazioni tra esercizi

Con due o più esercizi, `changes` contiene una voce per ogni coppia di esercizi consecutivi in
ordine cronologico: la voce `p` confronta `years[p]`, l'esercizio precedente, con
`years[p + 1]`, l'esercizio successivo, quindi n esercizi danno n − 1 voci. Con un solo
esercizio, `changes` è la lista vuota. Ogni voce riporta `from_date` e `to_date` (le date dei due
esercizi), `from_label` e `to_label` (le loro etichette, `null` se non fornite) e undici
variazioni:

$$
\Delta x = x_{\text{successivo}} - x_{\text{precedente}}
$$

| Campo | Importo di ogni esercizio (sotto `balance_sheet`) | Lato |
| --- | --- | --- |
| `change_in_operating_fixed_assets` | `operating.operating_fixed_assets` | fondi investiti |
| `change_in_operating_working_capital` | `operating.operating_working_capital` | fondi investiti |
| `change_in_operating_provisions` | `operating.operating_provisions` | fondi investiti (in deduzione) |
| `change_in_invested_capital` | `operating.invested_capital` | fondi investiti |
| `change_in_non_operating_assets` | `non_operating_assets_total` | fondi investiti |
| `change_in_total_funds_invested` | `total_funds_invested` | fondi investiti |
| `change_in_equity` | `sources.equity` | fonti |
| `change_in_quasi_equity_items` | `sources.quasi_equity_items_total` | fonti |
| `change_in_net_financial_position` | `sources.net_financial_position.total` | fonti |
| `change_in_debt_like_items` | `sources.debt_like_items_total` | fonti |
| `change_in_total_sources` | `sources.total_sources` | fonti |

- **Importi come restituiti.** Ogni variazione sottrae gli importi che i due esercizi
  restituiscono in `years`, dopo classificazioni, override, rettifiche e valori predefiniti,
  qualunque sia la forma di ciascun esercizio. Una sola sottrazione degli
  importi mostrati, nell'unità degli importi: esatta ogni volta che un decimale contiene la
  differenza, altrimenti arrotondata una sola volta (vedi [Accuratezza](#accuratezza)).
- **Segno.** Una variazione ha il segno della differenza stessa: positiva quando l'importo
  dell'esercizio successivo è maggiore. `change_in_operating_working_capital` è positiva per un
  aumento, il segno di `change_in_net_working_capital` di
  [`dcf.free_cash_flows`](dcf-free-cash-flows.md); `change_in_net_financial_position` è
  positiva per un maggiore indebitamento netto; `change_in_operating_provisions` è positiva per
  un aumento dei fondi, che la costruzione del flusso di cassa operativo somma.
- **Nessuna derivazione tra variazioni.** Ogni variazione è calcolata dai suoi due importi, mai
  come somma di altre variazioni. Le identità Δ capitale investito = Δ operating fixed assets +
  Δ operating working capital − Δ operating provisions, Δ total funds invested = Δ capitale
  investito + Δ attività non operative e Δ total sources = Δ patrimonio netto + Δ quasi-equity
  items + Δ posizione finanziaria netta + Δ debt-like items valgono perché valgono in ogni
  esercizio; non completano mai una variazione non calcolata.
- **Calcolo sui dati disponibili.** Quando un importo di uno dei due esercizi è `null`, la
  variazione è `null` ed è elencata in `diagnostics.not_computed` a
  `/value/changes/<p>/<field>`, con il codice di motivo, gli input mancanti e i valori ammessi di
  quell'importo. Quando entrambi gli importi sono `null`, il motivo è `not_applicable` se uno dei
  due lo è, altrimenti `choice_required` se uno dei due lo è, altrimenti `missing_input`; ogni
  insieme di `missing_any_of` unisce un insieme dell'esercizio precedente a uno dell'esercizio
  successivo, in quest'ordine, e `permitted` elenca ogni classificazione una sola volta. Una
  variazione i cui due importi sono calcolati ma la cui differenza supera l'intervallo dei
  decimali (circa 7,9 × 10^28) è `null` con il motivo `out_of_range`, che indica come input da
  modificare gli stati patrimoniali dei due esercizi; il resto del risultato è restituito.
- **Verifica delle fonti.** Per ogni coppia, `diagnostics.checks` elenca
  `change_in_funds_invested_equals_change_in_sources` a `/value/changes/<p>`, senza pointer:
  `reconciled` quando entrambe le variazioni sono calcolate, `not_checked` altrimenti. In ogni
  esercizio i fondi investiti sono uguali alle fonti, quindi una differenza è un difetto
  (`FM-E012`). Come ogni lista di verifiche, sono in ordine di pointer, quindi le verifiche delle
  coppie precedono quelle degli esercizi.
- **Esercizi diversi.** Una coppia i cui esercizi differiscono per forma (uno civilistico, uno
  riclassificato), per schema, per un override fornito in entrambi gli esercizi con valori
  diversi (confrontati per valore: `25000` è uguale a `25000.00`), o per un override o una
  rettifica presenti in un solo esercizio è calcolata allo stesso modo. Una convenzione indica la
  differenza: gli override che differiscono tra i due esercizi, poi gli override e le rettifiche
  che si applicano a un solo esercizio, ciascuno con il suo esercizio, e che ogni variazione ne
  include l'effetto.
- **Investimenti (capital expenditure)** non sono stimati dalle variazioni: cessioni,
  svalutazioni e rivalutazioni non sono negli aggregati.

Ogni variazione calcolata ha un passo in `explain`, dopo i passi di ogni esercizio, con
etichetta "Change in <amount> (<earlier> to <later>)" e i due importi sostituiti; un esercizio è
indicato dalla sua etichetta, o dalla sua data se non ne ha.

Esempio (golden case `changes-two-years`, l'impresa dell'esempio seguente nel 2023 e nel 2024,
con una cassa operativa minima di 40000 e 70000): l'operating working capital di 720000 nel 2023
e di 1430000 nel 2024 dà `change_in_operating_working_capital` 710000; la posizione finanziaria
netta di 750000 e 1490000 dà `change_in_net_financial_position` 740000; total funds invested e
total sources variano entrambi di 1640000, quindi la relazione è `reconciled`.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [
        {
            "label": "2024",
            "date": "2024-12-31",
            "statutory": {
                "balance_sheet": {
                    "subscribed_capital_unpaid": "0",
                    "intangible_assets": {"total": "120000"},
                    "tangible_assets": {"total": "900000"},
                    "financial_fixed_assets": "150000",
                    "inventories": "400000",
                    "receivables": {"total": "950000", "beyond_one_year": "50000", "trade": "800000"},
                    "current_financial_assets": "60000",
                    "cash": "240000",
                    "prepayments_and_accrued_income": {"total": "30000"},
                    "equity": {"total": "900000"},
                    "provisions": {"total": "70000", "of_which_derivative_liabilities": "10000"},
                    "employee_severance_indemnity": {"total": "180000"},
                    "payables": {
                        "total": "1650000",
                        "beyond_one_year": "600000",
                        "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
                        "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"},
                        "trade": "500000",
                    },
                    "accruals_and_deferred_income": {"total": "50000"},
                }
            },
        }
    ],
    treatments={
        "financial_fixed_assets": "non_operating",
        "shareholder_loans": "financial_debt",
        "derivative_liabilities": "financial_liability",
    },
)
bs = r.years[0]["balance_sheet"]
assert bs["operating"]["invested_capital"] == Decimal("1460000")  # 1020000 + 680000 − 240000
assert bs["non_operating_assets_total"] == Decimal("150000")
nfp = bs["sources"]["net_financial_position"]
assert nfp["total"] == Decimal("710000")  # 1000000 − 240000 − 60000 + 10000
assert (nfp["current"], nfp["non_current"]) == (Decimal("100000"), Decimal("610000"))
assert bs["total_funds_invested"] == bs["sources"]["total_sources"] == Decimal("1610000")
```

Il conto economico della stessa impresa (forma ordinaria, art. 2425):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [
        {
            "label": "2024",
            "statutory": {
                "income_statement": {
                    "revenue": "5000000",
                    "change_in_product_inventories": "40000",
                    "own_work_capitalised": "10000",
                    "other_revenue_and_income": "50000",
                    "purchases": "2200000",
                    "services": "1244000",
                    "use_of_third_party_assets": "150000",
                    "personnel_costs": "1000000",
                    "depreciation_and_write_downs": {
                        "depreciation_and_amortisation": "180000",
                        "write_downs_of_fixed_assets": "20000",
                        "write_downs_of_receivables": "15000",
                    },
                    "change_in_raw_material_inventories": "-30000",
                    "provisions_for_risks": "10000",
                    "other_provisions": "5000",
                    "other_operating_expenses": "40000",
                    "income_from_equity_investments": "12000",
                    "other_financial_income": "3000",
                    "interest_and_other_financial_charges": "60000",
                    "exchange_gains_and_losses": "-1000",
                    "revaluations_of_financial_assets": "2000",
                    "write_downs_of_financial_assets": "8000",
                    "income_taxes": "64000",
                    "profit_or_loss_for_the_year": "150000",
                }
            },
        }
    ]
)
inc = r.years[0]["income_statement"]
assert inc["ebitda"] == Decimal("496000")  # 5100000 − 3604000 − 1000000
assert inc["operating_profit"] == Decimal("266000")  # 496000 − (180000 + 20000) − (10000 + 5000 + 15000)
assert inc["investing_result"] == Decimal("9000")  # 12000 + 3000 + 2000 − 8000
assert inc["profit_before_financing_and_taxes"] == Decimal("275000")
assert inc["net_income"] == Decimal("150000")  # voce 21
assert inc["reconciliations"]["operating_profit"]["start"] == Decimal("266000")  # A − B
```

Due esercizi in migliaia di euro, forniti dal più recente come li espone un bilancio depositato,
ciascuno con la sua data; una rettifica è una voce per esercizio, identificata da quella data;
`financial_debt` è scritto come un solo numero, il suo totale:

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [
        {
            "label": "2024",
            "date": "2024-12-31",
            "statutory": {
                "balance_sheet": {
                    "financial_fixed_assets": "0",
                    "current_financial_assets": "0",
                    "cash": "240",
                    "payables": {"financial_debt": "900", "shareholder_loans": "0"},
                }
            },
        },
        {
            "label": "2023",
            "date": "2023-12-31",
            "statutory": {
                "balance_sheet": {
                    "financial_fixed_assets": "0",
                    "current_financial_assets": "0",
                    "cash": "200",
                    "payables": {"financial_debt": "1000", "shareholder_loans": "0"},
                }
            },
        },
    ],
    adjustments=[
        {"kind": "operating_cash", "date": "2024-12-31", "label": "Till cash",
         "reason": "Cash needed to run the business", "amount": "40"},
        {"kind": "operating_cash", "date": "2023-12-31", "label": "Till cash",
         "reason": "Cash needed to run the business", "amount": "30"},
    ],
    amounts_unit="thousands",
)
assert [y["label"] for y in r.years] == ["2023", "2024"]  # ordine cronologico
assert [y["input_pointer"] for y in r.years] == ["/years/1", "/years/0"]  # come forniti
assert r.value["amounts_unit"] == "thousands"  # riportata, mai applicata
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
assert nfp["total"] == Decimal("830")  # 1000 − (200 − 30)
assert r.years[0]["adjustments_applied"][0]["input_pointer"] == "/adjustments/1"
assert nfp["composition"][0]["source_pointer"] == "/years/1/statutory/balance_sheet/payables/financial_debt"
```

Un finanziamento fruttifero della controllante compreso nei debiti verso controllanti (D.11),
spostato nei debiti finanziari lordi oltre l'esercizio successivo con una rettifica
`intercompany_financing` (issue #245):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": {"total": "1600000", "to_parents": "120000",
            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": "0"}}}}],
    adjustments=[{"kind": "intercompany_financing", "label": "Loan from the parent company",
        "reason": "Interest-bearing loan, repayable in 2027", "counterparty": "parents",
        "maturity": "beyond_one_year", "amount": "80000"}],
)
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
assert nfp["total"] == Decimal("680000")  # 900000 + 80000 − 240000 − 60000
assert nfp["position"]["gross_debt"] == Decimal("980000")
checks = {c["id"]: c["status"] for c in r.checks}
assert checks["intercompany_financing_within_group_payables"] == "reconciled"
```

Una perdita su cambi una tantum di 3000 dentro un utile netto su cambi di 1000 (utili su cambi
5000, perdite 4000), spostata nelle componenti non ricorrenti con un importo negativo (issue
#251):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"income_statement": {
        "interest_and_other_financial_charges": "60000", "exchange_gains_and_losses": "1000",
        "exchange_gains": "5000", "exchange_losses": "4000"}}}],
    adjustments=[{"kind": "non_recurring", "label": "Loss on a one-off contract",
        "reason": "Hedge closed early (art. 2427 n. 13)",
        "aggregate": "exchange_gains_and_losses", "amount": "-3000"}],
)
inc = r.years[0]["income_statement"]
assert inc["non_recurring_result"] == Decimal("-3000")
assert inc["financing_result"] == Decimal("-56000")  # C17-bis caratteristico 4000 − C17 60000
```

La vista ESMA di un esercizio che fornisce solo ciò che serve alla posizione finanziaria netta
(issue #267):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": {"financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": "0"}}}}],
    net_financial_position_views=["esma"],
)
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
esma = nfp["esma_view"]
assert (esma["liquidity"], esma["current_financial_indebtedness"]) == (Decimal("300000"), Decimal("350000"))
assert esma["total_financial_indebtedness"] == nfp["total"] == Decimal("600000")
assert esma["reconciliation"]["lines"] == []
```

Lo stesso esercizio con debiti verso soci per finanziamenti fruttiferi di 100000, di cui 50000
oltre l'esercizio successivo, collocati come debito finanziario in entrambe le viste:

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": {"financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"}}}}}],
    {"shareholder_loans": "financial_debt"},
    net_financial_position_views=["esma"],
    esma_placements={"shareholder_loans": "financial_debt"},
)
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
esma = nfp["esma_view"]
assert esma["current_financial_indebtedness"] == Decimal("400000")  # 350000 + 50000
assert esma["total_financial_indebtedness"] == nfp["total"] == Decimal("700000")
```

## Input

| Campo | Significato | Predefinito |
| --- | --- | --- |
| `years` | Uno o più esercizi, in qualsiasi ordine; restituiti in ordine cronologico | obbligatorio |
| `years[].label` | Nome dell'esercizio | nessuno |
| `years[].date` | Data di chiusura (ISO 8601); obbligatoria per ogni esercizio quando ce n'è più di uno | nessuno per un solo esercizio |
| `years[].statutory` | `layout` (riportato), `balance_sheet`, `income_statement` | questo oppure `reclassified` |
| `years[].reclassified` | `balance_sheet`, `income_statement` con i totali dell'Appendice B | questo oppure `statutory` |
| `years[].treatment_overrides` | Un'altra destinazione, o una ripartizione per importi, di B.III o dei debiti verso soci per finanziamenti per quell'esercizio | nessuno |
| `treatments` | Destinazioni indicate una volta per la chiamata | si veda [Classificazioni](#classificazioni) |
| `adjustments` | Rettifiche etichettate dell'Appendice C, una voce per rettifica ed esercizio, identificata dalla `date` dell'esercizio | nessuna |
| `amounts_unit` | Unità di ogni importo: `units`, `thousands` o `millions` della valuta del bilancio; riportata, mai applicata | nessuna; il risultato indica che nessuna unità è stata dichiarata |
| `net_financial_position_views` | Viste restituite oltre alla posizione finanziaria netta funzionale: `esma` (la tabella ESMA, righe da A a M), ciascuna al più una volta | nessuna: solo la vista funzionale |
| `esma_placements` | La riga ESMA di `shareholder_loans` e `intercompany_financing` (`financial_debt` o `non_current_trade_and_other_payables`), e di `derivative_liabilities`, `accrued_interest` e `tax_instalments` (`financial_debt`, `non_current_trade_and_other_payables`, non per i ratei per interessi, o `excluded`); solo con la vista ESMA | nessuna: una voce diversa da zero senza collocazione lascia le sue righe `choice_required` |

Gli importi sono nelle unità di valuta del bilancio, mai scalati, come esposti negli schemi
civilistici; `amounts_unit` indica di quale unità si tratta, e nessun importo ne dipende. Un nodo
con un totale e delle parti (`intangible_assets`, `tangible_assets`, `receivables`,
`prepayments_and_accrued_income`, `equity`, `provisions`, `employee_severance_indemnity`,
`payables` con `financial_debt` e `shareholder_loans`, `accruals_and_deferred_income`,
`depreciation_and_write_downs`, e nella forma riclassificata `operating_working_capital` e
`net_financial_position`) può essere fornito come un solo decimale, letto come il suo `total`;
errori, diagnostica e `aggregate_pointer` indicano allora il nodo come inviato, e le due
scritture danno lo stesso `meta.input_hash`. Una parte di un nodo fornito come un solo decimale
è comunque indicata dal suo puntatore dentro il nodo, in `meta.defaults_applied` e in
`missing_any_of` (`/.../receivables/beyond_one_year`); per fornire quella parte, scrivere il nodo
come oggetto. Un `beyond_one_year` non è necessario quando l'importo del suo nodo è zero: entrambe
le parti sono allora zero; fornito oltre un importo pari a zero, è `FM-E026` (emendamento J).
`payables.financial_debt`, `payables.shareholder_loans` e `payables.trade` non sono necessari
quando `payables.total` è zero, né `receivables.trade` quando `receivables.total` è zero: sono
allora zero (emendamento K). Gli importi sono zero o più, salvo
le voci con segno (patrimonio netto A.VI-A.IX e il suo totale, A.X zero o negativa; A2 e A3,
B11, C17-bis, voci 20 e 21 e i totali che le contengono; i totali della forma riclassificata
definiti come differenze).

### Stato patrimoniale civilistico (Appendice A.1)

| Riferimento | Campo | Destinazione | Scelta |
| --- | --- | --- | --- |
| Attivo A | `subscribed_capital_unpaid` (o compresa in C.II); zero se non fornita | dedotta dal patrimonio netto | fissa |
| B.I | `intangible_assets` (`total`, oppure `gross` e `accumulated`) | operating fixed assets | predefinita |
| B.II | `tangible_assets` (`total`, oppure `gross` e `accumulated`) | operating fixed assets | predefinita |
| B.III | `financial_fixed_assets` | operativa, non operativa o attività finanziaria | classificazione |
| C.I | `inventories` | operating working capital | fissa |
| C.II | `receivables` (`beyond_one_year`, `trade` e le parti comprese) | operating working capital | predefinita |
| C.III | `current_financial_assets` | PFN, altra attività finanziaria | predefinita |
| C.III.5 | `hedging_derivative_assets_within_current_financial_assets`, compresi in C.III; nessuno escluso se non forniti | PFN, componente corrente propria; fuori dalla riga C dell'ESMA | fissa |
| C.IV | `cash` | PFN, disponibilità liquide | predefinita |
| Attivo D | `prepayments_and_accrued_income` (o compresa in C.II) | operating working capital | predefinita |
| Passivo A | `equity` (`total`, oppure A.I `share_capital`, A.II `share_premium`, A.III `revaluation_reserves`, A.IV `legal_reserve`, A.V `statutory_reserves`, A.VI `other_reserves`, A.VII `cash_flow_hedge_reserve`, A.VIII `retained_earnings`, A.IX `profit_or_loss_for_the_year`, A.X `negative_reserve_for_own_shares`) | patrimonio netto | fissa |
| B | `provisions` (`of_which_derivative_liabilities`, `beyond_one_year`) | operating provisions | predefinita |
| B, derivati | `provisions.of_which_derivative_liabilities`; assente se non fornita | PFN (non corrente) oppure operating provisions | classificazione |
| C | `employee_severance_indemnity` | operating provisions | predefinita |
| D, debiti finanziari | `payables.financial_debt` | PFN, debiti finanziari lordi | fissa |
| D, debiti verso soci per finanziamenti | `payables.shareholder_loans` | debiti finanziari lordi oppure quasi-equity | classificazione |
| D, resto | `payables` al netto delle parti sopra (`trade`; `to_subsidiaries` D.9, `to_associates` D.10, `to_parents` D.11, `to_sister_companies` D.11-bis, ciascuna entro il totale) | operating working capital; una parte finanziaria nei debiti finanziari lordi tramite `intercompany_financing` | predefinita |
| E | `accruals_and_deferred_income` (o compresa in D) | operating working capital | predefinita |

I totali `fixed_assets` (B), `current_assets` (C), `total_assets` e
`total_liabilities_and_equity` sono facoltativi e verificati; quando sono forniti, il blocco degli
importi correnti e non correnti li usa al posto delle componenti mancanti.

### Stato patrimoniale riclassificato (Appendice B.1)

`operating_fixed_assets`, `operating_working_capital` (`total` oppure `trade_receivables`,
`inventories`, `other_operating_assets`, `trade_payables`, `other_operating_liabilities`),
`operating_provisions`, `invested_capital`, `non_operating_assets` (importi etichettati),
`total_funds_invested`, `equity`, `quasi_equity_items`, `net_financial_position` (`total`,
`position` nel tipo di SPEC-0007, con le `other_items` non fornite pari al valore predefinito
`[]`, elencato in `meta.defaults_applied`; `current`, `non_current`), `debt_like_items` (il tipo di
`dcf.fcff`, con `measurement_basis`) e `total_sources`. Ogni totale che la sua formula consente
è derivato da ciò che è fornito; un totale fornito è verificato rispetto al valore derivato. Il
totale della posizione finanziaria netta è, in quest'ordine, il totale fornito, il totale di
`position`, oppure `current` + `non_current`; in quest'ultimo caso la relazione sulle scadenze
non è verificata, perché confronterebbe il totale con sé stesso. Classificazioni e rettifiche
non si applicano a un esercizio riclassificato: fornire i totali già rettificati.

`current_non_current` è facoltativo, con i campi del blocco del risultato: `fixed_assets`,
`current_assets`, `inventories`, `cash`, `total_assets`, `current_liabilities` e
`non_current_liabilities`, ciascuno zero o più. Ogni output del blocco è calcolato dagli importi
forniti: il totale attivo è derivato come immobilizzazioni + attivo corrente quando non è
fornito, e verificato rispetto a essi quando è fornito; le rimanenze sono tratte da
`operating_working_capital.inventories` quando non sono fornite, e verificate rispetto a queste
quando sono forniti entrambi. Una parte mancante è elencata in `diagnostics.not_computed` con
`missing_input`. Senza il blocco, i suoi output sono elencati con `missing_input` e il pointer del
blocco, `/years/<i>/reclassified/balance_sheet/current_non_current`. La composizione della
posizione finanziaria netta richiede la forma civilistica: in un esercizio riclassificato è
elencata come `not_applicable`, senza un pointer da fornire, e una convenzione lo indica.

### Conto economico civilistico (Appendice A.2)

| Riferimento | Campo | Livello | Scelta |
| --- | --- | --- | --- |
| A1 | `revenue` | valore della produzione | fissa |
| A2, A3 | `change_in_product_inventories` (con segno, positiva per un aumento) | valore della produzione | fissa |
| A4 | `own_work_capitalised` | valore della produzione | fissa |
| A5 | `other_revenue_and_income` | valore della produzione, parte caratteristica | predefinita |
| B6, B11 | `purchases`, `change_in_raw_material_inventories` (con segno, positiva per una diminuzione) | value added (`materials_consumed`) | fissa |
| B7, B8 | `services`, `use_of_third_party_assets` | value added | fissa |
| B9 | `personnel_costs` | MOL | fissa |
| B10 a, b | `depreciation_and_write_downs.depreciation_and_amortisation` (oppure `value_adjustments_of_fixed_assets`, B10 a-c, al netto di B10 c) | ammortamenti | fissa |
| B10 c | `depreciation_and_write_downs.write_downs_of_fixed_assets` | ammortamenti, oppure investing result con la classificazione `investing` | predefinita |
| B10 d | `depreciation_and_write_downs.write_downs_of_receivables` | other charges below EBITDA, oppure investing result con la classificazione `investing` | predefinita |
| B12, B13 | `provisions_for_risks`, `other_provisions` | reddito operativo | fissa |
| B14 | `other_operating_expenses` | value added, parte caratteristica | predefinita |
| C15 | `income_from_equity_investments` | investing result; income from operating investments quando B.III è interamente `operating` (P2) | segue B.III |
| C16 | `other_financial_income` | investing result | fissa |
| C17, C17-bis | `interest_and_other_financial_charges`, `exchange_gains_and_losses` (con segno, positiva per un utile netto); `exchange_gains` ed `exchange_losses` facoltativi, compresi in C17-bis, zero o più | financing result | fissa |
| D18, D19 | `revaluations_of_financial_assets`, `write_downs_of_financial_assets` | investing result | fissa |
| 20, 21 | `income_taxes` (con segno), `profit_or_loss_for_the_year` (con segno) | imposte come fornite; verifica | fissa |

I totali `value_of_production` (A), `costs_of_production` (B), il `total` di B10,
`difference_between_value_and_costs_of_production` (A − B), `financial_income_and_charges` (C),
`value_adjustments_of_financial_assets` (D) e `profit_before_tax` sono facoltativi, con segno e
verificati. Il totale A sostituisce le sue voci nel valore della produzione, e il totale D le
voci D18 e D19 nell'investing result, quando le voci non sono fornite.

### Conto economico riclassificato (Appendice B.2)

`revenue`, `value_of_production`, `purchases`, `materials_consumed`, `value_added`,
`external_costs`, `personnel_costs`, `ebitda`, `depreciation_and_amortisation`,
`other_charges_below_ebitda`, `income_from_operating_investments`, `operating_profit`,
`investing_result`, `profit_before_financing_and_taxes`, `non_recurring_result`,
`financing_result`, `interest_and_other_financial_charges`, `profit_before_tax`,
`income_taxes` e `net_income`, tutti facoltativi. MOL (value added − costi per il personale),
reddito operativo aziendale (reddito operativo + investing result), risultato prima delle
imposte e utile netto sono derivati quando non forniti e verificati in modo esatto quando
forniti, e così il value added (valore della produzione − `external_costs`) e il reddito
operativo (MOL − ammortamenti − `other_charges_below_ebitda` +
`income_from_operating_investments`), con `external_costs` (con segno),
`other_charges_below_ebitda` e `income_from_operating_investments` (zero o più) definiti come
nella forma civilistica (E1, E2, P2); per ottenere il reddito operativo derivato, fornire
`income_from_operating_investments`, zero se non ve ne sono. Le
riconciliazioni con A − B richiedono la forma civilistica e sono elencate in `diagnostics.not_computed`
senza un pointer da fornire.

## Classificazioni

Indicate una volta in `treatments` e applicate a ogni esercizio in forma civilistica. Lo schema
di input pubblica il valore predefinito delle due classificazioni delle svalutazioni,
`"default": "operating"`. Una classificazione è necessaria solo quando il suo aggregato è fornito e diverso da zero; quando è
necessaria e manca, gli output che dipendono dall'aggregato non sono calcolati e `diagnostics.not_computed`
indica la classificazione e le destinazioni ammesse.

| Classificazione | Valori | Predefinito |
| --- | --- | --- |
| `financial_fixed_assets` | `operating`, `non_operating`, `financial_asset` | nessuno |
| `shareholder_loans` | `financial_debt`, `quasi_equity` | nessuno |
| `derivative_liabilities` | `financial_liability`, `operating_provision` | nessuno |
| `write_downs_of_receivables` | `operating` (B10 d negli other charges below EBITDA), `investing` (B10 d nell'investing result) | `operating`, elencata ogni volta che un esercizio civilistico fornisce il conto economico |
| `write_downs_of_fixed_assets` | `operating` (B10 c negli ammortamenti), `investing` (B10 c nell'investing result) | `operating`, elencata ogni volta che un esercizio civilistico fornisce il conto economico |

I `treatment_overrides` di un esercizio accettano solo `financial_fixed_assets` e
`shareholder_loans`, come `{"destination": ...}` oppure
`{"split": [{"destination", "amount", "label"}, ...]}` con parti che sommano all'aggregato
dell'esercizio. Una parte dei debiti verso soci per finanziamenti classificata come debito
finanziario può indicare il suo `beyond_one_year`, non superiore alla parte; una parte
`quasi_equity` non può (`FM-E001`), perché non ha scadenza nella posizione finanziaria netta.
Quando ogni parte è debito finanziario con il suo `beyond_one_year`, la somma delle parti
esigibili oltre l'esercizio successivo è uguale a quella dei debiti verso soci; altrimenti la
relazione non è verificata, ma una somma già superiore è rifiutata (`FM-E026`).

## Rettifiche

Ogni rettifica è una voce per ciascun esercizio a cui si applica, con `kind` (che seleziona la
rettifica e i campi che richiede; lo schema di input descrive ogni valore), `date` (la data di
quell'esercizio), `label` e `reason` (non vuota, ripetuta nella voce di ogni esercizio), i campi
del suo tipo e `amount`. Un esercizio senza voce non ha quella rettifica. `kind`, `label` e
`date` identificano una voce: due voci con gli stessi tre sono `FM-E001` `duplicate`, e una
`date` che non corrisponde a nessun esercizio è `FM-E001` `enum`, con le date degli esercizi in
`expected`. Con un solo esercizio senza data, le voci omettono `date`. Un importo superiore a
quanto resta nella voce di origine è `FM-E026`.

| Tipo | Origine | Destinazione | Campi |
| --- | --- | --- | --- |
| `non_operating_asset` | B.I, B.II, C.II o C.III | attività non operative | `aggregate` |
| `financial_receivable` | C.II | PFN, altra attività finanziaria | `maturity` |
| `operating_cash` | disponibilità liquide della PFN | operating working capital | nessuno |
| `accrued_interest` | E | PFN, altra passività finanziaria | nessuno |
| `tax_instalments` | debiti D (resto) | debt-like items | `maturity` |
| `non_current_trade_payables` | debiti D (resto) | PFN, altra passività finanziaria | nessuno |
| `debt_like_provision` | B o C (operativi) | debt-like items | `aggregate`; `interest_cost` facoltativo (solo TFR) |
| `dividends_declared` | patrimonio netto | debt-like items | nessuno |
| `investing` | A5 o B14 | investing result | `aggregate`; `related_non_operating_asset` facoltativo (riportato) |
| `non_recurring` | A1, A5, B6, B7, B8, B9, B10 a e b, B10 c, B10 d, B12, B13, B14, C15, C16, C17, C17-bis (non A2 e A3, A4, B11, D18, D19, 20 o 21) | componenti non ricorrenti | `aggregate`; `amount` con segno per C17-bis |
| `intercompany_financing` | debiti D (resto), entro la voce che indica | PFN, debiti finanziari lordi | `counterparty` (`subsidiaries`, `associates`, `parents`, `sister_companies`), `maturity` |
| `lease` | scrittura doppia (sotto) | operating fixed assets, PFN, patrimonio netto; B8, B10, C17 | al posto di `amount`: `asset`, `liability`, `liability_current`, `prepayment`, `payments`, `depreciation`, `interest` |

Una rettifica `non_recurring` indica una parte di entità o incidenza eccezionale (art. 2427 n. 13,
OIC 12): esce dal suo aggregato e dai subtotali superiori ed entra nelle componenti non
ricorrenti. Una rettifica `investing` sposta proventi od oneri di un'attività non operativa (per
esempio l'affitto di un immobile non strumentale) da A5 o B14 all'investing result.

Una rettifica `intercompany_financing` sposta la parte finanziaria dei debiti verso un'impresa
del gruppo (per esempio un finanziamento fruttifero della controllante) nei debiti finanziari
lordi, corrente con `within_one_year` e non corrente con `beyond_one_year`. Il suo importo è
verificato rispetto a quanto resta del resto dei debiti D e, quando la voce che indica
(`payables.to_parents` per `parents`) è fornita, rispetto a quanto resta di quella voce
(`intercompany_financing_within_group_payables`, `not_checked` senza la voce, con una
convenzione). L'operating working capital e la posizione finanziaria netta crescono dello stesso
importo, quindi total funds invested resta uguale alle fonti.

Una parte `non_recurring` di C17-bis ha segno, positivo per una parte degli utili su cambi e
negativo per una parte delle perdite su cambi. Con `exchange_gains` ed `exchange_losses` noti
(forniti, o uno derivato da C17-bis e dall'altro), è verificata rispetto a quanto resta degli
utili o delle perdite, quindi si può spostare una perdita una tantum dentro un utile netto;
altrimenti ha il segno di quanto resta di C17-bis e al più la sua dimensione (`FM-E026`). Il
risultato prima delle imposte e l'utile netto non cambiano.

Una rettifica `lease` rappresenta un leasing con il metodo finanziario (OIC 12): il
bene entra negli operating fixed assets; il debito entra nei debiti finanziari lordi della
posizione finanziaria netta (decisione P3; ESMA32-382-1138 paragrafo 180), con la parte
`liability_current` corrente; il maxicanone
(`prepayment`) esce dalla voce D dell'attivo (la voce separata quando fornita, altrimenti la
parte esposta in C.II, che esce allora da C.II); bene − debito − maxicanone è l'effetto sul
patrimonio netto, aggiunto al patrimonio netto con la sua formula nell'explain. Nel conto
economico i canoni escono da B8, l'ammortamento si aggiunge agli ammortamenti e gli interessi a
C17. Non sono calcolate imposte differite, quindi il risultato prima delle imposte e l'utile
netto differiscono dagli importi civilistici per canoni − ammortamento − interessi: canoni e
ammortamento sono righe di entrambe le riconciliazioni con A − B, gli interessi sono nel
financing result. Ogni importo spostato è elencato in `adjustments_applied` con la sua
`line`.

## Output

`years` è in ordine cronologico. Per esercizio: `label`, `date`, `input_pointer` (la posizione
dell'esercizio nell'input, `/years/<i>`), `form`, `layout`, poi:

| Campo | Significato |
| --- | --- |
| `balance_sheet.operating` | `operating_fixed_assets`, `operating_working_capital`, `trade_working_capital`, `operating_provisions`, `invested_capital` |
| `balance_sheet.non_operating_assets` | Importi etichettati nel tipo di `dcf.fcff`, esclusi dal capitale investito; con il loro totale |
| `balance_sheet.sources.debt_like_items` | Ogni `{label, value, measurement_basis, basis_note}` del bridge di `dcf.fcff`: `measurement_basis` `book_value` (il valore contabile), `basis_note` `null`, perché il valore contabile non richiede una nota |
| `balance_sheet.total_funds_invested` | Capitale investito + attività non operative |
| `balance_sheet.sources` | `equity`, `quasi_equity_items`, `net_financial_position`, `debt_like_items` (al valore contabile), `rounding_difference` (differenza da arrotondamento, sempre presente, normalmente 0; vedi [Accuratezza](#accuratezza)), `total_sources` |
| `balance_sheet.sources.net_financial_position` | `position` (tipo di SPEC-0007), `total`, `current`, `non_current`, `composition` per origine; `esma_view` quando richiesta (si veda [ESMA view](#formula)) |
| `balance_sheet.excess_cash` | C.IV al netto della liquidità operativa |
| `current_non_current` | `fixed_assets`, `current_assets`, `inventories`, `cash`, `total_assets` (al netto della voce A), `current_liabilities`, `non_current_liabilities`; dai totali B, C e dal totale attivo quando forniti |
| `income_statement` | I livelli dell'Appendice B.2 (si veda [Formula](#conto-economico-appendice-b2)), `ebitda_definition` e `reconciliations`; le voci che portano il nome di una voce civilistica (`revenue`, `purchases`, `materials_consumed`, `personnel_costs`, `depreciation_and_amortisation`, `interest_and_other_financial_charges`) sono importi della parte caratteristica, dopo le rettifiche |
| `assignments` | Ogni aggregato fornito: riferimento, `aggregate_pointer`, importo, destinazione, origine (`mapping` o `analyst`) |
| `adjustments_applied` | Ogni rettifica dell'esercizio: `input_pointer` (la sua voce, `/adjustments/<k>`), `kind` (uno dei tipi di [Rettifiche](#rettifiche)), etichetta, importo, motivo, origine (`source_pointer`), destinazione; per un leasing, una voce per importo con la sua `line` (`asset`, `liability`, `prepayment`, `equity_effect`, `payments`, `depreciation`, `interest`), e `interest_cost` per la rivalutazione del TFR considerato debt-like. Una parte di una C17-bis ricavata dalle sue parti indica come origine `exchange_gains` (un utile) o `exchange_losses` (una perdita) |

Alla radice, accanto a `years`, `changes` contiene una voce per ogni coppia di esercizi
consecutivi (si veda [Variazioni tra esercizi](#variazioni-tra-esercizi)), vuota per un solo
esercizio, e `amounts_unit` riporta l'unità fornita, `null` se non è stata fornita. I pointer nell'input mantengono le posizioni fornite (`/years/<i>`); i pointer nel
risultato usano le posizioni cronologiche (`/value/years/<k>`).

I controlli e gli output non calcolati non sono in `value` (versione 2, SPEC-0012): sono nel
blocco `diagnostics` del risultato.

| Campo | Significato |
| --- | --- |
| `diagnostics.checks` | Ogni relazione di ogni coppia di esercizi, a `/value/changes/<p>` in ordine di coppia, poi ogni relazione di ogni esercizio: `{"id", "status", "pointer", "pointers"}`, `status` `reconciled` o `not_checked`, `pointer` il blocco (`/value/changes/<p>`, oppure il blocco dell'esercizio nella sua posizione cronologica, `/value/years/<k>`), `pointers` gli input dei due lati (nessuno per una coppia); in ordine di pointer, poi di identificativo |
| `diagnostics.not_computed` | Ogni output non calcolato, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`, in ordine di pointer: `missing_input` con gli input mancanti in `missing_any_of`, un insieme per ogni modo di calcolare l'output, il totale fornito prima delle sue parti (in un esercizio riclassificato, anche il blocco degli importi correnti e non correnti quando non è fornito); `choice_required` per una classificazione mancante, con `permitted` `[{"pointer", "values"}]` (la classificazione e le destinazioni ammesse); `not_applicable` per un output che la forma fornita non può dare (la composizione della posizione finanziaria netta di un esercizio riclassificato); una variazione tra esercizi non calcolata a `/value/changes/<p>/<field>`, con le voci degli importi di cui ha bisogno |

| Output | Alimenta |
| --- | --- |
| `net_financial_position.position` | `net_financial_position` di `dcf.fcff` e di `ratios.capital_structure` |
| `non_operating_assets` | `non_operating_assets` di `dcf.fcff` |
| `debt_like_items` | `debt_like_items` di `dcf.fcff` |
| `current_non_current` | `ratios.liquidity` e `ratios.capital_structure` |
| `invested_capital` | `invested_capital` di `ratios.profitability` |
| `operating_profit` | `ebit` di `dcf.free_cash_flows`; `ebit` di `ratios.profitability` per il ROI sul capitale investito (le attività non operative entrano nel bridge al loro valore e sono escluse dal capitale investito) |
| `profit_before_financing_and_taxes` | `ebit` di `ratios.debt_service` (coperture degli oneri finanziari) e di `ratios.profitability` per il ROA sul totale attivo |
| `depreciation_and_amortisation` | `depreciation_and_amortisation` di `dcf.free_cash_flows` |
| `changes[p].change_in_operating_working_capital` | `change_in_net_working_capital` di `dcf.free_cash_flows` per l'esercizio successivo della coppia, senza modifiche: entrambe sono positive per un aumento |
| `revenue`, `ebitda` con `ebitda_definition`, `net_income` | `ratios.profitability`; `ebitda` anche `ratios.debt_service` |
| `interest_and_other_financial_charges` | `interest` di `ratios.debt_service` |
| `purchases` | `purchases` di `ratios.working_capital`; `cost_of_sales` non è restituito (Decision 13): un conto economico per natura non lo contiene |

## Valori predefiniti

Ogni valore predefinito è elencato in `meta.defaults_applied` e in `explain.conventions`
nell'ordine dell'input: una visita in profondità dell'input, nell'ordine dei campi dello schema
di input (prima gli esercizi, in ciascuno lo stato patrimoniale prima del conto economico, poi
`treatments`), la stessa regola per ogni metodo ([tracciabilità del
calcolo](../concepts/audit-trail.md)). I valori predefiniti sono:

- per esercizio, ogni aggregato civilistico fornito la cui destinazione è una predefinita
   dell'Appendice A (B.I, B.II, C.II, C.III, C.IV, voce D dell'attivo, fondi per rischi e oneri B,
   trattamento di fine rapporto C, debiti D, voce E del passivo; poi A5 verso
   `value_of_production`, B14 verso `external_costs`, B10 c verso
   `depreciation_and_amortisation` e B10 d verso `other_charges_below_ebitda`, ciascuna finché la
   sua classificazione non è fornita): `pointer` è il pointer della voce,
   `value` la destinazione, e la convenzione riporta "assigned to". Un aggregato è fornito quando
   è fornito il suo importo: un nodo che ne contiene solo una parte (per esempio
   `receivables.trade`) non basta;
- `treatments.write_downs_of_receivables` e `treatments.write_downs_of_fixed_assets`,
   `operating` se non fornite, ciascuna elencata ogni volta che un esercizio civilistico fornisce
   il conto economico, perché decidono che cosa è calcolato (decisione A4 del 2026-11-09, che
   modifica F1); quando una di queste classificazioni predefinite colloca una B10 c o una B10 d
   diversa da zero, l'avvertenza `FM-W015` in `diagnostics.warnings`, al pointer della
   classificazione, indica il valore predefinito e il subtotale che sposta (ADR 0014, test 4 di
   ammissione dei valori predefiniti).
Le destinazioni fisse non sono valori predefiniti e non sono elencate, né lo sono le voci
considerate pari a zero perché non fornite ([Calcolo sui dati
disponibili](#calcolo-sui-dati-disponibili)): ciascuna è indicata in una convenzione del suo
esercizio (decisione L1 del 2026-12-23).

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Predefinito |
| --- | --- | --- |
| Esercizi | ordinati per `date`, in qualsiasi ordine forniti, e restituiti in ordine cronologico con le loro posizioni nell'input; esercizi consecutivi a distanza di un esercizio: stesso mese e giorno un anno solare dopo, 28 febbraio dopo 29 febbraio, oppure entrambe fine mese (28 febbraio 2023, 29 febbraio 2024) | l'unico ordine; una riga elenca le date e le loro posizioni nell'input |
| Unità degli importi | `units`, `thousands` o `millions`, riportata; nessun importo è scalato | nessuna; la riga indica che nessuna unità è stata dichiarata |
| Input mancante | output nullo, elencato in `diagnostics.not_computed` | mai zero, mai un errore |
| Verifiche | su valori esatti, ogni lato la somma esatta degli importi forniti, solo quando entrambi i lati sono forniti | `not_checked` altrimenti |
| Schema | `ordinary`, `abridged`, `micro_entity` | riportato; nessun numero ne dipende |
| Fondi per rischi e oneri B, trattamento di fine rapporto C | operating provisions; debt-like items tramite rettifica | predefinito |
| Posizione finanziaria netta | C.III e tutta la C.IV all'interno; liquidità operativa esclusa tramite rettifica | predefinito |
| Debiti verso imprese del gruppo (D.9-D.11-bis) | operating working capital; parte finanziaria nei debiti finanziari lordi tramite `intercompany_financing`, con la sua scadenza | operating working capital, indicato |
| C17-bis in una rettifica `non_recurring` | parte con segno; entro gli utili o le perdite su cambi quando noti, altrimenti con il segno di C17-bis e al più la sua dimensione | fisso, indicato |
| Utili e perdite su cambi | con due tra C17-bis, utili e perdite forniti, il terzo è derivato e indicato; una parte da sola non è usata, indicato | nessuno |
| Strumenti finanziari derivati attivi di copertura compresi in C.III | funzionale: componente corrente propria; ESMA: fuori dalla riga C, voce di riconciliazione | nessuno escluso se non forniti, indicato con la vista ESMA |
| Viste della posizione finanziaria netta | funzionale; `esma` aggiunta su richiesta | solo funzionale |
| Righe ESMA B; E ed F; I e J | B zero; E ed F esposte come G, I e J come loro somma, dichiarate in `not_separable` | fisso, indicato |
| Collocazione ESMA di debiti verso soci per finanziamenti, finanziamenti infragruppo, derivati passivi, ratei per interessi e imposte rateizzate | dichiarata dall'analista in `esma_placements`, indicata con il suo fondamento; un finanziamento in K per la parte oltre l'esercizio successivo | nessuna: le righe attendono (`choice_required`) |
| Voci del bridge | valore contabile, `book_value` | fisso |
| Correnti e non correnti | importi esigibili oltre l'esercizio successivo di C.II e D, letti come dodici mesi; fondi e trattamento di fine rapporto non correnti, ratei e risconti correnti, salvo che sia fornita la loro parte oltre l'esercizio; non modificati dalle rettifiche | predefinito, ciascuno riportato |
| Importo fornito pari a zero senza la parte oltre l'esercizio | entrambe le parti zero (una parte è zero o più e al massimo pari al suo importo); non è un valore predefinito, nulla in `meta.defaults_applied`; la verifica della parte resta `not_checked` | fisso, indicato per esercizio e per nodo (emendamento J) |
| Debiti finanziari, debiti verso soci per finanziamenti o debiti commerciali non forniti all'interno di debiti D forniti pari a zero; crediti commerciali non forniti all'interno di crediti C.II forniti pari a zero | zero, i debiti finanziari e i finanziamenti con entrambe le parti zero (le parti di un aggregato sono zero o più e al massimo pari all'aggregato); non è un valore predefinito, nulla in `meta.defaults_applied`; i finanziamenti non richiedono un trattamento | fisso, indicato per esercizio e per parte (emendamento K) |
| Voce A non fornita | zero, lo stesso importo per patrimonio netto e totale attivo | fisso, indicato per esercizio (D1, L1) |
| Parti "di cui" non fornite | assenti nel loro aggregato, anche quando l'aggregato non è fornito | fisso, indicato per esercizio e per parte (D2, L1) |
| Prospetto non fornito | ogni output di quel prospetto `null`, elencato; nessuno restituito pari a zero | fisso (L2) |
| C17-bis non fornita, entrambe le parti su cambi fornite | ricavata come utili − perdite, usata come se fornita in ogni livello e relazione | fisso, indicato (L3) |
| Derivati | passivi classificati come finanziari: non correnti nella posizione finanziaria netta; attivi secondo B.III (non correnti) o C.III (correnti) | fisso, indicato (D3) |
| A5, B14 | parte caratteristica; parti `investing` e non ricorrenti tramite rettifica | predefinito, elencato (Decision 7) |
| C15 | investing result; income from operating investments quando B.III è fornita, diversa da zero e interamente `operating` per l'esercizio; attende la classificazione di B.III quando C15 e B.III sono fornite e diverse da zero e la classificazione manca | segue B.III (P2, A3, D2-IS) |
| C16, D18, D19 | investing result | fisso |
| C17, C17-bis | financing result; C17-bis fornita o ricavata dalle sue parti | fisso |
| MOL | value added − costi per il personale, restituito come `ebitda_definition` | fisso (Decision 8) |
| Svalutazioni e rivalutazioni | D18, D19 nell'investing result; B10 c e B10 d `operating` (sotto il MOL) oppure `investing` | `operating`, elencato (Decision 17, E3, P1) |
| B10 a-c come importo unico | con B10 c `investing`: ammortamenti salvo che sia fornita la sua parte B10 c | fisso, indicato (Decision 8) |
| Rivalutazione del TFR (interest cost) | nei costi per il personale (B9); con il TFR debt-like e il suo `interest_cost`, nel financing result | in B9, indicato quando il TFR è debt-like (P2) |
| Leasing | come esposti; metodo finanziario tramite rettifica, senza imposte differite | come esposti (Decision 9) |
| Imposte | voce 20 come fornita; nessun calcolo di IRES, IRAP, imposte differite o NOPAT | fisso |
| Variazioni tra esercizi | importo dell'esercizio successivo − importo del precedente, come restituiti, con il segno dell'importo (positiva per un aumento; posizione finanziaria netta: maggiore indebitamento netto); una voce per coppia di esercizi consecutivi; lista vuota per un solo esercizio | fisso, indicato |
| Variazione non calcolata | `null`, elencata con il motivo, gli input mancanti e i valori ammessi degli importi di cui ha bisogno | mai zero, mai derivata da altre variazioni |
| Investimenti (capital expenditure) | non stimati dalle variazioni | fisso, indicato |
| Fondi investiti e fonti tra esercizi | Δ total funds invested = Δ total sources, elencata come relazione; una differenza è un difetto | fisso, indicato |
| Coppie diverse per forma, schema, override o rettifiche | calcolate dagli importi come restituiti; la differenza indicata per la coppia | fisso, indicato |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |
| Differenza da arrotondamento | l'utile netto e total sources portano la riga `rounding_difference`, l'importo che li rende uguali, come mostrati, alla voce 21 e a total funds invested; 0 salvo quando gli importi richiedono insieme più cifre di quante un decimale ne contenga | fissa, riportata |

## Verifiche

Ogni relazione è verificata in modo esatto quando entrambi i lati sono forniti: ogni lato è la
somma esatta degli importi forniti, mai una somma arrotondata al tipo decimale, quindi un
bilancio coerente non è mai rifiutato e due lati che differiscono, di qualunque importo, sono
sempre rifiutati, senza tolleranza. `FM-E026` riporta i due importi, ciascuno il valore esatto
del suo lato arrotondato una sola volta, la differenza esatta arrotondata una sola volta (mai
0), i pointer e la correzione. Ogni
relazione di ogni esercizio è verificata prima che la chiamata restituisca un errore, così una
chiamata segnala ogni incongruenza tra totali e parti, ciascuna come voce di `error.errors`
nell'ordine canonico (decisione L5 del 2026-12-23): due esercizi con un totale errato danno due
voci. Un input non valido (`FM-E001`) in un qualsiasi esercizio è trovato dalla validazione
dell'intera chiamata, prima che una relazione sia verificata, quindi interrompe gli `FM-E026` di
ogni esercizio (ADR 0014 G5). Una rettifica
superiore alla sua fonte interrompe solo il proprio esercizio. Un lato è
costruito solo con voci fornite dall'utente: la voce A o una parte "di cui" considerate pari a
zero non entrano mai in una verifica, e il messaggio e i `pointers` di una relazione verificata
indicano solo voci fornite. Una parte esposta all'interno di C.II o di D conta come fornita: la
sua voce separata è allora zero, perché la parte è già compresa in C o in D. Senza totale
attivo, per esempio, il totale attivo ricostruito come A + B + C + D è confrontato quando la
voce A è fornita e la voce D è fornita o esposta all'interno di C.II.

Forma civilistica: B.I e B.II nette = lordo − fondo; totale B, totale C, totale del patrimonio
netto, totale attivo e totale passivo e patrimonio netto rispetto alle loro voci; totale attivo
= totale passivo e patrimonio netto; parti esigibili oltre l'esercizio e parti "di cui" entro il
loro aggregato; utile di A.IX = voce 21; ripartizione di un override = aggregato dell'esercizio;
le scadenze di una ripartizione dei debiti verso soci per finanziamenti (si veda
[Classificazioni](#classificazioni)); i totali del conto economico (A, B, B10 a-c, B10, A − B,
C, D, risultato prima delle imposte, voce 21); B10 c, o in sua assenza B10 a e b, entro
B10 a-c; la parte corrente di una passività per leasing entro la passività; la rivalutazione del
TFR entro quanto resta di B9; ogni voce di debiti verso imprese del gruppo, e la loro somma, entro i debiti D
(`payables_to_group_companies_within_payables`) e ogni voce `intercompany_financing` entro quanto
resta della sua voce (`intercompany_financing_within_group_payables`); C17-bis = utili su cambi −
perdite su cambi (`exchange_gains_and_losses_of_which`); gli strumenti finanziari derivati attivi
di copertura entro C.III (`hedging_derivative_assets_within_current_financial_assets`). Ciascuna di
queste quattro è elencata solo per un esercizio che usa il suo input. Forma riclassificata: operating working capital, capitale investito, total
funds invested, posizione finanziaria netta (rispetto alla sua composizione e alle sue scadenze)
e total sources rispetto alle loro componenti, e total funds invested = total sources; MOL,
reddito operativo aziendale, risultato prima delle imposte e utile netto rispetto alla loro
derivazione secondo l'Appendice B.2, e value added e reddito operativo rispetto alla loro; il
totale attivo del blocco degli importi correnti e non correnti rispetto a immobilizzazioni +
attivo corrente, e le sue rimanenze rispetto a quelle dell'operating working capital, quando
entrambi i lati sono forniti. Tra esercizi consecutivi: la variazione di total funds invested è
uguale alla variazione di total sources (`change_in_funds_invested_equals_change_in_sources`),
verificata quando entrambe sono calcolate.

I livelli del conto economico civilistico sono costruiti con le stesse voci dei suoi totali,
quindi sui valori esatti il risultato prima delle imposte è uguale ad A − B ± C ± D e l'utile
netto alla voce 21, salvo le rappresentazioni dei leasing, e ogni riconciliazione quadra in modo
esatto; una differenza è un difetto (`FM-E012`). Queste identità, e total funds invested
rispetto a total sources, sono confrontate su valori esatti; negli importi mostrati, l'utile
netto e total sources portano una differenza da arrotondamento quando le righe mostrate non
sommano a essi ([Accuratezza](#accuratezza)).

Nella forma civilistica total funds invested è uguale alle fonti ogni volta che tutte le voci
sono fornite, perché l'identità discende dalle relazioni precedenti. Quando differiscono, le
voci fornite non quadrano una volta contate le voci separate considerate pari a zero (la voce A,
e le voci D ed E esposte all'interno di C.II o di D): il risultato è `FM-E026` (approvazione del
maintainer del 2026-11-08), che indica solo quelle voci e la correzione: un importo fornito è
diverso, oppure una di queste voci considerate pari a zero non è zero; quando il totale attivo o
il totale passivo e patrimonio netto non sono forniti, la correzione indica anche questi, perché
le loro relazioni individuano l'importo che differisce. Una parte "di cui" considerata
assente sposta un importo all'interno di un solo lato e non è indicata. Con tutte le voci
fornite, una differenza è un difetto (`FM-E012`). Questa relazione non indica pointer in
`diagnostics.checks`: i suoi lati sono output calcolati, e il suo stato tiene conto delle voci considerate
pari a zero.

Per i bilanci depositati in unità di euro, fornire la riserva da arrotondamento nelle altre
riserve (A.VI), in modo che i totali quadrino esattamente.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Entrambe le forme in una voce; un'etichetta `label` di esercizio vuota (`blank`) o che nomina un esercizio già nominato (`duplicate`: la stessa etichetta una volta tolti gli spazi attorno, o la data che nomina un altro esercizio); `treatment_overrides` per un esercizio senza nessuna delle due forme (`requires`); un esercizio senza data quando ce n'è più di uno (`missing`); due esercizi con la stessa data (`conflict`); esercizi consecutivi, in ordine di data, non distanti un esercizio; una voce di rettifica la cui `date` non corrisponde a nessun esercizio (`enum`), senza `date` quando gli esercizi sono datati (`missing`), con una `date` quando l'unico esercizio non ne ha (`conflict`), o che ripete `kind`, `label` e `date` di un'altra (`duplicate`); un importo negativo dove lo schema non lo prevede (compresi un importo di un leasing e ogni importo del blocco degli importi correnti e non correnti); un override di un altro aggregato; `beyond_one_year` su una parte `quasi_equity` di una ripartizione; un'etichetta, un motivo o un `related_non_operating_asset` vuoti; una rettifica su un esercizio riclassificato; una rettifica `non_recurring` di D18 o D19; una rettifica `investing` di un aggregato diverso da A5 o B14; un `interest_cost` su un fondo debt-like diverso dal TFR; una rettifica `intercompany_financing` senza `counterparty` o `maturity` (`missing`); un importo negativo di una rettifica `non_recurring` di un aggregato diverso da C17-bis; una vista di `net_financial_position_views` sconosciuta (`enum`) o ripetuta (`duplicate`); una voce di `esma_placements` senza la vista ESMA (`requires`), i ratei per interessi collocati in K, o debiti verso soci per finanziamenti o finanziamenti infragruppo collocati `excluded` (`enum`), o imposte rateizzate entro l'esercizio successivo collocate in K (`conflict`); un elemento `null` di una lista; un campo o un valore sconosciuti |
| `FM-E008` | Overflow aritmetico (input molto al di fuori di un intervallo realistico) |
| `FM-E009` | Una data inesistente o fuori dall'intervallo 1900-2199 |
| `FM-E012` | Difetto: total funds invested diverso dalle fonti di un esercizio civilistico con tutte le voci fornite; una riconciliazione con A − B, o della vista ESMA, che non quadra; il risultato riclassificato diverso da quello civilistico per una causa diversa dai leasing; la variazione di total funds invested diversa da quella di total sources in una coppia; un importo di un esercizio usato da una variazione `null` senza la sua voce in `diagnostics.not_computed` |
| `FM-E026` | Una relazione del bilancio non quadra, compresi il totale attivo e le rimanenze di un blocco riclassificato degli importi correnti e non correnti; total funds invested di un esercizio civilistico diverso dalle fonti una volta contate le voci separate considerate pari a zero (indicate nel messaggio); una rettifica, o la rivalutazione del TFR, supera quanto resta nella sua voce di origine; B10 c, o in sua assenza B10 a e b, supera il gruppo B10 a-c a cui appartiene; la parte corrente di una passività per leasing supera la passività; una rettifica `intercompany_financing` supera quanto resta della sua voce, o una voce di debiti verso imprese del gruppo, o la loro somma, supera i debiti D; una parte non ricorrente di C17-bis ha segno opposto o dimensione maggiore di quanto resta di C17-bis, o supera quanto resta degli utili o delle perdite su cambi; utili su cambi − perdite su cambi diversi da C17-bis, o una parte derivata negativa; gli strumenti finanziari derivati attivi di copertura superano C.III, o una parte non operativa di C.III supera C.III al netto di essi |

## Limiti e note di prassi

- **Imposte anticipate** (C.II 5-ter) restano nei crediti, e quindi nell'operating working
  capital. Per escluderle dal capitale circolante, spostarle con una rettifica
  `non_operating_asset` dei `receivables` e indicarne il motivo.
- **Proventi delle immobilizzazioni finanziarie** (decisione P2 del 2026-11-09): solo C15 segue
  B.III classificata `operating`. C16 comprende gli interessi sui crediti delle immobilizzazioni
  finanziarie (B.III.2), che lo schema non fornisce separatamente, e resta nell'investing result;
  con una ripartizione di B.III vi resta anche C15, perché i proventi di ciascuna parte non sono
  forniti.
- **Crediti delle immobilizzazioni finanziarie** (B.III.2) seguono la classificazione di B.III e
  sono sempre non correnti nel blocco degli importi correnti e non correnti, anche per la parte
  esigibile entro l'esercizio successivo che l'art. 2424 chiede di indicare.
- **Esercizi comparativi anteriori al 2016.** Prima del D.Lgs. 139/2015 le azioni proprie erano
  iscritte nell'attivo (B.III.4 o C.III.5) con una riserva nel patrimonio netto; dal 2016 sono
  dedotte dal patrimonio netto tramite la riserva negativa per azioni proprie in portafoglio
  (A.X). Fornire un esercizio anteriore al 2016 come riesposto nella colonna comparativa del
  bilancio successivo, oppure dedurre le azioni proprie dal loro aggregato dell'attivo e
  indicarle in A.X, così che gli esercizi siano confrontabili.
- **Trattamento di fine rapporto** (TFR, voce C del passivo) è un operating provision come
  predefinito, al pari dei fondi per rischi e oneri B; quando l'analista lo considera un debito,
  una rettifica `debt_like_provision` lo sposta, con il suo motivo, tra i debt-like items del
  bridge, e il suo campo facoltativo `interest_cost` sposta la rivalutazione dell'esercizio da B9
  al financing result (P2).
- **Debiti verso imprese del gruppo** (D.9-D.11-bis: verso imprese controllate, collegate,
  controllanti e sottoposte al controllo delle controllanti; i debiti rappresentati da titoli di
  credito D.8 restano nel resto) restano nell'operating working capital; la loro parte
  finanziaria passa nei debiti finanziari lordi solo con una rettifica `intercompany_financing`,
  con la sua scadenza e il suo motivo. La numerazione D.9-D.11-bis segue l'art. 2424 come
  modificato dal D.Lgs. 139/2015 ed è ancora da verificare sul testo pubblicato; nessun numero ne
  dipende.
- **Differenze di cambio.** C17-bis è un importo netto. Una sua parte non ricorrente ha segno;
  per spostare una perdita una tantum dentro un utile netto, fornire `exchange_gains` ed
  `exchange_losses`. Quando l'esercizio non fornisce C17-bis ma ne fornisce entrambe le parti,
  la C17-bis è ricavata da esse, con il suo passo e una convenzione, ed entra nel financing
  result e nelle relazioni del totale C come una C17-bis fornita (decisione L3 del 2026-12-23;
  R53).
- **Leasing** sono rappresentati senza imposte differite (Decision 9): l'effetto fiscale della
  rappresentazione resta nella voce 20 come esposta.
- **Variazioni tra esercizi: principi contabili e comparativi rideterminati.** Il motore non può
  sapere con quali principi è stato prodotto un esercizio riclassificato, né se un esercizio
  comparativo è stato rideterminato. Prende gli importi come forniti e li confronta come
  restituiti: fornire gli esercizi sulla stessa base, per esempio la colonna comparativa del
  bilancio successivo.

## Accuratezza

Solo addizioni e sottrazioni; nessuna moltiplicazione o divisione.

- **Verifiche.** Ogni relazione, identità e residuo di una fonte è calcolato e confrontato su
  valori esatti, le somme esatte degli importi forniti: nessun arrotondamento entra in una
  verifica. In entrambe le forme di un esercizio un totale che nessun decimale può mostrare è
  tenuto in modo esatto finché le relazioni non sono decise: una relazione in cui entra è
  rifiutata con `FM-E026`, con i puntatori dei due lati e la differenza esatta, e `FM-E008` è
  restituito solo quando nessuna relazione di quel prospetto differisce. Un rifiuto dice quali
  degli importi che indica sono stati arrotondati alla lettura dell'input: il suo messaggio
  termina con `; warning FM-W001: ` e il testo di quell'avvertenza, il valore dato e il valore
  usato, così gli importi di un rifiuto non sono mai importi letti diversamente senza avviso.
- **Importi mostrati.** Un aggregato o subtotale mostrato è la somma esatta delle righe che il
  suo passaggio scrive, arrotondata una sola volta, con le metà alla cifra pari, al tipo
  decimale (la regola dei totali). È esatto, senza alcun arrotondamento, ogni volta che ogni
  subtotale dell'esercizio, scritto con il maggior numero di cifre decimali tra gli importi
  forniti, ha al più 28 cifre significative: per importi con due cifre decimali, subtotali
  inferiori a 10^26.
- **Oltre quella dimensione.** Un subtotale che richiede più cifre è arrotondato a 28 o 29
  cifre significative, al più di mezza unità della sua ultima cifra, e un subtotale costruito
  su di esso aggiunge il proprio arrotondamento. Un subtotale mostrato può allora differire
  nelle ultime cifre dalla somma esatta degli importi forniti.
- **Differenza da arrotondamento.** Due totali sono uguali sui valori esatti e si leggono l'uno
  contro l'altro: l'utile netto con la voce 21, e total sources con total funds invested. Perché
  siano uguali anche come mostrati, fino all'ultima cifra, ciascuno porta una riga
  `rounding_difference`, la differenza da arrotondamento, come fa la prassi italiana per i bilanci
  redatti in unità di euro senza cifre decimali (art. 2423, sesto comma, del codice civile): gli
  importi arrotondati all'unità non sommano più, e la prassi consolidata espone la differenza come
  riserva da arrotondamento nel patrimonio netto e come differenza da arrotondamento nel conto
  economico. `income_statement.net_income` è l'utile netto esatto arrotondato una sola volta, la
  voce 21 come fornita quando il bilancio la fornisce (salvo le rappresentazioni dei leasing), e
  `income_statement.rounding_difference` è quell'importo meno risultato prima delle imposte −
  imposte sul reddito come mostrati. `balance_sheet.sources.total_sources` è `total_funds_invested`
  come mostrato, e `balance_sheet.sources.rounding_difference` è quell'importo meno le fonti
  mostrate riga per riga. Lo stesso vale in entrambe le forme di un esercizio: nella forma
  riclassificata l'utile netto è quello fornito o derivato dalle sue componenti, e total sources
  quello fornito o derivato, ovunque i fondi investiti siano uguali alle fonti. Un totale delle
  fonti fornito è quindi mostrato come il totale dei fondi investiti, a cui è uguale sui valori
  esatti: quando gli importi richiedono insieme più cifre di quante un decimale ne contenga,
  l'importo mostrato può differire da quello fornito nelle ultime cifre, e il passaggio di total
  sources termina allora con l'importo fornito e la ragione. Ciascuna è sempre presente: 0 per ogni
  bilancio le cui somme un decimale contiene in modo esatto, e 0 quando il suo totale non è
  calcolato. Quando non è 0 il passaggio del totale scrive la riga "rounding difference", così il
  passaggio quadra, e un passaggio ne dà la formula. Per esempio ricavi di 7 × 10^27 con acquisti
  0,86, altri proventi finanziari 0,95 e imposte sul reddito 0,09 hanno una voce 21 di
  7000000000000000000000000000: il risultato prima delle imposte è mostrato come
  7000000000000000000000000000, la differenza da arrotondamento è 0,09 e l'utile netto è
  7000000000000000000000000000. Gli altri subtotali non portano una riga simile.
- **Variazioni tra esercizi.** Una variazione è una sola sottrazione di due importi mostrati,
  arrotondata una sola volta quando un decimale non contiene la differenza. Una variazione la
  cui differenza supera l'intervallo dei decimali non è calcolata (`out_of_range`) e il resto
  del risultato è restituito; non è mai rifiutata.

## Verificato con

- Golden case in `tests/golden/statements.reorganise/` (lo stesso bilancio in forma ordinaria e
  abbreviata con output identici, per lo stato patrimoniale e per entrambi i prospetti, una
  classificazione mancante, pochi totali soltanto, classificazioni e override su più esercizi,
  un caso per ogni tipo di rettifica, crediti verso soci per versamenti ancora dovuti, dividendi
  deliberati, la rappresentazione di un leasing, le svalutazioni con entrambe le
  classificazioni, un esercizio in perdita, gli ammortamenti raggruppati, date in anni
  bisestili e di fine mese, esercizi forniti dal più recente, la forma riclassificata dello stesso bilancio, un caso `FM-E026` per
  relazione con il suo gemello non verificato, e gli errori di input), i cui valori attesi
  provengono da `scripts/reference_statements.py`, un riferimento decimale esatto a 50 cifre
  scritto dalle appendici di SPEC-0005 senza leggere il motore; la sua sezione sul conto
  economico è stata scritta prima di quella del motore.
- `python/tests/test_reference_statements.py`: il motore rispetto a quel riferimento su 400
  chiamate casuali con seme fisso nelle due forme, per ogni output, riconciliazione, verifica,
  valore predefinito e voce di `diagnostics.not_computed`, comprese le voci considerate pari a
  zero, le ripartizioni dei debiti verso soci per finanziamenti con scadenze, le posizioni
  finanziarie nette riclassificate fornite per parti, ogni tipo di rettifica e la scrittura
  doppia del leasing.
- Test del contratto della versione 3 (`crates/fairmark-core/tests/statements_v3.rs`): ogni
  permutazione di esercizi datati dà lo stesso valore; una rettifica si applica solo
  all'esercizio della sua data; un nodo fornito come un solo decimale dà lo stesso risultato del
  suo `total`; ogni `amounts_unit` dà gli stessi numeri; il blocco riclassificato degli importi
  correnti e non correnti, con ogni parte, con una parte mancante e senza il blocco.
- Emendamento H: golden case del finanziamento infragruppo, della parte con segno di C17-bis e
  dei suoi utili e perdite su cambi, della vista ESMA con le voci di riconciliazione, il calcolo
  sui dati disponibili, le collocazioni dichiarate dall'analista o mancanti e i casi
  riclassificato e non richiesto, con i loro errori; altre 400 chiamate con seme fisso con
  questi input rispetto al riferimento; un test di regressione che esegue ogni golden case del
  metodo esistente prima dell'emendamento, e le 400 chiamate con seme fisso precedenti, e trova
  gli stessi valori, verifiche, output non calcolati, valori predefiniti, avvisi, report di
  errore e passi dell'explain (salvo l'etichetta di una parte di C17-bis). Il riferimento e il
  motore dell'emendamento sono stati scritti dallo stesso autore; una verifica numerica
  indipendente del 2026-12-19 ha ricalcolato i golden case e 4.700 valori di chiamate con seme
  fisso senza alcuna differenza, e una seconda verifica del 2026-12-20 ha ricalcolato senza
  differenze le regole cambiate dopo di essa (finanziamenti collocati in K per la parte oltre
  l'esercizio successivo, la collocazione dei finanziamenti infragruppo). Nessuna tabella ESMA
  pubblicata è stata ricostruita: per la decisione L4 del 2026-12-23 la fonte indipendente della
  vista ESMA è il riferimento scritto dalla sola SPEC-0005 nell'audit numerico di promozione del
  2026-12-23, `scripts/audit/statements_reference.py`.
- Emendamento I (variazioni tra esercizi, versione 4): golden case di tre esercizi forniti in
  ordine sparso, un esercizio senza data, due esercizi (l'impresa dell'AC27), il calcolo sui
  dati disponibili, una classificazione mancante, un esercizio senza forma, la forma
  riclassificata rispetto a quella civilistica, forme miste, schemi diversi e una rettifica in
  un solo esercizio, i cui valori attesi sono differenze di valori attesi già verificati,
  ricostruite a mano in SPEC-0005 e confermate dal riferimento esteso; un'impresa sintetica di
  due esercizi sulla struttura dell'OIC 10, Appendice A, Schema 1
  (`synthetic-oic10-two-years`), e un esercizio sintetico con entrambi i prospetti
  (`synthetic-company-one-year`), ciascuno ricostruito a mano nel file. L'esempio svolto di un
  manuale italiano (decisione I8) non è ancora ricostruito: nessun manuale è citato finché non
  ne sono registrate edizione e pagina. Proprietà in Rust su chiamate casuali di due-quattro
  esercizi: ogni variazione è l'importo successivo − il precedente, le variazioni sulle coppie
  sommano all'ultimo importo − il primo, e le identità tra variazioni valgono dove i loro
  termini sono calcolati. Un test di regressione trova ogni golden case del metodo esistente
  prima della versione 4, e le 400 chiamate con seme fisso, invariati salvo le aggiunte della
  versione 4. L'estensione del riferimento e il motore dell'emendamento I sono stati scritti
  dallo stesso autore, quindi la verifica indipendente è l'audit numerico della pull request.
- Emendamento J (un importo pari a zero non richiede la ripartizione per scadenza): golden case
  dei debiti verso soci per finanziamenti pari a zero senza ripartizione sull'esercizio
  sintetico (corrente 0 e non corrente 500000, come le righe CNDCEC che registra), dei debiti
  finanziari forniti come il solo decimale 0 con la vista ESMA, e dei rifiuti di una parte
  superiore a un importo pari a zero; i due golden file di `main` che modifica
  (`synthetic-oic10-two-years`, da 44 a 40 output non calcolati; `synthetic-company-one-year`,
  aggiunte le due parti) sono stati modificati con l'approvazione del maintainer del
  2026-12-22. Una proprietà in Rust: omettere la parte oltre l'esercizio di un importo pari a
  zero dà gli stessi valori, output non calcolati e valori predefiniti che fornirla pari a 0.
  L'estensione del riferimento e il motore sono stati scritti dallo stesso autore, quindi la
  verifica indipendente è l'audit numerico della pull request.
- Emendamento K (parti "di cui" dei debiti forniti pari a zero): il golden case
  `zero-payables-without-financial-parts` (lo stato patrimoniale dell'impresa di esempio con i
  debiti D forniti pari a zero: posizione finanziaria netta −290000, corrente −300000, non
  corrente 10000; passività correnti 50000, non correnti 250000) e il rifiuto
  `error-zero-payables-financial-debt`; il golden case
  `zero-receivables-and-payables-without-trade` (C.II e D forniti pari a zero senza le parti
  commerciali: trade working capital 400000); test in Rust delle parti mancanti di un aggregato
  diverso da zero, del rifiuto di una parte commerciale superiore a un aggregato pari a zero, dei
  finanziamenti considerati pari a zero senza trattamento e di una loro ripartizione; il
  confronto con semi dell'emendamento J raggiunge ogni parte. Nessun golden file di
  `main` cambia. L'estensione del riferimento e il motore sono stati scritti dallo stesso
  autore, quindi la verifica indipendente è l'audit numerico della pull request.
- Proprietà in Rust: total funds invested è uguale alle fonti; il reddito operativo aziendale è
  uguale a reddito operativo + investing result; il risultato prima delle imposte ad A − B ± C ±
  D; l'utile netto alla voce 21; le riconciliazioni quadrano; la classificazione `operating` non
  cambia né il MOL né il reddito operativo aziendale; un finanziamento infragruppo di x aumenta
  di x la posizione finanziaria netta, i debiti finanziari lordi e l'operating working capital;
  le righe della vista ESMA quadrano, la sua riconciliazione termina in M, e la vista funzionale
  è la stessa con e senza la vista ESMA e l'input sui derivati di copertura.
- Emendamento L (revisione e audit di promozione, issue #543): golden case di un esercizio senza
  conto economico e di uno senza stato patrimoniale, della C17-bis ricavata dalle sue parti,
  delle quote oltre l'esercizio dei fondi per rischi e oneri fornite senza il loro totale
  (`non_current_liabilities` 860000, il valore del riferimento dell'audit di promozione), di due
  esercizi ciascuno con un totale che differisce (due `FM-E026` in un solo rapporto), e di
  un'etichetta di esercizio vuota o ripetuta e di un'eccezione per un esercizio senza forma,
  ciascuno ricavato a mano nel proprio file; test Rust delle voci considerate pari a zero
  indicate nelle convenzioni, di ogni incongruenza tra totali e parti segnalata in una sola
  chiamata e di una rettifica la cui fonte manca; un golden case di due etichette che nominano lo
  stesso esercizio una volta tolti gli spazi, ricavato a mano; e un test che confronta il motore
  con il riferimento dell'audit di promozione (`scripts/audit/statements_reference.py`) sulle 600
  chiamate con seme fisso di `scripts/audit/statements_requests.py`. Il motore e `scripts/reference_statements.py` sono stati
  modificati dallo stesso autore, quindi la verifica indipendente è il riferimento dell'audit di
  promozione.

## Fonti

Codice civile, art. 2424, 2425 e 2435-bis; IFRS 18; OIC 10; OIC 12; ESMA32-382-1138; Koller, Goedhart, Wessels, *Valuation*. L'elenco completo, con edizioni, sezioni e stato, è in [SPEC-0005](https://github.com/salvo8519/fairmark/blob/main/specs/0005-statements-reclassification/spec.md#sources); la fonte di ogni caso di riferimento (golden case) è in [`tests/golden/statements.reorganise/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/statements.reorganise).
