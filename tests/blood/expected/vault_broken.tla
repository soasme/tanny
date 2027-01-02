\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_coins, v_audits
vars == <<v_coins, v_audits>>
Cur == [s_coins |-> v_coins, s_audits |-> v_audits]
RECURSIVE While5(_, _)
While5(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(15) ELSE
  LET r == LET S61(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_pc = 1]
      st9 == S8(p6) IN st9 ELSE LET S59(p10) == (IF (IrLocal(p10.l_pc) = 1) THEN LET S12(p11) == [p11 EXCEPT !.l_i0_r_1 = p11.s_coins]
      st13 == S12(p10)
      S15(p14) == [p14 EXCEPT !.l_i0_r_2 = (IrLocal(p14.l_i0_r_1) < 2)]
      st16 == S15(st13)
      S24(p17) == (IF IrLocal(p17.l_i0_r_2) THEN LET S19(p18) == [p18 EXCEPT !.l_pc = 3]
      st20 == S19(p17) IN st20 ELSE LET S22(p21) == [p21 EXCEPT !.l_pc = 4]
      st23 == S22(p17) IN st23)
      st25 == S24(st16) IN st25 ELSE LET S57(p26) == (IF (IrLocal(p26.l_pc) = 2) THEN LET S28(p27) == [p27 EXCEPT !.l_pc = 5]
      st29 == S28(p26) IN st29 ELSE LET S55(p30) == (IF (IrLocal(p30.l_pc) = 3) THEN LET S32(p31) == [p31 EXCEPT !.l_i0_r_4 = p31.s_coins]
      st33 == S32(p30)
      S35(p34) == [p34 EXCEPT !.l_i0_r_5 = (IrLocal(p34.l_i0_r_4) + 1)]
      st36 == S35(st33)
      S38(p37) == [p37 EXCEPT !.s_coins = IrLocal(p37.l_i0_r_5)]
      st39 == S38(st36)
      S41(p40) == [p40 EXCEPT !.l_pc = 5]
      st42 == S41(st39) IN st42 ELSE LET S53(p43) == (IF (IrLocal(p43.l_pc) = 4) THEN LET S45(p44) == [p44 EXCEPT !.l_pc = 2]
      st46 == S45(p43) IN st46 ELSE LET S51(p47) == (IF (IrLocal(p47.l_pc) = 5) THEN LET S49(p48) == [p48 EXCEPT !.o = "ret", !.ret = None]
      st50 == S49(p47) IN st50 ELSE p47)
      st52 == S51(p43) IN st52)
      st54 == S53(p30) IN st54)
      st56 == S55(p26) IN st56)
      st58 == S57(p10) IN st58)
      st60 == S59(p6) IN st60)
      st62 == S61(w) IN st62 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_put == LET st0 == [s_coins |-> v_coins, s_audits |-> v_audits, l_pc |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S63(p4) == While5(p4, 0)
      st64 == S63(st3) IN st64
RECURSIVE While69(_, _)
While69(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(6) ELSE
  LET r == LET S224(p70) == (IF (IrLocal(p70.l_pc) = 0) THEN LET S72(p71) == [p71 EXCEPT !.l_pc = 1]
      st73 == S72(p70) IN st73 ELSE LET S222(p74) == (IF (IrLocal(p74.l_pc) = 1) THEN LET S76(p75) == [p75 EXCEPT !.l_i0_r_1 = p75.s_coins]
      st77 == S76(p74)
      S79(p78) == [p78 EXCEPT !.l_i0_r_2 = (IrLocal(p78.l_i0_r_1) > 0)]
      st80 == S79(st77)
      S88(p81) == (IF IrLocal(p81.l_i0_r_2) THEN LET S83(p82) == [p82 EXCEPT !.l_pc = 2]
      st84 == S83(p81) IN st84 ELSE LET S86(p85) == [p85 EXCEPT !.l_pc = 12]
      st87 == S86(p81) IN st87)
      st89 == S88(st80) IN st89 ELSE LET S220(p90) == (IF (IrLocal(p90.l_pc) = 2) THEN LET S92(p91) == [p91 EXCEPT !.l_i0_r_15 = p91.s_coins]
      st93 == S92(p90)
      S95(p94) == [p94 EXCEPT !.l_i0_r_16 = (IrLocal(p94.l_i0_r_15) - 1)]
      st96 == S95(st93)
      S98(p97) == [p97 EXCEPT !.s_coins = IrLocal(p97.l_i0_r_16)]
      st99 == S98(st96)
      S101(p100) == [p100 EXCEPT !.l_i0_r_19 = p100.s_coins]
      st102 == S101(st99)
      S104(p103) == [p103 EXCEPT !.l_i0_r_20 = (IrLocal(p103.l_i0_r_19) + 1)]
      st105 == S104(st102)
      S107(p106) == [p106 EXCEPT !.l_pc = 3]
      st108 == S107(st105) IN st108 ELSE LET S218(p109) == (IF (IrLocal(p109.l_pc) = 3) THEN LET S111(p110) == [p110 EXCEPT !.l_pc = 7]
      st112 == S111(p109) IN st112 ELSE LET S216(p113) == (IF (IrLocal(p113.l_pc) = 4) THEN LET S115(p114) == [p114 EXCEPT !.l_i0_slot_3_0 = IrLocal(p114.l_i0_r_20)]
      st116 == S115(p113)
      S118(p117) == [p117 EXCEPT !.l_pc = 5]
      st119 == S118(st116) IN st119 ELSE LET S214(p120) == (IF (IrLocal(p120.l_pc) = 5) THEN LET S122(p121) == [p121 EXCEPT !.l_i0_r_21 = IrLocal(p121.l_i0_slot_3_0)]
      st123 == S122(p120)
      S125(p124) == [p124 EXCEPT !.l_i0_slot_1_0 = IrLocal(p124.l_i0_r_21)]
      st126 == S125(st123)
      S128(p127) == [p127 EXCEPT !.l_i0_r_23 = IrLocal(p127.l_i0_slot_1_0)]
      st129 == S128(st126)
      S131(p130) == [p130 EXCEPT !.l_i0_r_24 = (IrLocal(p130.l_i0_r_23) <= 1)]
      st132 == S131(st129)
      S140(p133) == (IF IrLocal(p133.l_i0_r_24) THEN LET S135(p134) == [p134 EXCEPT !.l_pc = 6]
      st136 == S135(p133) IN st136 ELSE LET S138(p137) == [p137 EXCEPT !.l_pc = 13]
      st139 == S138(p133) IN st139)
      st141 == S140(st132) IN st141 ELSE LET S212(p142) == (IF (IrLocal(p142.l_pc) = 6) THEN LET S144(p143) == [p143 EXCEPT !.l_i0_r_26 = IrLocal(p143.l_i0_slot_1_0)]
      st145 == S144(p142)
      S147(p146) == [p146 EXCEPT !.o = "ret", !.ret = IrLocal(p146.l_i0_r_26)]
      st148 == S147(st145) IN st148 ELSE LET S210(p149) == (IF (IrLocal(p149.l_pc) = 7) THEN LET S151(p150) == [p150 EXCEPT !.l_i0_r_28 = p150.s_audits]
      st152 == S151(p149)
      S154(p153) == [p153 EXCEPT !.l_i0_r_29 = (IrLocal(p153.l_i0_r_28) < 3)]
      st155 == S154(st152)
      S163(p156) == (IF IrLocal(p156.l_i0_r_29) THEN LET S158(p157) == [p157 EXCEPT !.l_pc = 8]
      st159 == S158(p156) IN st159 ELSE LET S161(p160) == [p160 EXCEPT !.l_pc = 9]
      st162 == S161(p156) IN st162)
      st164 == S163(st155) IN st164 ELSE LET S208(p165) == (IF (IrLocal(p165.l_pc) = 8) THEN LET S167(p166) == [p166 EXCEPT !.l_i0_r_32 = p166.s_audits]
      st168 == S167(p165)
      S170(p169) == [p169 EXCEPT !.l_i0_r_33 = (IrLocal(p169.l_i0_r_32) + 1)]
      st171 == S170(st168)
      S173(p172) == [p172 EXCEPT !.s_audits = IrLocal(p172.l_i0_r_33)]
      st174 == S173(st171)
      S176(p175) == [p175 EXCEPT !.l_pc = 11]
      st177 == S176(st174) IN st177 ELSE LET S206(p178) == (IF (IrLocal(p178.l_pc) = 9) THEN LET S180(p179) == [p179 EXCEPT !.l_pc = 10]
      st181 == S180(p178) IN st181 ELSE LET S204(p182) == (IF (IrLocal(p182.l_pc) = 10) THEN LET S184(p183) == [p183 EXCEPT !.l_pc = 11]
      st185 == S184(p182) IN st185 ELSE LET S202(p186) == (IF (IrLocal(p186.l_pc) = 11) THEN LET S188(p187) == [p187 EXCEPT !.l_pc = 4]
      st189 == S188(p186) IN st189 ELSE LET S200(p190) == (IF (IrLocal(p190.l_pc) = 12) THEN LET S192(p191) == [p191 EXCEPT !.o = "raise"]
      st193 == S192(p190) IN st193 ELSE LET S198(p194) == (IF (IrLocal(p194.l_pc) = 13) THEN LET S196(p195) == IrFail("ensures violation")
      st197 == S196(p194) IN st197 ELSE p194)
      st199 == S198(p190) IN st199)
      st201 == S200(p186) IN st201)
      st203 == S202(p182) IN st203)
      st205 == S204(p178) IN st205)
      st207 == S206(p165) IN st207)
      st209 == S208(p149) IN st209)
      st211 == S210(p142) IN st211)
      st213 == S212(p120) IN st213)
      st215 == S214(p113) IN st215)
      st217 == S216(p109) IN st217)
      st219 == S218(p90) IN st219)
      st221 == S220(p74) IN st221)
      st223 == S222(p70) IN st223)
      st225 == S224(w) IN st225 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While69([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_take == LET st0 == [s_coins |-> v_coins, s_audits |-> v_audits, l_pc |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_15 |-> Undef, l_i0_r_16 |-> Undef, l_i0_r_19 |-> Undef, l_i0_r_20 |-> Undef, l_i0_slot_3_0 |-> Undef, l_i0_r_21 |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_23 |-> Undef, l_i0_r_24 |-> Undef, l_i0_r_26 |-> Undef, l_i0_r_28 |-> Undef, l_i0_r_29 |-> Undef, l_i0_r_32 |-> Undef, l_i0_r_33 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S66(p65) == [p65 EXCEPT !.l_pc = 0]
      st67 == S66(st0)
      S226(p68) == While69(p68, 0)
      st227 == S226(st67) IN st227
A_put ==
  /\ LET r == Run_put IN
     /\ Assert(r.o # "assert", "tanny|assertion|put|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_coins' = r.s_coins
     /\ v_audits' = v_audits
Step_put == A_put
A_take ==
  /\ LET r == Run_take IN
     /\ Assert(r.o # "assert", "tanny|assertion|take|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_coins' = r.s_coins
     /\ v_audits' = r.s_audits
Step_take == A_take
Init == ((v_coins = 2) /\ (v_audits = 0))
Next == \/ Step_put
        \/ Step_take
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

