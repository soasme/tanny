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
  LET r == LET S97(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_i0_slot_1_0 = a_amount]
      st9 == S8(p6)
      S11(p10) == [p10 EXCEPT !.l_pc = 1]
      st12 == S11(st9) IN st12 ELSE LET S95(p13) == (IF (IrLocal(p13.l_pc) = 1) THEN LET S15(p14) == [p14 EXCEPT !.l_i0_r_0 = p14.s_balance]
      st16 == S15(p13)
      S18(p17) == [p17 EXCEPT !.l_i0_r_1 = IrLocal(p17.l_i0_slot_1_0)]
      st19 == S18(st16)
      S21(p20) == [p20 EXCEPT !.l_i0_r_3 = (IrLocal(p20.l_i0_r_0) >= IrLocal(p20.l_i0_r_1))]
      st22 == S21(st19)
      S30(p23) == (IF IrLocal(p23.l_i0_r_3) THEN LET S25(p24) == [p24 EXCEPT !.l_pc = 3]
      st26 == S25(p23) IN st26 ELSE LET S28(p27) == [p27 EXCEPT !.l_pc = 6]
      st29 == S28(p23) IN st29)
      st31 == S30(st22) IN st31 ELSE LET S93(p32) == (IF (IrLocal(p32.l_pc) = 2) THEN LET S34(p33) == [p33 EXCEPT !.l_pc = 7]
      st35 == S34(p32) IN st35 ELSE LET S91(p36) == (IF (IrLocal(p36.l_pc) = 3) THEN LET S38(p37) == [p37 EXCEPT !.l_i0_r_4 = p37.s_approved]
      st39 == S38(p36)
      S41(p40) == [p40 EXCEPT !.l_i0_r_5 = IrLocal(p40.l_i0_slot_1_0)]
      st42 == S41(st39)
      S44(p43) == [p43 EXCEPT !.l_i0_ovp_2_v = (IF (IrLocal(p43.l_i0_r_4) > (2147483647 - IrLocal(p43.l_i0_r_5))) THEN 0 ELSE (IrLocal(p43.l_i0_r_4) + IrLocal(p43.l_i0_r_5)))]
      st45 == S44(st42)
      S47(p46) == [p46 EXCEPT !.l_i0_ovp_2_f = (IrLocal(p46.l_i0_r_4) > (2147483647 - IrLocal(p46.l_i0_r_5)))]
      st48 == S47(st45)
      S50(p49) == [p49 EXCEPT !.l_i0_ovb_2 = IrLocal(p49.l_i0_ovp_2_f)]
      st51 == S50(st48)
      S59(p52) == (IF IrLocal(p52.l_i0_ovb_2) THEN LET S54(p53) == [p53 EXCEPT !.l_pc = 4]
      st55 == S54(p52) IN st55 ELSE LET S57(p56) == [p56 EXCEPT !.l_pc = 5]
      st58 == S57(p52) IN st58)
      st60 == S59(st51) IN st60 ELSE LET S89(p61) == (IF (IrLocal(p61.l_pc) = 4) THEN LET S63(p62) == IrFail("integer overflow")
      st64 == S63(p61) IN st64 ELSE LET S87(p65) == (IF (IrLocal(p65.l_pc) = 5) THEN LET S67(p66) == [p66 EXCEPT !.l_i0_r_7 = IrLocal(p66.l_i0_ovp_2_v)]
      st68 == S67(p65)
      S70(p69) == [p69 EXCEPT !.s_approved = IrLocal(p69.l_i0_r_7)]
      st71 == S70(st68)
      S73(p72) == [p72 EXCEPT !.l_pc = 7]
      st74 == S73(st71) IN st74 ELSE LET S85(p75) == (IF (IrLocal(p75.l_pc) = 6) THEN LET S77(p76) == [p76 EXCEPT !.l_pc = 2]
      st78 == S77(p75) IN st78 ELSE LET S83(p79) == (IF (IrLocal(p79.l_pc) = 7) THEN LET S81(p80) == [p80 EXCEPT !.o = "ret", !.ret = None]
      st82 == S81(p79) IN st82 ELSE p79)
      st84 == S83(p75) IN st84)
      st86 == S85(p65) IN st86)
      st88 == S87(p61) IN st88)
      st90 == S89(p36) IN st90)
      st92 == S91(p32) IN st92)
      st94 == S93(p13) IN st94)
      st96 == S95(p6) IN st96)
      st98 == S97(w) IN st98 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1, a_amount)
  ELSE r
Run_approve(a_amount) == LET st0 == [s_balance |-> v_balance, s_approved |-> v_approved, l_pc |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_0 |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_3 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_ovp_2_v |-> Undef, l_i0_ovp_2_f |-> Undef, l_i0_ovb_2 |-> Undef, l_i0_r_7 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S99(p4) == While5(p4, 0, a_amount)
      st100 == S99(st3) IN st100
RECURSIVE While105(_, _)
While105(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(14) ELSE
  LET r == LET S158(p106) == (IF (IrLocal(p106.l_pc) = 0) THEN LET S108(p107) == [p107 EXCEPT !.l_pc = 1]
      st109 == S108(p106) IN st109 ELSE LET S156(p110) == (IF (IrLocal(p110.l_pc) = 1) THEN LET S112(p111) == [p111 EXCEPT !.l_i0_r_0 = p111.s_approved]
      st113 == S112(p110)
      S115(p114) == [p114 EXCEPT !.l_i0_r_1 = p114.s_balance]
      st116 == S115(st113)
      S118(p117) == [p117 EXCEPT !.l_i0_r_2 = (IrLocal(p117.l_i0_r_0) <= IrLocal(p117.l_i0_r_1))]
      st119 == S118(st116)
      S127(p120) == (IF IrLocal(p120.l_i0_r_2) THEN LET S122(p121) == [p121 EXCEPT !.l_pc = 2]
      st123 == S122(p120) IN st123 ELSE LET S125(p124) == [p124 EXCEPT !.l_pc = 3]
      st126 == S125(p120) IN st126)
      st128 == S127(st119) IN st128 ELSE LET S154(p129) == (IF (IrLocal(p129.l_pc) = 2) THEN LET S131(p130) == [p130 EXCEPT !.l_i0_r_4 = p130.s_balance]
      st132 == S131(p129)
      S134(p133) == [p133 EXCEPT !.l_i0_r_5 = p133.s_approved]
      st135 == S134(st132)
      S137(p136) == [p136 EXCEPT !.l_i0_r_6 = (IrLocal(p136.l_i0_r_4) - IrLocal(p136.l_i0_r_5))]
      st138 == S137(st135)
      S140(p139) == [p139 EXCEPT !.s_balance = IrLocal(p139.l_i0_r_6)]
      st141 == S140(st138)
      S143(p142) == [p142 EXCEPT !.s_approved = 0]
      st144 == S143(st141)
      S146(p145) == [p145 EXCEPT !.o = "ret", !.ret = None]
      st147 == S146(st144) IN st147 ELSE LET S152(p148) == (IF (IrLocal(p148.l_pc) = 3) THEN LET S150(p149) == IF FALSE THEN p149 ELSE [p149 EXCEPT !.o = "assert", !.line = 15]
      st151 == S150(p148) IN st151 ELSE p148)
      st153 == S152(p129) IN st153)
      st155 == S154(p110) IN st155)
      st157 == S156(p106) IN st157)
      st159 == S158(w) IN st159 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While105([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_pay == LET st0 == [s_balance |-> v_balance, s_approved |-> v_approved, l_pc |-> Undef, l_i0_r_0 |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_6 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S102(p101) == [p101 EXCEPT !.l_pc = 0]
      st103 == S102(st0)
      S160(p104) == While105(p104, 0)
      st161 == S160(st103) IN st161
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

