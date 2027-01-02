\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_taken, v_booked, v_t1_i0_r_10, v_t1_i0_r_16, v_t1_i0_r_18, v_t1_i0_r_3, v_t1_i0_r_5, v_t1_i0_r_6, v_t1_i0_slot_1_0, v_t1_i0_slot_2_0, v_t1_pc, v_t2_i0_r_10, v_t2_i0_r_16, v_t2_i0_r_18, v_t2_i0_r_3, v_t2_i0_r_5, v_t2_i0_r_6, v_t2_i0_slot_1_0, v_t2_i0_slot_2_0, v_t2_pc
vars == <<v_taken, v_booked, v_t1_i0_r_10, v_t1_i0_r_16, v_t1_i0_r_18, v_t1_i0_r_3, v_t1_i0_r_5, v_t1_i0_r_6, v_t1_i0_slot_1_0, v_t1_i0_slot_2_0, v_t1_pc, v_t2_i0_r_10, v_t2_i0_r_16, v_t2_i0_r_18, v_t2_i0_r_3, v_t2_i0_r_5, v_t2_i0_r_6, v_t2_i0_slot_1_0, v_t2_i0_slot_2_0, v_t2_pc>>
Cur == [s_taken |-> v_taken, s_booked |-> v_booked, s_t1_i0_r_10 |-> v_t1_i0_r_10, s_t1_i0_r_16 |-> v_t1_i0_r_16, s_t1_i0_r_18 |-> v_t1_i0_r_18, s_t1_i0_r_3 |-> v_t1_i0_r_3, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_6 |-> v_t1_i0_r_6, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_10 |-> v_t2_i0_r_10, s_t2_i0_r_16 |-> v_t2_i0_r_16, s_t2_i0_r_18 |-> v_t2_i0_r_18, s_t2_i0_r_3 |-> v_t2_i0_r_3, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_6 |-> v_t2_i0_r_6, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc]
Run_start_reserve_1 == LET st0 == [s_taken |-> v_taken, s_booked |-> v_booked, s_t1_i0_r_10 |-> v_t1_i0_r_10, s_t1_i0_r_16 |-> v_t1_i0_r_16, s_t1_i0_r_18 |-> v_t1_i0_r_18, s_t1_i0_r_3 |-> v_t1_i0_r_3, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_6 |-> v_t1_i0_r_6, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_10 |-> v_t2_i0_r_10, s_t2_i0_r_16 |-> v_t2_i0_r_16, s_t2_i0_r_18 |-> v_t2_i0_r_18, s_t2_i0_r_3 |-> v_t2_i0_r_3, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_6 |-> v_t2_i0_r_6, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.s_t1_pc = 1]
      st3 == S2(st0) IN st3
RECURSIVE While5(_, _)
While5(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(1) ELSE
  LET r == LET S163(p6) == (IF (p6.s_t1_pc = 0) THEN p6 ELSE LET S161(p7) == (IF (p7.s_t1_pc = 1) THEN LET S9(p8) == [p8 EXCEPT !.s_t1_pc = 2]
      st10 == S9(p7) IN st10 ELSE LET S159(p11) == (IF (p11.s_t1_pc = 2) THEN LET S13(p12) == [p12 EXCEPT !.s_t1_i0_r_3 = p12.s_taken]
      st14 == S13(p11)
      S19(p15) == (IF FALSE THEN LET S17(p16) == IrFail("atomic operation wraps")
      st18 == S17(p15) IN st18 ELSE p15)
      st20 == S19(st14)
      S22(p21) == IF p21.o # "go" THEN p21 ELSE [p21 EXCEPT !.s_taken = 1]
      st23 == S22(st20)
      S25(p24) == IF p24.o # "go" THEN p24 ELSE [p24 EXCEPT !.s_t1_pc = 9]
      st26 == S25(st23)
      S28(p27) == IF p27.o # "go" THEN p27 ELSE [p27 EXCEPT !.o = "ret", !.ret = None]
      st29 == S28(st26) IN st29 ELSE LET S157(p30) == (IF (p30.s_t1_pc = 3) THEN LET S32(p31) == [p31 EXCEPT !.s_t1_pc = 6]
      st33 == S32(p30) IN st33 ELSE LET S155(p34) == (IF (p34.s_t1_pc = 4) THEN LET S36(p35) == [p35 EXCEPT !.s_t1_i0_r_10 = p35.s_booked]
      st37 == S36(p34)
      S42(p38) == (IF (p38.s_booked > (2147483647 - 1)) THEN LET S40(p39) == IrFail("atomic operation wraps")
      st41 == S40(p38) IN st41 ELSE p38)
      st43 == S42(st37)
      S45(p44) == IF p44.o # "go" THEN p44 ELSE [p44 EXCEPT !.s_booked = (p44.s_booked + 1)]
      st46 == S45(st43)
      S48(p47) == IF p47.o # "go" THEN p47 ELSE [p47 EXCEPT !.s_t1_pc = 10]
      st49 == S48(st46)
      S51(p50) == IF p50.o # "go" THEN p50 ELSE [p50 EXCEPT !.o = "ret", !.ret = None]
      st52 == S51(st49) IN st52 ELSE LET S153(p53) == (IF (p53.s_t1_pc = 5) THEN LET S55(p54) == [p54 EXCEPT !.s_t1_pc = 3]
      st56 == S55(p53) IN st56 ELSE LET S151(p57) == (IF (p57.s_t1_pc = 6) THEN LET S59(p58) == [p58 EXCEPT !.s_t1_i0_r_16 = p58.s_booked]
      st60 == S59(p57)
      S62(p61) == [p61 EXCEPT !.s_t1_pc = 11]
      st63 == S62(st60)
      S65(p64) == [p64 EXCEPT !.o = "ret", !.ret = None]
      st66 == S65(st63) IN st66 ELSE LET S149(p67) == (IF (p67.s_t1_pc = 7) THEN LET S69(p68) == [p68 EXCEPT !.s_t1_i0_r_10 = 0]
      st70 == S69(p67)
      S72(p71) == [p71 EXCEPT !.s_t1_i0_r_16 = 0]
      st73 == S72(st70)
      S75(p74) == [p74 EXCEPT !.s_t1_i0_r_18 = FALSE]
      st76 == S75(st73)
      S78(p77) == [p77 EXCEPT !.s_t1_i0_r_3 = 0]
      st79 == S78(st76)
      S81(p80) == [p80 EXCEPT !.s_t1_i0_r_5 = 0]
      st82 == S81(st79)
      S84(p83) == [p83 EXCEPT !.s_t1_i0_r_6 = FALSE]
      st85 == S84(st82)
      S87(p86) == [p86 EXCEPT !.s_t1_i0_slot_1_0 = 0]
      st88 == S87(st85)
      S90(p89) == [p89 EXCEPT !.s_t1_i0_slot_2_0 = 0]
      st91 == S90(st88)
      S93(p92) == [p92 EXCEPT !.s_t1_pc = 0]
      st94 == S93(st91)
      S96(p95) == [p95 EXCEPT !.o = "ret", !.ret = None]
      st97 == S96(st94) IN st97 ELSE LET S147(p98) == (IF (p98.s_t1_pc = 8) THEN LET S100(p99) == IF FALSE THEN p99 ELSE [p99 EXCEPT !.o = "assert", !.line = 14]
      st101 == S100(p98) IN st101 ELSE LET S145(p102) == (IF (p102.s_t1_pc = 9) THEN LET S104(p103) == [p103 EXCEPT !.s_t1_i0_slot_1_0 = p103.s_t1_i0_r_3]
      st105 == S104(p102)
      S107(p106) == [p106 EXCEPT !.s_t1_i0_r_5 = p106.s_t1_i0_slot_1_0]
      st108 == S107(st105)
      S110(p109) == [p109 EXCEPT !.s_t1_i0_r_6 = (p109.s_t1_i0_r_5 = 0)]
      st111 == S110(st108)
      S119(p112) == (IF p112.s_t1_i0_r_6 THEN LET S114(p113) == [p113 EXCEPT !.s_t1_pc = 4]
      st115 == S114(p112) IN st115 ELSE LET S117(p116) == [p116 EXCEPT !.s_t1_pc = 5]
      st118 == S117(p112) IN st118)
      st120 == S119(st111) IN st120 ELSE LET S143(p121) == (IF (p121.s_t1_pc = 10) THEN LET S123(p122) == [p122 EXCEPT !.s_t1_i0_slot_2_0 = p122.s_t1_i0_r_10]
      st124 == S123(p121)
      S126(p125) == [p125 EXCEPT !.s_t1_pc = 6]
      st127 == S126(st124) IN st127 ELSE LET S141(p128) == (IF (p128.s_t1_pc = 11) THEN LET S130(p129) == [p129 EXCEPT !.s_t1_i0_r_18 = (p129.s_t1_i0_r_16 <= 1)]
      st131 == S130(p128)
      S139(p132) == (IF p132.s_t1_i0_r_18 THEN LET S134(p133) == [p133 EXCEPT !.s_t1_pc = 7]
      st135 == S134(p132) IN st135 ELSE LET S137(p136) == [p136 EXCEPT !.s_t1_pc = 8]
      st138 == S137(p132) IN st138)
      st140 == S139(st131) IN st140 ELSE p128)
      st142 == S141(p121) IN st142)
      st144 == S143(p102) IN st144)
      st146 == S145(p98) IN st146)
      st148 == S147(p67) IN st148)
      st150 == S149(p57) IN st150)
      st152 == S151(p53) IN st152)
      st154 == S153(p34) IN st154)
      st156 == S155(p30) IN st156)
      st158 == S157(p11) IN st158)
      st160 == S159(p7) IN st160)
      st162 == S161(p6) IN st162)
      st164 == S163(w) IN st164 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_step_1 == LET st0 == [s_taken |-> v_taken, s_booked |-> v_booked, s_t1_i0_r_10 |-> v_t1_i0_r_10, s_t1_i0_r_16 |-> v_t1_i0_r_16, s_t1_i0_r_18 |-> v_t1_i0_r_18, s_t1_i0_r_3 |-> v_t1_i0_r_3, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_6 |-> v_t1_i0_r_6, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_10 |-> v_t2_i0_r_10, s_t2_i0_r_16 |-> v_t2_i0_r_16, s_t2_i0_r_18 |-> v_t2_i0_r_18, s_t2_i0_r_3 |-> v_t2_i0_r_3, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_6 |-> v_t2_i0_r_6, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S165(p4) == While5(p4, 0)
      st166 == S165(st0) IN st166
Run_start_reserve_2 == LET st0 == [s_taken |-> v_taken, s_booked |-> v_booked, s_t1_i0_r_10 |-> v_t1_i0_r_10, s_t1_i0_r_16 |-> v_t1_i0_r_16, s_t1_i0_r_18 |-> v_t1_i0_r_18, s_t1_i0_r_3 |-> v_t1_i0_r_3, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_6 |-> v_t1_i0_r_6, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_10 |-> v_t2_i0_r_10, s_t2_i0_r_16 |-> v_t2_i0_r_16, s_t2_i0_r_18 |-> v_t2_i0_r_18, s_t2_i0_r_3 |-> v_t2_i0_r_3, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_6 |-> v_t2_i0_r_6, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S168(p167) == [p167 EXCEPT !.s_t2_pc = 1]
      st169 == S168(st0) IN st169
RECURSIVE While171(_, _)
While171(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(1) ELSE
  LET r == LET S329(p172) == (IF (p172.s_t2_pc = 0) THEN p172 ELSE LET S327(p173) == (IF (p173.s_t2_pc = 1) THEN LET S175(p174) == [p174 EXCEPT !.s_t2_pc = 2]
      st176 == S175(p173) IN st176 ELSE LET S325(p177) == (IF (p177.s_t2_pc = 2) THEN LET S179(p178) == [p178 EXCEPT !.s_t2_i0_r_3 = p178.s_taken]
      st180 == S179(p177)
      S185(p181) == (IF FALSE THEN LET S183(p182) == IrFail("atomic operation wraps")
      st184 == S183(p181) IN st184 ELSE p181)
      st186 == S185(st180)
      S188(p187) == IF p187.o # "go" THEN p187 ELSE [p187 EXCEPT !.s_taken = 1]
      st189 == S188(st186)
      S191(p190) == IF p190.o # "go" THEN p190 ELSE [p190 EXCEPT !.s_t2_pc = 9]
      st192 == S191(st189)
      S194(p193) == IF p193.o # "go" THEN p193 ELSE [p193 EXCEPT !.o = "ret", !.ret = None]
      st195 == S194(st192) IN st195 ELSE LET S323(p196) == (IF (p196.s_t2_pc = 3) THEN LET S198(p197) == [p197 EXCEPT !.s_t2_pc = 6]
      st199 == S198(p196) IN st199 ELSE LET S321(p200) == (IF (p200.s_t2_pc = 4) THEN LET S202(p201) == [p201 EXCEPT !.s_t2_i0_r_10 = p201.s_booked]
      st203 == S202(p200)
      S208(p204) == (IF (p204.s_booked > (2147483647 - 1)) THEN LET S206(p205) == IrFail("atomic operation wraps")
      st207 == S206(p204) IN st207 ELSE p204)
      st209 == S208(st203)
      S211(p210) == IF p210.o # "go" THEN p210 ELSE [p210 EXCEPT !.s_booked = (p210.s_booked + 1)]
      st212 == S211(st209)
      S214(p213) == IF p213.o # "go" THEN p213 ELSE [p213 EXCEPT !.s_t2_pc = 10]
      st215 == S214(st212)
      S217(p216) == IF p216.o # "go" THEN p216 ELSE [p216 EXCEPT !.o = "ret", !.ret = None]
      st218 == S217(st215) IN st218 ELSE LET S319(p219) == (IF (p219.s_t2_pc = 5) THEN LET S221(p220) == [p220 EXCEPT !.s_t2_pc = 3]
      st222 == S221(p219) IN st222 ELSE LET S317(p223) == (IF (p223.s_t2_pc = 6) THEN LET S225(p224) == [p224 EXCEPT !.s_t2_i0_r_16 = p224.s_booked]
      st226 == S225(p223)
      S228(p227) == [p227 EXCEPT !.s_t2_pc = 11]
      st229 == S228(st226)
      S231(p230) == [p230 EXCEPT !.o = "ret", !.ret = None]
      st232 == S231(st229) IN st232 ELSE LET S315(p233) == (IF (p233.s_t2_pc = 7) THEN LET S235(p234) == [p234 EXCEPT !.s_t2_i0_r_10 = 0]
      st236 == S235(p233)
      S238(p237) == [p237 EXCEPT !.s_t2_i0_r_16 = 0]
      st239 == S238(st236)
      S241(p240) == [p240 EXCEPT !.s_t2_i0_r_18 = FALSE]
      st242 == S241(st239)
      S244(p243) == [p243 EXCEPT !.s_t2_i0_r_3 = 0]
      st245 == S244(st242)
      S247(p246) == [p246 EXCEPT !.s_t2_i0_r_5 = 0]
      st248 == S247(st245)
      S250(p249) == [p249 EXCEPT !.s_t2_i0_r_6 = FALSE]
      st251 == S250(st248)
      S253(p252) == [p252 EXCEPT !.s_t2_i0_slot_1_0 = 0]
      st254 == S253(st251)
      S256(p255) == [p255 EXCEPT !.s_t2_i0_slot_2_0 = 0]
      st257 == S256(st254)
      S259(p258) == [p258 EXCEPT !.s_t2_pc = 0]
      st260 == S259(st257)
      S262(p261) == [p261 EXCEPT !.o = "ret", !.ret = None]
      st263 == S262(st260) IN st263 ELSE LET S313(p264) == (IF (p264.s_t2_pc = 8) THEN LET S266(p265) == IF FALSE THEN p265 ELSE [p265 EXCEPT !.o = "assert", !.line = 14]
      st267 == S266(p264) IN st267 ELSE LET S311(p268) == (IF (p268.s_t2_pc = 9) THEN LET S270(p269) == [p269 EXCEPT !.s_t2_i0_slot_1_0 = p269.s_t2_i0_r_3]
      st271 == S270(p268)
      S273(p272) == [p272 EXCEPT !.s_t2_i0_r_5 = p272.s_t2_i0_slot_1_0]
      st274 == S273(st271)
      S276(p275) == [p275 EXCEPT !.s_t2_i0_r_6 = (p275.s_t2_i0_r_5 = 0)]
      st277 == S276(st274)
      S285(p278) == (IF p278.s_t2_i0_r_6 THEN LET S280(p279) == [p279 EXCEPT !.s_t2_pc = 4]
      st281 == S280(p278) IN st281 ELSE LET S283(p282) == [p282 EXCEPT !.s_t2_pc = 5]
      st284 == S283(p278) IN st284)
      st286 == S285(st277) IN st286 ELSE LET S309(p287) == (IF (p287.s_t2_pc = 10) THEN LET S289(p288) == [p288 EXCEPT !.s_t2_i0_slot_2_0 = p288.s_t2_i0_r_10]
      st290 == S289(p287)
      S292(p291) == [p291 EXCEPT !.s_t2_pc = 6]
      st293 == S292(st290) IN st293 ELSE LET S307(p294) == (IF (p294.s_t2_pc = 11) THEN LET S296(p295) == [p295 EXCEPT !.s_t2_i0_r_18 = (p295.s_t2_i0_r_16 <= 1)]
      st297 == S296(p294)
      S305(p298) == (IF p298.s_t2_i0_r_18 THEN LET S300(p299) == [p299 EXCEPT !.s_t2_pc = 7]
      st301 == S300(p298) IN st301 ELSE LET S303(p302) == [p302 EXCEPT !.s_t2_pc = 8]
      st304 == S303(p298) IN st304)
      st306 == S305(st297) IN st306 ELSE p294)
      st308 == S307(p287) IN st308)
      st310 == S309(p268) IN st310)
      st312 == S311(p264) IN st312)
      st314 == S313(p233) IN st314)
      st316 == S315(p223) IN st316)
      st318 == S317(p219) IN st318)
      st320 == S319(p200) IN st320)
      st322 == S321(p196) IN st322)
      st324 == S323(p177) IN st324)
      st326 == S325(p173) IN st326)
      st328 == S327(p172) IN st328)
      st330 == S329(w) IN st330 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While171([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_step_2 == LET st0 == [s_taken |-> v_taken, s_booked |-> v_booked, s_t1_i0_r_10 |-> v_t1_i0_r_10, s_t1_i0_r_16 |-> v_t1_i0_r_16, s_t1_i0_r_18 |-> v_t1_i0_r_18, s_t1_i0_r_3 |-> v_t1_i0_r_3, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_6 |-> v_t1_i0_r_6, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_10 |-> v_t2_i0_r_10, s_t2_i0_r_16 |-> v_t2_i0_r_16, s_t2_i0_r_18 |-> v_t2_i0_r_18, s_t2_i0_r_3 |-> v_t2_i0_r_3, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_6 |-> v_t2_i0_r_6, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S331(p170) == While171(p170, 0)
      st332 == S331(st0) IN st332
A_start_reserve_1 ==
  /\ (IF (v_t1_pc = 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_start_reserve_1 IN
     /\ Assert(r.o # "assert", "tanny|assertion|start_reserve_1|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_taken' = v_taken
     /\ v_booked' = v_booked
     /\ v_t1_i0_r_10' = v_t1_i0_r_10
     /\ v_t1_i0_r_16' = v_t1_i0_r_16
     /\ v_t1_i0_r_18' = v_t1_i0_r_18
     /\ v_t1_i0_r_3' = v_t1_i0_r_3
     /\ v_t1_i0_r_5' = v_t1_i0_r_5
     /\ v_t1_i0_r_6' = v_t1_i0_r_6
     /\ v_t1_i0_slot_1_0' = v_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = v_t1_i0_slot_2_0
     /\ v_t1_pc' = r.s_t1_pc
     /\ v_t2_i0_r_10' = v_t2_i0_r_10
     /\ v_t2_i0_r_16' = v_t2_i0_r_16
     /\ v_t2_i0_r_18' = v_t2_i0_r_18
     /\ v_t2_i0_r_3' = v_t2_i0_r_3
     /\ v_t2_i0_r_5' = v_t2_i0_r_5
     /\ v_t2_i0_r_6' = v_t2_i0_r_6
     /\ v_t2_i0_slot_1_0' = v_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = v_t2_i0_slot_2_0
     /\ v_t2_pc' = v_t2_pc
Step_start_reserve_1 == A_start_reserve_1
A_step_1 ==
  /\ (IF (v_t1_pc # 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_step_1 IN
     /\ Assert(r.o # "assert", "tanny|assertion|step_1|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_taken' = r.s_taken
     /\ v_booked' = r.s_booked
     /\ v_t1_i0_r_10' = r.s_t1_i0_r_10
     /\ v_t1_i0_r_16' = r.s_t1_i0_r_16
     /\ v_t1_i0_r_18' = r.s_t1_i0_r_18
     /\ v_t1_i0_r_3' = r.s_t1_i0_r_3
     /\ v_t1_i0_r_5' = r.s_t1_i0_r_5
     /\ v_t1_i0_r_6' = r.s_t1_i0_r_6
     /\ v_t1_i0_slot_1_0' = r.s_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = r.s_t1_i0_slot_2_0
     /\ v_t1_pc' = r.s_t1_pc
     /\ v_t2_i0_r_10' = v_t2_i0_r_10
     /\ v_t2_i0_r_16' = v_t2_i0_r_16
     /\ v_t2_i0_r_18' = v_t2_i0_r_18
     /\ v_t2_i0_r_3' = v_t2_i0_r_3
     /\ v_t2_i0_r_5' = v_t2_i0_r_5
     /\ v_t2_i0_r_6' = v_t2_i0_r_6
     /\ v_t2_i0_slot_1_0' = v_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = v_t2_i0_slot_2_0
     /\ v_t2_pc' = v_t2_pc
Step_step_1 == A_step_1
A_start_reserve_2 ==
  /\ (IF (v_t2_pc = 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_start_reserve_2 IN
     /\ Assert(r.o # "assert", "tanny|assertion|start_reserve_2|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_taken' = v_taken
     /\ v_booked' = v_booked
     /\ v_t1_i0_r_10' = v_t1_i0_r_10
     /\ v_t1_i0_r_16' = v_t1_i0_r_16
     /\ v_t1_i0_r_18' = v_t1_i0_r_18
     /\ v_t1_i0_r_3' = v_t1_i0_r_3
     /\ v_t1_i0_r_5' = v_t1_i0_r_5
     /\ v_t1_i0_r_6' = v_t1_i0_r_6
     /\ v_t1_i0_slot_1_0' = v_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = v_t1_i0_slot_2_0
     /\ v_t1_pc' = v_t1_pc
     /\ v_t2_i0_r_10' = v_t2_i0_r_10
     /\ v_t2_i0_r_16' = v_t2_i0_r_16
     /\ v_t2_i0_r_18' = v_t2_i0_r_18
     /\ v_t2_i0_r_3' = v_t2_i0_r_3
     /\ v_t2_i0_r_5' = v_t2_i0_r_5
     /\ v_t2_i0_r_6' = v_t2_i0_r_6
     /\ v_t2_i0_slot_1_0' = v_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = v_t2_i0_slot_2_0
     /\ v_t2_pc' = r.s_t2_pc
Step_start_reserve_2 == A_start_reserve_2
A_step_2 ==
  /\ (IF (v_t2_pc # 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_step_2 IN
     /\ Assert(r.o # "assert", "tanny|assertion|step_2|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_taken' = r.s_taken
     /\ v_booked' = r.s_booked
     /\ v_t1_i0_r_10' = v_t1_i0_r_10
     /\ v_t1_i0_r_16' = v_t1_i0_r_16
     /\ v_t1_i0_r_18' = v_t1_i0_r_18
     /\ v_t1_i0_r_3' = v_t1_i0_r_3
     /\ v_t1_i0_r_5' = v_t1_i0_r_5
     /\ v_t1_i0_r_6' = v_t1_i0_r_6
     /\ v_t1_i0_slot_1_0' = v_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = v_t1_i0_slot_2_0
     /\ v_t1_pc' = v_t1_pc
     /\ v_t2_i0_r_10' = r.s_t2_i0_r_10
     /\ v_t2_i0_r_16' = r.s_t2_i0_r_16
     /\ v_t2_i0_r_18' = r.s_t2_i0_r_18
     /\ v_t2_i0_r_3' = r.s_t2_i0_r_3
     /\ v_t2_i0_r_5' = r.s_t2_i0_r_5
     /\ v_t2_i0_r_6' = r.s_t2_i0_r_6
     /\ v_t2_i0_slot_1_0' = r.s_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = r.s_t2_i0_slot_2_0
     /\ v_t2_pc' = r.s_t2_pc
Step_step_2 == A_step_2
Init == (v_t1_i0_r_18 \in BOOLEAN /\ v_t1_i0_r_6 \in BOOLEAN /\ v_t2_i0_r_18 \in BOOLEAN /\ v_t2_i0_r_6 \in BOOLEAN /\ ((((((((((((((((((((v_taken = 0) /\ (v_booked = 0)) /\ (v_t1_i0_r_10 = 0)) /\ (v_t1_i0_r_16 = 0)) /\ (v_t1_i0_r_18 = FALSE)) /\ (v_t1_i0_r_3 = 0)) /\ (v_t1_i0_r_5 = 0)) /\ (v_t1_i0_r_6 = FALSE)) /\ (v_t1_i0_slot_1_0 = 0)) /\ (v_t1_i0_slot_2_0 = 0)) /\ (v_t1_pc = 0)) /\ (v_t2_i0_r_10 = 0)) /\ (v_t2_i0_r_16 = 0)) /\ (v_t2_i0_r_18 = FALSE)) /\ (v_t2_i0_r_3 = 0)) /\ (v_t2_i0_r_5 = 0)) /\ (v_t2_i0_r_6 = FALSE)) /\ (v_t2_i0_slot_1_0 = 0)) /\ (v_t2_i0_slot_2_0 = 0)) /\ (v_t2_pc = 0)))
Next == \/ Step_start_reserve_1
        \/ Step_step_1
        \/ Step_start_reserve_2
        \/ Step_step_2
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

