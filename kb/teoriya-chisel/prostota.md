---
title: "Проверка простоты: пробное деление, Миллер–Рабин, BPSW"
tags: [teoriya-chisel, prostye, veroyatnostnyy]
aliases: ["is_prime", "Miller-Rabin", "Baillie-PSW"]
---

# Проверка простоты: пробное деление, Миллер–Рабин, BPSW

**Коротко.** `is_prime(n)` для u64 выбирает метод по замеру:

$$\texttt{is\_prime}(n) = \begin{cases} \text{пробное } 6k \pm 1, & n < 2^{18} \\ \text{Миллер–Рабин } \{2, 7, 61\}, & n < 4\,759\,123\,141 \\ \text{BPSW}, & \text{иначе} \end{cases}$$

| бит | пробное | MR | BPSW |
|---|---|---|---|
| 8 | **7.7 нс** | 129 нс | 199 нс |
| 32 | 31 мкс | **0.47 мкс** | 0.90 мкс |
| 64 | — | 2.0 мкс | **1.67 мкс** |

**Сильная проверка.** $n - 1 = 2^s d$. Для простого $n$: в ряду $a^d, a^{2d}, \dots$ перед первой единицей стоит
$-1$ (или $a^d = 1$), потому что $x^2 \equiv 1 \pmod p \Rightarrow x \equiv \pm 1$. Составное проходит не более
чем для ¼ оснований.

Детерминированные наборы: $\{2, 7, 61\}$ до $4\,759\,123\,141$ (Jaeschke); 7 оснований Синклера — весь u64.
BPSW = MR(2) + сильный Люка; контрпримеров нет, до $2^{64}$ проверено перебором.

Длинные числа (RSA): MR со случайными основаниями, 40+ раундов.

#teoriya-chisel #prostye #veroyatnostnyy

## Связи

- [Решёта](../teoriya-chisel/resheta.md)
- [Поллард](../teoriya-chisel/pollard.md)
- [Монтгомери](../stepeni/montgomeri.md)
- [Кусочный выбор S(x)](../metod/kusochnyy-vybor.md)

## Источник

- [docs/11, раздел 4](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/primes.rs](../../crates/numtheory/src/primes.rs)

[← Оглавление](../README.md)
