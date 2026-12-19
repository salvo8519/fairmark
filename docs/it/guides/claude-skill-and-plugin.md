---
source: guides/claude-skill-and-plugin.md
source_hash: e5a69d021d08
---
# Skill per Claude e plugin per Claude Code

--8<-- "docs/_includes/development-version.it.md"

La skill di Fairmark spiega a Claude come lavorare con Fairmark: trovare il metodo, leggerne
lo schema degli input, estrarre gli input dai tuoi documenti, lasciare il calcolo al motore e
riportare il risultato con i passaggi di `explain` e le `diagnostics`. Chiede inoltre a Claude
di non calcolare mai da solo le cifre della valutazione. La skill è la cartella
`skills/fairmark/` del repository, nel formato [Agent Skills](https://agentskills.io/specification),
e Fairmark la offre in due forme:

| Forma | Per | Che cosa aggiunge | Come gira Fairmark |
| --- | --- | --- | --- |
| Skill per Claude | Claude, con le skill abilitate nel tuo account | La skill | Il pacchetto Python, nell'ambiente di esecuzione del codice di Claude |
| Plugin per Claude Code | Claude Code | La skill e il [server MCP](mcp.md) locale | Il server MCP, sul tuo computer |

Per Claude Desktop con il server MCP sul tuo computer, vedi
[Estensione per Claude Desktop](claude-desktop.md).

## Stato

- Il plugin e la build del file della skill sono disponibili dalla release 0.1.0-alpha.2. Il
  suo server conosce l'opzione `--number-format` che il plugin gli passa, e il suo pacchetto
  Python contiene il catalogo dei codici (`fm.codes`). In Claude, la skill installa la release
  della sua versione.
- Un plugin o un file della skill di una versione precedente indica la release 0.1.0-alpha.1,
  il cui server non conosce `--number-format` e si ferma all'avvio, e che non ha il catalogo
  dei codici: installa il plugin al tag di una release successiva.
- Verificato con Claude Code 2.1.340: `claude plugin validate --strict` passa sul repository,
  e il plugin si installa con una skill e un server MCP sia da una copia locale del repository
  sia da GitHub, con `claude plugin marketplace add salvo8519/fairmark@<branch>`. Verificato
  con uv 0.11.32, alla release 0.1.0-alpha.1: il comando del server del plugin installa la
  release che indica con la data limite delle dipendenze; la stessa verifica sulla
  0.1.0-alpha.2 segue la sua pubblicazione. Non ancora verificati: l'avvio del server da parte di
  Claude Code e il caricamento del file della skill in Claude.

## I tuoi dati

- Con il plugin per Claude Code, ogni calcolo gira sul tuo computer. Fairmark non invia dati
  da nessuna parte: non ha telemetria e il motore non esegue input o output propri. Al primo
  avvio, uv scarica dal Python Package Index (PyPI) la release di Fairmark indicata dal
  plugin, `fairmark[mcp]`. Per le sue dipendenze uv considera solo le distribuzioni caricate prima della data limite delle dipendenze della release, la data del commit del suo tag (`exclude-newer`), con Fairmark stesso escluso dal limite, quindi chiunque
  abbia la stessa versione del plugin installa lo stesso codice di terze parti. Si scarica
  solo software.
- Con la skill per Claude, il calcolo gira nell'ambiente di esecuzione del codice di Claude,
  non sul tuo computer. Fairmark comunque non invia nulla di suo, ma le cifre che dai a Claude
  sono elaborate in quell'ambiente, secondo i termini del tuo account Claude.
- In entrambi i casi, ciò che scrivi nella conversazione, comprese le cifre e i risultati, fa
  parte della tua conversazione con Claude ed è trattato secondo i termini del tuo account
  Claude. Fairmark non cambia questo.

## Skill per Claude

### Requisiti

- Un piano Claude con le skill e l'esecuzione del codice abilitate (vedi
  [How to create custom skills](https://support.claude.com/en/articles/12512198-how-to-create-custom-skills)).
- Accesso a PyPI dall'ambiente di esecuzione del codice, dove Claude installa la release di
  Fairmark della skill con `pip install "fairmark==<version>"`. La skill chiede a Claude di
  installare senza chiedere solo in un ambiente isolato di questo tipo, e di chiedere prima
  sul tuo computer.

### Ottieni il file della skill

Il file della skill è un archivio zip la cui radice è la cartella `fairmark/`, come richiede
Claude. Si costruisce dal repository di Fairmark. La build richiede [git](https://git-scm.com/) e [uv](https://docs.astral.sh/uv/).

```bash
git checkout v<version>                       # il tag di una release di Fairmark
uv run --no-project python packaging/claude-skill/build.py
# dist/claude-skill/fairmark-skill-<version>.zip
```

La skill descrive il motore della sua release, quindi la build gira solo sul tag di quella
release; solo per lo sviluppo, `--allow-untagged` costruisce comunque il file e stampa un
avviso. Prima di scrivere il file, la build controlla il front matter di `SKILL.md`: un
`name` di al massimo 64 lettere minuscole, cifre e trattini, uguale al nome della cartella, e
una `description` di al massimo 200 caratteri, il limite di Claude. Il file è archiviato senza
compressione, con data e permessi fissi, quindi lo stesso commit dà sempre lo stesso file.

### Installa

1. In Claude, apri **Customize > Skills** e carica il file zip.
2. Abilita la skill.

Il file della skill non è firmato. Ogni persona carica la skill nel proprio account; per i
piani Team ed Enterprise, il centro assistenza di Claude descrive come rendere una skill
disponibile a tutta l'organizzazione.

### Usa

Chiedi a Claude una valutazione come la chiederesti a un analista, per esempio: "Calcola il
VAN di -100, 60 e 60 a un tasso di attualizzazione del 10%." La skill chiede a Claude di
installare il pacchetto Python di Fairmark nel suo ambiente di esecuzione del codice, di
eseguire il metodo con esso e di riportare il risultato con i passaggi di `explain`.

## Plugin per Claude Code

### Requisiti

- [Claude Code](https://code.claude.com/docs/en/overview).
- [uv](https://docs.astral.sh/uv/) sul tuo computer: il plugin avvia il server con `uvx`.
- Una connessione a internet al primo avvio, per scaricare Python e la release di Fairmark
  indicata dal plugin.

### Installa

Il repository di Fairmark è un marketplace di plugin per Claude Code chiamato `fairmark`, con
un solo plugin, anch'esso chiamato `fairmark`. In Claude Code:

```text
/plugin marketplace add salvo8519/fairmark@v<version>
/plugin install fairmark@fairmark
```

Oppure dalla shell:

```bash
claude plugin marketplace add salvo8519/fairmark@v<version>
claude plugin install fairmark@fairmark
```

Aggiungi il marketplace al tag di una release di Fairmark: la skill e il server appartengono
così alla stessa release. Senza `@v<version>`, Claude Code legge il ramo predefinito, la cui
skill può descrivere funzionalità che la release indicata dal suo server non ha ancora.

La versione del plugin è la release di Fairmark, per esempio `0.1.0-alpha.2`. Claude Code
mantiene la copia installata finché quella versione non cambia.

### Usa

Claude usa la skill quando una richiesta chiede una cifra di valutazione; puoi anche
richiamarla con `/fairmark:fairmark`. Il server MCP dà a Claude un tool per metodo, e Claude
Code mostra il nome di ogni tool con un proprio prefisso. Ciò che Claude riceve dal server è
descritto in [Che cosa riceve il client](mcp.md#che-cosa-riceve-il-client).

I risultati sono calcoli derivati dal metodo, dalle convenzioni e dagli input usati, non
consulenza: verificali prima di farvi affidamento (vedi il [disclaimer](../disclaimer.md)).

### Impostazioni

| Impostazione | Valori | Predefinito |
| --- | --- | --- |
| Formato dei numeri (`number_format`) | `standard` (`1000.5`) oppure `it` (italiano, `1.000,5`) | `standard` |

Modificala con `/plugin configure fairmark@fairmark` in Claude Code. Il formato dei numeri è
quello di `fairmark-mcp --number-format` (vedi
[Numeri nel formato italiano](mcp.md#numeri-nel-formato-italiano)). Qualsiasi altro valore
ferma il server all'avvio con il report di errore `FM-E001`. Per correggerlo, scegli
`standard` oppure `it`.

## Senza il plugin

Per dare a Claude Code la skill senza il server, copia `skills/fairmark/` in
`~/.claude/skills/fairmark/` oppure nella cartella `.claude/skills/fairmark/` del tuo progetto
(vedi [Claude Code, Codex e altri agenti di sviluppo](coding-agents.md)). Claude usa allora il
pacchetto Python o la riga di comando `fairmark`, se installati.

## Limiti

- Il plugin richiede uv sul tuo computer, in una versione che supporti
  `--exclude-newer-package` con il valore `false` (verificato con uv 0.11.32; il
  [riferimento delle impostazioni di uv](https://docs.astral.sh/uv/reference/settings/) non
  indica la prima versione).
- La data limite delle dipendenze restringe ogni dipendenza di `fairmark[mcp]` alle versioni
  pubblicate prima della release, ma uv le risolve comunque al primo avvio: non c'è un file di
  lock, quindi una versione di una dipendenza ritirata da PyPI dopo la release cambia ciò che
  viene installato.
- In Claude, `pip` installa la release fissata di Fairmark con le sue dipendenze alle versioni
  più recenti: pip non offre una data limite nel comando della skill.
- Il formato dei numeri è un'impostazione a testo libero, non un elenco da cui scegliere:
  secondo il
  [riferimento del manifest dei plugin](https://code.claude.com/docs/en/plugins/manifest-reference#limit-a-field-to-fixed-options),
  un elenco richiede Claude Code 2.1.271 o successivo, e le versioni precedenti non possono
  caricare il plugin.
- Il plugin elenca ogni tool con il suo schema completo; le opzioni `--areas` e `--compact`
  del server non sono offerte come impostazioni.
- Il file della skill si costruisce dal repository; non è ancora allegato alle release e non è
  firmato.
- Il plugin non è elencato nella directory dei plugin di Anthropic: si installa dal repository
  di Fairmark.

## Per i maintainer

- `skills/fairmark/SKILL.md` è l'unica fonte della skill. Entrambe le forme la usano senza
  modifiche.
- `.claude-plugin/marketplace.json` è il marketplace. La sua voce di plugin punta a
  `./skills/fairmark`, una cartella senza `plugin.json`, quindi la voce è il manifest del
  plugin: dichiara il server MCP (`uvx --exclude-newer <cutoff> --exclude-newer-package
  fairmark=false --from fairmark[mcp]==<version> fairmark-mcp --number-format ...`) e
  l'opzione del formato dei numeri.
- `packaging/release.json` registra la data limite delle dipendenze della versione del
  progetto: la data del commit del tag di release in UTC oppure, quando `--write` gira prima
  che il tag esista (nella pull request di release), il momento della scrittura. Entrambe
  precedono il caricamento della release su PyPI, ed è per questo che Fairmark stesso è
  escluso dal limite. Il bundle per Claude Desktop usa la stessa data limite.
- `packaging/pins.py` mantiene ogni valore fissato sulla versione del progetto: la `version`
  della voce, gli argomenti del server, la data limite e la release che `SKILL.md` installa.
  Dopo `scripts/version.py bump`, esegui `python packaging/pins.py --write`; senza `--write`
  lo script si limita a controllarli, e i test falliscono finché non seguono la nuova
  versione.
- `packaging/claude-skill/build.py` costruisce il file della skill. Condivide con l'estensione
  per Claude Desktop le funzioni di versione, di controllo del tag di release e di archivio di
  `packaging/release_common.py`.
- `python/tests/distribution/test_claude_skill_and_plugin.py` verifica il front matter della
  skill, che nomini solo tool e funzioni Python esistenti e che i suoi link siano solo URL
  assoluti, che il file della skill sia riproducibile e rifiutato fuori da un tag di release o
  con un'altra release fissata, che ogni valore fissato e la data limite seguano la versione
  del progetto, che il server dichiarato dal plugin si avvii ed elenchi ogni tool, che ogni
  opzione letta dal server sia dichiarata e, quando il comando `claude` è installato, che
  `claude plugin validate --strict` passi. `test_packaging_code.py` esegue ruff e mypy in
  modalità strict su ogni cartella e script di `packaging/`.

Fonti: [Agent Skills specification](https://agentskills.io/specification),
[How to create custom skills](https://support.claude.com/en/articles/12512198-how-to-create-custom-skills)
(centro assistenza di Claude) e la documentazione di Claude Code:
[Plugin manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference),
[Marketplace reference](https://code.claude.com/docs/en/plugins/marketplace-reference),
[Plugin loading reference](https://code.claude.com/docs/en/plugins/loading) e
[Extend Claude with skills](https://code.claude.com/docs/en/skills); per uv, il
[riferimento delle impostazioni](https://docs.astral.sh/uv/reference/settings/)
(`exclude-newer`, `exclude-newer-package`).
