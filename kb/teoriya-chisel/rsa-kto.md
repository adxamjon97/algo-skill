---
title: "RSA и КТО"
tags: [teoriya-chisel, rsa, kriptografiya, bezopasnost]
aliases: ["RSA", "CRT", "китайская теорема об остатках"]
---

# RSA и КТО

**Коротко.** Расшифровка $m = c^d \bmod n$ через КТО: $m_p = c^{d_p} \bmod p$, $m_q = c^{d_q} \bmod q$,
$m = m_q + q\,(q^{-1}(m_p - m_q) \bmod p)$. В 3.6–4.6 раза быстрее (2048 бит: 1.35 против 4.93 мс).

**Почему ≈ 4.** Возведение $k$-битного в $k$-битную степень $\sim k^3$; два половинных: $2(k/2)^3 = k^3/4$. $\square$

$d$ без расширенного Евклида по длинным: $d = (1 + k\varphi)/e$, $k = -\varphi^{-1} \bmod e$.

> **Безопасность.** Наш код учебный: не за постоянное время (утечка по времени), SplitMix64 предсказуем, нет
> OAEP/PSS. Для настоящих ключей — `rsa`, `ring`, `aws-lc-rs`, OpenSSL; $e = 65537$, ключ от 2048 бит.

#teoriya-chisel #rsa #kriptografiya #bezopasnost

## Связи

- [Монтгомери](../stepeni/montgomeri.md)
- [НОД, НОК, КТО](../teoriya-chisel/nod-nok.md)
- [Проверка простоты](../teoriya-chisel/prostota.md)
- [Безопасность кода](../nizkiy-uroven/bezopasnost.md)

## Источник

- [docs/11, раздел 3](../../docs/11-teoriya-chisel-i-dlinnaya-arifmetika.md)
- [crates/numtheory/src/rsa.rs](../../crates/numtheory/src/rsa.rs)

[← Оглавление](../README.md)
