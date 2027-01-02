\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_free, v_held
vars == <<v_free, v_held>>
Cur == [s_free |-> v_free, s_held |-> v_held]
RECURSIVE While5(_, _)
While5(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(12) ELSE
  LET r == LET S121(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_pc = 1]
      st9 == S8(p6) IN st9 ELSE LET S119(p10) == (IF (IrLocal(p10.l_pc) = 1) THEN LET S12(p11) == [p11 EXCEPT !.l_i0_r_1 = p11.s_held]
      st13 == S12(p10)
      S15(p14) == [p14 EXCEPT !.l_i0_r_2 = (IrLocal(p14.l_i0_r_1) = 0)]
      st16 == S15(st13)
      S24(p17) == (IF IrLocal(p17.l_i0_r_2) THEN LET S19(p18) == [p18 EXCEPT !.l_pc = 3]
      st20 == S19(p17) IN st20 ELSE LET S22(p21) == [p21 EXCEPT !.l_pc = 4]
      st23 == S22(p17) IN st23)
      st25 == S24(st16) IN st25 ELSE LET S117(p26) == (IF (IrLocal(p26.l_pc) = 2) THEN LET S28(p27) == [p27 EXCEPT !.l_pc = 5]
      st29 == S28(p26) IN st29 ELSE LET S115(p30) == (IF (IrLocal(p30.l_pc) = 3) THEN LET S32(p31) == [p31 EXCEPT !.o = "ret", !.ret = None]
      st33 == S32(p30) IN st33 ELSE LET S113(p34) == (IF (IrLocal(p34.l_pc) = 4) THEN LET S36(p35) == [p35 EXCEPT !.l_pc = 2]
      st37 == S36(p34) IN st37 ELSE LET S111(p38) == (IF (IrLocal(p38.l_pc) = 5) THEN LET S40(p39) == [p39 EXCEPT !.l_i0_r_7 = p39.s_held]
      st41 == S40(p38)
      S43(p42) == [p42 EXCEPT !.l_i0_r_8 = (IrLocal(p42.l_i0_r_7) - 1)]
      st44 == S43(st41)
      S46(p45) == [p45 EXCEPT !.s_held = IrLocal(p45.l_i0_r_8)]
      st47 == S46(st44)
      S49(p48) == [p48 EXCEPT !.l_i0_r_11 = p48.s_free]
      st50 == S49(st47)
      S52(p51) == [p51 EXCEPT !.l_i0_ovp_4_v = (IF (IrLocal(p51.l_i0_r_11) > (2147483647 - 1)) THEN 0 ELSE (IrLocal(p51.l_i0_r_11) + 1))]
      st53 == S52(st50)
      S55(p54) == [p54 EXCEPT !.l_i0_ovp_4_f = (IrLocal(p54.l_i0_r_11) > (2147483647 - 1))]
      st56 == S55(st53)
      S58(p57) == [p57 EXCEPT !.l_i0_ovb_4 = IrLocal(p57.l_i0_ovp_4_f)]
      st59 == S58(st56)
      S67(p60) == (IF IrLocal(p60.l_i0_ovb_4) THEN LET S62(p61) == [p61 EXCEPT !.l_pc = 6]
      st63 == S62(p60) IN st63 ELSE LET S65(p64) == [p64 EXCEPT !.l_pc = 7]
      st66 == S65(p60) IN st66)
      st68 == S67(st59) IN st68 ELSE LET S109(p69) == (IF (IrLocal(p69.l_pc) = 6) THEN LET S71(p70) == IrFail("integer overflow")
      st72 == S71(p69) IN st72 ELSE LET S107(p73) == (IF (IrLocal(p73.l_pc) = 7) THEN LET S75(p74) == [p74 EXCEPT !.l_i0_r_12 = IrLocal(p74.l_i0_ovp_4_v)]
      st76 == S75(p73)
      S78(p77) == [p77 EXCEPT !.s_free = IrLocal(p77.l_i0_r_12)]
      st79 == S78(st76)
      S81(p80) == [p80 EXCEPT !.l_i0_r_15 = p80.s_free]
      st82 == S81(st79)
      S84(p83) == [p83 EXCEPT !.l_i0_r_16 = (IrLocal(p83.l_i0_r_15) <= 2)]
      st85 == S84(st82)
      S93(p86) == (IF IrLocal(p86.l_i0_r_16) THEN LET S88(p87) == [p87 EXCEPT !.l_pc = 8]
      st89 == S88(p86) IN st89 ELSE LET S91(p90) == [p90 EXCEPT !.l_pc = 9]
      st92 == S91(p86) IN st92)
      st94 == S93(st85) IN st94 ELSE LET S105(p95) == (IF (IrLocal(p95.l_pc) = 8) THEN LET S97(p96) == [p96 EXCEPT !.o = "ret", !.ret = None]
      st98 == S97(p95) IN st98 ELSE LET S103(p99) == (IF (IrLocal(p99.l_pc) = 9) THEN LET S101(p100) == IF FALSE THEN p100 ELSE [p100 EXCEPT !.o = "assert", !.line = 16]
      st102 == S101(p99) IN st102 ELSE p99)
      st104 == S103(p95) IN st104)
      st106 == S105(p73) IN st106)
      st108 == S107(p69) IN st108)
      st110 == S109(p38) IN st110)
      st112 == S111(p34) IN st112)
      st114 == S113(p30) IN st114)
      st116 == S115(p26) IN st116)
      st118 == S117(p10) IN st118)
      st120 == S119(p6) IN st120)
      st122 == S121(w) IN st122 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_give == LET st0 == [s_free |-> v_free, s_held |-> v_held, l_pc |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_7 |-> Undef, l_i0_r_8 |-> Undef, l_i0_r_11 |-> Undef, l_i0_ovp_4_v |-> Undef, l_i0_ovp_4_f |-> Undef, l_i0_ovb_4 |-> Undef, l_i0_r_12 |-> Undef, l_i0_r_15 |-> Undef, l_i0_r_16 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S123(p4) == While5(p4, 0)
      st124 == S123(st3) IN st124
RECURSIVE While129(_, _)
While129(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(6) ELSE
  LET r == LET S221(p130) == (IF (IrLocal(p130.l_pc) = 0) THEN LET S132(p131) == [p131 EXCEPT !.l_pc = 1]
      st133 == S132(p130) IN st133 ELSE LET S219(p134) == (IF (IrLocal(p134.l_pc) = 1) THEN LET S136(p135) == [p135 EXCEPT !.l_i0_r_1 = p135.s_free]
      st137 == S136(p134)
      S139(p138) == [p138 EXCEPT !.l_i0_r_2 = (IrLocal(p138.l_i0_r_1) = 0)]
      st140 == S139(st137)
      S148(p141) == (IF IrLocal(p141.l_i0_r_2) THEN LET S143(p142) == [p142 EXCEPT !.l_pc = 3]
      st144 == S143(p141) IN st144 ELSE LET S146(p145) == [p145 EXCEPT !.l_pc = 4]
      st147 == S146(p141) IN st147)
      st149 == S148(st140) IN st149 ELSE LET S217(p150) == (IF (IrLocal(p150.l_pc) = 2) THEN LET S152(p151) == [p151 EXCEPT !.l_pc = 5]
      st153 == S152(p150) IN st153 ELSE LET S215(p154) == (IF (IrLocal(p154.l_pc) = 3) THEN LET S156(p155) == [p155 EXCEPT !.o = "ret", !.ret = None]
      st157 == S156(p154) IN st157 ELSE LET S213(p158) == (IF (IrLocal(p158.l_pc) = 4) THEN LET S160(p159) == [p159 EXCEPT !.l_pc = 2]
      st161 == S160(p158) IN st161 ELSE LET S211(p162) == (IF (IrLocal(p162.l_pc) = 5) THEN LET S164(p163) == [p163 EXCEPT !.l_i0_r_7 = p163.s_free]
      st165 == S164(p162)
      S167(p166) == [p166 EXCEPT !.l_i0_r_8 = (IrLocal(p166.l_i0_r_7) - 1)]
      st168 == S167(st165)
      S170(p169) == [p169 EXCEPT !.s_free = IrLocal(p169.l_i0_r_8)]
      st171 == S170(st168)
      S173(p172) == [p172 EXCEPT !.l_i0_r_11 = p172.s_held]
      st174 == S173(st171)
      S176(p175) == [p175 EXCEPT !.l_i0_ovp_4_v = (IF (IrLocal(p175.l_i0_r_11) > (2147483647 - 1)) THEN 0 ELSE (IrLocal(p175.l_i0_r_11) + 1))]
      st177 == S176(st174)
      S179(p178) == [p178 EXCEPT !.l_i0_ovp_4_f = (IrLocal(p178.l_i0_r_11) > (2147483647 - 1))]
      st180 == S179(st177)
      S182(p181) == [p181 EXCEPT !.l_i0_ovb_4 = IrLocal(p181.l_i0_ovp_4_f)]
      st183 == S182(st180)
      S191(p184) == (IF IrLocal(p184.l_i0_ovb_4) THEN LET S186(p185) == [p185 EXCEPT !.l_pc = 6]
      st187 == S186(p184) IN st187 ELSE LET S189(p188) == [p188 EXCEPT !.l_pc = 7]
      st190 == S189(p184) IN st190)
      st192 == S191(st183) IN st192 ELSE LET S209(p193) == (IF (IrLocal(p193.l_pc) = 6) THEN LET S195(p194) == IrFail("integer overflow")
      st196 == S195(p193) IN st196 ELSE LET S207(p197) == (IF (IrLocal(p197.l_pc) = 7) THEN LET S199(p198) == [p198 EXCEPT !.l_i0_r_12 = IrLocal(p198.l_i0_ovp_4_v)]
      st200 == S199(p197)
      S202(p201) == [p201 EXCEPT !.s_held = IrLocal(p201.l_i0_r_12)]
      st203 == S202(st200)
      S205(p204) == [p204 EXCEPT !.o = "ret", !.ret = None]
      st206 == S205(st203) IN st206 ELSE p197)
      st208 == S207(p193) IN st208)
      st210 == S209(p162) IN st210)
      st212 == S211(p158) IN st212)
      st214 == S213(p154) IN st214)
      st216 == S215(p150) IN st216)
      st218 == S217(p134) IN st218)
      st220 == S219(p130) IN st220)
      st222 == S221(w) IN st222 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While129([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_take == LET st0 == [s_free |-> v_free, s_held |-> v_held, l_pc |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_7 |-> Undef, l_i0_r_8 |-> Undef, l_i0_r_11 |-> Undef, l_i0_ovp_4_v |-> Undef, l_i0_ovp_4_f |-> Undef, l_i0_ovb_4 |-> Undef, l_i0_r_12 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S126(p125) == [p125 EXCEPT !.l_pc = 0]
      st127 == S126(st0)
      S223(p128) == While129(p128, 0)
      st224 == S223(st127) IN st224
A_give ==
  /\ LET r == Run_give IN
     /\ Assert(r.o # "assert", "tanny|assertion|give|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_free' = r.s_free
     /\ v_held' = r.s_held
Step_give == A_give
A_take ==
  /\ LET r == Run_take IN
     /\ Assert(r.o # "assert", "tanny|assertion|take|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_free' = r.s_free
     /\ v_held' = r.s_held
Step_take == A_take
Init == ((v_free = 2) /\ (v_held = 0))
Next == \/ Step_give
        \/ Step_take
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

