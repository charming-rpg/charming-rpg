# Service levels

How well Charming serves the people at a table, as two numbers measured where they feel it, and what each should be. A **service level indicator** (SLI) is a measure, here always good ones out of all; a **service level objective** (SLO) is what it should be over a time; and the **error budget** is the rest, what may go wrong before it is too much. The method is that of Google's [Service Level Objectives](https://sre.google/sre-book/service-level-objectives/) and [Implementing SLOs](https://sre.google/workbook/implementing-slos/).

**The targets were decided** by the user on 2026-12-26: how much may go wrong is a choice about the people served, not a measurement. Another operator may choose others.

| | The indicator | Where it is measured | The objective, over 28 days |
|---|---|---|---|
| **Answers** | Requests for the page, the API and files answered with anything but a `5xx` | Envoy | 99.9%: one in a thousand may fail |
| **Waits** | Clicks whose result is drawn within a second | The page | 95%, and 99% within 2.5 seconds |

* **Answers are counted at Envoy, not the server**: a request Envoy cannot pass on is answered `503` by Envoy, and the server never knows of it. So it was with issue #25, whose lost requests are in Envoy's count and in none of the server's. A `503` the server gives on purpose, as when a world is busy, counts as failed, as it did to whoever asked. The page asks again after some failures, so a person sees fewer than are counted
* **Event streams are left out of Answers**, as one is a single request for a whole evening
* **Waits are the page's own operations** (see What the page measures in docs/page/module.md), from the click to what it did being seen, the network and the drawing included. A second is about what a person waits without their mind leaving what they were doing
* **28 days**, a whole number of weeks, so each holds as many evenings of play. Prometheus keeps 35 days for it (`docker-compose.grafana.yml`)
* **A failure rate, never an average**, which hides the few who wait long

## Where they stood

On 2026-12-26, over the 15 days Prometheus kept then, most of it AI agents play-testing, on a computer beside the server, so a table over the internet will wait longer:

| | Measured |
|---|---|
| Answers, by the server's own count, as Envoy's was not collected | 99.95%: 54 of some 100,000 failed |
| Waits within a second | 96.9% of 1,724 |
| Waits within 2.5 seconds | 99.7% |

## Reading them

The dashboard **Charming's service levels** (`deploy/grafana/dashboards/service-levels.json`) shows each over 28 days, how much of its budget is left, and the last day beside it. Answers needs Envoy's own metrics (see Envoy's own metrics, log and traces in docs/server/stack.md), and is empty without them; Waits needs only the Grafana stack.

**The first failure counts too.** Envoy has no count of `503`s until there is one, and Prometheus' `increase` takes a count's first value as where it began, not as growth, so failures alone would show as none. The dashboard adds the first value of each count which began within the time shown. Waits leaves it out, as it hides few: 42 of some 1,770 clicks when it was measured, which moved the number by a tenth of a percent.

**When a budget is spent**, an issue is logged, with the number and what spent it, and triaged with the rest: it stops no other work by itself (decided by the user, 2026-12-26). Google's own practice is to put reliability first until the number is back; a table's evening is not a service at that scale, and not every error is critical.

**Nobody is woken by them.** An alert on how fast a budget is spent needs steady traffic, and a table plays an evening a week: with ten requests in an hour, one failure is a tenth of them (see [Alerting on SLOs](https://sre.google/workbook/alerting-on-slos/)). So they are read each week, and before a release. A fault too rare for so few requests to show is looked for by a test which makes it certain, as `scripts/test-envoy.sh` does.

* Not built: how long another's change takes to reach each page (the event streams), which a table feels as much as a wait; and requests made up to be measured while nobody plays
