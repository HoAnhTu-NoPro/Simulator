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
        fCaoChai := 0;
        bChanVao := FALSE;
        bChanRa := FALSE;
        bVanHut := FALSE;
        bVanRot := FALSE;
        bChanTruoc := FALSE;
        bChanSau := FALSE;
        bKep := FALSE;
        bChanKiem := FALSE;
        bGat := FALSE;
        bCapNuoc := FALSE;
        nRot := 0;
        fTgRot := 0;
        fTgDu := 0;
        fTgTrong := 0;
        fTgDo := 0;
        fTgXep := 0;
        fTgCho := 0;
        bDuMe := FALSE;
        bDaRot := FALSE;
        bTacVoi := FALSE;
        fTiLe := 0;
        nBom := 0;
        fTgBom := 0;
        nNap := 0;
        fTgNap := 0;
        fTgThay := 0;
        fTgHetNap := 0;
        bDuLuc := FALSE;
        nLong := 0;
        nKiem := 0;
        fTgKiem := 0;
        bTrenDuong := FALSE;
        fTgDuong := 0;
        bSaiCan := FALSE;
        bSaiNap := FALSE;
        nSaiCan := 0;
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
        fCaoChai := stCongThuc.fBottleH;
    END_IF
    fTgRot := 0;
    fTgTrong := 0;
    fTgDo := 0;
    fTgXep := 0;
    fTgBom := 0;
    fTgNap := 0;
    fTgHetNap := 0;
    fTgKiem := 0;
    fTgDuong := 0;
    IF nBom = 0 THEN
        fDich[1] := fViTri[1];      (* van chuyển xong rồi pít tông mới được chạy *)
    END_IF
    IF nRot = 60 THEN
        (* Bơm và vòi đã dừng giữa đường, tính lại để cùng tới nơi *)
        fTiLe := LIMIT(0.05, (fViTri[2] - fDich[2]) / MAX(fViTri[1], 1), 3);
    END_IF
END_IF
IF bChay AND NOT bIoOk THEN
    nLoi := 4;          (* cảm biến của module mất kết nối đứng yên ở giá trị cũ *)
    bChay := FALSE;
END_IF
IF bChay AND NOT (bSanSang[1] AND bSanSang[2] AND bSanSang[3]) THEN
    nLoi := 3;
    bChay := FALSE;
END_IF
IF nKiem = 30 AND NOT stVao.bCheckBottle THEN
    (* Chai đạt vừa rời cân, kể cả khi băng đang trôi sau lệnh dừng: chặn tì vào thân chai rồi lọt vào ngay sau nó,
       nếu không chai thứ hai sẽ đi qua mà chưa được cân *)
    bChanKiem := FALSE;
    nDat := nDat + 1;
    nSaiCan := 0;
    nKiem := 40;
    fTgKiem := 0;
END_IF
IF bChay AND ABS(stCongThuc.fBottleH - fCaoChai) > 0.01 THEN
    nLoi := 18;
    bChay := FALSE;
END_IF

IF bChay THEN
    FOR i := 1 TO 3 DO
        bToi[i] := nYen[i] >= CHU_KY_YEN AND ABS(fViTri[i] - fDich[i]) < SAI_SO;
    END_FOR

    (* ===== Trạm rót ===== *)
    bDu4 := stVao.bNeck1 AND stVao.bNeck2 AND stVao.bNeck3 AND stVao.bNeck4;
    bTrong4 := NOT (stVao.bNeck1 OR stVao.bNeck2 OR stVao.bNeck3 OR stVao.bNeck4);
    bBoMe := FALSE;
    fVoiCao := MAX(CAO_VOI - fCaoChai - HO_VOI, 0);
    fTgRot := fTgRot + fDt;
    IF bDangChay[1] OR bDangChay[2] THEN
        fTgRot := 0;
    END_IF
    bBangSau := nKiem <> 0 AND nKiem <> 45 AND nKiem <> 50;
    IF stVao.bQueue THEN
        fTgCho := 0;
    ELSIF bBangSau THEN
        fTgCho := fTgCho + fDt;
    END_IF

    CASE nRot OF
        0:  (* nâng vòi; không biết chai đứng sẵn có gì bên trong nên thả hết ra *)
            fDich[2] := fVoiCao;
            IF bToi[2] AND ABS(fViTri[2] - fVoiCao) < 0.5 THEN
                bDuMe := FALSE;
                nRot := 90;
                fTgRot := 0;
            END_IF
        10: (* chờ đủ 4 chai *)
            fTgRot := 0;
            bChanVao := TRUE;
            IF bDu4 THEN
                fTgDu := fTgDu + fDt;
            ELSE
                fTgDu := 0;
            END_IF
            IF stVao.bInNeck AND NOT bDu4 THEN
                fTgXep := fTgXep + fDt;
            ELSE
                fTgXep := 0;
            END_IF
            IF fTgDu > 30 / stCongThuc.fBeltVel + 0.05 THEN
                bChanVao := FALSE;
                nRot := 20;
                fTgDu := 0;
                fTgXep := 0;
            ELSIF fTgXep > TG_XEP THEN
                nLoi := 12;
            END_IF
        20: (* đóng chặn vào, chai thứ năm bị giữ lại *)
            IF stVao.bGateInShut THEN
                nRot := 30;
                fTgRot := 0;
            END_IF
        30: (* dừng băng rồi mới hạ vòi *)
            IF fTgRot > TG_DUNG_BANG THEN
                fTgRot := 0;
                IF bDu4 THEN
                    bDaRot := FALSE;
                    fDich[2] := CAO_VOI - DAY_CHAI - stCongThuc.fDipGap;
                    nRot := 40;
                ELSE
                    nRot := 10;
                END_IF
            END_IF
        40: (* hạ vòi xuống đáy chai *)
            IF NOT bDu4 THEN
                bBoMe := TRUE;
            ELSIF bToi[2] THEN
                nRot := 50;
                fTgRot := 0;
            END_IF
        50: (* chờ bơm hút xong, mở van rót *)
            IF nBom <> 40 THEN
                fTgRot := 0;
            END_IF
            IF NOT bDu4 THEN
                bBoMe := TRUE;
            ELSIF nBom = 40 THEN
                bVanRot := TRUE;
                IF stVao.bOutletOpen THEN
                    (* Vòi dâng nhanh bằng mức nước, cùng đi và cùng tới với pít tông *)
                    fDich[1] := 0;
                    fDich[2] := MAX(fViTri[2] - fViTri[1] * ML_PIT_TONG / ML_CHAI, fVoiCao);
                    fTiLe := LIMIT(0.05, (fViTri[2] - fDich[2]) / MAX(fViTri[1], 1), 3);
                    bDaRot := TRUE;
                    bDuMe := TRUE;
                    nBom := 50;
                    nRot := 60;
                    fTgRot := 0;
                END_IF
            END_IF
        60: (* rót và dâng vòi *)
            IF stVao.bPressureHigh THEN
                bTacVoi := TRUE;
            END_IF
            IF NOT bDu4 THEN
                bBoMe := TRUE;
            ELSIF bToi[1] AND bToi[2] THEN
                bVanRot := FALSE;
                nBom := 60;
                fTgBom := 0;
                nRot := 70;
                fTgRot := 0;
            END_IF
        70: (* đóng van rót rồi mới nâng vòi *)
            IF stVao.bOutletShut THEN
                fDich[2] := fVoiCao;
                nRot := 80;
                fTgRot := 0;
            END_IF
        80: (* nâng vòi khỏi chai *)
            IF bToi[2] THEN
                IF bDaRot THEN
                    nRot := 90;
                ELSE
                    nRot := 10;
                END_IF
                fTgRot := 0;
                IF bTacVoi THEN
                    bTacVoi := FALSE;
                    nLoi := 14;
                END_IF
            END_IF
        90: (* chờ chỗ cho 4 chai ở băng sau *)
            fTgRot := 0;
            fTgTrong := 0;
            IF fTgCho > 400 / stCongThuc.fLineVel THEN
                bChanRa := TRUE;
                nRot := 100;
            END_IF
        100: (* thả 4 chai ra; băng sau chậm thì các mắt thần nhìn lọt giữa hai cổ chai lâu hơn *)
            IF bTrong4 AND bBangSau THEN
                fTgTrong := fTgTrong + fDt;
            ELSE
                fTgTrong := 0;
            END_IF
            IF fTgTrong > 90 / MIN(stCongThuc.fBeltVel, stCongThuc.fLineVel) + 0.1 THEN
                bChanRa := FALSE;
                nRot := 110;
                fTgRot := 0;
            END_IF
        110: (* đóng chặn ra *)
            IF stVao.bGateOutShut THEN
                IF bDuMe THEN
                    nDaRot := nDaRot + 4;
                END_IF
                fTgCho := 0;
                fTgDu := 0;
                fTgXep := 0;
                nRot := 10;
                fTgRot := 0;
            END_IF
    END_CASE
    IF bBoMe THEN
        (* Các chai còn lại được thả ra như đang có, nước còn trong bơm trả về thùng *)
        bVanRot := FALSE;
        bDuMe := FALSE;
        nBom := 0;
        fTgBom := 0;
        nRot := 70;
        fTgRot := 0;
        nLoi := 13;
    END_IF

    (* Thân chai đi qua mắt thần mà không có cổ chai: chai đổ *)
    IF NOT stVao.bInLow OR stVao.bInNeck THEN
        fTgDo := 0;
    ELSIF nRot = 10 OR nRot = 20 OR nRot = 100 OR nRot = 110 THEN
        fTgDo := fTgDo + fDt;
        IF fTgDo > 100 / stCongThuc.fBeltVel + 0.25 AND nLoi = 0 THEN
            nLoi := 11;
        END_IF
    END_IF
    IF fTgRot > QUA_GIO AND nLoi = 0 THEN
        nLoi := 15;
    END_IF

    (* ===== Bơm và thùng chứa ===== *)
    fTgBom := fTgBom + fDt;
    IF bDangChay[1] THEN
        fTgBom := 0;
    END_IF
    CASE nBom OF
        0:  (* mở van về thùng *)
            bVanRot := FALSE;
            bVanHut := TRUE;
            IF stVao.bSuctionOpen AND stVao.bOutletShut THEN
                fDich[1] := 0;
                nBom := 5;
                fTgBom := 0;
            END_IF
        5:  (* trả nước thừa về thùng *)
            IF bToi[1] AND fViTri[1] < 0.5 THEN
                nBom := 10;
                fTgBom := 0;
            END_IF
        10: (* mở van hút, chờ thùng đủ nước *)
            bVanHut := TRUE;
            IF stCongThuc.fVolume > ML_CHAI * (fCaoChai - VAI_CHAI - DAY_CHAI) + ML_VAI THEN
                IF nLoi = 0 THEN
                    nLoi := 10;
                END_IF
            ELSIF stVao.bSuctionOpen AND stVao.bOutletShut AND stVao.bTankLow THEN
                fDich[1] := stCongThuc.fVolume * stCongThuc.fTrim / 100 / ML_PIT_TONG;
                nBom := 20;
                fTgBom := 0;
            END_IF
        20: (* hút *)
            IF bToi[1] THEN
                bVanHut := FALSE;
                nBom := 30;
                fTgBom := 0;
            END_IF
        30: (* đóng van hút *)
            IF stVao.bSuctionShut THEN
                nBom := 40;
                fTgBom := 0;
            END_IF
        40, 50: (* trạm rót cho bơm đi tiếp *)
            fTgBom := 0;
        60: (* chờ van rót đóng *)
            IF stVao.bOutletShut THEN
                nBom := 10;
                fTgBom := 0;
            END_IF
    END_CASE
    IF fTgBom > QUA_GIO AND nLoi = 0 THEN
        IF nBom = 10 AND NOT stVao.bTankLow THEN
            nLoi := 17;
        ELSE
            nLoi := 16;
        END_IF
    END_IF
    IF stVao.bTankHigh THEN
        bCapNuoc := FALSE;
    ELSIF NOT stVao.bTankLow THEN
        bCapNuoc := TRUE;
    END_IF

    (* ===== Trạm đóng nắp ===== *)
    fSietThap := CAO_SIET - fCaoChai - CAO_NAP;
    fTgNap := fTgNap + fDt;
    IF bDangChay[3] THEN
        fTgNap := 0;
    END_IF
    CASE nNap OF
        0:  (* nâng đầu siết *)
            fDich[3] := fSietThap - HO_SIET;
            bKep := FALSE;
            bChanTruoc := FALSE;
            bChanSau := FALSE;
            IF bToi[3] AND ABS(fViTri[3] - fSietThap + HO_SIET) < 0.5 AND fTgNap > TG_DUNG_BANG AND stVao.bCapOutShut THEN
                nNap := 10;
                fTgNap := 0;
                fTgThay := 0;
                fTgHetNap := 0;
            END_IF
        10: (* chờ chai; chặn trước chỉ mở khi có nắp ở miệng máng, chai đi qua tự lấy nắp *)
            IF NOT (bChanTruoc AND stVao.bQueue) THEN
                fTgNap := 0;
            END_IF
            IF stVao.bCapBottle THEN
                IF bBangSau THEN
                    fTgThay := fTgThay + fDt;
                END_IF
            ELSE
                fTgThay := 0;
                IF stVao.bCapReady THEN
                    bChanTruoc := TRUE;
                END_IF
            END_IF
            IF bChanTruoc OR stVao.bCapReady OR stVao.bCapBottle THEN
                fTgHetNap := 0;
            ELSE
                fTgHetNap := fTgHetNap + fDt;
            END_IF
            IF fTgThay > 20 / stCongThuc.fLineVel + 0.05 THEN
                bChanTruoc := FALSE;
                bKep := TRUE;
                nNap := 20;
                fTgNap := 0;
                fTgThay := 0;
                fTgHetNap := 0;
            ELSIF fTgHetNap > TG_HET_NAP AND nLoi = 0 THEN
                nLoi := 20;
            END_IF
        20: (* đóng chặn trước, kẹp chai *)
            IF stVao.bCapInShut AND stVao.bClampShut THEN
                fDich[3] := fSietThap;
                nNap := 30;
                fTgNap := 0;
            END_IF
        30: (* hạ đầu siết *)
            IF bToi[3] THEN
                nNap := 40;
                fTgNap := 0;
            END_IF
        40: (* siết nắp *)
            bDuLuc := stVao.bTorqueOk;
            IF bDuLuc OR fTgNap > TG_SIET THEN
                fDich[3] := fSietThap - HO_SIET;
                nNap := 50;
                fTgNap := 0;
            END_IF
        50: (* nâng lên rồi nhả kẹp *)
            IF fViTri[3] < fSietThap - DA_NANG THEN
                bKep := FALSE;
            END_IF
            IF bToi[3] THEN
                nNap := 60;
                fTgNap := 0;
            END_IF
        60: (* mỗi lần chỉ một chai sang trạm kiểm tra *)
            fTgNap := 0;
            IF nKiem = 10 AND NOT bTrenDuong THEN
                bTrenDuong := TRUE;
                fTgDuong := 0;
                bChanSau := TRUE;
                nNap := 70;
            END_IF
        70: (* thả chai; chặn tì vào thân chai rồi lọt vào ngay sau nó *)
            IF NOT stVao.bCapBottle THEN
                bChanSau := FALSE;
                nNap := 80;
                fTgNap := 0;
            END_IF
        80: (* đóng chặn sau *)
            IF stVao.bCapOutShut THEN
                nNap := 10;
                fTgNap := 0;
                fTgThay := 0;
                fTgHetNap := 0;
                IF bDuLuc THEN
                    nDaSiet := nDaSiet + 1;
                    nLong := 0;
                ELSE
                    nLong := nLong + 1;
                    IF nLong >= 3 THEN
                        nLong := 0;
                        IF nLoi = 0 THEN
                            nLoi := 22;
                        END_IF
                    END_IF
                END_IF
            END_IF
    END_CASE
    IF fTgNap > QUA_GIO AND nLoi = 0 THEN
        nLoi := 21;
    END_IF

    (* ===== Trạm kiểm tra ===== *)
    fTgKiem := fTgKiem + fDt;
    CASE nKiem OF
        0:  (* rút tay gạt *)
            bGat := FALSE;
            bChanKiem := FALSE;
            IF stVao.bPusherBack THEN
                bTrenDuong := FALSE;
                nKiem := 10;
                fTgKiem := 0;
            END_IF
        10: (* chờ chai *)
            IF stVao.bCheckBottle THEN
                IF fTgKiem > 20 / stCongThuc.fLineVel + 0.05 THEN
                    nKiem := 20;
                    fTgKiem := 0;
                END_IF
            ELSE
                fTgKiem := 0;
                IF bTrenDuong THEN
                    fTgDuong := fTgDuong + fDt;
                    IF fTgDuong > QUA_GIO THEN
                        bTrenDuong := FALSE;    (* người vận hành phải xem lại, sau đó dây chuyền chạy tiếp *)
                        IF nLoi = 0 THEN
                            nLoi := 30;
                        END_IF
                    END_IF
                END_IF
            END_IF
        20: (* cân và soi nắp *)
            IF fTgKiem > TG_CAN THEN
                bSaiCan := NOT stVao.bWeightOk;
                bSaiNap := NOT stVao.bCapOk;
                fTgKiem := 0;
                IF bSaiCan OR bSaiNap THEN
                    nKiem := 45;
                ELSE
                    bChanKiem := TRUE;
                    nKiem := 30;
                END_IF
            END_IF
        30: (* thả chai đạt, xem phần ngay trên *)
            ;
        40: (* đóng chặn, chờ chai đi khỏi *)
            IF fTgKiem > 90 / stCongThuc.fLineVel + 0.1 THEN
                bTrenDuong := FALSE;
                nKiem := 10;
                fTgKiem := 0;
            END_IF
        45: (* dừng băng sau, để chai đứng sau không chạy vào tay gạt *)
            IF fTgKiem > TG_DUNG_BANG THEN
                bGat := TRUE;
                nKiem := 50;
                fTgKiem := 0;
            END_IF
        50: (* gạt chai lỗi vào thùng *)
            IF NOT stVao.bCheckBottle AND stVao.bPusherOut THEN
                nKiem := 0;
                fTgKiem := 0;
                IF bSaiCan THEN
                    nLoaiCan := nLoaiCan + 1;
                    nSaiCan := nSaiCan + 1;
                    IF nSaiCan >= 5 THEN
                        nSaiCan := 0;
                        IF nLoi = 0 THEN
                            nLoi := 32;
                        END_IF
                    END_IF
                ELSE
                    nLoaiNap := nLoaiNap + 1;
                END_IF
            END_IF
    END_CASE
    IF fTgKiem > QUA_GIO AND nLoi = 0 THEN
        nLoi := 31;
    END_IF

    IF nLoi <> 0 THEN
        bChay := FALSE;
    END_IF
END_IF

(* ===== Trục ===== *)
IF nBom = 50 THEN
    fTocDo[1] := stCongThuc.fFillFlow / ML_PIT_TONG;
ELSE
    fTocDo[1] := stCongThuc.fSuckFlow / ML_PIT_TONG;
END_IF
fGiaToc[1] := stCongThuc.fPumpAcc;
IF nRot = 60 THEN
    fTocDo[2] := fTocDo[1] * fTiLe;
    fGiaToc[2] := fGiaToc[1] * fTiLe;
ELSE
    fTocDo[2] := stCongThuc.fNozzleVel;
    fGiaToc[2] := stCongThuc.fNozzleAcc;
END_IF
fTocDo[3] := stCongThuc.fHeadVel;
fGiaToc[3] := stCongThuc.fHeadAcc;

(* ===== Tín hiệu ra ===== *)
stRa.bFillBelt := bChay AND (nRot = 10 OR nRot = 20 OR nRot = 100 OR nRot = 110);
stRa.bGateIn := bChanVao;
stRa.bGateOut := bChanRa;
stRa.bSuction := bVanHut;
stRa.bOutlet := bVanRot;
stRa.bTankFill := bChay AND bCapNuoc;
stRa.bLineBelt := bChay AND nKiem <> 0 AND nKiem <> 45 AND nKiem <> 50;
stRa.bCapIn := bChanTruoc;
stRa.bCapOut := bChanSau;
stRa.bClamp := bKep;
stRa.bSpin := bChay AND (nNap = 30 OR nNap = 40);
stRa.bCheckOut := bChanKiem;
stRa.bPusher := bGat;

stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepFill := nRot;
stTrangThai.nStepPump := nBom;
stTrangThai.nStepCap := nNap;
stTrangThai.nStepCheck := nKiem;
stTrangThai.nFilled := nDaRot;
stTrangThai.nCapped := nDaSiet;
stTrangThai.nGood := nDat;
stTrangThai.nBadWeight := nLoaiCan;
stTrangThai.nBadCap := nLoaiNap;
