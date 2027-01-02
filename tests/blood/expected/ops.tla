\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_acc, v_flag, v_rounds
vars == <<v_acc, v_flag, v_rounds>>
Cur == [s_acc |-> v_acc, s_flag |-> v_flag, s_rounds |-> v_rounds]
RECURSIVE While5(_, _, _, _)
While5(w_, n, a_d, a_on) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(13) ELSE
  LET r == LET S688(p6) == (IF (IrLocal(p6.l_pc) = 0) THEN LET S8(p7) == [p7 EXCEPT !.l_i0_slot_1_0 = a_d]
      st9 == S8(p6)
      S11(p10) == [p10 EXCEPT !.l_i0_arg_2_z8 = (IF a_on THEN 1 ELSE 0)]
      st12 == S11(st9)
      S14(p13) == [p13 EXCEPT !.l_i0_slot_2_0 = IrLocal(p13.l_i0_arg_2_z8)]
      st15 == S14(st12)
      S17(p16) == [p16 EXCEPT !.l_pc = 1]
      st18 == S17(st15) IN st18 ELSE LET S686(p19) == (IF (IrLocal(p19.l_pc) = 1) THEN LET S21(p20) == [p20 EXCEPT !.l_i0_r_1 = p20.s_acc]
      st22 == S21(p19)
      S24(p23) == [p23 EXCEPT !.l_i0_r_2 = IrDivFloor(IrLocal(p23.l_i0_r_1), 2)]
      st25 == S24(st22)
      S27(p26) == [p26 EXCEPT !.l_i0_r_4 = p26.s_acc]
      st28 == S27(st25)
      S30(p29) == [p29 EXCEPT !.l_i0_r_5 = IrModFloor(IrLocal(p29.l_i0_r_4), 2)]
      st31 == S30(st28)
      S33(p32) == [p32 EXCEPT !.l_i0_r_6 = (IrLocal(p32.l_i0_r_2) + IrLocal(p32.l_i0_r_5))]
      st34 == S33(st31)
      S36(p35) == [p35 EXCEPT !.l_i0_slot_3_0 = IrLocal(p35.l_i0_r_6)]
      st37 == S36(st34)
      S39(p38) == [p38 EXCEPT !.l_i0_r_7 = IrLocal(p38.l_i0_slot_3_0)]
      st40 == S39(st37)
      S42(p41) == [p41 EXCEPT !.l_i0_r_8 = IrLocal(p41.l_i0_slot_1_0)]
      st43 == S42(st40)
      S45(p44) == [p44 EXCEPT !.l_i0_ovp_4_v = (IF (IrLocal(p44.l_i0_r_7) > (255 - IrLocal(p44.l_i0_r_8))) THEN 0 ELSE (IrLocal(p44.l_i0_r_7) + IrLocal(p44.l_i0_r_8)))]
      st46 == S45(st43)
      S48(p47) == [p47 EXCEPT !.l_i0_ovp_4_f = (IrLocal(p47.l_i0_r_7) > (255 - IrLocal(p47.l_i0_r_8)))]
      st49 == S48(st46)
      S51(p50) == [p50 EXCEPT !.l_i0_ovb_4 = IrLocal(p50.l_i0_ovp_4_f)]
      st52 == S51(st49)
      S60(p53) == (IF IrLocal(p53.l_i0_ovb_4) THEN LET S55(p54) == [p54 EXCEPT !.l_pc = 2]
      st56 == S55(p53) IN st56 ELSE LET S58(p57) == [p57 EXCEPT !.l_pc = 3]
      st59 == S58(p53) IN st59)
      st61 == S60(st52) IN st61 ELSE LET S684(p62) == (IF (IrLocal(p62.l_pc) = 2) THEN LET S64(p63) == IrFail("integer overflow")
      st65 == S64(p62) IN st65 ELSE LET S682(p66) == (IF (IrLocal(p66.l_pc) = 3) THEN LET S68(p67) == [p67 EXCEPT !.l_i0_r_10 = IrLocal(p67.l_i0_ovp_4_v)]
      st69 == S68(p66)
      S71(p70) == [p70 EXCEPT !.l_pc = 40]
      st72 == S71(st69) IN st72 ELSE LET S680(p73) == (IF (IrLocal(p73.l_pc) = 4) THEN LET S75(p74) == [p74 EXCEPT !.l_i0_bz8_6 = 1]
      st76 == S75(p73)
      S78(p77) == [p77 EXCEPT !.l_i0_slot_10_0 = IrLocal(p77.l_i0_bz8_6)]
      st79 == S78(st76)
      S81(p80) == [p80 EXCEPT !.l_pc = 21]
      st82 == S81(st79) IN st82 ELSE LET S678(p83) == (IF (IrLocal(p83.l_pc) = 5) THEN LET S85(p84) == [p84 EXCEPT !.l_i0_bz8_7 = 0]
      st86 == S85(p83)
      S88(p87) == [p87 EXCEPT !.l_i0_slot_8_0 = IrLocal(p87.l_i0_bz8_7)]
      st89 == S88(st86)
      S91(p90) == [p90 EXCEPT !.l_pc = 10]
      st92 == S91(st89) IN st92 ELSE LET S676(p93) == (IF (IrLocal(p93.l_pc) = 6) THEN LET S95(p94) == [p94 EXCEPT !.l_i0_r_15 = p94.s_acc]
      st96 == S95(p93)
      S98(p97) == [p97 EXCEPT !.l_i0_r_16 = (IrLocal(p97.l_i0_r_15) > 1)]
      st99 == S98(st96)
      S107(p100) == (IF IrLocal(p100.l_i0_r_16) THEN LET S102(p101) == [p101 EXCEPT !.l_pc = 8]
      st103 == S102(p100) IN st103 ELSE LET S105(p104) == [p104 EXCEPT !.l_pc = 9]
      st106 == S105(p100) IN st106)
      st108 == S107(st99) IN st108 ELSE LET S674(p109) == (IF (IrLocal(p109.l_pc) = 7) THEN LET S111(p110) == [p110 EXCEPT !.l_pc = 5]
      st112 == S111(p109) IN st112 ELSE LET S672(p113) == (IF (IrLocal(p113.l_pc) = 8) THEN LET S115(p114) == [p114 EXCEPT !.l_i0_bz8_9 = 1]
      st116 == S115(p113)
      S118(p117) == [p117 EXCEPT !.l_i0_slot_8_0 = IrLocal(p117.l_i0_bz8_9)]
      st119 == S118(st116)
      S121(p120) == [p120 EXCEPT !.l_pc = 10]
      st122 == S121(st119) IN st122 ELSE LET S670(p123) == (IF (IrLocal(p123.l_pc) = 9) THEN LET S125(p124) == [p124 EXCEPT !.l_pc = 5]
      st126 == S125(p123) IN st126 ELSE LET S668(p127) == (IF (IrLocal(p127.l_pc) = 10) THEN LET S129(p128) == [p128 EXCEPT !.l_i0_r_19_b8 = IrLocal(p128.l_i0_slot_8_0)]
      st130 == S129(p127)
      S132(p131) == [p131 EXCEPT !.l_i0_r_19 = (IrLocal(p131.l_i0_r_19_b8) # 0)]
      st133 == S132(st130)
      S141(p134) == (IF IrLocal(p134.l_i0_r_19) THEN LET S136(p135) == [p135 EXCEPT !.l_pc = 11]
      st137 == S136(p134) IN st137 ELSE LET S139(p138) == [p138 EXCEPT !.l_pc = 12]
      st140 == S139(p134) IN st140)
      st142 == S141(st133) IN st142 ELSE LET S666(p143) == (IF (IrLocal(p143.l_pc) = 11) THEN LET S145(p144) == [p144 EXCEPT !.l_pc = 4]
      st146 == S145(p143) IN st146 ELSE LET S664(p147) == (IF (IrLocal(p147.l_pc) = 12) THEN LET S149(p148) == [p148 EXCEPT !.l_i0_r_20_b8 = IrLocal(p148.l_i0_slot_2_0)]
      st150 == S149(p147)
      S152(p151) == [p151 EXCEPT !.l_i0_r_20 = (IrLocal(p151.l_i0_r_20_b8) # 0)]
      st153 == S152(st150)
      S155(p154) == [p154 EXCEPT !.l_i0_r_21 = (IrLocal(p154.l_i0_r_20) # TRUE)]
      st156 == S155(st153)
      S164(p157) == (IF IrLocal(p157.l_i0_r_21) THEN LET S159(p158) == [p158 EXCEPT !.l_pc = 14]
      st160 == S159(p157) IN st160 ELSE LET S162(p161) == [p161 EXCEPT !.l_pc = 15]
      st163 == S162(p157) IN st163)
      st165 == S164(st156) IN st165 ELSE LET S662(p166) == (IF (IrLocal(p166.l_pc) = 13) THEN LET S168(p167) == [p167 EXCEPT !.l_i0_bz8_10 = 0]
      st169 == S168(p166)
      S171(p170) == [p170 EXCEPT !.l_i0_slot_9_0 = IrLocal(p170.l_i0_bz8_10)]
      st172 == S171(st169)
      S174(p173) == [p173 EXCEPT !.l_pc = 18]
      st175 == S174(st172) IN st175 ELSE LET S660(p176) == (IF (IrLocal(p176.l_pc) = 14) THEN LET S178(p177) == [p177 EXCEPT !.l_i0_r_23 = p177.s_acc]
      st179 == S178(p176)
      S181(p180) == [p180 EXCEPT !.l_i0_r_24 = (IrLocal(p180.l_i0_r_23) = 0)]
      st182 == S181(st179)
      S190(p183) == (IF IrLocal(p183.l_i0_r_24) THEN LET S185(p184) == [p184 EXCEPT !.l_pc = 16]
      st186 == S185(p183) IN st186 ELSE LET S188(p187) == [p187 EXCEPT !.l_pc = 17]
      st189 == S188(p183) IN st189)
      st191 == S190(st182) IN st191 ELSE LET S658(p192) == (IF (IrLocal(p192.l_pc) = 15) THEN LET S194(p193) == [p193 EXCEPT !.l_pc = 13]
      st195 == S194(p192) IN st195 ELSE LET S656(p196) == (IF (IrLocal(p196.l_pc) = 16) THEN LET S198(p197) == [p197 EXCEPT !.l_i0_bz8_12 = 1]
      st199 == S198(p196)
      S201(p200) == [p200 EXCEPT !.l_i0_slot_9_0 = IrLocal(p200.l_i0_bz8_12)]
      st202 == S201(st199)
      S204(p203) == [p203 EXCEPT !.l_pc = 18]
      st205 == S204(st202) IN st205 ELSE LET S654(p206) == (IF (IrLocal(p206.l_pc) = 17) THEN LET S208(p207) == [p207 EXCEPT !.l_pc = 13]
      st209 == S208(p206) IN st209 ELSE LET S652(p210) == (IF (IrLocal(p210.l_pc) = 18) THEN LET S212(p211) == [p211 EXCEPT !.l_i0_r_27_b8 = IrLocal(p211.l_i0_slot_9_0)]
      st213 == S212(p210)
      S215(p214) == [p214 EXCEPT !.l_i0_r_27 = (IrLocal(p214.l_i0_r_27_b8) # 0)]
      st216 == S215(st213)
      S224(p217) == (IF IrLocal(p217.l_i0_r_27) THEN LET S219(p218) == [p218 EXCEPT !.l_pc = 19]
      st220 == S219(p217) IN st220 ELSE LET S222(p221) == [p221 EXCEPT !.l_pc = 20]
      st223 == S222(p217) IN st223)
      st225 == S224(st216) IN st225 ELSE LET S650(p226) == (IF (IrLocal(p226.l_pc) = 19) THEN LET S228(p227) == [p227 EXCEPT !.l_pc = 4]
      st229 == S228(p226) IN st229 ELSE LET S648(p230) == (IF (IrLocal(p230.l_pc) = 20) THEN LET S232(p231) == [p231 EXCEPT !.l_i0_bz8_13 = 0]
      st233 == S232(p230)
      S235(p234) == [p234 EXCEPT !.l_i0_slot_10_0 = IrLocal(p234.l_i0_bz8_13)]
      st236 == S235(st233)
      S238(p237) == [p237 EXCEPT !.l_pc = 21]
      st239 == S238(st236) IN st239 ELSE LET S646(p240) == (IF (IrLocal(p240.l_pc) = 21) THEN LET S242(p241) == [p241 EXCEPT !.l_i0_r_30_b8 = IrLocal(p241.l_i0_slot_10_0)]
      st243 == S242(p240)
      S245(p244) == [p244 EXCEPT !.l_i0_r_30 = (IrLocal(p244.l_i0_r_30_b8) # 0)]
      st246 == S245(st243)
      S248(p247) == [p247 EXCEPT !.l_i0_bz8_15 = (IF IrLocal(p247.l_i0_r_30) THEN 1 ELSE 0)]
      st249 == S248(st246)
      S251(p250) == [p250 EXCEPT !.s_flag = (IrLocal(p250.l_i0_bz8_15) # 0)]
      st252 == S251(st249)
      S254(p253) == [p253 EXCEPT !.l_i0_slot_4_0 = 0]
      st255 == S254(st252)
      S257(p256) == [p256 EXCEPT !.l_pc = 22]
      st258 == S257(st255) IN st258 ELSE LET S644(p259) == (IF (IrLocal(p259.l_pc) = 22) THEN LET S261(p260) == [p260 EXCEPT !.l_i0_r_33 = IrLocal(p260.l_i0_slot_4_0)]
      st262 == S261(p259)
      S264(p263) == [p263 EXCEPT !.l_i0_r_34 = IrLocal(p263.l_i0_slot_1_0)]
      st265 == S264(st262)
      S267(p266) == [p266 EXCEPT !.l_i0_r_36 = (IrLocal(p266.l_i0_r_33) < IrLocal(p266.l_i0_r_34))]
      st268 == S267(st265)
      S276(p269) == (IF IrLocal(p269.l_i0_r_36) THEN LET S271(p270) == [p270 EXCEPT !.l_pc = 24]
      st272 == S271(p269) IN st272 ELSE LET S274(p273) == [p273 EXCEPT !.l_pc = 27]
      st275 == S274(p269) IN st275)
      st277 == S276(st268) IN st277 ELSE LET S642(p278) == (IF (IrLocal(p278.l_pc) = 23) THEN LET S280(p279) == [p279 EXCEPT !.l_pc = 28]
      st281 == S280(p278) IN st281 ELSE LET S640(p282) == (IF (IrLocal(p282.l_pc) = 24) THEN LET S284(p283) == [p283 EXCEPT !.l_i0_r_38 = IrLocal(p283.l_i0_slot_4_0)]
      st285 == S284(p282)
      S287(p286) == [p286 EXCEPT !.l_i0_r_39 = (IrLocal(p286.l_i0_r_38) + 1)]
      st288 == S287(st285)
      S290(p289) == [p289 EXCEPT !.l_i0_slot_4_0 = IrLocal(p289.l_i0_r_39)]
      st291 == S290(st288)
      S293(p292) == [p292 EXCEPT !.l_i0_r_42 = p292.s_rounds]
      st294 == S293(st291)
      S296(p295) == [p295 EXCEPT !.l_i0_ovp_17_v = (IF (IrLocal(p295.l_i0_r_42) > (255 - 1)) THEN 0 ELSE (IrLocal(p295.l_i0_r_42) + 1))]
      st297 == S296(st294)
      S299(p298) == [p298 EXCEPT !.l_i0_ovp_17_f = (IrLocal(p298.l_i0_r_42) > (255 - 1))]
      st300 == S299(st297)
      S302(p301) == [p301 EXCEPT !.l_i0_ovb_17 = IrLocal(p301.l_i0_ovp_17_f)]
      st303 == S302(st300)
      S311(p304) == (IF IrLocal(p304.l_i0_ovb_17) THEN LET S306(p305) == [p305 EXCEPT !.l_pc = 25]
      st307 == S306(p304) IN st307 ELSE LET S309(p308) == [p308 EXCEPT !.l_pc = 26]
      st310 == S309(p304) IN st310)
      st312 == S311(st303) IN st312 ELSE LET S638(p313) == (IF (IrLocal(p313.l_pc) = 25) THEN LET S315(p314) == IrFail("integer overflow")
      st316 == S315(p313) IN st316 ELSE LET S636(p317) == (IF (IrLocal(p317.l_pc) = 26) THEN LET S319(p318) == [p318 EXCEPT !.l_i0_r_43 = IrLocal(p318.l_i0_ovp_17_v)]
      st320 == S319(p317)
      S322(p321) == [p321 EXCEPT !.l_pc = 47]
      st323 == S322(st320) IN st323 ELSE LET S634(p324) == (IF (IrLocal(p324.l_pc) = 27) THEN LET S326(p325) == [p325 EXCEPT !.l_pc = 23]
      st327 == S326(p324) IN st327 ELSE LET S632(p328) == (IF (IrLocal(p328.l_pc) = 28) THEN LET S330(p329) == [p329 EXCEPT !.l_i0_slot_5_0 = 0]
      st331 == S330(p328)
      S333(p332) == [p332 EXCEPT !.l_i0_slot_6_0 = 0]
      st334 == S333(st331)
      S336(p335) == [p335 EXCEPT !.l_pc = 29]
      st337 == S336(st334) IN st337 ELSE LET S630(p338) == (IF (IrLocal(p338.l_pc) = 29) THEN LET S340(p339) == [p339 EXCEPT !.l_i0_r_51 = IrLocal(p339.l_i0_slot_5_0)]
      st341 == S340(p338)
      S343(p342) == [p342 EXCEPT !.l_i0_r_52 = (IrLocal(p342.l_i0_r_51) >= 3)]
      st344 == S343(st341)
      S352(p345) == (IF IrLocal(p345.l_i0_r_52) THEN LET S347(p346) == [p346 EXCEPT !.l_pc = 31]
      st348 == S347(p345) IN st348 ELSE LET S350(p349) == [p349 EXCEPT !.l_pc = 32]
      st351 == S350(p345) IN st351)
      st353 == S352(st344) IN st353 ELSE LET S628(p354) == (IF (IrLocal(p354.l_pc) = 30) THEN LET S356(p355) == [p355 EXCEPT !.l_pc = 33]
      st357 == S356(p354) IN st357 ELSE LET S626(p358) == (IF (IrLocal(p358.l_pc) = 31) THEN LET S360(p359) == [p359 EXCEPT !.l_i0_r_53 = IrLocal(p359.l_i0_slot_6_0)]
      st361 == S360(p358)
      S363(p362) == [p362 EXCEPT !.l_i0_slot_13_0 = IrLocal(p362.l_i0_r_53)]
      st364 == S363(st361)
      S366(p365) == [p365 EXCEPT !.l_pc = 34]
      st367 == S366(st364) IN st367 ELSE LET S624(p368) == (IF (IrLocal(p368.l_pc) = 32) THEN LET S370(p369) == [p369 EXCEPT !.l_pc = 30]
      st371 == S370(p368) IN st371 ELSE LET S622(p372) == (IF (IrLocal(p372.l_pc) = 33) THEN LET S374(p373) == [p373 EXCEPT !.l_i0_r_57 = IrLocal(p373.l_i0_slot_5_0)]
      st375 == S374(p372)
      S377(p376) == [p376 EXCEPT !.l_i0_r_58 = (IrLocal(p376.l_i0_r_57) + 1)]
      st378 == S377(st375)
      S380(p379) == [p379 EXCEPT !.l_i0_r_59 = IrLocal(p379.l_i0_slot_6_0)]
      st381 == S380(st378)
      S383(p382) == [p382 EXCEPT !.l_i0_r_60 = IrLocal(p382.l_i0_slot_5_0)]
      st384 == S383(st381)
      S386(p385) == [p385 EXCEPT !.l_i0_r_61 = (IrLocal(p385.l_i0_r_59) + IrLocal(p385.l_i0_r_60))]
      st387 == S386(st384)
      S389(p388) == [p388 EXCEPT !.l_i0_slot_5_0 = IrLocal(p388.l_i0_r_58)]
      st390 == S389(st387)
      S392(p391) == [p391 EXCEPT !.l_i0_slot_6_0 = IrLocal(p391.l_i0_r_61)]
      st393 == S392(st390)
      S395(p394) == [p394 EXCEPT !.l_pc = 29]
      st396 == S395(st393) IN st396 ELSE LET S620(p397) == (IF (IrLocal(p397.l_pc) = 34) THEN LET S399(p398) == [p398 EXCEPT !.l_i0_r_62 = IrLocal(p398.l_i0_slot_13_0)]
      st400 == S399(p397)
      S402(p401) == [p401 EXCEPT !.l_i0_slot_7_0 = IrLocal(p401.l_i0_r_62)]
      st403 == S402(st400)
      S405(p404) == [p404 EXCEPT !.l_i0_r_64 = IrLocal(p404.l_i0_slot_7_0)]
      st406 == S405(st403)
      S408(p407) == [p407 EXCEPT !.l_i0_r_65 = (IrLocal(p407.l_i0_r_64) = 3)]
      st409 == S408(st406)
      S417(p410) == (IF IrLocal(p410.l_i0_r_65) THEN LET S412(p411) == [p411 EXCEPT !.l_pc = 35]
      st413 == S412(p410) IN st413 ELSE LET S415(p414) == [p414 EXCEPT !.l_pc = 37]
      st416 == S415(p410) IN st416)
      st418 == S417(st409) IN st418 ELSE LET S618(p419) == (IF (IrLocal(p419.l_pc) = 35) THEN LET S421(p420) == [p420 EXCEPT !.l_i0_r_68 = p420.s_rounds]
      st422 == S421(p419)
      S424(p423) == [p423 EXCEPT !.l_i0_r_69 = (IrLocal(p423.l_i0_r_68) <= 9)]
      st425 == S424(st422)
      S433(p426) == (IF IrLocal(p426.l_i0_r_69) THEN LET S428(p427) == [p427 EXCEPT !.l_pc = 36]
      st429 == S428(p426) IN st429 ELSE LET S431(p430) == [p430 EXCEPT !.l_pc = 38]
      st432 == S431(p426) IN st432)
      st434 == S433(st425) IN st434 ELSE LET S616(p435) == (IF (IrLocal(p435.l_pc) = 36) THEN LET S437(p436) == [p436 EXCEPT !.l_i0_r_71 = p436.s_acc]
      st438 == S437(p435)
      S440(p439) == [p439 EXCEPT !.o = "ret", !.ret = IrLocal(p439.l_i0_r_71)]
      st441 == S440(st438) IN st441 ELSE LET S614(p442) == (IF (IrLocal(p442.l_pc) = 37) THEN LET S444(p443) == IF FALSE THEN p443 ELSE [p443 EXCEPT !.o = "assert", !.line = 26]
      st445 == S444(p442) IN st445 ELSE LET S612(p446) == (IF (IrLocal(p446.l_pc) = 38) THEN LET S448(p447) == IF FALSE THEN p447 ELSE [p447 EXCEPT !.o = "assert", !.line = 26]
      st449 == S448(p446) IN st449 ELSE LET S610(p450) == (IF (IrLocal(p450.l_pc) = 39) THEN LET S452(p451) == [p451 EXCEPT !.s_acc = IrLocal(p451.l_i0_r_11)]
      st453 == S452(p450)
      S455(p454) == [p454 EXCEPT !.l_i0_r_13_b8 = IrLocal(p454.l_i0_slot_2_0)]
      st456 == S455(st453)
      S458(p457) == [p457 EXCEPT !.l_i0_r_13 = (IrLocal(p457.l_i0_r_13_b8) # 0)]
      st459 == S458(st456)
      S467(p460) == (IF IrLocal(p460.l_i0_r_13) THEN LET S462(p461) == [p461 EXCEPT !.l_pc = 6]
      st463 == S462(p460) IN st463 ELSE LET S465(p464) == [p464 EXCEPT !.l_pc = 14]
      st466 == S465(p460) IN st466)
      st468 == S467(st459) IN st468 ELSE LET S608(p469) == (IF (IrLocal(p469.l_pc) = 40) THEN LET S471(p470) == [p470 EXCEPT !.l_i1_slot_0_0 = IrLocal(p470.l_i0_r_10)]
      st472 == S471(p469)
      S474(p473) == [p473 EXCEPT !.l_pc = 41]
      st475 == S474(st472) IN st475 ELSE LET S606(p476) == (IF (IrLocal(p476.l_pc) = 41) THEN LET S478(p477) == [p477 EXCEPT !.l_i1_r_1 = IrLocal(p477.l_i1_slot_0_0)]
      st479 == S478(p476)
      S481(p480) == [p480 EXCEPT !.l_i1_r_2 = (IrLocal(p480.l_i1_r_1) > 9)]
      st482 == S481(st479)
      S490(p483) == (IF IrLocal(p483.l_i1_r_2) THEN LET S485(p484) == [p484 EXCEPT !.l_pc = 43]
      st486 == S485(p483) IN st486 ELSE LET S488(p487) == [p487 EXCEPT !.l_pc = 44]
      st489 == S488(p483) IN st489)
      st491 == S490(st482) IN st491 ELSE LET S604(p492) == (IF (IrLocal(p492.l_pc) = 42) THEN LET S494(p493) == [p493 EXCEPT !.l_i1_r_5 = IrLocal(p493.l_i1_slot_0_0)]
      st495 == S494(p492)
      S497(p496) == [p496 EXCEPT !.l_i1_slot_1_0 = IrLocal(p496.l_i1_r_5)]
      st498 == S497(st495)
      S500(p499) == [p499 EXCEPT !.l_pc = 45]
      st501 == S500(st498) IN st501 ELSE LET S602(p502) == (IF (IrLocal(p502.l_pc) = 43) THEN LET S504(p503) == [p503 EXCEPT !.l_i1_slot_1_0 = 9]
      st505 == S504(p502)
      S507(p506) == [p506 EXCEPT !.l_pc = 45]
      st508 == S507(st505) IN st508 ELSE LET S600(p509) == (IF (IrLocal(p509.l_pc) = 44) THEN LET S511(p510) == [p510 EXCEPT !.l_pc = 42]
      st512 == S511(p509) IN st512 ELSE LET S598(p513) == (IF (IrLocal(p513.l_pc) = 45) THEN LET S515(p514) == [p514 EXCEPT !.l_i1_r_4 = IrLocal(p514.l_i1_slot_1_0)]
      st516 == S515(p513)
      S518(p517) == [p517 EXCEPT !.l_i0_r_11 = IrLocal(p517.l_i1_r_4)]
      st519 == S518(st516)
      S521(p520) == [p520 EXCEPT !.l_pc = 39]
      st522 == S521(st519) IN st522 ELSE LET S596(p523) == (IF (IrLocal(p523.l_pc) = 46) THEN LET S525(p524) == [p524 EXCEPT !.s_rounds = IrLocal(p524.l_i0_r_44)]
      st526 == S525(p523)
      S528(p527) == [p527 EXCEPT !.l_pc = 22]
      st529 == S528(st526) IN st529 ELSE LET S594(p530) == (IF (IrLocal(p530.l_pc) = 47) THEN LET S532(p531) == [p531 EXCEPT !.l_i2_slot_0_0 = IrLocal(p531.l_i0_r_43)]
      st533 == S532(p530)
      S535(p534) == [p534 EXCEPT !.l_pc = 48]
      st536 == S535(st533) IN st536 ELSE LET S592(p537) == (IF (IrLocal(p537.l_pc) = 48) THEN LET S539(p538) == [p538 EXCEPT !.l_i2_r_1 = IrLocal(p538.l_i2_slot_0_0)]
      st540 == S539(p537)
      S542(p541) == [p541 EXCEPT !.l_i2_r_2 = (IrLocal(p541.l_i2_r_1) > 9)]
      st543 == S542(st540)
      S551(p544) == (IF IrLocal(p544.l_i2_r_2) THEN LET S546(p545) == [p545 EXCEPT !.l_pc = 50]
      st547 == S546(p544) IN st547 ELSE LET S549(p548) == [p548 EXCEPT !.l_pc = 51]
      st550 == S549(p544) IN st550)
      st552 == S551(st543) IN st552 ELSE LET S590(p553) == (IF (IrLocal(p553.l_pc) = 49) THEN LET S555(p554) == [p554 EXCEPT !.l_i2_r_5 = IrLocal(p554.l_i2_slot_0_0)]
      st556 == S555(p553)
      S558(p557) == [p557 EXCEPT !.l_i2_slot_1_0 = IrLocal(p557.l_i2_r_5)]
      st559 == S558(st556)
      S561(p560) == [p560 EXCEPT !.l_pc = 52]
      st562 == S561(st559) IN st562 ELSE LET S588(p563) == (IF (IrLocal(p563.l_pc) = 50) THEN LET S565(p564) == [p564 EXCEPT !.l_i2_slot_1_0 = 9]
      st566 == S565(p563)
      S568(p567) == [p567 EXCEPT !.l_pc = 52]
      st569 == S568(st566) IN st569 ELSE LET S586(p570) == (IF (IrLocal(p570.l_pc) = 51) THEN LET S572(p571) == [p571 EXCEPT !.l_pc = 49]
      st573 == S572(p570) IN st573 ELSE LET S584(p574) == (IF (IrLocal(p574.l_pc) = 52) THEN LET S576(p575) == [p575 EXCEPT !.l_i2_r_4 = IrLocal(p575.l_i2_slot_1_0)]
      st577 == S576(p574)
      S579(p578) == [p578 EXCEPT !.l_i0_r_44 = IrLocal(p578.l_i2_r_4)]
      st580 == S579(st577)
      S582(p581) == [p581 EXCEPT !.l_pc = 46]
      st583 == S582(st580) IN st583 ELSE p574)
      st585 == S584(p570) IN st585)
      st587 == S586(p563) IN st587)
      st589 == S588(p553) IN st589)
      st591 == S590(p537) IN st591)
      st593 == S592(p530) IN st593)
      st595 == S594(p523) IN st595)
      st597 == S596(p513) IN st597)
      st599 == S598(p509) IN st599)
      st601 == S600(p502) IN st601)
      st603 == S602(p492) IN st603)
      st605 == S604(p476) IN st605)
      st607 == S606(p469) IN st607)
      st609 == S608(p450) IN st609)
      st611 == S610(p446) IN st611)
      st613 == S612(p442) IN st613)
      st615 == S614(p435) IN st615)
      st617 == S616(p419) IN st617)
      st619 == S618(p397) IN st619)
      st621 == S620(p372) IN st621)
      st623 == S622(p368) IN st623)
      st625 == S624(p358) IN st625)
      st627 == S626(p354) IN st627)
      st629 == S628(p338) IN st629)
      st631 == S630(p328) IN st631)
      st633 == S632(p324) IN st633)
      st635 == S634(p317) IN st635)
      st637 == S636(p313) IN st637)
      st639 == S638(p282) IN st639)
      st641 == S640(p278) IN st641)
      st643 == S642(p259) IN st643)
      st645 == S644(p240) IN st645)
      st647 == S646(p230) IN st647)
      st649 == S648(p226) IN st649)
      st651 == S650(p210) IN st651)
      st653 == S652(p206) IN st653)
      st655 == S654(p196) IN st655)
      st657 == S656(p192) IN st657)
      st659 == S658(p176) IN st659)
      st661 == S660(p166) IN st661)
      st663 == S662(p147) IN st663)
      st665 == S664(p143) IN st665)
      st667 == S666(p127) IN st667)
      st669 == S668(p123) IN st669)
      st671 == S670(p113) IN st671)
      st673 == S672(p109) IN st673)
      st675 == S674(p93) IN st675)
      st677 == S676(p83) IN st677)
      st679 == S678(p73) IN st679)
      st681 == S680(p66) IN st681)
      st683 == S682(p62) IN st683)
      st685 == S684(p19) IN st685)
      st687 == S686(p6) IN st687)
      st689 == S688(w) IN st689 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While5([r EXCEPT !.o = "go"], n + 1, a_d, a_on)
  ELSE r
Run_mix(a_d, a_on) == LET st0 == [s_acc |-> v_acc, s_flag |-> v_flag, s_rounds |-> v_rounds, l_pc |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_arg_2_z8 |-> Undef, l_i0_slot_2_0 |-> Undef, l_i0_r_1 |-> Undef, l_i0_r_2 |-> Undef, l_i0_r_4 |-> Undef, l_i0_r_5 |-> Undef, l_i0_r_6 |-> Undef, l_i0_slot_3_0 |-> Undef, l_i0_r_7 |-> Undef, l_i0_r_8 |-> Undef, l_i0_ovp_4_v |-> Undef, l_i0_ovp_4_f |-> Undef, l_i0_ovb_4 |-> Undef, l_i0_r_10 |-> Undef, l_i0_bz8_6 |-> Undef, l_i0_slot_10_0 |-> Undef, l_i0_bz8_7 |-> Undef, l_i0_slot_8_0 |-> Undef, l_i0_r_15 |-> Undef, l_i0_r_16 |-> Undef, l_i0_bz8_9 |-> Undef, l_i0_r_19_b8 |-> Undef, l_i0_r_19 |-> Undef, l_i0_r_20_b8 |-> Undef, l_i0_r_20 |-> Undef, l_i0_r_21 |-> Undef, l_i0_bz8_10 |-> Undef, l_i0_slot_9_0 |-> Undef, l_i0_r_23 |-> Undef, l_i0_r_24 |-> Undef, l_i0_bz8_12 |-> Undef, l_i0_r_27_b8 |-> Undef, l_i0_r_27 |-> Undef, l_i0_bz8_13 |-> Undef, l_i0_r_30_b8 |-> Undef, l_i0_r_30 |-> Undef, l_i0_bz8_15 |-> Undef, l_i0_slot_4_0 |-> Undef, l_i0_r_33 |-> Undef, l_i0_r_34 |-> Undef, l_i0_r_36 |-> Undef, l_i0_r_38 |-> Undef, l_i0_r_39 |-> Undef, l_i0_r_42 |-> Undef, l_i0_ovp_17_v |-> Undef, l_i0_ovp_17_f |-> Undef, l_i0_ovb_17 |-> Undef, l_i0_r_43 |-> Undef, l_i0_slot_5_0 |-> Undef, l_i0_slot_6_0 |-> Undef, l_i0_r_51 |-> Undef, l_i0_r_52 |-> Undef, l_i0_r_53 |-> Undef, l_i0_slot_13_0 |-> Undef, l_i0_r_57 |-> Undef, l_i0_r_58 |-> Undef, l_i0_r_59 |-> Undef, l_i0_r_60 |-> Undef, l_i0_r_61 |-> Undef, l_i0_r_62 |-> Undef, l_i0_slot_7_0 |-> Undef, l_i0_r_64 |-> Undef, l_i0_r_65 |-> Undef, l_i0_r_68 |-> Undef, l_i0_r_69 |-> Undef, l_i0_r_71 |-> Undef, l_i0_r_13_b8 |-> Undef, l_i0_r_13 |-> Undef, l_i1_slot_0_0 |-> Undef, l_i1_r_1 |-> Undef, l_i1_r_2 |-> Undef, l_i1_r_5 |-> Undef, l_i1_slot_1_0 |-> Undef, l_i1_r_4 |-> Undef, l_i0_r_11 |-> Undef, l_i2_slot_0_0 |-> Undef, l_i2_r_1 |-> Undef, l_i2_r_2 |-> Undef, l_i2_r_5 |-> Undef, l_i2_slot_1_0 |-> Undef, l_i2_r_4 |-> Undef, l_i0_r_44 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.l_pc = 0]
      st3 == S2(st0)
      S690(p4) == While5(p4, 0, a_d, a_on)
      st691 == S690(st3) IN st691
RECURSIVE While696(_, _, _)
While696(w_, n, a_by) == LET w == w_ IN
  IF w.o # "go" \/ ~(TRUE) THEN w ELSE
  IF n = Turns THEN IrLoop(31) ELSE
  LET r == LET S743(p697) == (IF (IrLocal(p697.l_pc) = 0) THEN LET S699(p698) == [p698 EXCEPT !.l_i0_slot_1_0 = a_by]
      st700 == S699(p697)
      S702(p701) == [p701 EXCEPT !.l_pc = 1]
      st703 == S702(st700) IN st703 ELSE LET S741(p704) == (IF (IrLocal(p704.l_pc) = 1) THEN LET S706(p705) == [p705 EXCEPT !.l_i0_r_0 = p705.s_acc]
      st707 == S706(p704)
      S709(p708) == [p708 EXCEPT !.l_i0_r_1 = IrLocal(p708.l_i0_slot_1_0)]
      st710 == S709(st707)
      S712(p711) == [p711 EXCEPT !.l_i0_dz_1 = (IrLocal(p711.l_i0_r_1) = 0)]
      st713 == S712(st710)
      S721(p714) == (IF IrLocal(p714.l_i0_dz_1) THEN LET S716(p715) == [p715 EXCEPT !.l_pc = 2]
      st717 == S716(p714) IN st717 ELSE LET S719(p718) == [p718 EXCEPT !.l_pc = 3]
      st720 == S719(p714) IN st720)
      st722 == S721(st713) IN st722 ELSE LET S739(p723) == (IF (IrLocal(p723.l_pc) = 2) THEN LET S725(p724) == IrFail("division by zero")
      st726 == S725(p723) IN st726 ELSE LET S737(p727) == (IF (IrLocal(p727.l_pc) = 3) THEN LET S729(p728) == [p728 EXCEPT !.l_i0_r_3 = IrDivFloor(IrLocal(p728.l_i0_r_0), IrLocal(p728.l_i0_r_1))]
      st730 == S729(p727)
      S732(p731) == [p731 EXCEPT !.s_acc = IrLocal(p731.l_i0_r_3)]
      st733 == S732(st730)
      S735(p734) == [p734 EXCEPT !.o = "ret", !.ret = None]
      st736 == S735(st733) IN st736 ELSE p727)
      st738 == S737(p723) IN st738)
      st740 == S739(p704) IN st740)
      st742 == S741(p697) IN st742)
      st744 == S743(w) IN st744 IN
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN While696([r EXCEPT !.o = "go"], n + 1, a_by)
  ELSE r
Run_split(a_by) == LET st0 == [s_acc |-> v_acc, s_flag |-> v_flag, s_rounds |-> v_rounds, l_pc |-> Undef, l_i0_slot_1_0 |-> Undef, l_i0_r_0 |-> Undef, l_i0_r_1 |-> Undef, l_i0_dz_1 |-> Undef, l_i0_r_3 |-> Undef, o |-> "go", ret |-> None, line |-> 0] IN LET S693(p692) == [p692 EXCEPT !.l_pc = 0]
      st694 == S693(st0)
      S745(p695) == While696(p695, 0, a_by)
      st746 == S745(st694) IN st746
D_mix_d == {0, 1, 2, 3}
D_mix_on == {FALSE, TRUE}
A_mix(a_d, a_on) ==
  /\ LET r == Run_mix(a_d, a_on) IN
     /\ Assert(r.o # "assert", "tanny|assertion|mix|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_acc' = r.s_acc
     /\ v_flag' = r.s_flag
     /\ v_rounds' = r.s_rounds
Step_mix == \E a_d \in D_mix_d : \E a_on \in D_mix_on : A_mix(a_d, a_on)
D_split_by == {1, 2, 3}
A_split(a_by) ==
  /\ LET r == Run_split(a_by) IN
     /\ Assert(r.o # "assert", "tanny|assertion|split|" \o ToString(r.line))
     /\ r.o # "raise"
     /\ v_acc' = r.s_acc
     /\ v_flag' = v_flag
     /\ v_rounds' = v_rounds
Step_split == \E a_by \in D_split_by : A_split(a_by)
Init == (v_flag \in BOOLEAN /\ (((v_acc = 0) /\ (v_flag = FALSE)) /\ (v_rounds = 0)))
Next == \/ Step_mix
        \/ Step_split
Fair == TRUE
Spec == Init /\ [][Next]_vars /\ Fair
====

\* Main.cfg
SPECIFICATION Spec
CONSTANTS
  Undef = Undef
  None = None

