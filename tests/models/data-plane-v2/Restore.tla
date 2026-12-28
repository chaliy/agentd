---------------------------- MODULE Restore ----------------------------
(***************************************************************************)
(* Which history branch of a restored session the control plane mirrors.   *)
(*                                                                          *)
(* A session's resources and leases live in its shard; the control plane   *)
(* (CP) keeps a mirror, fed by stamped records (branch, revision). A        *)
(* restore or a rebuilt shard takes the session back in time on a new,     *)
(* opaque branch, so a larger revision from the old branch proves nothing. *)
(* The restored branch stays `pending` and emits nothing until a handshake *)
(* makes the CP switch to it (src/state/mutable_recovery.rs; the CP half is *)
(* mutable_recovery.rs and data_plane_mutable.rs in everruns/everruns):     *)
(*   begin     the CP takes a ticket (a lease that can run out) and notes   *)
(*             its database's boot tag;                                    *)
(*   read      it reads the session's current authority;                   *)
(*   prove     the shard compares that exact authority and marks the        *)
(*             session pending for this ticket;                            *)
(*   commit    the CP switches branch, only while the ticket is current;   *)
(*   activate  the shard compares again, stops pending and emits a          *)
(*             complete baseline: a reset and every item.                  *)
(*                                                                          *)
(* Every step can be the last one, and prove and activate can arrive again  *)
(* later. Feed records arrive in any order across branches. The CP's        *)
(* database can be restored to an earlier backup: its ticket, authority,   *)
(* mirror and feed cursor go back, and the boot tag changes.               *)
(*                                                                          *)
(* A move is one step that raises the generation: that only one copy is    *)
(* live, and that the directory names it, is what `Moves` checks. Only      *)
(* equality of branches is used by the protocol; that they are numbered in  *)
(* order here is for the properties alone.                                  *)
(*                                                                          *)
(* Bug configurations:                                                      *)
(*  - "no_fence": a restored branch emits at once, unproven. The CP still   *)
(*    follows the old branch and discards the new one's records for good.  *)
(*  - "no_ticket": a commit ignores that its ticket was replaced. A slow    *)
(*    probe takes the CP back to a branch the session has left.            *)
(*  - "trust_backup": a proof restored with the CP's tables still counts.   *)
(*    The CP follows the branch the backup names.                          *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS Keys, MaxBranch, MaxRev, MaxGen, MaxTicket, MaxBoot, Bug

VARIABLES
    dp,     \* the live copy: branch, gen, rev, pending, req (the ticket that
            \* proved it, 0 = none) and cat (the resources it holds)
    feed,   \* records ever emitted
    cp,     \* the CP's tables: ticket, auth (branch followed, 0 = none),
            \* proof (boot tag of that authority), floor, rcpt[k] (revision
            \* of k's last record), mirror, seen (records processed)
    backup, \* an earlier copy of cp
    boot,   \* the live database's boot tag
    probe   \* probe[t]: the worker holding ticket t

vars == <<dp, feed, cp, backup, boot, probe>>

Tickets == 1..MaxTicket
Auth(d) == [branch |-> d.branch, gen |-> d.gen, rev |-> d.rev]

Item(b, r, k, on) == [type |-> "item", b |-> b, r |-> r, k |-> k, on |-> on]
Reset(b, r) == [type |-> "reset", b |-> b, r |-> r]
Baseline(b, r, cat) == {Reset(b, r)} \cup {Item(b, r, k, TRUE) : k \in cat}

NoProbe == [at |-> "none", boot |-> 0, auth |-> [branch |-> 0, gen |-> 0, rev |-> 0]]

\* A session the CP already follows, with every resource mirrored.
Init ==
    /\ dp = [branch |-> 1, gen |-> 1, rev |-> 1, pending |-> FALSE, req |-> 0, cat |-> Keys]
    /\ feed = Baseline(1, 1, Keys)
    /\ cp = [ticket |-> 0, auth |-> 1, proof |-> 1, floor |-> 1,
             rcpt |-> [k \in Keys |-> 1], mirror |-> Keys, seen |-> Baseline(1, 1, Keys)]
    /\ backup = cp
    /\ boot = 1
    /\ probe = [t \in Tickets |-> NoProbe]

-----------------------------------------------------------------------------
(* The shard. *)

\* A resource is added or removed. While pending only a removal is allowed,
\* and it stays local: the baseline that ends the wait will reflect it.
Change(k) ==
    /\ dp.rev < MaxRev
    /\ dp.pending => k \in dp.cat
    /\ LET on == k \notin dp.cat
           cat == IF on THEN dp.cat \cup {k} ELSE dp.cat \ {k}
       IN /\ dp' = [dp EXCEPT !.rev = @ + 1, !.cat = cat]
          /\ feed' = IF dp.pending THEN feed
                     ELSE feed \cup {Item(dp.branch, dp.rev + 1, k, on)}
    /\ UNCHANGED <<cp, backup, boot, probe>>

Move ==
    /\ dp.gen < MaxGen
    /\ dp' = [dp EXCEPT !.gen = @ + 1]
    /\ UNCHANGED <<feed, cp, backup, boot, probe>>

\* The session goes back to an earlier state on a fresh branch. A session
\* restore keeps the revision growing; a rebuilt shard may have lost the
\* latest revisions, so its counter goes back too (here: all the way).
Restore(cat, rev) ==
    /\ dp.branch < MaxBranch
    /\ rev <= MaxRev
    /\ dp' = [dp EXCEPT !.branch = @ + 1, !.rev = rev, !.cat = cat, !.req = 0,
                        !.pending = (Bug # "no_fence")]
    /\ UNCHANGED <<feed, cp, backup, boot, probe>>

\* Prove: compare-and-swap on the exact authority. A repeated request that
\* was already applied changes nothing.
Prove(t) ==
    /\ probe[t].auth = Auth(dp)
    /\ dp.req # t
    /\ dp' = [dp EXCEPT !.pending = TRUE, !.req = t]

Activate(t) ==
    /\ probe[t].auth = Auth(dp)
    /\ dp.pending /\ dp.req = t
    /\ dp.rev < MaxRev
    /\ dp' = [dp EXCEPT !.pending = FALSE, !.rev = @ + 1]
    /\ feed' = feed \cup Baseline(dp.branch, dp.rev + 1, dp.cat)

-----------------------------------------------------------------------------
(* The control plane. *)

Begin(t) ==
    /\ probe[t].at = "none"
    /\ \A u \in Tickets : u < t => probe[u].at # "none"
    /\ cp.ticket = 0
    /\ cp' = [cp EXCEPT !.ticket = t]
    /\ probe' = [probe EXCEPT ![t] = [NoProbe EXCEPT !.at = "begun", !.boot = boot]]
    /\ UNCHANGED <<dp, feed, backup, boot>>

ReadAuthority(t) ==
    /\ probe[t].at = "begun"
    /\ probe' = [probe EXCEPT ![t].at = "read", ![t].auth = Auth(dp)]
    /\ UNCHANGED <<dp, feed, cp, backup, boot>>

\* Delivered now or, as a duplicate, at any later time.
RecvProve(t) ==
    /\ probe[t].at \in {"read", "proven", "committed"}
    /\ Prove(t)
    /\ UNCHANGED <<feed, cp, backup, boot, probe>>

\* The reply carries the authority as it is after the swap.
ProveReply(t) ==
    /\ probe[t].at = "read"
    /\ dp.req = t /\ dp.pending /\ probe[t].auth = Auth(dp)
    /\ probe' = [probe EXCEPT ![t].at = "proven"]
    /\ UNCHANGED <<dp, feed, cp, backup, boot>>

Commit(t) ==
    /\ probe[t].at = "proven"
    /\ Bug = "no_ticket" \/ cp.ticket = t
    /\ LET b == probe[t].auth.branch
           base == [cp EXCEPT !.auth = b, !.proof = probe[t].boot]
       IN cp' = IF b = cp.auth THEN base
                ELSE [base EXCEPT !.floor = 0, !.rcpt = [k \in Keys |-> 0]]
    /\ probe' = [probe EXCEPT ![t].at = "committed", ![t].boot = 0]
    /\ UNCHANGED <<dp, feed, backup, boot>>

RecvActivate(t) ==
    /\ probe[t].at = "committed"
    /\ Activate(t)
    /\ UNCHANGED <<cp, backup, boot, probe>>

\* The worker finished or its lease ran out; either way another may begin.
TicketEnds ==
    /\ cp.ticket # 0
    /\ cp' = [cp EXCEPT !.ticket = 0]
    /\ UNCHANGED <<dp, feed, backup, boot, probe>>

\* One feed record. Without a proof from this boot it is not processed; the
\* source keeps it and a probe comes first. A record of another branch, or
\* one behind the floor or its key's receipt, is obsolete: processed and
\* never seen again.
Proven == cp.auth # 0 /\ (cp.proof = boot \/ Bug = "trust_backup")
Process(m) ==
    /\ m \in feed \ cp.seen
    /\ Proven
    /\ LET done == [cp EXCEPT !.seen = @ \cup {m}]
       IN cp' =
          IF m.b # cp.auth \/ m.r < cp.floor THEN done
          ELSE IF m.type = "item"
          THEN IF cp.rcpt[m.k] >= m.r THEN done
               ELSE [done EXCEPT !.rcpt[m.k] = m.r,
                                 !.mirror = IF m.on THEN @ \cup {m.k} ELSE @ \ {m.k}]
          ELSE IF m.r = cp.floor THEN done
          ELSE [done EXCEPT !.floor = m.r,
                            !.mirror = {k \in @ : cp.rcpt[k] >= m.r},
                            !.rcpt = [k \in Keys |-> IF cp.rcpt[k] >= m.r THEN cp.rcpt[k] ELSE 0]]
    /\ UNCHANGED <<dp, feed, backup, boot, probe>>

TakeBackup ==
    /\ boot < MaxBoot
    /\ backup # cp
    /\ backup' = cp
    /\ UNCHANGED <<dp, feed, cp, boot, probe>>

RestoreBackup ==
    /\ boot < MaxBoot
    /\ boot' = boot + 1
    /\ cp' = backup
    /\ UNCHANGED <<dp, feed, backup, probe>>

Next ==
    \/ \E k \in Keys : Change(k)
    \/ Move
    \/ \E cat \in SUBSET Keys, rev \in {1, dp.rev + 1} : Restore(cat, rev)
    \/ \E t \in Tickets :
          Begin(t) \/ ReadAuthority(t) \/ RecvProve(t) \/ ProveReply(t)
          \/ Commit(t) \/ RecvActivate(t)
    \/ TicketEnds
    \/ \E m \in feed : Process(m)
    \/ TakeBackup \/ RestoreBackup

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ dp.branch \in 1..MaxBranch /\ dp.rev \in 1..MaxRev /\ dp.cat \subseteq Keys
    /\ cp.auth \in 0..MaxBranch /\ cp.floor \in 0..MaxRev /\ cp.mirror \subseteq Keys
    /\ cp.seen \subseteq feed

\* Once a session is active and the CP has processed all its branch emitted,
\* the mirror is the session's catalog: nothing lost, nothing resurrected.
MirrorSettles ==
    (~dp.pending /\ {m \in feed : m.b = dp.branch} \subseteq cp.seen)
        => cp.mirror = dp.cat

\* While one database lives, the CP never goes back to a branch it left.
NoBranchGoesBack == [][boot' = boot => cp'.auth >= cp.auth]_vars
=============================================================================
