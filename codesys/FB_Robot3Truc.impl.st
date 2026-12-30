fChuKy := AxisX.fTaskCycle;
rLine(CLK := stLenh.bLine);
rArc(CLK := stLenh.bArc);
rCircle(CLK := stLenh.bCircle);
bLenh := rLine.Q OR rArc.Q OR rCircle.Q;
bDung3 := AxisX.nAxisState = SMC_AXIS_STATE.standstill AND AxisY.nAxisState = SMC_AXIS_STATE.standstill
          AND AxisZ.nAxisState = SMC_AXIS_STATE.standstill;
bXong3 := (AxisX.nAxisState = SMC_AXIS_STATE.standstill OR AxisX.nAxisState = SMC_AXIS_STATE.errorstop OR AxisX.nAxisState = SMC_AXIS_STATE.power_off)
          AND (AxisY.nAxisState = SMC_AXIS_STATE.standstill OR AxisY.nAxisState = SMC_AXIS_STATE.errorstop OR AxisY.nAxisState = SMC_AXIS_STATE.power_off)
          AND (AxisZ.nAxisState = SMC_AXIS_STATE.standstill OR AxisZ.nAxisState = SMC_AXIS_STATE.errorstop OR AxisZ.nAxisState = SMC_AXIS_STATE.power_off);
stTrangThai.bReady := nBuoc = 0 AND bDung3;

IF nBuoc = 0 AND (bLenh OR stLenh.bReset) THEN
    stTrangThai.bDone := FALSE;
    stTrangThai.bError := FALSE;
    stTrangThai.nErrorID := 0;
END_IF

(* Tính đường chạy từ điểm đang đứng *)
IF nBuoc = 0 AND bLenh AND NOT stLenh.bStop THEN
    nLoi := 0;
    IF NOT stTrangThai.bReady THEN
        nLoi := 65004;
    ELSE
        fGiaToc := MAX(1, REAL_TO_LREAL(stLenh.fAcceleration));
        fTocDo := MAX(0.1, REAL_TO_LREAL(stLenh.fVelocity));
        fDau[1] := AxisX.fSetPosition;
        fDau[2] := AxisY.fSetPosition;
        fDau[3] := AxisZ.fSetPosition;
        fQua[1] := stLenh.fViaX;
        fQua[2] := stLenh.fViaY;
        fQua[3] := stLenh.fViaZ;
        fCuoi[1] := stLenh.fTargetX;
        fCuoi[2] := stLenh.fTargetY;
        fCuoi[3] := stLenh.fTargetZ;
        bCung := NOT rLine.Q;
        bVong := rCircle.Q;
        FOR i := 1 TO 3 DO
            fB[i] := fQua[i] - fDau[i];
            fC[i] := fCuoi[i] - fDau[i];
        END_FOR
        fBB := fB[1] * fB[1] + fB[2] * fB[2] + fB[3] * fB[3];
        fCC := fC[1] * fC[1] + fC[2] * fC[2] + fC[3] * fC[3];
        fDai := SQRT(fCC);

        IF bCung THEN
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
                    fU[i] := -(fCC * fP[i] + fBB * fQ[i]) / (2 * fNN);
                    fTam[i] := fDau[i] - fU[i];
                END_FOR
                fR := SQRT(fU[1] * fU[1] + fU[2] * fU[2] + fU[3] * fU[3]);
                FOR i := 1 TO 3 DO
                    fU[i] := fU[i] / fR;
                    fN[i] := fN[i] / SQRT(fNN);
                END_FOR
                fW[1] := fN[2] * fU[3] - fN[3] * fU[2];
                fW[2] := fN[3] * fU[1] - fN[1] * fU[3];
                fW[3] := fN[1] * fU[2] - fN[2] * fU[1];
                fCos := 0;
                fSin := 0;
                FOR i := 1 TO 3 DO
                    fCos := fCos + (fCuoi[i] - fTam[i]) * fU[i] / fR;
                    fSin := fSin + (fCuoi[i] - fTam[i]) * fW[i] / fR;
                END_FOR
                fQuet := ACOS(MAX(-1, MIN(1, fCos)));
                IF fSin < 0 THEN
                    fQuet := 2 * PI - fQuet;
                END_IF
                IF bVong THEN
                    fQuet := 2 * PI;
                    fCuoi := fDau;
                END_IF
                fDai := fR * fQuet;
                (* Mỗi trục đổi chiều tại hai điểm đối nhau của vòng tròn *)
                FOR i := 1 TO 3 DO
                    fVuon := SQRT(fU[i] * fU[i] + fW[i] * fW[i]);
                    IF fVuon > 0.000001 THEN
                        fGoc := ACOS(MAX(-1, MIN(1, fU[i] / fVuon)));
                        IF fW[i] < 0 THEN
                            fGoc := 2 * PI - fGoc;
                        END_IF
                        IF fGoc <= fQuet AND fTam[i] + fR * fVuon > fMax[i] + 0.001 THEN
                            nLoi := 65003;
                        END_IF
                        IF fGoc >= PI THEN
                            fGoc := fGoc - PI;
                        ELSE
                            fGoc := fGoc + PI;
                        END_IF
                        IF fGoc <= fQuet AND fTam[i] - fR * fVuon < fMin[i] - 0.001 THEN
                            nLoi := 65003;
                        END_IF
                    END_IF
                END_FOR
                (* Gia tốc hướng tâm không vượt gia tốc đã đặt *)
                fTocDo := MIN(fTocDo, SQRT(fGiaToc * fR));
            END_IF
        END_IF

        IF nLoi = 0 AND fDai < 0.001 THEN
            nLoi := 65001;
        END_IF
        FOR i := 1 TO 3 DO
            IF nLoi = 0 AND (fCuoi[i] < fMin[i] - 0.001 OR fCuoi[i] > fMax[i] + 0.001) THEN
                nLoi := 65003;
            END_IF
        END_FOR
    END_IF
    IF nLoi = 0 THEN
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
        IF bXong3 THEN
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
        ELSIF NOT bDung3 THEN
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

(* Vị trí và tốc độ đặt của từng trục *)
IF nBuoc = 10 THEN
    IF bNguoc THEN
        fPhan := (fDai - fS) / fDai;
        fChieu := -fV / fDai;
    ELSE
        fPhan := fS / fDai;
        fChieu := fV / fDai;
    END_IF
    IF bCung THEN
        fCos := COS(fQuet * fPhan);
        fSin := SIN(fQuet * fPhan);
    END_IF
    FOR i := 1 TO 3 DO
        IF bCung THEN
            fDat[i] := fTam[i] + fR * (fU[i] * fCos + fW[i] * fSin);
            fVel[i] := fR * (fW[i] * fCos - fU[i] * fSin) * fQuet * fChieu;
        ELSE
            fDat[i] := fDau[i] + (fCuoi[i] - fDau[i]) * fPhan;
            fVel[i] := (fCuoi[i] - fDau[i]) * fChieu;
        END_IF
    END_FOR
END_IF

fbTheo1(Axis := AxisX, bExecute := nBuoc = 10, fSetPosition := fDat[1], fSetVelocity := fVel[1]);
fbTheo2(Axis := AxisY, bExecute := nBuoc = 10, fSetPosition := fDat[2], fSetVelocity := fVel[2]);
fbTheo3(Axis := AxisZ, bExecute := nBuoc = 10, fSetPosition := fDat[3], fSetVelocity := fVel[3]);
IF nBuoc = 10 THEN
    bHuy := fbTheo1.bCommandAborted OR fbTheo2.bCommandAborted OR fbTheo3.bCommandAborted
            OR fbTheo1.bError OR fbTheo2.bError OR fbTheo3.bError
            OR AxisX.nAxisState = SMC_AXIS_STATE.errorstop OR AxisY.nAxisState = SMC_AXIS_STATE.errorstop OR AxisZ.nAxisState = SMC_AXIS_STATE.errorstop
            OR AxisX.nAxisState = SMC_AXIS_STATE.power_off OR AxisY.nAxisState = SMC_AXIS_STATE.power_off OR AxisZ.nAxisState = SMC_AXIS_STATE.power_off;
    IF bHuy THEN
        nLoi := 65006;
        nBuoc := 20;
    END_IF
END_IF
fbHalt1(Axis := AxisX, Execute := nBuoc = 20, Deceleration := fGiaToc, Jerk := fGiaToc * 10);
fbHalt2(Axis := AxisY, Execute := nBuoc = 20, Deceleration := fGiaToc, Jerk := fGiaToc * 10);
fbHalt3(Axis := AxisZ, Execute := nBuoc = 20, Deceleration := fGiaToc, Jerk := fGiaToc * 10);

IF nLoi <> 0 THEN
    stTrangThai.bError := TRUE;
    stTrangThai.nErrorID := nLoi;
    IF nBuoc = 0 THEN
        nLoi := 0;
    END_IF
END_IF
stTrangThai.bBusy := nBuoc <> 0;
