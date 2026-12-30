(* Lệnh từ cửa sổ AxisSim. Mỗi biến gán vào một kênh "Panel ..." của slave. *)
TYPE ST_LenhTay :
STRUCT
    bPower        : BOOL;  (* Panel power: giữ TRUE khi cấp nguồn *)
    bStop         : BOOL;  (* Panel stop: xung 0,2 s *)
    bJogNeg       : BOOL;  (* Panel jog negative: TRUE khi giữ nút *)
    bJogPos       : BOOL;  (* Panel jog positive: TRUE khi giữ nút *)
    bMove         : BOOL;  (* Panel move: xung 0,2 s *)
    bShuttle      : BOOL;  (* Panel shuttle: xung 0,2 s *)
    bHome         : BOOL;  (* Panel home: xung 0,2 s *)
    bReset        : BOOL;  (* Panel reset: xung 0,2 s *)
    fVelocity     : REAL;  (* mm/s *)
    fAcceleration : REAL;  (* mm/s2 *)
    fTarget       : REAL;  (* mm *)
    fPointA       : REAL;  (* mm *)
    fPointB       : REAL;  (* mm *)
    fDwell        : REAL;  (* s *)
    fLowerLimit   : REAL;  (* mm *)
    fUpperLimit   : REAL;  (* mm *)
END_STRUCT
END_TYPE
