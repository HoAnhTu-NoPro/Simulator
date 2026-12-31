(* ===== Lỗi và nút bấm ===== *)
IF stVao.bReset AND stVao.bEstopOk AND stVao.bMachineOk THEN
    nLoi := 0;
    IF bLamMoi THEN
        (* Máy đã được dọn: quên mọi kiện, chỉ giữ các bộ đếm tổng *)
        bLamMoi := FALSE;
        bDaBatDau := FALSE;
        bChay := FALSE;
        bSanCo := FALSE;
        bBangChinh := FALSE;
        bCho := FALSE;
        n := 0;
        nR := 0;
        bXungCu := FALSE;
        bDocCu := FALSE;
        bKhongDocCu := FALSE;
        bQuet := FALSE;
        FOR k := 1 TO 4 DO
            bMatCu[k] := FALSE;
            fChe[k] := 0;
            fCheMax[k] := 0;
        END_FOR
        FOR k := 1 TO 3 DO
            nHuong[k] := 0;
            fRoi[k] := 0;
            nBuocBan[k] := 0;
        END_FOR
        FOR c := 1 TO 7 DO
            bThapCu[c] := FALSE;
            bDay[c] := FALSE;
            fTgDay[c] := 0;
            fTgTrong[c] := 0;
        END_FOR
        FOR c := 1 TO 6 DO
            bVaoCu[c] := FALSE;
        END_FOR
        nBuoc := 0;
        nTha := 0;
        fCachQuet := 0;
        fCachTach := 0;
        fTha := 0;
        nCam := 0;
        nHutCuoi := 0;
        fCheQuet := 0;
        fTgXung := 0;
        fTgCho := 0;
        fTgCuoi := 0;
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
    bDaBatDau := TRUE;
    bSanCo := FALSE;
    nCam := 0;
    nHutCuoi := 0;
    fTgXung := 0;
    fTgCho := 0;
    fTgCuoi := 0;
    fTha := 0;
    fCheQuet := 0;
    FOR k := 1 TO 4 DO
        fChe[k] := 0;
    END_FOR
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

(* ===== Khoảng cách mà hai kiện phải có để bánh xe xoay kịp ===== *)
(* Quãng băng tới khi kiện rẽ rời bàn, chưa kể chiều dài của nó *)
fRoiThem := 500 + 0.26 * stCongThuc.fBeltVel;
fKhoang := MAX(fRoiThem, DAI_BAN + 40)
    + stCongThuc.fBeltVel * (2 * stCongThuc.fAngle / stCongThuc.fSteerVel + stCongThuc.fSteerVel / stCongThuc.fSteerAcc + TG_PHAN_UNG);
IF stCongThuc.fGap < fKhoang THEN
    nLoiMoi := 10;
END_IF

(* ===== Băng chính đã chạy thêm bao nhiêu ===== *)
fDi := 0;
IF stVao.bPulse <> bXungCu THEN
    fDi := XUNG;
END_IF
bXungCu := stVao.bPulse;
IF fDi > 0 OR NOT bBangChinh THEN
    fTgXung := 0;
ELSE
    fTgXung := fTgXung + fDt;
    IF fTgXung > 0.15 + 100 / stCongThuc.fBeltVel THEN
        (* Không còn biết kiện nào ở đâu: tất cả đi tới cuối băng *)
        FOR i := 1 TO n DO
            bLoai[i] := TRUE;
        END_FOR
        IF nLoiMoi = 0 THEN
            nLoiMoi := 11;
        END_IF
    END_IF
END_IF
FOR i := 1 TO n DO
    fO[i] := fO[i] + fDi;
END_FOR
FOR k := 1 TO 3 DO
    fRoi[k] := MAX(fRoi[k] - fDi, 0);
END_FOR
fCachQuet := MIN(fCachQuet + fDi, 100000);
fCachTach := MIN(fCachTach + fDi, 100000);
IF nTha > 0 THEN
    fTha := fTha + fDi;
END_IF

(* ===== Mắt thần máy quét: ghi kiện vào danh sách, đo khoảng cách và chiều dài ===== *)
IF stVao.bEyeScan AND NOT bQuet THEN
    IF nTha = 0 THEN
        IF nLoiMoi = 0 THEN
            nLoiMoi := 21;
        END_IF
    ELSE
        nTha := nTha - 1;
        fTha := 0;
    END_IF
    (* Quá gần để bánh xe xoay ở giữa: cả hai kiện đi tới cuối băng *)
    bGan := n > 0 AND fCachQuet < fKhoang - XUNG;
    IF bGan THEN
        bLoai[n] := TRUE;
    END_IF
    IF n >= TOI_DA THEN
        IF nLoiMoi = 0 THEN
            nLoiMoi := 12;
        END_IF
    ELSE
        n := n + 1;
        fO[n] := 0;
        fDai[n] := 0;
        nDia[n] := 0;
        nMat[n] := 1;
        nBan[n] := 1;
        nHut[n] := 0;
        bDoc[n] := FALSE;
        bLoai[n] := bGan;
        bChot[n] := FALSE;
        bHo[n] := FALSE;
        bBo[n] := FALSE;
    END_IF
    fCheQuet := 0;
END_IF
IF stVao.bEyeScan THEN
    fCheQuet := fCheQuet + fDi;
    IF fCheQuet > KIEN_DAI + 150 AND nLoiMoi = 0 THEN
        nLoiMoi := 23;
    END_IF
END_IF
IF NOT stVao.bEyeScan AND bQuet THEN
    IF n > 0 THEN
        fDai[n] := MIN(fCheQuet + XUNG, KIEN_DAI);
    END_IF
    fCachQuet := 0;
END_IF
bQuet := stVao.bEyeScan;

(* ===== Câu trả lời của máy quét thuộc về kiện đầu tiên còn chờ ===== *)
bTot := stVao.bReadDone AND NOT bDocCu;
bXau := stVao.bNoRead AND NOT bKhongDocCu;
bDocCu := stVao.bReadDone;
bKhongDocCu := stVao.bNoRead;
nMa := BOOL_TO_INT(stVao.bAddress1) + 2 * BOOL_TO_INT(stVao.bAddress2) + 4 * BOOL_TO_INT(stVao.bAddress4);
bThay := bTot OR bXau;
FOR i := 1 TO n DO
    IF NOT bDoc[i] THEN
        IF bThay THEN
            bThay := FALSE;
            bDoc[i] := TRUE;
            nCam := 0;
            IF bTot AND nMa >= 1 AND nMa <= 6 THEN
                nDia[i] := nMa;
            ELSE
                nKhongDoc := nKhongDoc + 1;
            END_IF
        ELSIF fO[i] > DOC_TRUOC THEN
            bDoc[i] := TRUE;
            nKhongDoc := nKhongDoc + 1;
            nCam := nCam + 1;
            IF nCam >= 3 AND nLoiMoi = 0 THEN
                nLoiMoi := 24;
            END_IF
        END_IF
    END_IF
END_FOR

(* ===== Mắt thần trước ba trạm và ở cuối băng: kiện có đúng chỗ không? ===== *)
bMat[1] := stVao.bEyeBed1;
bMat[2] := stVao.bEyeBed2;
bMat[3] := stVao.bEyeBed3;
bMat[4] := stVao.bEyeEnd;
FOR k := 1 TO 4 DO
    IF k = 4 THEN
        fCan := MAT_CUOI;
    ELSE
        fCan := MAT_1 + (k - 1) * BUOC_TRAM;
    END_IF
    IF bMat[k] AND NOT bMatCu[k] THEN
        fChe[k] := 0;
        fCheMax[k] := KIEN_DAI + 150;
        bThay := FALSE;
        nKe := n + 1;
        FOR i := 1 TO n DO
            IF nKe > n AND fO[i] < fCan THEN
                nKe := i;
            END_IF
            IF NOT bThay AND NOT bBo[i] AND nMat[i] = k AND ABS(fO[i] - fCan) <= CUA_SO THEN
                bThay := TRUE;
                fCheMax[k] := fDai[i] + 150;
                IF nHut[i] > 0 AND nLoiMoi = 0 THEN
                    nLoiMoi := INT_TO_UINT(30 + nHut[i]);   (* kiện vẫn còn, vậy mắt thần kia hỏng *)
                END_IF
                nHut[i] := 0;
                fO[i] := fCan;
                nMat[i] := k + 1;
                IF k = 4 THEN
                    bBo[i] := TRUE;
                    nHutCuoi := 0;
                END_IF
            END_IF
        END_FOR
        IF NOT bThay THEN
            (* Kiện lạ, chưa quét: ghi vào danh sách và cho đi tới cuối băng *)
            nLa := nLa + 1;
            IF k < 4 THEN
                IF n >= TOI_DA THEN
                    IF nLoiMoi = 0 THEN
                        nLoiMoi := 12;
                    END_IF
                ELSE
                    n := n + 1;
                    FOR i := n TO nKe + 1 BY -1 DO
                        fO[i] := fO[i - 1];
                        fDai[i] := fDai[i - 1];
                        nDia[i] := nDia[i - 1];
                        nMat[i] := nMat[i - 1];
                        nBan[i] := nBan[i - 1];
                        nHut[i] := nHut[i - 1];
                        bDoc[i] := bDoc[i - 1];
                        bLoai[i] := bLoai[i - 1];
                        bChot[i] := bChot[i - 1];
                        bHo[i] := bHo[i - 1];
                        bBo[i] := bBo[i - 1];
                    END_FOR
                    fO[nKe] := fCan;
                    fDai[nKe] := KIEN_DAI;
                    nDia[nKe] := 0;
                    nMat[nKe] := k + 1;
                    nBan[nKe] := k;
                    nHut[nKe] := 0;
                    bDoc[nKe] := TRUE;
                    bLoai[nKe] := TRUE;
                    bChot[nKe] := FALSE;
                    bHo[nKe] := TRUE;
                    bBo[nKe] := FALSE;
                END_IF
            END_IF
        END_IF
    END_IF
    IF bMat[k] THEN
        fChe[k] := fChe[k] + fDi;
        IF fChe[k] > fCheMax[k] AND nLoiMoi = 0 THEN
            nLoiMoi := INT_TO_UINT(40 + k);
        END_IF
    END_IF
    FOR i := 1 TO n DO
        IF NOT bMat[k] AND bMatCu[k] AND bHo[i] AND nMat[i] = k + 1 THEN
            fDai[i] := MIN(fChe[k] + XUNG, KIEN_DAI);
            bHo[i] := FALSE;
        END_IF
        IF NOT bBo[i] AND nMat[i] = k AND fO[i] > fCan + CUA_SO THEN
            (* Bị lấy đi, hoặc mắt thần hỏng: các mắt thần sau sẽ cho biết *)
            bLoai[i] := TRUE;
            nMat[i] := k + 1;
            IF k < 4 THEN
                nHut[i] := k;
            ELSE
                bBo[i] := TRUE;
                nMatDau := nMatDau + 1;
                IF nHut[i] = 0 THEN
                    nHutCuoi := nHutCuoi + 1;
                    IF nHutCuoi >= 3 AND nLoiMoi = 0 THEN
                        nLoiMoi := 34;
                    END_IF
                END_IF
            END_IF
        END_IF
    END_FOR
    bMatCu[k] := bMat[k];
END_FOR

(* ===== Máng: kiện đã vào chưa, máng có đầy không ===== *)
bVao[1] := stVao.bInLeft1;
bVao[2] := stVao.bInRight1;
bVao[3] := stVao.bInLeft2;
bVao[4] := stVao.bInRight2;
bVao[5] := stVao.bInLeft3;
bVao[6] := stVao.bInRight3;
bThap[1] := stVao.bFullLeft1;
bThap[2] := stVao.bFullRight1;
bThap[3] := stVao.bFullLeft2;
bThap[4] := stVao.bFullRight2;
bThap[5] := stVao.bFullLeft3;
bThap[6] := stVao.bFullRight3;
bThap[7] := stVao.bFullEnd;
FOR c := 1 TO 7 DO
    (* Mắt thần bị che lâu nghĩa là có kiện đứng lại ở đó *)
    IF bThap[c] THEN
        fTgDay[c] := fTgDay[c] + fDt;
        fTgTrong[c] := 0;
        IF fTgDay[c] > TG_DAY THEN
            bDay[c] := TRUE;
        END_IF
    ELSE
        fTgDay[c] := 0;
        fTgTrong[c] := fTgTrong[c] + fDt;
        IF fTgTrong[c] > TG_TRONG THEN
            bDay[c] := FALSE;
        END_IF
    END_IF
    IF c < 7 THEN
        bToi := bVao[c] AND NOT bVaoCu[c];
        bQua := NOT bVao[c] AND bVaoCu[c];
        bDuoi := NOT bThap[c] AND bThapCu[c];
        bVaoCu[c] := bVao[c];
        bThay := FALSE;
        bDau := FALSE;
        FOR i := 1 TO nR DO
            IF nRMang[i] = c AND NOT bRBo[i] THEN
                IF bToi AND NOT bThay AND nRBuoc[i] = 0 THEN
                    bThay := TRUE;
                    nRBuoc[i] := 1;
                    IF bRSai[i] THEN
                        nSaiMang := nSaiMang + 1;
                    ELSE
                        nDungMang := nDungMang + 1;
                    END_IF
                ELSIF bQua AND nRBuoc[i] = 1 THEN
                    nRBuoc[i] := 2;
                    fRTg[i] := 0;
                ELSIF bDuoi AND NOT bDau AND nRBuoc[i] = 2 THEN
                    bDau := TRUE;
                    bRBo[i] := TRUE;
                ELSIF nRBuoc[i] = 0 THEN
                    fRTg[i] := fRTg[i] + fDi;
                    IF fRTg[i] > TOI_MANG THEN
                        bRBo[i] := TRUE;
                        nMatDau := nMatDau + 1;
                        IF nLoiMoi = 0 THEN
                            nLoiMoi := INT_TO_UINT(61 + (c - 1) / 2);
                        END_IF
                    END_IF
                ELSIF nRBuoc[i] = 2 THEN
                    fRTg[i] := fRTg[i] + fDt;
                    IF fRTg[i] > TG_YEN THEN
                        bRBo[i] := TRUE;
                    END_IF
                END_IF
            END_IF
        END_FOR
        IF bToi AND NOT bThay THEN
            (* Không ai đưa kiện này vào đây *)
            nSaiMang := nSaiMang + 1;
            IF nR >= TOI_DA THEN
                IF nLoiMoi = 0 THEN
                    nLoiMoi := 12;
                END_IF
            ELSE
                nR := nR + 1;
                nRMang[nR] := c;
                fRDai[nR] := KIEN_DAI;
                nRBuoc[nR] := 1;
                fRTg[nR] := 0;
                bRSai[nR] := FALSE;
                bRBo[nR] := FALSE;
            END_IF
        END_IF
    END_IF
    bThapCu[c] := bThap[c];
END_FOR

(* ===== Ba bàn bánh xe: xoay cho kiện kế tiếp ngay khi kiện trước rời bàn ===== *)
bCho := FALSE;
FOR k := 1 TO 3 DO
    fCan := BAN_1 + (k - 1) * BUOC_TRAM;
    bBan := fRoi[k] > 0;
    nKe := 0;
    FOR i := 1 TO n DO
        IF bBo[i] THEN
            CONTINUE;
        END_IF
        IF nBan[i] = k AND fO[i] >= fCan THEN
            (* Kiện đã lên bánh xe và đi theo hướng bánh xe đang chỉ *)
            nBan[i] := k + 1;
            bBan := TRUE;
            IF nHuong[k] <> 0 THEN
                c := 2 * k;
                IF nHuong[k] > 0 THEN
                    c := c - 1;
                END_IF
                bBo[i] := TRUE;
                fRoi[k] := fDai[i] + fRoiThem;
                IF nHut[i] > 0 THEN
                    nMatDau := nMatDau + 1;
                ELSIF nR >= TOI_DA THEN
                    IF nLoiMoi = 0 THEN
                        nLoiMoi := 12;
                    END_IF
                ELSE
                    nR := nR + 1;
                    nRMang[nR] := c;
                    fRDai[nR] := fDai[i];
                    nRBuoc[nR] := 0;
                    fRTg[nR] := 0;
                    bRSai[nR] := bLoai[i] OR nDia[i] <> c;
                    bRBo[nR] := FALSE;
                END_IF
            END_IF
        ELSIF nBan[i] = k + 1 AND fO[i] - fDai[i] < fCan + DAI_BAN + 40 THEN
            bBan := TRUE;
        ELSIF nBan[i] = k AND nKe = 0 THEN
            nKe := i;
        END_IF
    END_FOR

    nMuon := 0;
    IF nKe > 0 THEN
        c := nDia[nKe];
        IF bDoc[nKe] AND NOT bLoai[nKe] AND c >= 2 * k - 1 AND c <= 2 * k THEN
            (* Chỗ trong máng kể cả các kiện còn đang trên đường xuống *)
            fDung := fDai[nKe] + 40;
            FOR j := 1 TO nR DO
                IF nRMang[j] = c AND NOT bRBo[j] THEN
                    fDung := fDung + fRDai[j] + 40;
                END_IF
            END_FOR
            IF bChot[nKe] OR (NOT bDay[c] AND fDung <= CHO_MANG) THEN
                IF c = 2 * k THEN
                    nMuon := -1;
                ELSE
                    nMuon := 1;
                END_IF
                (* Mắt thần đã thấy kiện thì bánh xe giữ hướng này cho nó *)
                bChot[nKe] := nMat[nKe] = k + 1;
            ELSIF nMat[nKe] = k + 1 THEN
                bLoai[nKe] := TRUE;
                nTuChoi := nTuChoi + 1;
            END_IF
        END_IF
    END_IF
    IF NOT bBan THEN
        nHuong[k] := nMuon;
    END_IF
    fDich[k] := nHuong[k] * stCongThuc.fAngle;
    fLech := ABS(fViTri[k] - fDich[k]);
    IF NOT bBan AND nKe > 0 AND fLech > SAI_GOC THEN
        (* Bánh xe không kịp thì băng chính phải chờ *)
        IF fCan - fO[nKe] < stCongThuc.fBeltVel * (fLech / stCongThuc.fSteerVel + stCongThuc.fSteerVel / stCongThuc.fSteerAcc + TG_PHAN_UNG / 2) THEN
            bCho := TRUE;
        END_IF
    END_IF
    IF NOT bBan AND fLech > SAI_GOC THEN
        nBuocBan[k] := 10;
    ELSIF nHuong[k] = 0 THEN
        nBuocBan[k] := 0;
        IF bBan THEN
            nBuocBan[k] := 40;
        END_IF
    ELSIF nHuong[k] > 0 THEN
        nBuocBan[k] := 20;
        IF bBan THEN
            nBuocBan[k] := 50;
        END_IF
    ELSE
        nBuocBan[k] := 30;
        IF bBan THEN
            nBuocBan[k] := 60;
        END_IF
    END_IF
END_FOR

(* ===== Bỏ các kiện đã xong ra khỏi hai danh sách ===== *)
j := 0;
FOR i := 1 TO n DO
    IF NOT bBo[i] THEN
        j := j + 1;
        IF j < i THEN
            fO[j] := fO[i];
            fDai[j] := fDai[i];
            nDia[j] := nDia[i];
            nMat[j] := nMat[i];
            nBan[j] := nBan[i];
            nHut[j] := nHut[i];
            bDoc[j] := bDoc[i];
            bLoai[j] := bLoai[i];
            bChot[j] := bChot[i];
            bHo[j] := bHo[i];
            bBo[j] := FALSE;
        END_IF
    END_IF
END_FOR
n := j;
j := 0;
FOR i := 1 TO nR DO
    IF NOT bRBo[i] THEN
        j := j + 1;
        IF j < i THEN
            nRMang[j] := nRMang[i];
            fRDai[j] := fRDai[i];
            nRBuoc[j] := nRBuoc[i];
            fRTg[j] := fRTg[i];
            bRSai[j] := bRSai[i];
            bRBo[j] := FALSE;
        END_IF
    END_IF
END_FOR
nR := j;

(* ===== Băng chính ===== *)
IF bChay AND NOT bSanCo THEN
    (* Sau khi Start, băng chỉ chạy khi cả ba bàn đã đúng góc *)
    bCho := TRUE;
    bSanCo := ABS(fViTri[1] - fDich[1]) <= SAI_GOC AND ABS(fViTri[2] - fDich[2]) <= SAI_GOC AND ABS(fViTri[3] - fDich[3]) <= SAI_GOC;
END_IF
IF NOT bCho OR NOT bChay THEN
    fTgCho := 0;
ELSE
    fTgCho := fTgCho + fDt;
    IF fTgCho > QUA_GIO_XOAY AND nLoiMoi = 0 THEN
        IF ABS(fViTri[1] - fDich[1]) > SAI_GOC THEN
            nLoiMoi := 51;
        ELSIF ABS(fViTri[2] - fDich[2]) > SAI_GOC THEN
            nLoiMoi := 52;
        ELSE
            nLoiMoi := 53;
        END_IF
    END_IF
END_IF
IF bDay[7] AND bChay THEN
    (* Cuối băng đầy: chờ người lấy bớt *)
    bCho := TRUE;
    fTgCho := 0;
    fTgCuoi := fTgCuoi + fDt;
    IF fTgCuoi > QUA_GIO_CUOI AND nLoiMoi = 0 THEN
        nLoiMoi := 64;
    END_IF
ELSE
    fTgCuoi := 0;
END_IF

(* ===== Băng tách: thả kiện kế tiếp khi kiện trước đã đủ xa ===== *)
IF nTha > 0 AND fTha > TOI_QUET THEN
    IF nLoiMoi = 0 THEN
        IF nBuoc = 20 THEN
            nLoiMoi := 20;
        ELSE
            nLoiMoi := 22;
        END_IF
    END_IF
    nTha := 0;
END_IF
IF nBuoc = 20 AND NOT stVao.bEyeMeter THEN
    fCachTach := 0;
    nBuoc := 0;
END_IF
IF bChay AND NOT bCho AND nBuoc < 20 THEN
    IF stVao.bEyeMeter AND fCachTach + KHOI_DONG >= stCongThuc.fGap THEN
        nBuoc := 20;
        nTha := nTha + 1;
        fTha := 0;
    ELSIF stVao.bEyeMeter THEN
        nBuoc := 10;
    ELSE
        nBuoc := 0;
    END_IF
END_IF
IF bChay AND nLoiMoi <> 0 THEN
    bChay := FALSE;
    nLoi := nLoiMoi;
END_IF

(* ===== Trục và tín hiệu ra ===== *)
FOR k := 1 TO 3 DO
    fTocDo[k] := stCongThuc.fSteerVel;
    fGiaToc[k] := stCongThuc.fSteerAcc;
END_FOR
bBangChinh := bChay AND NOT bCho;
stRa.bMainBelt := bBangChinh;
stRa.bFeedBelt := bBangChinh AND nBuoc <> 10;
stRa.bMeterBelt := bBangChinh AND nBuoc <> 10;
stRa.bWheels1 := bBangChinh;
stRa.bWheels2 := bBangChinh;
stRa.bWheels3 := bBangChinh;
stRa.bScan := bQuet;
FOR i := 1 TO n DO
    IF NOT bDoc[i] THEN
        stRa.bScan := TRUE;
    END_IF
END_FOR
stRa.bLampLeft1 := bDay[1];
stRa.bLampRight1 := bDay[2];
stRa.bLampLeft2 := bDay[3];
stRa.bLampRight2 := bDay[4];
stRa.bLampLeft3 := bDay[5];
stRa.bLampRight3 := bDay[6];
stRa.bLampEnd := bDay[7];

stTrangThai.nRunning := BOOL_TO_UINT(bChay);
stTrangThai.nErrorID := nLoi;
IF bChay AND bCho THEN
    stTrangThai.nStepInfeed := 30;
ELSE
    stTrangThai.nStepInfeed := nBuoc;
END_IF
stTrangThai.nStepBed1 := nBuocBan[1];
stTrangThai.nStepBed2 := nBuocBan[2];
stTrangThai.nStepBed3 := nBuocBan[3];
stTrangThai.nSorted := nDungMang;
stTrangThai.nMissorted := nSaiMang;
stTrangThai.nUnread := nKhongDoc;
stTrangThai.nRefused := nTuChoi;
stTrangThai.nLost := nMatDau;
stTrangThai.nUnknown := nLa;
