FOR i := 1 TO 6 DO
    fS[i] := SIN(fKhop[i] * RAD);
    fC[i] := COS(fKhop[i] * RAD);
END_FOR
fST := SIN((fKhop[2] + fKhop[3]) * RAD);
fCT := COS((fKhop[2] + fKhop[3]) * RAD);
fNgang := fTay[2] + fTay[3] * fS[2] + fTay[4] * fST + fTay[5] * fCT;
fCao := fTay[1] + fTay[3] * fC[2] + fTay[4] * fCT - fTay[5] * fST;

fX[1] := fCT * fC[1];
fX[2] := fCT * fS[1];
fX[3] := -fST;
fY[1] := -fS[1];
fY[2] := fC[1];
fY[3] := 0;
fZ[1] := fST * fC[1];
fZ[2] := fST * fS[1];
fZ[3] := fCT;
FOR i := 1 TO 3 DO
    fHuong[1, i] := -(fX[i] * fS[5] * fC[6] - fY[i] * (fC[4] * fS[6] + fS[4] * fC[5] * fC[6]) + fZ[i] * (fC[4] * fC[5] * fC[6] - fS[4] * fS[6]));
    fHuong[2, i] := fX[i] * fS[5] * fS[6] + fY[i] * (fC[4] * fC[6] - fS[4] * fC[5] * fS[6]) + fZ[i] * (fS[4] * fC[6] + fC[4] * fC[5] * fS[6]);
    fHuong[3, i] := fX[i] * fC[5] + fY[i] * fS[4] * fS[5] - fZ[i] * fC[4] * fS[5];
END_FOR
fDau[1] := fNgang * fC[1] + fHuong[3, 1] * fTay[6];
fDau[2] := fNgang * fS[1] + fHuong[3, 2] * fTay[6];
fDau[3] := fCao + fHuong[3, 3] * fTay[6];

fVai := 1;
IF fNgang < 0 THEN
    fVai := -1;
END_IF
fKhuyu := 1;
IF fTay[4] * fS[3] + fTay[5] * fC[3] < 0 THEN
    fKhuyu := -1;
END_IF
fCoTay := 1;
IF fS[5] < 0 THEN
    fCoTay := -1;
END_IF
