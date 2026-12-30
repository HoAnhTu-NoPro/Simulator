(* Lệnh nội suy 2 trục từ cửa sổ AxisSim. Mỗi biến gán vào một kênh "Path ..." của slave AXISSIM-2D. *)
TYPE ST_LenhNoiSuy :
STRUCT
    bLine         : BOOL;  (* Path line: xung 0,2 s *)
    bArc          : BOOL;  (* Path arc: xung 0,2 s *)
    bCircle       : BOOL;  (* Path circle: xung 0,2 s *)
    bStop         : BOOL;  (* Path stop: xung 0,2 s *)
    bReset        : BOOL;  (* Path reset: xung 0,2 s *)
    bClockwise    : BOOL;  (* TRUE: cùng chiều kim đồng hồ *)
    bLargeArc     : BOOL;  (* TRUE: lấy cung dài *)
    bRepeat       : BOOL;  (* TRUE: lặp lại *)
    nAxis1        : UINT;  (* số của trục ngang, trục đầu tiên là 1 *)
    nAxis2        : UINT;  (* số của trục đứng *)
    fVelocity     : REAL;  (* mm/s trên đường chạy *)
    fAcceleration : REAL;  (* mm/s2 *)
    fTarget1      : REAL;  (* mm *)
    fTarget2      : REAL;  (* mm *)
    fRadius       : REAL;  (* mm *)
    fCenter1      : REAL;  (* mm *)
    fCenter2      : REAL;  (* mm *)
    fDwell        : REAL;  (* s *)
END_STRUCT
END_TYPE
