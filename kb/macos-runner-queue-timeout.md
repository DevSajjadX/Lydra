---
name: macos-runner-queue-timeout
description: A macOS CI job failing after exactly 15m with 'not acquired by Runner' is GitHub capacity, not code
metadata:
  type: reference
---

When GitHub has no free hosted macOS runner, a job fails after 15m0s with "The job was not acquired by Runner of type hosted". Rerun it later (`gh run rerun <id> --failed`); do not change code for it.
