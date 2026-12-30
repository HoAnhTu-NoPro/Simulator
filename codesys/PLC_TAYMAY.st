(* ===== PHẦN KHAI BÁO ===== *)
PROGRAM PLC_TAYMAY
VAR
    fbTruc1, fbTruc2, fbTruc3, fbTruc4, fbTruc5, fbTruc6 : FB_TrucTay;
    fbTayMay   : FB_TayMay6Truc;
END_VAR

(* ===== PHẦN LỆNH ===== *)
(* Cấp nguồn và chạy từng khớp *)
fbTruc1(Axis := Truc_J1, stLenh := GVL_TayMay.stLenhJ1, stTrangThai => GVL_TayMay.stTrangThaiJ1);
fbTruc2(Axis := Truc_J2, stLenh := GVL_TayMay.stLenhJ2, stTrangThai => GVL_TayMay.stTrangThaiJ2);
fbTruc3(Axis := Truc_J3, stLenh := GVL_TayMay.stLenhJ3, stTrangThai => GVL_TayMay.stTrangThaiJ3);
fbTruc4(Axis := Truc_J4, stLenh := GVL_TayMay.stLenhJ4, stTrangThai => GVL_TayMay.stTrangThaiJ4);
fbTruc5(Axis := Truc_J5, stLenh := GVL_TayMay.stLenhJ5, stTrangThai => GVL_TayMay.stTrangThaiJ5);
fbTruc6(Axis := Truc_J6, stLenh := GVL_TayMay.stLenhJ6, stTrangThai => GVL_TayMay.stTrangThaiJ6);

(* Sáu khớp chạy cùng nhau *)
fbTayMay.fMin[1] := GVL_TayMay.stLenhJ1.fLowerLimit;
fbTayMay.fMax[1] := GVL_TayMay.stLenhJ1.fUpperLimit;
fbTayMay.fMin[2] := GVL_TayMay.stLenhJ2.fLowerLimit;
fbTayMay.fMax[2] := GVL_TayMay.stLenhJ2.fUpperLimit;
fbTayMay.fMin[3] := GVL_TayMay.stLenhJ3.fLowerLimit;
fbTayMay.fMax[3] := GVL_TayMay.stLenhJ3.fUpperLimit;
fbTayMay.fMin[4] := GVL_TayMay.stLenhJ4.fLowerLimit;
fbTayMay.fMax[4] := GVL_TayMay.stLenhJ4.fUpperLimit;
fbTayMay.fMin[5] := GVL_TayMay.stLenhJ5.fLowerLimit;
fbTayMay.fMax[5] := GVL_TayMay.stLenhJ5.fUpperLimit;
fbTayMay.fMin[6] := GVL_TayMay.stLenhJ6.fLowerLimit;
fbTayMay.fMax[6] := GVL_TayMay.stLenhJ6.fUpperLimit;
fbTayMay(Axis1 := Truc_J1, Axis2 := Truc_J2, Axis3 := Truc_J3, Axis4 := Truc_J4, Axis5 := Truc_J5, Axis6 := Truc_J6,
         stLenh := GVL_TayMay.stLenhTayMay, stTrangThai => GVL_TayMay.stTrangThaiTayMay);
