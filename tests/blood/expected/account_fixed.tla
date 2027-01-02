\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_balance, v_approved
vars == <<v_balance, v_approved>>
Cur == [s_balance |-> v_balance, s_approved |-> v_approved]
RECURSIVE While5(_, _, _)
While5(w_, n, a_amount) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(8) ELSE
  LET r == LET S103(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_i0_slot_1_0 = a_amount]
      st9 == S8(p6)
      S11(p10) == [p10 EXCEPT !.l_pc = 1]
      st12 == S11(st9) IN st12 ELSE LET S101(p13) == (IF (IrLocal(p13.l_pc) = 1) THEN LET S15(p14) == [p14 EXCEPT !.l_i0_r_0 = p14.s_approved]
      st16 == S15(p13)
      S18(p17) == [p17 EXCEPT !.l_i0_r_1 = IrLocal(p17.l_i0_slot_1_0)]
      st19 == S18(st16)
      S21(p20) == [p20 EXCEPT !.l_i0_ovp_1_v = (IF (IrLocal(p20.l_i0_r_0) > (2147483647 - IrLocal(p20.l_i0_r_1))) THEN 0 ELSE (IrLocal(p20.l_i0_r_0) + IrLocal(p20.l_i0_r_1)))]
      st22 == S21(st19)
      S24(p23) == [p23 EXCEPT !.l_i0_ovp_1_f = (IrLocal(p23.l_i0_r_0) > (2147483647 - IrLocal(p23.l_i0_r_1)))]
      st25 == S24(st22)
      S27(p26) == [p26 EXCEPT !.l_i0_ovb_1 = IrLocal(p26.l_i0_ovp_1_f)]
      st28 == S27(st25)
      S36(p29) == (IF IrLocal(p29.l_i0_ovb_1) THEN LET S31(p30) == [p30 EXCEPT !.l_pc = 2]
      st32 == S31(p29) IN st32 ELSE LET S34(p33) == [p33 EXCEPT !.l_pc = 3]
      st35 == S34(p29) IN st35)
      st37 == S36(st28) IN st37 ELSE LET S99(p38) == (IF (IrLocal(p38.l_pc) = 2) THEN LET S40(p39) == IrFail("integer overflow")
      st41 == S40(p38) IN st41 ELSE LET S97(p42) == (IF (IrLocal(p42.l_pc) = 3) THEN LET S44(p43) == [p43 EXCEPT !.l_i0_r_3 = IrLocal(p43.l_i0_ovp_1_v)]
      st45 == S44(p42)
      S47(p46) == [p46 EXCEPT !.l_i0_r_4 = p46.s_balance]
      st48 == S47(st45)
      S50(p49) == [p49 EXCEPT !.l_i0_r_5 = (IrLocal(p49.l_i0_r_4) >= IrLocal(p49.l_i0_r_3))]
      st51 == S50(st48)
      S59(p52) == (IF IrLocal(p52.l_i0_r_5) THEN LET S54(p53) == [p53 EXCEPT !.l_pc = 5]
      st55 == S54(p52) IN st55 ELSE LET S57(p56) == [p56 EXCEPT !.l_pc = 6]
      st58 == S57(p52) IN st58)
      st60 == S59(st51) IN st60 ELSE LET S95(p61) == (IF (IrLocal(p61.l_pc) = 4) THEN LET S63(p62) == [p62 EXCEPT !.l_pc = 7]
      st64 == S63(p61) IN st64 ELSE LET S93(p65) == (IF (IrLocal(p65.l_pc) = 5) THEN LET S67(p66) == [p66 EXCEPT !.l_i0_r_6 = p66.s_approved]
      st68 == S67(p65)
      S70(p69) == [p69 EXCEPT !.l_i0_r_7 = IrLocal(p69.l_i0_slot_1_0)]
      st71 == S70(st68)
      S73(p72) == [p72 EXCEPT !.l_i0_r_9 = (IrLocal(p72.l_i0_r_6) + IrLocal(p72.l_i0_r_7))]
      st74 == S73(st71)
      S76(p75) == [p75 EXCEPT !.s_approved = IrLocal(p75.l_i0_r_9)]
      st77 == S76(st74)
      S79(p78) == [p78 EXCEPT !.l_pc = 7]
      st80 == S79(st77) IN st80 ELSE LET S91(p81) == (IF (IrLocal(p81.l_pc) = 6) THEN LET S83(p82) == [p82 EXCEPT !.l_pc = 4]
      st84 == S83(p81) IN st84 ELSE LET S89(p85) == (IF (IrLocal(p85.l_pc) = 7) THEN LET S87(p86) == [p86 EXCEPT !.o = "ret", !.ret = None]
      st88 == S87(p85) IN st88 ELSE p85)
      st90 == S89(p81) IN st90)
      st92 == S91(p65) IN st92)
      st94 == S93(p61) IN st94)
      st96 == S95(p42) IN st96)
      st98 == S97(p38) IN st98)
      st100 == S99(p13) IN st100)
      st102 == S101(p6) IN st102)
      st104 == S103(w) IN st104 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1, a_amount)
  ELSE r
Run_approve(a_amount) == LET st0 == [s_balance |-> v_balance, s_approved |-> v_approved, l_pc |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_0 |-> Undef, l_i0_r_1 |-> Undef, l_i0_ovp_1_v |-> Undef, l_i0_ovp_1_f |-> Undef, l_i0_ovb_1 |-> Undef, l_i0_r_3 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_6 |-> Undef, l_i0_r_7 |-> Undef, l_i0_r_9 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S105(p4) == While5(p4, 0, a_amount)
      st106 == S105(st3) IN st106
RECURSIVE While111(_, _)
While111(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(14) ELSE
  LET r == LET S164(p112) == (IF (IrLocal(p112.l_pc) = 0) THEN LET S114(p113) == [p113 EXCEPT !.l_pc = 1]
      st115 == S114(p112) IN st115 ELSE LET S162(p116) == (IF (IrLocal(p116.l_pc) = 1) THEN LET S118(p117) == [p117 EXCEPT !.l_i0_r_0 = p117.s_approved]
      st119 == S118(p116)
      S121(p120) == [p120 EXCEPT !.l_i0_r_1 = p120.s_balance]
      st122 == S121(st119)
      S124(p123) == [p123 EXCEPT !.l_i0_r_2 = (IrLocal(p123.l_i0_r_0) <= IrLocal(p123.l_i0_r_1))]
      st125 == S124(st122)
      S133(p126) == (IF IrLocal(p126.l_i0_r_2) THEN LET S128(p127) == [p127 EXCEPT !.l_pc = 2]
      st129 == S128(p126) IN st129 ELSE LET S131(p130) == [p130 EXCEPT !.l_pc = 3]
      st132 == S131(p126) IN st132)
      st134 == S133(st125) IN st134 ELSE LET S160(p135) == (IF (IrLocal(p135.l_pc) = 2) THEN LET S137(p136) == [p136 EXCEPT !.l_i0_r_4 = p136.s_balance]
      st138 == S137(p135)
      S140(p139) == [p139 EXCEPT !.l_i0_r_5 = p139.s_approved]
      st141 == S140(st138)
      S143(p142) == [p142 EXCEPT !.l_i0_r_6 = (IrLocal(p142.l_i0_r_4) - IrLocal(p142.l_i0_r_5))]
      st144 == S143(st141)
      S146(p145) == [p145 EXCEPT !.s_balance = IrLocal(p145.l_i0_r_6)]
      st147 == S146(st144)
      S149(p148) == [p148 EXCEPT !.s_approved = 0]
      st150 == S149(st147)
      S152(p151) == [p151 EXCEPT !.o = "ret", !.ret = None]
      st153 == S152(st150) IN st153 ELSE LET S158(p154) == (IF (IrLocal(p154.l_pc) = 3) THEN LET S156(p155) == IF FALSE THEN p155 ELSE [p155 EXCEPT !.o = "assert", !.line = 15]
      st157 == S156(p154) IN st157 ELSE p154)
      st159 == S158(p135) IN st159)
      st161 == S160(p116) IN st161)
      st163 == S162(p112) IN st163)
      st165 == S164(w) IN st165 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While111([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_pay == LET st0 == [s_balance |-> v_balance, s_approved |-> v_approved, l_pc |-> Undef, l_i0_r_0 |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_6 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S108(p107) == [p107 EXCEPT !.l_pc = 0]
      st109 == S108(st0)
      S166(p110) == While111(p110, 0)
      st167 == S166(st109) IN st167
D_approve_amount == {1, 2}
A_approve(a_amount) ==
  /\ LET r == Run_approve(a_amount) IN
     /\ Assert(r.o # "assert", "tanny|assertion|approve|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_balance' = v_balance
     /\ v_approved' = r.s_approved
Step_approve == \E a_amount \in D_approve_amount : A_approve(a_amount)
A_pay ==
  /\ LET r == Run_pay IN
     /\ Assert(r.o # "assert", "tanny|assertion|pay|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_balance' = r.s_balance
     /\ v_approved' = r.s_approved
Step_pay == A_pay
Init == ((v_balance = 2) /\ (v_approved = 0))
Next == \/ Step_approve
        \/ Step_pay
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

