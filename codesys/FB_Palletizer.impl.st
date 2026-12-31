FOR i := 1 TO 3 DO
    IF bDangChay[i] THEN
        nYen[i] := 0;
    ELSIF nYen[i] < CHU_KY_YEN THEN
        nYen[i] := nYen[i] + 1;
    END_IF
END_FOR

(* ---- Lỗi và nút bấm ---- *)
IF stVao.bReset AND stVao.bEstopOk AND stVao.bMachineOk THEN
    nLoi := 0;
    IF bLamMoi THEN
        bLamMoi := FALSE;
        bDaBatDau := FALSE;
        bChay := FALSE;
        bEpCu := FALSE;
        bHangCu := FALSE;
        FOR i := 1 TO 3 DO
            fDich[i] := 0;
        END_FOR
        bKep := FALSE;
        bHaDay := FALSE;
        bEpVuong := FALSE;
        bNen := FALSE;
        bMoCua := FALSE;
        bTrongVung := FALSE;
        nXoay := 0;
        nHangDay := 0;
        nBao := 0;
        nHangSo := 0;
        nLopSo := 0;
        nLopKe := 0;
        nLopDat := 0;
        fTgDay := 0;
        fTgQua := 0;
        nThaLop := 0;
        nHang := 0;
        nLop := 0;
        nPal := 0;
        bDangRa := FALSE;
        nSoLop := 0;
        fCaoBao := 0;
        fHaThem := 0;
        nCap := 0;
    END_IF
END_IF
IF NOT stVao.bMachineOk THEN
    nLoi := 2;
    bLamMoi := bDaBatDau;
ELSIF nLoi = 2 AND NOT bDaBatDau THEN
    nLoi := 0;                      (* chưa chạy gì nên không có gì phải xóa *)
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
        nLopDat := REAL_TO_UINT(stCongThuc.fLayers);
    END_IF
    fTgXoay := 0;
    fTgHang := 0;
    fTgLop := 0;
    fTgPal := 0;
    fTgCap := 0;
END_IF
IF bChay AND NOT bIoOk THEN
    bChay := FALSE;                 (* cảm biến của module mất kết nối đứng yên ở giá trị cũ *)
    nLoi := 4;
END_IF
IF bChay AND NOT (bSanSang[1] AND bSanSang[2] AND bSanSang[3]) THEN
    bChay := FALSE;
    nLoi := 3;
END_IF

(* ---- Bao đi qua mắt thần, tính cả trong chu kỳ dừng máy ---- *)
IF bDaBatDau THEN
    IF bEpCu AND NOT stVao.bBagPress THEN
        bTrongVung := TRUE;
    END_IF
    IF stVao.bBagRowIn AND NOT bHangCu THEN
        fTgQua := 0;
    END_IF
    IF bHangCu AND NOT stVao.bBagRowIn THEN
        nBao := nBao + 1;
        bTrongVung := FALSE;
        IF nXoay = 50 THEN
            nXoay := 0;
            fTgXoay := 0;
        END_IF
    END_IF
END_IF
bEpCu := stVao.bBagPress;
bHangCu := stVao.bBagRowIn;

IF bChay THEN
    IF stVao.bBagRowIn THEN
        fTgQua := fTgQua + fDt;
    END_IF

    (* ==== Trạm xoay bao ==== *)
    (* Lớp chẵn: 2 bao dọc rồi 3 bao xoay; lớp lẻ ngược lại, để các lớp gối lên nhau *)
    bHangXoay := (nLopSo + nHangSo) MOD 2 = 1;
    IF bHangXoay THEN
        nBaoCan := 3;
    ELSE
        nBaoCan := 2;
    END_IF
    IF nBao < nBaoCan THEN
        bBaoXoay := bHangXoay;
    ELSIF nHangSo = 0 THEN
        bBaoXoay := NOT bHangXoay;
    ELSE
        bBaoXoay := nLopKe MOD 2 = 1;
    END_IF

    fTgXoay := fTgXoay + fDt;
    CASE nXoay OF
        0:  (* chờ bao tới kẹp *)
            fTgXoay := 0;
            fDich[1] := 0;
            IF stVao.bBagRowIn THEN
                (* Bao đã lọt qua kẹp mà mắt thần không thấy; bao không cần xoay thì đi tiếp được,
                   nhưng phải chờ băng xếp hàng nhận *)
                IF NOT bBaoXoay THEN
                    nXoay := 40;
                END_IF
                bChay := FALSE;
                IF nLoi = 0 THEN
                    nLoi := 10;
                END_IF
            ELSIF stVao.bBagTurn THEN
                IF bBaoXoay THEN
                    nXoay := 10;
                ELSE
                    nXoay := 40;
                END_IF
            END_IF
        10: (* đóng kẹp *)
            IF bDangChay[1] THEN
                fTgXoay := 0;
            END_IF
            IF nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1]) < SAI_SO THEN
                bKep := TRUE;
            END_IF
            IF bKep AND stVao.bClampClosed THEN
                fDich[1] := 90;
                nXoay := 20;
                fTgXoay := 0;
            END_IF
        20: (* xoay 90 độ *)
            IF bDangChay[1] THEN
                fTgXoay := 0;
            END_IF
            IF nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1] - 90) < SAI_SO THEN
                IF stVao.bBagTurn THEN
                    (* Bao đã xoay thì không che mắt thần nữa: kẹp đã kẹp hụt *)
                    bChay := FALSE;
                    IF nLoi = 0 THEN
                        nLoi := 10;
                    END_IF
                ELSE
                    bKep := FALSE;
                    nXoay := 30;
                    fTgXoay := 0;
                END_IF
            END_IF
        30: (* mở kẹp *)
            IF stVao.bClampOpen THEN
                fDich[1] := 0;
                nXoay := 40;
                fTgXoay := 0;
            END_IF
        40: (* chờ băng xếp hàng nhận bao *)
            fTgXoay := 0;
            IF (nHangDay = 0 OR nHangDay = 50) AND stVao.bPusherUp AND nBao < nBaoCan THEN
                fTgQua := 0;
                nXoay := 50;
            END_IF
        50: (* đưa bao sang, xong khi bao rời mắt thần vào hàng *)
            IF stVao.bBagRowIn AND fTgQua <= fDt THEN
                fTgXoay := 0;
            END_IF
    END_CASE
    IF fTgXoay > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 10;
        END_IF
    END_IF

    (* ==== Trạm xếp hàng và đẩy ==== *)
    fTgHang := fTgHang + fDt;
    CASE nHangDay OF
        0:  (* gom đủ bao cho một hàng *)
            fDich[2] := 0;
            IF nBao < nBaoCan THEN
                fTgHang := 0;
            END_IF
            IF nBao >= nBaoCan AND stVao.bBagRowEnd AND stVao.bRowFull THEN
                fTgDay := fTgDay + fDt;
            ELSE
                fTgDay := 0;
            END_IF
            (* Bao cuối còn 50 mm nữa mới chạm; nó đi 400 hoặc 600 mm hết fTgQua *)
            IF fTgDay > TG_ON_DINH + fTgQua / 6 THEN
                fTgDay := 0;
                nHangDay := 10;
                fTgHang := 0;
            END_IF
        10: (* chờ cửa lớp *)
            fTgHang := 0;
            IF nHang < 2 AND nThaLop = 0 AND stVao.bPlateClosed AND stVao.bSqueezeOpen
               AND nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2]) < SAI_SO THEN
                bHaDay := TRUE;
                nHangDay := 20;
            END_IF
        20: (* hạ tấm đẩy *)
            IF stVao.bPusherDown THEN
                IF nHangSo = 1 THEN
                    fDich[2] := DAY_CUOI;
                ELSIF bHangXoay THEN
                    fDich[2] := DAY_CUOI + SAU_LOP - DAI_BAO;
                ELSE
                    fDich[2] := DAY_CUOI + SAU_LOP - RONG_BAO;
                END_IF
                nHangDay := 30;
                fTgHang := 0;
            END_IF
        30: (* đẩy hàng *)
            IF bDangChay[2] THEN
                fTgHang := 0;
            END_IF
            IF nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2] - fDich[2]) < SAI_SO THEN
                bHaDay := FALSE;
                nHangDay := 40;
                fTgHang := 0;
            END_IF
        40: (* nâng tấm đẩy *)
            IF stVao.bPusherUp THEN
                fDich[2] := 0;
                nHang := nHang + 1;
                nBao := 0;
                IF nHangSo = 0 THEN
                    nHangSo := 1;
                    IF nLopSo + 1 < nLopDat THEN
                        nLopKe := nLopSo + 1;
                    ELSE
                        nLopKe := 0;
                    END_IF
                ELSE
                    nHangSo := 0;
                    nLopSo := nLopKe;
                    IF nLopSo = 0 THEN
                        nLopDat := REAL_TO_UINT(stCongThuc.fLayers);
                    END_IF
                END_IF
                nHangDay := 50;
                fTgHang := 0;
            END_IF
        50: (* rút về *)
            IF bDangChay[2] THEN
                fTgHang := 0;
            END_IF
            IF nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2]) < SAI_SO THEN
                nHangDay := 0;
                fTgHang := 0;
            END_IF
    END_CASE
    IF fTgHang > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 20;
        END_IF
    END_IF

    (* ==== Trạm thả lớp ==== *)
    fTgLop := fTgLop + fDt;
    fNhan := MAX(0, NANG_CUOI - CAO_PALLET - KHE_HO - nLop * fCaoBao - fHaThem);
    CASE nThaLop OF
        0:  (* chờ đủ hai hàng *)
            fTgLop := 0;
            IF nHang >= 2 THEN
                bEpVuong := TRUE;
                nThaLop := 10;
            END_IF
        10: (* ép vuông *)
            IF stVao.bSqueezeClosed THEN
                nThaLop := 20;
                fTgLop := 0;
            END_IF
        20: (* chờ bàn nâng *)
            fTgLop := 0;
            IF nPal = 30 AND nLop < nSoLop AND nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3] - fNhan) < SAI_SO THEN
                bMoCua := TRUE;
                nThaLop := 30;
            END_IF
        30: (* mở cửa lớp *)
            IF stVao.bPlateOpen AND NOT stVao.bLayerOnPlate THEN
                nHang := 0;
                nLop := nLop + 1;
                bNen := TRUE;
                nThaLop := 40;
                fTgLop := 0;
            END_IF
        40: (* nén lớp bao *)
            IF stVao.bPressDown THEN
                bNen := FALSE;
                nThaLop := 50;
                fTgLop := 0;
            END_IF
        50: (* nâng tấm nén; fNhan đã tính cho số lớp mới *)
            IF stVao.bPressUp THEN
                IF nLop < nSoLop THEN
                    fDich[3] := fNhan;
                ELSE
                    fDich[3] := 0;
                END_IF
                nThaLop := 60;
                fTgLop := 0;
            END_IF
        60: (* hạ bàn nâng một lớp *)
            IF bDangChay[3] THEN
                fTgLop := 0;
            END_IF
            IF nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3] - fDich[3]) < SAI_SO THEN
                IF NOT stVao.bStackHigh THEN
                    bMoCua := FALSE;
                    bEpVuong := FALSE;
                    nThaLop := 70;
                    fTgLop := 0;
                ELSIF fDich[3] > 0 THEN
                    fHaThem := fHaThem + 10;
                    fDich[3] := MAX(0, fNhan - 10);
                END_IF
            END_IF
        70: (* đóng cửa lớp, mở ép vuông *)
            IF stVao.bPlateClosed AND stVao.bSqueezeOpen THEN
                nThaLop := 0;
                fTgLop := 0;
            END_IF
    END_CASE
    IF fTgLop > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 30;
        END_IF
    END_IF

    (* ==== Trạm pallet ==== *)
    fTgPal := fTgPal + fDt;
    CASE nPal OF
        0:  (* chờ pallet rỗng *)
            fTgPal := 0;
            fDich[3] := 0;
            IF stVao.bPalletOnHoist THEN
                nPal := 40;         (* pallet do người khác để lại: đưa ra *)
            ELSIF stVao.bPalletWaiting AND nCap = 0 THEN
                nPal := 10;
            END_IF
        10: (* đưa pallet vào bàn nâng *)
            IF bDangChay[3] THEN
                fTgPal := 0;
            END_IF
            IF stVao.bPalletOnHoist THEN
                nLop := 0;
                nSoLop := nLopDat;
                fCaoBao := stCongThuc.fBagHeight;
                fHaThem := 0;
                fDich[3] := NANG_CUOI - CAO_PALLET - KHE_HO;
                nPal := 20;
                fTgPal := 0;
            END_IF
        20: (* nâng pallet *)
            IF bDangChay[3] THEN
                fTgPal := 0;
            END_IF
            IF nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3] - fDich[3]) < SAI_SO THEN
                nPal := 30;
                fTgPal := 0;
            END_IF
        30: (* đang xếp bao; trạm thả lớp điều khiển bàn nâng *)
            fTgPal := 0;
            IF nLop >= nSoLop AND (nThaLop = 70 OR nThaLop <= 20) THEN
                nPal := 40;
            END_IF
        40: (* hạ pallet đầy *)
            fDich[3] := 0;
            IF bDangChay[3] THEN
                fTgPal := 0;
            END_IF
            IF nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3]) < SAI_SO THEN
                nPal := 50;
                fTgPal := 0;
            END_IF
        50: (* chờ băng ra trống *)
            fTgPal := 0;
            IF stVao.bOutfeedFree THEN
                bDangRa := FALSE;
                nPal := 60;
            END_IF
        60: (* đưa pallet đầy ra *)
            IF NOT stVao.bOutfeedFree THEN
                bDangRa := TRUE;
            END_IF
            IF bDangRa THEN
                fTgPal := 0;
                IF stVao.bOutfeedFree AND NOT stVao.bPalletOnHoist THEN
                    nPalXong := nPalXong + 1;
                    nLop := 0;
                    nPal := 0;
                END_IF
            END_IF
    END_CASE
    IF fTgPal > QUA_GIO THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 40;
        END_IF
    END_IF

    (* ==== Cấp pallet rỗng tới vị trí chờ ==== *)
    fTgCap := fTgCap + fDt;
    CASE nCap OF
        0:
            fTgCap := 0;
            IF NOT stVao.bPalletWaiting AND stVao.bPalletStock AND nPal <> 10 THEN
                nCap := 1;
            END_IF
        1:
            IF fTgCap > TG_NHA THEN
                nCap := 2;
                fTgCap := 0;
            END_IF
        2:
            IF stVao.bPalletWaiting THEN
                nCap := 0;
            ELSIF fTgCap > QUA_GIO THEN
                nCap := 0;          (* lần chạy sau sẽ nhả pallet khác *)
                bChay := FALSE;
                IF nLoi = 0 THEN
                    nLoi := 40;
                END_IF
            END_IF
    END_CASE
END_IF

(* ---- Tín hiệu ra ---- *)
bBangEp := bChay AND NOT (stVao.bBagPress AND bTrongVung);
bVaoBan := nPal = 10 AND nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3]) < SAI_SO;
stRa.bBagRequest := bBangEp;
stRa.bInfeedBelt := bBangEp;
stRa.bPressBelt := bBangEp;
stRa.bTurnBelt := bChay AND (nXoay = 0 OR nXoay = 50);
stRa.bRowBelt := bChay AND (nHangDay = 0 OR nHangDay = 50);
stRa.bClampClose := bKep;
stRa.bPusherDown := bHaDay;
stRa.bSqueezeClose := bEpVuong;
stRa.bPressDown := bNen;
stRa.bPlateOpen := bMoCua;
stRa.bPalletRelease := bChay AND nCap = 1;
stRa.bPalletBelt := bChay AND (nCap = 2 OR bVaoBan);
stRa.bHoistRollers := bChay AND (nPal = 60 OR bVaoBan);
stRa.bOutfeed := bChay;
stRa.bLampGreen := bChay;
stRa.bLampRed := nLoi <> 0;

IF bChay THEN
    stTrangThai.nRunning := 1;
ELSE
    stTrangThai.nRunning := 0;
END_IF
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepTurn := nXoay;
stTrangThai.nStepRow := nHangDay;
stTrangThai.nStepLayer := nThaLop;
stTrangThai.nStepPallet := nPal;
stTrangThai.nBags := nBao;
stTrangThai.nRows := nHang;
stTrangThai.nLayers := nLop;
stTrangThai.nPallets := nPalXong;
