---
title: "Рациональная аппроксимация AAA"
tags: [chislennye, vosstanovlenie, approksimatsiya]
aliases: ["AAA"]
---

# Рациональная аппроксимация AAA

**Коротко.** Жадный выбор опорных точек + SVD матрицы Лёвнера (Nakatsukasa–Sète–Trefethen, 2018). Для функций с
полюсами рядом, крутыми фронтами, изломами в 6–13 раз меньше параметров, чем полином Чебышёва при $10^{-10}$
(Рунге: 3 члена против 119 узлов). $|x|$ и $\sqrt x$ — $10^{-8}$ за 30–64 члена.

Сгущай точки у особенности. Для гладких функций (exp) полином проще.

#chislennye #vosstanovlenie #approksimatsiya

## Связи

- [Интерполяция](../chislennye/interpolyatsiya.md)

## Источник

- [docs/08](../../docs/08-vosstanovlenie-funktsiy-i-stepeni.md)

[← Оглавление](../README.md)
