(* ===== PHẦN KHAI BÁO ===== *)
(* Chương trình palletizer. Gọi trong EtherCAT_Task, không cùng lúc với chương trình khác điều khiển ba trục này. *)
PROGRAM PLC_PALLET
VAR
    fbMay       : FB_Palletizer;
    fbTrucXoay, fbTrucDay, fbTrucNang : FB_TrucTay;
    stLenh      : ARRAY[1..3] OF ST_LenhTay;        (* lệnh thật sự tới ba trục *)
    fTocDo, fGiaToc : ARRAY[1..3] OF REAL;
    fDaGui      : ARRAY[1..3] OF LREAL;             (* đích đã ra lệnh *)
    bGuiLai     : ARRAY[1..3] OF BOOL;
    nYen        : INT;                              (* số chu kỳ cả ba trục đứng yên *)
    bDungTruc   : BOOL;                             (* đang hãm ba trục sau khi máy dừng *)
    bChayCu     : BOOL;
    tTruoc, tNay : TIME;
    bLanDau     : BOOL := TRUE;
    bTuOk       : BOOL;                             (* tủ điều khiển ở OP *)
    fTgTu       : LREAL;                            (* s, từ lần gọi lại tủ gần nhất *)
    i           : INT;
END_VAR

(* ===== PHẦN LỆNH ===== *)
tNay := TIME();
IF bLanDau THEN
    tTruoc := tNay;
    bLanDau := FALSE;
END_IF

(* Trạng thái ba trục *)
fbMay.fDt := TIME_TO_LREAL(tNay - tTruoc) / 1000;
tTruoc := tNay;
fbMay.fViTri[1] := Truc_Xoay.fActPosition;
fbMay.fViTri[2] := Truc_Day.fActPosition;
fbMay.fViTri[3] := Truc_Nang.fActPosition;
fbMay.bDangChay[1] := ABS(Truc_Xoay.fActVelocity) > 0.5;
fbMay.bDangChay[2] := ABS(Truc_Day.fActVelocity) > 0.5;
fbMay.bDangChay[3] := ABS(Truc_Nang.fActVelocity) > 0.5;
fbMay.bSanSang[1] := GVL_Pallet.stTrangThaiXoay.bPowered AND NOT GVL_Pallet.stTrangThaiXoay.bError;
fbMay.bSanSang[2] := GVL_Pallet.stTrangThaiDay.bPowered AND NOT GVL_Pallet.stTrangThaiDay.bError;
fbMay.bSanSang[3] := GVL_Pallet.stTrangThaiNang.bPowered AND NOT GVL_Pallet.stTrangThaiNang.bError;

(* Module mất kết nối thì máy dừng ngay với lỗi 4. Sau khi cáp nối lại, module dừng ở Safe-Op;
   nút Xóa lỗi đưa module và trục về OP. Tủ điều khiển chỉ có nút và đèn nên được gọi lại mỗi giây. *)
fbMay.bIoOk := IO_CapBao.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL
    AND IO_XepLop.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL
    AND IO_Pallet.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
IO_CapBao.xSetOperational := GVL_Pallet.stVao.bReset AND IO_CapBao.wState <> ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
IO_XepLop.xSetOperational := GVL_Pallet.stVao.bReset AND IO_XepLop.wState <> ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
IO_Pallet.xSetOperational := GVL_Pallet.stVao.bReset AND IO_Pallet.wState <> ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
AxisSim_Xoay.xSetOperational := GVL_Pallet.stVao.bReset AND AxisSim_Xoay.wState <> ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
AxisSim_Day.xSetOperational := GVL_Pallet.stVao.bReset AND AxisSim_Day.wState <> ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
AxisSim_Nang.xSetOperational := GVL_Pallet.stVao.bReset AND AxisSim_Nang.wState <> ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
bTuOk := AxisSim_Tu.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;
fTgTu := fTgTu + fbMay.fDt;
AxisSim_Tu.xSetOperational := NOT bTuOk AND fTgTu >= 1;
IF bTuOk OR fTgTu >= 1.1 THEN
    fTgTu := 0;
END_IF

fbMay(stVao := GVL_Pallet.stVao, stCongThuc := GVL_Pallet.stCongThuc,
      stRa => GVL_Pallet.stRa, stTrangThai => GVL_Pallet.stTrangThai);

(* Hãm các trục khi máy dừng, giữ lệnh hãm tới khi cả ba đứng yên *)
IF bChayCu AND NOT fbMay.bChay THEN
    bDungTruc := TRUE;
    nYen := 0;
END_IF
IF fbMay.bDangChay[1] OR fbMay.bDangChay[2] OR fbMay.bDangChay[3] THEN
    nYen := 0;
ELSIF nYen < 5 THEN
    nYen := nYen + 1;
ELSE
    bDungTruc := FALSE;
END_IF
IF fbMay.bChay AND NOT bChayCu THEN
    FOR i := 1 TO 3 DO
        bGuiLai[i] := TRUE;
    END_FOR
END_IF
bChayCu := fbMay.bChay;

(* Khi máy dừng, các nút chạy tay của cửa sổ AxisSim điều khiển từng trục *)
fTocDo[1] := GVL_Pallet.stCongThuc.fTurnVel;
fTocDo[2] := GVL_Pallet.stCongThuc.fPushVel;
fTocDo[3] := GVL_Pallet.stCongThuc.fHoistVel;
fGiaToc[1] := GVL_Pallet.stCongThuc.fTurnAcc;
fGiaToc[2] := GVL_Pallet.stCongThuc.fPushAcc;
fGiaToc[3] := GVL_Pallet.stCongThuc.fHoistAcc;
FOR i := 1 TO 3 DO
    IF fbMay.bChay OR bDungTruc THEN
        stLenh[i].bJogNeg := FALSE;
        stLenh[i].bJogPos := FALSE;
        stLenh[i].bShuttle := FALSE;
        stLenh[i].bHome := FALSE;
        stLenh[i].bReset := FALSE;
        stLenh[i].bStop := bDungTruc;
        stLenh[i].fVelocity := fTocDo[i];
        stLenh[i].fAcceleration := fGiaToc[i];
        (* Mỗi đích mới là một xung bMove dài một chu kỳ *)
        IF stLenh[i].bMove OR bDungTruc THEN
            stLenh[i].bMove := FALSE;
        ELSIF bGuiLai[i] OR fbMay.fDich[i] <> fDaGui[i] THEN
            bGuiLai[i] := FALSE;
            fDaGui[i] := fbMay.fDich[i];
            stLenh[i].fTarget := LREAL_TO_REAL(fbMay.fDich[i]);
            stLenh[i].bMove := TRUE;
        END_IF
    ELSE
        CASE i OF
            1: stLenh[1] := GVL_Pallet.stLenhXoay;
            2: stLenh[2] := GVL_Pallet.stLenhDay;
            3: stLenh[3] := GVL_Pallet.stLenhNang;
        END_CASE
        stLenh[i].bReset := stLenh[i].bReset OR GVL_Pallet.stVao.bReset;
    END_IF
    stLenh[i].bPower := TRUE;
END_FOR
stLenh[1].fLowerLimit := GVL_Pallet.stLenhXoay.fLowerLimit;
stLenh[1].fUpperLimit := GVL_Pallet.stLenhXoay.fUpperLimit;
stLenh[2].fLowerLimit := GVL_Pallet.stLenhDay.fLowerLimit;
stLenh[2].fUpperLimit := GVL_Pallet.stLenhDay.fUpperLimit;
stLenh[3].fLowerLimit := GVL_Pallet.stLenhNang.fLowerLimit;
stLenh[3].fUpperLimit := GVL_Pallet.stLenhNang.fUpperLimit;

fbTrucXoay(Axis := Truc_Xoay, stLenh := stLenh[1], stTrangThai => GVL_Pallet.stTrangThaiXoay);
fbTrucDay(Axis := Truc_Day, stLenh := stLenh[2], stTrangThai => GVL_Pallet.stTrangThaiDay);
fbTrucNang(Axis := Truc_Nang, stLenh := stLenh[3], stTrangThai => GVL_Pallet.stTrangThaiNang);
