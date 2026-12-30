(* Lệnh robot 3 trục từ cửa sổ AxisSim. Mỗi biến gán vào một kênh "Path ..." của slave AXISSIM-3D. *)
TYPE ST_LenhRobot :
STRUCT
    bLine         : BOOL;  (* Path line: xung 0,2 s *)
    bArc          : BOOL;  (* Path arc: xung 0,2 s *)
    bCircle       : BOOL;  (* Path circle: xung 0,2 s *)
    bStop         : BOOL;  (* Path stop: xung 0,2 s *)
    bReset        : BOOL;  (* Path reset: xung 0,2 s *)
    bRepeat       : BOOL;  (* TRUE: lặp lại *)
    fVelocity     : REAL;  (* mm/s trên đường chạy *)
    fAcceleration : REAL;  (* mm/s2 *)
    fTargetX      : REAL;  (* mm, đích; với vòng tròn là điểm thứ 3 *)
    fTargetY      : REAL;
    fTargetZ      : REAL;
    fViaX         : REAL;  (* mm, điểm mà cung đi qua; với vòng tròn là điểm thứ 2 *)
    fViaY         : REAL;
    fViaZ         : REAL;
    fDwell        : REAL;  (* s *)
END_STRUCT
END_TYPE
