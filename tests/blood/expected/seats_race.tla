\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_free, v_booked, v_t1_i0_r_15, v_t1_i0_r_2, v_t1_i0_r_21, v_t1_i0_r_23, v_t1_i0_r_4, v_t1_i0_r_5, v_t1_i0_r_7, v_t1_i0_r_8, v_t1_i0_slot_1_0, v_t1_i0_slot_2_0, v_t1_pc, v_t2_i0_r_15, v_t2_i0_r_2, v_t2_i0_r_21, v_t2_i0_r_23, v_t2_i0_r_4, v_t2_i0_r_5, v_t2_i0_r_7, v_t2_i0_r_8, v_t2_i0_slot_1_0, v_t2_i0_slot_2_0, v_t2_pc
vars == <<v_free, v_booked, v_t1_i0_r_15, v_t1_i0_r_2, v_t1_i0_r_21, v_t1_i0_r_23, v_t1_i0_r_4, v_t1_i0_r_5, v_t1_i0_r_7, v_t1_i0_r_8, v_t1_i0_slot_1_0, v_t1_i0_slot_2_0, v_t1_pc, v_t2_i0_r_15, v_t2_i0_r_2, v_t2_i0_r_21, v_t2_i0_r_23, v_t2_i0_r_4, v_t2_i0_r_5, v_t2_i0_r_7, v_t2_i0_r_8, v_t2_i0_slot_1_0, v_t2_i0_slot_2_0, v_t2_pc>>
Cur == [s_free |-> v_free, s_booked |-> v_booked, s_t1_i0_r_15 |-> v_t1_i0_r_15, s_t1_i0_r_2 |-> v_t1_i0_r_2, s_t1_i0_r_21 |-> v_t1_i0_r_21, s_t1_i0_r_23 |-> v_t1_i0_r_23, s_t1_i0_r_4 |-> v_t1_i0_r_4, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_7 |-> v_t1_i0_r_7, s_t1_i0_r_8 |-> v_t1_i0_r_8, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_15 |-> v_t2_i0_r_15, s_t2_i0_r_2 |-> v_t2_i0_r_2, s_t2_i0_r_21 |-> v_t2_i0_r_21, s_t2_i0_r_23 |-> v_t2_i0_r_23, s_t2_i0_r_4 |-> v_t2_i0_r_4, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_7 |-> v_t2_i0_r_7, s_t2_i0_r_8 |-> v_t2_i0_r_8, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc]
Run_start_reserve_1 == LET st0 == [s_free |-> v_free, s_booked |-> v_booked, s_t1_i0_r_15 |-> v_t1_i0_r_15, s_t1_i0_r_2 |-> v_t1_i0_r_2, s_t1_i0_r_21 |-> v_t1_i0_r_21, s_t1_i0_r_23 |-> v_t1_i0_r_23, s_t1_i0_r_4 |-> v_t1_i0_r_4, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_7 |-> v_t1_i0_r_7, s_t1_i0_r_8 |-> v_t1_i0_r_8, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_15 |-> v_t2_i0_r_15, s_t2_i0_r_2 |-> v_t2_i0_r_2, s_t2_i0_r_21 |-> v_t2_i0_r_21, s_t2_i0_r_23 |-> v_t2_i0_r_23, s_t2_i0_r_4 |-> v_t2_i0_r_4, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_7 |-> v_t2_i0_r_7, s_t2_i0_r_8 |-> v_t2_i0_r_8, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.s_t1_pc = 1]
      st3 == S2(st0) IN st3
RECURSIVE While5(_, _)
While5(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(1) ELSE
  LET r == LET S178(p6) == (IF (p6.s_t1_pc = 0) THEN p6 ELSE LET S176(p7) == (IF (p7.s_t1_pc = 1) THEN LET S9(p8) == [p8 EXCEPT !.s_t1_pc = 2]
      st10 == S9(p7) IN st10 ELSE LET S174(p11) == (IF (p11.s_t1_pc = 2) THEN LET S13(p12) == [p12 EXCEPT !.s_t1_i0_r_2 = p12.s_free]
      st14 == S13(p11)
      S16(p15) == [p15 EXCEPT !.s_t1_pc = 9]
      st17 == S16(st14)
      S19(p18) == [p18 EXCEPT !.o = "ret", !.ret = None]
      st20 == S19(st17) IN st20 ELSE LET S172(p21) == (IF (p21.s_t1_pc = 3) THEN LET S23(p22) == [p22 EXCEPT !.s_t1_pc = 6]
      st24 == S23(p21) IN st24 ELSE LET S170(p25) == (IF (p25.s_t1_pc = 4) THEN LET S27(p26) == [p26 EXCEPT !.s_t1_i0_r_7 = p26.s_t1_i0_slot_1_0]
      st28 == S27(p25)
      S30(p29) == [p29 EXCEPT !.s_t1_i0_r_8 = (p29.s_t1_i0_r_7 - 1)]
      st31 == S30(st28)
      S33(p32) == [p32 EXCEPT !.s_free = p32.s_t1_i0_r_8]
      st34 == S33(st31)
      S36(p35) == [p35 EXCEPT !.s_t1_pc = 10]
      st37 == S36(st34)
      S39(p38) == [p38 EXCEPT !.o = "ret", !.ret = None]
      st40 == S39(st37) IN st40 ELSE LET S168(p41) == (IF (p41.s_t1_pc = 5) THEN LET S43(p42) == [p42 EXCEPT !.s_t1_pc = 3]
      st44 == S43(p41) IN st44 ELSE LET S166(p45) == (IF (p45.s_t1_pc = 6) THEN LET S47(p46) == [p46 EXCEPT !.s_t1_i0_r_21 = p46.s_booked]
      st48 == S47(p45)
      S50(p49) == [p49 EXCEPT !.s_t1_pc = 12]
      st51 == S50(st48)
      S53(p52) == [p52 EXCEPT !.o = "ret", !.ret = None]
      st54 == S53(st51) IN st54 ELSE LET S164(p55) == (IF (p55.s_t1_pc = 7) THEN LET S57(p56) == [p56 EXCEPT !.s_t1_i0_r_15 = 0]
      st58 == S57(p55)
      S60(p59) == [p59 EXCEPT !.s_t1_i0_r_2 = 0]
      st61 == S60(st58)
      S63(p62) == [p62 EXCEPT !.s_t1_i0_r_21 = 0]
      st64 == S63(st61)
      S66(p65) == [p65 EXCEPT !.s_t1_i0_r_23 = FALSE]
      st67 == S66(st64)
      S69(p68) == [p68 EXCEPT !.s_t1_i0_r_4 = 0]
      st70 == S69(st67)
      S72(p71) == [p71 EXCEPT !.s_t1_i0_r_5 = FALSE]
      st73 == S72(st70)
      S75(p74) == [p74 EXCEPT !.s_t1_i0_r_7 = 0]
      st76 == S75(st73)
      S78(p77) == [p77 EXCEPT !.s_t1_i0_r_8 = 0]
      st79 == S78(st76)
      S81(p80) == [p80 EXCEPT !.s_t1_i0_slot_1_0 = 0]
      st82 == S81(st79)
      S84(p83) == [p83 EXCEPT !.s_t1_i0_slot_2_0 = 0]
      st85 == S84(st82)
      S87(p86) == [p86 EXCEPT !.s_t1_pc = 0]
      st88 == S87(st85)
      S90(p89) == [p89 EXCEPT !.o = "ret", !.ret = None]
      st91 == S90(st88) IN st91 ELSE LET S162(p92) == (IF (p92.s_t1_pc = 8) THEN LET S94(p93) == IF FALSE THEN p93 ELSE [p93 EXCEPT !.o = "assert", !.line = 15]
      st95 == S94(p92) IN st95 ELSE LET S160(p96) == (IF (p96.s_t1_pc = 9) THEN LET S98(p97) == [p97 EXCEPT !.s_t1_i0_slot_1_0 = p97.s_t1_i0_r_2]
      st99 == S98(p96)
      S101(p100) == [p100 EXCEPT !.s_t1_i0_r_4 = p100.s_t1_i0_slot_1_0]
      st102 == S101(st99)
      S104(p103) == [p103 EXCEPT !.s_t1_i0_r_5 = (p103.s_t1_i0_r_4 > 0)]
      st105 == S104(st102)
      S113(p106) == (IF p106.s_t1_i0_r_5 THEN LET S108(p107) == [p107 EXCEPT !.s_t1_pc = 4]
      st109 == S108(p106) IN st109 ELSE LET S111(p110) == [p110 EXCEPT !.s_t1_pc = 5]
      st112 == S111(p106) IN st112)
      st114 == S113(st105) IN st114 ELSE LET S158(p115) == (IF (p115.s_t1_pc = 10) THEN LET S117(p116) == [p116 EXCEPT !.s_t1_i0_r_15 = p116.s_booked]
      st118 == S117(p115)
      S123(p119) == (IF (p119.s_booked > (2147483647 - 1)) THEN LET S121(p120) == IrFail("atomic operation wraps")
      st122 == S121(p119) IN st122 ELSE p119)
      st124 == S123(st118)
      S126(p125) == IF p125.o # "go" THEN p125 ELSE [p125 EXCEPT !.s_booked = (p125.s_booked + 1)]
      st127 == S126(st124)
      S129(p128) == IF p128.o # "go" THEN p128 ELSE [p128 EXCEPT !.s_t1_pc = 11]
      st130 == S129(st127)
      S132(p131) == IF p131.o # "go" THEN p131 ELSE [p131 EXCEPT !.o = "ret", !.ret = None]
      st133 == S132(st130) IN st133 ELSE LET S156(p134) == (IF (p134.s_t1_pc = 11) THEN LET S136(p135) == [p135 EXCEPT !.s_t1_i0_slot_2_0 = p135.s_t1_i0_r_15]
      st137 == S136(p134)
      S139(p138) == [p138 EXCEPT !.s_t1_pc = 6]
      st140 == S139(st137) IN st140 ELSE LET S154(p141) == (IF (p141.s_t1_pc = 12) THEN LET S143(p142) == [p142 EXCEPT !.s_t1_i0_r_23 = (p142.s_t1_i0_r_21 <= 1)]
      st144 == S143(p141)
      S152(p145) == (IF p145.s_t1_i0_r_23 THEN LET S147(p146) == [p146 EXCEPT !.s_t1_pc = 7]
      st148 == S147(p145) IN st148 ELSE LET S150(p149) == [p149 EXCEPT !.s_t1_pc = 8]
      st151 == S150(p145) IN st151)
      st153 == S152(st144) IN st153 ELSE p141)
      st155 == S154(p134) IN st155)
      st157 == S156(p115) IN st157)
      st159 == S158(p96) IN st159)
      st161 == S160(p92) IN st161)
      st163 == S162(p55) IN st163)
      st165 == S164(p45) IN st165)
      st167 == S166(p41) IN st167)
      st169 == S168(p25) IN st169)
      st171 == S170(p21) IN st171)
      st173 == S172(p11) IN st173)
      st175 == S174(p7) IN st175)
      st177 == S176(p6) IN st177)
      st179 == S178(w) IN st179 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_step_1 == LET st0 == [s_free |-> v_free, s_booked |-> v_booked, s_t1_i0_r_15 |-> v_t1_i0_r_15, s_t1_i0_r_2 |-> v_t1_i0_r_2, s_t1_i0_r_21 |-> v_t1_i0_r_21, s_t1_i0_r_23 |-> v_t1_i0_r_23, s_t1_i0_r_4 |-> v_t1_i0_r_4, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_7 |-> v_t1_i0_r_7, s_t1_i0_r_8 |-> v_t1_i0_r_8, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_15 |-> v_t2_i0_r_15, s_t2_i0_r_2 |-> v_t2_i0_r_2, s_t2_i0_r_21 |-> v_t2_i0_r_21, s_t2_i0_r_23 |-> v_t2_i0_r_23, s_t2_i0_r_4 |-> v_t2_i0_r_4, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_7 |-> v_t2_i0_r_7, s_t2_i0_r_8 |-> v_t2_i0_r_8, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S180(p4) == While5(p4, 0)
      st181 == S180(st0) IN st181
Run_start_reserve_2 == LET st0 == [s_free |-> v_free, s_booked |-> v_booked, s_t1_i0_r_15 |-> v_t1_i0_r_15, s_t1_i0_r_2 |-> v_t1_i0_r_2, s_t1_i0_r_21 |-> v_t1_i0_r_21, s_t1_i0_r_23 |-> v_t1_i0_r_23, s_t1_i0_r_4 |-> v_t1_i0_r_4, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_7 |-> v_t1_i0_r_7, s_t1_i0_r_8 |-> v_t1_i0_r_8, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_15 |-> v_t2_i0_r_15, s_t2_i0_r_2 |-> v_t2_i0_r_2, s_t2_i0_r_21 |-> v_t2_i0_r_21, s_t2_i0_r_23 |-> v_t2_i0_r_23, s_t2_i0_r_4 |-> v_t2_i0_r_4, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_7 |-> v_t2_i0_r_7, s_t2_i0_r_8 |-> v_t2_i0_r_8, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S183(p182) == [p182 EXCEPT !.s_t2_pc = 1]
      st184 == S183(st0) IN st184
RECURSIVE While186(_, _)
While186(w_, n) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(1) ELSE
  LET r == LET S359(p187) == (IF (p187.s_t2_pc = 0) THEN p187 ELSE LET S357(p188) == (IF (p188.s_t2_pc = 1) THEN LET S190(p189) == [p189 EXCEPT !.s_t2_pc = 2]
      st191 == S190(p188) IN st191 ELSE LET S355(p192) == (IF (p192.s_t2_pc = 2) THEN LET S194(p193) == [p193 EXCEPT !.s_t2_i0_r_2 = p193.s_free]
      st195 == S194(p192)
      S197(p196) == [p196 EXCEPT !.s_t2_pc = 9]
      st198 == S197(st195)
      S200(p199) == [p199 EXCEPT !.o = "ret", !.ret = None]
      st201 == S200(st198) IN st201 ELSE LET S353(p202) == (IF (p202.s_t2_pc = 3) THEN LET S204(p203) == [p203 EXCEPT !.s_t2_pc = 6]
      st205 == S204(p202) IN st205 ELSE LET S351(p206) == (IF (p206.s_t2_pc = 4) THEN LET S208(p207) == [p207 EXCEPT !.s_t2_i0_r_7 = p207.s_t2_i0_slot_1_0]
      st209 == S208(p206)
      S211(p210) == [p210 EXCEPT !.s_t2_i0_r_8 = (p210.s_t2_i0_r_7 - 1)]
      st212 == S211(st209)
      S214(p213) == [p213 EXCEPT !.s_free = p213.s_t2_i0_r_8]
      st215 == S214(st212)
      S217(p216) == [p216 EXCEPT !.s_t2_pc = 10]
      st218 == S217(st215)
      S220(p219) == [p219 EXCEPT !.o = "ret", !.ret = None]
      st221 == S220(st218) IN st221 ELSE LET S349(p222) == (IF (p222.s_t2_pc = 5) THEN LET S224(p223) == [p223 EXCEPT !.s_t2_pc = 3]
      st225 == S224(p222) IN st225 ELSE LET S347(p226) == (IF (p226.s_t2_pc = 6) THEN LET S228(p227) == [p227 EXCEPT !.s_t2_i0_r_21 = p227.s_booked]
      st229 == S228(p226)
      S231(p230) == [p230 EXCEPT !.s_t2_pc = 12]
      st232 == S231(st229)
      S234(p233) == [p233 EXCEPT !.o = "ret", !.ret = None]
      st235 == S234(st232) IN st235 ELSE LET S345(p236) == (IF (p236.s_t2_pc = 7) THEN LET S238(p237) == [p237 EXCEPT !.s_t2_i0_r_15 = 0]
      st239 == S238(p236)
      S241(p240) == [p240 EXCEPT !.s_t2_i0_r_2 = 0]
      st242 == S241(st239)
      S244(p243) == [p243 EXCEPT !.s_t2_i0_r_21 = 0]
      st245 == S244(st242)
      S247(p246) == [p246 EXCEPT !.s_t2_i0_r_23 = FALSE]
      st248 == S247(st245)
      S250(p249) == [p249 EXCEPT !.s_t2_i0_r_4 = 0]
      st251 == S250(st248)
      S253(p252) == [p252 EXCEPT !.s_t2_i0_r_5 = FALSE]
      st254 == S253(st251)
      S256(p255) == [p255 EXCEPT !.s_t2_i0_r_7 = 0]
      st257 == S256(st254)
      S259(p258) == [p258 EXCEPT !.s_t2_i0_r_8 = 0]
      st260 == S259(st257)
      S262(p261) == [p261 EXCEPT !.s_t2_i0_slot_1_0 = 0]
      st263 == S262(st260)
      S265(p264) == [p264 EXCEPT !.s_t2_i0_slot_2_0 = 0]
      st266 == S265(st263)
      S268(p267) == [p267 EXCEPT !.s_t2_pc = 0]
      st269 == S268(st266)
      S271(p270) == [p270 EXCEPT !.o = "ret", !.ret = None]
      st272 == S271(st269) IN st272 ELSE LET S343(p273) == (IF (p273.s_t2_pc = 8) THEN LET S275(p274) == IF FALSE THEN p274 ELSE [p274 EXCEPT !.o = "assert", !.line = 15]
      st276 == S275(p273) IN st276 ELSE LET S341(p277) == (IF (p277.s_t2_pc = 9) THEN LET S279(p278) == [p278 EXCEPT !.s_t2_i0_slot_1_0 = p278.s_t2_i0_r_2]
      st280 == S279(p277)
      S282(p281) == [p281 EXCEPT !.s_t2_i0_r_4 = p281.s_t2_i0_slot_1_0]
      st283 == S282(st280)
      S285(p284) == [p284 EXCEPT !.s_t2_i0_r_5 = (p284.s_t2_i0_r_4 > 0)]
      st286 == S285(st283)
      S294(p287) == (IF p287.s_t2_i0_r_5 THEN LET S289(p288) == [p288 EXCEPT !.s_t2_pc = 4]
      st290 == S289(p287) IN st290 ELSE LET S292(p291) == [p291 EXCEPT !.s_t2_pc = 5]
      st293 == S292(p287) IN st293)
      st295 == S294(st286) IN st295 ELSE LET S339(p296) == (IF (p296.s_t2_pc = 10) THEN LET S298(p297) == [p297 EXCEPT !.s_t2_i0_r_15 = p297.s_booked]
      st299 == S298(p296)
      S304(p300) == (IF (p300.s_booked > (2147483647 - 1)) THEN LET S302(p301) == IrFail("atomic operation wraps")
      st303 == S302(p300) IN st303 ELSE p300)
      st305 == S304(st299)
      S307(p306) == IF p306.o # "go" THEN p306 ELSE [p306 EXCEPT !.s_booked = (p306.s_booked + 1)]
      st308 == S307(st305)
      S310(p309) == IF p309.o # "go" THEN p309 ELSE [p309 EXCEPT !.s_t2_pc = 11]
      st311 == S310(st308)
      S313(p312) == IF p312.o # "go" THEN p312 ELSE [p312 EXCEPT !.o = "ret", !.ret = None]
      st314 == S313(st311) IN st314 ELSE LET S337(p315) == (IF (p315.s_t2_pc = 11) THEN LET S317(p316) == [p316 EXCEPT !.s_t2_i0_slot_2_0 = p316.s_t2_i0_r_15]
      st318 == S317(p315)
      S320(p319) == [p319 EXCEPT !.s_t2_pc = 6]
      st321 == S320(st318) IN st321 ELSE LET S335(p322) == (IF (p322.s_t2_pc = 12) THEN LET S324(p323) == [p323 EXCEPT !.s_t2_i0_r_23 = (p323.s_t2_i0_r_21 <= 1)]
      st325 == S324(p322)
      S333(p326) == (IF p326.s_t2_i0_r_23 THEN LET S328(p327) == [p327 EXCEPT !.s_t2_pc = 7]
      st329 == S328(p326) IN st329 ELSE LET S331(p330) == [p330 EXCEPT !.s_t2_pc = 8]
      st332 == S331(p326) IN st332)
      st334 == S333(st325) IN st334 ELSE p322)
      st336 == S335(p315) IN st336)
      st338 == S337(p296) IN st338)
      st340 == S339(p277) IN st340)
      st342 == S341(p273) IN st342)
      st344 == S343(p236) IN st344)
      st346 == S345(p226) IN st346)
      st348 == S347(p222) IN st348)
      st350 == S349(p206) IN st350)
      st352 == S351(p202) IN st352)
      st354 == S353(p192) IN st354)
      st356 == S355(p188) IN st356)
      st358 == S357(p187) IN st358)
      st360 == S359(w) IN st360 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While186([r EXCEPT !.o = "go"], n + 1)
  ELSE r
Run_step_2 == LET st0 == [s_free |-> v_free, s_booked |-> v_booked, s_t1_i0_r_15 |-> v_t1_i0_r_15, s_t1_i0_r_2 |-> v_t1_i0_r_2, s_t1_i0_r_21 |-> v_t1_i0_r_21, s_t1_i0_r_23 |-> v_t1_i0_r_23, s_t1_i0_r_4 |-> v_t1_i0_r_4, s_t1_i0_r_5 |-> v_t1_i0_r_5, s_t1_i0_r_7 |-> v_t1_i0_r_7, s_t1_i0_r_8 |-> v_t1_i0_r_8, s_t1_i0_slot_1_0 |-> v_t1_i0_slot_1_0, s_t1_i0_slot_2_0 |-> v_t1_i0_slot_2_0, s_t1_pc |-> v_t1_pc, s_t2_i0_r_15 |-> v_t2_i0_r_15, s_t2_i0_r_2 |-> v_t2_i0_r_2, s_t2_i0_r_21 |-> v_t2_i0_r_21, s_t2_i0_r_23 |-> v_t2_i0_r_23, s_t2_i0_r_4 |-> v_t2_i0_r_4, s_t2_i0_r_5 |-> v_t2_i0_r_5, s_t2_i0_r_7 |-> v_t2_i0_r_7, s_t2_i0_r_8 |-> v_t2_i0_r_8, s_t2_i0_slot_1_0 |-> v_t2_i0_slot_1_0, s_t2_i0_slot_2_0 |-> v_t2_i0_slot_2_0, s_t2_pc |-> v_t2_pc, o |-> "go", ret |-> None, line |-> 0] IN LET S361(p185) == While186(p185, 0)
      st362 == S361(st0) IN st362
A_start_reserve_1 ==
  /\ (IF (v_t1_pc = 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_start_reserve_1 IN
     /\ Assert(r.o # "assert", "tanny|assertion|start_reserve_1|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_free' = v_free
     /\ v_booked' = v_booked
     /\ v_t1_i0_r_15' = v_t1_i0_r_15
     /\ v_t1_i0_r_2' = v_t1_i0_r_2
     /\ v_t1_i0_r_21' = v_t1_i0_r_21
     /\ v_t1_i0_r_23' = v_t1_i0_r_23
     /\ v_t1_i0_r_4' = v_t1_i0_r_4
     /\ v_t1_i0_r_5' = v_t1_i0_r_5
     /\ v_t1_i0_r_7' = v_t1_i0_r_7
     /\ v_t1_i0_r_8' = v_t1_i0_r_8
     /\ v_t1_i0_slot_1_0' = v_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = v_t1_i0_slot_2_0
     /\ v_t1_pc' = r.s_t1_pc
     /\ v_t2_i0_r_15' = v_t2_i0_r_15
     /\ v_t2_i0_r_2' = v_t2_i0_r_2
     /\ v_t2_i0_r_21' = v_t2_i0_r_21
     /\ v_t2_i0_r_23' = v_t2_i0_r_23
     /\ v_t2_i0_r_4' = v_t2_i0_r_4
     /\ v_t2_i0_r_5' = v_t2_i0_r_5
     /\ v_t2_i0_r_7' = v_t2_i0_r_7
     /\ v_t2_i0_r_8' = v_t2_i0_r_8
     /\ v_t2_i0_slot_1_0' = v_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = v_t2_i0_slot_2_0
     /\ v_t2_pc' = v_t2_pc
Step_start_reserve_1 == A_start_reserve_1
A_step_1 ==
  /\ (IF (v_t1_pc # 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_step_1 IN
     /\ Assert(r.o # "assert", "tanny|assertion|step_1|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_free' = r.s_free
     /\ v_booked' = r.s_booked
     /\ v_t1_i0_r_15' = r.s_t1_i0_r_15
     /\ v_t1_i0_r_2' = r.s_t1_i0_r_2
     /\ v_t1_i0_r_21' = r.s_t1_i0_r_21
     /\ v_t1_i0_r_23' = r.s_t1_i0_r_23
     /\ v_t1_i0_r_4' = r.s_t1_i0_r_4
     /\ v_t1_i0_r_5' = r.s_t1_i0_r_5
     /\ v_t1_i0_r_7' = r.s_t1_i0_r_7
     /\ v_t1_i0_r_8' = r.s_t1_i0_r_8
     /\ v_t1_i0_slot_1_0' = r.s_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = r.s_t1_i0_slot_2_0
     /\ v_t1_pc' = r.s_t1_pc
     /\ v_t2_i0_r_15' = v_t2_i0_r_15
     /\ v_t2_i0_r_2' = v_t2_i0_r_2
     /\ v_t2_i0_r_21' = v_t2_i0_r_21
     /\ v_t2_i0_r_23' = v_t2_i0_r_23
     /\ v_t2_i0_r_4' = v_t2_i0_r_4
     /\ v_t2_i0_r_5' = v_t2_i0_r_5
     /\ v_t2_i0_r_7' = v_t2_i0_r_7
     /\ v_t2_i0_r_8' = v_t2_i0_r_8
     /\ v_t2_i0_slot_1_0' = v_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = v_t2_i0_slot_2_0
     /\ v_t2_pc' = v_t2_pc
Step_step_1 == A_step_1
A_start_reserve_2 ==
  /\ (IF (v_t2_pc = 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_start_reserve_2 IN
     /\ Assert(r.o # "assert", "tanny|assertion|start_reserve_2|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_free' = v_free
     /\ v_booked' = v_booked
     /\ v_t1_i0_r_15' = v_t1_i0_r_15
     /\ v_t1_i0_r_2' = v_t1_i0_r_2
     /\ v_t1_i0_r_21' = v_t1_i0_r_21
     /\ v_t1_i0_r_23' = v_t1_i0_r_23
     /\ v_t1_i0_r_4' = v_t1_i0_r_4
     /\ v_t1_i0_r_5' = v_t1_i0_r_5
     /\ v_t1_i0_r_7' = v_t1_i0_r_7
     /\ v_t1_i0_r_8' = v_t1_i0_r_8
     /\ v_t1_i0_slot_1_0' = v_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = v_t1_i0_slot_2_0
     /\ v_t1_pc' = v_t1_pc
     /\ v_t2_i0_r_15' = v_t2_i0_r_15
     /\ v_t2_i0_r_2' = v_t2_i0_r_2
     /\ v_t2_i0_r_21' = v_t2_i0_r_21
     /\ v_t2_i0_r_23' = v_t2_i0_r_23
     /\ v_t2_i0_r_4' = v_t2_i0_r_4
     /\ v_t2_i0_r_5' = v_t2_i0_r_5
     /\ v_t2_i0_r_7' = v_t2_i0_r_7
     /\ v_t2_i0_r_8' = v_t2_i0_r_8
     /\ v_t2_i0_slot_1_0' = v_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = v_t2_i0_slot_2_0
     /\ v_t2_pc' = r.s_t2_pc
Step_start_reserve_2 == A_start_reserve_2
A_step_2 ==
  /\ (IF (v_t2_pc # 0) THEN TRUE ELSE FALSE)
  /\ LET r == Run_step_2 IN
     /\ Assert(r.o # "assert", "tanny|assertion|step_2|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_free' = r.s_free
     /\ v_booked' = r.s_booked
     /\ v_t1_i0_r_15' = v_t1_i0_r_15
     /\ v_t1_i0_r_2' = v_t1_i0_r_2
     /\ v_t1_i0_r_21' = v_t1_i0_r_21
     /\ v_t1_i0_r_23' = v_t1_i0_r_23
     /\ v_t1_i0_r_4' = v_t1_i0_r_4
     /\ v_t1_i0_r_5' = v_t1_i0_r_5
     /\ v_t1_i0_r_7' = v_t1_i0_r_7
     /\ v_t1_i0_r_8' = v_t1_i0_r_8
     /\ v_t1_i0_slot_1_0' = v_t1_i0_slot_1_0
     /\ v_t1_i0_slot_2_0' = v_t1_i0_slot_2_0
     /\ v_t1_pc' = v_t1_pc
     /\ v_t2_i0_r_15' = r.s_t2_i0_r_15
     /\ v_t2_i0_r_2' = r.s_t2_i0_r_2
     /\ v_t2_i0_r_21' = r.s_t2_i0_r_21
     /\ v_t2_i0_r_23' = r.s_t2_i0_r_23
     /\ v_t2_i0_r_4' = r.s_t2_i0_r_4
     /\ v_t2_i0_r_5' = r.s_t2_i0_r_5
     /\ v_t2_i0_r_7' = r.s_t2_i0_r_7
     /\ v_t2_i0_r_8' = r.s_t2_i0_r_8
     /\ v_t2_i0_slot_1_0' = r.s_t2_i0_slot_1_0
     /\ v_t2_i0_slot_2_0' = r.s_t2_i0_slot_2_0
     /\ v_t2_pc' = r.s_t2_pc
Step_step_2 == A_step_2
Init == (v_t1_i0_r_23 \in BOOLEAN /\ v_t1_i0_r_5 \in BOOLEAN /\ v_t2_i0_r_23 \in BOOLEAN /\ v_t2_i0_r_5 \in BOOLEAN /\ ((((((((((((((((((((((((v_free = 1) /\ (v_booked = 0)) /\ (v_t1_i0_r_15 = 0)) /\ (v_t1_i0_r_2 = 0)) /\ (v_t1_i0_r_21 = 0)) /\ (v_t1_i0_r_23 = FALSE)) /\ (v_t1_i0_r_4 = 0)) /\ (v_t1_i0_r_5 = FALSE)) /\ (v_t1_i0_r_7 = 0)) /\ (v_t1_i0_r_8 = 0)) /\ (v_t1_i0_slot_1_0 = 0)) /\ (v_t1_i0_slot_2_0 = 0)) /\ (v_t1_pc = 0)) /\ (v_t2_i0_r_15 = 0)) /\ (v_t2_i0_r_2 = 0)) /\ (v_t2_i0_r_21 = 0)) /\ (v_t2_i0_r_23 = FALSE)) /\ (v_t2_i0_r_4 = 0)) /\ (v_t2_i0_r_5 = FALSE)) /\ (v_t2_i0_r_7 = 0)) /\ (v_t2_i0_r_8 = 0)) /\ (v_t2_i0_slot_1_0 = 0)) /\ (v_t2_i0_slot_2_0 = 0)) /\ (v_t2_pc = 0)))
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

