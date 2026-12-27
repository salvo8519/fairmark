---
source: guides/quickstart-n8n.md
source_hash: f2d978f5aae0
---
# Guida rapida: n8n

Da un workflow vuoto a una prima valutazione in n8n, con i suoi nodi MCP Client e il server MCP
di Fairmark. Non serve un nodo personalizzato.

## Prima di iniziare

- Un'istanza di n8n in esecuzione. Questa pagina è stata verificata con n8n 2.50.20: il nodo
  MCP Client è stato eseguito contro il server di Fairmark; il percorso con AI Agent del punto 3
  non è stato eseguito.
- [uv](https://docs.astral.sh/uv/) sulla macchina che esegue il server di Fairmark.

## 1. Avvia il server

n8n si collega via HTTP, quindi avvia tu il server e lascialo in esecuzione. Con n8n sulla
stessa macchina, fuori da un container:

```bash
uvx --from "fairmark[mcp]" fairmark-mcp --http --areas tvm
```

Il server risponde a `http://127.0.0.1:8765/mcp`. `--areas tvm` elenca solo i tool sul valore
del denaro nel tempo; toglilo per elencare tutti i metodi.

!!! warning "n8n in un container o su un'altra macchina"
    In ascolto su `127.0.0.1`, il server risponde solo alle richieste indirizzate a quel nome;
    le altre ricevono HTTP 421 `Invalid Host header`. Aggiungi `--host 0.0.0.0` e usa in n8n
    l'indirizzo della macchina del server (da Docker Desktop,
    `http://host.docker.internal:8765/mcp`). Il server accetta allora chiunque raggiunga la
    porta: non ha autenticazione né TLS. Fallo solo su una rete fidata, dietro un firewall o un
    tuo reverse proxy con autenticazione.

## 2. Valuta con il nodo MCP Client

Questo nodo chiama direttamente un tool: nessun modello linguistico e nessuna chiave API.

1. Crea un workflow con un **Manual Trigger** e collegagli un nodo **MCP Client**.
2. Imposta **Server Transport** su `HTTP Streamable`, **MCP Endpoint URL** su
   `http://127.0.0.1:8765/mcp` e **Authentication** su `None`.
3. In **Tool**, scegli `fairmark_tvm_npv` dall'elenco.
4. Imposta **Input Mode** su `JSON` e scrivi in **JSON**:

    ```json
    {"rate": "0.10", "cash_flows": ["-100", "60", "60"]}
    ```

5. Esegui il workflow.

L'output del nodo ha `structuredContent`, l'intero risultato di Fairmark:

| Campo | Contenuto |
| --- | --- |
| `structuredContent.value.npv` | `"4.132231404958677685950413223"` |
| `structuredContent.explain.steps` | Il valore attuale di ogni flusso e la loro somma |
| `structuredContent.diagnostics` | Valori non calcolati, avvertenze e controlli |
| `structuredContent.meta.input_hash` | Impronta dell'input |

I valori sono stringhe, così restano esatti: tienili come stringhe nei nodi successivi. Con
input non validi il nodo fallisce e mostra il report di errore di Fairmark.

## 3. Lascia scegliere il tool a un AI Agent

1. Aggiungi un nodo **AI Agent** con il suo modello di chat e le credenziali.
2. Collega un nodo **MCP Client Tool** all'ingresso **Tool** dell'agente.
3. Imposta **Endpoint** su `http://127.0.0.1:8765/mcp`, **Server Transport** su
   `HTTP Streamable`, **Authentication** su `None` e **Tools to Include** su `All`.
4. Chiedi: "Qual è il valore attuale netto al 10% di un investimento di 100 oggi che rende 60
   dopo un anno e 60 dopo due anni?"

## Che cosa supporta il server

| Esigenza | Stato |
| --- | --- |
| Streamable HTTP, su `/mcp` | Disponibile |
| Server Sent Events, deprecato in n8n | Non offerto: scegli `HTTP Streamable` |
| Autenticazione e TLS | Non offerti: usa un tuo reverse proxy o una rete privata |

I risultati sono calcoli, non consulenza: vedi le [avvertenze legali](../disclaimer.md).
