---
source: guides/claude-skill-and-plugin.md
source_hash: 233f3998864e
---
# Skill per Claude e plugin per Claude Code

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

- Nessuna release pubblicata di Fairmark include ancora il plugin o la build del file della
  skill. La prima sarà la release successiva alla 0.1.0-alpha.1.
- Fino ad allora, il plugin avvia il server della release 0.1.0-alpha.1 da PyPI, che non
  accetta l'opzione `--number-format` che il plugin gli passa, quindi il server si ferma
  all'avvio; la skill del plugin si carica. In Claude, la skill installa l'ultima release da
  PyPI, la 0.1.0-alpha.1, a cui manca una parte di ciò che la skill descrive, per esempio il
  catalogo dei codici (`fm.codes`) e le `diagnostics` di un risultato.
- Verificato con Claude Code 2.1.340: `claude plugin validate --strict` passa sul repository,
  e il plugin si installa da una copia locale del repository con una skill e un server MCP.
  Non ancora verificati: l'installazione da GitHub, l'avvio del server da parte di Claude Code
  e il caricamento del file della skill in Claude.

## I tuoi dati

- Con il plugin per Claude Code, ogni calcolo gira sul tuo computer. Fairmark non invia dati
  da nessuna parte: non ha telemetria e il motore non esegue input o output propri. Al primo
  avvio, uv scarica dal Python Package Index (PyPI) la release di Fairmark indicata dal
  plugin, `fairmark[mcp]`, con le sue dipendenze risolte in quel momento, senza un file di
  lock. Si scarica solo software.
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
- Accesso a PyPI dall'ambiente di esecuzione del codice, dove Claude installa Fairmark con
  `pip install fairmark`.

### Ottieni il file della skill

Il file della skill è un archivio zip la cui radice è la cartella `fairmark/`, come richiede
Claude. Si costruisce dal repository di Fairmark; un file allegato a ogni release non è ancora
disponibile. La build richiede [git](https://git-scm.com/) e [uv](https://docs.astral.sh/uv/).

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

La versione del plugin è la release di Fairmark, per esempio `0.1.0-alpha.1`. Claude Code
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

- Il plugin richiede uv sul tuo computer; le dipendenze di `fairmark[mcp]` sono risolte
  all'installazione senza un file di lock.
- Il formato dei numeri è un'impostazione a testo libero, non un elenco da cui scegliere: un
  elenco richiede Claude Code 2.1.271 o successivo, e le versioni precedenti rifiuterebbero
  l'intero plugin.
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
  plugin: dichiara il server MCP (`uvx --from fairmark[mcp]==<version> fairmark-mcp
  --number-format ...`) e l'opzione del formato dei numeri.
- La `version` della voce e il vincolo su `fairmark[mcp]` seguono la versione del progetto.
  Dopo `scripts/version.py bump`, esegui `python packaging/claude-code/plugin.py --write`;
  senza `--write` lo script si limita a controllarli.
- `packaging/claude-skill/build.py` costruisce il file della skill. Condivide con l'estensione
  per Claude Desktop le funzioni di versione, di controllo del tag di release e di archivio di
  `packaging/release_common.py`.
- `python/tests/distribution/test_claude_skill_and_plugin.py` verifica il front matter della
  skill, che nomini solo tool e funzioni Python esistenti, che il file della skill sia
  riproducibile e rifiutato fuori da un tag di release, che il plugin segua la versione del
  progetto, che il server che dichiara si avvii ed elenchi ogni tool, che ogni opzione letta
  dal server sia dichiarata, che gli script superino ruff e mypy in modalità strict e, quando
  il comando `claude` è installato, che `claude plugin validate --strict` passi.

Fonti: [Agent Skills specification](https://agentskills.io/specification),
[How to create custom skills](https://support.claude.com/en/articles/12512198-how-to-create-custom-skills)
(centro assistenza di Claude) e la documentazione di Claude Code:
[Plugin manifest reference](https://code.claude.com/docs/en/plugins-reference),
[Marketplace reference](https://code.claude.com/docs/en/plugins/marketplace-reference),
[Plugin loading reference](https://code.claude.com/docs/en/plugins/loading) e
[Extend Claude with skills](https://code.claude.com/docs/en/skills).
