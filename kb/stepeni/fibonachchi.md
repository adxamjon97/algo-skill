---
title: "Числа Фибоначчи"
tags: [stepeni, fibonachchi, teoriya-chisel]
aliases: ["Fibonacci"]
---

# Числа Фибоначчи

**Коротко.**

| задача | метод | цена |
|---|---|---|
| $F_n \bmod p$ | быстрое удвоение | $O(\log n)$; цикл быстрее при $n < 35$ |
| точное $F_n$ | удвоение на длинных числах | ×166 к сложениям при $n = 262144$ |
| является ли $n$ числом Фибоначчи | $5n^2 \pm 4$ — квадрат | $O(1)$ |
| номер $k$ по $F_k$ | `fibonacci_index` | $O(1)$ |

$$F_{2k} = F_k\,(2F_{k+1} - F_k), \qquad F_{2k+1} = F_k^2 + F_{k+1}^2$$

**Проверка (Gessel, 1972).** $L_k^2 - 5F_k^2 = 4(-1)^k$ по формуле Бине, значит $5F_k^2 \pm 4 = L_k^2$.

Формула Бине во float точна только до $n = 70$ (53 бита мантиссы) — для точных значений нельзя. Для $n \ge 2^{62}$
$5n^2$ не помещается в u128 — в u64 таких чисел Фибоначчи три ($F_{91..93}$), они сравниваются напрямую.

#stepeni #fibonachchi #teoriya-chisel

## Связи

- [Матричная степень](../stepeni/matrichnaya-stepen.md)
- [Умножение длинных чисел](../teoriya-chisel/umnozhenie-dlinnyh.md)

## Источник

- [docs/08](../../docs/08-vosstanovlenie-funktsiy-i-stepeni.md)
- [docs/11, раздел 5](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/fib.rs](../../crates/numtheory/src/fib.rs)

[← Оглавление](../README.md)
