nLoi := 0;
IF stDuong.bKhop THEN
    FOR i := 1 TO 6 DO
        fKhop[i] := stDuong.fKhopDau[i] + (stDuong.fKhopCuoi[i] - stDuong.fKhopDau[i]) * fPhan;
    END_FOR
    RETURN;
END_IF

(* Vị trí đầu dụng cụ *)
fS := SIN(stDuong.fQuet * fPhan);
fC := COS(stDuong.fQuet * fPhan);
FOR i := 1 TO 3 DO
    IF stDuong.bCung THEN
        fDau[i] := stDuong.fTam[i] + stDuong.fR * (stDuong.fU[i] * fC + stDuong.fW[i] * fS);
    ELSE
        fDau[i] := stDuong.fDau[i] + (stDuong.fCuoi[i] - stDuong.fDau[i]) * fPhan;
    END_IF
END_FOR

(* Hướng dụng cụ, xoay đều từ đầu tới cuối đường *)
fS := SIN(stDuong.fXoay * fPhan * RAD);
fC := COS(stDuong.fXoay * fPhan * RAD);
FOR i := 1 TO 3 DO
    fDoc := (stDuong.fTruc[1] * stDuong.fHuong[i, 1] + stDuong.fTruc[2] * stDuong.fHuong[i, 2] + stDuong.fTruc[3] * stDuong.fHuong[i, 3]) * (1 - fC);
    fHuong[i, 1] := stDuong.fHuong[i, 1] * fC + (stDuong.fTruc[2] * stDuong.fHuong[i, 3] - stDuong.fTruc[3] * stDuong.fHuong[i, 2]) * fS + stDuong.fTruc[1] * fDoc;
    fHuong[i, 2] := stDuong.fHuong[i, 2] * fC + (stDuong.fTruc[3] * stDuong.fHuong[i, 1] - stDuong.fTruc[1] * stDuong.fHuong[i, 3]) * fS + stDuong.fTruc[2] * fDoc;
    fHuong[i, 3] := stDuong.fHuong[i, 3] * fC + (stDuong.fTruc[1] * stDuong.fHuong[i, 2] - stDuong.fTruc[2] * stDuong.fHuong[i, 1]) * fS + stDuong.fTruc[3] * fDoc;
END_FOR

(* J1, J2, J3 đưa cổ tay tới nơi *)
FOR i := 1 TO 3 DO
    fCoTay[i] := fDau[i] - fHuong[3, i] * stDuong.fTay[6];
END_FOR
fVuon := SQRT(fCoTay[1] * fCoTay[1] + fCoTay[2] * fCoTay[2]);
IF fVuon < 10 THEN
    nLoi := 65009;
    RETURN;
END_IF
fMoi[1] := F_GocDo(fCoTay[2] * stDuong.fVai, fCoTay[1] * stDuong.fVai);
fNgang := fVuon * stDuong.fVai - stDuong.fTay[2];
fCao := fCoTay[3] - stDuong.fTay[1];
fDuoi := SQRT(stDuong.fTay[4] * stDuong.fTay[4] + stDuong.fTay[5] * stDuong.fTay[5]);
fC := (fNgang * fNgang + fCao * fCao - stDuong.fTay[3] * stDuong.fTay[3] - fDuoi * fDuoi) / (2 * stDuong.fTay[3] * fDuoi);
IF ABS(fC) > 1 THEN
    nLoi := 65008;
    RETURN;
END_IF
fGap := ACOS(fC) * DO_RAD * stDuong.fKhuyu;
fMoi[2] := F_GocDo(fNgang, fCao) - F_GocDo(fDuoi * SIN(fGap * RAD), stDuong.fTay[3] + fDuoi * fC);
fMoi[3] := fGap - F_GocDo(stDuong.fTay[5], stDuong.fTay[4]);

(* J4, J5, J6 giữ hướng dụng cụ *)
fS := SIN((fMoi[2] + fMoi[3]) * RAD);
fC := COS((fMoi[2] + fMoi[3]) * RAD);
fX[1] := fC * COS(fMoi[1] * RAD);
fX[2] := fC * SIN(fMoi[1] * RAD);
fX[3] := -fS;
fY[1] := -SIN(fMoi[1] * RAD);
fY[2] := COS(fMoi[1] * RAD);
fY[3] := 0;
fZ[1] := fS * COS(fMoi[1] * RAD);
fZ[2] := fS * SIN(fMoi[1] * RAD);
fZ[3] := fC;
fTruoc := 0;
fBen := 0;
fLen := 0;
fNgang2 := 0;
fDoc2 := 0;
FOR i := 1 TO 3 DO
    fTruoc := fTruoc + fX[i] * fHuong[3, i];
    fBen := fBen + fY[i] * fHuong[3, i];
    fLen := fLen + fZ[i] * fHuong[3, i];
    fNgang2 := fNgang2 + fX[i] * fHuong[2, i];
    fDoc2 := fDoc2 - fX[i] * fHuong[1, i];
END_FOR
fLech := SQRT(fNgang2 * fNgang2 + fDoc2 * fDoc2);
IF fLech < 0.0175 THEN
    nLoi := 65009;
    RETURN;
END_IF
fMoi[4] := F_GocDo(fBen * stDuong.fCoTay, -fLen * stDuong.fCoTay);
fMoi[5] := F_GocDo(fLech * stDuong.fCoTay, fTruoc);
fMoi[6] := F_GocDo(fNgang2 * stDuong.fCoTay, fDoc2 * stDuong.fCoTay);

(* Mỗi khớp ở lại đúng vòng đang đứng *)
FOR i := 1 TO 6 DO
    FOR j := 1 TO 3 DO
        IF fMoi[i] - fKhop[i] > 180 THEN
            fMoi[i] := fMoi[i] - 360;
        ELSIF fMoi[i] - fKhop[i] < -180 THEN
            fMoi[i] := fMoi[i] + 360;
        END_IF
    END_FOR
    fKhop[i] := fMoi[i];
END_FOR
