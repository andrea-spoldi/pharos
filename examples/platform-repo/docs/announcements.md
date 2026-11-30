## Java 17 base images are deprecated — removal on 2027-01-31

Builds on `acme/java:17` keep working until **31 January 2027**. Move to `acme/java:21`;
the migration guide is in the platform docs under *Golden paths → Java*.

## New golden path: event-driven services

`pharos new service --template events` scaffolds a Kafka consumer with tracing,
dead-letter handling and a ready-made dashboard. Ask in #platform-team for a walkthrough.

## Maintenance: GitLab runners, Saturday 6 December, 06:00–08:00 CET

Shared runners will be drained. Pipelines started in that window queue and run afterwards.
