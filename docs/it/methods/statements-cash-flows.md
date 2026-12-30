---
source: methods/statements-cash-flows.md
source_hash: 5cde9671aef5
---
# Rendiconto finanziario (`statements.cash_flows`)

Costruisce, per ogni coppia di esercizi consecutivi, il rendiconto finanziario dell'OIC 10 con
il metodo indiretto: flusso finanziario dell'attività operativa (A) a partire dall'utile
(perdita) dell'esercizio, dell'attività di investimento (B) e dell'attività di finanziamento
(C), disponibilità liquide all'inizio e alla fine dell'esercizio, le operazioni non monetarie
escluse dalle tre sezioni, la riconciliazione con la variazione della posizione finanziaria
netta e le voci del flusso di cassa che prende [`dcf.free_cash_flows`](dcf-free-cash-flows.md).
Le società che redigono il bilancio in forma abbreviata e le microimprese sono esonerate dal
rendiconto (art. 2435-bis e 2435-ter del Codice civile): il metodo lo ricostruisce dai totali di
due stati patrimoniali e di un conto economico.

L'input è quello di [`statements.reorganise`](statements-reorganise.md), senza modifiche, più
tre blocchi facoltativi: `classification`, `movements` e `free_cash_flow_taxes`. Lo stesso
`years` vale per entrambi i metodi. Ogni importo riclassificato è calcolato da
`statements.reorganise` versione 6 sugli stessi esercizi, trattamenti e rettifiche.

Versione del metodo: 1. Stato: preview.

## Formula

Per la coppia di esercizi che chiudono in $t-1$ e $t$, con $\Delta X = X_t - X_{t-1}$:

$$
\Delta \text{disponibilità liquide} = \text{C.IV}_t - \text{C.IV}_{t-1} = A + B + C
$$

Attività operativa (A):

- linea 1 = utile (perdita) dell'esercizio + imposte sul reddito + (C17 + interessi del leasing
  − C16) − C15 − plusvalenze o minusvalenze da cessione;
- linea 2 = linea 1 + variazione dei fondi e del TFR + ammortamenti + svalutazioni delle
  immobilizzazioni fuori dagli ammortamenti − rettifiche di valore di attività finanziarie (D);
- linea 3 = linea 2 − Δ rimanenze − Δ crediti verso clienti + Δ debiti verso fornitori − Δ ratei
  e risconti attivi + Δ ratei e risconti passivi + altre variazioni del capitale circolante netto;
- A = linea 3 + gli importi pagati o incassati di interessi, dividendi e imposte sul reddito, e
  l'utilizzo dei fondi, quando sono forniti.

La linea residua, le altre variazioni del capitale circolante netto, è − Δ CCN meno gli importi
di competenza aggiunti nella linea 1, meno gli importi pagati o incassati forniti, meno le altre
linee del capitale circolante calcolate, con CCN = C.I + C.II (meno i crediti finanziari e le
parti non operative) + ratei e risconti attivi − debiti (meno i debiti finanziari, i
finanziamenti dei soci e i finanziamenti infragruppo) − ratei e risconti passivi. I totali di
A, B e C quindi non dipendono dal dettaglio fornito.

Attività di investimento (B): investimento netto in immobilizzazioni materiali e immateriali
$= -(\Delta(\text{B.I} + \text{B.II}) + \text{B10 a-c} - \text{rivalutazioni}) +
(\text{prezzo di realizzo} - \text{valore contabile})$; − Δ B.III + D; − Δ C.III (meno le parti
non operative e di copertura); − Δ crediti finanziari; − Δ altre attività non operative.

Attività di finanziamento (C): Δ debiti finanziari (con i finanziamenti infragruppo ricevuti);
rimborso della quota capitale del leasing = Δ debito per leasing − diritti d'uso acquisiti;
Δ finanziamenti dei soci (+ conversioni in capitale); aumenti di capitale, rimborsi di capitale
e dividendi pagati quando forniti; altri movimenti del patrimonio netto = Δ patrimonio netto
(con l'effetto del leasing sul patrimonio netto, meno i crediti verso soci per versamenti
ancora dovuti) − utile − rivalutazioni − conversioni − le voci del patrimonio netto fornite.

Riconciliazione con la posizione finanziaria netta (PFN):

$$
-\Delta \text{PFN} = A + B + C - \Delta \text{cassa operativa} - \Delta \text{debito lordo} -
\Delta \text{altre voci}
$$

Voci del flusso di cassa dell'esercizio successivo: `ebit` = reddito operativo; investimenti =
Δ immobilizzazioni operative + B10 a-c + ammortamento del leasing − rivalutazioni (zero o più, un
disinvestimento netto come rettifica positiva); variazione del capitale circolante netto =
Δ operating working capital (capitale circolante netto operativo); la variazione dei fondi
operativi come rettifica; oneri finanziari = interessi e altri oneri finanziari; nuovo
indebitamento netto = Δ debito lordo. Con reddito operativo non negativo e un'aliquota figurativa
$\tau$:

$$
FCFF = EBIT \times (1 - \tau) - (\Delta IC - NC)
$$

dove $NC$ = rivalutazioni − svalutazioni delle immobilizzazioni fuori dal reddito operativo.

## Esempio

La società sintetica del caso golden `synthetic-ordinary` (due esercizi, schema ordinario, tutti
i movimenti forniti, classificazione `operating`):

| Sezione | Importo |
| --- | --- |
| Linea 1 | 350000 |
| Linea 2 | 555000 |
| Linea 3 | 495000 |
| Attività operativa (A) | 382000 |
| Attività di investimento (B) | −282000 |
| Attività di finanziamento (C) | 20000 |
| Variazione delle disponibilità liquide (240000 − 120000) | 120000 |
| Riconciliazione con la posizione finanziaria netta | 80000 (la PFN scende da 380000 a 300000) |
| Flusso di cassa operativo disponibile (FCFF, aliquota 0,24) | 125120 |
| Flusso di cassa disponibile per gli azionisti (FCFE) | 144720 |

La stessa società con `by_source` dà A 412000, B −274000 e C −18000: gli interessi pagati
passano in C, gli interessi e i dividendi incassati in B, e la variazione delle disponibilità
liquide resta la stessa.

```python
from decimal import Decimal

import fairmark as fm

def year(date, cash, net_income=None):
    y = {"date": date, "reclassified": {"balance_sheet": {"net_financial_position": {
        "position": {"gross_debt": "500", "cash": cash, "other_items": []}}}}}
    if net_income is not None:
        y["reclassified"]["income_statement"] = {"net_income": net_income}
    return y

r = fm.statements.cash_flows([year("2023-12-31", "100"), year("2024-12-31", "150", "80")])
pair = r.pairs[0]
assert pair["change_in_cash"] == Decimal("50")
assert pair["operating_activities"]["total"] is None  # la forma riclassificata non dà il dettaglio
```

## Input

- `years`, `amounts_unit`, `treatments`, `adjustments`, `net_financial_position_views`,
  `esma_placements`: come in `statements.reorganise`; due o più esercizi, ciascuno con la sua
  `date`.
- `classification.interest_and_dividends`: `operating` (default) o `by_source`.
- `classification.hedging_derivatives`: `operating`, `investing` o `financing`, la sezione
  dell'elemento coperto; serve solo quando è fornita e non è zero un'attività per derivati di
  copertura dentro C.III o una passività per derivati dentro i fondi B.
- `movements`: una voce per ogni esercizio successivo di una coppia, identificata da `date`,
  ogni importo facoltativo e zero o più: `interest_paid`, `interest_received`,
  `dividends_received`, `income_taxes_paid`, `use_of_provisions`, `disposals` (`proceeds`,
  `carrying_amount`), `revaluations`, `loans_raised`, `loans_repaid`, `capital_contributions`,
  `capital_repaid`, `dividends_paid`, `shareholder_loans_converted_to_equity`.
- `free_cash_flow_taxes`: `kind` `notional_rate` con `notional_tax_rate` e `negative_ebit`,
  oppure `kind` `amounts` con `operating_taxes` (un `{date, value}` per coppia) e, facoltativo,
  `interest_tax_rate`.

## Output

`pairs`, dal più vecchio, ciascuno con `from_date`, `to_date`, le etichette, `cash_at_start`,
`cash_at_end`, `change_in_cash`, `operating_activities` (le sue `lines`, `profit_before_tax`,
`line_1`, `line_2`, `line_3`, `working_capital_total`, `other_adjustments_total` e `total`),
`investing_activities` e `financing_activities` (`lines`, `details` e `total`),
`non_cash_transactions`, `net_financial_position_reconciliation`, `free_cash_flow_lines`,
`free_cash_flow_to_firm` e `free_cash_flow_to_equity`. Ogni linea ha un `id`, un `label`, la
linea dello Schema 1 dell'OIC 10 che presenta (`oic10_line`) e il suo `value`, positivo per un
incasso.

## Default

| Campo | Default | In `meta.defaults_applied` | Avviso |
| --- | --- | --- | --- |
| `classification.interest_and_dividends` | `operating` (OIC 10, il testo in vigore) | sì | `FM-W024` |
| `movements[].disposals` | nessuna: nessuna dismissione, plusvalenze e minusvalenze lasciate in A | sì | `FM-W025` |
| `movements[].revaluations` | nessuna | sì | `FM-W026` quando A.III aumenta |

Per ogni coppia senza una voce di `movements` viene aggiunta una voce con la sola `date`, così che
questi default siano indicati dal loro puntatore. Sono elencati anche i default di
`statements.reorganise`.

## Convenzioni (esplicite, riportate in `explain.conventions`)

- Le disponibilità liquide sono C.IV per intero in entrambi gli esercizi; una rettifica
  `operating_cash` non sposta liquidità fuori dal rendiconto.
- Classificazione secondo la natura OIC 10 di ogni aggregato, qualunque sia il suo trattamento
  nella riclassificazione: B.III, C.III, crediti finanziari e parti non operative di C.II e C.III
  in B; debiti finanziari, finanziamenti infragruppo ricevuti e finanziamenti dei soci in C;
  fondi, TFR, ratei per interessi, debiti tributari rateizzati e debiti commerciali a lungo
  termine in A.
- Interessi e dividendi: `operating` (OIC 10, paragrafi 41 e 42) o `by_source`; imposte sul
  reddito in A; dividendi pagati in C.
- I flussi dei derivati di copertura sono presentati nella sezione dell'elemento coperto; la
  riserva per operazioni di copertura dei flussi finanziari attesi (A.VII) non è liquidità.
- D18 e D19 sono tutti nella variazione delle immobilizzazioni finanziarie.
- Senza una rettifica `lease` il rimborso della quota capitale del leasing è 0.
- Gli importi pagati o incassati di interessi, dividendi e imposte non forniti non sono mai stimati
  dagli importi di competenza.
- L'effetto dei cambi sulle disponibilità liquide non è separato.
- Ogni linea è un'unica espressione esatta arrotondata una volta; ogni totale è la somma esatta dei
  valori mostrati sulle sue linee, arrotondata una volta, un pareggio alla cifra finale pari.

## Verifiche

Elencate in `diagnostics.checks` a `/value/pairs/{p}`, confrontate su valori esatti:

| Id | Relazione |
| --- | --- |
| `change_in_cash_equals_flows` | A + B + C = variazione delle disponibilità liquide |
| `net_financial_position_reconciles` | la riconciliazione è uguale a − la variazione della PFN |
| `working_capital_lines_sum` | le linee del capitale circolante sommano alla variazione del capitale circolante meno gli importi di competenza della linea 1 e gli importi pagati o incassati |
| `disposals_within_investment` | investimenti + disinvestimenti = investimento netto, quando è fornito `disposals` |
| `loans_within_change` | finanziamenti accesi − finanziamenti rimborsati = variazione dei debiti finanziari, quando ne è fornito uno |

Una differenza nelle prime tre è un difetto interno (`FM-E012`); nelle ultime due è rifiutata
(`FM-E026`).

## Errori

`FM-E001` (una data di movimento che non è la data successiva di una coppia, una data data due
volte, un movimento negativo, una base delle imposte incompleta o contraddittoria), `FM-E026` (un
investimento lordo sotto zero, finanziamenti che non corrispondono alla variazione dei debiti),
`FM-E027` (meno di due esercizi, o nessuna coppia con le disponibilità liquide di entrambi gli
esercizi e l'utile netto dell'esercizio successivo), e gli errori di `statements.reorganise`
sugli stessi esercizi. Un valore oltre l'intervallo dei decimali non è mai un errore: non è
calcolato, con `out_of_range`.

## Limiti e note di prassi

- L'effetto dei cambi sulle disponibilità liquide non è separato (avviso `FM-W027` quando C17-bis
  non è zero).
- Con `operating` tutti gli interessi sono nell'attività operativa: gli aggregati non individuano
  gli interessi che si riferiscono direttamente a un investimento o a un finanziamento.
- Senza il movimento `disposals`, i risultati delle dismissioni restano nell'attività operativa.
- I leasing sono rielaborati solo con rettifiche `lease`.
- Un esercizio in forma riclassificata dà solo le linee che i suoi totali consentono: disponibilità
  liquide, la loro variazione e l'utile; le sezioni non sono calcolate e nessun totale è
  suddiviso.
- `statements.reorganise` rifiuta ammortamenti o oneri finanziari negativi, quindi la regola di
  R19 per questi casi è raggiunta solo dalle voci stesse (test unitario).

## Verificato con

- `scripts/reference_cash_flows.py`, scritto dalla SPEC-0011 e dal suo Amendment A con il
  `decimal` di Python a 50 cifre, che legge gli importi riclassificati dal riferimento
  indipendente della SPEC-0005: i nove casi golden di `tests/golden/statements.cash_flows/` e il
  caso a catena di `tests/golden/dcf.free_cash_flows/`. Riferimento e motore sono stati scritti
  dallo stesso autore, quindi il controllo indipendente è l'audit numerico della pull request.
- Test Rust di ogni criterio di accettazione e proprietà su input generati: A + B + C è uguale
  alla variazione delle disponibilità liquide, la riconciliazione è uguale a meno la variazione
  della PFN, la variazione delle disponibilità liquide non dipende dalla classificazione,
  l'identità del flusso di cassa operativo disponibile vale esattamente.

## Fonti

OIC 10, *Rendiconto finanziario* (dicembre 2016); IAS 7, *Statement of Cash Flows* (edizione
2023, e come modificato dall'IFRS 18); Codice civile art. 2425-ter, 2435-bis e 2435-ter. L'elenco
completo è nella [SPEC-0011](https://github.com/salvo8519/fairmark/blob/main/specs/0011-cash-flow-statement/spec.md#sources);
la fonte di ogni caso golden è in [`tests/golden/statements.cash_flows/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/statements.cash_flows).
