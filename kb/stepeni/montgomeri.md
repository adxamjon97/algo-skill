---
title: "Умножение Монтгомери"
tags: [stepeni, modulnaya-arifmetika, teoriya-chisel]
aliases: ["Montgomery", "REDC"]
---

# Умножение Монтгомери

**Коротко.** Деление на $n$ заменяется сдвигом: числа хранятся как $aR \bmod n$, $R = 2^{64k}$.

$$\operatorname{REDC}(T) = \frac{T + u n}{R}, \quad u = (T \bmod R)(-n^{-1}) \bmod R, \qquad T + un \equiv 0 \pmod R.$$

- u64: 1.5–2× к `%`; модуль $2^{61} - 1$ (если выбираем сами) — 2.9×;
- длинные: 1.5–4.8× к делению Кнута, наравне с num-bigint;
- нужно нечётное $n$; $n^{-1} \bmod 2^{64}$ — 5 шагов Ньютона $x \leftarrow x(2 - nx)$;
- полный диапазон u64: сумма $T + un$ доходит до $2^{129}$, перенос обязателен (`overflowing_add`).

**Не за постоянное время** — для настоящих ключей нужна проверенная библиотека.

#stepeni #modulnaya-arifmetika #teoriya-chisel

## Связи

- [Быстрое возведение в степень](../stepeni/dvoichnaya-stepen.md)
- [RSA и КТО](../teoriya-chisel/rsa-kto.md)
- [Проверка простоты](../teoriya-chisel/prostota.md)

## Источник

- [docs/08](../../docs/08-vosstanovlenie-funktsiy-i-stepeni.md)
- [docs/11, раздел 3](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)

[← Оглавление](../README.md)
