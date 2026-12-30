(* Lệnh tay máy 6 trục từ cửa sổ AxisSim. Mỗi biến gán vào một kênh "Arm ..." của slave AXISSIM-6R. *)
TYPE ST_LenhTayMay :
STRUCT
    bLine              : BOOL;  (* Arm line: xung 0,2 s *)
    bArc               : BOOL;  (* Arm arc: xung 0,2 s *)
    bCircle            : BOOL;  (* Arm circle: xung 0,2 s *)
    bStop              : BOOL;  (* Arm stop: xung 0,2 s *)
    bReset             : BOOL;  (* Arm reset: xung 0,2 s *)
    bJoint             : BOOL;  (* Arm joint move: xung 0,2 s *)
    bRepeat            : BOOL;  (* TRUE: lặp lại *)
    fVelocity          : REAL;  (* mm/s của đầu dụng cụ *)
    fAcceleration      : REAL;  (* mm/s2 *)
    fJointVelocity     : REAL;  (* độ/s, không khớp nào chạy nhanh hơn *)
    fJointAcceleration : REAL;  (* độ/s2 *)
    fTargetJ1          : REAL;  (* độ, đích khi chạy khớp *)
    fTargetJ2          : REAL;
    fTargetJ3          : REAL;
    fTargetJ4          : REAL;
    fTargetJ5          : REAL;
    fTargetJ6          : REAL;
    fTargetX           : REAL;  (* mm, đích của đầu dụng cụ; với vòng tròn là điểm thứ 3 *)
    fTargetY           : REAL;
    fTargetZ           : REAL;
    fTargetA           : REAL;  (* độ, xoay quanh Z, rồi Y, rồi X *)
    fTargetB           : REAL;
    fTargetC           : REAL;
    fViaX              : REAL;  (* mm, điểm mà cung đi qua; với vòng tròn là điểm thứ 2 *)
    fViaY              : REAL;
    fViaZ              : REAL;
    fDwell             : REAL;  (* s *)
    fBase              : REAL;  (* mm, chiều cao trục J2 *)
    fShoulder          : REAL;  (* mm, J2 lệch ra trước J1 *)
    fUpperArm          : REAL;  (* mm, J2 tới J3 *)
    fElbow             : REAL;  (* mm, trục J4 cao hơn J3 *)
    fForearm           : REAL;  (* mm, J3 tới J5 *)
    fTool              : REAL;  (* mm, J5 tới đầu dụng cụ *)
END_STRUCT
END_TYPE
