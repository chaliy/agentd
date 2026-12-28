---------------------------- MODULE Custody ----------------------------
(***************************************************************************)
(* What a feed pointer to session events means once the session's history  *)
(* has changed under it (src/state/custody.rs, src/stream/event_custody).   *)
(*                                                                          *)
(* A shard tells the control plane (CP) about session events with a         *)
(* pointer: a sequence in the session's history, at a feed position. The CP *)
(* reads the events later, maybe after a restore reused the sequence for    *)
(* another event. So a leader first copies the events of a feed prefix to   *)
(* an immutable manifest, a quorum commit seals one manifest for that        *)
(* prefix, and only then are the pointers sent, naming the manifest.        *)
(*                                                                          *)
(* Around it: a session restore stops new events (prepare) and replaces the *)
(* history only once no pointer of the session is waiting; deletion and the *)
(* forward of a moved copy wait the same way (`Delete`). A history flush    *)
(* captures its branch and may land after a restore. A lost shard is        *)
(* rebuilt from its shipped state as a new incarnation with a new branch;   *)
(* it hands out the lost feed positions again. A candidate, a flush and     *)
(* any acknowledgement can arrive long after, across all of that.          *)
(*                                                                          *)
(* One session, whose every event is pointed to, one event per pointer.     *)
(* Events are numbered as they happen and never reuse a number, so `v` in a *)
(* pointer is the event it was made for: the truth the properties compare   *)
(* with, which the protocol never looks at.                                 *)
(*                                                                          *)
(* Bug configurations:                                                      *)
(*  - "pointer_only": pointers are sent without a manifest and the CP reads *)
(*    the live history: a restore gives it another event.                   *)
(*  - "restore_early": the restore doesn't wait for the feed; a waiting     *)
(*    pointer's event is gone before anything copied it.                    *)
(*  - "late_flush": a flush lands on whatever branch is current.            *)
(*  - "unsealed": each leader sends the manifest it built itself; one       *)
(*    position is accepted under two.                                       *)
(*  - "any_incarnation": a seal from before a rebuild binds the rebuilt     *)
(*    feed's positions to the lost shard's events.                          *)
(*  - "unfenced_ack": an acknowledgement from before a rebuild drops        *)
(*    pointers the rebuilt shard never sent. `FeedAcked` names no           *)
(*    incarnation: the code relies on every member of the lost shard being   *)
(*    stopped before the rebuild (docs/operations.md), not on a check.      *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Leaders, MaxEvents, MaxLen, MaxInc, MaxBranch, Bug

None == [none |-> TRUE]

VARIABLES
    s,       \* the shard's replicated state, see Init
    shipped, \* a copy of s in the object store
    inc,     \* the shard's incarnation
    event,   \* events that ever happened
    branches,\* branches ever used
    cand,    \* cand[n]: the last manifest leader n built, with its seal request
    flush,   \* a flush in flight
    acks,    \* acknowledgements ever answered
    cp,      \* pointers the CP accepted, each with the manifest it names
    lost     \* ghost: a pointer left the feed that the CP never accepted

vars == <<s, shipped, inc, event, branches, cand, flush, acks, cp, lost>>

Init ==
    /\ s = [branch |-> 1,          \* the history's branch, 0 once deleted
            fenced |-> FALSE,      \* a restore is prepared
            hist |-> <<>>,         \* events by sequence, in memory
            seg |-> [q \in 1..MaxLen |-> 0], \* the same once flushed; read first
            feed |-> <<>>,         \* waiting pointers, positions contiguous
            next |-> 1,            \* next feed position
            acked |-> 0,
            seal |-> None]
    /\ shipped = s
    /\ inc = 1
    /\ event = 0
    /\ branches = 1
    /\ cand = [n \in Leaders |-> None]
    /\ flush = None
    /\ acks = {}
    /\ cp = {}
    /\ lost = FALSE

Read(q) == IF s.seg[q] # 0 THEN s.seg[q]
           ELSE IF q <= Len(s.hist) THEN s.hist[q] ELSE 0

-----------------------------------------------------------------------------
(* The session. *)

Emit ==
    /\ s.branch # 0 /\ ~s.fenced
    /\ event < MaxEvents /\ Len(s.hist) < MaxLen
    /\ event' = event + 1
    /\ s' = [s EXCEPT !.hist = Append(@, event + 1),
                      !.feed = Append(@, [i |-> s.next, b |-> s.branch,
                                          q |-> Len(s.hist) + 1, v |-> event + 1]),
                      !.next = @ + 1]
    /\ UNCHANGED <<shipped, inc, branches, cand, flush, acks, cp, lost>>

StartFlush ==
    /\ s.branch # 0 /\ s.hist # <<>>
    /\ flush' = [b |-> s.branch, hist |-> s.hist]
    /\ UNCHANGED <<s, shipped, inc, event, branches, cand, acks, cp, lost>>

RecvFlush ==
    /\ s.branch # 0 /\ flush # None
    /\ Bug = "late_flush" \/ flush.b = s.branch
    /\ s' = [s EXCEPT !.seg = [q \in 1..MaxLen |->
                IF q <= Len(flush.hist) THEN flush.hist[q] ELSE s.seg[q]]]
    /\ UNCHANGED <<shipped, inc, event, branches, cand, flush, acks, cp, lost>>

Prepare ==
    /\ s.branch # 0 /\ ~s.fenced
    /\ s' = [s EXCEPT !.fenced = TRUE]
    /\ UNCHANGED <<shipped, inc, event, branches, cand, flush, acks, cp, lost>>

\* Every pointer in the feed is this session's.
Waits == s.feed # <<>> /\ Bug # "restore_early"

\* The history goes back to its first n events, on a new branch.
Revert(n) ==
    /\ s.branch # 0 /\ s.fenced /\ ~Waits
    /\ branches < MaxBranch
    /\ branches' = branches + 1
    /\ s' = [s EXCEPT !.branch = branches + 1, !.fenced = FALSE,
                      !.hist = SubSeq(@, 1, n),
                      !.seg = [q \in 1..MaxLen |-> IF q <= n THEN @[q] ELSE 0]]
    /\ UNCHANGED <<shipped, inc, event, cand, flush, acks, cp, lost>>

Delete ==
    /\ s.branch # 0 /\ ~s.fenced /\ ~Waits
    /\ s' = [s EXCEPT !.branch = 0, !.hist = <<>>, !.seg = [q \in 1..MaxLen |-> 0]]
    /\ UNCHANGED <<shipped, inc, event, branches, cand, flush, acks, cp, lost>>

-----------------------------------------------------------------------------
(* The feed. *)

\* A leader copies the events of the first n waiting pointers. Any node that
\* was a leader may still have such a candidate in flight.
Build(l, n) ==
    /\ s.seal = None /\ s.branch # 0
    /\ \A k \in 1..n : s.feed[k].b = s.branch /\ Read(s.feed[k].q) # 0
    /\ LET start == s.feed[1].i
       IN cand' = [cand EXCEPT ![l] =
            [inc |-> inc, by |-> l, acked |-> s.acked, start |-> start, through |-> start + n - 1,
             events |-> [k \in 1..n |-> Read(s.feed[k].q)]]]
    /\ UNCHANGED <<s, shipped, inc, event, branches, flush, acks, cp, lost>>

\* The commit that picks one manifest for a prefix.
Seal(l) ==
    LET c == cand[l] IN
    /\ c # None
    /\ c.inc = inc \/ Bug = "any_incarnation"
    /\ s.seal = None
    /\ s.feed # <<>> /\ s.feed[1].i = c.start /\ s.acked = c.acked
    /\ c.through <= s.feed[Len(s.feed)].i
    /\ s' = [s EXCEPT !.seal = c]
    /\ UNCHANGED <<shipped, inc, event, branches, cand, flush, acks, cp, lost>>

\* A leader sends sealed pointers; the CP accepts the first n of them and
\* answers. The answer can arrive at any later time, or never.
Accept(m, n) ==
    /\ IF m = None THEN TRUE ELSE s.feed[n].i <= m.through
    /\ cp' = cp \cup {[inc |-> inc, i |-> s.feed[k].i, q |-> s.feed[k].q,
                       v |-> s.feed[k].v, m |-> m] : k \in 1..n}
    /\ acks' = acks \cup {[inc |-> inc, i |-> s.feed[n].i]}
    /\ UNCHANGED <<s, shipped, inc, event, branches, cand, flush, lost>>

Send(n) ==
    \/ s.seal # None /\ Accept(s.seal, n)
    \/ Bug = "pointer_only" /\ Accept(None, n)
    \/ /\ Bug = "unsealed"
       /\ \E l \in Leaders :
             /\ cand[l] # None /\ cand[l].inc = inc /\ cand[l].start = s.feed[1].i
             /\ Accept(cand[l], n)

RecvAck(a) ==
    /\ a.inc = inc \/ Bug = "unfenced_ack"
    /\ a.i > s.acked
    /\ LET gone == {k \in DOMAIN s.feed : s.feed[k].i <= a.i}
       IN /\ s' = [s EXCEPT !.feed = SubSeq(@, Cardinality(gone) + 1, Len(@)),
                            !.acked = a.i,
                            !.seal = IF @ # None /\ a.i >= @.through THEN None ELSE @]
          /\ lost' = (lost \/ \E k \in gone :
                        ~\E d \in cp : d.inc = inc /\ d.i = s.feed[k].i)
    /\ UNCHANGED <<shipped, inc, event, branches, cand, flush, acks, cp>>

-----------------------------------------------------------------------------
(* Losing the shard. *)

Ship ==
    /\ inc < MaxInc
    /\ shipped # s
    /\ shipped' = s
    /\ UNCHANGED <<s, inc, event, branches, cand, flush, acks, cp, lost>>

\* The rebuilt shard abandons the seal, takes a new branch and rebinds the
\* pointers that still wait to it.
Rebuild ==
    /\ inc < MaxInc
    /\ branches < MaxBranch
    /\ inc' = inc + 1
    /\ branches' = branches + 1
    /\ LET b == IF shipped.branch = 0 THEN 0 ELSE branches + 1
       IN s' = [shipped EXCEPT !.seal = None, !.fenced = FALSE, !.branch = b,
                               !.feed = [k \in DOMAIN @ |-> [@[k] EXCEPT !.b = b]]]
    /\ UNCHANGED <<shipped, event, cand, flush, acks, cp, lost>>

Next ==
    \/ Emit \/ StartFlush \/ RecvFlush \/ Prepare \/ Delete \/ Ship \/ Rebuild
    \/ \E n \in 0..Len(s.hist) : Revert(n)
    \/ \E n \in 1..Len(s.feed) : Send(n) \/ \E l \in Leaders : Build(l, n)
    \/ \E l \in Leaders : Seal(l)
    \/ \E a \in acks : RecvAck(a)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ s.branch \in 0..branches
    /\ \A k \in DOMAIN s.feed : s.feed[k].i = s.next - Len(s.feed) + k - 1

\* However late the CP reads an accepted pointer, it gets the event the
\* pointer was made for.
AcceptedIsOriginal ==
    \A d \in cp :
        d.v = IF d.m = None THEN Read(d.q)
              ELSE d.m.events[d.i - d.m.start + 1]

\* A waiting pointer can still be delivered: its event is in the sealed
\* manifest or in the history.
WaitingIsReadable ==
    \A k \in DOMAIN s.feed :
        LET p == s.feed[k] IN
        \/ s.seal # None /\ p.i <= s.seal.through
        \/ s.branch = p.b /\ Read(p.q) = p.v

\* A position is accepted under one manifest only.
OneManifest == \A c, d \in cp : (c.inc = d.inc /\ c.i = d.i) => c.m = d.m

NothingLost == ~lost

\* Leaders are interchangeable.
Symmetry == Permutations(Leaders)
=============================================================================
