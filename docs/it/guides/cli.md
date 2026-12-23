---
source: guides/cli.md
source_hash: 3b8ee98965b8
---
# Riga di comando

--8<-- "docs/_includes/development-version.it.md"

Il binario `fairmark` legge JSON e scrive JSON. Gli errori vanno su stderr come JSON, con un
codice di uscita diverso da zero.

## Installare la riga di comando

La riga di comando è il crate Rust `fairmark-cli`, che si installa con Cargo (richiede una
toolchain Rust, vedi [rustup](https://rustup.rs/)):

```bash
cargo install fairmark-cli --version 0.1.0-alpha.2 --locked   # installa il binario `fairmark`
```

Il pacchetto Python installa la libreria e il comando del server MCP, `fairmark-mcp`; non
installa il comando `fairmark`. Le release non allegano binari precompilati della riga di
comando, quindi Cargo è il modo di installarla. Per installare la versione di sviluppo descritta
in questo sito, usa `cargo install --git https://github.com/salvo8519/fairmark fairmark-cli --locked`.

## Comandi

Codici di uscita:

| Codice | Significato |
| --- | --- |
| `0` | Successo: il risultato è stato scritto su stdout, oppure il lettore ha chiuso la pipe in anticipo |
| `1` | Errore: il report JSON su stderr riporta il codice, il messaggio, il pointer del campo da correggere, il sottotipo, la correzione e tutti gli errori dell'input trovati (vedi [il report di errore](../reference/errors.md#il-report-di-errore)); `verify` esce con `1` anche quando il risultato non coincide |
| `2` | Riga di comando non valida (sottocomando od opzione sconosciuti); il messaggio è quello del parser degli argomenti |

Quando il programma che legge l'output si ferma prima, come in `fairmark methods | head -1`,
`fairmark` smette di scrivere ed esce con `0`, senza nulla su stderr. È il lettore ad aver
scelto di fermarsi, quindi non è un errore, e gli script con `set -o pipefail` non falliscono
per questo. Il comportamento è diverso da quello di strumenti C come `cat`, che vengono
terminati dal segnale `SIGPIPE` e nella shell riportano `141`.

```bash
fairmark methods                                   # elenca i metodi, con versione e stato
fairmark schema dcf.fcff                           # JSON Schema degli input
fairmark schema dcf.fcff --output                  # JSON Schema del valore del risultato
fairmark schema dcf.fcff --envelope                # JSON Schema del risultato completo,
                                                   # con il report di errore ($defs)
fairmark run dcf.fcff --input company.json         # risultato completo: value, explain, meta
fairmark run dcf.fcff --input company.json --value-only
cat company.json | fairmark run dcf.fcff           # funziona anche da stdin
fairmark run dcf.fcff --input company.json --number-format it   # "1.000,5" vale 1000,5
fairmark verify result.json --input company.json   # riproduce e confronta
fairmark codes                                     # catalogo dei codici di errore e di avvertenza
fairmark codes --warnings                          # solo le avvertenze (--errors: solo gli errori)
fairmark codes FM-E004                             # una sola voce
```

`fairmark codes` stampa il [catalogo dei codici](../reference/errors.md#il-catalogo-dei-codici):
per ogni codice il significato, i valori di `reason` che può avere, la correzione, i metodi che
possono emetterlo e la versione del motore che lo ha introdotto. Un codice sconosciuto termina
con `1` e l'errore `FM-E028`, il cui `expected` elenca tutti i codici noti; un codice
dell'altro tipo, come `fairmark codes --errors FM-W001`, termina con `1` e `FM-E001`
`conflict`.

`--number-format it` legge le stringhe decimali dell'input nel formato italiano (vedi
[formati numerici](../reference/number-formats.md)); senza, sono lette nel formato standard.
`fairmark verify` non accetta opzioni: rilegge l'input nel formato che il risultato salvato
registra in `meta.number_format`, quindi un risultato calcolato con `--number-format it` è
verificato con `it`. Un risultato della versione 1 dell'envelope non registra alcun formato ed è
letto nel formato standard. I decimali del valore salvato sono confrontati nel loro
[testo canonico](../concepts/audit-trail.md#un-solo-testo-per-un-decimale): un risultato
salvato con zeri finali, come li scriveva 0.1.0-alpha.1, risulta verificato quando i suoi
numeri sono gli stessi; un'etichetta o un id è confrontato come è salvato.

### Verificare un risultato salvato

`fairmark verify` stampa un report JSON, su stdout quando il risultato è verificato (uscita `0`)
e su stderr quando non lo è (uscita `1`). Il report confronta e spiega; non calcola da sé alcun
valore finanziario (SPEC-0008 R31):

| Campo | Contenuto |
| --- | --- |
| `verified` | `true` quando `same_input_hash` e `same_value` sono entrambi veri |
| `same_input_hash`, `same_value` | Se `meta.input_hash` e `value` sono uguali a quelli di una nuova esecuzione (decimali nel testo canonico) |
| `engine_version` | La versione del motore che ha eseguito la nuova esecuzione |
| `stored`, `current` | `{engine_version, method_version, envelope_version}` del risultato salvato e della nuova esecuzione; `null` dove il risultato salvato non lo registra |
| `method_version_differs`, `envelope_version_differs` | Se il risultato salvato è stato prodotto con un'altra versione del metodo o dell'envelope |
| `value_differences` | `{leaves_compared, leaves_equal, different, only_stored, only_current}`: le foglie di `value` presenti da entrambe le parti, quante sono uguali, e i JSON pointer delle foglie che differiscono, che ha solo il risultato salvato o solo la nuova esecuzione; ogni lista contiene al massimo 50 pointer (`lists_truncated` dice quando ce ne sono di più) |
| `explanation` | Perché il risultato è verificato o no, in parole semplici, con le versioni e i primi pointer che differiscono |
| `how_to_verify` | Che cosa fare, oppure `null` quando il risultato è verificato con le stesse versioni del metodo e dell'envelope |
| `release` | Il `meta.engine_version` del risultato salvato quando è una versione di rilascio (`MAJOR.MINOR.PATCH`, con un eventuale `-alpha`, `-beta` o `-rc` e il suo numero), altrimenti `null` |
| `install` | `{cargo, pip}`, i comandi che installano quel rilascio, quando `how_to_verify` li propone; altrimenti `null` |

`how_to_verify` segue queste regole, in questo ordine:

- Il risultato è verificato e le sue versioni del metodo e dell'envelope sono quelle attuali:
  `null`, anche quando differisce solo la versione del motore.
- Il risultato salvato non ha `meta.engine_version`: il report dice che servirebbe questo campo
  per indicare il rilascio, e propone di conservare il `meta` completo che `fairmark run` scrive
  con ogni risultato salvato.
- Il suo `meta.engine_version` non è una versione di rilascio: nessun rilascio è indicato e
  nessun comando è proposto (`release` e `install` sono `null`); il testo non è mai copiato in un
  comando.
- La versione del metodo o dell'envelope è diversa, oppure la versione del motore è diversa da
  quella attuale: il report indica il rilascio che ha prodotto il risultato e come installarlo,
  in `how_to_verify` e in `install`: `cargo install fairmark-cli --version <versione> --locked`
  per questa riga di comando, oppure `pip install fairmark==<versione>` per l'SDK Python (la
  versione nella grafia di Python, come la scrive `scripts/version.py`: `0.1.0a2` per
  `0.1.0-alpha.2`, `1.0.0rc0` per `1.0.0-rc`), poi eseguire il metodo sullo stesso input con quel
  rilascio. Un risultato salvato da una build di sviluppo (un commit non rilasciato) registra
  l'ultimo rilascio precedente, che può non eseguire la versione del metodo salvata (per esempio
  `0.1.0-alpha.2` con una versione del metodo pubblicata dopo): un risultato così va riprodotto
  dal commit sorgente che lo ha prodotto. Il motore non sa quali versioni dei metodi esegue un
  rilascio: quell'elenco è nello storico degli schemi, che `fairmark verify` non legge.
- Altrimenti le versioni sono tutte uguali, e una differenza significa che l'input indicato non è
  quello del risultato salvato, oppure che il risultato salvato è stato modificato dopo essere
  stato prodotto: `how_to_verify` chiede di controllare il file indicato con `--input`. Di un
  risultato salvato senza `meta.input_hash` si dice che non lo registra.

Per esempio, un risultato di `analysis.sensitivity` versione 3 con una cella in errore,
verificato con un motore che esegue la versione 4, riporta `method_version_differs` `true`, le
versioni salvata e attuale, le foglie dell'errore registrato che differiscono
(`/cells/0/4/error/message` in `different`, `/cells/0/4/error/pointer` in `only_current`), e i
comandi che installano il rilascio che lo ha prodotto.

Esempio di input:

```json
{
  "stages": [
    {"periods": 5, "projection": "given",
     "flows": ["1200000", "1350000", "1500000", "1600000", "1700000"]}
  ],
  "cash_flow_terms": "nominal",
  "discount_rate_terms": "nominal",
  "wacc": "0.095",
  "timing": "mid_period",
  "terminal_discount_time": "horizon",
  "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
  "net_financial_position": {"gross_debt": "3100000", "cash": "0"}
}
```

## Schemi dei risultati

`fairmark schema <metodo> --output` stampa il JSON Schema del `value` del risultato così come
il motore lo scrive: ogni decimale è una stringa conforme a `^-?\d+(\.\d+)?$`, un campo che
può mancare non è `required` e un campo che può essere `null` lo dichiara. `--envelope` stampa
lo schema del risultato completo, con `explain` e `meta`. Lo schema di output di ogni versione
del metodo è conservato in `schemas/<metodo>/v<N>.output.json`; una modifica incompatibile è
una nuova versione del metodo (vedi
[versioni dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-versions),
in inglese). Un valore aggiunto a un'enumerazione di output non è una modifica incompatibile:
un client accetta i valori enumerati che non conosce.

Lo schema di input (`fairmark schema <method>`) contrassegna ogni campo decimale che contiene un
importo in unità monetarie con `x-fairmark-unit: "amount"`, ammette `null` per ogni campo non
obbligatorio e indica ogni valore predefinito documentato nella parola chiave `default`. I codici
di errore e di avvertenza nello schema dell'envelope hanno il pattern `^FM-E[0-9]{3}$` o
`^FM-W[0-9]{3}$` e l'annotazione `x-fairmark-codes`, che indica il [catalogo dei
codici](../reference/errors.md#il-catalogo-dei-codici).

Un campo che contiene l'input o l'output di un altro metodo, come `solved_input` e `inner_value`
di `analysis.goal_seek`, riporta `x-fairmark-input-of` o `x-fairmark-output-of`: un JSON pointer
(RFC 6901) all'id di quel metodo, relativo all'oggetto che contiene il campo (`/inner_method/id`
per la ricerca obiettivo, il cui `inner_method` è nello stesso oggetto). Il suo schema è lo
schema di input o di output di quel metodo.
