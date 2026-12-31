from types import SimpleNamespace

from steps import Steps


def test_nested_steps_shares_and_the_rest():
    now = [0.0]
    steps = Steps(lambda: now[0])

    def spend(seconds):
        now[0] += seconds

    with steps("read"):
        spend(3)
    with steps("draw"):
        spend(1)
        for _ in range(2):
            with steps("card"):
                spend(2)
    spend(2)
    assert steps.rows() == [
        (0, "read", 1, 3.0, 0.3), (0, "draw", 1, 5.0, 0.5), (1, "card", 2, 4.0, 0.4), (0, "not covered", 1, 2.0, 0.2),
    ]
    assert steps.table().splitlines()[3].split() == ["card", "2", "4000.0", "40%"]


def test_watch_keeps_the_answer_and_counts_a_failure():
    steps = Steps()

    def divide(number):
        return 10 / number

    owner = SimpleNamespace(divide=divide)
    steps.watch(owner, "divide", "division")
    assert owner.divide(2) == 5
    try:
        owner.divide(0)
    except ZeroDivisionError:
        pass
    assert steps.rows()[0][1:3] == ("division", 2)
