(* Công thức đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-PAL. *)
TYPE ST_CongThucPallet :
STRUCT
    fLayers    : REAL;  (* số lớp bao trên một pallet *)
    fBagHeight : REAL;  (* mm *)
    fTurnVel   : REAL;  (* độ/s *)
    fTurnAcc   : REAL;  (* độ/s2 *)
    fPushVel   : REAL;  (* mm/s *)
    fPushAcc   : REAL;  (* mm/s2 *)
    fHoistVel  : REAL;  (* mm/s *)
    fHoistAcc  : REAL;  (* mm/s2 *)
END_STRUCT
END_TYPE
