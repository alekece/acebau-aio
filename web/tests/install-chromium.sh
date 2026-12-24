#!/usr/bin/env bash
set -eu

pnpm exec playwright install --only-shell chromium
# The hosted runner usually has the system libraries. Avoid updating apt on every run.
if ! node --input-type=module -e 'import { chromium } from "@playwright/test"; await (await chromium.launch()).close()'; then
  pnpm exec playwright install-deps chromium
fi
