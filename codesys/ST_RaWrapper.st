(* Tín hiệu ra của máy quấn màng pallet. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaWrapper :
STRUCT
    bBelt      : BOOL;  (* IO_Bang, DO 1: Băng tải *)
    bLampGreen : BOOL;  (* AXISSIM-WRP: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-WRP: Đèn đỏ *)
END_STRUCT
END_TYPE
