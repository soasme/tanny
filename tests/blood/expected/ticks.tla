\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_ticks, v_wraps, v_late
vars == <<v_ticks, v_wraps, v_late>>
Cur == [s_ticks |-> v_ticks, s_wraps |-> v_wraps, s_late |-> v_late]
RECURSIVE While5(_, _, _)
While5(w_, n, a_by) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(8) ELSE
  LET r == LET S268(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_i0_slot_1_0 = a_by]
      st9 == S8(p6)
      S11(p10) == [p10 EXCEPT !.l_pc = 1]
      st12 == S11(st9) IN st12 ELSE LET S266(p13) == (IF (IrLocal(p13.l_pc) = 1) THEN LET S15(p14) == [p14 EXCEPT !.l_i0_r_0 = IrLocal(p14.l_i0_slot_1_0)]
      st16 == S15(p13)
      S18(p17) == [p17 EXCEPT !.l_i0_slot_2_0 = IrLocal(p17.l_i0_r_0)]
      st19 == S18(st16)
      S21(p20) == [p20 EXCEPT !.l_i0_slot_3_0 = 0]
      st22 == S21(st19)
      S24(p23) == [p23 EXCEPT !.l_i0_r_3 = IrLocal(p23.l_i0_slot_3_0)]
      st25 == S24(st22)
      S27(p26) == [p26 EXCEPT !.l_i0_slot_4_0 = IrLocal(p26.l_i0_r_3)]
      st28 == S27(st25)
      S30(p29) == [p29 EXCEPT !.l_pc = 2]
      st31 == S30(st28) IN st31 ELSE LET S264(p32) == (IF (IrLocal(p32.l_pc) = 2) THEN LET S34(p33) == [p33 EXCEPT !.l_i0_r_4 = IrLocal(p33.l_i0_slot_4_0)]
      st35 == S34(p32)
      S37(p36) == [p36 EXCEPT !.l_i0_r_5 = IrLocal(p36.l_i0_slot_2_0)]
      st38 == S37(st35)
      S40(p39) == [p39 EXCEPT !.l_i0_r_6 = (IrLocal(p39.l_i0_r_4) < IrLocal(p39.l_i0_r_5))]
      st41 == S40(st38)
      S49(p42) == (IF IrLocal(p42.l_i0_r_6) THEN LET S44(p43) == [p43 EXCEPT !.l_pc = 3]
      st45 == S44(p42) IN st45 ELSE LET S47(p46) == [p46 EXCEPT !.l_pc = 4]
      st48 == S47(p42) IN st48)
      st50 == S49(st41) IN st50 ELSE LET S262(p51) == (IF (IrLocal(p51.l_pc) = 3) THEN LET S53(p52) == [p52 EXCEPT !.l_i0_r_8 = IrLocal(p52.l_i0_slot_4_0)]
      st54 == S53(p51)
      S56(p55) == [p55 EXCEPT !.l_i0_r_9 = (IrLocal(p55.l_i0_r_8) + 1)]
      st57 == S56(st54)
      S59(p58) == [p58 EXCEPT !.l_i0_slot_5_0 = IrLocal(p58.l_i0_r_9)]
      st60 == S59(st57)
      S62(p61) == [p61 EXCEPT !.l_i0_r_11 = IrLocal(p61.l_i0_slot_4_0)]
      st63 == S62(st60)
      S65(p64) == [p64 EXCEPT !.l_i0_slot_6_0 = IrLocal(p64.l_i0_r_11)]
      st66 == S65(st63)
      S68(p67) == [p67 EXCEPT !.l_pc = 6]
      st69 == S68(st66) IN st69 ELSE LET S260(p70) == (IF (IrLocal(p70.l_pc) = 4) THEN LET S72(p71) == [p71 EXCEPT !.l_pc = 17]
      st73 == S72(p70) IN st73 ELSE LET S258(p74) == (IF (IrLocal(p74.l_pc) = 5) THEN LET S76(p75) == [p75 EXCEPT !.l_i0_r_10 = IrLocal(p75.l_i0_slot_5_0)]
      st77 == S76(p74)
      S79(p78) == [p78 EXCEPT !.l_i0_slot_4_0 = IrLocal(p78.l_i0_r_10)]
      st80 == S79(st77)
      S82(p81) == [p81 EXCEPT !.l_pc = 2]
      st83 == S82(st80) IN st83 ELSE LET S256(p84) == (IF (IrLocal(p84.l_pc) = 6) THEN LET S86(p85) == [p85 EXCEPT !.l_i0_r_13 = p85.s_ticks]
      st87 == S86(p84)
      S89(p88) == [p88 EXCEPT !.l_i0_ovp_1_v = (IF (IrLocal(p88.l_i0_r_13) > (255 - 1)) THEN 0 ELSE (IrLocal(p88.l_i0_r_13) + 1))]
      st90 == S89(st87)
      S92(p91) == [p91 EXCEPT !.l_i0_ovp_1_f = (IrLocal(p91.l_i0_r_13) > (255 - 1))]
      st93 == S92(st90)
      S95(p94) == [p94 EXCEPT !.l_i0_ovb_1 = IrLocal(p94.l_i0_ovp_1_f)]
      st96 == S95(st93)
      S104(p97) == (IF IrLocal(p97.l_i0_ovb_1) THEN LET S99(p98) == [p98 EXCEPT !.l_pc = 7]
      st100 == S99(p97) IN st100 ELSE LET S102(p101) == [p101 EXCEPT !.l_pc = 8]
      st103 == S102(p97) IN st103)
      st105 == S104(st96) IN st105 ELSE LET S254(p106) == (IF (IrLocal(p106.l_pc) = 7) THEN LET S108(p107) == IrFail("integer overflow")
      st109 == S108(p106) IN st109 ELSE LET S252(p110) == (IF (IrLocal(p110.l_pc) = 8) THEN LET S112(p111) == [p111 EXCEPT !.l_i0_r_14 = IrLocal(p111.l_i0_ovp_1_v)]
      st113 == S112(p110)
      S115(p114) == [p114 EXCEPT !.s_ticks = IrLocal(p114.l_i0_r_14)]
      st116 == S115(st113)
      S118(p117) == [p117 EXCEPT !.l_i0_r_17 = p117.s_ticks]
      st119 == S118(st116)
      S121(p120) == [p120 EXCEPT !.l_i0_r_18 = (IrLocal(p120.l_i0_r_17) = 4)]
      st122 == S121(st119)
      S130(p123) == (IF IrLocal(p123.l_i0_r_18) THEN LET S125(p124) == [p124 EXCEPT !.l_pc = 10]
      st126 == S125(p123) IN st126 ELSE LET S128(p127) == [p127 EXCEPT !.l_pc = 11]
      st129 == S128(p123) IN st129)
      st131 == S130(st122) IN st131 ELSE LET S250(p132) == (IF (IrLocal(p132.l_pc) = 9) THEN LET S134(p133) == [p133 EXCEPT !.l_pc = 16]
      st135 == S134(p132) IN st135 ELSE LET S248(p136) == (IF (IrLocal(p136.l_pc) = 10) THEN LET S138(p137) == [p137 EXCEPT !.s_ticks = 0]
      st139 == S138(p136)
      S141(p140) == [p140 EXCEPT !.l_i0_r_22 = p140.s_wraps]
      st142 == S141(st139)
      S144(p143) == [p143 EXCEPT !.l_i0_r_23 = (IrLocal(p143.l_i0_r_22) < 3)]
      st145 == S144(st142)
      S153(p146) == (IF IrLocal(p146.l_i0_r_23) THEN LET S148(p147) == [p147 EXCEPT !.l_pc = 13]
      st149 == S148(p146) IN st149 ELSE LET S151(p150) == [p150 EXCEPT !.l_pc = 14]
      st152 == S151(p146) IN st152)
      st154 == S153(st145) IN st154 ELSE LET S246(p155) == (IF (IrLocal(p155.l_pc) = 11) THEN LET S157(p156) == [p156 EXCEPT !.l_pc = 9]
      st158 == S157(p155) IN st158 ELSE LET S244(p159) == (IF (IrLocal(p159.l_pc) = 12) THEN LET S161(p160) == [p160 EXCEPT !.l_pc = 15]
      st162 == S161(p159) IN st162 ELSE LET S242(p163) == (IF (IrLocal(p163.l_pc) = 13) THEN LET S165(p164) == [p164 EXCEPT !.l_i0_r_25 = p164.s_wraps]
      st166 == S165(p163)
      S168(p167) == [p167 EXCEPT !.l_i0_r_26 = (IrLocal(p167.l_i0_r_25) + 1)]
      st169 == S168(st166)
      S171(p170) == [p170 EXCEPT !.s_wraps = IrLocal(p170.l_i0_r_26)]
      st172 == S171(st169)
      S174(p173) == [p173 EXCEPT !.l_pc = 15]
      st175 == S174(st172) IN st175 ELSE LET S240(p176) == (IF (IrLocal(p176.l_pc) = 14) THEN LET S178(p177) == [p177 EXCEPT !.l_pc = 12]
      st179 == S178(p176) IN st179 ELSE LET S238(p180) == (IF (IrLocal(p180.l_pc) = 15) THEN LET S182(p181) == [p181 EXCEPT !.l_pc = 16]
      st183 == S182(p180) IN st183 ELSE LET S236(p184) == (IF (IrLocal(p184.l_pc) = 16) THEN LET S186(p185) == [p185 EXCEPT !.l_pc = 5]
      st187 == S186(p184) IN st187 ELSE LET S234(p188) == (IF (IrLocal(p188.l_pc) = 17) THEN LET S190(p189) == [p189 EXCEPT !.l_i0_r_36 = p189.s_wraps]
      st191 == S190(p188)
      S193(p192) == [p192 EXCEPT !.l_i0_r_37 = (IrLocal(p192.l_i0_r_36) >= 2)]
      st194 == S193(st191)
      S202(p195) == (IF IrLocal(p195.l_i0_r_37) THEN LET S197(p196) == [p196 EXCEPT !.l_pc = 19]
      st198 == S197(p195) IN st198 ELSE LET S200(p199) == [p199 EXCEPT !.l_pc = 20]
      st201 == S200(p195) IN st201)
      st203 == S202(st194) IN st203 ELSE LET S232(p204) == (IF (IrLocal(p204.l_pc) = 18) THEN LET S206(p205) == [p205 EXCEPT !.l_pc = 21]
      st207 == S206(p204) IN st207 ELSE LET S230(p208) == (IF (IrLocal(p208.l_pc) = 19) THEN LET S210(p209) == [p209 EXCEPT !.l_i0_bz8_10 = 1]
      st211 == S210(p208)
      S213(p212) == [p212 EXCEPT !.s_late = (IrLocal(p212.l_i0_bz8_10) # 0)]
      st214 == S213(st211)
      S216(p215) == [p215 EXCEPT !.l_pc = 21]
      st217 == S216(st214) IN st217 ELSE LET S228(p218) == (IF (IrLocal(p218.l_pc) = 20) THEN LET S220(p219) == [p219 EXCEPT !.l_pc = 18]
      st221 == S220(p218) IN st221 ELSE LET S226(p222) == (IF (IrLocal(p222.l_pc) = 21) THEN LET S224(p223) == [p223 EXCEPT !.o = "ret", !.ret = None]
      st225 == S224(p222) IN st225 ELSE p222)
      st227 == S226(p218) IN st227)
      st229 == S228(p208) IN st229)
      st231 == S230(p204) IN st231)
      st233 == S232(p188) IN st233)
      st235 == S234(p184) IN st235)
      st237 == S236(p180) IN st237)
      st239 == S238(p176) IN st239)
      st241 == S240(p163) IN st241)
      st243 == S242(p159) IN st243)
      st245 == S244(p155) IN st245)
      st247 == S246(p136) IN st247)
      st249 == S248(p132) IN st249)
      st251 == S250(p110) IN st251)
      st253 == S252(p106) IN st253)
      st255 == S254(p84) IN st255)
      st257 == S256(p74) IN st257)
      st259 == S258(p70) IN st259)
      st261 == S260(p51) IN st261)
      st263 == S262(p32) IN st263)
      st265 == S264(p13) IN st265)
      st267 == S266(p6) IN st267)
      st269 == S268(w) IN st269 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1, a_by)
  ELSE r
Run_advance(a_by) == LET st0 == [s_ticks |-> v_ticks, s_wraps |-> v_wraps, s_late |-> v_late, l_pc |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_0 |-> Undef, l_i0_slot_2_0 |-> Undef, l_i0_slot_3_0 |-> Undef, l_i0_r_3 |-> Undef, l_i0_slot_4_0 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_6 |-> Undef, l_i0_r_8 |-> Undef, l_i0_r_9 |-> Undef, l_i0_slot_5_0 |-> Undef, l_i0_r_11 |-> Undef, l_i0_slot_6_0 |-> Undef, l_i0_r_10 |-> Undef, l_i0_r_13 |-> Undef, l_i0_ovp_1_v |-> Undef, l_i0_ovp_1_f |-> Undef, l_i0_ovb_1 |-> Undef, l_i0_r_14 |-> Undef, l_i0_r_17 |-> Undef, l_i0_r_18 |-> Undef, l_i0_r_22 |-> Undef, l_i0_r_23 |-> Undef, l_i0_r_25 |-> Undef, l_i0_r_26 |-> Undef, l_i0_r_36 |-> Undef, l_i0_r_37 |-> Undef, l_i0_bz8_10 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S270(p4) == While5(p4, 0, a_by)
      st271 == S270(st3) IN st271
RECURSIVE While276(_, _, _)
While276(w_, n, a_hard) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(19) ELSE
  LET r == LET S350(p277) == (IF (IrLocal(p277.l_pc) = 0) THEN LET S279(p278) == [p278 EXCEPT !.l_i0_arg_1_z8 = (IF a_hard THEN 1 ELSE 0)]
      st280 == S279(p277)
      S282(p281) == [p281 EXCEPT !.l_i0_slot_1_0 = IrLocal(p281.l_i0_arg_1_z8)]
      st283 == S282(st280)
      S285(p284) == [p284 EXCEPT !.l_pc = 1]
      st286 == S285(st283) IN st286 ELSE LET S348(p287) == (IF (IrLocal(p287.l_pc) = 1) THEN LET S289(p288) == [p288 EXCEPT !.l_i0_r_0 = p288.s_wraps]
      st290 == S289(p287)
      S292(p291) == [p291 EXCEPT !.l_i0_slot_2_0 = IrLocal(p291.l_i0_r_0)]
      st293 == S292(st290)
      S295(p294) == [p294 EXCEPT !.s_ticks = 0]
      st296 == S295(st293)
      S298(p297) == [p297 EXCEPT !.l_i0_r_3_b8 = IrLocal(p297.l_i0_slot_1_0)]
      st299 == S298(st296)
      S301(p300) == [p300 EXCEPT !.l_i0_r_3 = (IrLocal(p300.l_i0_r_3_b8) # 0)]
      st302 == S301(st299)
      S310(p303) == (IF IrLocal(p303.l_i0_r_3) THEN LET S305(p304) == [p304 EXCEPT !.l_pc = 3]
      st306 == S305(p303) IN st306 ELSE LET S308(p307) == [p307 EXCEPT !.l_pc = 4]
      st309 == S308(p303) IN st309)
      st311 == S310(st302) IN st311 ELSE LET S346(p312) == (IF (IrLocal(p312.l_pc) = 2) THEN LET S314(p313) == [p313 EXCEPT !.l_pc = 5]
      st315 == S314(p312) IN st315 ELSE LET S344(p316) == (IF (IrLocal(p316.l_pc) = 3) THEN LET S318(p317) == [p317 EXCEPT !.s_wraps = 0]
      st319 == S318(p316)
      S321(p320) == [p320 EXCEPT !.l_i0_bz8_4 = 0]
      st322 == S321(st319)
      S324(p323) == [p323 EXCEPT !.s_late = (IrLocal(p323.l_i0_bz8_4) # 0)]
      st325 == S324(st322)
      S327(p326) == [p326 EXCEPT !.l_pc = 5]
      st328 == S327(st325) IN st328 ELSE LET S342(p329) == (IF (IrLocal(p329.l_pc) = 4) THEN LET S331(p330) == [p330 EXCEPT !.l_pc = 2]
      st332 == S331(p329) IN st332 ELSE LET S340(p333) == (IF (IrLocal(p333.l_pc) = 5) THEN LET S335(p334) == [p334 EXCEPT !.l_i0_r_10 = IrLocal(p334.l_i0_slot_2_0)]
      st336 == S335(p333)
      S338(p337) == [p337 EXCEPT !.o = "ret", !.ret = IrLocal(p337.l_i0_r_10)]
      st339 == S338(st336) IN st339 ELSE p333)
      st341 == S340(p329) IN st341)
      st343 == S342(p316) IN st343)
      st345 == S344(p312) IN st345)
      st347 == S346(p287) IN st347)
      st349 == S348(p277) IN st349)
      st351 == S350(w) IN st351 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While276([r EXCEPT !.o = "go"], n + 1, a_hard)
  ELSE r
Run_reset(a_hard) == LET st0 == [s_ticks |-> v_ticks, s_wraps |-> v_wraps, s_late |-> v_late, l_pc |-> Undef, l_i0_arg_1_z8 |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_0 |-> Undef, l_i0_slot_2_0 |-> Undef, l_i0_r_3_b8 |-> Undef, l_i0_r_3 |-> Undef, l_i0_bz8_4 |-> Undef, l_i0_r_10 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S273(p272) == [p272 EXCEPT !.l_pc = 0]
      st274 == S273(st0)
      S352(p275) == While276(p275, 0, a_hard)
      st353 == S352(st274) IN st353
D_advance_by == {1, 2, 3}
A_advance(a_by) ==
  /\ LET r == Run_advance(a_by) IN
     /\ Assert(r.o # "assert", "tanny|assertion|advance|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_ticks' = r.s_ticks
     /\ v_wraps' = r.s_wraps
     /\ v_late' = r.s_late
Step_advance == \E a_by \in D_advance_by : A_advance(a_by)
D_reset_hard == {FALSE, TRUE}
A_reset(a_hard) ==
  /\ LET r == Run_reset(a_hard) IN
     /\ Assert(r.o # "assert", "tanny|assertion|reset|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_ticks' = r.s_ticks
     /\ v_wraps' = r.s_wraps
     /\ v_late' = r.s_late
Step_reset == \E a_hard \in D_reset_hard : A_reset(a_hard)
Init == (v_late \in BOOLEAN /\ (((v_ticks = 0) /\ (v_wraps = 0)) /\ (v_late = FALSE)))
Next == \/ Step_advance
        \/ Step_reset
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

