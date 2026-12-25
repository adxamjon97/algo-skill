<p align="center"><img src="assets/icon-128.png" width="96" alt="algo-skill"></p>

<h1 align="center">algo-skill</h1>

<p align="center">Claude uchun algoritmlar skill'i va uning ortidagi o'lchov laboratoriyasi.</p>

<p align="center">
<a href="https://github.com/adxamjon97/algo-skill/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/algo-skill/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="#litsenziya"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Oʻzbekcha</b></p>

Skill Claude'ga algoritmni qanday tanlash, tezlashtirish va tekshirishni aytadi: avval Big O bo'yicha, keyin o'lchov bilan.
Raqamlar shu repodagi laboratoriyada olingan: bitta vazifaga bir nechta algoritm (Rust, C, C++, Go, assembler) bir xil ma'lumotda
o'lchanadi.

## O'rnatish

Claude Code'da:

```
/plugin marketplace add adxamjon97/algo-skill
/plugin install algo-skill@algo-skill
```

## Ichida nima bor

| Qism | Nima |
|---|---|
| [skills/algo-skill](skills/algo-skill/SKILL.md) | skill: qoidalar, tanlash jadvallari, tekshirish ro'yxati (inglizcha) |
| [kb/](kb/README.md) | bilim bazasi: formulali va o'lchovli qisqa eslatmalar (ruscha) |
| [docs/](docs/README.md) | har bosqichning izohi (ruscha) |
| `crates/`, `go/`, `dbbench/`, [results/](results/README.md) | laboratoriya va xom o'lchovlar |

Skill hamma tizimda ishlaydi. Laboratoriya uchun AVX2'li x86-64 Linux, Rust, C/C++ kompilyatori va Go kerak.

## Litsenziya

[MIT](LICENSE)
