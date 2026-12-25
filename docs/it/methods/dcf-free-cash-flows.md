---
source: methods/dcf-free-cash-flows.md
source_hash: ea016bd4a213
---
# Costruzione dei flussi di cassa disponibili (`dcf.free_cash_flows`)

Costruisce il flusso di cassa operativo disponibile (FCFF) di ogni periodo di un business plan
dalle sue voci riclassificate: EBIT, operating taxes (imposte sull'EBIT), ammortamenti,
investimenti in immobilizzazioni (capex), variazione del capitale circolante netto e rettifiche
con etichetta. Se sono forniti anche gli oneri finanziari e il net borrowing (nuovi
finanziamenti al netto dei rimborsi), costruisce il flusso di cassa disponibile per gli
azionisti (FCFE). I flussi sono importi per periodo, non attualizzati: attualizzarli è compito
del DCF, [`dcf.fcff`](dcf-fcff.md) per il FCFF e [`dcf.fcfe`](dcf-fcfe.md) per il FCFE, che
accettano entrambi le stesse voci in uno stage `given`. La riclassificazione dei bilanci
civilistici in queste voci è un passaggio distinto.

Versione del metodo: 5. La versione 5 calcola l'EBIT dopo le imposte, le rettifiche, il FCFF,
gli interessi dopo le imposte e il FCFE di ogni periodo come un'unica somma esatta dei valori
mostrati nelle loro righe, arrotondata una sola volta: un valore differisce dalla versione 4
solo quando i suoi importi insieme vanno oltre le cifre significative del tipo decimale, da 28 a
29, e una somma parziale oltre l'intervallo dei decimali non è più rifiutata quando il totale vi
rientra (vedi la [guida alla
migrazione](../reference/migration.md#metodi-degli-indici-pronti-per-la-promozione)). La
versione 4 riporta in `periods[].interest_tax_rate` l'aliquota
fornita in ogni periodo, anche dove il trattamento `zero` non lascia scudo (lo scudo applicato è
`interest_tax_shield`), elenca in `diagnostics.not_computed` gli output del FCFE non calcolati
senza le voci finanziarie e localizza in `/periods` un valore oltre l'intervallo dei decimali
(vedi la [guida alla migrazione](../reference/migration.md#metodi-dcf-pronti-per-la-promozione)). La versione 3 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input, lo schema di input pubblica i valori predefiniti e contrassegna i campi di importo con
`x-fairmark-unit`. Vedi la [migrazione dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Per ogni periodo $t$:

$$
FCFF_t = EBIT_t - T_t + DA_t - CAPEX_t - \Delta NWC_t + \sum_k ADJ_{k,t}
$$

$$
FCFE_t = FCFF_t - (INT_t - S_t) + NB_t, \qquad S_t = \tau \times D_t
$$

con gli oneri finanziari deducibili $D_t = INT_t$ con `credit` e nella forma a importi, e
$D_t = \min\big(INT_t, \max(EBIT_t, 0)\big)$ con `zero` (si veda più avanti).

Le imposte sull'EBIT $T_t$ si forniscono in una sola di due forme:

- **aliquota sull'EBIT**: $T_t = \tau \times EBIT_t$, con l'aliquota fiscale $\tau$ fornita una
  volta per tutti i periodi. Quando $EBIT_t < 0$ decide il trattamento obbligatorio: `credit`
  mantiene $T_t = \tau \times EBIT_t$ (un risparmio d'imposta), `zero` pone $T_t = 0$. Il tax
  loss carry-forward (riporto delle perdite fiscali) non è modellato;
- **importi**: $T_t$ fornito per ogni periodo.

L'aliquota $\tau$ dello scudo fiscale sugli oneri finanziari $S_t$ nel FCFE è l'aliquota
sull'EBIT nella prima forma, e un input separato obbligatorio, `interest_tax_rate`, nella
seconda.

Con il trattamento `zero` una perdita ante imposte non genera alcun credito d'imposta, quindi
gli oneri finanziari sono deducibili solo fino al reddito imponibile disponibile:

$$
S_t = \tau \times \min\big(INT_t, \max(EBIT_t, 0)\big)
$$

e le imposte complessive, $T_t - S_t$, non scendono mai sotto zero. In un periodo con EBIT
negativo lo scudo è nullo: $\tau = 0$ e gli oneri finanziari sono sottratti per intero. Quando
l'EBIT è positivo ma inferiore agli oneri finanziari, lo scudo è $\tau \times EBIT_t$: con EBIT
30, oneri finanziari 50 e un'aliquota del 24%, lo scudo è 7,20, non 12. In ogni periodo il FCFE
coincide allora con quello calcolato dall'utile netto (utile netto + ammortamenti − capex −
variazione del capitale circolante netto + rettifiche + net borrowing, senza imposte su un
risultato ante imposte negativo). Il limite si applica dalla versione 2 del metodo (SPEC-0001,
decisione 22); la versione 1 manteneva lo scudo pieno quando l'EBIT era positivo ma inferiore
agli oneri finanziari.

Con `credit` lo scudo pieno $\tau \times INT_t$ si applica in ogni periodo, anche quando l'EBIT
è inferiore agli oneri finanziari o negativo: la perdita genera un risparmio d'imposta. Nella
forma a importi lo scudo resta $\tau \times INT_t$ a `interest_tax_rate` in ogni periodo,
qualunque sia il segno dell'EBIT e qualunque siano le `operating_taxes` fornite: il trattamento
di un EBIT negativo appartiene solo alla forma ad aliquota. Quando le imposte fornite sono
inferiori allo scudo, lo scudo implica un credito d'imposta (imposte complessive sotto zero); se
quel credito non è disponibile, si fornisca un `interest_tax_rate` più basso, o si usi la forma
ad aliquota con `zero`.

**Limiti dello scudo.** Lo scudo fiscale sugli oneri finanziari non modella il limite italiano
dell'articolo 96 TUIR (interessi passivi netti deducibili fino al 30 per cento del risultato
operativo lordo, ROL, con i riporti) né il riporto delle perdite fiscali: fornisci oneri
finanziari, imposte e aliquote coerenti con essi.

**Coerenza con il tasso di attualizzazione.** Un costo del debito dopo le imposte
$K_d \times (1 - t)$ nel WACC o nel costo del capitale proprio presuppone che lo scudo fiscale
pieno sugli oneri finanziari sia ottenuto ogni anno. Con `zero`, negli anni con scudo limitato
o nullo il beneficio è minore: l'aliquota alla base del costo del debito di quegli anni dovrebbe
essere quella effettiva più bassa che lo scudo limitato implica, per esempio con tassi per
periodo nel DCF, oppure la relazione dovrebbe motivare l'ipotesi di scudo pieno. Fairmark non
rettifica il tasso di attualizzazione. Ogni periodo in cui lo scudo applicato è inferiore a
$\tau \times INT_t$ (oneri finanziari positivi con un EBIT inferiore, compreso un EBIT negativo o
nullo) emette l'avvertenza `FM-W020` in `diagnostics.warnings`, sull'EBIT del periodo
(`/periods/{k}/ebit`). Il messaggio confronta lo scudo applicato con lo scudo pieno, entrambi
scritti con gli input forniti, per esempio "0.24 × 30 (EBIT) instead of 0.24 × 50 (interest)".
L'avvertenza riguarda solo la forma ad aliquota con `zero` e le voci finanziarie: con `credit`
lo scudo pieno si applica per definizione, e la forma a importi applica $\tau \times INT_t$ in
ogni periodo. Questo metodo non riceve un tasso di attualizzazione, quindi emette sempre
l'avvertenza; la soluzione è nel DCF che attualizza i flussi. Il DCF dell'equity
[`dcf.fcfe`](dcf-fcfe.md) con il costo del capitale proprio fornito per periodo
(`cost_of_equity_per_period`), ciascun tasso coerente con lo scudo applicato nel suo periodo,
non emette `FM-W020`: una convenzione per periodo riporta lo scudo applicato e lo scudo pieno e
considera il tasso di quel periodo coerente con lo scudo applicato, così la deduzione resta
visibile.

## Esempio

L'illustrazione Boeing di Damodaran, dall'EBIT (1 − aliquota) pubblicato di 1.138 (milioni di
dollari), e un piano di due periodi con FCFE:

```python
from decimal import Decimal

import fairmark as fm

boeing = fm.dcf.free_cash_flows(
    [
        {
            "ebit": 1753,
            "operating_taxes": 615,  # 1.753 − 1.138, come pubblicato
            "depreciation_and_amortisation": 1517,
            "capital_expenditure": 1584,
            "change_in_net_working_capital": -105,  # una diminuzione libera cassa
        }
    ]
)
assert boeing.free_cash_flows_to_firm == [Decimal("1176")]

plan = fm.dcf.free_cash_flows(
    [
        {
            "ebit": "1200",
            "depreciation_and_amortisation": "350",
            "capital_expenditure": "420",
            "change_in_net_working_capital": "65",
            "interest_expense": "80",
            "net_borrowing": "-150",
        },
        {
            "ebit": "-250",
            "depreciation_and_amortisation": "90",
            "capital_expenditure": "60",
            "change_in_net_working_capital": "-35",
            "other_adjustments": [{"label": "Cessione di un magazzino", "value": "60"}],
            "interest_expense": "30",
            "net_borrowing": "100",
        },
    ],
    notional_tax_rate="0.24",
    negative_ebit="zero",
)
assert plan.free_cash_flows_to_firm == [Decimal("777.00"), Decimal("-125")]
assert plan.free_cash_flows_to_equity == [Decimal("566.20"), Decimal("-55")]
warning = plan.warnings[0]
assert (warning["code"], warning["pointer"]) == ("FM-W020", "/periods/1/ebit")
print(warning["message"])  # no interest tax shield in period 2 (treatment zero, EBIT (-250) ...
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `periods` | Voci dei periodi 1..n, in ordine; almeno uno | obbligatorio |
| `periods[].ebit` | EBIT del periodo, in unità di valuta, di qualunque segno | obbligatorio |
| `periods[].operating_taxes` | Imposte sull'EBIT come importo, positivo per un'imposta pagata (forma a importi) | nessuno |
| `periods[].depreciation_and_amortisation` | Ammortamenti, zero o più, sommati | obbligatorio |
| `periods[].capital_expenditure` | Investimenti in immobilizzazioni (capex), zero o più, sottratti | obbligatorio |
| `periods[].change_in_net_working_capital` | Variazione del capitale circolante netto: positiva per un aumento, che assorbe cassa | obbligatorio |
| `periods[].other_adjustments` | Importi con etichetta `{label, value}`, positivi per un'entrata | `[]`, nessuna rettifica, elencato in `meta.defaults_applied` (nessuna avvertenza: una lista vuota non aggiunge nulla) |
| `periods[].interest_expense` | Oneri finanziari, zero o più; con `net_borrowing`, per tutti i periodi o per nessuno. I proventi finanziari sulla liquidità non sono oneri finanziari negativi: si valuta la liquidità fruttifera tra le attività non operative del DCF. Negli stage di `dcf.fcff` è rifiutato, perché il DCF asset side attualizza il FCFF, prima della gestione finanziaria | nessuno: senza di esso nessun FCFE |
| `periods[].net_borrowing` | Net borrowing: positivo per nuovi finanziamenti, negativo per rimborsi netti; rifiutato negli stage di `dcf.fcff`, come `interest_expense` | nessuno: senza di esso nessun FCFE |
| `notional_tax_rate` | Aliquota fiscale sull'EBIT, frazione decimale da 0 a meno di 1 (forma ad aliquota) | nessuno |
| `negative_ebit` | `credit` o `zero`; obbligatorio con `notional_tax_rate`, non accettato con `operating_taxes` | nessuno: va scelto |
| `interest_tax_rate` | Aliquota dello scudo fiscale sugli oneri finanziari, frazione decimale da 0 a meno di 1; obbligatoria con `operating_taxes` e le voci finanziarie, non accettata negli altri casi | nessuno |

Si fornisce `notional_tax_rate` oppure `operating_taxes` in ogni periodo, mai entrambi.

## Output

Senza le voci finanziarie gli output del FCFE sono `null`, ciascuno elencato in
`diagnostics.not_computed` con il codice di ragione `missing_input` e, in `missing_any_of`, gli
`interest_expense` e `net_borrowing` di ogni periodo: `free_cash_flows_to_equity`,
`interest_tax_rate` al primo livello e, in ogni periodo, `interest_tax_rate`,
`interest_tax_shield`, `interest_after_taxes` e `free_cash_flow_to_equity`. Le eco
`interest_expense` e `net_borrowing` di un periodo sono `null` perché non fornite.

| Campo | Significato |
| --- | --- |
| `periods` | Una riga per periodo: ogni voce come fornita, `operating_taxes` usate, `ebit_after_taxes`, `other_adjustments_total`, `free_cash_flow_to_firm` e, con le voci finanziarie, `interest_tax_rate` (l'aliquota t fornita, la stessa in ogni periodo), `interest_tax_shield` (lo scudo applicato: con `zero` limitato al reddito imponibile disponibile, zero con EBIT negativo), `interest_after_taxes` (oneri finanziari − scudo) e `free_cash_flow_to_equity` (altrimenti `null`) |
| `free_cash_flows_to_firm` | FCFF dei periodi 1..n |
| `free_cash_flows_to_equity` | FCFE dei periodi 1..n; `null` senza le voci finanziarie |
| `tax_form` | `rate_on_ebit` o `amounts` |
| `negative_ebit` | Trattamento usato nella forma ad aliquota; `null` nella forma a importi |
| `interest_tax_rate` | Aliquota dello scudo fiscale della forma delle imposte (l'aliquota sull'EBIT, o `interest_tax_rate` fornita); `null` senza le voci finanziarie. Ogni `periods[].interest_tax_rate` la ripete; lo scudo applicato in ogni periodo è `periods[].interest_tax_shield` |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Imposte sull'EBIT | aliquota sull'EBIT, o importi per periodo | nessuno: va fornita esattamente una forma |
| EBIT negativo (forma ad aliquota) | `credit`, `zero` | nessuno: va scelto |
| Tax loss carry-forward | non modellato | fisso |
| Aliquota dello scudo fiscale sugli oneri finanziari | l'aliquota sull'EBIT (forma ad aliquota), o `interest_tax_rate` (forma a importi), riportata in ogni periodo; lo scudo applicato segue il trattamento (zero con EBIT negativo e trattamento `zero`) | fissata dalla forma delle imposte |
| Scudo fiscale sugli oneri finanziari con `zero` | limitato al reddito imponibile disponibile, aliquota × min(oneri finanziari, max(EBIT, 0)); ogni periodo in cui il limite opera è riportato con i suoi valori dall'avvertenza `FM-W020` | fissato dal trattamento |
| Segno delle imposte sull'EBIT (forma a importi) | positivo per un'imposta pagata, sottratto; negativo per un credito d'imposta | fisso |
| Segno della variazione del capitale circolante netto | positivo per un aumento, sottratto | fisso |
| Segno del net borrowing | positivo per nuovi finanziamenti, sommato | fisso |
| Segno delle rettifiche | positivo per un'entrata, sommato | fisso |
| Importi | unità di valuta per periodo, non attualizzati | fisso |

Le dismissioni di immobilizzazioni e le altre entrate vanno in `other_adjustments` con segno
positivo: investimenti e ammortamenti non sono mai negativi.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Ammortamenti, investimenti in immobilizzazioni o oneri finanziari negativi (il messaggio indica il campo con il suo JSON pointer e il periodo); entrambe o nessuna forma delle imposte; importi delle imposte mancanti in un periodo; `negative_ebit` mancante con un'aliquota o fornito con gli importi; `interest_tax_rate` mancante o non accettata; oneri finanziari senza net borrowing, o voci finanziarie solo in alcuni periodi; un'aliquota fuori dall'intervallo da 0 a meno di 1; nessun periodo; un'etichetta di rettifica vuota; un campo mancante o sconosciuto |
| `FM-E008` | Un valore oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (input molto al di fuori di un intervallo realistico), con `reason` `range` in `/periods`, le voci, con `expected` e una correzione |

## Precisione

Ogni totale di un periodo (l'EBIT dopo le imposte, le rettifiche, il FCFF, gli interessi dopo le
imposte e il FCFE) è la somma esatta dei valori mostrati nelle sue righe, arrotondata una sola
volta (la regola dei totali); ogni imposta e ogni scudo fiscale sugli interessi è una
moltiplicazione, arrotondata una sola volta al tipo decimale (da 28 a 29 cifre significative). I casi di riferimento (golden case) sono confrontati
esattamente, o alla 28ª cifra significativa quando un prodotto richiede più cifre, con un
riferimento a 50 cifre. Il caso Boeing dell'illustrazione di Damodaran è confrontato alla
precisione pubblicata, in unità (tolleranza 0,5).

## Verificato con

- `tests/golden/dcf.free_cash_flows/damodaran-boeing-illustration-15-7.yaml`: Damodaran,
  *Investment Valuation*, 2ª edizione, illustrazione 15.7 (Boeing), FCFF 1.176 alla precisione
  pubblicata. L'illustrazione stampa l'EBIT (1 − aliquota) come 1.138, mentre
  1.753 × (1 − 0,35) = 1.139,45; il caso parte dal valore stampato di 1.138, e
  `boeing-rate-form-recomputed.yaml` registra l'FCFF di 1.177,45 che dà la forma ad aliquota.
- Gli altri casi di riferimento e un confronto con seme fisso su piani casuali provengono da un
  calcolo indipendente a 50 cifre (`scripts/reference_free_cash_flows.py`).
- Lo scudo fiscale sugli oneri finanziari con entrambi i trattamenti (`shield-*.yaml`: EBIT
  negativo, inferiore, pari e superiore agli oneri finanziari, EBIT nullo, oneri finanziari
  nulli) è verificato anche con il calcolo dall'utile netto (utile netto + ammortamenti − capex
  − variazione del capitale circolante netto + rettifiche + net borrowing), calcolato a parte
  nello stesso riferimento: con `zero` senza imposte su una perdita ante imposte, con `credit`
  con un risparmio d'imposta.
