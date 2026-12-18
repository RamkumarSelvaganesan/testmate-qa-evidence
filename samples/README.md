# Sample test case files

Neutral "Demo Store" cases for trying Testmate QA Evidence and for the QA suites. They follow
PRD "Test case input formats".

| File | What it shows |
| --- | --- |
| `TC-014.csv` | One case (TC-014, 5 steps) in the Excel/CSV layout: one row per step. |
| `TC-014.txt` | The same case (3 steps) in the plain-text layout. |
| `TC-bad-rows.csv` | 3 good cases (TC-021 2 steps, TC-022 2 steps, TC-023 2 steps) and 2 bad rows: row 4 (no step text) and row 7 (duplicate case ID TC-021). Good rows still load (AC-M01.N1). |

## CSV / Excel columns

Required: `Title`, `Step`. Optional: `Case ID`, `Step ID`, `Expected`, `Test Data`,
`Preconditions`, `Postconditions`, `Priority`, `Jira`. Names match case-insensitively,
with aliases such as `Test Case`, `Scenario`, `Action`, `Expected Result`.

- Rows with the same `Case ID` form one case; the `Title` is read from its first row.
- Without a `Case ID` column, a filled `Title` cell starts a new case.
- Cell text is kept as is: `=SUM(1;2)`, `1-2` and `007` stay plain text.

## Plain text (.txt / .md)

```
# TC-014 Place an order as a guest @jira QA-1423
1. Search for wireless headphones => Matching products are listed
- A dashed line is a step too
```

`#` starts a case (an ID-like first word becomes the Case ID), numbered or dashed
lines are steps, `=>` splits step and expected result, `@jira KEY` links an issue.
Any other line is reported as a bad row.
