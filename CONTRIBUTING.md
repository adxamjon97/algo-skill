# Contributing / Как помочь проекту

algo-skill is developed in the open: tasks, decisions and code changes are in this repository.

1. Open an issue, or take one, before a large change. Small fixes can go straight to a pull request.
2. Branch from `main`: `feature/<name>` or `fix/<name>`. One change per pull request, with tests for the behaviour it changes.
3. Before the pull request: `scripts/test.sh`.
4. `main` always builds. A change gets there only through a pull request whose checks are green.

Every speed claim needs a measurement in `results/` with the machine it was made on. Needs Rust, a C/C++ compiler, Go and an x86-64 CPU with AVX2.
Contributions are accepted under the MIT licence.

RU: разработка идёт открыто в этом репозитории: задача, ветка от `main`, pull request с тестами, зелёная проверка. Любое число о скорости — с замером в `results/`.
