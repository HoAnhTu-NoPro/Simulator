fTocDo := MAX(0.1, REAL_TO_LREAL(stLenh.fVelocity));
fGiaToc := MAX(1, REAL_TO_LREAL(stLenh.fAcceleration));

fbPower(Axis := Axis, Enable := TRUE, bRegulatorOn := stLenh.bPower, bDriveStart := stLenh.bPower);
(* MC_Reset không xóa được lỗi mất truyền thông: phải khởi tạo lại trục trước *)
IF stLenh.bReset AND Axis.wCommunicationState <> 100 THEN
    bMoLai := TRUE;
END_IF
fbMoLai(Axis := Axis, bExecute := bMoLai);
IF fbMoLai.bDone OR fbMoLai.bError THEN
    bXoaLoi := bMoLai AND fbMoLai.bDone;
    bMoLai := FALSE;
ELSIF fbReset.Done OR fbReset.Error THEN
    bXoaLoi := FALSE;
END_IF
fbReset(Axis := Axis, Execute := bXoaLoi OR stLenh.bReset AND NOT bMoLai);

rMove(CLK := stLenh.bMove);
rShuttle(CLK := stLenh.bShuttle);
rHome(CLK := stLenh.bHome);

(* Jog dừng trước hai đầu hành trình *)
fDungXe := fTocDo * fTocDo / (2 * fGiaToc) + fTocDo * 0.02;
bJogLui := stLenh.bJogNeg AND NOT stLenh.bJogPos AND fbPower.Status AND NOT stLenh.bStop
           AND Axis.fSetPosition - fDungXe > stLenh.fLowerLimit;
bJogTien := stLenh.bJogPos AND NOT stLenh.bJogNeg AND fbPower.Status AND NOT stLenh.bStop
           AND Axis.fSetPosition + fDungXe < stLenh.fUpperLimit;

(* Lệnh mới. Trục đang chạy thì qua bước 8 hoặc 18 trước, để Execute hạ đủ một chu kỳ *)
IF rMove.Q OR rShuttle.Q OR rHome.Q OR stLenh.bReset THEN
    stTrangThai.bError := FALSE;
    stTrangThai.bDone := FALSE;
    stTrangThai.nErrorID := 0;
END_IF
IF NOT fbPower.Status OR stLenh.bStop OR stLenh.bJogNeg OR stLenh.bJogPos THEN
    nBuoc := 0;
    IF stLenh.bJogNeg OR stLenh.bJogPos THEN
        stTrangThai.bDone := FALSE;
    END_IF
ELSIF rMove.Q THEN
    fDich := stLenh.fTarget;
    IF nBuoc = 10 OR nBuoc = 20 OR nBuoc = 40 THEN
        nBuoc := 8;
    ELSE
        nBuoc := 9;
    END_IF
ELSIF rShuttle.Q THEN
    IF nBuoc = 10 OR nBuoc = 20 OR nBuoc = 40 THEN
        nBuoc := 18;
    ELSE
        nBuoc := 19;
    END_IF
ELSIF rHome.Q THEN
    nBuoc := 60;
END_IF

(* Các bước 9, 19, 39 hạ Execute một chu kỳ để lệnh sau có sườn lên *)
CASE nBuoc OF
    8:
        nBuoc := 9;
    9:
        nBuoc := 10;
    10:
        IF fbMove.Done THEN
            stTrangThai.bDone := TRUE;
            nBuoc := 0;
        END_IF
    18:
        nBuoc := 19;
    19:
        fDich := stLenh.fPointA;
        nBuoc := 20;
    20:
        IF fbMove.Done THEN
            nBuoc := 30;
        END_IF
    30:
        IF tNghi.Q THEN
            nBuoc := 39;
        END_IF
    39:
        fDich := stLenh.fPointB;
        nBuoc := 40;
    40:
        IF fbMove.Done THEN
            nBuoc := 50;
        END_IF
    50:
        IF tNghi.Q THEN
            nBuoc := 19;
        END_IF
    60:
        IF fbHome.Done THEN
            stTrangThai.bHomed := TRUE;
            stTrangThai.bDone := TRUE;
            nBuoc := 0;
        END_IF
END_CASE
tNghi(IN := nBuoc = 30 OR nBuoc = 50, PT := REAL_TO_TIME(stLenh.fDwell * 1000));

bDich := fDich >= stLenh.fLowerLimit - 0.001 AND fDich <= stLenh.fUpperLimit + 0.001;
IF (nBuoc = 10 OR nBuoc = 20 OR nBuoc = 40) AND NOT bDich THEN
    stTrangThai.bError := TRUE;
    stTrangThai.nErrorID := 65535;      (* đích nằm ngoài hành trình *)
    nBuoc := 0;
END_IF

fbStop(Axis := Axis, Execute := stLenh.bStop AND fbPower.Status, Deceleration := fGiaToc, Jerk := fGiaToc * 10);
fbJog(Axis := Axis, JogForward := bJogTien, JogBackward := bJogLui,
      Velocity := fTocDo, Acceleration := fGiaToc, Deceleration := fGiaToc, Jerk := fGiaToc * 10);
fbMove(Axis := Axis, Execute := nBuoc = 10 OR nBuoc = 20 OR nBuoc = 40, Position := fDich,
       Velocity := fTocDo, Acceleration := fGiaToc, Deceleration := fGiaToc, Jerk := fGiaToc * 10);
fbHome(Axis := Axis, Execute := nBuoc = 60, Position := 0);

(* Lệnh khác, ví dụ nội suy, đã giành trục *)
IF fbMove.CommandAborted OR fbHome.CommandAborted THEN
    nBuoc := 0;
END_IF

IF fbMove.Error THEN
    stTrangThai.nErrorID := TO_UINT(fbMove.ErrorID);
ELSIF fbHome.Error THEN
    stTrangThai.nErrorID := TO_UINT(fbHome.ErrorID);
ELSIF fbJog.Error THEN
    stTrangThai.nErrorID := TO_UINT(fbJog.ErrorId);
ELSIF fbPower.Error THEN
    stTrangThai.nErrorID := TO_UINT(fbPower.ErrorID);
END_IF
IF fbMove.Error OR fbHome.Error OR fbJog.Error OR fbPower.Error OR Axis.nAxisState = SMC_AXIS_STATE.errorstop THEN
    stTrangThai.bError := TRUE;
    nBuoc := 0;
END_IF

stTrangThai.bPowered := fbPower.Status;
stTrangThai.bBusy := nBuoc <> 0 OR fbJog.Busy OR fbStop.Busy;
