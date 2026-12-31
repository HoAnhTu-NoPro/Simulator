FOR i := 1 TO 3 DO
    IF bDangChay[i] THEN
        nYen[i] := 0;
    ELSIF nYen[i] < CHU_KY_YEN THEN
        nYen[i] := nYen[i] + 1;
    END_IF
END_FOR

(* ===== Lỗi và nút bấm ===== *)
IF stVao.bReset AND stVao.bEstopOk AND stVao.bMachineOk THEN
    nLoi := 0;
    IF bLamMoi THEN
        (* Máy đã được dọn: làm lại từ đầu, chỉ giữ các bộ đếm tổng *)
        bLamMoi := FALSE;
        bDaBatDau := FALSE;
        bChay := FALSE;
        FOR i := 1 TO 3 DO
            fDich[i] := 0;
        END_FOR
        nBuoc := 0;
        fTg := 0;
        bBang := FALSE;
    END_IF
END_IF
IF NOT stVao.bMachineOk THEN
    nLoi := 2;
    bLamMoi := bDaBatDau;
ELSIF nLoi = 2 AND NOT bDaBatDau THEN
    nLoi := 0;      (* chưa chạy gì thì không cần xóa lỗi *)
END_IF
IF NOT stVao.bEstopOk AND nLoi = 0 THEN
    nLoi := 1;
END_IF
IF stVao.bStop OR nLoi <> 0 THEN
    bChay := FALSE;
ELSIF stVao.bStart AND NOT bChay THEN
    bChay := TRUE;
    IF NOT bDaBatDau THEN
        bDaBatDau := TRUE;
        FOR i := 1 TO 3 DO
            fDich[i] := fViTri[i];
        END_FOR
    END_IF
    fTg := 0;
END_IF
IF bChay AND NOT bIoOk THEN
    bChay := FALSE;     (* cảm biến của module mất kết nối đứng yên ở giá trị cũ *)
    nLoi := 4;
END_IF
IF bChay AND NOT (bSanSang[1] AND bSanSang[2] AND bSanSang[3]) THEN
    bChay := FALSE;
    nLoi := 3;
END_IF

IF bChay THEN
    fTg := fTg + fDt;
    CASE nBuoc OF
        0:  (* chờ thùng *)
            fDich[1] := 0;
            bBang := nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1] - fDich[1]) < SAI_SO;
            fTg := 0;
            IF bBang AND stVao.bBoxAtStop THEN
                bBang := FALSE;
                fDich[1] := stCongThuc.fPushTo;
                nBuoc := 10;
            END_IF
        10: (* đẩy ra *)
            IF nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1] - fDich[1]) < SAI_SO AND stVao.bBoxOff THEN
                nDaDay := nDaDay + 1;
                fDich[1] := 0;
                nBuoc := 20;
                fTg := 0;
            END_IF
        20: (* rút về *)
            IF nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1] - fDich[1]) < SAI_SO THEN
                nCho := nCho + 1;
                nBuoc := 0;
            END_IF
    END_CASE
    IF fTg > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 10;
        END_IF
    END_IF
END_IF

(* ===== Trục và tín hiệu ra ===== *)
fDich[2] := 0;
fDich[3] := 0;
FOR i := 1 TO 3 DO
    fTocDo[i] := stCongThuc.fPushVel;
    fGiaToc[i] := stCongThuc.fPushAcc;
END_FOR
stRa.bBelt := bChay AND bBang;

stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepPush := nBuoc;
stTrangThai.nStepBelt := BOOL_TO_UINT(bBang);
stTrangThai.nPushed := nDaDay;
stTrangThai.nWaits := nCho;
