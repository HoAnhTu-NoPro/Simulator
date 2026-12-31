(* Tín hiệu ra của máy cưa bay cắt ống. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaSaw :
STRUCT
    bBelt      : BOOL;  (* IO_Bang, DO 1: Băng tải *)
    bLampGreen : BOOL;  (* AXISSIM-SAW: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-SAW: Đèn đỏ *)
END_STRUCT
END_TYPE
