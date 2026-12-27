---
source: guides/quickstart-python.md
source_hash: c9650ec59641
---
# Guida rapida: Python

Da una cartella vuota a una prima valutazione in Python, e come leggere il risultato. Fairmark
richiede Python 3.12 o successivo.

## 1. Installa

```bash
mkdir fairmark-quickstart && cd fairmark-quickstart
python -m venv .venv
source .venv/bin/activate          # Windows: .venv\Scripts\activate
pip install fairmark
```

## 2. Value: il valore

Salva i frammenti di questa pagina, in ordine, in `npv.py` ed esegui `python npv.py`.
L'esempio è il valore attuale netto al 10% di un investimento di 100 oggi che rende 60 dopo un
anno e 60 dopo due anni.

```python
import fairmark as fm

r = fm.tvm.npv("0.10", [-100, 60, 60])   # tasso come frazione decimale; primo flusso in t = 0

print(r.npv)      # 4.132231404958677685950413223
```

`r.npv` è un `Decimal` di Python. Scrivi come stringhe i tassi e gli importi con decimali, così
restano esatti.

## 3. Explain: come è stato calcolato

```python
for step in r.steps:
    print(f"{step.label} | {step.formula} | {step.value}")

for convention in r.conventions:
    print(convention)
```

Le prime tre righe sono:

```text
Present value, t = 0 | -100 / (1 + 0.1)^0 | -100
Present value, t = 1 | 60 / (1 + 0.1)^1 | 54.545454545454545454545454545
Present value, t = 2 | 60 / (1 + 0.1)^2 | 49.586776859504132231404958678
```

L'ultima riga è il passaggio `Net present value`, la loro somma, con il valore di `r.npv`.

## 4. Diagnostics: che cosa controllare prima di usare il risultato

`r.diagnostics` ha tre elenchi, vuoti quando non c'è nulla da segnalare: `not_computed` (i
valori che il motore non ha potuto dare, con il motivo), `warnings` e `checks`.

```python
print(r.diagnostics)   # {'not_computed': [], 'warnings': [], 'checks': []}
```

Un'avvertenza non ferma mai il calcolo. Un tasso dato come `float` ne è un esempio:

```python
for warning in fm.tvm.npv(0.10, [-100, 60, 60]).warnings:
    print(warning["code"], warning["pointer"])   # FM-W017 /rate
```

## 5. Conserva le evidenze

```python
print(r.meta["method_status"])   # available, oppure preview se non ancora verificato
print(r.meta["method_version"])
print(r.meta["input_hash"])      # SHA-256 dell'input in forma canonica

whole_result = r.to_json()       # value, explain, diagnostics e meta in JSON
```

Un input non valido solleva `fm.FairmarkError`, che porta un codice stabile e un messaggio:

```python
try:
    fm.tvm.npv("10%", [-100, 60, 60])
except fm.FairmarkError as error:
    print(error.code, error.message)
```

## Passi successivi

- [Guida rapida](../getting-started/quickstart.md): una valutazione con flussi di cassa
  attualizzati (`dcf.fcff`).
- [Metodi](../methods/index.md), [codici di errore](../reference/errors.md) e
  [codici di avvertenza](../reference/warnings.md).

I risultati sono calcoli, non consulenza: vedi le [avvertenze legali](../disclaimer.md).
