---
name: run-tool-tests
description: How to run the tools' own tests
metadata:
  type: reference
---

Lydra Band: `claude plugin test tools/lydra-band`. It does not run in CI. The rest is the `tools` job in `.github/workflows/verify.yml`: the version check, the band's bench checks and the automation's `--self-test`.
