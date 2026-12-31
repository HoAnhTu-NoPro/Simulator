(* Tín hiệu ra của máy chiết rót đóng nắp. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaFiller :
STRUCT
    bBelt      : BOOL;  (* IO_Bang, DO 1: Băng tải *)
    bLampGreen : BOOL;  (* AXISSIM-FIL: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-FIL: Đèn đỏ *)
END_STRUCT
END_TYPE
