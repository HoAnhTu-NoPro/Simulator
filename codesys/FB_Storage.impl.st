FOR i := 1 TO 3 DO
    IF bDangChay[i] THEN
        nYen[i] := 0;
    ELSIF nYen[i] < CHU_KY_YEN THEN
        nYen[i] := nYen[i] + 1;
    END_IF
END_FOR

(* ===== Lỗi và nút bấm ===== *)
bVuaChay := FALSE;
IF stVao.bReset AND stVao.bEstopOk AND stVao.bMachineOk THEN
    nLoi := 0;
    IF bLamMoi THEN
        (* Kho đã được dọn: làm lại từ đầu, chỉ giữ các bộ đếm tổng *)
        bLamMoi := FALSE;
        bDaBatDau := FALSE;
        bChay := FALSE;
        FOR i := 1 TO 3 DO
            fDich[i] := 0;
        END_FOR
        FOR i := 1 TO 76 DO
            aLoai[i] := 0;
            aSo[i] := 0;
        END_FOR
        FOR i := 1 TO 4 DO
            aDem[i] := 0;
        END_FOR
        nBuoc := 0;
        fTg := 0;
        nLenh := 0;
        nTu := 0;
        nDen := 0;
        nHang := 0;
        nSoHang := 0;
        nSoMoi := 1;
        fDay := 0;
        fTam := 0;
        bDaThu := FALSE;
        nVe := 0;
        bVuaCat := FALSE;
        nBuocNhap := 0;
        fTgNhap := 0;
        fThay := 0;
        nMa := 0;
        bRoi := FALSE;
        nBuocXuat := 0;
        fTgXuat := 0;
        fTgCuoi := 0;
        bQua := FALSE;
        bDangDat := FALSE;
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
    bVuaChay := TRUE;
    IF NOT bDaBatDau THEN
        bDaBatDau := TRUE;
        FOR i := 1 TO 3 DO
            fDich[i] := fViTri[i];
        END_FOR
        nBuoc := 5;
    END_IF
    fTg := 0;
    fTgNhap := 0;
    fTgXuat := 0;
    fTgCuoi := 0;
END_IF
IF bChay AND NOT bIoOk THEN
    bChay := FALSE;     (* cảm biến của module mất kết nối đứng yên ở giá trị cũ *)
    nLoi := 4;
END_IF
IF bChay AND NOT (bSanSang[1] AND bSanSang[2] AND bSanSang[3]) THEN
    bChay := FALSE;
    nLoi := 3;
END_IF

nNham := 0;
bTimO := FALSE;
IF bChay AND NOT (stCongThuc.fFirstX + 9.0 * stCongThuc.fPitchX <= X_CUOI
    AND stCongThuc.fFirstZ - HA_DUOI >= 0
    AND stCongThuc.fStationZ - HA_DUOI >= 0
    AND stCongThuc.fFirstZ + 5.0 * stCongThuc.fPitchZ + NANG_LEN <= Z_CUOI) THEN
    bChay := FALSE;
    nLoi := 12;
ELSIF bVuaChay THEN
    (* Càng chưa thò ra thì chạy lại tới chỗ làm, vì vị trí có thể vừa được dạy lại *)
    CASE nBuoc OF
        10, 20:
            nBuoc := 10;
            nNham := 1;
        60, 70:
            nBuoc := 60;
            nNham := 2;
        105, 110:
            nBuoc := 105;
            nNham := 3;
    END_CASE
END_IF

IF bChay THEN
    IF bDangChay[1] OR bDangChay[2] OR bDangChay[3] THEN
        fTg := 0;
    ELSE
        fTg := fTg + fDt;
    END_IF
    (* Khi cẩu chạy: càng ở giữa, không có gì nhô ra, thùng vẫn còn trên càng *)
    CASE nBuoc OF
        0, 10, 60, 105, 200, 210:
            IF NOT stVao.bForkCentred THEN
                nLoi := 20;
            ELSIF NOT stVao.bCarriageClear THEN
                nLoi := 26;
            ELSIF nHang <> 0 AND NOT stVao.bToteOnFork THEN
                nLoi := 25;
            ELSIF nHang = 0 AND stVao.bToteOnFork THEN
                nLoi := 24;
            END_IF
    END_CASE
    IF nLoi <> 0 THEN
        bChay := FALSE;
    END_IF
END_IF

(* Cẩu làm nốt chu kỳ này dù băng vừa báo lỗi *)
bCau := bChay;
(* Lần chạy đầu thu càng về giữa xong thì băng mới chạy, để thùng không đâm vào càng *)
IF bChay AND nBuoc <> 5 THEN
    (* ===== Băng nhập ===== *)
    fTgNhap := fTgNhap + fDt;
    IF stVao.bAtPickup THEN
        fThay := fThay + fDt;
    ELSE
        fThay := 0;
    END_IF
    CASE nBuocNhap OF
        0, 10:  (* chờ thùng, đưa thùng tới điểm lấy *)
            IF fThay >= CHO_CHAN THEN
                nMa := BOOL_TO_UINT(stVao.bCodeA) + 2 * BOOL_TO_UINT(stVao.bCodeB);
                nBuocNhap := 20;
            ELSIF nBuocNhap = 0 THEN
                fTgNhap := 0;
                IF stVao.bFeedReady THEN
                    bRoi := FALSE;
                    nBuocNhap := 10;
                END_IF
            ELSE
                IF NOT stVao.bFeedReady THEN
                    bRoi := TRUE;
                END_IF
                IF fTgNhap > GIO_NHAP THEN
                    bChay := FALSE;
                    nLoi := 30;
                END_IF
            END_IF
        20:     (* thùng chờ cẩu *)
            IF NOT stVao.bAtPickup THEN
                nBuocNhap := 0;     (* có người lấy mất *)
            END_IF
    END_CASE            (* 30: cẩu đang lấy, cẩu tự kết thúc bước này *)

    (* ===== Băng xuất ===== *)
    fTgXuat := fTgXuat + fDt;
    IF stVao.bAtExit OR nBuocXuat = 10 THEN
        fTgCuoi := 0;
    ELSE
        fTgCuoi := fTgCuoi + fDt;
    END_IF
    CASE nBuocXuat OF
        0:  (* sẵn sàng *)
            fTgXuat := 0;
            (* sau chỗ đặt có thể còn thùng nằm từ trước khi chạy *)
            IF (stVao.bAtDrop OR stVao.bOutPassed) AND NOT bDangDat THEN
                bQua := FALSE;
                nBuocXuat := 10;
            END_IF
        10: (* đưa thùng sang đoạn băng sau *)
            IF stVao.bOutPassed THEN
                bQua := TRUE;
            END_IF
            IF bQua AND NOT stVao.bAtDrop AND NOT stVao.bOutPassed THEN
                nBuocXuat := 0;
            ELSIF fTgXuat > GIO_XUAT THEN
                IF bQua AND NOT stVao.bAtDrop THEN
                    nBuocXuat := 20;
                    fTgXuat := 0;
                ELSE
                    bChay := FALSE;
                    IF nLoi = 0 THEN
                        nLoi := 41;
                    END_IF
                END_IF
            END_IF
        20: (* đầy, chờ người lấy bớt *)
            IF NOT stVao.bOutPassed THEN
                nBuocXuat := 0;
            ELSIF fTgXuat > GIO_DAY THEN
                bChay := FALSE;
                IF nLoi = 0 THEN
                    nLoi := 40;
                END_IF
            END_IF
    END_CASE

END_IF

(* ===== Cẩu ===== *)
IF bCau THEN
    FOR i := 1 TO 3 DO
        bToi[i] := nYen[i] >= CHU_KY_YEN AND ABS(fViTri[i] - fDich[i]) < SAI_SO;
    END_FOR
    bTaiCho := bToi[1] AND bToi[2];
    bDaNhin := bTaiCho AND fTg >= CHO_NHIN;
    nTon := aDem[1] + aDem[2] + aDem[3] + aDem[4];
    nSai := 0;
    IF fTam > 0 THEN
        bMat := stVao.bBinFar;
    ELSE
        bMat := stVao.bBinNear;
    END_IF

    CASE nBuoc OF
        0:  (* chọn việc: nhập và xuất xen kẽ, để một chuyến cất rồi lấy luôn *)
            bDaThu := FALSE;
            nXuat := 0;
            IF nBuocXuat <> 20 THEN
                (* Ô phải xuất: thùng lạ trước, rồi thùng nhập sớm nhất của loại đang nhiều hơn mức giữ lại.
                   Kho đầy thì thùng sớm nhất của mọi loại. *)
                bDay := nTon >= SO_O;
                bNhieu[1] := UINT_TO_LREAL(aDem[1]) > stCongThuc.fTargetA;
                bNhieu[2] := UINT_TO_LREAL(aDem[2]) > stCongThuc.fTargetB;
                bNhieu[3] := UINT_TO_LREAL(aDem[3]) > stCongThuc.fTargetC;
                bNhieu[4] := aDem[4] > 0;
                IF bDay OR bNhieu[1] OR bNhieu[2] OR bNhieu[3] OR bNhieu[4] THEN
                    FOR i := 1 TO 76 DO
                        IF aLoai[i] <> 0 THEN
                            IF bDay OR bNhieu[aLoai[i]] THEN
                                IF nXuat = 0 THEN
                                    nXuat := i;
                                ELSIF aSo[i] < aSo[nXuat] THEN
                                    nXuat := i;
                                END_IF
                            END_IF
                        END_IF
                    END_FOR
                END_IF
            END_IF
            nTu := 0;
            nLenh := 0;
            IF nBuocNhap = 20 AND ((nMa = 0 AND nBuocXuat <> 20) OR (nMa <> 0 AND nTon < SO_O)) AND NOT (bVuaCat AND nXuat > 0) THEN
                IF nMa = 0 THEN
                    nLenh := 4;
                ELSE
                    nLenh := 1;
                END_IF
                nBuoc := 10;
                fTg := 0;
            ELSIF nXuat > 0 THEN
                nTu := nXuat;
                IF bVuaCat THEN
                    nLenh := 3;
                ELSE
                    nLenh := 2;
                END_IF
                nBuoc := 10;
                fTg := 0;
            END_IF
            nNham := 1;     (* không có việc thì chờ ở băng nhập *)
        5:  (* lần chạy đầu: thu càng về trước đã *)
            fDich[3] := 0;
            IF bToi[3] THEN
                IF NOT stVao.bForkCentred THEN
                    nSai := 20;
                ELSIF NOT stVao.bCarriageClear THEN
                    nSai := 26;
                ELSIF stVao.bToteOnFork THEN
                    nHang := LA;    (* không rõ từ đâu: đưa ra ngoài *)
                    nSoHang := 0;
                    nDen := 0;
                    nLenh := 4;
                    nNham := 2;
                    nBuoc := 60;
                    fTg := 0;
                ELSE
                    nBuoc := 0;
                    fTg := 0;
                END_IF
            END_IF
        10: (* chạy tới chỗ lấy *)
            IF bDaNhin THEN
                nBuoc := 20;
            END_IF
        20: (* dò thùng cần lấy *)
            IF NOT stVao.bAtColumn OR NOT stVao.bLevelLow THEN
                nSai := 22;
            ELSIF nTu = 0 THEN
                IF nBuocNhap = 20 THEN
                    nBuocNhap := 30;
                    fDich[3] := fTam;
                    nBuoc := 30;
                ELSE
                    nBuoc := 0;
                END_IF
                fTg := 0;
            ELSIF bMat THEN
                bDaThu := FALSE;
                fDich[3] := fTam;
                nBuoc := 30;
                fTg := 0;
            ELSIF NOT bDaThu THEN
                nVe := 10;
                nLenh := 5;
                fDich[1] := X_THU;
                fDich[2] := Z_THU;
                nBuoc := 200;
                fTg := 0;
            ELSE
                (* mắt thần tốt mà ô trống: sửa sơ đồ *)
                aDem[aLoai[nTu]] := aDem[aLoai[nTu]] - 1;
                aLoai[nTu] := 0;
                nLech := nLech + 1;
                bVuaCat := FALSE;
                nBuoc := 0;
                fTg := 0;
            END_IF
        30: (* thò càng xuống dưới thùng *)
            IF bToi[3] THEN
                IF stVao.bForkCentred THEN
                    nSai := 21;
                ELSE
                    fDich[2] := fDay + NANG_LEN;
                    nBuoc := 40;
                    fTg := 0;
                END_IF
            END_IF
        40: (* nâng thùng *)
            IF bToi[2] THEN
                IF NOT stVao.bLevelHigh THEN
                    nSai := 22;
                ELSIF stVao.bToteOnFork THEN
                    fDich[3] := 0;
                    nBuoc := 50;
                    fTg := 0;
                ELSIF fTg > CHO_CB THEN
                    (* lần chạy sau hạ xuống lại, phòng khi có thùng mà cảm biến hỏng *)
                    fDich[2] := fDay - HA_DUOI;
                    nBuoc := 45;
                    bChay := FALSE;
                    IF nLoi = 0 THEN
                        nLoi := 23;
                    END_IF
                END_IF
            END_IF
        45: (* hạ lại chỗ cũ *)
            IF bToi[2] THEN
                IF stVao.bToteOnFork THEN
                    nSai := 24;
                ELSE
                    fDich[3] := 0;
                    nBuoc := 47;
                    fTg := 0;
                END_IF
            END_IF
        47: (* thu càng không *)
            IF bToi[3] THEN
                IF NOT stVao.bForkCentred THEN
                    nSai := 20;
                ELSE
                    IF nTu = 0 THEN
                        nBuocNhap := 0;
                    END_IF
                    nBuoc := 0;
                    fTg := 0;
                END_IF
            END_IF
        50: (* thu càng cùng thùng *)
            IF bToi[3] THEN
                IF NOT stVao.bForkCentred THEN
                    nSai := 20;
                ELSIF NOT stVao.bCarriageClear THEN
                    nSai := 26;
                ELSIF NOT stVao.bToteOnFork THEN
                    nSai := 25;
                ELSIF nTu = 0 AND stVao.bAtPickup THEN
                    nSai := 31;
                ELSE
                    nDen := 0;
                    bVuaCat := FALSE;
                    IF nTu > 0 THEN
                        nHang := aLoai[nTu];
                        nSoHang := aSo[nTu];
                        aDem[nHang] := aDem[nHang] - 1;
                        aLoai[nTu] := 0;
                        IF nLenh = 3 THEN
                            nKep := nKep + 1;
                        END_IF
                    ELSE
                        nBuocNhap := 0;
                        nSoHang := 0;
                        nHang := LA;
                        IF nMa <> 0 THEN
                            nHang := nMa;
                            nSoHang := nSoMoi;
                            nSoMoi := nSoMoi + 1;
                            bTimO := TRUE;
                        END_IF
                    END_IF
                    nNham := 2;
                    nBuoc := 60;
                    fTg := 0;
                END_IF
            END_IF
        60: (* mang thùng tới chỗ đặt *)
            IF bDaNhin THEN
                nBuoc := 70;
            END_IF
        70: (* dò ô trống *)
            IF NOT stVao.bAtColumn OR NOT stVao.bLevelHigh THEN
                nSai := 22;
            ELSIF nDen = 0 THEN
                (* chờ bao lâu thì phần băng xuất canh *)
                IF nBuocXuat = 0 AND NOT stVao.bAtDrop AND NOT stVao.bOutPassed THEN
                    bDangDat := TRUE;
                    fDich[3] := fTam;
                    nBuoc := 80;
                    fTg := 0;
                END_IF
            ELSIF NOT bMat THEN
                bDaThu := FALSE;
                fDich[3] := fTam;
                nBuoc := 80;
                fTg := 0;
            ELSIF NOT bDaThu THEN
                nVe := 60;
                nLenh := 5;
                fDich[1] := X_THU;
                fDich[2] := Z_THU;
                nBuoc := 200;
                fTg := 0;
            ELSE
                (* có người đã để thùng vào đây: ghi vào sơ đồ, tìm ô khác; mắt thần đã thử nên khỏi thử lại *)
                aLoai[nDen] := LA;
                aSo[nDen] := 0;
                aDem[LA] := aDem[LA] + 1;
                nLech := nLech + 1;
                bTimO := TRUE;
                nNham := 2;
                nBuoc := 60;
                fTg := 0;
            END_IF
        80: (* đưa thùng vào *)
            IF bToi[3] THEN
                IF stVao.bForkCentred THEN
                    nSai := 21;
                ELSE
                    fDich[2] := fDay - HA_DUOI;
                    nBuoc := 90;
                    fTg := 0;
                END_IF
            END_IF
        90: (* hạ thùng *)
            IF bToi[2] THEN
                IF NOT stVao.bLevelLow THEN
                    nSai := 22;
                ELSIF stVao.bToteOnFork THEN
                    nSai := 24;
                ELSE
                    IF nDen > 0 THEN
                        aLoai[nDen] := nHang;
                        aSo[nDen] := nSoHang;
                        aDem[nHang] := aDem[nHang] + 1;
                        nDaCat := nDaCat + 1;
                    ELSIF nHang = LA THEN
                        nTraRa := nTraRa + 1;
                    ELSE
                        nDaXuat := nDaXuat + 1;
                    END_IF
                    nHang := 0;
                    fDich[3] := 0;
                    nBuoc := 100;
                    fTg := 0;
                END_IF
            END_IF
        100: (* thu càng về *)
            IF bToi[3] THEN
                IF NOT stVao.bForkCentred THEN
                    nSai := 20;
                ELSIF NOT stVao.bCarriageClear THEN
                    nSai := 26;
                ELSIF nDen > 0 THEN
                    nBuoc := 110;
                    fTg := 0;
                ELSIF NOT stVao.bAtDrop THEN
                    nSai := 42;
                ELSE
                    bDangDat := FALSE;
                    nBuoc := 0;
                    fTg := 0;
                END_IF
            END_IF
        105: (* quay lại ô vừa cất *)
            IF bDaNhin THEN
                nBuoc := 110;
            END_IF
        110: (* dò thùng vừa cất *)
            IF fTg >= CHO_NHIN THEN
                IF bMat THEN
                    bVuaCat := TRUE;
                    nBuoc := 0;
                ELSIF NOT bDaThu THEN
                    nVe := 105;
                    nLenh := 5;
                    fDich[1] := X_THU;
                    fDich[2] := Z_THU;
                    nBuoc := 200;
                ELSE
                    aDem[aLoai[nDen]] := aDem[aLoai[nDen]] - 1;
                    aLoai[nDen] := 0;
                    nLech := nLech + 1;
                    nBuoc := 0;
                END_IF
                fTg := 0;
            END_IF
        200: (* thử mắt thần: phải thấy hai tấm thử *)
            IF bDaNhin THEN
                IF stVao.bBinFar AND stVao.bBinNear THEN
                    fDich[2] := Z_TRONG;
                    nBuoc := 210;
                    fTg := 0;
                ELSE
                    nSai := 27;
                END_IF
            END_IF
        210: (* cao hơn tấm thử thì phải không thấy gì *)
            IF bDaNhin THEN
                IF stVao.bBinFar OR stVao.bBinNear THEN
                    nSai := 28;
                ELSE
                    bDaThu := TRUE;
                    IF nVe = 10 THEN
                        nLenh := 2;
                        nNham := 1;
                    ELSIF nVe = 60 THEN
                        nLenh := 1;
                        nNham := 2;
                    ELSE
                        nLenh := 1;
                        nNham := 3;
                    END_IF
                    nBuoc := nVe;
                    fTg := 0;
                END_IF
            END_IF
    END_CASE
    IF nSai <> 0 AND fTg > CHO_CB THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := nSai;
        END_IF
    END_IF
    IF fTg > QUA_GIO AND NOT (bTaiCho AND bToi[3]) THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := 10;
        END_IF
    END_IF
END_IF

(* ===== Ô trống gần băng nhập nhất ===== *)
(* X và Z chạy cùng lúc nên trục chậm hơn quyết định thời gian; trục kia phân định khi bằng nhau *)
IF bTimO THEN
    nDen := 0;
    fNhat := 0;
    FOR i := 1 TO 76 DO
        IF aLoai[i] = 0 THEN
            IF i <= 60 THEN
                nCot := (i - 1) MOD 10;
                nTang := (i - 1) / 10;
            ELSE
                nCot := 2 + (i - 61) MOD 8;
                nTang := (i - 61) / 8;
            END_IF
            fX := INT_TO_LREAL(nCot) * stCongThuc.fPitchX / stCongThuc.fXVel;
            fZ := ABS(stCongThuc.fFirstZ + INT_TO_LREAL(nTang) * stCongThuc.fPitchZ - stCongThuc.fStationZ) / stCongThuc.fZVel;
            fGan := MAX(fX, fZ) + 0.1 * MIN(fX, fZ);
            IF nDen = 0 OR fGan < fNhat THEN
                nDen := i;
                fNhat := fGan;
            END_IF
        END_IF
    END_FOR
    IF nDen = 0 THEN
        nLenh := 4;
    END_IF
END_IF

(* ===== Đích của X và Z ===== *)
IF nNham <> 0 THEN
    IF nNham = 1 THEN
        nO := nTu;
        nCot := 0;      (* băng nhập trước cột 1 *)
    ELSE
        nO := nDen;
        nCot := 1;      (* băng xuất trước cột 2 *)
    END_IF
    fPhia := -1;
    fDay := stCongThuc.fStationZ;
    IF nO > 0 THEN
        IF nO <= 60 THEN
            fPhia := 1;
            nCot := (nO - 1) MOD 10;
            nTang := (nO - 1) / 10;
        ELSE
            nCot := 2 + (nO - 61) MOD 8;
            nTang := (nO - 61) / 8;
        END_IF
        fDay := stCongThuc.fFirstZ + INT_TO_LREAL(nTang) * stCongThuc.fPitchZ;
    END_IF
    fTam := fPhia * stCongThuc.fReach;
    fX := stCongThuc.fFirstX + INT_TO_LREAL(nCot) * stCongThuc.fPitchX;
    IF nNham = 2 THEN
        fZ := fDay + NANG_LEN;
    ELSE
        fZ := fDay - HA_DUOI;
    END_IF
    IF fX <> fDich[1] OR fZ <> fDich[2] THEN
        fDich[1] := fX;
        fDich[2] := fZ;
        fTg := 0;
    END_IF
END_IF

(* ===== Trục và tín hiệu ra ===== *)
fTocDo[1] := stCongThuc.fXVel;
fGiaToc[1] := stCongThuc.fXAcc;
fTocDo[2] := stCongThuc.fZVel;
fGiaToc[2] := stCongThuc.fZAcc;
fTocDo[3] := stCongThuc.fForkVel;
fGiaToc[3] := stCongThuc.fForkAcc;
bBang := bChay AND nBuoc <> 5;
stRa.bFeedBelt := bBang AND (NOT stVao.bFeedReady OR (nBuocNhap = 10 AND NOT bRoi));
stRa.bPickBelt := bBang AND nBuocNhap <= 10;
stRa.bDropBelt := bBang AND nBuocXuat = 10;
stRa.bExitBelt := bBang AND (nBuocXuat = 10 OR (NOT stVao.bAtExit AND fTgCuoi < GIO_CUOI));
stRa.bBeacon := bChay AND nBuoc <> 0;

nTon := aDem[1] + aDem[2] + aDem[3] + aDem[4];
stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepCrane := nBuoc;
stTrangThai.nStepJob := nLenh;
stTrangThai.nStepInfeed := nBuocNhap;
stTrangThai.nStepOutfeed := nBuocXuat;
stTrangThai.nStored := nDaCat;
stTrangThai.nRetrieved := nDaXuat;
stTrangThai.nStock := nTon;
stTrangThai.nDoubles := nKep;
stTrangThai.nReturned := nTraRa;
stTrangThai.nMismatches := nLech;
