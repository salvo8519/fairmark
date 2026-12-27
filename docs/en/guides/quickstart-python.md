# Quickstart: Python

From an empty folder to a first valuation in Python, and how to read the result. Fairmark
requires Python 3.12 or newer.

## 1. Install

```bash
mkdir fairmark-quickstart && cd fairmark-quickstart
python -m venv .venv
source .venv/bin/activate          # Windows: .venv\Scripts\activate
pip install fairmark
```

## 2. Value

Save the snippets of this page, in order, in `npv.py` and run `python npv.py`. The example is
the net present value at 10% of an investment of 100 today that returns 60 after one year and
60 after two years.

```python
import fairmark as fm

r = fm.tvm.npv("0.10", [-100, 60, 60])   # rate as a decimal fraction; first flow at t = 0

print(r.npv)      # 4.132231404958677685950413223
```

`r.npv` is a Python `Decimal`. Write rates and amounts with decimals as strings, so that they
stay exact.

## 3. Explain: how it was computed

```python
for step in r.steps:
    print(f"{step.label} | {step.formula} | {step.value}")

for convention in r.conventions:
    print(convention)
```

The first three lines are:

```text
Present value, t = 0 | -100 / (1 + 0.1)^0 | -100
Present value, t = 1 | 60 / (1 + 0.1)^1 | 54.545454545454545454545454545
Present value, t = 2 | 60 / (1 + 0.1)^2 | 49.586776859504132231404958678
```

The last line is the step `Net present value`, their sum, with the value of `r.npv`.

## 4. Diagnostics: what to check before using the result

`r.diagnostics` has three lists, empty when there is nothing to report: `not_computed` (values
the engine could not give, with the reason), `warnings` and `checks`.

```python
print(r.diagnostics)   # {'not_computed': [], 'warnings': [], 'checks': []}
```

A warning never stops the calculation. A rate given as a `float` is one example:

```python
for warning in fm.tvm.npv(0.10, [-100, 60, 60]).warnings:
    print(warning["code"], warning["pointer"])   # FM-W017 /rate
```

## 5. Keep the evidence

```python
print(r.meta["method_status"])   # available, or preview if not yet independently verified
print(r.meta["method_version"])
print(r.meta["input_hash"])      # SHA-256 of the canonical input

whole_result = r.to_json()       # value, explain, diagnostics and meta as JSON
```

An invalid input raises `fm.FairmarkError`, which carries a stable code and a message:

```python
try:
    fm.tvm.npv("10%", [-100, 60, 60])
except fm.FairmarkError as error:
    print(error.code, error.message)
```

## Next steps

- [Quickstart](../getting-started/quickstart.md): a discounted cash flow valuation
  (`dcf.fcff`).
- [Methods](../methods/index.md), [error codes](../reference/errors.md) and
  [warning codes](../reference/warnings.md).

Results are calculations, not advice: see the [disclaimer](../disclaimer.md).
