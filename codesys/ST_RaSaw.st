(* Tín hiệu ra của máy cưa bay cắt ống. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaSaw :
STRUCT
    bLineRun    : BOOL;  (* IO_Tuyen, DO 1: Cho tuyến chạy *)
    bClampClose : BOOL;  (* IO_Cua, DO 1: Đóng kẹp *)
    bSawMotor   : BOOL;  (* IO_Cua, DO 2: Motor lưỡi cưa *)
    bRollers    : BOOL;  (* IO_Ra, DO 1: Bàn lăn ra *)
    bTiltGood   : BOOL;  (* IO_Ra, DO 2: Lật vào máng bó *)
    bTiltScrap  : BOOL;  (* IO_Ra, DO 3: Lật vào thùng loại *)
    bBundleOut  : BOOL;  (* IO_Ra, DO 4: Đưa bó ra *)
    bLampGreen  : BOOL;  (* AXISSIM-SAW: Đèn xanh *)
    bLampRed    : BOOL;  (* AXISSIM-SAW: Đèn đỏ *)
END_STRUCT
END_TYPE
