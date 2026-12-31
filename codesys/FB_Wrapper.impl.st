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
            fTocDo[i] := 0;
            fGiaToc[i] := 0;
        END_FOR
        bMoKep := FALSE;
        bCat := FALSE;
        bGat := FALSE;
        nBang := 0;
        fTgBang := 0;
        nBuoc := 0;
        fTg := 0;
        fTgNang := 0;
        fChieu := 0;
        fGocPallet := 0;
        fGocBuoc := 0;
        fGocChay := 0;
        fCaoTai := 0;
        fChan := 0;
        fDinh := 0;
        fCho := 0;
        fQuanLai := 0;
        nBuocSau := 0;
        bThayDinh := FALSE;
        bCuoi := FALSE;
        bDaRa := FALSE;
        nBangRa := 0;
        fTgRa := 0;
        nHongLien := 0;
        nVong := 0;
    END_IF
END_IF
IF NOT stVao.bMachineOk THEN
    nLoi := 2;
    bLamMoi := bDaBatDau;
ELSIF nLoi = 2 AND NOT bDaBatDau THEN
    nLoi := 0;      (* chưa chạy gì thì không cần xóa lỗi *)
END_IF
IF NOT stVao.bMachineOk THEN
    (* Kẹp phải đóng để giữ đầu màng được xâu lại sau va chạm *)
    bMoKep := FALSE;
    bCat := FALSE;
    bGat := FALSE;
END_IF
IF NOT stVao.bEstopOk AND nLoi = 0 THEN
    nLoi := 1;
END_IF

fTocQuay := stCongThuc.fRpm * 6;
fDaChay := fTocQuay * fTocQuay / (2 * stCongThuc.fTableAcc);     (* góc để tăng hết tốc độ *)
IF stVao.bStop OR nLoi <> 0 THEN
    bChay := FALSE;
ELSIF stVao.bStart AND NOT bChay THEN
    bChay := TRUE;
    IF NOT bDaBatDau THEN
        bDaBatDau := TRUE;
        FOR i := 1 TO 3 DO
            fDich[i] := fViTri[i];
        END_FOR
        fTocDo[1] := TOC_VE_CHAM;
        fTocDo[2] := stCongThuc.fCarriageVel;
        fTocDo[3] := stCongThuc.fPressVel;
        fGiaToc[1] := GIA_TOC_VE;
        fGiaToc[2] := GIA_TOC_NANG;
        fGiaToc[3] := stCongThuc.fPressAcc;
    END_IF
    fTgBang := 0;
    fTg := 0;
    fTgNang := 0;
    fTgRa := 0;
    fGocChay := fViTri[1];
    fCho := fViTri[2];
    CASE nBuoc OF
        50: (* cho kẹp thêm thời gian để mở *)
            IF (fViTri[1] - fGocBuoc) * fChieu > VONG_KEP * 360 THEN
                fGocBuoc := fViTri[1] - fChieu * VONG_KEP * 360;
            END_IF
        55: (* bàn xoay có thể còn đang trôi *)
            fTam := fViTri[1];
            IF bDangChay[1] THEN
                fTam := fTam + fChieu * fDaChay;
            END_IF
            fDich[1] := LIMIT(0, fTam, GOC_CUOI);
        20, 22: (* pallet dừng giữa đường: giờ nó ở đâu? Một pallet không che được cả hai khe,
                   nên nếu cả hai bị che thì mắt thần hỏng và phải giữ nguyên bước *)
            IF stVao.bGapInFree AND NOT stVao.bGapOutFree THEN
                nBuoc := 150;
            ELSIF stVao.bGapOutFree AND NOT stVao.bGapInFree AND stVao.bPalletWait THEN
                nBuoc := 20;
                nBang := 30;
            END_IF
        160:
            IF stVao.bGapOutFree AND NOT stVao.bPalletOn THEN
                IF stVao.bGapInFree THEN
                    nBuoc := 10;
                ELSE
                    nBuoc := 20;
                    nBang := 30;
                END_IF
            ELSE
                nBangRa := 10;
            END_IF
    END_CASE
END_IF
IF bChay AND NOT bIoOk THEN
    bChay := FALSE;     (* cảm biến của module mất kết nối đứng yên ở giá trị cũ *)
    nLoi := 4;
END_IF
IF bChay AND NOT (bSanSang[1] AND bSanSang[2] AND bSanSang[3]) THEN
    bChay := FALSE;
    nLoi := 3;
END_IF

nLoiMoi := 0;
IF bChay THEN
    (* ===== Băng vào: đưa pallet tới cuối băng và kiểm tra tải ===== *)
    fTgBang := fTgBang + fDt;
    CASE nBang OF
        0:
            IF stVao.bPalletWait THEN
                nBang := 10;
                fTgBang := 0;
            ELSIF NOT stVao.bGapInFree AND nBuoc >= 10 AND nBuoc <> 20 AND nLoiMoi = 0 THEN
                nLoiMoi := 13;
            END_IF
        10:
            IF fTgBang >= ON_DINH THEN
                IF stVao.bTooHigh THEN
                    nLoiMoi := 11;
                ELSIF stVao.bShifted THEN
                    nLoiMoi := 12;
                ELSE
                    nBang := 20;
                END_IF
            END_IF
        20, 30: (* 20: pallet sẵn sàng, 30: đang chuyển sang bàn xoay *)
            IF NOT stVao.bPalletWait THEN
                nBang := 0;
            END_IF
    END_CASE

    (* ===== Bàn xoay và quấn màng ===== *)
    fTg := fTg + fDt;
    IF bDangChay[1] OR bDangChay[2] OR bDangChay[3] THEN
        fTg := 0;
    END_IF
    fBuocMang := KHO_MANG * (1 - stCongThuc.fOverlap / 100);
    fTocNang := fBuocMang * stCongThuc.fRpm / 60;

    (* Theo dõi màng và mắt thần đỉnh trong lúc quấn *)
    IF nBuoc >= 50 AND nBuoc <= 100 THEN
        fTocDo[1] := fTocQuay;
        fGiaToc[1] := stCongThuc.fTableAcc;
        nVong := LREAL_TO_UINT(ABS(fViTri[1] - fGocPallet) / 360);
        fMat := fViTri[2] + MAT_CAO;
        IF nLoiMoi = 0 AND (stVao.bLoadTop AND fMat > fCaoTai + SAI_DINH OR NOT stVao.bLoadTop AND fMat < fCaoTai - SAI_DINH) THEN
            nLoiMoi := 44;
        END_IF
        IF fChieu > 0 THEN
            fTam := GOC_CUOI;
        ELSE
            fTam := 0;
        END_IF
        IF NOT stVao.bFilmOk THEN
            (* Màng tuột khi chưa tự bám trên tải thì là do kẹp *)
            bTuKep := nBuoc = 50 OR nBuoc < 60 AND nBuocSau = 50;
            IF nLoiMoi = 0 THEN
                IF stVao.bFilmLow THEN
                    nLoiMoi := 42;
                ELSIF bTuKep THEN
                    nLoiMoi := 41;
                ELSE
                    nLoiMoi := 40;
                END_IF
            END_IF
            IF nBuoc <> 55 THEN
                IF bTuKep THEN
                    bMoKep := FALSE;
                ELSE
                    nDut := nDut + 1;
                END_IF
                IF nBuoc <> 56 THEN
                    (* Quấn lại từ trước chỗ đứt một bước màng *)
                    nBuocSau := nBuoc;
                    CASE nBuoc OF
                        70: fQuanLai := MAX(fViTri[2] - fBuocMang, fChan);
                        80: fQuanLai := fDinh;
                        90: fQuanLai := MIN(fViTri[2] + fBuocMang, fDinh);
                    ELSE
                        fQuanLai := fChan;
                    END_CASE
                END_IF
                fDich[2] := fQuanLai;
                nBuoc := 55;
                fTg := 0;
                fTgNang := 0;
            END_IF
        ELSIF nBuoc <> 55 AND NOT bCuoi AND nYen[1] >= CHU_KY_YEN AND ABS(fViTri[1] - fTam) < SAI_SO AND nLoiMoi = 0 THEN
            nLoiMoi := 43;
        END_IF
    END_IF
    fVong := (fViTri[1] - fGocBuoc) * fChieu / 360;             (* số vòng từ đầu bước *)
    bDeu := (fViTri[1] - fGocChay) * fChieu >= fDaChay;
    FOR i := 1 TO 3 DO
        bToi[i] := nYen[i] >= CHU_KY_YEN AND ABS(fViTri[i] - fDich[i]) < SAI_SO;
    END_FOR
    nHan := 45;

    IF nLoiMoi = 0 THEN
        nBuocCu := nBuoc;
        CASE nBuoc OF
            (* ----- về vị trí đầu ----- *)
            0:
                bMoKep := FALSE;
                bCat := FALSE;
                bGat := FALSE;
                nHan := 52;
                IF NOT (stVao.bGapInFree AND stVao.bGapOutFree OR stVao.bTableHome) THEN
                    nLoiMoi := 21;
                ELSIF stVao.bCutHome AND stVao.bWipeHome THEN
                    fDich[1] := LIMIT(0, LREAL_TO_DINT(fViTri[1] / 360) * 360, GOC_CUOI);
                    IF stVao.bPalletOn THEN
                        fTocDo[1] := TOC_VE_CHAM;
                    ELSE
                        fTocDo[1] := TOC_VE;
                    END_IF
                    fGiaToc[1] := GIA_TOC_VE;
                    nBuoc := 2;
                END_IF
            2:
                nHan := 23;
                IF bToi[1] THEN
                    fDich[3] := 0;
                    fTocDo[3] := stCongThuc.fPressVel;
                    fGiaToc[3] := stCongThuc.fPressAcc;
                    fDich[2] := stCongThuc.fFoot;
                    fTocDo[2] := stCongThuc.fCarriageVel;
                    fGiaToc[2] := GIA_TOC_NANG;
                    nBuoc := 4;
                END_IF
            4:  (* có thể còn pallet từ trước *)
                nHan := 23;
                IF bToi[3] AND bToi[2] THEN
                    IF NOT stVao.bGapOutFree AND NOT stVao.bGapInFree THEN
                        nLoiMoi := 21;
                    ELSIF NOT stVao.bGapOutFree THEN
                        nBuoc := 150;
                    ELSIF NOT stVao.bGapInFree THEN
                        nBang := 30;
                        nBuoc := 20;
                    ELSIF stVao.bPalletOn THEN
                        nBuoc := 22;
                    ELSE
                        nBuoc := 10;
                    END_IF
                END_IF

            (* ----- nhận pallet ----- *)
            10:
                nHan := 21;
                IF NOT stVao.bFilmOk THEN
                    nLoiMoi := 41;
                ELSIF stVao.bFilmLow THEN
                    nLoiMoi := 42;
                ELSIF NOT stVao.bTableHome THEN
                    nLoiMoi := 22;
                ELSIF NOT stVao.bPalletOn AND stVao.bGapOutFree THEN
                    fTg := 0;
                    IF nBang = 20 AND stVao.bClampShut THEN
                        nBang := 30;
                        nBuoc := 20;
                    END_IF
                END_IF
            20:
                nHan := 20;
                IF NOT stVao.bTableHome THEN
                    nLoiMoi := 22;
                ELSIF stVao.bPalletOn THEN
                    nBuoc := 22;
                ELSIF NOT stVao.bGapOutFree THEN
                    nLoiMoi := 21;      (* pallet chạy quá mắt thần *)
                END_IF
            22:
                IF fTg >= ON_DINH AND stVao.bPalletOn AND stVao.bGapInFree AND stVao.bGapOutFree THEN
                    fDich[3] := EP_CUOI;
                    fTocDo[3] := stCongThuc.fPressVel;
                    fGiaToc[3] := stCongThuc.fPressAcc;
                    nBuoc := 30;
                ELSIF fTg > CHO_NAM_GON THEN
                    nLoiMoi := 21;
                END_IF

            (* ----- tấm ép tìm đỉnh tải ----- *)
            30:
                nHan := 30;
                IF stVao.bPressNear THEN
                    fDich[3] := MIN(fViTri[3] + EP_GAN + EP_DU, EP_CUOI);
                    fTocDo[3] := stCongThuc.fPressSlow;
                    nBuoc := 32;
                ELSIF stVao.bPressOn THEN
                    nLoiMoi := 31;
                ELSIF bToi[3] THEN
                    nLoiMoi := 30;
                END_IF
            32:
                nHan := 30;
                IF stVao.bPressOn THEN
                    fCaoTai := EP_CAO - fViTri[3] + EP_CHAM;
                    fDich[3] := fViTri[3] + EP_THEM;
                    nBuoc := 34;
                ELSIF bToi[3] THEN
                    nLoiMoi := 30;
                END_IF
            34:
                nHan := 30;
                IF bToi[3] AND stVao.bPressOn THEN
                    nBuoc := 40;
                END_IF

            (* ----- tính số vòng, chọn chiều quay còn nhiều hành trình hơn ----- *)
            40:
                nHan := 23;
                fChan := stCongThuc.fFoot;
                fDich[2] := fChan;
                fTocDo[2] := stCongThuc.fCarriageVel;
                IF bToi[2] THEN
                    IF fViTri[1] < GOC_CUOI / 2 THEN
                        fChieu := 1;
                        fCon := GOC_CUOI - fViTri[1];
                    ELSE
                        fChieu := -1;
                        fCon := fViTri[1];
                    END_IF
                    fTam := MAX(fCaoTai - KHO_MANG + stCongThuc.fOver - fChan, 0);
                    fTam := stCongThuc.fFootWraps + stCongThuc.fTopWraps + 2 * fTam / fBuocMang + fDaChay / 180 + VONG_DU;
                    IF NOT stVao.bFilmOk THEN
                        nLoiMoi := 41;
                    ELSIF fTam * 360 > fCon THEN
                        nLoiMoi := 43;
                    ELSIF NOT stVao.bClampShut THEN
                        nLoiMoi := 50;
                    ELSE
                        bThayDinh := FALSE;
                        bCuoi := FALSE;
                        IF fChieu > 0 THEN
                            fDich[1] := GOC_CUOI;
                        ELSE
                            fDich[1] := 0;
                        END_IF
                        fTocDo[1] := fTocQuay;
                        fGiaToc[1] := stCongThuc.fTableAcc;
                        fGocPallet := fViTri[1];
                        fGocBuoc := fViTri[1];
                        fGocChay := fViTri[1];
                        nBuoc := 50;
                    END_IF
                END_IF

            (* ----- quấn ----- *)
            50: (* kẹp giữ đầu màng tới khi màng tự bám *)
                bMoKep := fVong >= VONG_KEP;
                IF bMoKep AND stVao.bClampOpened THEN
                    nBuoc := 60;
                ELSIF fVong > VONG_KEP_MAX THEN
                    nLoiMoi := 50;
                END_IF
            55: (* màng đã được xâu lại *)
                nHan := 23;
                fDich[2] := fQuanLai;
                fTocDo[2] := stCongThuc.fCarriageVel;
                bCuoi := FALSE;
                IF bToi[1] AND bToi[2] THEN
                    IF fChieu > 0 THEN
                        fDich[1] := GOC_CUOI;
                    ELSE
                        fDich[1] := 0;
                    END_IF
                    fGocBuoc := fViTri[1];
                    fGocChay := fViTri[1];
                    nBuoc := 56;
                END_IF
            56:
                IF fVong >= 1 THEN
                    fGocBuoc := fViTri[1];
                    fCho := fViTri[2];
                    nBuoc := nBuocSau;
                END_IF
            60:
                IF fVong >= stCongThuc.fFootWraps AND bDeu THEN
                    fDinh := LIMIT(fChan, fCaoTai - KHO_MANG + stCongThuc.fOver, CUOI_NANG);
                    fCho := fViTri[2];
                    nBuoc := 70;
                END_IF
            70:
                fTocDo[2] := fTocNang;
                IF NOT bThayDinh AND NOT stVao.bLoadTop THEN
                    bThayDinh := TRUE;
                    fDinh := LIMIT(fChan, fViTri[2] + MAT_CAO - KHO_MANG + stCongThuc.fOver, CUOI_NANG);
                END_IF
                IF NOT bDeu THEN
                    fDich[2] := fCho;
                ELSIF bThayDinh THEN
                    fDich[2] := fDinh;
                ELSE
                    fDich[2] := MIN(fDinh + 2 * SAI_DINH, CUOI_NANG);   (* mắt thần chưa thấy đỉnh *)
                END_IF
                IF bDeu AND NOT bDangChay[2] THEN
                    fTgNang := fTgNang + fDt;
                ELSE
                    fTgNang := 0;
                END_IF
                IF bDeu AND bThayDinh AND nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2] - fDinh) < SAI_SO THEN
                    fGocBuoc := fViTri[1];
                    nBuoc := 80;
                END_IF
            80:
                IF fVong >= stCongThuc.fTopWraps THEN
                    fCho := fViTri[2];
                    nBuoc := 90;
                END_IF
            90:
                fTocDo[2] := fTocNang;
                IF bDeu THEN
                    fDich[2] := fChan;
                ELSE
                    fDich[2] := fCho;
                END_IF
                IF bDeu AND NOT bDangChay[2] THEN
                    fTgNang := fTgNang + fDt;
                ELSE
                    fTgNang := 0;
                END_IF
                IF bDeu AND nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2] - fChan) < SAI_SO THEN
                    fGocBuoc := fViTri[1];
                    nBuoc := 100;
                END_IF
            100: (* thêm một vòng rồi dừng ở góc nhận gần nhất mà bàn xoay còn hãm kịp *)
                IF NOT bCuoi THEN
                    IF fVong >= 1 THEN
                        fTam := fViTri[1] + fChieu * (fDaChay + fTocQuay * 0.1);
                        fDich[1] := LIMIT(0, LREAL_TO_DINT(fTam / 360 + 0.5 * fChieu) * 360, GOC_CUOI);
                        bCuoi := TRUE;
                    END_IF
                ELSIF bToi[1] THEN
                    IF stVao.bTableHome THEN
                        nBuoc := 110;
                    ELSE
                        nLoiMoi := 22;
                    END_IF
                END_IF

            (* ----- kẹp, cắt, gạt đuôi màng ----- *)
            110:
                nHan := 50;
                bMoKep := FALSE;
                IF stVao.bClampShut AND fTg >= ON_DINH THEN
                    nBuoc := 120;
                END_IF
            120:
                IF bCat THEN
                    nHan := 52;
                ELSE
                    nHan := 51;
                END_IF
                IF stVao.bWireHot AND NOT bCat THEN
                    bCat := TRUE;
                    fTg := 0;
                END_IF
                IF stVao.bWireHot AND stVao.bCutOut AND fTg >= ON_DINH THEN
                    bCat := FALSE;
                    bGat := TRUE;
                    nBuoc := 130;
                END_IF
            130:
                nHan := 52;
                IF stVao.bWipeOut AND fTg >= ON_DINH THEN
                    bGat := FALSE;
                    nBuoc := 135;
                END_IF
            135:
                nHan := 52;
                IF stVao.bCutHome AND stVao.bWipeHome THEN
                    fDich[3] := 0;
                    fTocDo[3] := stCongThuc.fPressVel;
                    fGiaToc[3] := stCongThuc.fPressAcc;
                    nBuoc := 140;
                END_IF
            140:
                nHan := 23;
                IF bToi[3] THEN
                    nBuoc := 150;
                END_IF

            (* ----- đưa pallet ra ----- *)
            150:
                fTg := 0;
                IF NOT stVao.bTableHome THEN
                    nLoiMoi := 22;
                ELSIF nBangRa = 0 AND stVao.bOutFree THEN
                    nBangRa := 10;
                    fTgRa := 0;
                    bDaRa := FALSE;
                    nBuoc := 160;
                END_IF
            160:
                nHan := 60;
                IF NOT stVao.bGapOutFree THEN
                    bDaRa := TRUE;
                END_IF
                IF NOT stVao.bTableHome THEN
                    nLoiMoi := 22;
                ELSIF bDaRa AND stVao.bGapOutFree AND NOT stVao.bPalletOn THEN
                    nBuoc := 10;
                END_IF
        END_CASE
        IF nBuoc <> nBuocCu THEN
            fTg := 0;
            fTgNang := 0;
        END_IF
    END_IF
    IF nBuoc = 0 OR nBuoc >= 110 AND nBuoc < 140 THEN
        fTam := CHO_XY_LANH;
    ELSE
        fTam := QUA_GIO;
    END_IF
    IF (fTg > fTam OR fTgNang > QUA_GIO) AND nLoiMoi = 0 THEN
        nLoiMoi := nHan;
    END_IF

    (* ===== Băng ra: nhận pallet, camera kiểm tra, chờ xe nâng ===== *)
    fTgRa := fTgRa + fDt;
    CASE nBangRa OF
        10:
            IF nBuoc <> 160 AND NOT stVao.bOutFree AND stVao.bGapOutFree THEN
                nBangRa := 20;
                fTgRa := 0;
            ELSIF fTgRa > QUA_GIO AND nLoiMoi = 0 THEN
                nLoiMoi := 60;
            END_IF
        20:
            IF fTgRa >= ON_DINH THEN
                IF stVao.bWrapOk THEN
                    nDat := nDat + 1;
                    nHongLien := 0;
                ELSE
                    nKhongDat := nKhongDat + 1;
                    nHongLien := nHongLien + 1;
                END_IF
                IF nHongLien >= HONG_LIEN THEN
                    nHongLien := 0;
                    IF nLoiMoi = 0 THEN
                        nLoiMoi := 61;
                    END_IF
                END_IF
                nBangRa := 30;
                fTgRa := 0;
            END_IF
        30:
            IF NOT stVao.bOutFree THEN
                fTgRa := 0;
            ELSIF fTgRa >= ON_DINH THEN
                nBangRa := 0;
            END_IF
    END_CASE

    IF nLoiMoi <> 0 THEN
        bChay := FALSE;
        IF nLoi = 0 THEN
            nLoi := nLoiMoi;
        END_IF
    END_IF
END_IF

(* ===== Tín hiệu ra ===== *)
stRa.bInfeedRun := bChay AND (nBang = 0 AND NOT stVao.bPalletWait OR nBang = 30);
stRa.bTableRun := bChay AND stVao.bTableHome AND (nBuoc = 20 OR nBuoc = 160);
stRa.bOutfeedRun := bChay AND nBangRa = 10;
stRa.bClampOpen := bMoKep;
stRa.bWireHeat := bChay AND nBuoc = 120;
stRa.bCutter := bCat;
stRa.bWiper := bGat;
(* Bộ kéo giãn phải nhả màng tới khi bàn xoay đứng yên, kể cả sau khi dừng *)
stRa.bFilmFeed := (nBuoc = 2 OR nBuoc >= 50 AND nBuoc <= 100) AND (bChay OR bDangChay[1]);

stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepFeed := nBang;
stTrangThai.nStepWrap := nBuoc;
stTrangThai.nStepOut := nBangRa;
stTrangThai.nGood := nDat;
stTrangThai.nBad := nKhongDat;
stTrangThai.nBreaks := nDut;
stTrangThai.nTurns := nVong;
stTrangThai.nHeight := LREAL_TO_UINT(fCaoTai);
