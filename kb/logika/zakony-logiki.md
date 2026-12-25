---
title: "Законы булевой алгебры для условий"
tags: [logika, bulevy-funktsii, uprostchenie]
aliases: ["де Морган", "поглощение", "Порецкий"]
---

# Законы булевой алгебры для условий

**Коротко.** Условие сокращается по законам, каждый шаг печатается в LaTeX и проверяется по таблице истинности
(`lab cond`). Пример этапа 10: 6 литералов → 4, сложность 5 → 2.

| закон | формула |
|---|---|
| де Морган | $\overline{a \lor b} = \bar a \land \bar b$, $\overline{a \land b} = \bar a \lor \bar b$ |
| поглощение | $a \lor (a \land b) = a$, $a \land (a \lor b) = a$ |
| Порецкий | $a \lor (\bar a \land b) = a \lor b$ |
| дистрибутивность | $a \land (b \lor c) = (a \land b) \lor (a \land c)$ |
| склеивание | $(a \land b) \lor (a \land \bar b) = a$ |

**Порецкий, доказательство:** $a \lor \bar a b = (a \lor \bar a)(a \lor b) = a \lor b$. $\square$

```
lab cond "!(u.blocked || !u.active) && (u.admin || (u.admin && u.verified) || u.manager)"
```

#logika #bulevy-funktsii #uprostchenie

## Связи

- [Guard clauses](../logika/guard-clauses.md)
- [Нормальные формы](../logika/normalnye-formy.md)
- [Таблица истинности](../logika/tablitsa-istinnosti.md)

## Источник

- [docs/10, раздел 2](../../docs/10-usloviya-i-kusochnyy-vybor.md)
- [crates/reconstruct/src/logic.rs](../../crates/reconstruct/src/logic.rs)

[← Оглавление](../README.md)
