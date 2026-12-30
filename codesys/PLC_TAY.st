(* ===== PHẦN KHAI BÁO ===== *)
PROGRAM PLC_TAY
VAR
    fbTrucX, fbTrucY, fbTrucZ : FB_TrucTay;
    fbNoiSuy   : FB_NoiSuy2Truc;
    pTruc      : ARRAY[1..3] OF POINTER TO AXIS_REF_SM3;
    pLenh      : ARRAY[1..3] OF POINTER TO ST_LenhTay;
    n1, n2     : UINT;          (* hai trục nội suy, X = 1, Y = 2, Z = 3 *)
END_VAR

(* ===== PHẦN LỆNH ===== *)
fbTrucX(Axis := Truc_X, stLenh := GVL_AxisSim.stLenhX, stTrangThai => GVL_AxisSim.stTrangThaiX);
fbTrucY(Axis := Truc_Y, stLenh := GVL_AxisSim.stLenhY, stTrangThai => GVL_AxisSim.stTrangThaiY);
fbTrucZ(Axis := Truc_Z, stLenh := GVL_AxisSim.stLenhZ, stTrangThai => GVL_AxisSim.stTrangThaiZ);

pTruc[1] := ADR(Truc_X);
pTruc[2] := ADR(Truc_Y);
pTruc[3] := ADR(Truc_Z);
pLenh[1] := ADR(GVL_AxisSim.stLenhX);
pLenh[2] := ADR(GVL_AxisSim.stLenhY);
pLenh[3] := ADR(GVL_AxisSim.stLenhZ);

(* Chỉ đổi cặp trục khi không chạy *)
IF NOT fbNoiSuy.stTrangThai.bBusy THEN
    n1 := GVL_AxisSim.stLenhNoiSuy.nAxis1;
    n2 := GVL_AxisSim.stLenhNoiSuy.nAxis2;
END_IF
IF n1 >= 1 AND n1 <= 3 AND n2 >= 1 AND n2 <= 3 AND n1 <> n2 THEN
    fbNoiSuy(Axis1 := pTruc[n1]^, Axis2 := pTruc[n2]^, stLenh := GVL_AxisSim.stLenhNoiSuy,
             fMin1 := pLenh[n1]^.fLowerLimit, fMax1 := pLenh[n1]^.fUpperLimit,
             fMin2 := pLenh[n2]^.fLowerLimit, fMax2 := pLenh[n2]^.fUpperLimit,
             stTrangThai => GVL_AxisSim.stTrangThaiNoiSuy);
ELSE
    GVL_AxisSim.stTrangThaiNoiSuy.bReady := FALSE;
    GVL_AxisSim.stTrangThaiNoiSuy.bError := TRUE;
    GVL_AxisSim.stTrangThaiNoiSuy.nErrorID := 65005;      (* chọn trục sai *)
END_IF
