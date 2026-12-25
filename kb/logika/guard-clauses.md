---
title: "Guard clauses: вложенные if → ранний выход"
tags: [logika, kognitivnaya-slozhnost, chistyy-kod]
aliases: ["ранний выход", "когнитивная сложность"]
---

# Guard clauses: вложенные if → ранний выход

**Коротко.** Когнитивная сложность (SonarSource): +1 за каждый `if`/цикл/`match` и ещё $+d$ за глубину $d$.
Инвертируй условие и выходи рано — вложенность исчезает: пример этапа 10, сложность 9 → 3.

```rust
// было: if a { if b { if c { work() } } }
if !a { return; }
if !b { return; }
if !c { return; }
work();
```

То же в 1С: `Если Не Условие Тогда Возврат; КонецЕсли;`.

#logika #kognitivnaya-slozhnost #chistyy-kod

## Связи

- [Законы логики](../logika/zakony-logiki.md)
- [Нормальные формы](../logika/normalnye-formy.md)

## Источник

- [docs/10, раздел 1](../../docs/10-usloviya-i-kusochnyy-vybor.md)

[← Оглавление](../README.md)
