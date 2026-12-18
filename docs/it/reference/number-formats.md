---
source: reference/number-formats.md
source_hash: 329d8cab14c6
---
# Formati numerici

--8<-- "docs/_includes/development-version.it.md"

I formati numerici sono disponibili dalla prossima release. Fairmark legge ogni decimale di
un input come stringa in un solo formato numerico, così un
valore non è mai interpretato per supposizione. Il formato è un'opzione di esecuzione,
`number_format`, dichiarata da chi chiama; non è un campo dello schema di alcun metodo. Oggi
esistono due formati: `standard`, il predefinito, e `it`, il formato italiano. I risultati sono
sempre scritti nel formato standard.

| Formato | Separatore decimale | Separatore delle migliaia | Esempi | Pattern di una stringa decimale |
| --- | --- | --- | --- | --- |
| `standard` | punto | nessuno | `"1000.5"`, `"-0.095"`, `"1e-3"` | `^-?\d+(\.\d+)?([eE][+-]?\d+)?$` |
| `it` | virgola | punto, a gruppi di tre | `"1.000,5"`, `"-0,095"`, `"12.500"`, `"1000"` | `^-?([1-9]\d{0,2}(\.\d{3})+|\d+)(,\d+)?$` |

## Perché dichiarare un formato

Un agente che copia cifre da un documento italiano, un bilancio o un business plan, trova
`12.500` per dodicimilacinquecento e `0,10` per un decimo. Letta nel formato standard,
`"12.500"` sarebbe dodici e mezzo. Invece di indovinare, Fairmark chiede a chi chiama di
dichiarare il formato una volta per esecuzione:

- con `standard`, `"12.500"` è letto come è scritto (dodici e mezzo, `12.5`); su un campo di
  importo il risultato porta l'avvertenza `FM-W018` con la lettura italiana (12500), e una
  stringa con la virgola decimale o con più punti (`"1.000,5"`) è rifiutata con `FM-E001`
  `type`, la cui correzione riporta il valore riscritto nel formato standard
  (`write 1000.5 for "1.000,5"`);
- con `it`, `"12.500"` vale 12500 e `"1.000,5"` vale 1000,5, letti senza avvertenze. Una
  stringa fuori dalla grammatica italiana (`"1,000.5"`, `"0.095"`, `"1e-3"`) è rifiutata con
  `FM-E001` `type` al suo pointer; `expected` indica la forma italiana e la correzione riscrive
  il valore (`write 0,095 for "0.095"`).

La regola del motore è "rifiutare, avvertire o accettare" (ADR 0014 G7.1): una stringa
certamente sbagliata nel formato dichiarato è rifiutata con una correzione, una valida ma
ambigua è accettata con un'avvertenza, e una stringa certamente giusta è accettata senza
segnalazioni.

## Cosa cambia il formato

- **Solo le stringhe decimali.** I numeri JSON sono letti allo stesso modo in entrambi i
  formati; date, interi come un numero di periodi ed enumerazioni non sono decimali.
- **Ogni stringa decimale dell'input**, compreso il `base_input` di un'analisi.
- **Non il risultato.** I valori letti sono gli stessi: `"1.000,5"` con `it` e `"1000.5"` con
  `standard` danno lo stesso risultato e lo stesso `meta.input_hash`. I risultati sono scritti
  nel formato standard; per riusare un risultato come input, usare `standard`.
- **La tracciabilità del calcolo.** Ogni risultato registra il formato in `meta.number_format`
  (versione 2 dell'envelope), `standard` quando l'opzione non è indicata. Il campo non è un
  campo dell'input: non è elencato in `meta.defaults_applied` e non entra in `meta.input_hash`.
  Con `it` il risultato elenca inoltre la convenzione "numbers read in the Italian format
  (number_format it)" in `explain.conventions`. L'arrotondamento in lettura (`FM-W001`) si
  applica al valore letto, come con `standard`.
- **Un formato sconosciuto** (per esempio `fr`) è rifiutato con `FM-E001` `enum`, senza pointer
  e con `expected` `["standard", "it"]`. Il formato non fa parte dello schema di alcun metodo,
  quindi un ulteriore formato è un nuovo valore dell'opzione e non cambia alcuno schema dei
  metodi.

## Dichiarare il formato su ogni canale

| Canale | Come si dichiara il formato |
| --- | --- |
| Riga di comando | `fairmark run <method> --number-format it` |
| Python | `fairmark.run(method, inputs, number_format="it")`, `fairmark.run_json(...)` e ogni helper dei metodi |
| Function calling | quando si costruiscono i tool, per esempio `fairmark.tools.anthropic(number_format="it")`, con la stessa parola chiave per ogni provider e per LangChain |
| Server MCP | all'avvio, `--number-format it`, nelle modalità stdio e HTTP |

Per il function calling e MCP il formato è fissato quando si configurano i tool, mai scelto dal
modello a ogni chiamata: lo schema che il modello vede dichiara il pattern di quel formato in
ogni campo decimale e indica il formato nelle descrizioni, e ogni chiamata è letta in quel
formato. Il profilo portabile dei tool, che non porta pattern, indica il formato solo nelle
descrizioni del tool e dei campi.

## Schemi e campi di importo

Gli schemi di input pubblicati in `schemas/` descrivono il formato `standard`: il `pattern` di
ogni campo decimale è la grammatica standard. Un client che valida rispetto a essi invia stringhe
standard o numeri JSON. Gli schemi dei tool costruiti per un formato dichiarano invece il pattern
di quel formato.

`FM-W018` riguarda solo i campi di importo. Ogni schema di input li contrassegna con
l'annotazione `x-fairmark-unit: "amount"`, che non impone vincoli e indica a un client quali
campi contengono importi in unità monetarie. I tool di function calling mantengono il
contrassegno nel profilo predefinito e lo rimuovono nel profilo portabile, dove la descrizione
del campo indica l'unità.

## Verificare un risultato

`fairmark verify` rilegge l'input nel formato che il risultato salvato registra in
`meta.number_format`, quindi un risultato calcolato con `it` è verificato con `it`. Un risultato
della versione 1 dell'envelope non registra alcun formato ed è letto nel formato standard.

## Aggiungere un formato

Un ulteriore formato, per esempio `de`, è un nuovo valore di `number_format`, aggiunto dai
maintainer: il motore acquisisce la sua grammatica e la riscrittura delle sue stringhe nella
grammatica standard, e ogni canale lo offre tramite la stessa opzione. Nessuno schema dei metodi
e nessuna versione dei metodi cambia. L'enumerazione di `meta.number_format` acquisisce il
valore, una modifica additiva (i client accettano i valori enumerati che non conoscono).
