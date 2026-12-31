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
        (* Máy đã được dọn: làm lại từ khay trống, chỉ giữ các bộ đếm tổng *)
        bLamMoi := FALSE;
        bDaBatDau := FALSE;
        bChay := FALSE;
        FOR i := 1 TO 3 DO
            fDich[i] := 0;
        END_FOR
        bHut := FALSE;
        bHaChan := FALSE;
        bKep := FALSE;
        nDau := 0;
        fTgDau := 0;
        fTgPhoi := 0;
        bPhoiLoi := FALSE;
        nKhay := 0;
        fTgKhay := 0;
        fTgThay := 0;
        bKhayMoi := FALSE;
        bXepXong := FALSE;
        bDangRa := FALSE;
        nSoO := 0;
        nSoCot := 0;
        nDaDat := 0;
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
    fTgDau := 0;
    fTgKhay := 0;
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
    (* ===== Đầu gắp ===== *)
    fTgDau := fTgDau + fDt;
    IF bDangChay[1] OR bDangChay[2] OR bDangChay[3] THEN
        fTgDau := 0;
    END_IF
    IF stVao.bPartAtPick THEN
        fTgPhoi := fTgPhoi + fDt;
    ELSE
        fTgPhoi := 0;
    END_IF
    FOR i := 1 TO 3 DO
        bToi[i] := nYen[i] >= CHU_KY_YEN AND ABS(fViTri[i] - fDich[i]) < SAI_SO;
    END_FOR

    (* Ô của phôi đang gắp, xếp hết một hàng rồi tới hàng sau; khay đầy thì tính ô đầu của khay kế *)
    nOKe := 0;
    IF nKhay = 20 AND nDaDat < nSoO THEN
        nOKe := nDaDat;
    END_IF
    nCot := nSoCot;
    IF nCot = 0 THEN
        nCot := 1;
    END_IF
    fOX := MIN(stCongThuc.fPlaceX + UINT_TO_LREAL(nOKe MOD nCot) * stCongThuc.fPitchX, X_CUOI);
    fOY := MIN(stCongThuc.fPlaceY + UINT_TO_LREAL(nOKe / nCot) * stCongThuc.fPitchY, Y_CUOI);

    CASE nDau OF
        0:  (* nâng đầu hút lên độ cao an toàn rồi mới chạy ngang *)
            fDich[3] := stCongThuc.fSafeZ;
            IF nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3] - fDich[3]) < SAI_SO THEN
                fDich[1] := stCongThuc.fPickX;
                fDich[2] := stCongThuc.fPickY;
                nDau := 10;
                fTgDau := 0;
            END_IF
        10: (* chạy tới điểm gắp *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                nDau := 20;
                fTgDau := 0;
            END_IF
        20: (* chờ phôi *)
            fTgDau := 0;
            IF fTgPhoi >= TG_ON_DINH THEN
                bPhoiLoi := stVao.bPartBad;
                fDich[3] := stCongThuc.fPickZ;
                nDau := 30;
            END_IF
        30: (* hạ xuống phôi *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                bHut := TRUE;
                nDau := 40;
                fTgDau := 0;
            END_IF
        40: (* hút *)
            IF stVao.bVacuumOk AND fTgDau >= stCongThuc.fVacuumTime THEN
                fDich[3] := stCongThuc.fSafeZ;
                nDau := 50;
                fTgDau := 0;
            ELSIF fTgDau > stCongThuc.fVacuumTime + QUA_GIO_HUT THEN
                bChay := FALSE;
                nLoi := 10;
            END_IF
        50: (* nâng phôi lên *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                IF bPhoiLoi THEN
                    fDich[1] := stCongThuc.fRejectX;
                    fDich[2] := stCongThuc.fRejectY;
                    nDau := 110;
                ELSE
                    fDich[1] := fOX;
                    fDich[2] := fOY;
                    nDau := 60;
                END_IF
                fTgDau := 0;
            END_IF
        60: (* chạy tới ô khay *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                nDau := 70;
                fTgDau := 0;
            END_IF
        70: (* chờ khay đã kẹp *)
            fTgDau := 0;
            IF nKhay = 20 AND nDaDat < nSoO THEN
                (* Công thức có thể vừa đổi khi đầu gắp đang chạy tới ô *)
                fDich[1] := fOX;
                fDich[2] := fOY;
                IF nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1] - fDich[1]) < SAI_SO
                    AND nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2] - fDich[2]) < SAI_SO THEN
                    fDich[3] := stCongThuc.fPlaceZ;
                    nDau := 80;
                END_IF
            END_IF
        80: (* hạ phôi vào ô *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                bHut := FALSE;
                nDau := 90;
                fTgDau := 0;
            END_IF
        90: (* nhả phôi *)
            IF NOT stVao.bVacuumOk AND fTgDau >= TG_NHA THEN
                fDich[3] := stCongThuc.fSafeZ;
                nDau := 100;
                fTgDau := 0;
            END_IF
        100: (* nâng lên rồi về điểm gắp *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                nDaDat := nDaDat + 1;
                nTot := nTot + 1;
                fDich[1] := stCongThuc.fPickX;
                fDich[2] := stCongThuc.fPickY;
                nDau := 10;
                fTgDau := 0;
            END_IF
        110: (* đưa phôi lỗi tới thùng *)
            IF bToi[1] AND bToi[2] AND bToi[3] THEN
                bHut := FALSE;
                nDau := 120;
                fTgDau := 0;
            END_IF
        120: (* thả phôi lỗi *)
            IF NOT stVao.bVacuumOk AND fTgDau >= TG_NHA THEN
                nBo := nBo + 1;
                fDich[1] := stCongThuc.fPickX;
                fDich[2] := stCongThuc.fPickY;
                nDau := 10;
                fTgDau := 0;
            END_IF
    END_CASE
    IF fTgDau > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 20;
        END_IF
    END_IF

    (* ===== Trạm khay ===== *)
    fTgKhay := fTgKhay + fDt;
    CASE nKhay OF
        0:  (* chờ khay rỗng *)
            fTgKhay := 0;
            IF NOT stVao.bTrayAtPlace THEN
                bKhayMoi := TRUE;
                fTgThay := 0;
            ELSIF NOT bKhayMoi THEN
                bXepXong := FALSE;      (* khay có sẵn từ trước, đưa ra ngoài *)
                nKhay := 30;
            ELSE
                fTgThay := fTgThay + fDt;
                IF fTgThay >= TG_ON_DINH THEN
                    bKep := TRUE;
                    nKhay := 10;
                END_IF
            END_IF
        10: (* kẹp khay *)
            IF stVao.bClampClosed THEN
                nSoCot := REAL_TO_UINT(stCongThuc.fColumns);
                nSoO := nSoCot * REAL_TO_UINT(stCongThuc.fRows);
                nDaDat := 0;
                nKhay := 20;
                fTgKhay := 0;
            END_IF
        20: (* đang xếp *)
            fTgKhay := 0;
            IF nDaDat >= nSoO THEN
                bXepXong := TRUE;
                nKhay := 30;
            END_IF
        30: (* mở kẹp, hạ chặn *)
            bKep := FALSE;
            bHaChan := TRUE;
            IF stVao.bClampOpen AND stVao.bStopperDown THEN
                bDangRa := FALSE;
                nKhay := 40;
                fTgKhay := 0;
            END_IF
        40: (* đưa khay ra *)
            IF stVao.bTrayOut THEN
                bDangRa := TRUE;
            ELSIF bDangRa THEN
                bHaChan := FALSE;
                nKhay := 50;
                fTgKhay := 0;
            END_IF
        50: (* nâng chặn *)
            IF stVao.bStopperUp THEN
                IF bXepXong THEN
                    nKhayXong := nKhayXong + 1;
                END_IF
                nDaDat := 0;
                bKhayMoi := FALSE;
                nKhay := 0;
                fTgKhay := 0;
            END_IF
    END_CASE
    IF fTgKhay > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 30;
        END_IF
    END_IF
END_IF

(* ===== Tín hiệu ra ===== *)
(* Phôi kế tiếp không được chạy vào dưới đầu hút khi đầu hút đang ở thấp *)
stRa.bInfeedBelt := bChay AND NOT (nDau >= 30 AND nDau <= 50) AND fTgPhoi < TG_ON_DINH;
stRa.bVacuum := bHut;
stRa.bTrayBelt := bChay AND (nKhay = 0 OR nKhay = 40);
stRa.bStopperDown := bHaChan;
stRa.bClampClose := bKep;
stRa.bLampGreen := bChay;
stRa.bLampRed := nLoi <> 0;

stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepHead := nDau;
stTrangThai.nStepTray := nKhay;
stTrangThai.nPlaced := nDaDat;
stTrangThai.nGood := nTot;
stTrangThai.nRejected := nBo;
stTrangThai.nTrays := nKhayXong;
