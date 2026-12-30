pTruc[1] := ADR(Axis1);
pTruc[2] := ADR(Axis2);
pTruc[3] := ADR(Axis3);
pTruc[4] := ADR(Axis4);
pTruc[5] := ADR(Axis5);
pTruc[6] := ADR(Axis6);
fChuKy := Axis1.fTaskCycle;
rJoint(CLK := stLenh.bJoint);
rLine(CLK := stLenh.bLine);
rArc(CLK := stLenh.bArc);
rCircle(CLK := stLenh.bCircle);
bLenh := rJoint.Q OR rLine.Q OR rArc.Q OR rCircle.Q;
bDung6 := TRUE;
bXong6 := TRUE;
FOR i := 1 TO 6 DO
    IF pTruc[i]^.nAxisState <> SMC_AXIS_STATE.standstill THEN
        bDung6 := FALSE;
        IF pTruc[i]^.nAxisState <> SMC_AXIS_STATE.errorstop AND pTruc[i]^.nAxisState <> SMC_AXIS_STATE.power_off THEN
            bXong6 := FALSE;
        END_IF
    END_IF
    fbThuan.fKhop[i] := pTruc[i]^.fSetPosition;
END_FOR
stTrangThai.bReady := nBuoc = 0 AND bDung6;

IF nBuoc = 0 THEN
    stDuong.fTay[1] := stLenh.fBase;
    stDuong.fTay[2] := stLenh.fShoulder;
    stDuong.fTay[3] := MAX(1, REAL_TO_LREAL(stLenh.fUpperArm));
    stDuong.fTay[4] := stLenh.fElbow;
    stDuong.fTay[5] := MAX(1, REAL_TO_LREAL(stLenh.fForearm));
    stDuong.fTay[6] := stLenh.fTool;
END_IF
fbThuan(fTay := stDuong.fTay);

IF nBuoc = 0 AND (bLenh OR stLenh.bReset) THEN
    stTrangThai.bDone := FALSE;
    stTrangThai.bError := FALSE;
    stTrangThai.nErrorID := 0;
END_IF

(* Tính đường chạy từ vị trí đang đứng *)
IF nBuoc = 0 AND bLenh AND NOT stLenh.bStop THEN
    nLoi := 0;
    IF NOT stTrangThai.bReady THEN
        nLoi := 65004;
    ELSE
        fTocDo := MAX(0.1, REAL_TO_LREAL(stLenh.fVelocity));
        fGiaToc := MAX(1, REAL_TO_LREAL(stLenh.fAcceleration));
        fTocDoKhop := MAX(0.1, REAL_TO_LREAL(stLenh.fJointVelocity));
        fGiaTocKhop := MAX(1, REAL_TO_LREAL(stLenh.fJointAcceleration));
        stDuong.bKhop := rJoint.Q;
        stDuong.bCung := NOT rJoint.Q AND NOT rLine.Q;
        bVong := stDuong.bCung AND rCircle.Q;
        stDuong.fKhopCuoi[1] := stLenh.fTargetJ1;
        stDuong.fKhopCuoi[2] := stLenh.fTargetJ2;
        stDuong.fKhopCuoi[3] := stLenh.fTargetJ3;
        stDuong.fKhopCuoi[4] := stLenh.fTargetJ4;
        stDuong.fKhopCuoi[5] := stLenh.fTargetJ5;
        stDuong.fKhopCuoi[6] := stLenh.fTargetJ6;
        fDai := 0;
        FOR i := 1 TO 6 DO
            stDuong.fKhopDau[i] := pTruc[i]^.fSetPosition;
            fKiem[i] := stDuong.fKhopDau[i];
            fCu[i] := stDuong.fKhopDau[i];
            IF stDuong.bKhop THEN
                fDai := MAX(fDai, ABS(stDuong.fKhopCuoi[i] - stDuong.fKhopDau[i]));
            END_IF
        END_FOR
    END_IF

    IF nLoi = 0 AND stDuong.bKhop THEN
        fTocDo := fTocDoKhop;
        fGiaToc := fGiaTocKhop;
    ELSIF nLoi = 0 THEN
        stDuong.fVai := fbThuan.fVai;
        stDuong.fKhuyu := fbThuan.fKhuyu;
        stDuong.fCoTay := fbThuan.fCoTay;
        stDuong.fDau := fbThuan.fDau;
        stDuong.fHuong := fbThuan.fHuong;
        stDuong.fCuoi[1] := stLenh.fTargetX;
        stDuong.fCuoi[2] := stLenh.fTargetY;
        stDuong.fCuoi[3] := stLenh.fTargetZ;
        fQua[1] := stLenh.fViaX;
        fQua[2] := stLenh.fViaY;
        fQua[3] := stLenh.fViaZ;
        FOR i := 1 TO 3 DO
            fB[i] := fQua[i] - stDuong.fDau[i];
            fC[i] := stDuong.fCuoi[i] - stDuong.fDau[i];
        END_FOR
        fBB := fB[1] * fB[1] + fB[2] * fB[2] + fB[3] * fB[3];
        fCC := fC[1] * fC[1] + fC[2] * fC[2] + fC[3] * fC[3];
        fDai := SQRT(fCC);

        IF stDuong.bCung THEN
            (* Tâm của vòng tròn qua ba điểm *)
            fN[1] := fB[2] * fC[3] - fB[3] * fC[2];
            fN[2] := fB[3] * fC[1] - fB[1] * fC[3];
            fN[3] := fB[1] * fC[2] - fB[2] * fC[1];
            fNN := fN[1] * fN[1] + fN[2] * fN[2] + fN[3] * fN[3];
            fBC := SQRT((fC[1] - fB[1]) * (fC[1] - fB[1]) + (fC[2] - fB[2]) * (fC[2] - fB[2]) + (fC[3] - fB[3]) * (fC[3] - fB[3]));
            IF SQRT(fBB) < 0.001 OR fDai < 0.001 OR fBC < 0.001 OR SQRT(fNN) < 0.0001 * SQRT(fBB) * fDai THEN
                nLoi := 65007;
            ELSE
                fP[1] := fN[2] * fB[3] - fN[3] * fB[2];
                fP[2] := fN[3] * fB[1] - fN[1] * fB[3];
                fP[3] := fN[1] * fB[2] - fN[2] * fB[1];
                fQ[1] := fC[2] * fN[3] - fC[3] * fN[2];
                fQ[2] := fC[3] * fN[1] - fC[1] * fN[3];
                fQ[3] := fC[1] * fN[2] - fC[2] * fN[1];
                FOR i := 1 TO 3 DO
                    stDuong.fU[i] := -(fCC * fP[i] + fBB * fQ[i]) / (2 * fNN);
                    stDuong.fTam[i] := stDuong.fDau[i] - stDuong.fU[i];
                END_FOR
                stDuong.fR := SQRT(stDuong.fU[1] * stDuong.fU[1] + stDuong.fU[2] * stDuong.fU[2] + stDuong.fU[3] * stDuong.fU[3]);
                FOR i := 1 TO 3 DO
                    stDuong.fU[i] := stDuong.fU[i] / stDuong.fR;
                    fN[i] := fN[i] / SQRT(fNN);
                END_FOR
                stDuong.fW[1] := fN[2] * stDuong.fU[3] - fN[3] * stDuong.fU[2];
                stDuong.fW[2] := fN[3] * stDuong.fU[1] - fN[1] * stDuong.fU[3];
                stDuong.fW[3] := fN[1] * stDuong.fU[2] - fN[2] * stDuong.fU[1];
                fCos := 0;
                fSin := 0;
                FOR i := 1 TO 3 DO
                    fCos := fCos + (stDuong.fCuoi[i] - stDuong.fTam[i]) * stDuong.fU[i] / stDuong.fR;
                    fSin := fSin + (stDuong.fCuoi[i] - stDuong.fTam[i]) * stDuong.fW[i] / stDuong.fR;
                END_FOR
                stDuong.fQuet := ACOS(MAX(-1, MIN(1, fCos)));
                IF fSin < 0 THEN
                    stDuong.fQuet := 2 * PI - stDuong.fQuet;
                END_IF
                IF bVong THEN
                    stDuong.fQuet := 2 * PI;
                END_IF
                fDai := stDuong.fR * stDuong.fQuet;
                (* Gia tốc hướng tâm không vượt gia tốc đã đặt *)
                fTocDo := MIN(fTocDo, SQRT(fGiaToc * stDuong.fR));
            END_IF
        END_IF

        (* Phép xoay đưa dụng cụ từ hướng đang có tới hướng A, B, C của đích *)
        stDuong.fXoay := 0;
        stDuong.fTruc[1] := 0;
        stDuong.fTruc[2] := 0;
        stDuong.fTruc[3] := 1;
        IF NOT bVong THEN
            fSA := SIN(stLenh.fTargetA * RAD);
            fCA := COS(stLenh.fTargetA * RAD);
            fSB := SIN(stLenh.fTargetB * RAD);
            fCB := COS(stLenh.fTargetB * RAD);
            fSC := SIN(stLenh.fTargetC * RAD);
            fCC2 := COS(stLenh.fTargetC * RAD);
            fDich[1, 1] := fCA * fCB;
            fDich[1, 2] := fSA * fCB;
            fDich[1, 3] := -fSB;
            fDich[2, 1] := fCA * fSB * fSC - fSA * fCC2;
            fDich[2, 2] := fSA * fSB * fSC + fCA * fCC2;
            fDich[2, 3] := fCB * fSC;
            fDich[3, 1] := fCA * fSB * fCC2 + fSA * fSC;
            fDich[3, 2] := fSA * fSB * fCC2 - fCA * fSC;
            fDich[3, 3] := fCB * fCC2;
            FOR i := 1 TO 3 DO
                FOR j := 1 TO 3 DO
                    fM[i, j] := fDich[1, i] * stDuong.fHuong[1, j] + fDich[2, i] * stDuong.fHuong[2, j] + fDich[3, i] * stDuong.fHuong[3, j];
                END_FOR
            END_FOR
            fLech[1] := fM[3, 2] - fM[2, 3];
            fLech[2] := fM[1, 3] - fM[3, 1];
            fLech[3] := fM[2, 1] - fM[1, 2];
            fSin := SQRT(fLech[1] * fLech[1] + fLech[2] * fLech[2] + fLech[3] * fLech[3]);
            fCos := fM[1, 1] + fM[2, 2] + fM[3, 3] - 1;
            stDuong.fXoay := F_GocDo(fSin, fCos);
            IF stDuong.fXoay < 0.0001 THEN
                stDuong.fXoay := 0;
            ELSE
                IF stDuong.fXoay > 170 THEN
                    (* Gần nửa vòng: lấy trục xoay từ cột có phần tử chéo lớn nhất *)
                    k := 1;
                    FOR i := 2 TO 3 DO
                        IF fM[i, i] > fM[k, k] THEN
                            k := i;
                        END_IF
                    END_FOR
                    FOR i := 1 TO 3 DO
                        fP[i] := fM[i, k] + fM[k, i];
                    END_FOR
                    fP[k] := fP[k] - 2 * COS(stDuong.fXoay * RAD);
                    IF fP[1] * fLech[1] + fP[2] * fLech[2] + fP[3] * fLech[3] < 0 THEN
                        FOR i := 1 TO 3 DO
                            fP[i] := -fP[i];
                        END_FOR
                    END_IF
                    fLech := fP;
                    fSin := SQRT(fLech[1] * fLech[1] + fLech[2] * fLech[2] + fLech[3] * fLech[3]);
                END_IF
                FOR i := 1 TO 3 DO
                    stDuong.fTruc[i] := fLech[i] / fSin;
                END_FOR
            END_IF
            IF NOT stDuong.bCung THEN
                (* Xoay tại chỗ: một độ tính như một mm *)
                fDai := MAX(fDai, stDuong.fXoay);
            END_IF
        END_IF
    END_IF

    IF nLoi = 0 AND fDai < 0.001 THEN
        nLoi := 65001;
    END_IF

    IF nLoi = 0 THEN
        (* Đi thử cả đường: tầm với, giới hạn góc, điểm kỳ dị, tốc độ khớp *)
        fDoan := fDai / DIEM;
        fMuon := fTocDo;
        FOR k := 0 TO DIEM DO
            IF nLoi = 0 THEN
                fTruoc := fKiem;
                fbDuong(stDuong := stDuong, fKhop := fKiem, fPhan := INT_TO_LREAL(k) / DIEM);
                nLoi := fbDuong.nLoi;
            END_IF
            IF nLoi = 0 AND k > 0 THEN
                FOR i := 1 TO 6 DO
                    fDoiMoi := fKiem[i] - fTruoc[i];
                    IF fKiem[i] < fMin[i] - 0.001 OR fKiem[i] > fMax[i] + 0.001 THEN
                        nLoi := 65003;
                    ELSIF ABS(fDoiMoi) > 30 AND NOT stDuong.bKhop THEN
                        nLoi := 65009;
                    ELSIF NOT stDuong.bKhop THEN
                        fDoc := MAX(ABS(fDoiMoi) / fDoan, 0.000000001);
                        fTocDo := MIN(fTocDo, fTocDoKhop / fDoc);
                        fGiaToc := MIN(fGiaToc, fGiaTocKhop / 2 / fDoc);
                        IF k > 1 THEN
                            fDoc := MAX(ABS(fDoiMoi - fDoi[i]) / (fDoan * fDoan), 0.000000001);
                            fTocDo := MIN(fTocDo, SQRT(fGiaTocKhop / 2 / fDoc));
                        END_IF
                    END_IF
                    fDoi[i] := fDoiMoi;
                END_FOR
            END_IF
        END_FOR
        IF nLoi = 0 AND NOT stDuong.bKhop AND fTocDo < MIN(1, fMuon) THEN
            nLoi := 65009;
        END_IF
        IF nLoi = 0 AND bVong THEN
            (* Vòng tròn làm một khớp quay thêm cả vòng thì không lặp lại được *)
            FOR i := 1 TO 6 DO
                IF ABS(fKiem[i] - stDuong.fKhopDau[i]) > 1 THEN
                    nLoi := 65009;
                END_IF
            END_FOR
        END_IF
    END_IF
    IF nLoi = 0 THEN
        fDat := stDuong.fKhopDau;
        fS := 0;
        fV := 0;
        bNguoc := FALSE;
        bDung := FALSE;
        bDenNoi := FALSE;
        nBuoc := 10;
    END_IF
END_IF

IF nBuoc <> 0 AND stLenh.bStop THEN
    bDung := TRUE;
END_IF

CASE nBuoc OF
    10:
        (* Tốc độ hình thang trên đường chạy *)
        IF bDenNoi THEN
            nBuoc := 20;
        ELSE
            fCong := fGiaToc * fChuKy;
            IF bDung THEN
                fMuon := 0;
            ELSE
                fMuon := MIN(fTocDo, SQRT(fCong * fCong / 4 + 2 * fGiaToc * (fDai - fS)) - fCong / 2);
            END_IF
            IF fV < fMuon THEN
                fV := MIN(fV + fCong, fMuon);
            ELSE
                fV := MAX(fV - fCong * 1.05, fMuon);
            END_IF
            fS := fS + fV * fChuKy;
            IF fS >= fDai - 0.000001 THEN
                fS := fDai;
                fV := 0;
            END_IF
            bDenNoi := fV = 0;
        END_IF
    20:
        IF bXong6 THEN
            IF stLenh.bRepeat AND NOT bDung AND nLoi = 0 THEN
                nBuoc := 30;
            ELSE
                stTrangThai.bDone := NOT bDung AND nLoi = 0;
                nBuoc := 0;
            END_IF
        END_IF
    30:
        IF bDung OR NOT stLenh.bRepeat THEN
            nBuoc := 0;
        ELSIF NOT bDung6 THEN
            nLoi := 65006;
            nBuoc := 0;
        ELSIF tNghi.Q THEN
            bNguoc := NOT bNguoc AND NOT bVong;
            fS := 0;
            fV := 0;
            bDenNoi := FALSE;
            nBuoc := 10;
        END_IF
END_CASE
tNghi(IN := nBuoc = 30, PT := REAL_TO_TIME(stLenh.fDwell * 1000));

(* Góc và tốc độ đặt của từng khớp *)
IF nBuoc = 10 THEN
    fPhan := fS / fDai;
    IF bNguoc THEN
        fPhan := 1 - fPhan;
    END_IF
    fbDuong(stDuong := stDuong, fKhop := fDat, fPhan := fPhan);
    IF fbDuong.nLoi <> 0 THEN
        nLoi := fbDuong.nLoi;
        nBuoc := 20;
    END_IF
    FOR i := 1 TO 6 DO
        fVel[i] := (fDat[i] - fCu[i]) / fChuKy;
        fCu[i] := fDat[i];
    END_FOR
END_IF

bHuy := FALSE;
FOR i := 1 TO 6 DO
    fbTheo[i](Axis := pTruc[i]^, bExecute := nBuoc = 10, fSetPosition := fDat[i], fSetVelocity := fVel[i]);
    IF fbTheo[i].bCommandAborted OR fbTheo[i].bError OR pTruc[i]^.nAxisState = SMC_AXIS_STATE.errorstop OR pTruc[i]^.nAxisState = SMC_AXIS_STATE.power_off THEN
        bHuy := TRUE;
    END_IF
END_FOR
IF nBuoc = 10 AND bHuy THEN
    nLoi := 65006;
    nBuoc := 20;
END_IF
FOR i := 1 TO 6 DO
    fbHalt[i](Axis := pTruc[i]^, Execute := nBuoc = 20, Deceleration := fGiaTocKhop, Jerk := fGiaTocKhop * 10);
END_FOR

IF nLoi <> 0 THEN
    stTrangThai.bError := TRUE;
    stTrangThai.nErrorID := nLoi;
    IF nBuoc = 0 THEN
        nLoi := 0;
    END_IF
END_IF
stTrangThai.bBusy := nBuoc <> 0;
