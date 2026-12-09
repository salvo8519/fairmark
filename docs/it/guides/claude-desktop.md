---
source: guides/claude-desktop.md
source_hash: 2482bd7f7e52
---
# Estensione per Claude Desktop

L'estensione Fairmark per Claude Desktop mette ogni metodo di Fairmark a disposizione di
Claude senza un IDE, un terminale o un file di configurazione: installi un solo file e Claude
calcola le valutazioni con il motore Fairmark sul tuo computer. L'estensione è un
[MCP Bundle](https://github.com/modelcontextprotocol/mcpb) (`.mcpb`), il formato che Claude
Desktop installa con un clic. Avvia lo stesso server locale descritto in
[Server MCP](mcp.md).

## I tuoi dati restano sul tuo computer

- Ogni calcolo avviene sul tuo computer. Fairmark non invia dati da nessuna parte: non ha
  telemetria e il motore non esegue alcuna operazione di input o output propria.
- Al primo avvio Claude Desktop scarica Python e il software Fairmark dal Python Package Index
  (PyPI). Viene scaricato solo software; nessun dato finanziario viene inviato.
- Ciò che scrivi nella conversazione, comprese le cifre che fornisci a Claude e i risultati
  che riporta, fa parte della tua conversazione con Claude ed è trattato secondo le condizioni
  del tuo account Claude, come in ogni conversazione. Fairmark non cambia questo.

## Requisiti

- Claude Desktop su macOS o Windows (le piattaforme dichiarate dall'estensione).
- Una connessione a internet al primo avvio, per scaricare Python e la release di Fairmark
  indicata dall'estensione.

## Ottieni il file dell'estensione

Il file dell'estensione si costruisce dal repository di Fairmark. Un file allegato a ogni
release di Fairmark non è ancora disponibile.

```bash
git checkout v<version>                       # il tag di una release di Fairmark
uv run python packaging/claude-desktop/build.py
# dist/claude-desktop/fairmark-<version>.mcpb
```

L'estensione installa da PyPI la release di Fairmark della stessa versione, quindi va
costruita dal tag di una release che include `packaging/claude-desktop/`. Se è costruita da
qualsiasi altro commit, la build stampa un avviso: il server installato da PyPI potrebbe non
corrispondere a quel commit, per esempio potrebbe non avere un'opzione che l'estensione gli
passa. Il file è lo stesso su macOS e Windows, e lo stesso commit produce sempre lo stesso
file.

## Installa

1. Apri il file `.mcpb` con Claude Desktop in uno di questi modi:
   - fai doppio clic sul file;
   - trascinalo nella finestra di Claude Desktop;
   - in Claude Desktop apri **Settings > Extensions > Advanced settings > Install
     Extension...** e selezionalo.
2. Controlla i dettagli dell'estensione e scegli il formato numerico (vedi sotto).
3. Completa l'installazione. Il primo avvio richiede più tempo, mentre Python e Fairmark
   vengono scaricati.

Il file dell'estensione non è firmato. Ogni persona installa l'estensione sul proprio
computer.

## Uso

Chiedi a Claude una valutazione come la chiederesti a un analista, per esempio: "Calcola il
VAN di -100, 60 e 60 a un tasso di attualizzazione del 10%." Claude estrae gli input, chiama
il tool di Fairmark e riporta il risultato con i passaggi di `explain`. Ciò che Claude riceve
è descritto in [Che cosa riceve il client](mcp.md#che-cosa-riceve-il-client): un tool per
metodo, lo stato di ogni metodo (un risultato da un metodo in anteprima, `preview`, è
segnalato come tale) e il rapporto di errore che permette a Claude di correggere una chiamata
rifiutata.

I risultati sono calcoli derivati dal metodo, dalle convenzioni e dagli input usati, non una
consulenza: verificali prima di farvi affidamento (vedi le [avvertenze legali](../disclaimer.md)).

## Impostazioni

| Impostazione | Valori | Predefinito |
| --- | --- | --- |
| Formato numerico | `standard` (`1000.5`) oppure `it` (formato italiano, `1.000,5`) | `standard` |

Il formato numerico è quello di `fairmark-mcp --number-format` (vedi
[Numeri nel formato italiano](mcp.md#numeri-nel-formato-italiano)). Qualsiasi altro valore
ferma l'estensione all'avvio con il rapporto di errore `FM-E001`; correggilo nelle
impostazioni dell'estensione.

## Limiti

- L'estensione usa il tipo di server `uv` del formato MCP Bundle (versione del manifest 0.4),
  che la documentazione di MCPB indica come sperimentale.
- L'estensione elenca ogni tool con il suo schema completo; le opzioni `--areas` e
  `--compact` del server non sono offerte come impostazioni.
- Il file dell'estensione si costruisce dal repository; non è ancora allegato alle release e
  non è firmato.

## Per i maintainer

Il bundle è definito in `packaging/claude-desktop/`: il modello del manifest, il punto di
ingresso `server.py`, l'icona e `build.py`. La build aggiunge la versione del progetto
(`Cargo.toml`), fissa `fairmark[mcp]` alla stessa release e convalida il manifest rispetto
allo schema ufficiale della versione 0.4 del manifest (incluso in
`packaging/claude-desktop/vendor/`). `python/tests/distribution/test_claude_desktop_bundle.py`
verifica che il manifest sia valido, che il bundle segua la versione del progetto e che il
server che dichiara si avvii ed elenchi ogni tool.

Fonti: [Build a desktop extension with MCPB](https://claude.com/docs/connectors/building/mcpb)
(documentazione di Claude) e il [repository MCPB](https://github.com/modelcontextprotocol/mcpb)
(specifica del manifest, CLI ed esempi).
