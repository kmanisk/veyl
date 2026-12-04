# Phase 6E.2a — bounded due-queue dispatch and schedule format

Targeted PASS. Exact integrated successor to Phase 6D.1b. Existing one-shot
local schedule registry remains explicit opt-in, bound to the original goal,
runner and grant revision. Add due (chronological read-only queue) and
tick-next (at most one pending due occurrence per invocation, including
expired occurrences to record missed). Held/claimed/finished/cancelled
occurrences never automatically replay. Concurrent ticks can claim separate
goals; an individual occurrence is still claimed once. No new remote grant.

Persist veyl-linux-state-5-goal-schedule-1 under the native update lock before
each registry mutation. New reader probe --goal-schedule-format, all previous
reader floors retained. Older preview readers refuse the unknown higher floor.
No automatic downgrade or migration of live production.

RED mx7xpkyc-zg6wf3 reproduced missing due command and admitted incompatible
update. Clippy mx7xqp7l-069tbg exit 0. Guarded release mx7xs4wr-80xnm6 exit 0,
ELF cca2f6fa698d440e564c2609d7390d1042a3d9ddfabf9d09249f66f88a01a02c,
fingerprint 1e2d66f98770285d3b259f5e377ad2753ae1e08bfef08e74da32db66b2921336.
Due queue/floor 2, schedule 6, runner 5, durable goals 9, continuity 2,
undo floor 2, PNG 4 = 30 executed passes; 11 intentional hook-only skips.
38 pins intact. Previous integrated 13 hook tests remain historical results;
new exact hooks and full qualification pending.

## Optional timer integration

Artifacts adjacent to this worktree: veyl-goal-schedule.service and
veyl-goal-schedule.timer. Both pass systemd-analyze --user verify
(mx7xtgxp-uy0ad5). Syntax verification is not runtime timer acceptance.
Do not install or activate them automatically. The service runs only one
approved occurrence via the already-installed binary. Before owner-approved
activation ensure that binary is the compatible candidate and its default
policy is the intended one. No extra resident daemon is required.

Service:
```ini
[Unit]
Description=Veyl approved goal schedule dispatch (one occurrence)

[Service]
Type=oneshot
ExecStart=%h/.local/bin/veyl goal schedule tick-next
TimeoutStartSec=25h
Restart=no
UMask=0077
```

Timer:
```ini
[Unit]
Description=Check Veyl approved due goals once per minute

[Timer]
OnCalendar=minutely
AccuracySec=1s
Persistent=true
Unit=veyl-goal-schedule.service

[Install]
WantedBy=timers.target
```

One unit serializes timer-triggered dispatch; manually concurrent tick
commands can claim separate goals. Persistence triggers a missed timer
activation, not replay of each past minute. Expiration/grace is enforced
by the schedule itself. Stopping the timer prevents new timer activations,
not cancellation of an admitted durable goal/job. Use existing goal controls.
Grace should cover expected timer latency/backlog. This is one-shot scheduled
execution with an opt-in polling timer, not recurring goal cloning. Recurring
authorization, bounded creation/retention, explicit missed-run policy,
actual timer qualification, independent checks and promotion remain open.
