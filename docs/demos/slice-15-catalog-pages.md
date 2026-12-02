# Demo: catalog explorer, entity and group pages (T-034)

Run it in the real app (`npm run dev`) with a synced clone of `examples/platform-repo`. Do it once in light and once in dark (Settings → Appearance).

1. **Sidebar.** The **Catalog** group sits above Platform and lists Components, APIs, Systems and Teams. Users are not listed.
2. **Explorer.**
   1. Open **Components**. Expected: the header "Components" with 3, and the table rows ledger, notification-service and payment-service.
   2. Set Owner to **payments-team**. Expected: "2 of 3", showing ledger and payment-service.
   3. Reload the app (⌘R) and open Components again. The Owner filter is still set.
   4. Type `zzz` in Search. Expected: "No components match these filters."
   5. Click **Clear filters** at the end of the filter bar. All 3 rows are back.
   6. Leave Components open. In the clone you connected to, change ledger's `description`, commit, and click **Sync now**. The sync applies without review, and the table shows the new description without leaving the page.
3. **Entity page.**
   1. Open **payment-service**. Expected:
      - the breadcrumb `Catalog › Components`;
      - the title "Payment Service" with the chips "Component · service" and a green "production";
      - Owner "Payments Team", System "Payments", and the Repository and Runbook buttons.
   2. Click **Runbook**. Your browser opens https://runbooks.acme.dev/payment-service. The app never received a URL to open; the engine allows only http(s).
   3. **About** shows the description, owner, system, lifecycle, type and the tags `java` and `payments`.
   4. **Ownership & relations** shows the owner card (Payments Team, Slack `payments-team`, On-call `@payments-oncall`), then Depends on Postgres Payments, Provides payments-api, Consumes notifications-api, and Part of Payments.
   5. Click **Postgres Payments** to open the resource page, then use Back (⌘[) to return.
4. **Group page.** Click the owner card's **Payments Team**. Expected:
   - About with the display name, email, Slack and on-call;
   - **Members** listing the team's users;
   - **Owns** grouped under Components (ledger, payment-service), APIs (payments-api), Resources and Systems.
5. **Not in catalog.**
   1. In a scratch clone, add `component:ghost` to payment-service's `dependsOn`, commit, and click Sync now.
   2. Depends on now shows "ghost" greyed out, marked "not in catalog", and not a link.
6. **Not found.** Go to `#/e/component/default/nobody` (devtools console: `location.hash = "#/e/component/default/nobody"`). Expected: "Not in the catalog" and "Back to Components".
7. **Narrow window** (below 900px). The menu lists the Catalog kinds first, and on a catalog page the bar names the kind.
8. **Keyboard only.** Tab through the explorer filters and the table links, then the entity page's meta links and Runbook button. Every stop shows the 2px Signal Blue focus ring.
