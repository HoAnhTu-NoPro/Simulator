FOR i := 1 TO 3 DO
    IF bDangChay[i] THEN
        nYen[i] := 0;
    ELSIF nYen[i] < CHU_KY_YEN THEN
        nYen[i] := nYen[i] + 1;
    END_IF
END_FOR

(* ===== Lỗi và nút bấm ===== *)
(* Bấm Dừng khi đang cắt hoặc sắp cắt thì cắt xong mới dừng *)
bPhaiXong := nBuoc >= 40 AND nBuoc <= 90 OR nBuoc = 30 AND fLech + fBanh > fDungTruoc;
bNutDung := stVao.bStop;
IF stVao.bStop AND bChay AND bPhaiXong THEN
    bChoDung := TRUE;
    bNutDung := FALSE;
ELSIF stVao.bStart THEN
    bChoDung := FALSE;
END_IF
IF stVao.bReset AND stVao.bEstopOk AND stVao.bMachineOk THEN
    nLoi := 0;
    IF bLamMoi THEN
        (* Máy đã được dọn: làm lại từ đầu, chỉ giữ các bộ đếm tổng *)
        bLamMoi := FALSE;
        bDaBatDau := FALSE;
        bChay := FALSE;
        bChoDung := FALSE;
        bTinhLai := FALSE;
        fTocTuyen := 0;
        fGiaTocTuyen := 0;
        fDai := 0;
        fDuongKinh := 0;
        fCham := 0;
        fAn := 0;
        fTgCung := 0;
        fXMat := 0;
        fDungTruoc := 0;
        bCoXung := FALSE;
        bXung := FALSE;
        fBanh := 0;
        fMoc := 0;
        fTgXung := 0;
        fTocOng := 0;
        fTgTuyen := 0;
        fLech := 0;
        bBiet := FALSE;
        fSuaXung := 0;
        bDaSuaXung := FALSE;
        bLienTuc := FALSE;
        fXCat := 0;
        bTuyen := FALSE;
        bKep := FALSE;
        nBuoc := 0;
        fTg := 0;
        fXCu := 0;
        fTocBan := 0;
        bDaDoTre := FALSE;
        fTre := 0;
        fHocTre := 0;
        bDungLuc := FALSE;
        fGiaTocChay := 0;
        fCuoi := 0;
        fCat := 0;
        bDut := FALSE;
        bDaKiemTra := FALSE;
        fCatCuoi := 0;
        nBuocMat := 0;
        fDatMat := 0;
        nBuocRa := 0;
        fTgRa := 0;
        fTgThay := 0;
        fTgLan := 0;
        bTot := FALSE;
        bLatTot := FALSE;
        bLatLoai := FALSE;
        nTrenBan := 0;
        nQuaMat := 0;
        bMatLat := FALSE;
        nLoaiLien := 0;
        nBuocBo := 0;
        fTgBo := 0;
        bDuBo := FALSE;
        nTrongBo := 0;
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
IF bNutDung OR nLoi <> 0 THEN
    bChay := FALSE;
ELSIF stVao.bStart AND NOT bChay THEN
    bChay := TRUE;
    bDaBatDau := TRUE;
    (* Luôn bắt đầu bằng: nhấc lưỡi, mở kẹp, bàn cưa về *)
    IF nBuoc = 60 AND fViTri[2] >= QUA_ONG THEN
        bDut := TRUE;       (* lưỡi còn chạy thêm một chút sau khi dừng *)
    END_IF
    fDatMat := 0;
    bLienTuc := FALSE;
    bChoDung := FALSE;
    bTinhLai := TRUE;
    bTuyen := FALSE;
    nBuoc := 0;
    fTg := 0;
    nBuocMat := 0;
    fTgRa := 0;
    fTgLan := 0;
    nLoaiLien := 0;
    fTgBo := 0;
    FOR i := 1 TO 3 DO
        fDich[i] := fViTri[i];
    END_FOR
    fTocDo[1] := stCongThuc.fReturnVel;
    fTocDo[2] := TOC_LUOI;
    fTocDo[3] := TOC_MAT;
    fGiaToc[1] := stCongThuc.fReturnAcc;
    fGiaToc[2] := GIA_TOC_LUOI;
    fGiaToc[3] := GIA_TOC_MAT;
END_IF
IF bChay AND NOT bIoOk THEN
    bChay := FALSE;     (* cảm biến của module mất kết nối đứng yên ở giá trị cũ *)
    nLoi := 4;
END_IF
IF bChay AND NOT (bSanSang[1] AND bSanSang[2] AND bSanSang[3]) THEN
    bChay := FALSE;
    nLoi := 3;
END_IF

(* ===== Theo dõi ống bằng bánh đo, cả khi máy dừng ===== *)
IF fDt > 0 THEN
    fTocBan := fTocBan + 0.3 * ((fViTri[1] - fXCu) / fDt - fTocBan);
END_IF
fXCu := fViTri[1];
(* Tuyến và bàn cưa dùng chung một gia tốc *)
IF bChay AND bTuyen THEN
    fThem := LIMIT(-TUYEN_DOI * fDt, stCongThuc.fLineVel - fTocTuyen, TUYEN_DOI * fDt);
    fTocTuyen := fTocTuyen + fThem;
    fTgTuyen := fTgTuyen + fDt;
    IF fTgTuyen <= fTocTuyen / stCongThuc.fSyncAcc THEN
        fTocOng := fTocOng + stCongThuc.fSyncAcc * fDt;
    ELSE
        fTocOng := fTocOng + fThem;
    END_IF
ELSE
    fTocTuyen := stCongThuc.fLineVel;
    fTgTuyen := 0;
    fTocOng := MAX(fTocOng - stCongThuc.fSyncAcc * fDt, 0);
END_IF
fBanh := fBanh + fTocOng * fDt;
fTgXung := fTgXung + fDt;
IF NOT bCoXung THEN
    bCoXung := TRUE;
    bXung := stVao.bWheelPulse;
END_IF
IF stVao.bWheelPulse <> bXung THEN
    bXung := stVao.bWheelPulse;
    fMoc := fMoc + MOT_XUNG + fSuaXung;
    fSai := fMoc + TUOI * fTocOng * fDt - fBanh;
    IF fTgTuyen < fTocTuyen / stCongThuc.fSyncAcc + 0.3 THEN
        fBanh := fBanh + HE_SO_DAU * fSai;
    ELSE
        fBanh := fBanh + HE_SO_VT * fSai;
    END_IF
    fTocOng := LIMIT(0, fTocOng + HE_SO_TOC * fSai / MAX(fTgXung, 0.001), 1000);
    fTgXung := 0;
ELSE
    fBanh := MIN(fBanh, fMoc + MOT_XUNG + fSuaXung + fTocOng * fDt);
END_IF
IF NOT stVao.bPipeAtSaw THEN
    fLech := MAT_CUA - fBanh;
    bBiet := TRUE;
END_IF

(* ===== Kế hoạch: bàn cưa có kịp không, mắt đo đứng ở đâu ===== *)
IF bChay AND bTinhLai THEN
    bTinhLai := FALSE;
    IF nBuoc < 30 THEN
        fDuongKinh := stCongThuc.fPipeDia;      (* vẫn là ống đó tới lần chạy sau *)
    END_IF
    fGiaTocTuyen := stCongThuc.fSyncAcc;
    fDai := stCongThuc.fLength + stCongThuc.fTrim;
    fAn := stCongThuc.fCutFeed;
    fCham := KHE_LUOI - fDuongKinh;
    fHanh := DAY_CAT - fCham + GAN;
    fTgCung := CHO_CAT + fHanh / fAn + fAn / GIA_TOC_LUOI + fHanh / TOC_LUOI + TOC_LUOI / GIA_TOC_LUOI;
    fDoc := fTocTuyen * fTocTuyen / (2 * fGiaTocTuyen);
    fXMat := 0.975 * fDai - 1.4 * fDoc - 0.15 * fTocTuyen - 10;
    fDungTruoc := fDai - 3.3 * fDoc - 0.7 * fTocTuyen;
    (* Dự phòng cho tuyến chạy nhanh hơn 10 % *)
    fNhanh := 1.1 * fTocTuyen;
    fCan := 2.2 * fNhanh * fNhanh / (2 * fGiaTocTuyen) + fNhanh * fTgCung;
    fVe := fCan / stCongThuc.fReturnVel + stCongThuc.fReturnVel / stCongThuc.fReturnAcc;
    fChuKy := fDai / fNhanh;
    IF fCan > HANH_TRINH - 10 THEN
        nLoi := 10;
    ELSIF fXMat < fCan + MUI_BAN + 20 THEN
        nLoi := 11;
    ELSIF 2 * fNhanh / fGiaTocTuyen + fTgCung + fVe + 0.4 > fChuKy THEN
        nLoi := 12;
    ELSIF stCongThuc.fTableVel < 1.25 * fNhanh OR (CUOI_BAN - MAT_LAT) / stCongThuc.fTableVel + 0.7 > fChuKy THEN
        nLoi := 13;
    END_IF
    IF nLoi <> 0 THEN
        bChay := FALSE;
    END_IF
    (* Bàn cưa đang ở chỗ chờ nên mắt đo được di chuyển *)
    IF nBuoc >= 20 AND ABS(fXMat - fDatMat) > 0.5 THEN
        fDatMat := fXMat;
        fDich[3] := LIMIT(0, fDatMat - MAT_KHONG, 1000);
        nBuocMat := 0;
    END_IF
END_IF

FOR i := 1 TO 3 DO
    bToi[i] := nYen[i] >= CHU_KY_YEN AND ABS(fViTri[i] - fDich[i]) < SAI_SO;
END_FOR

(* ===== Bàn cưa ===== *)
IF bChay THEN
    fTg := fTg + fDt;
    fDauOng := fLech + fBanh;
    bCatXong := FALSE;
    IF NOT stVao.bSawMotorOk THEN
        nLoi := 43;
    ELSIF nBuoc >= 30 AND fTgTuyen > fTocTuyen / fGiaTocTuyen + 1 THEN
        IF fTgXung > 0.3 + 3 * MOT_XUNG / fTocTuyen THEN
            bBiet := FALSE;     (* ống đã đi thêm mà không được đo *)
            nLoi := 33;
        ELSIF ABS(fTocOng - fTocTuyen) > 0.15 * fTocTuyen THEN
            nLoi := 32;
        END_IF
    END_IF
    IF nLoi = 0 AND nBuoc >= 50 AND nBuoc <= 80 THEN
        (* Phải còn đủ chỗ để bàn cưa và ống cùng dừng *)
        IF fViTri[1] > fCuoi - 1.15 * fTocOng * fTocOng / (2 * fGiaTocChay) - 0.08 * fTocOng THEN
            nLoi := 21;
        END_IF
    END_IF
    CASE nBuoc OF
        0:  (* nhấc lưỡi, mở kẹp *)
            fDich[2] := 0;
            fTocDo[2] := TOC_LUOI;
            IF nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2]) < SAI_SO THEN
                IF NOT stVao.bBladeWhole THEN
                    IF nLoi = 0 THEN
                        nLoi := 40;
                    END_IF
                ELSE
                    bKep := FALSE;
                    IF stVao.bClampOpen THEN
                        IF bDut THEN
                            bCatXong := TRUE;
                        END_IF
                        fDich[1] := 0;
                        fTocDo[1] := stCongThuc.fReturnVel;
                        fGiaToc[1] := stCongThuc.fReturnAcc;
                        nBuoc := 10;
                        fTg := 0;
                    ELSIF fTg > 3 AND nLoi = 0 THEN
                        nLoi := 25;
                    END_IF
                END_IF
            END_IF
        10: (* về chỗ chờ *)
            IF bToi[1] THEN
                fTg := 0;
                IF bDaDoTre THEN
                    nBuoc := 20;
                ELSE
                    fDich[1] := CHAY_THU;
                    nBuoc := 11;
                END_IF
            END_IF
        11: (* chạy thử: đi ra *)
            IF bToi[1] THEN
                fDich[1] := 0;
                fTre := 0;
                nBuoc := 12;
                fTg := 0;
            END_IF
        12: (* chạy thử: đo từ lúc ra lệnh tới lúc trục chuyển động *)
            IF NOT bDaDoTre THEN
                IF bDangChay[1] THEN
                    bDaDoTre := TRUE;
                ELSE
                    fTre := MIN(fTre + fDt, 0.1);
                END_IF
            ELSIF bToi[1] THEN
                nBuoc := 20;
                fTg := 0;
            END_IF
        20: (* chờ lưỡi cưa quay đủ nhanh, mắt đo vào chỗ *)
            bTinhLai := TRUE;
            fDich[2] := fCham - GAN;
            fTocDo[2] := TOC_LUOI;
            IF NOT stVao.bPipeLeft THEN
                IF nLoi = 0 THEN
                    nLoi := 34;
                END_IF
            ELSIF fDauOng > BAN_LAT - 100 THEN
                IF nLoi = 0 THEN
                    nLoi := 35;
                END_IF
            ELSIF stVao.bSawAtSpeed AND nYen[2] >= CHU_KY_YEN AND ABS(fViTri[2] - fDich[2]) < SAI_SO AND bToi[3] AND fDatMat = fXMat THEN
                bTuyen := TRUE;
                nBuoc := 30;
                fTg := 0;
            ELSIF fTg > 5 AND NOT stVao.bSawAtSpeed AND nLoi = 0 THEN
                nLoi := 41;
            END_IF
        30: (* chờ đúng lúc xuất phát *)
            fTg := 0;
            fDoc := fTocOng * fTocOng / (2 * fGiaTocTuyen);
            fBuTre := 0;
            IF stCongThuc.fDelayComp > 0.5 THEN
                fBuTre := fTre + fHocTre;
            END_IF
            fConLai := fDai - (fDauOng + fTocOng * fBuTre + fDoc - fViTri[1]);
            IF NOT stVao.bSawAtSpeed THEN
                IF nLoi = 0 THEN
                    nLoi := 41;
                END_IF
            ELSIF NOT stVao.bPipeLeft THEN
                IF nLoi = 0 THEN
                    nLoi := 34;
                END_IF
            ELSIF fTgTuyen > fTocTuyen / fGiaTocTuyen + 0.25 AND fConLai <= fTocOng * fDt THEN
                IF nBuocMat <> 30 THEN
                    IF nLoi = 0 THEN
                        IF nBuocMat = 20 OR fConLai < -100 THEN
                            nLoi := 30;
                        ELSIF nBuocMat = 10 THEN
                            nLoi := 31;
                        END_IF
                    END_IF
                ELSIF nTrenBan >= 3 THEN
                    IF nLoi = 0 THEN
                        nLoi := 52;
                    END_IF
                ELSIF bToi[2] AND stVao.bClampOpen THEN
                    (* Phần còn lại ngắn hơn một chu kỳ: tăng tốc êm hơn một chút để bù *)
                    fKhoiDong := MAX(MAX(fDoc + fConLai, 0.9 * fDoc), 0.01);
                    fGiaTocChay := fTocOng * fTocOng / (2 * fKhoiDong);
                    fCuoi := MIN(fViTri[1] + 2 * fKhoiDong + fTocOng * fTgCung, HANH_TRINH);
                    fDich[1] := fCuoi;
                    fTocDo[1] := fTocOng;
                    fGiaToc[1] := fGiaTocChay;
                    bDungLuc := fConLai > -0.1 * fDoc;
                    bDut := FALSE;
                    nBuoc := 40;
                ELSIF fConLai < -100 AND nLoi = 0 THEN
                    nLoi := 23;
                END_IF
            END_IF
        40: (* đuổi cho kịp ống *)
            fSanSang := fTre + fTocOng / fGiaTocChay + 0.03;
            IF fTg >= fSanSang THEN
                IF ABS(fTocBan - fTocOng) < MAX(0.04 * fTocOng, 8) THEN
                    bKep := TRUE;
                    nBuoc := 50;
                    fTg := 0;
                ELSIF fTg > fSanSang + 0.25 AND nLoi = 0 THEN
                    nLoi := 20;
                END_IF
            END_IF
        50: (* kẹp ống *)
            IF stVao.bClampClosed THEN
                fCat := fDauOng - fViTri[1];
                fDich[2] := DAY_CAT;
                fTocDo[2] := fAn;
                nBuoc := 60;
                fTg := 0;
            ELSIF fTg > 0.4 AND nLoi = 0 THEN
                nLoi := 24;
            END_IF
        60: (* cắt *)
            IF fViTri[2] >= QUA_ONG THEN
                bDut := TRUE;
            END_IF
            IF bToi[2] THEN
                fDich[2] := 0;
                fTocDo[2] := TOC_LUOI;
                nBuoc := 70;
                fTg := 0;
            ELSIF NOT stVao.bSawAtSpeed AND nLoi = 0 THEN
                nLoi := 42;
            END_IF
        70: (* nhấc lưỡi khỏi ống *)
            IF fViTri[2] < fCham - 3 THEN
                bKep := FALSE;
                nBuoc := 80;
                fTg := 0;
            END_IF
        80: (* mở kẹp *)
            IF stVao.bClampOpen THEN
                bDaKiemTra := FALSE;
                nBuoc := 90;
                fTg := 0;
            ELSIF fTg > 0.4 AND nLoi = 0 THEN
                nLoi := 25;
            END_IF
        90: (* lưỡi còn nguyên thì nhát cắt mới được tính *)
            IF NOT bDaKiemTra AND bToi[2] THEN
                IF stVao.bBladeWhole THEN
                    bDaKiemTra := TRUE;
                    bCatXong := TRUE;
                    fDich[2] := fCham - GAN;
                    fTocDo[2] := TOC_LUOI;
                ELSE
                    bDut := FALSE;
                    IF nLoi = 0 THEN
                        nLoi := 40;
                    END_IF
                END_IF
            END_IF
            IF bDaKiemTra AND bToi[1] THEN
                fDich[1] := 0;
                fTocDo[1] := stCongThuc.fReturnVel;
                fGiaToc[1] := stCongThuc.fReturnAcc;
                nBuoc := 100;
                fTg := 0;
            END_IF
        100: (* chạy về *)
            IF bToi[1] THEN
                bTinhLai := TRUE;
                nBuoc := 30;
                fTg := 0;
            END_IF
    END_CASE
    IF bCatXong THEN
        (* Ống đã rời làm hai: đoạn vừa cắt lăn đi, đầu ống mới nằm tại lưỡi cưa *)
        bDut := FALSE;
        fCatCuoi := fCat;
        fLech := fLech - (fCat + MACH_CUA);
        fXCat := fLech + fBanh;
        bLienTuc := nBuoc = 90;
        nBuocMat := 10;
        nTrenBan := nTrenBan + 1;
        IF bDungLuc AND stCongThuc.fDelayComp > 0.5 THEN
            fHocTre := LIMIT(-0.03, fHocTre + 0.2 * (fCat - fDai) / MAX(fTocOng, 50), 0.03);
        END_IF
        bDungLuc := FALSE;
    END_IF
    IF fTg > QUA_GIO + fTgCung + HANH_TRINH / stCongThuc.fReturnVel + stCongThuc.fReturnVel / stCongThuc.fReturnAcc AND nLoi = 0 THEN
        nLoi := 22;
    END_IF
    bChay := nLoi = 0;
END_IF

(* ===== Mắt đo chiều dài ===== *)
IF bChay THEN
    fDauOng := fLech + fBanh;
    (* Bánh đo có thể sai tới chừng này *)
    fCuaSo := 15 + 0.03 * fDai;
    IF bDaSuaXung THEN
        fCuaSo := 10 + 0.005 * fDai;
    END_IF
    CASE nBuocMat OF
        0:  (* đặt mắt đo *)
            IF nBuoc >= 20 AND fDatMat = fXMat AND nYen[3] >= CHU_KY_YEN AND ABS(fViTri[3] - fDich[3]) < SAI_SO THEN
                (* Đầu ống đã qua mắt đo thì chỉ biết theo bánh đo *)
                IF bBiet AND (fDauOng > fXMat OR stVao.bLengthEye AND fDauOng > fXMat - fCuaSo) THEN
                    nBuocMat := 30;
                ELSE
                    nBuocMat := 10;
                END_IF
            END_IF
        10: (* chờ đoạn trước đi qua *)
            IF NOT stVao.bLengthEye THEN
                nBuocMat := 20;
            ELSIF NOT bBiet THEN
                (* Có ống dài không rõ bao nhiêu: cắt ngay khi có thể *)
                fLech := MAX(fDai, fDauOng) - fBanh;
                bBiet := TRUE;
                nBuocMat := 30;
            ELSIF fDauOng > fXMat - fCuaSo THEN
                nLoi := 31;
            END_IF
        20: (* chờ đầu ống *)
            IF stVao.bLengthEye THEN
                IF bBiet AND fDauOng < fXMat - fCuaSo THEN
                    nLoi := 31;
                ELSE
                    fSai := fXMat + TUOI * fTocOng * fDt - fDauOng;
                    fTrongSo := 1;
                    IF bLienTuc THEN
                        fTyLe := fSai / MAX(fXMat - fXCat, 100);
                        IF NOT bDaSuaXung THEN
                            fSuaXung := LIMIT(-0.4, 0.8 * MOT_XUNG * fTyLe, 0.4);
                            bDaSuaXung := TRUE;
                        ELSIF ABS(fSai) < 3 THEN
                            fSuaXung := LIMIT(-0.4, fSuaXung + 0.3 * MOT_XUNG * fTyLe, 0.4);
                            fTrongSo := 0.5;    (* bánh đo giờ cũng tin được như mắt đo *)
                        END_IF
                    END_IF
                    fLech := fLech + fTrongSo * fSai;
                    bBiet := TRUE;
                    nBuocMat := 30;
                END_IF
            END_IF
    END_CASE
    bChay := nLoi = 0;
END_IF

IF bChay THEN
    (* ===== Bàn ra ===== *)
    fTgRa := fTgRa + fDt;
    IF stVao.bTiltEntry AND NOT bMatLat THEN
        nQuaMat := nQuaMat + 1;
    END_IF
    bMatLat := stVao.bTiltEntry;
    CASE nBuocRa OF
        0:  (* chờ đoạn ống tới cuối bàn *)
            fTgRa := 0;
            IF stVao.bPieceAtEnd THEN
                fTgThay := fTgThay + fDt;
                fTgLan := 0;
            ELSE
                fTgThay := 0;
                IF nTrenBan > 0 THEN
                    fTgLan := fTgLan + fDt;
                END_IF
            END_IF
            IF fTgThay >= 0.3 THEN
                fTgThay := 0;
                bTot := stVao.bLengthOk;
                nBuocRa := 10;
            ELSIF fTgLan > (CUOI_BAN - fDai) / stCongThuc.fTableVel + 1.5 THEN
                nLoi := 50;
            END_IF
        10: (* chờ được lật *)
            IF NOT bTot OR nBuocBo = 0 AND nTrongBo + 0.5 < stCongThuc.fBundleSize THEN
                (* Đoạn sau có thể đang chờ trước bàn lật; lúc đó bàn lăn đứng yên *)
                IF (NOT stVao.bTiltEntry OR fTgRa >= 0.5) AND stVao.bTiltHome AND fLech + fBanh < BAN_LAT - 50 THEN
                    bLatTot := bTot;
                    bLatLoai := NOT bTot;
                    nBuocRa := 20;
                    fTgRa := 0;
                END_IF
            END_IF
        20: (* lật *)
            IF NOT stVao.bTiltDown OR stVao.bPieceAtEnd THEN
                fTgThay := 0;
            ELSE
                fTgThay := fTgThay + fDt;
            END_IF
            IF fTgThay >= 0.15 THEN
                fTgThay := 0;
                bLatTot := FALSE;
                bLatLoai := FALSE;
                IF bTot THEN
                    nTot := nTot + 1;
                    nTrongBo := nTrongBo + 1;
                    nLoaiLien := 0;
                ELSE
                    nLoai := nLoai + 1;
                    nLoaiLien := nLoaiLien + 1;
                END_IF
                IF nTrenBan > 0 THEN
                    nTrenBan := nTrenBan - 1;
                END_IF
                IF nQuaMat > 0 THEN
                    nQuaMat := nQuaMat - 1;
                END_IF
                nBuocRa := 30;
                fTgRa := 0;
            END_IF
        30: (* hạ máng lật *)
            IF stVao.bTiltHome THEN
                nBuocRa := 0;
                fTgRa := 0;
                IF nLoaiLien >= 3 THEN
                    nLoi := 53;
                END_IF
            END_IF
    END_CASE
    IF fTgRa > QUA_GIO AND nLoi = 0 THEN
        nLoi := 51;
    END_IF

    (* ===== Bó ống ===== *)
    fTgBo := fTgBo + fDt;
    IF nBuocBo = 0 THEN
        bDu := nTrongBo + 0.5 >= stCongThuc.fBundleSize;
        (* Ống có sẵn trong máng mà chưa ai đếm thì đưa ra trước *)
        IF NOT bDu AND (nTrongBo > 0 OR stVao.bBinEmpty) THEN
            fTgBo := 0;
        ELSIF fTgBo >= 0.8 AND nBuocRa <> 20 THEN
            bDuBo := bDu;
            nBuocBo := 10;
            fTgBo := 0;
        END_IF
    ELSIF stVao.bBinEmpty THEN
        IF bDuBo THEN
            nBo := nBo + 1;
        END_IF
        nTrongBo := 0;
        nBuocBo := 0;
        fTgBo := 0;
    ELSIF fTgBo > QUA_GIO AND nLoi = 0 THEN
        nLoi := 60;
    END_IF
    bChay := nLoi = 0;
END_IF

IF bChay AND bChoDung AND NOT (nBuoc >= 40 AND nBuoc <= 90 OR nBuoc = 30 AND fLech + fBanh > fDungTruoc) THEN
    bChay := FALSE;
    bChoDung := FALSE;
END_IF
IF NOT bChay AND nBuoc = 50 THEN
    bKep := FALSE;      (* không kẹp vào ống đang chậm lại *)
END_IF

(* ===== Tín hiệu ra ===== *)
(* Đoạn sau chờ trước bàn lật cho tới khi đoạn trước được lật xong *)
bBanLan := NOT (stVao.bTiltEntry AND (stVao.bPieceAtEnd OR nQuaMat >= 2 OR nBuocRa >= 20));
(* Các van giữ nguyên khi máy dừng để không có gì rơi *)
stRa.bLineRun := bChay AND bTuyen;
stRa.bClampClose := bKep;
stRa.bSawMotor := bChay;
stRa.bRollers := bChay AND bBanLan;
stRa.bTiltGood := bLatTot;
stRa.bTiltScrap := bLatLoai;
stRa.bBundleOut := bChay AND nBuocBo = 10;

stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
stTrangThai.nStepSaw := nBuoc;
stTrangThai.nStepEye := nBuocMat;
stTrangThai.nStepOut := nBuocRa;
stTrangThai.nStepBundle := nBuocBo;
stTrangThai.nGood := nTot;
stTrangThai.nScrap := nLoai;
stTrangThai.nInBundle := nTrongBo;
stTrangThai.nBundles := nBo;
stTrangThai.nLastLength := LREAL_TO_UINT(LIMIT(0, fCatCuoi * 10, 65535));
stTrangThai.nDelay := LREAL_TO_UINT(LIMIT(0, (fTre + fHocTre) * 1000, 1000));
