(* ===== PHẦN KHAI BÁO ===== *)
(* Chương trình máy wheel sorter phân loại. Gọi trong EtherCAT_Task, không cùng lúc với chương trình khác điều khiển ba trục này. *)
PROGRAM PLC_SORTER
VAR
    fbMay       : FB_Sorter;
    fbTrucXoay1, fbTrucXoay2, fbTrucXoay3 : FB_TrucTay;
    stLenh      : ARRAY[1..3] OF ST_LenhTay;        (* lệnh thật sự tới ba trục *)
    fTocDo, fGiaToc : ARRAY[1..3] OF LREAL;         (* tốc độ và gia tốc của lệnh đó *)
    fDaGui      : ARRAY[1..3] OF LREAL;             (* đích đã ra lệnh *)
    bGuiLai     : ARRAY[1..3] OF BOOL;
    nYen        : INT;                              (* số chu kỳ cả ba trục đứng yên *)
    bDungTruc   : BOOL;                             (* đang hãm ba trục sau khi máy dừng *)
    bChayCu     : BOOL;
    tTruoc, tNay : TIME;
    bLanDau     : BOOL := TRUE;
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
fbMay.fViTri[1] := Truc_Xoay1.fActPosition;
fbMay.fViTri[2] := Truc_Xoay2.fActPosition;
fbMay.fViTri[3] := Truc_Xoay3.fActPosition;
fbMay.bDangChay[1] := ABS(Truc_Xoay1.fActVelocity) > 0.5;
fbMay.bDangChay[2] := ABS(Truc_Xoay2.fActVelocity) > 0.5;
fbMay.bDangChay[3] := ABS(Truc_Xoay3.fActVelocity) > 0.5;
fbMay.bSanSang[1] := GVL_Sorter.stTrangThaiXoay1.bPowered AND NOT GVL_Sorter.stTrangThaiXoay1.bError;
fbMay.bSanSang[2] := GVL_Sorter.stTrangThaiXoay2.bPowered AND NOT GVL_Sorter.stTrangThaiXoay2.bError;
fbMay.bSanSang[3] := GVL_Sorter.stTrangThaiXoay3.bPowered AND NOT GVL_Sorter.stTrangThaiXoay3.bError;

(* Module mất kết nối thì máy dừng ngay với lỗi 4. Khi cáp nối lại, master tự đưa slave về OP;
   máy chỉ chạy lại sau nút Xóa lỗi và Chạy. *)
EtherCAT_Master_SoftMotion.AutoSetOperational := TRUE;
fbMay.bIoOk := IO_Nap.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL
    AND IO_Tram1.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL
    AND IO_Tram2.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL
    AND IO_Tram3.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL;

fbMay(stVao := GVL_Sorter.stVao, stCongThuc := GVL_Sorter.stCongThuc,
      stRa => GVL_Sorter.stRa, stTrangThai => GVL_Sorter.stTrangThai);
GVL_Sorter.stRa.bLampGreen := fbMay.stTrangThai.nRunning <> 0;
GVL_Sorter.stRa.bLampRed := fbMay.stTrangThai.nErrorID <> 0;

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
FOR i := 1 TO 3 DO
    IF fbMay.bChay OR bDungTruc THEN
        stLenh[i].bJogNeg := FALSE;
        stLenh[i].bJogPos := FALSE;
        stLenh[i].bShuttle := FALSE;
        stLenh[i].bHome := FALSE;
        stLenh[i].bReset := FALSE;
        stLenh[i].bStop := bDungTruc;
        (* Đích, tốc độ hoặc gia tốc mới là một xung bMove dài một chu kỳ *)
        IF stLenh[i].bMove OR bDungTruc THEN
            stLenh[i].bMove := FALSE;
        ELSIF bGuiLai[i] OR fbMay.fDich[i] <> fDaGui[i] OR fbMay.fTocDo[i] <> fTocDo[i] OR fbMay.fGiaToc[i] <> fGiaToc[i] THEN
            bGuiLai[i] := FALSE;
            fDaGui[i] := fbMay.fDich[i];
            fTocDo[i] := fbMay.fTocDo[i];
            fGiaToc[i] := fbMay.fGiaToc[i];
            stLenh[i].fVelocity := LREAL_TO_REAL(fTocDo[i]);
            stLenh[i].fAcceleration := LREAL_TO_REAL(fGiaToc[i]);
            stLenh[i].fTarget := LREAL_TO_REAL(fbMay.fDich[i]);
            stLenh[i].bMove := TRUE;
        END_IF
    ELSE
        CASE i OF
            1: stLenh[1] := GVL_Sorter.stLenhXoay1;
            2: stLenh[2] := GVL_Sorter.stLenhXoay2;
            3: stLenh[3] := GVL_Sorter.stLenhXoay3;
        END_CASE
        stLenh[i].bReset := stLenh[i].bReset OR GVL_Sorter.stVao.bReset;
    END_IF
    stLenh[i].bPower := TRUE;
END_FOR
stLenh[1].fLowerLimit := GVL_Sorter.stLenhXoay1.fLowerLimit;
stLenh[1].fUpperLimit := GVL_Sorter.stLenhXoay1.fUpperLimit;
stLenh[2].fLowerLimit := GVL_Sorter.stLenhXoay2.fLowerLimit;
stLenh[2].fUpperLimit := GVL_Sorter.stLenhXoay2.fUpperLimit;
stLenh[3].fLowerLimit := GVL_Sorter.stLenhXoay3.fLowerLimit;
stLenh[3].fUpperLimit := GVL_Sorter.stLenhXoay3.fUpperLimit;

fbTrucXoay1(Axis := Truc_Xoay1, stLenh := stLenh[1], stTrangThai => GVL_Sorter.stTrangThaiXoay1);
fbTrucXoay2(Axis := Truc_Xoay2, stLenh := stLenh[2], stTrangThai => GVL_Sorter.stTrangThaiXoay2);
fbTrucXoay3(Axis := Truc_Xoay3, stLenh := stLenh[3], stTrangThai => GVL_Sorter.stTrangThaiXoay3);
