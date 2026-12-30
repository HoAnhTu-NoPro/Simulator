(* ===== PHẦN KHAI BÁO ===== *)
PROGRAM PLC_ROBOT
VAR
    fbTrucX, fbTrucY, fbTrucZ : FB_TrucTay;
    fbRobot    : FB_Robot3Truc;
END_VAR

(* ===== PHẦN LỆNH ===== *)
(* Cấp nguồn, về home và chạy từng trục *)
fbTrucX(Axis := Truc_X, stLenh := GVL_Robot.stLenhX, stTrangThai => GVL_Robot.stTrangThaiX);
fbTrucY(Axis := Truc_Y, stLenh := GVL_Robot.stLenhY, stTrangThai => GVL_Robot.stTrangThaiY);
fbTrucZ(Axis := Truc_Z, stLenh := GVL_Robot.stLenhZ, stTrangThai => GVL_Robot.stTrangThaiZ);

(* Ba trục chạy cùng nhau *)
fbRobot.fMin[1] := GVL_Robot.stLenhX.fLowerLimit;
fbRobot.fMin[2] := GVL_Robot.stLenhY.fLowerLimit;
fbRobot.fMin[3] := GVL_Robot.stLenhZ.fLowerLimit;
fbRobot.fMax[1] := GVL_Robot.stLenhX.fUpperLimit;
fbRobot.fMax[2] := GVL_Robot.stLenhY.fUpperLimit;
fbRobot.fMax[3] := GVL_Robot.stLenhZ.fUpperLimit;
fbRobot(AxisX := Truc_X, AxisY := Truc_Y, AxisZ := Truc_Z,
        stLenh := GVL_Robot.stLenhRobot, stTrangThai => GVL_Robot.stTrangThaiRobot);
