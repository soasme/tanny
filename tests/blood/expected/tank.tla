\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_level, v_phase
vars == <<v_level, v_phase>>
Cur == [s_level |-> v_level, s_phase |-> v_phase]
RECURSIVE While5(_, _)
While5(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(8) ELSE
  LET r == LET S46(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_pc = 1]
      st9 == S8(p6) IN st9 ELSE LET S44(p10) == (IF (IrLocal(p10.l_pc) = 1) THEN LET S12(p11) == [p11 EXCEPT !.s_level = 0]
      st13 == S12(p10)
      S15(p14) == [p14 EXCEPT !.s_phase = (IF (0 = 0) THEN [tag |-> "Warm", of |-> <<>>] ELSE [tag |-> "Hot", of |-> <<>>])]
      st16 == S15(st13)
      S18(p17) == [p17 EXCEPT !.l_i0_r_5 = p17.s_level]
      st19 == S18(st16)
      S21(p20) == [p20 EXCEPT !.l_i0_r_6 = (IrLocal(p20.l_i0_r_5) = 0)]
      st22 == S21(st19)
      S30(p23) == (IF IrLocal(p23.l_i0_r_6) THEN LET S25(p24) == [p24 EXCEPT !.l_pc = 2]
      st26 == S25(p23) IN st26 ELSE LET S28(p27) == [p27 EXCEPT !.l_pc = 3]
      st29 == S28(p23) IN st29)
      st31 == S30(st22) IN st31 ELSE LET S42(p32) == (IF (IrLocal(p32.l_pc) = 2) THEN LET S34(p33) == [p33 EXCEPT !.o = "ret", !.ret = None]
      st35 == S34(p32) IN st35 ELSE LET S40(p36) == (IF (IrLocal(p36.l_pc) = 3) THEN LET S38(p37) == IF FALSE THEN p37 ELSE [p37 EXCEPT !.o = "assert", !.line = 11]
      st39 == S38(p36) IN st39 ELSE p36)
      st41 == S40(p32) IN st41)
      st43 == S42(p10) IN st43)
      st45 == S44(p6) IN st45)
      st47 == S46(w) IN st47 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_drain == LET st0 == [s_level |-> v_level, s_phase |-> v_phase, l_pc |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_6 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S48(p4) == While5(p4, 0)
      st49 == S48(st3) IN st49
RECURSIVE While54(_, _)
While54(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(3) ELSE
  LET r == LET S149(p55) == (IF (IrLocal(p55.l_pc) = 0) THEN LET S57(p56) == [p56 EXCEPT !.l_pc = 1]
      st58 == S57(p55) IN st58 ELSE LET S147(p59) == (IF (IrLocal(p59.l_pc) = 1) THEN LET S61(p60) == [p60 EXCEPT !.l_i0_r_1 = p60.s_level]
      st62 == S61(p59)
      S64(p63) == [p63 EXCEPT !.l_i0_r_2 = (IrLocal(p63.l_i0_r_1) < 3)]
      st65 == S64(st62)
      S73(p66) == (IF IrLocal(p66.l_i0_r_2) THEN LET S68(p67) == [p67 EXCEPT !.l_pc = 3]
      st69 == S68(p66) IN st69 ELSE LET S71(p70) == [p70 EXCEPT !.l_pc = 4]
      st72 == S71(p66) IN st72)
      st74 == S73(st65) IN st74 ELSE LET S145(p75) == (IF (IrLocal(p75.l_pc) = 2) THEN LET S77(p76) == [p76 EXCEPT !.l_pc = 5]
      st78 == S77(p75) IN st78 ELSE LET S143(p79) == (IF (IrLocal(p79.l_pc) = 3) THEN LET S81(p80) == [p80 EXCEPT !.l_i0_r_4 = p80.s_level]
      st82 == S81(p79)
      S84(p83) == [p83 EXCEPT !.l_i0_r_5 = (IrLocal(p83.l_i0_r_4) + 1)]
      st85 == S84(st82)
      S87(p86) == [p86 EXCEPT !.s_level = IrLocal(p86.l_i0_r_5)]
      st88 == S87(st85)
      S90(p89) == [p89 EXCEPT !.l_pc = 5]
      st91 == S90(st88) IN st91 ELSE LET S141(p92) == (IF (IrLocal(p92.l_pc) = 4) THEN LET S94(p93) == [p93 EXCEPT !.l_pc = 2]
      st95 == S94(p92) IN st95 ELSE LET S139(p96) == (IF (IrLocal(p96.l_pc) = 5) THEN LET S98(p97) == [p97 EXCEPT !.l_i0_r_10 = p97.s_level]
      st99 == S98(p96)
      S101(p100) == [p100 EXCEPT !.l_i0_r_11 = (IrLocal(p100.l_i0_r_10) = 3)]
      st102 == S101(st99)
      S110(p103) == (IF IrLocal(p103.l_i0_r_11) THEN LET S105(p104) == [p104 EXCEPT !.l_pc = 7]
      st106 == S105(p103) IN st106 ELSE LET S108(p107) == [p107 EXCEPT !.l_pc = 8]
      st109 == S108(p103) IN st109)
      st111 == S110(st102) IN st111 ELSE LET S137(p112) == (IF (IrLocal(p112.l_pc) = 6) THEN LET S114(p113) == [p113 EXCEPT !.l_pc = 9]
      st115 == S114(p112) IN st115 ELSE LET S135(p116) == (IF (IrLocal(p116.l_pc) = 7) THEN LET S118(p117) == [p117 EXCEPT !.s_phase = (IF (1 = 0) THEN [tag |-> "Warm", of |-> <<>>] ELSE [tag |-> "Hot", of |-> <<>>])]
      st119 == S118(p116)
      S121(p120) == [p120 EXCEPT !.l_pc = 9]
      st122 == S121(st119) IN st122 ELSE LET S133(p123) == (IF (IrLocal(p123.l_pc) = 8) THEN LET S125(p124) == [p124 EXCEPT !.l_pc = 6]
      st126 == S125(p123) IN st126 ELSE LET S131(p127) == (IF (IrLocal(p127.l_pc) = 9) THEN LET S129(p128) == [p128 EXCEPT !.o = "ret", !.ret = None]
      st130 == S129(p127) IN st130 ELSE p127)
      st132 == S131(p123) IN st132)
      st134 == S133(p116) IN st134)
      st136 == S135(p112) IN st136)
      st138 == S137(p96) IN st138)
      st140 == S139(p92) IN st140)
      st142 == S141(p79) IN st142)
      st144 == S143(p75) IN st144)
      st146 == S145(p59) IN st146)
      st148 == S147(p55) IN st148)
      st150 == S149(w) IN st150 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While54([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_fill == LET st0 == [s_level |-> v_level, s_phase |-> v_phase, l_pc |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_10 |-> Undef, l_i0_r_11 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S51(p50) == [p50 EXCEPT !.l_pc = 0]
      st52 == S51(st0)
      S151(p53) == While54(p53, 0)
      st152 == S151(st52) IN st152
A_drain ==
  /\ LET r == Run_drain IN
     /\ Assert(r.o # "assert", "tanny|assertion|drain|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_level' = r.s_level
     /\ v_phase' = r.s_phase
Step_drain == A_drain
A_fill ==
  /\ LET r == Run_fill IN
     /\ Assert(r.o # "assert", "tanny|assertion|fill|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_level' = r.s_level
     /\ v_phase' = r.s_phase
Step_fill == A_fill
Init == ((v_level = 0) /\ (v_phase = [tag |-> "Warm", of |-> <<>>]))
Next == \/ Step_drain
        \/ Step_fill
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

