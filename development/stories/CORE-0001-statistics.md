---
id: CORE-0001
title: Confidence intervals and cases needed
status: done
depends_on: [PLAT-0001]
paths:
  - crates/sonometer-core/src/statistics/**
  - crates/sonometer-core/tests/statistics*
  - Cargo.toml
  - crates/sonometer-core/Cargo.toml
---

# Confidence intervals and cases needed

## Intent

Anyone reading a rate can see how far the truth might be from it, and anyone planning an eval can see how many cases would narrow that down. Everything else that mentions a rate uses these figures, so they have to be exactly right.

## What to build

**One interval.** The exact Clopper-Pearson interval at 95%, for `x` counted out of `n`, where `x` may be a fraction:

- lower = the 0.025 quantile of the beta distribution with parameters `x` and `n - x + 1`, and 0 when `x` is 0
- upper = the 0.975 quantile of the beta distribution with parameters `x + 1` and `n - x`, and 1 when `x` equals `n`

**Two readings of a result**, given cases, trials per case and a rate from 0 to 1:

- The **trials interval** has `n` = cases × trials per case and `x` = rate × `n`. It is right if repeated trials of a case are independent.
- The **cases interval** has `n` = cases and `x` = rate × cases. It is right if repeated trials of a case always agree.

Neither `x` is rounded.

**Cases needed.** Given a width in points, the smallest number of cases whose cases interval at zero failures is that wide or narrower. At zero failures the upper bound is `1 - 0.025^(1/n)`.

Results are numbers from 0 to 1. Widths are in points, so 25 means 0.25.

## Acceptance

1. Each row is matched to 0.1 of a point:

| Counted | Cases | Trials interval | Cases interval |
| --- | --- | --- | --- |
| 4 of 20 | 5 | 5.7% to 43.7% | 0.5% to 71.6% |
| 7 of 20 | 5 | 15.4% to 59.2% | 3.6% to 82.3% |
| 1 of 20 | 5 | 0.1% to 24.9% | 0.0% to 57.8% |
| 22 of 24 | 6 | 73.0% to 99.0% | 44.2% to 100% |
| 0 of 24 | 6 | 0% to 14.2% | 0% to 45.9% |
| 3 of 12 | 4 | 5.5% to 57.2% | 0.6% to 80.6% |

2. At zero failures the cases interval's upper bound is 52.2% for 5 cases, 45.9% for 6, 30.8% for 10, 26.5% for 12, 24.7% for 13, 16.8% for 20 and 11.6% for 30, each to 0.1 of a point.
3. A width of 25 points needs 13 cases. A width of 100 points needs 1.
4. For any width it accepts, the number of cases it gives is wide enough and one case fewer is not.
5. For any valid input, both bounds are between 0 and 1, the lower is not above the rate and the upper is not below it.
6. The interval for a rate and the interval for one minus that rate mirror each other.
7. With one trial for each case, the two intervals are the same.
8. These are refused as values, not by crashing: no cases, no trials, a rate outside 0 to 1, a rate that isn't a number, and a width that isn't more than 0 and at most 100.
9. It is right to 0.1 of a point up to 1,000,000 trials in total. More than that is refused with that limit named, and so is a width that would need more than 1,000,000 cases. It never loops without end.

## Notes

- The figures in lines 1 and 2 were worked out twice, separately, with different code.
- Either a small, well-kept crate or our own incomplete beta function will do. The plan compares them. Our own needs reference values from a second source across small, large and fractional inputs, written into the tests.
- Lines 4 to 7 are property tests.

## Not here

Comparing an eval with its control, and what the rate would be if incomplete scores had gone either way. Both are step 2.
