# Payment Service

Handles card and SEPA payments for every ACME checkout.

- **Owner:** payments-team (#payments-team, on-call `@payments-oncall`)
- **Runbook:** https://runbooks.acme.dev/payment-service
- **Depends on:** postgres-payments; calls notifications-api for receipts

## Run it locally

```sh
make dev        # starts the service and a local Postgres on :5433
make test
```

## Deploys

Merges to `main` deploy to staging automatically; production deploys are promoted from the
pipeline once staging is green.
