\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_mode, v_jobs
vars == <<v_mode, v_jobs>>
Cur == [s_mode |-> v_mode, s_jobs |-> v_jobs]
RECURSIVE While5(_, _)
While5(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(19) ELSE
  LET r == LET S65(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_pc = 1]
      st9 == S8(p6) IN st9 ELSE LET S63(p10) == (IF (IrLocal(p10.l_pc) = 1) THEN LET S13(p11) == [p11 EXCEPT !.l_i0_r_0 = (LET c12 == p11.s_mode IN IF c12.tag = "Idle" THEN 0 ELSE IF c12.tag = "Busy" THEN 1 ELSE IF c12.tag = "Done" THEN 2 ELSE IrFail("no arm matches the value"))]
      st14 == S13(p10)
      S16(p15) == [p15 EXCEPT !.l_i0_slot_1_0 = IrLocal(p15.l_i0_r_0)]
      st17 == S16(st14)
      S19(p18) == [p18 EXCEPT !.l_i0_r_1 = IrLocal(p18.l_i0_slot_1_0)]
      st20 == S19(st17)
      S28(p21) == (IF (IrLocal(p21.l_i0_r_1) = 1) THEN LET S23(p22) == [p22 EXCEPT !.l_pc = 4]
      st24 == S23(p21) IN st24 ELSE LET S26(p25) == [p25 EXCEPT !.l_pc = 5]
      st27 == S26(p21) IN st27)
      st29 == S28(st20) IN st29 ELSE LET S61(p30) == (IF (IrLocal(p30.l_pc) = 2) THEN LET S32(p31) == [p31 EXCEPT !.l_pc = 6]
      st33 == S32(p30) IN st33 ELSE LET S59(p34) == (IF (IrLocal(p34.l_pc) = 3) THEN LET S36(p35) == [p35 EXCEPT !.s_mode = (IF (2 = 0) THEN [tag |-> "Idle", of |-> <<>>] ELSE (IF (2 = 1) THEN [tag |-> "Busy", of |-> <<>>] ELSE [tag |-> "Done", of |-> <<>>]))]
      st37 == S36(p34)
      S39(p38) == [p38 EXCEPT !.l_pc = 6]
      st40 == S39(st37) IN st40 ELSE LET S57(p41) == (IF (IrLocal(p41.l_pc) = 4) THEN LET S43(p42) == [p42 EXCEPT !.l_pc = 3]
      st44 == S43(p41) IN st44 ELSE LET S55(p45) == (IF (IrLocal(p45.l_pc) = 5) THEN LET S47(p46) == [p46 EXCEPT !.l_pc = 2]
      st48 == S47(p45) IN st48 ELSE LET S53(p49) == (IF (IrLocal(p49.l_pc) = 6) THEN LET S51(p50) == [p50 EXCEPT !.o = "ret", !.ret = None]
      st52 == S51(p49) IN st52 ELSE p49)
      st54 == S53(p45) IN st54)
      st56 == S55(p41) IN st56)
      st58 == S57(p34) IN st58)
      st60 == S59(p30) IN st60)
      st62 == S61(p10) IN st62)
      st64 == S63(p6) IN st64)
      st66 == S65(w) IN st66 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_finish == LET st0 == [s_mode |-> v_mode, s_jobs |-> v_jobs, l_pc |-> Undef, l_i0_r_0 |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_1 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S67(p4) == While5(p4, 0)
      st68 == S67(st3) IN st68
RECURSIVE While73(_, _, _)
While73(w_, n, a_to) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(23) ELSE
  LET r == LET S118(p74) == (IF (IrLocal(p74.l_pc) = 0) THEN LET S77(p75) == [p75 EXCEPT !.l_i0_slot_1_0 = (LET c76 == a_to IN IF c76.tag = "Idle" THEN 0 ELSE IF c76.tag = "Busy" THEN 1 ELSE IF c76.tag = "Done" THEN 2 ELSE IrFail("no arm matches the value"))]
      st78 == S77(p74)
      S80(p79) == [p79 EXCEPT !.l_pc = 1]
      st81 == S80(st78) IN st81 ELSE LET S116(p82) == (IF (IrLocal(p82.l_pc) = 1) THEN LET S84(p83) == [p83 EXCEPT !.l_i0_r_0 = IrLocal(p83.l_i0_slot_1_0)]
      st85 == S84(p82)
      S87(p86) == [p86 EXCEPT !.s_mode = (IF (IrLocal(p86.l_i0_r_0) = 0) THEN [tag |-> "Idle", of |-> <<>>] ELSE (IF (IrLocal(p86.l_i0_r_0) = 1) THEN [tag |-> "Busy", of |-> <<>>] ELSE [tag |-> "Done", of |-> <<>>]))]
      st88 == S87(st85)
      S90(p89) == [p89 EXCEPT !.l_i0_r_3 = p89.s_jobs]
      st91 == S90(st88)
      S93(p92) == [p92 EXCEPT !.l_i0_r_4 = (IrLocal(p92.l_i0_r_3) <= 2)]
      st94 == S93(st91)
      S102(p95) == (IF IrLocal(p95.l_i0_r_4) THEN LET S97(p96) == [p96 EXCEPT !.l_pc = 2]
      st98 == S97(p95) IN st98 ELSE LET S100(p99) == [p99 EXCEPT !.l_pc = 3]
      st101 == S100(p95) IN st101)
      st103 == S102(st94) IN st103 ELSE LET S114(p104) == (IF (IrLocal(p104.l_pc) = 2) THEN LET S106(p105) == [p105 EXCEPT !.o = "ret", !.ret = None]
      st107 == S106(p104) IN st107 ELSE LET S112(p108) == (IF (IrLocal(p108.l_pc) = 3) THEN LET S110(p109) == IF FALSE THEN p109 ELSE [p109 EXCEPT !.o = "assert", !.line = 25]
      st111 == S110(p108) IN st111 ELSE p108)
      st113 == S112(p104) IN st113)
      st115 == S114(p82) IN st115)
      st117 == S116(p74) IN st117)
      st119 == S118(w) IN st119 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While73([r EXCEPT !.o = "go"], n + 1, a_to)
  ELSE r
Run_reset(a_to) == LET st0 == [s_mode |-> v_mode, s_jobs |-> v_jobs, l_pc |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_0 |-> Undef, l_i0_r_3 |-> Undef, l_i0_r_4 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S70(p69) == [p69 EXCEPT !.l_pc = 0]
      st71 == S70(st0)
      S120(p72) == While73(p72, 0, a_to)
      st121 == S120(st71) IN st121
RECURSIVE While126(_, _)
While126(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(8) ELSE
  LET r == LET S264(p127) == (IF (IrLocal(p127.l_pc) = 0) THEN LET S129(p128) == [p128 EXCEPT !.l_pc = 1]
      st130 == S129(p127) IN st130 ELSE LET S262(p131) == (IF (IrLocal(p131.l_pc) = 1) THEN LET S134(p132) == [p132 EXCEPT !.l_i0_r_0 = (LET c133 == p132.s_mode IN IF c133.tag = "Idle" THEN 0 ELSE IF c133.tag = "Busy" THEN 1 ELSE IF c133.tag = "Done" THEN 2 ELSE IrFail("no arm matches the value"))]
      st135 == S134(p131)
      S137(p136) == [p136 EXCEPT !.l_i0_slot_1_0 = IrLocal(p136.l_i0_r_0)]
      st138 == S137(st135)
      S140(p139) == [p139 EXCEPT !.l_i0_r_14 = IrLocal(p139.l_i0_slot_1_0)]
      st141 == S140(st138)
      S161(p142) == (IF (IrLocal(p142.l_i0_r_14) = 0) THEN LET S144(p143) == [p143 EXCEPT !.l_pc = 10]
      st145 == S144(p142) IN st145 ELSE LET S159(p146) == (IF (IrLocal(p146.l_i0_r_14) = 1) THEN LET S148(p147) == [p147 EXCEPT !.l_pc = 11]
      st149 == S148(p146) IN st149 ELSE LET S157(p150) == (IF (IrLocal(p150.l_i0_r_14) = 2) THEN LET S152(p151) == [p151 EXCEPT !.l_pc = 12]
      st153 == S152(p150) IN st153 ELSE LET S155(p154) == [p154 EXCEPT !.l_pc = 2]
      st156 == S155(p150) IN st156)
      st158 == S157(p146) IN st158)
      st160 == S159(p142) IN st160)
      st162 == S161(st141) IN st162 ELSE LET S260(p163) == (IF (IrLocal(p163.l_pc) = 2) THEN p163 ELSE LET S258(p164) == (IF (IrLocal(p164.l_pc) = 3) THEN LET S166(p165) == [p165 EXCEPT !.s_mode = (IF (1 = 0) THEN [tag |-> "Idle", of |-> <<>>] ELSE (IF (1 = 1) THEN [tag |-> "Busy", of |-> <<>>] ELSE [tag |-> "Done", of |-> <<>>]))]
      st167 == S166(p164)
      S169(p168) == [p168 EXCEPT !.l_i0_r_4 = p168.s_jobs]
      st170 == S169(st167)
      S172(p171) == [p171 EXCEPT !.l_i0_r_5 = (IrLocal(p171.l_i0_r_4) < 2)]
      st173 == S172(st170)
      S181(p174) == (IF IrLocal(p174.l_i0_r_5) THEN LET S176(p175) == [p175 EXCEPT !.l_pc = 5]
      st177 == S176(p174) IN st177 ELSE LET S179(p178) == [p178 EXCEPT !.l_pc = 6]
      st180 == S179(p174) IN st180)
      st182 == S181(st173) IN st182 ELSE LET S256(p183) == (IF (IrLocal(p183.l_pc) = 4) THEN LET S185(p184) == [p184 EXCEPT !.l_pc = 7]
      st186 == S185(p183) IN st186 ELSE LET S254(p187) == (IF (IrLocal(p187.l_pc) = 5) THEN LET S189(p188) == [p188 EXCEPT !.l_i0_r_7 = p188.s_jobs]
      st190 == S189(p187)
      S192(p191) == [p191 EXCEPT !.l_i0_r_8 = (IrLocal(p191.l_i0_r_7) + 1)]
      st193 == S192(st190)
      S195(p194) == [p194 EXCEPT !.s_jobs = IrLocal(p194.l_i0_r_8)]
      st196 == S195(st193)
      S198(p197) == [p197 EXCEPT !.l_pc = 7]
      st199 == S198(st196) IN st199 ELSE LET S252(p200) == (IF (IrLocal(p200.l_pc) = 6) THEN LET S202(p201) == [p201 EXCEPT !.l_pc = 4]
      st203 == S202(p200) IN st203 ELSE LET S250(p204) == (IF (IrLocal(p204.l_pc) = 7) THEN LET S206(p205) == [p205 EXCEPT !.l_pc = 13]
      st207 == S206(p204) IN st207 ELSE LET S248(p208) == (IF (IrLocal(p208.l_pc) = 8) THEN LET S210(p209) == [p209 EXCEPT !.l_pc = 13]
      st211 == S210(p208) IN st211 ELSE LET S246(p212) == (IF (IrLocal(p212.l_pc) = 9) THEN LET S214(p213) == [p213 EXCEPT !.l_pc = 13]
      st215 == S214(p212) IN st215 ELSE LET S244(p216) == (IF (IrLocal(p216.l_pc) = 10) THEN LET S218(p217) == [p217 EXCEPT !.l_pc = 3]
      st219 == S218(p216) IN st219 ELSE LET S242(p220) == (IF (IrLocal(p220.l_pc) = 11) THEN LET S222(p221) == [p221 EXCEPT !.l_pc = 8]
      st223 == S222(p220) IN st223 ELSE LET S240(p224) == (IF (IrLocal(p224.l_pc) = 12) THEN LET S226(p225) == [p225 EXCEPT !.l_pc = 9]
      st227 == S226(p224) IN st227 ELSE LET S238(p228) == (IF (IrLocal(p228.l_pc) = 13) THEN LET S230(p229) == [p229 EXCEPT !.o = "ret", !.ret = None]
      st231 == S230(p228) IN st231 ELSE LET S236(p232) == (IF (IrLocal(p232.l_pc) = 14) THEN LET S234(p233) == IF FALSE THEN p233 ELSE [p233 EXCEPT !.o = "assert", !.line = 8]
      st235 == S234(p232) IN st235 ELSE p232)
      st237 == S236(p228) IN st237)
      st239 == S238(p224) IN st239)
      st241 == S240(p220) IN st241)
      st243 == S242(p216) IN st243)
      st245 == S244(p212) IN st245)
      st247 == S246(p208) IN st247)
      st249 == S248(p204) IN st249)
      st251 == S250(p200) IN st251)
      st253 == S252(p187) IN st253)
      st255 == S254(p183) IN st255)
      st257 == S256(p164) IN st257)
      st259 == S258(p163) IN st259)
      st261 == S260(p131) IN st261)
      st263 == S262(p127) IN st263)
      st265 == S264(w) IN st265 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While126([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_start == LET st0 == [s_mode |-> v_mode, s_jobs |-> v_jobs, l_pc |-> Undef, l_i0_r_0 |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_14 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_7 |-> Undef, l_i0_r_8 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S123(p122) == [p122 EXCEPT !.l_pc = 0]
      st124 == S123(st0)
      S266(p125) == While126(p125, 0)
      st267 == S266(st124) IN st267
A_finish ==
  /\ LET r == Run_finish IN
     /\ Assert(r.o # "assert", "tanny|assertion|finish|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_mode' = r.s_mode
     /\ v_jobs' = v_jobs
Step_finish == A_finish
D_reset_to == {[tag |-> "Idle", of |-> <<>>], [tag |-> "Busy", of |-> <<>>], [tag |-> "Done", of |-> <<>>]}
A_reset(a_to) ==
  /\ LET r == Run_reset(a_to) IN
     /\ Assert(r.o # "assert", "tanny|assertion|reset|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_mode' = r.s_mode
     /\ v_jobs' = v_jobs
Step_reset == \E a_to \in D_reset_to : A_reset(a_to)
A_start ==
  /\ LET r == Run_start IN
     /\ Assert(r.o # "assert", "tanny|assertion|start|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_mode' = r.s_mode
     /\ v_jobs' = r.s_jobs
Step_start == A_start
Init == ((v_mode = [tag |-> "Idle", of |-> <<>>]) /\ (v_jobs = 0))
Next == \/ Step_finish
        \/ Step_reset
        \/ Step_start
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

