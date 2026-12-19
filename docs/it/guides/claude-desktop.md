---
source: guides/claude-desktop.md
source_hash: 87c5d46f2654
---
# Estensione per Claude Desktop

--8<-- "docs/_includes/development-version.it.md"

L'estensione Fairmark per Claude Desktop è pensata per mettere ogni metodo di Fairmark a
disposizione di Claude senza un IDE o un file di configurazione: installi un solo file e
Claude calcola le valutazioni con il motore Fairmark sul tuo computer. L'estensione è un
[MCP Bundle](https://github.com/modelcontextprotocol/mcpb) (`.mcpb`), il formato che Claude
Desktop installa con un clic. Avvia lo stesso server locale descritto in
[Server MCP](mcp.md).

## Stato

L'estensione è disponibile dalla release 0.1.0-alpha.2, che porta l'opzione
`--number-format` del server che l'estensione gli passa. Un bundle di una versione precedente
indica la release 0.1.0-alpha.1, il cui server non conosce quell'opzione e si ferma
all'avvio. L'estensione è costruita e testata nel repository e non è ancora allegata alle
release: il file si costruisce dal repository, come descritto sotto. La sua prima esecuzione
in una vera installazione di Claude Desktop è ancora da registrare.

## I tuoi dati restano sul tuo computer

- Ogni calcolo avviene sul tuo computer. Fairmark non invia dati da nessuna parte: non ha
  telemetria e il motore non esegue alcuna operazione di input o output propria.
- Al primo avvio uv (eseguito da Claude Desktop) scarica un interprete Python e installa dal
  Python Package Index (PyPI) la release di Fairmark indicata dall'estensione,
  `fairmark[mcp]`. Per le dipendenze di quella release (la libreria `mcp` e le sue
  dipendenze) uv considera solo le distribuzioni caricate prima della data limite delle
  dipendenze della release, la data del commit del suo tag (`[tool.uv] exclude-newer` nel
  `pyproject.toml` dell'estensione), con Fairmark stesso escluso dal limite, quindi chiunque
  abbia la stessa versione dell'estensione installa lo stesso codice di terze parti. Viene
  scaricato solo software; nessun dato finanziario viene inviato.
- Ciò che scrivi nella conversazione, comprese le cifre che fornisci a Claude e i risultati
  che riporta, fa parte della tua conversazione con Claude ed è trattato secondo le condizioni
  del tuo account Claude, come in ogni conversazione. Fairmark non cambia questo.

## Requisiti

- Claude Desktop su macOS o Windows (le piattaforme dichiarate dall'estensione), in una
  versione che supporti la versione 0.4 del manifest del formato MCP Bundle e il suo tipo di
  server `uv`. La documentazione di MCPB non indica la prima versione di Claude Desktop che lo
  fa, quindi l'estensione non dichiara una versione minima.
- Una connessione a internet al primo avvio, per scaricare Python e la release di Fairmark
  indicata dall'estensione.

## Ottieni il file dell'estensione

Il file dell'estensione si costruisce dal repository di Fairmark. La build richiede [git](https://git-scm.com/) e
[uv](https://docs.astral.sh/uv/); non compila il motore Rust.

```bash
git checkout v<version>                       # il tag di una release di Fairmark
uv run --no-project --with jsonschema python packaging/claude-desktop/build.py
# dist/claude-desktop/fairmark-<version>.mcpb
```

L'estensione installa da PyPI la release di Fairmark della stessa versione, quindi la build
funziona solo sul tag di quella release, e la release deve includere
`packaging/claude-desktop/`. Su qualsiasi altro commit la build si ferma con un errore: il
server installato da PyPI potrebbe non corrispondere a quel commit, per esempio potrebbe non
avere un'opzione che l'estensione gli passa. Solo per lo sviluppo, `--allow-untagged` produce
comunque il file e stampa un avviso.

Il file è lo stesso su macOS e Windows. I suoi elementi sono archiviati senza compressione,
con data e permessi fissi, quindi lo stesso commit produce sempre lo stesso file, byte per
byte.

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
ferma l'estensione all'avvio: il server scrive il rapporto di errore `FM-E001` nel suo output
di errore, che Claude Desktop conserva nel log dell'estensione. Per correggerlo, scegli
`standard` oppure `it` nelle impostazioni dell'estensione.

## Limiti

- L'estensione usa il tipo di server `uv` del formato MCP Bundle (versione del manifest 0.4).
  Il README degli strumenti ufficiali MCPB (pacchetto npm `@anthropic-ai/mcpb` 2.1.2) indica
  questo runtime come sperimentale.
- L'impostazione del formato numerico arriva al server attraverso gli argomenti di
  `mcp_config` nel manifest. Per il tipo di server `uv` la specifica MCPB rende `mcp_config`
  facoltativo (l'esecuzione è gestita dall'applicazione host), quindi non è verificato che
  Claude Desktop passi l'impostazione finché l'estensione non viene provata in una vera
  installazione.
- La data limite delle dipendenze restringe ogni dipendenza di `fairmark[mcp]` alle versioni
  pubblicate prima della release, ma uv le risolve comunque al primo avvio: non c'è un file di
  lock, quindi una versione di una dipendenza ritirata da PyPI dopo la release cambia ciò che
  viene installato. La data limite è letta da `uv run` nella cartella dell'estensione, come
  dichiara il `mcp_config` del manifest; non è verificato che Claude Desktop esegua così il
  tipo di server `uv` (vedi il punto precedente). Verificato con uv 0.11.32.
- L'estensione elenca ogni tool con il suo schema completo; le opzioni `--areas` e
  `--compact` del server non sono offerte come impostazioni.
- Il file dell'estensione si costruisce dal repository; non è ancora allegato alle release e
  non è firmato.

## Per i maintainer

Il bundle è definito in `packaging/claude-desktop/`: il modello del manifest, il punto di
ingresso `server.py`, l'icona e `build.py`. Lo script di build condivide con la
[skill e il plugin](claude-skill-and-plugin.md) le funzioni di versione, di controllo del tag
di release, di data limite delle dipendenze e di archivio di `packaging/release_common.py`, e
le impostazioni del controllo dei tipi di `packaging/mypy.ini`. La build aggiunge la versione
del progetto (`Cargo.toml`), fissa `fairmark[mcp]` alla stessa release, scrive la data limite
delle dipendenze di `packaging/release.json` (vedi
[la guida alla skill e al plugin](claude-skill-and-plugin.md#per-i-maintainer)) e convalida
il manifest rispetto allo schema ufficiale della versione 0.4 del manifest (incluso in
`packaging/claude-desktop/vendor/`).
`python/tests/distribution/test_claude_desktop_bundle.py` verifica che il manifest sia
valido, che il bundle segua la versione del progetto e la sua data limite delle dipendenze,
che l'archivio sia riproducibile, che la build rifiuti un commit che non è il tag di release
e che il server che dichiara si avvii ed elenchi ogni tool; `test_packaging_code.py` esegue
ruff e mypy in modalità strict sullo script di build.

Fonti: [Build a desktop extension with MCPB](https://claude.com/docs/connectors/building/mcpb)
(documentazione di Claude), il [repository MCPB](https://github.com/modelcontextprotocol/mcpb)
(specifica del manifest, CLI ed esempi), il README del pacchetto npm `@anthropic-ai/mcpb`
2.1.2 e, per la data limite delle dipendenze, il
[riferimento delle impostazioni di uv](https://docs.astral.sh/uv/reference/settings/).
