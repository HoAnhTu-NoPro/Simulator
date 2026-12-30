fChuKy := Axis1.fTaskCycle;
rLine(CLK := stLenh.bLine);
rArc(CLK := stLenh.bArc);
rCircle(CLK := stLenh.bCircle);
bLenh := rLine.Q OR rArc.Q OR rCircle.Q;
stTrangThai.bReady := nBuoc = 0 AND Axis1.nAxisState = SMC_AXIS_STATE.standstill
                      AND Axis2.nAxisState = SMC_AXIS_STATE.standstill;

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
        fDau1 := Axis1.fSetPosition;
        fDau2 := Axis2.fSetPosition;
        fCuoi1 := stLenh.fTarget1;
        fCuoi2 := stLenh.fTarget2;
        fDai := 0;
        bCung := NOT rLine.Q;
        IF rLine.Q THEN
            fDai := SQRT((fCuoi1 - fDau1) * (fCuoi1 - fDau1) + (fCuoi2 - fDau2) * (fCuoi2 - fDau2));
        ELSIF rArc.Q THEN
            fR := stLenh.fRadius;
            fDayCung := SQRT((fCuoi1 - fDau1) * (fCuoi1 - fDau1) + (fCuoi2 - fDau2) * (fCuoi2 - fDau2));
            IF fDayCung < 0.001 THEN
                nLoi := 65001;
            ELSIF fR < fDayCung / 2 - 0.0001 THEN
                nLoi := 65002;
            ELSE
                fCao := SQRT(MAX(0, fR * fR - fDayCung * fDayCung / 4)) / fDayCung;
                IF stLenh.bClockwise <> stLenh.bLargeArc THEN
                    fCao := -fCao;
                END_IF
                fTam1 := (fDau1 + fCuoi1) / 2 - fCao * (fCuoi2 - fDau2);
                fTam2 := (fDau2 + fCuoi2) / 2 + fCao * (fCuoi1 - fDau1);
                fQuet := 2 * ASIN(MIN(1, fDayCung / 2 / fR));
                IF stLenh.bLargeArc THEN
                    fQuet := 2 * PI - fQuet;
                END_IF
            END_IF
        ELSE
            fTam1 := stLenh.fCenter1;
            fTam2 := stLenh.fCenter2;
            fQuet := 2 * PI;
            fCuoi1 := fDau1;
            fCuoi2 := fDau2;
        END_IF

        IF bCung AND nLoi = 0 THEN
            fR := SQRT((fDau1 - fTam1) * (fDau1 - fTam1) + (fDau2 - fTam2) * (fDau2 - fTam2));
            fDai := fR * fQuet;
            IF fR > 0.0001 THEN
                fGocDau := ACOS(MAX(-1, MIN(1, (fDau1 - fTam1) / fR)));
                IF fDau2 < fTam2 THEN
                    fGocDau := -fGocDau;
                END_IF
                (* Các điểm xa nhất của cung nằm tại 0, 90, 180, 270 độ *)
                FOR i := 0 TO 3 DO
                    fGoc := i * PI / 2 - fGocDau;
                    IF stLenh.bClockwise THEN
                        fGoc := -fGoc;
                    END_IF
                    WHILE fGoc < 0 DO
                        fGoc := fGoc + 2 * PI;
                    END_WHILE
                    WHILE fGoc >= 2 * PI DO
                        fGoc := fGoc - 2 * PI;
                    END_WHILE
                    IF fGoc <= fQuet AND (fTam1 + fR * COS(i * PI / 2) < fMin1 - 0.001 OR fTam1 + fR * COS(i * PI / 2) > fMax1 + 0.001
                       OR fTam2 + fR * SIN(i * PI / 2) < fMin2 - 0.001 OR fTam2 + fR * SIN(i * PI / 2) > fMax2 + 0.001) THEN
                        nLoi := 65003;
                    END_IF
                END_FOR
            END_IF
            IF stLenh.bClockwise THEN
                fQuet := -fQuet;
            END_IF
            (* Gia tốc hướng tâm không vượt gia tốc đã đặt *)
            fTocDo := MIN(fTocDo, SQRT(fGiaToc * fR));
        END_IF

        IF nLoi = 0 AND fDai < 0.001 THEN
            nLoi := 65001;
        ELSIF nLoi = 0 AND (fCuoi1 < fMin1 - 0.001 OR fCuoi1 > fMax1 + 0.001 OR fCuoi2 < fMin2 - 0.001 OR fCuoi2 > fMax2 + 0.001) THEN
            nLoi := 65003;
        END_IF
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
        (* Chờ hai trục đứng yên, hoặc đã mất nguồn hay báo lỗi *)
        IF (Axis1.nAxisState = SMC_AXIS_STATE.standstill OR Axis1.nAxisState = SMC_AXIS_STATE.errorstop OR Axis1.nAxisState = SMC_AXIS_STATE.power_off)
           AND (Axis2.nAxisState = SMC_AXIS_STATE.standstill OR Axis2.nAxisState = SMC_AXIS_STATE.errorstop OR Axis2.nAxisState = SMC_AXIS_STATE.power_off) THEN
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
        ELSIF Axis1.nAxisState <> SMC_AXIS_STATE.standstill OR Axis2.nAxisState <> SMC_AXIS_STATE.standstill THEN
            nLoi := 65006;
            nBuoc := 0;
        ELSIF tNghi.Q THEN
            bNguoc := NOT bNguoc AND ABS(fQuet) < 2 * PI - 0.000001 OR NOT bCung AND NOT bNguoc;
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
        fGoc := fGocDau + fQuet * fPhan;
        fDat1 := fTam1 + fR * COS(fGoc);
        fDat2 := fTam2 + fR * SIN(fGoc);
        fVel1 := -fR * SIN(fGoc) * fQuet * fChieu;
        fVel2 := fR * COS(fGoc) * fQuet * fChieu;
    ELSE
        fDat1 := fDau1 + (fCuoi1 - fDau1) * fPhan;
        fDat2 := fDau2 + (fCuoi2 - fDau2) * fPhan;
        fVel1 := (fCuoi1 - fDau1) * fChieu;
        fVel2 := (fCuoi2 - fDau2) * fChieu;
    END_IF
END_IF

fbTheo1(Axis := Axis1, bExecute := nBuoc = 10, fSetPosition := fDat1, fSetVelocity := fVel1);
fbTheo2(Axis := Axis2, bExecute := nBuoc = 10, fSetPosition := fDat2, fSetVelocity := fVel2);
IF nBuoc = 10 THEN
    bHuy := fbTheo1.bCommandAborted OR fbTheo2.bCommandAborted OR fbTheo1.bError OR fbTheo2.bError
            OR Axis1.nAxisState = SMC_AXIS_STATE.errorstop OR Axis2.nAxisState = SMC_AXIS_STATE.errorstop
            OR Axis1.nAxisState = SMC_AXIS_STATE.power_off OR Axis2.nAxisState = SMC_AXIS_STATE.power_off;
    IF bHuy THEN
        nLoi := 65006;
        nBuoc := 20;
    END_IF
END_IF
fbHalt1(Axis := Axis1, Execute := nBuoc = 20, Deceleration := fGiaToc, Jerk := fGiaToc * 10);
fbHalt2(Axis := Axis2, Execute := nBuoc = 20, Deceleration := fGiaToc, Jerk := fGiaToc * 10);

IF nLoi <> 0 THEN
    stTrangThai.bError := TRUE;
    stTrangThai.nErrorID := nLoi;
    IF nBuoc = 0 THEN
        nLoi := 0;
    END_IF
END_IF
stTrangThai.bBusy := nBuoc <> 0;
